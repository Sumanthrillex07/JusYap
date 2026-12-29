"""Line-delimited JSON-RPC stdio server for JusYap.

Guarantees:
- Reads requests line-by-line from stdin.
- Writes protocol responses and events exclusively to stdout.
- Routes all diagnostic logging exclusively to stderr.
- Rejects protocol version mismatches explicitly.
- Handles real in-memory microphone capture, local faster-whisper transcription,
  explicit cancellation (clearing buffers), and graceful shutdown.
"""

from __future__ import annotations

import json
import logging
import sys
import threading
import time
from dataclasses import asdict
from pathlib import Path
from typing import TextIO

from pydantic import ValidationError

from jusyap_engine import PROTOCOL_VERSION, __version__
from jusyap_engine.audio.buffer import (
    DEFAULT_HARD_LIMIT_SECONDS,
    DEFAULT_SAMPLE_RATE_HZ,
    DEFAULT_SOFT_LIMIT_SECONDS,
    AudioLevels,
    compute_pcm16_levels,
    normalize_speech_pcm16,
    trim_silence_pcm16,
)
from jusyap_engine.audio.capture import (
    AudioCaptureError,
    SoundDeviceRecorder,
    list_input_devices,
)
from jusyap_engine.ipc.protocol import (
    ErrorCode,
    EventEnvelope,
    EventName,
    RequestEnvelope,
    RequestMethod,
    ResponseEnvelope,
    error_response,
    ok_response,
)
from jusyap_engine.dictionary import (
    apply_dictionary,
    compose_stt_prompt,
    parse_dictionary_entries,
)
from jusyap_engine.enhancement import EnhancementRequest, WritingMode
from jusyap_engine.enhancement.providers import (
    enhance_with_explicit_fallback,
    list_enhancement_provider_specs,
    test_enhancement_provider,
)
from jusyap_engine.enhancement.transform import (
    TransformRequest,
    transform_with_explicit_fallback,
)
from jusyap_engine.models.manager import ModelManager
from jusyap_engine.providers.registry import list_transcription_providers
from jusyap_engine.transcription import TranscriptionRequest
from jusyap_engine.transcription.cloud_providers import (
    filter_whisper_hallucination,
    make_groq_whisper_provider,
    make_openai_whisper_provider,
)
from jusyap_engine.transcription.faster_whisper_provider import (
    FasterWhisperProvider,
    TranscriptionCancelledError,
)
from jusyap_engine.transcription.whisper_cpp_provider import WhisperCppProvider

logger = logging.getLogger(__name__)


