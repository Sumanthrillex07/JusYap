"""Local Whisper transcription using faster-whisper (CTranslate2, MIT license).

Design guarantees:
- Lazy model loading (never loads until requested).
- Direct in-memory numpy float32 inference (zero temporary audio files on disk).
- Defaults to CPU `int8` quantization for broad Windows/macOS compatibility.
- Checks cancellation flag between chunks and segments.
"""

from __future__ import annotations

import logging
import os
import threading
import time
from collections.abc import Callable
from pathlib import Path

from jusyap_engine.audio.buffer import chunk_pcm16
from jusyap_engine.transcription import TranscriptionRequest, TranscriptionResult

logger = logging.getLogger(__name__)


def default_models_dir() -> Path:
    override = os.environ.get("JUSYAP_MODELS_DIR")
    if override:
        return Path(override)
    if os.name == "nt":
        base = Path(os.environ.get("LOCALAPPDATA", Path.home() / "AppData" / "Local"))
        return base / "JusYap" / "models"
    return Path.home() / ".cache" / "jusyap" / "models"


class TranscriptionCancelledError(RuntimeError):
    """Raised when an active transcription is explicitly cancelled."""


class FasterWhisperProvider:
    provider_id = "faster_whisper"
    kind = "local"
    supports_live_streaming = False

    def __init__(
        self,
        *,
        model_id: str = "base",
        models_dir: Path | None = None,
        compute_type: str = "int8",
        device: str = "cpu",
    ) -> None:
        self.model_id = model_id
        self.models_dir = models_dir or default_models_dir()
        self.compute_type = compute_type
        self.device = device
        self._lock = threading.Lock()
        self._model = None
        self._loaded_model_id: str | None = None

    @property
    def loaded_model_id(self) -> str | None:
        with self._lock:
            return self._loaded_model_id

    def is_available(self) -> bool:
        try:
            import faster_whisper  # noqa: F401

            return True
        except ImportError:
            return False

    def load(self, model_id: str | None = None, *, local_files_only: bool = True) -> None:
        from faster_whisper import WhisperModel

        target = model_id or self.model_id
        with self._lock:
            if self._model is not None and self._loaded_model_id == target:
                return
            self.models_dir.mkdir(parents=True, exist_ok=True)
            logger.info(
                "Loading faster-whisper model '%s' (device=%s, compute=%s, local_only=%s)",
                target,
                self.device,
                self.compute_type,
                local_files_only,
            )
            self._model = WhisperModel(
                target,
                device=self.device,
                compute_type=self.compute_type,
                download_root=str(self.models_dir),
                local_files_only=local_files_only,
            )
            self._loaded_model_id = target
            self.model_id = target

    def unload(self) -> None:
        with self._lock:
            self._model = None
            self._loaded_model_id = None
        logger.info("Unloaded faster-whisper model from memory")

    def transcribe(
        self,
        request: TranscriptionRequest,
        *,
        prompt: str | None = None,
        is_cancelled: Callable[[], bool] | None = None,
        on_progress: Callable[[int, int, float], None] | None = None,
    ) -> TranscriptionResult:
        import numpy as np

        if not request.pcm16_audio:
            return TranscriptionResult(
                transcript="",
                provider_id=self.provider_id,
                model_id=self.model_id,
                detected_language=request.spoken_language,
                duration_ms=0,
            )

        if self._model is None:
            self.load(self.model_id, local_files_only=True)

        chunks = chunk_pcm16(
            request.pcm16_audio,
            sample_rate_hz=request.sample_rate_hz,
            chunk_seconds=30.0,
        )
        total = max(1, len(chunks))
        language = (
            None
            if not request.spoken_language or request.spoken_language == "auto"
            else request.spoken_language
        )
        task = "translate" if request.output_language == "en" and language not in (None, "en") else "transcribe"

        started = time.monotonic()
        texts: list[str] = []
        detected_lang: str | None = None

        for idx, chunk in enumerate(chunks):
            if is_cancelled and is_cancelled():
                raise TranscriptionCancelledError("Transcription cancelled by user.")

            audio_f32 = np.frombuffer(chunk, dtype=np.int16).astype(np.float32) / 32768.0
            with self._lock:
                model = self._model
                if model is None:
                    raise RuntimeError("Transcription model was unloaded during inference.")
                transcribe_kwargs: dict[str, object] = {
                    "language": language,
                    "task": task,
                    "vad_filter": True,
                }
                if prompt and prompt.strip():
                    transcribe_kwargs["initial_prompt"] = prompt.strip()
                segments, info = model.transcribe(audio_f32, **transcribe_kwargs)
                if detected_lang is None:
                    detected_lang = getattr(info, "language", None)
                chunk_parts: list[str] = []
                for seg in segments:
                    if is_cancelled and is_cancelled():
                        raise TranscriptionCancelledError("Transcription cancelled by user.")
                    stripped = seg.text.strip()
                    if stripped:
                        chunk_parts.append(stripped)
                if chunk_parts:
                    texts.append(" ".join(chunk_parts))

            if on_progress:
                on_progress(idx, total, round(((idx + 1) / total) * 100.0, 1))

        duration_ms = int((time.monotonic() - started) * 1000)
        return TranscriptionResult(
            transcript=" ".join(texts).strip(),
            provider_id=self.provider_id,
            model_id=self.model_id,
            detected_language=detected_lang,
            duration_ms=duration_ms,
        )