class EngineServer:
    """JusYap stdio IPC server supporting Phase 0–2 lifecycle, capture, and local STT."""

    def __init__(
        self,
        stdin: TextIO | None = None,
        stdout: TextIO | None = None,
    ) -> None:
        self._stdin = stdin if stdin is not None else sys.stdin
        self._stdout = stdout if stdout is not None else sys.stdout
        self._write_lock = threading.Lock()
        self._state_lock = threading.Lock()
        self._started_at = time.monotonic()
        self._initialized = False
        self._shutting_down = False
        self._active_operation_id: str | None = None
        self._active_meta: dict[str, object] = {}
        self._cancelled_operations: set[str] = set()
        self._client_info: dict[str, object] = {}
        self._stt = FasterWhisperProvider()
        self._whisper_cpp = WhisperCppProvider(models_dir=self._stt.models_dir)
        self._model_manager = ModelManager(models_dir=self._stt.models_dir)
        self._recorder = SoundDeviceRecorder(
            on_level=self._on_audio_level,
            on_soft_limit=self._on_soft_limit,
            on_hard_limit=self._on_hard_limit,
            on_error=self._on_audio_error,
        )

    def _emit(self, message: ResponseEnvelope | EventEnvelope, *, non_blocking: bool = False) -> bool:
        line = message.to_json_line()
        if non_blocking:
            if not self._write_lock.acquire(blocking=False):
                return False
        else:
            self._write_lock.acquire()
        try:
            self._stdout.write(line + "\n")
            self._stdout.flush()
            return True
        finally:
            self._write_lock.release()

    def emit_event(
        self,
        event: EventName,
        payload: dict[str, object],
        operation_id: str | None = None,
        *,
        non_blocking: bool = False,
    ) -> None:
        self._emit(
            EventEnvelope(event=event, payload=payload, operation_id=operation_id),
            non_blocking=non_blocking,
        )

    def _uptime_ms(self) -> int:
        return int((time.monotonic() - self._started_at) * 1000)

    def _is_cancelled(self, op_id: str) -> bool:
        with self._state_lock:
            return op_id in self._cancelled_operations

    def _on_audio_level(self, levels: AudioLevels) -> None:
        with self._state_lock:
            op_id = self._active_operation_id
        if not op_id:
            return
        self.emit_event(
            EventName.AUDIO_LEVEL,
            {
                "operation_id": op_id,
                "rms": levels.rms,
                "peak": levels.peak,
                "elapsed_ms": levels.elapsed_ms,
                "is_speech": levels.is_speech,
            },
            operation_id=op_id,
            non_blocking=True,
        )

    def _on_soft_limit(self, elapsed_ms: int) -> None:
        with self._state_lock:
            op_id = self._active_operation_id
        if not op_id:
            return
        self.emit_event(
            EventName.RECORDING_WARNING,
            {
                "operation_id": op_id,
                "code": "SOFT_LIMIT_REACHED",
                "message": "Soft recording limit reached. Recording continues until stopped or hard limit.",
                "elapsed_ms": elapsed_ms,
            },
            operation_id=op_id,
        )

    def _on_hard_limit(self) -> None:
        with self._state_lock:
            op_id = self._active_operation_id
        if not op_id or not self._recorder.is_recording:
            return
        self.emit_event(
            EventName.RECORDING_WARNING,
            {
                "operation_id": op_id,
                "code": "RECORDING_LIMIT_REACHED",
                "message": "Hard recording limit reached. Stopping and processing captured audio.",
            },
            operation_id=op_id,
        )
        self._stop_and_transcribe(op_id)

    def _on_audio_error(self, message: str) -> None:
        with self._state_lock:
            op_id = self._active_operation_id
        self.emit_event(
            EventName.ENGINE_ERROR,
            {
                "code": ErrorCode.AUDIO_DEVICE_ERROR.value,
                "message": message,
                "recoverable": True,
            },
            operation_id=op_id,
        )

    def handle_line(self, raw_line: str) -> ResponseEnvelope | None:
        stripped = raw_line.strip()
        if not stripped:
            return None

        try:
            data = json.loads(stripped)
        except json.JSONDecodeError as exc:
            return error_response(
                "unknown",
                ErrorCode.PROTOCOL_ERROR,
                f"Invalid JSON input: {exc.msg}",
                recoverable=True,
            )

        if not isinstance(data, dict):
            return error_response(
                "unknown",
                ErrorCode.PROTOCOL_ERROR,
                "IPC message must be a JSON object",
                recoverable=True,
            )

        raw_id = data.get("id")
        request_id = raw_id if isinstance(raw_id, str) and raw_id else "unknown"

        try:
            req = RequestEnvelope.model_validate(data)
        except ValidationError as exc:
            return error_response(
                request_id,
                ErrorCode.PROTOCOL_ERROR,
                "Invalid IPC request envelope",
                recoverable=True,
                details={"errors": exc.errors()},
            )

        if req.protocol_version != PROTOCOL_VERSION:
            return error_response(
                req.id,
                ErrorCode.VERSION_MISMATCH,
                (
                    f"Unsupported protocol version '{req.protocol_version}'. "
                    f"Expected '{PROTOCOL_VERSION}'."
                ),
                recoverable=False,
            )

        return self.dispatch(req)

    def dispatch(self, req: RequestEnvelope) -> ResponseEnvelope:
        try:
            method = RequestMethod(req.method)
        except ValueError:
            return error_response(
                req.id,
                ErrorCode.UNKNOWN_METHOD,
                f"Unknown IPC method: {req.method}",
                recoverable=True,
            )

        if method == RequestMethod.ENGINE_INIT:
            return self._handle_init(req)
        if method == RequestMethod.ENGINE_HEALTH:
            return self._handle_health(req)
        if method == RequestMethod.ENGINE_SHUTDOWN:
            return self._handle_shutdown(req)
        if method == RequestMethod.OPERATION_CANCEL:
            return self._handle_cancel(req)

        if not self._initialized:
            return error_response(
                req.id,
                ErrorCode.NOT_INITIALIZED,
                "Engine must be initialized with engine.init before calling this method.",
                recoverable=True,
            )

        if method == RequestMethod.AUDIO_LIST_DEVICES:
            return self._handle_list_devices(req)
        if method == RequestMethod.RECORDING_START:
            return self._handle_recording_start(req)
        if method == RequestMethod.RECORDING_STOP:
            return self._handle_recording_stop(req)
        if method == RequestMethod.MODEL_LOAD:
            return self._handle_model_load(req)
        if method == RequestMethod.MODEL_UNLOAD:
            self._stt.unload()
            return ok_response(req.id, {"unloaded": True})
        if method == RequestMethod.MODEL_LIST:
            return self._handle_model_list(req)
        if method == RequestMethod.MODEL_DOWNLOAD:
            return self._handle_model_download(req)
        if method == RequestMethod.MODEL_DOWNLOAD_CANCEL:
            return self._handle_model_download_cancel(req)
        if method == RequestMethod.MODEL_DELETE:
            return self._handle_model_delete(req)
        if method == RequestMethod.PROVIDER_TEST:
            return self._handle_provider_test(req)
        if method == RequestMethod.ENHANCEMENT_ENHANCE:
            return self._handle_enhancement_enhance(req)
        if method == RequestMethod.TRANSFORM_RUN:
            return self._handle_transform_run(req)

        return error_response(
            req.id,
            ErrorCode.PROVIDER_UNAVAILABLE,
            f"Method '{method.value}' is not yet implemented in Phase 2.",
            recoverable=False,
        )

    def _handle_init(self, req: RequestEnvelope) -> ResponseEnvelope:
        client_version = req.params.get("client_version")
        platform = req.params.get("platform")
        arch = req.params.get("arch")
        if not all(isinstance(v, str) and v for v in (client_version, platform, arch)):
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "engine.init requires non-empty string fields: client_version, platform, arch",
                recoverable=True,
            )

        models_dir = req.params.get("models_dir")
        if isinstance(models_dir, str) and models_dir:
            self._stt.models_dir = Path(models_dir)
            self._model_manager.set_models_dir(Path(models_dir))

        self._client_info = {
            "client_version": client_version,
            "platform": platform,
            "arch": arch,
        }
        self._initialized = True
        logger.info("Initialized JusYap engine v%s for %s/%s", __version__, platform, arch)

        self.emit_event(
            EventName.ENGINE_READY,
            {
                "engine_version": __version__,
                "protocol_version": PROTOCOL_VERSION,
            },
        )

        return ok_response(
            req.id,
            {
                "engine_version": __version__,
                "protocol_version": PROTOCOL_VERSION,
                "status": "ready",
            },
        )

    def _handle_health(self, req: RequestEnvelope) -> ResponseEnvelope:
        with self._state_lock:
            active_op = self._active_operation_id
            shutting_down = self._shutting_down
        status = "shutting_down" if shutting_down else ("busy" if active_op else "ready")
        return ok_response(
            req.id,
            {
                "status": status,
                "engine_version": __version__,
                "protocol_version": PROTOCOL_VERSION,
                "uptime_ms": self._uptime_ms(),
                "active_operation_id": active_op,
                "loaded_model_id": self._stt.loaded_model_id,
                "audio_backend": "sounddevice",
            },
        )

    def _handle_list_devices(self, req: RequestEnvelope) -> ResponseEnvelope:
        try:
            devices = [asdict(d) for d in list_input_devices()]
        except AudioCaptureError as exc:
            return error_response(
                req.id,
                ErrorCode.AUDIO_DEVICE_ERROR,
                str(exc),
                recoverable=True,
            )
        return ok_response(req.id, {"devices": devices})

    def _handle_model_load(self, req: RequestEnvelope) -> ResponseEnvelope:
        model_id = req.params.get("model_id", "base")
        allow_download = bool(req.params.get("allow_download", False))
        if not isinstance(model_id, str) or not model_id:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "model.load requires string 'model_id'",
                recoverable=True,
            )
        ggml_path = self._model_manager.ggml_model_path(model_id)
        if ggml_path and ggml_path.is_file() and self._whisper_cpp.resolved_binary():
            try:
                self._whisper_cpp.load(model_id, ggml_path)
            except Exception as exc:
                return error_response(
                    req.id,
                    ErrorCode.MODEL_LOAD_FAILED,
                    f"Failed to load whisper.cpp model '{model_id}': {exc}",
                )
            self.emit_event(
                EventName.MODEL_LOADED,
                {"provider_id": self._whisper_cpp.provider_id, "model_id": model_id},
            )
            return ok_response(
                req.id, {"provider_id": self._whisper_cpp.provider_id, "model_id": model_id}
            )

        if not self._stt.is_available():
            return error_response(
                req.id,
                ErrorCode.MODEL_NOT_INSTALLED,
                f"Local model '{model_id}' is not downloaded yet. Click Download in Settings → Transcription.",
                recoverable=True,
            )
        try:
            self._stt.load(model_id, local_files_only=not allow_download)
        except Exception as exc:
            code = (
                ErrorCode.MODEL_NOT_INSTALLED
                if not allow_download
                else ErrorCode.MODEL_LOAD_FAILED
            )
            return error_response(req.id, code, f"Failed to load model '{model_id}': {exc}")

        self.emit_event(
            EventName.MODEL_LOADED,
            {"provider_id": self._stt.provider_id, "model_id": model_id},
        )
        return ok_response(req.id, {"provider_id": self._stt.provider_id, "model_id": model_id})

    def _handle_model_list(self, req: RequestEnvelope) -> ResponseEnvelope:
        custom_dir = req.params.get("models_dir")
        if isinstance(custom_dir, str) and custom_dir:
            self._model_manager.set_models_dir(Path(custom_dir))
            self._stt.models_dir = Path(custom_dir)
            self._whisper_cpp.models_dir = Path(custom_dir)
        data = self._model_manager.list_models()
        data["providers"] = list_transcription_providers(self._stt, self._whisper_cpp)
        data["enhancement_providers"] = list_enhancement_provider_specs()
        return ok_response(req.id, data)

    def _handle_model_download(self, req: RequestEnvelope) -> ResponseEnvelope:
        model_id = req.params.get("model_id")
        consent = bool(req.params.get("user_consent", False))
        if not isinstance(model_id, str) or not model_id:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "model.download requires non-empty string 'model_id'",
                recoverable=True,
            )
        if not consent:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "Explicit user_consent=true is required before downloading local models.",
                recoverable=True,
            )

        def _worker() -> None:
            try:
                self._model_manager.download_model(
                    model_id,
                    on_progress=lambda payload: self.emit_event(
                        EventName.MODEL_DOWNLOAD_PROGRESS, payload
                    ),
                )
            except Exception as exc:
                logger.warning("Model download failed for '%s': %s", model_id, exc)
                # Do NOT emit global `engine.error`: a failed model download should stay
                # scoped to Transcription → Local Models instead of turning General/Voice red.

        threading.Thread(target=_worker, name=f"jusyap-dl-{model_id}", daemon=True).start()
        return ok_response(req.id, {"model_id": model_id, "started": True})

    def _handle_model_download_cancel(self, req: RequestEnvelope) -> ResponseEnvelope:
        model_id = req.params.get("model_id")
        if not isinstance(model_id, str) or not model_id:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "model.download.cancel requires string 'model_id'",
                recoverable=True,
            )
        cancelled = self._model_manager.cancel_download(model_id)
        return ok_response(req.id, {"model_id": model_id, "cancelled": cancelled})

    def _handle_model_delete(self, req: RequestEnvelope) -> ResponseEnvelope:
        model_id = req.params.get("model_id")
        if not isinstance(model_id, str) or not model_id:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "model.delete requires string 'model_id'",
                recoverable=True,
            )
        if self._stt.loaded_model_id == model_id:
            self._stt.unload()
        if self._whisper_cpp.loaded_model_id == model_id:
            self._whisper_cpp.unload()
        try:
            deleted = self._model_manager.delete_model(model_id)
        except ValueError as exc:
            return error_response(req.id, ErrorCode.INVALID_PARAMS, str(exc), recoverable=True)
        return ok_response(req.id, {"model_id": model_id, "deleted": deleted})

    def _handle_provider_test(self, req: RequestEnvelope) -> ResponseEnvelope:
        provider_id = req.params.get("provider_id")
        api_key = req.params.get("api_key")
        key_str = api_key if isinstance(api_key, str) else None
        if provider_id == "faster_whisper":
            ok = self._stt.is_available()
            return ok_response(
                req.id,
                {
                    "ok": ok,
                    "provider_id": provider_id,
                    "message": "faster-whisper is installed and ready."
                    if ok
                    else "faster-whisper is not installed.",
                },
            )
        if provider_id == "openai_whisper":
            result = make_openai_whisper_provider().test_connection(api_key=key_str)
            result["provider_id"] = provider_id
            return ok_response(req.id, result)
        if provider_id == "groq_whisper":
            result = make_groq_whisper_provider().test_connection(api_key=key_str)
            result["provider_id"] = provider_id
            return ok_response(req.id, result)
        if provider_id == "whisper_cpp":
            ok = self._whisper_cpp.is_available()
            return ok_response(
                req.id,
                {
                    "ok": ok,
                    "provider_id": provider_id,
                    "message": "whisper.cpp runtime is installed and ready."
                    if ok
                    else "whisper.cpp runtime is not downloaded yet — click Download on any local model below.",
                },
            )
        if provider_id in ("groq", "openai", "gemini", "anthropic", "ollama", "openai_compatible"):
            base_url = req.params.get("base_url")
            model_id = req.params.get("model_id")
            result = test_enhancement_provider(
                provider_id,
                api_key=key_str,
                base_url=base_url if isinstance(base_url, str) and base_url else None,
                model_id=model_id if isinstance(model_id, str) and model_id else None,
            )
            return ok_response(req.id, result)
        return error_response(
            req.id,
            ErrorCode.INVALID_PARAMS,
            f"Unknown provider '{provider_id}'",
            recoverable=True,
        )

    def _handle_enhancement_enhance(self, req: RequestEnvelope) -> ResponseEnvelope:
        op_id = req.params.get("operation_id")
        transcript = req.params.get("transcript")
        primary_provider = req.params.get("provider_id")
        mode_raw = req.params.get("writing_mode", "smart")

        if not all(isinstance(v, str) and v for v in (op_id, primary_provider)):
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "enhancement.enhance requires non-empty string 'operation_id' and 'provider_id'",
                recoverable=True,
            )
        if not isinstance(transcript, str):
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "enhancement.enhance requires string 'transcript'",
                recoverable=True,
            )
        try:
            writing_mode = WritingMode(str(mode_raw))
        except ValueError:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                f"Unsupported writing_mode '{mode_raw}'",
                recoverable=True,
            )

        if self._is_cancelled(op_id):
            return error_response(req.id, ErrorCode.CANCELLED, "Operation cancelled.", recoverable=True)

        primary_model = req.params.get("model_id")
        primary_key = req.params.get("api_key")
        primary_url = req.params.get("base_url")
        fallback_provider = req.params.get("fallback_provider_id")
        fallback_model = req.params.get("fallback_model_id")
        fallback_key = req.params.get("fallback_api_key")
        fallback_url = req.params.get("fallback_base_url")
        output_lang = req.params.get("output_language")
        app_name = req.params.get("app_name")
        dict_entries = parse_dictionary_entries(req.params.get("dictionary_entries"))

        self.emit_event(
            EventName.ENHANCEMENT_STARTED,
            {
                "operation_id": op_id,
                "provider_id": primary_provider,
                "model_id": primary_model or "recommended",
                "writing_mode": writing_mode.value,
            },
            operation_id=op_id,
        )

        enh_req = EnhancementRequest(
            operation_id=op_id,
            transcript=transcript,
            writing_mode=writing_mode,
            output_language=output_lang if isinstance(output_lang, str) else None,
            app_name=app_name if isinstance(app_name, str) else None,
        )
        try:
            res = enhance_with_explicit_fallback(
                enh_req,
                primary_provider=primary_provider,
                primary_model=primary_model if isinstance(primary_model, str) and primary_model else None,
                primary_api_key=primary_key if isinstance(primary_key, str) else None,
                primary_base_url=primary_url if isinstance(primary_url, str) and primary_url else None,
                fallback_provider=fallback_provider if isinstance(fallback_provider, str) and fallback_provider else None,
                fallback_model=fallback_model if isinstance(fallback_model, str) and fallback_model else None,
                fallback_api_key=fallback_key if isinstance(fallback_key, str) else None,
                fallback_base_url=fallback_url if isinstance(fallback_url, str) and fallback_url else None,
                dictionary_entries=dict_entries,
            )
        except Exception as exc:
            # Always preserve original transcript in error details so text is never lost.
            return error_response(
                req.id,
                ErrorCode.ENHANCEMENT_FAILED,
                str(exc),
                recoverable=True,
                details={"original_text": transcript},
            )

        payload = {
            "operation_id": op_id,
            "original_text": res.original_text,
            "enhanced_text": res.enhanced_text,
            "provider_id": res.provider_id,
            "model_id": res.model_id,
            "writing_mode": res.writing_mode.value,
            "used_fallback": res.used_fallback,
        }
        self.emit_event(EventName.ENHANCEMENT_COMPLETED, payload, operation_id=op_id)
        return ok_response(req.id, payload)

    def _handle_transform_run(self, req: RequestEnvelope) -> ResponseEnvelope:
        op_id = req.params.get("operation_id")
        selected_text = req.params.get("selected_text")
        instruction = req.params.get("instruction")
        primary_provider = req.params.get("provider_id")
        mode_raw = req.params.get("writing_mode", "smart")

        if not all(isinstance(v, str) and v for v in (op_id, primary_provider)):
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "transform.run requires non-empty string 'operation_id' and 'provider_id'",
                recoverable=True,
            )
        if not isinstance(selected_text, str) or not selected_text.strip():
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "transform.run requires non-empty string 'selected_text'",
                recoverable=True,
            )
        if not isinstance(instruction, str) or not instruction.strip():
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "transform.run requires non-empty string 'instruction'",
                recoverable=True,
            )
        try:
            writing_mode = WritingMode(str(mode_raw))
        except ValueError:
            writing_mode = WritingMode.SMART

        if self._is_cancelled(op_id):
            return error_response(req.id, ErrorCode.CANCELLED, "Operation cancelled.", recoverable=True)

        primary_model = req.params.get("model_id")
        primary_key = req.params.get("api_key")
        primary_url = req.params.get("base_url")
        fallback_provider = req.params.get("fallback_provider_id")
        fallback_model = req.params.get("fallback_model_id")
        fallback_key = req.params.get("fallback_api_key")
        fallback_url = req.params.get("fallback_base_url")
        output_lang = req.params.get("output_language")
        dict_entries = parse_dictionary_entries(req.params.get("dictionary_entries"))

        t_req = TransformRequest(
            operation_id=op_id,
            selected_text=selected_text,
            instruction=instruction,
            writing_mode=writing_mode,
            output_language=output_lang if isinstance(output_lang, str) else None,
        )
        try:
            res = transform_with_explicit_fallback(
                t_req,
                primary_provider=primary_provider,
                primary_model=primary_model if isinstance(primary_model, str) and primary_model else None,
                primary_api_key=primary_key if isinstance(primary_key, str) else None,
                primary_base_url=primary_url if isinstance(primary_url, str) and primary_url else None,
                fallback_provider=fallback_provider if isinstance(fallback_provider, str) and fallback_provider else None,
                fallback_model=fallback_model if isinstance(fallback_model, str) and fallback_model else None,
                fallback_api_key=fallback_key if isinstance(fallback_key, str) else None,
                fallback_base_url=fallback_url if isinstance(fallback_url, str) and fallback_url else None,
                dictionary_entries=dict_entries,
            )
        except Exception as exc:
            return error_response(
                req.id,
                ErrorCode.ENHANCEMENT_FAILED,
                str(exc),
                recoverable=True,
                details={"original_text": selected_text},
            )

        return ok_response(
            req.id,
            {
                "operation_id": op_id,
                "original_text": res.original_text,
                "instruction": res.instruction,
                "transformed_text": res.transformed_text,
                "provider_id": res.provider_id,
                "model_id": res.model_id,
                "used_fallback": res.used_fallback,
                "is_deletion": res.is_deletion,
            },
        )

    def _handle_recording_start(self, req: RequestEnvelope) -> ResponseEnvelope:
        op_id = req.params.get("operation_id")
        if not isinstance(op_id, str) or not op_id:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "recording.start requires non-empty string 'operation_id'",
                recoverable=True,
            )

        with self._state_lock:
            if self._active_operation_id is not None:
                return error_response(
                    req.id,
                    ErrorCode.BUSY,
                    f"Operation '{self._active_operation_id}' is already active.",
                    recoverable=True,
                )

        device_id = req.params.get("device_id")
        soft_limit = int(req.params.get("soft_limit_seconds", DEFAULT_SOFT_LIMIT_SECONDS))
        hard_limit = int(req.params.get("hard_limit_seconds", DEFAULT_HARD_LIMIT_SECONDS))
        spoken_lang = req.params.get("spoken_language")
        output_lang = req.params.get("output_language")
        writing_mode = req.params.get("writing_mode", "smart")
        stt_provider = req.params.get("transcription_provider", "groq_whisper")
        stt_api_key = req.params.get("transcription_api_key")
        enh_enabled = bool(req.params.get("enhancement_enabled", False))
        enh_provider = req.params.get("enhancement_provider", "groq")
        enh_api_key = req.params.get("enhancement_api_key")
        enh_fb_provider = req.params.get("enhancement_fallback_provider")
        enh_fb_api_key = req.params.get("enhancement_fallback_api_key")
        dict_entries = parse_dictionary_entries(req.params.get("dictionary_entries"))
        purpose = str(req.params.get("purpose", "dictation"))
        app_context = req.params.get("app_context")
        app_name = app_context.get("app_name") if isinstance(app_context, dict) else None

        try:
            self._recorder.start(
                device_id=device_id if isinstance(device_id, str) else None,
                sample_rate_hz=DEFAULT_SAMPLE_RATE_HZ,
                soft_limit_seconds=soft_limit,
                hard_limit_seconds=hard_limit,
            )
        except AudioCaptureError as exc:
            return error_response(
                req.id,
                ErrorCode.AUDIO_DEVICE_ERROR,
                str(exc),
                recoverable=True,
            )

        with self._state_lock:
            self._active_operation_id = op_id
            self._cancelled_operations.discard(op_id)
            self._active_meta = {
                "spoken_language": spoken_lang if isinstance(spoken_lang, str) else "auto",
                "output_language": output_lang if isinstance(output_lang, str) else "auto",
                "writing_mode": writing_mode if isinstance(writing_mode, str) else "smart",
                "transcription_provider": stt_provider if isinstance(stt_provider, str) else "groq_whisper",
                "transcription_api_key": stt_api_key if isinstance(stt_api_key, str) else None,
                "enhancement_enabled": enh_enabled,
                "enhancement_provider": enh_provider if isinstance(enh_provider, str) else "groq",
                "enhancement_api_key": enh_api_key if isinstance(enh_api_key, str) else None,
                "enhancement_fallback_provider": enh_fb_provider if isinstance(enh_fb_provider, str) and enh_fb_provider else None,
                "enhancement_fallback_api_key": enh_fb_api_key if isinstance(enh_fb_api_key, str) else None,
                "dictionary_entries": dict_entries,
                "purpose": purpose,
                "app_name": app_name if isinstance(app_name, str) else None,
            }

        self.emit_event(
            EventName.RECORDING_STARTED,
            {
                "operation_id": op_id,
                "device_id": device_id,
                "sample_rate_hz": DEFAULT_SAMPLE_RATE_HZ,
                "writing_mode": writing_mode if isinstance(writing_mode, str) else "smart",
            },
            operation_id=op_id,
        )
        return ok_response(req.id, {"operation_id": op_id, "recording": True})

    def _handle_recording_stop(self, req: RequestEnvelope) -> ResponseEnvelope:
        op_id = req.params.get("operation_id")
        if not isinstance(op_id, str) or not op_id:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "recording.stop requires non-empty string 'operation_id'",
                recoverable=True,
            )

        with self._state_lock:
            if self._active_operation_id != op_id:
                return error_response(
                    req.id,
                    ErrorCode.INVALID_PARAMS,
                    f"Operation '{op_id}' is not the active recording.",
                    recoverable=True,
                )

        self._stop_and_transcribe(op_id)
        return ok_response(req.id, {"operation_id": op_id, "stopping": True})

    def _stop_and_transcribe(self, op_id: str) -> None:
        pcm16 = self._recorder.stop()
        with self._state_lock:
            meta = dict(self._active_meta)

        self.emit_event(
            EventName.RECORDING_STOPPED,
            {"operation_id": op_id, "bytes_captured": len(pcm16)},
            operation_id=op_id,
        )

        if self._is_cancelled(op_id):
            with self._state_lock:
                if self._active_operation_id == op_id:
                    self._active_operation_id = None
            return

        worker = threading.Thread(
            target=self._run_transcription,
            args=(op_id, pcm16, meta),
            name=f"jusyap-stt-{op_id}",
            daemon=True,
        )
        worker.start()

    def _run_transcription(
        self,
        op_id: str,
        pcm16: bytes,
        meta: dict[str, object],
    ) -> None:
        try:
            if self._is_cancelled(op_id):
                return

            provider_id = str(meta.get("transcription_provider", "groq_whisper"))
            api_key = meta.get("transcription_api_key")
            api_key_str = api_key if isinstance(api_key, str) and api_key.strip() else None

            if not pcm16:
                self.emit_event(
                    EventName.TRANSCRIPTION_COMPLETED,
                    {
                        "operation_id": op_id,
                        "transcript": "",
                        "detected_language": None,
                        "provider_id": provider_id,
                        "model_id": "",
                        "duration_ms": 0,
                    },
                    operation_id=op_id,
                )
                return

            trimmed = trim_silence_pcm16(pcm16, sample_rate_hz=DEFAULT_SAMPLE_RATE_HZ)
            if not trimmed:
                # Never drop soft-spoken recordings >= 0.25s (laptop mics can sit below 0.002 RMS).
                if len(pcm16) >= DEFAULT_SAMPLE_RATE_HZ // 2:
                    logger.info(
                        "Audio RMS low for '%s'; keeping raw %d bytes instead of dropping",
                        op_id,
                        len(pcm16),
                    )
                    trimmed = pcm16
                else:
                    logger.info("Empty/too-short silence for '%s'; emitting empty completion", op_id)
                    self.emit_event(
                        EventName.TRANSCRIPTION_COMPLETED,
                        {
                            "operation_id": op_id,
                            "transcript": "",
                            "detected_language": None,
                            "provider_id": provider_id,
                            "model_id": "",
                            "duration_ms": 0,
                        },
                        operation_id=op_id,
                    )
                    return

            raw_levels = compute_pcm16_levels(trimmed, speech_rms_threshold=0.002)
            # Remove DC offset and gently boost quiet laptop mics before STT.
            prepared = normalize_speech_pcm16(trimmed)

            req = TranscriptionRequest(
                operation_id=op_id,
                pcm16_audio=prepared,
                sample_rate_hz=DEFAULT_SAMPLE_RATE_HZ,
                spoken_language=str(meta.get("spoken_language", "auto")),
                output_language=str(meta.get("output_language", "auto")),
            )

            writing_mode_hint = str(meta.get("writing_mode", "smart"))
            purpose = str(meta.get("purpose", "dictation"))
            raw_dict = meta.get("dictionary_entries")
            dict_entries = raw_dict if isinstance(raw_dict, list) else []
            # Stage 1 (Pre-STT): concise budgeted vocabulary hint for Whisper-compatible providers.
            whisper_prompt = compose_stt_prompt(
                writing_mode=writing_mode_hint,
                entries=dict_entries,
            )

            self.emit_event(
                EventName.TRANSCRIPTION_PROGRESS,
                {
                    "operation_id": op_id,
                    "chunk_index": 0,
                    "total_chunks": 1,
                    "percent": 15.0,
                    "is_live": False,
                },
                operation_id=op_id,
            )

            if provider_id == "groq_whisper":
                if not api_key_str:
                    raise PermissionError(
                        "Groq API key is missing. Add it in Settings → AI Models."
                    )
                # Use full whisper-large-v3 for multilingual/non-English accuracy,
                # turbo for ultra-fast English dictation.
                spoken_hint = str(meta.get("spoken_language", "auto"))
                groq_model = (
                    "whisper-large-v3-turbo"
                    if spoken_hint == "en"
                    else "whisper-large-v3"
                )
                logger.info(
                    "Transcribing %d bytes (trimmed from %d) via Groq Whisper (%s)",
                    len(trimmed),
                    len(pcm16),
                    groq_model,
                )
                result = make_groq_whisper_provider(api_key=api_key_str).transcribe(
                    req,
                    model_id=groq_model,
                    prompt=whisper_prompt,
                    temperature=0.0,
                )
            elif provider_id == "openai_whisper":
                if not api_key_str:
                    raise PermissionError(
                        "OpenAI API key is missing. Add it in Settings → AI Models."
                    )
                logger.info("Transcribing %d bytes via OpenAI Whisper", len(trimmed))
                result = make_openai_whisper_provider(api_key=api_key_str).transcribe(
                    req,
                    prompt=whisper_prompt,
                    temperature=0.0,
                )
            elif provider_id == "whisper_cpp":
                if not self._whisper_cpp.model_path or not self._whisper_cpp.model_path.is_file():
                    # Auto-select the first installed GGML model if user switched provider directly.
                    listing = self._model_manager.list_models()
                    for item in listing.get("models", []):
                        if item.get("installed") and item.get("provider_id") == "whisper_cpp":
                            candidate_path = self._model_manager.ggml_model_path(
                                str(item["model_id"])
                            )
                            if candidate_path and candidate_path.is_file():
                                self._whisper_cpp.load(str(item["model_id"]), candidate_path)
                                break
                if not self._whisper_cpp.is_available():
                    self.emit_event(
                        EventName.ENGINE_ERROR,
                        {
                            "code": ErrorCode.PROVIDER_UNAVAILABLE.value,
                            "message": "whisper.cpp runtime is not installed. Download a local model in Settings → Transcription.",
                            "recoverable": True,
                        },
                        operation_id=op_id,
                    )
                    return

                def _wcpp_progress(chunk_idx: int, total: int, percent: float) -> None:
                    self.emit_event(
                        EventName.TRANSCRIPTION_PROGRESS,
                        {
                            "operation_id": op_id,
                            "chunk_index": chunk_idx,
                            "total_chunks": total,
                            "percent": percent,
                            "is_live": False,
                        },
                        operation_id=op_id,
                    )

                result = self._whisper_cpp.transcribe(
                    req,
                    prompt=whisper_prompt,
                    is_cancelled=lambda: self._is_cancelled(op_id),
                    on_progress=_wcpp_progress,
                )
            else:
                if not self._stt.is_available():
                    self.emit_event(
                        EventName.ENGINE_ERROR,
                        {
                            "code": ErrorCode.PROVIDER_UNAVAILABLE.value,
                            "message": "Local transcription engine 'faster-whisper' is not installed. Use 'whisper.cpp (Local)' after downloading a model.",
                            "recoverable": True,
                        },
                        operation_id=op_id,
                    )
                    return

                def _progress(chunk_idx: int, total: int, percent: float) -> None:
                    self.emit_event(
                        EventName.TRANSCRIPTION_PROGRESS,
                        {
                            "operation_id": op_id,
                            "chunk_index": chunk_idx,
                            "total_chunks": total,
                            "percent": percent,
                            "is_live": False,
                        },
                        operation_id=op_id,
                    )

                result = self._stt.transcribe(
                    req,
                    prompt=whisper_prompt,
                    is_cancelled=lambda: self._is_cancelled(op_id),
                    on_progress=_progress,
                )

            if self._is_cancelled(op_id):
                logger.info("Operation '%s' was cancelled before emitting transcript", op_id)
                return

            cleaned_transcript = filter_whisper_hallucination(
                result.transcript,
                audio_peak=raw_levels.peak,
            )
            # Stage 2 (Post-STT): deterministic boundary-safe dictionary replacement.
            # Runs even when AI enhancement is disabled or fails.
            if dict_entries and cleaned_transcript:
                cleaned_transcript = apply_dictionary(
                    cleaned_transcript,
                    dict_entries,
                    writing_mode=writing_mode_hint,
                )

            logger.info(
                "STT completed for '%s': provider=%s model=%s chars=%d ms=%d peak=%.4f",
                op_id,
                result.provider_id,
                result.model_id,
                len(cleaned_transcript),
                result.duration_ms,
                raw_levels.peak,
            )

            self.emit_event(
                EventName.TRANSCRIPTION_COMPLETED,
                {
                    "operation_id": op_id,
                    "transcript": cleaned_transcript,
                    "detected_language": result.detected_language,
                    "provider_id": result.provider_id,
                    "model_id": result.model_id,
                    "duration_ms": result.duration_ms,
                },
                operation_id=op_id,
            )

            final_text = cleaned_transcript.strip()
            if not final_text:
                logger.info("Empty transcript for '%s'; skipping insertion", op_id)
                return

            if self._is_cancelled(op_id):
                return

            # Voice instruction mode: return the transcribed instruction without dictation
            # enhancement or auto-insertion into the active app.
            if purpose == "transform_instruction":
                logger.info("Instruction transcription completed for '%s' (chars=%d)", op_id, len(final_text))
                return

            writing_mode_str = str(meta.get("writing_mode", "smart"))
            enh_enabled = bool(meta.get("enhancement_enabled", False))
            enh_provider = str(meta.get("enhancement_provider", "groq"))
            enh_key = meta.get("enhancement_api_key")
            enh_key_str = enh_key if isinstance(enh_key, str) and enh_key.strip() else None
            enh_fb_provider = meta.get("enhancement_fallback_provider")
            enh_fb_provider_str = enh_fb_provider if isinstance(enh_fb_provider, str) and enh_fb_provider.strip() else None
            enh_fb_key = meta.get("enhancement_fallback_api_key")
            enh_fb_key_str = enh_fb_key if isinstance(enh_fb_key, str) and enh_fb_key.strip() else None

            if enh_enabled and (enh_provider == "ollama" or enh_key_str):
                try:
                    wm = WritingMode(writing_mode_str)
                    self.emit_event(
                        EventName.ENHANCEMENT_STARTED,
                        {
                            "operation_id": op_id,
                            "provider_id": enh_provider,
                            "model_id": "recommended",
                            "writing_mode": wm.value,
                        },
                        operation_id=op_id,
                    )
                    enh_res = enhance_with_explicit_fallback(
                        EnhancementRequest(
                            operation_id=op_id,
                            transcript=final_text,
                            writing_mode=wm,
                            output_language=str(meta.get("output_language", "auto")),
                            app_name=meta.get("app_name") if isinstance(meta.get("app_name"), str) else None,
                        ),
                        primary_provider=enh_provider,
                        primary_api_key=enh_key_str,
                        fallback_provider=enh_fb_provider_str,
                        fallback_api_key=enh_fb_key_str,
                        dictionary_entries=dict_entries,
                    )
                    # Stage 4 (Post-enhancement safety check): prevent LLM from reverting
                    # preferred terminology while preserving Developer-mode casing safety.
                    final_text = (
                        apply_dictionary(
                            enh_res.enhanced_text,
                            dict_entries,
                            writing_mode=wm.value,
                        )
                        if dict_entries
                        else enh_res.enhanced_text
                    )
                    logger.info(
                        "Enhancement completed for '%s': provider=%s model=%s chars=%d",
                        op_id,
                        enh_res.provider_id,
                        enh_res.model_id,
                        len(final_text),
                    )
                    self.emit_event(
                        EventName.ENHANCEMENT_COMPLETED,
                        {
                            "operation_id": op_id,
                            "original_text": cleaned_transcript,
                            "enhanced_text": final_text,
                            "provider_id": enh_res.provider_id,
                            "model_id": enh_res.model_id,
                            "writing_mode": wm.value,
                            "used_fallback": enh_res.used_fallback,
                        },
                        operation_id=op_id,
                    )
                except Exception as enh_exc:
                    # Preserve original transcript on enhancement failure — never lose user speech.
                    logger.warning("Enhancement failed for '%s', using raw transcript: %s", op_id, enh_exc)
            else:
                logger.info(
                    "Skipping enhancement for '%s' (enabled=%s, provider=%s, has_key=%s)",
                    op_id,
                    enh_enabled,
                    enh_provider,
                    bool(enh_key_str),
                )

            if self._is_cancelled(op_id):
                logger.info("Operation '%s' was cancelled before insertion", op_id)
                return

            logger.info("Emitting insertion.request for '%s' (chars=%d)", op_id, len(final_text))
            self.emit_event(
                EventName.INSERTION_REQUEST,
                {
                    "operation_id": op_id,
                    "text": final_text,
                    "original_text": cleaned_transcript,
                    "writing_mode": writing_mode_str,
                    "preserve_original": True,
                },
                operation_id=op_id,
            )
        except TranscriptionCancelledError:
            logger.info("Transcription cancelled for operation '%s'", op_id)
        except Exception as exc:
            is_missing_model = (
                "LocalEntryNotFoundError" in type(exc).__name__
                or "cannot find an appropriate cached snapshot" in str(exc).lower()
                or "not found" in str(exc).lower()
            )
            if is_missing_model:
                logger.warning("Model '%s' not installed for operation '%s'", self._stt.model_id, op_id)
                code = ErrorCode.MODEL_NOT_INSTALLED.value
                msg = (
                    f"Local model '{self._stt.model_id}' is not downloaded yet. "
                    "Open Settings → Transcription to download a model first."
                )
            else:
                logger.exception("Transcription failed for operation '%s'", op_id)
                code = ErrorCode.TRANSCRIPTION_FAILED.value
                msg = str(exc)
            self.emit_event(
                EventName.ENGINE_ERROR,
                {
                    "code": code,
                    "message": msg,
                    "recoverable": True,
                },
                operation_id=op_id,
            )
        finally:
            # Release audio memory reference immediately.
            del pcm16
            with self._state_lock:
                if self._active_operation_id == op_id:
                    self._active_operation_id = None
                    self._active_meta = {}

    def _handle_cancel(self, req: RequestEnvelope) -> ResponseEnvelope:
        op_id = req.params.get("operation_id")
        if not isinstance(op_id, str) or not op_id:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "operation.cancel requires non-empty string 'operation_id'",
                recoverable=True,
            )

        with self._state_lock:
            self._cancelled_operations.add(op_id)
            was_active = self._active_operation_id == op_id
            if was_active:
                self._active_operation_id = None
                self._active_meta = {}

        if was_active and self._recorder.is_recording:
            self._recorder.cancel()

        self.emit_event(
            EventName.OPERATION_CANCELLED,
            {
                "operation_id": op_id,
                "was_active": was_active,
                "reason": req.params.get("reason", "user_cancelled"),
            },
            operation_id=op_id,
        )
        return ok_response(req.id, {"operation_id": op_id, "cancelled": True})

    def _handle_shutdown(self, req: RequestEnvelope) -> ResponseEnvelope:
        with self._state_lock:
            self._shutting_down = True
            self._active_operation_id = None
            self._active_meta = {}
        if self._recorder.is_recording:
            self._recorder.cancel()
        self._stt.unload()
        logger.info("Shutting down JusYap engine gracefully")
        return ok_response(req.id, {"shutting_down": True})

    def serve_forever(self) -> int:
        logger.info("JusYap engine v%s listening on stdio (IPC v%s)", __version__, PROTOCOL_VERSION)
        for line in self._stdin:
            response = self.handle_line(line)
            if response is not None:
                self._emit(response)
            with self._state_lock:
                if self._shutting_down:
                    break
        return 0
