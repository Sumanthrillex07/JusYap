"""whisper.cpp local provider adapter (MIT license).

Executes an on-demand downloaded or user-installed `whisper-cli` binary against
a GGML `.bin` model. Audio is written strictly to a short-lived temporary WAV file
inside `TemporaryDirectory` and deleted immediately after inference finishes.
"""

from __future__ import annotations

import logging
import os
import shutil
import subprocess
import tempfile
import threading
import time
import wave
from collections.abc import Callable
from pathlib import Path

from jusyap_engine.transcription import TranscriptionRequest, TranscriptionResult
from jusyap_engine.transcription.faster_whisper_provider import (
    TranscriptionCancelledError,
    default_models_dir,
)

logger = logging.getLogger(__name__)

_BINARY_NAMES = ("whisper-cli.exe", "whisper-cli", "whisper-cpp.exe", "whisper-cpp")
_CREATE_NO_WINDOW = 0x08000000


def _write_temp_wav(path: Path, pcm16: bytes, sample_rate_hz: int) -> None:
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sample_rate_hz)
        wf.writeframes(pcm16)


class WhisperCppProvider:
    provider_id = "whisper_cpp"
    kind = "local"
    supports_live_streaming = False

    def __init__(
        self,
        *,
        binary_path: Path | None = None,
        model_path: Path | None = None,
        models_dir: Path | None = None,
    ) -> None:
        self.binary_path = binary_path
        self.model_path = model_path
        self.models_dir = models_dir or default_models_dir()
        self._loaded_model_id: str | None = None
        self._lock = threading.Lock()

    @property
    def loaded_model_id(self) -> str | None:
        return self._loaded_model_id

    def resolved_binary(self) -> str | None:
        if self.binary_path is not None:
            return str(self.binary_path) if self.binary_path.is_file() else None
        bin_dir = self.models_dir / "bin"
        if bin_dir.is_dir():
            for name in _BINARY_NAMES:
                candidate = bin_dir / name
                if candidate.is_file():
                    return str(candidate)
            for candidate in bin_dir.rglob("whisper-cli*"):
                if candidate.is_file() and candidate.suffix.lower() in ("", ".exe"):
                    return str(candidate)
        return shutil.which("whisper-cli") or shutil.which("whisper-cpp")

    def is_available(self) -> bool:
        return self.resolved_binary() is not None and (
            self.model_path is None or self.model_path.is_file()
        )

    def load(self, model_id: str, model_path: Path) -> None:
        if not model_path.is_file():
            raise FileNotFoundError(f"GGML model file not found: {model_path}")
        if not self.resolved_binary():
            raise RuntimeError(
                "whisper.cpp runtime ('whisper-cli') is not installed yet. "
                "Download a local model in Settings → Transcription to install it automatically."
            )
        with self._lock:
            self.model_path = model_path
            self._loaded_model_id = model_id
        logger.info("Activated whisper.cpp model '%s' (%s)", model_id, model_path)

    def unload(self) -> None:
        with self._lock:
            self.model_path = None
            self._loaded_model_id = None

    def transcribe(
        self,
        request: TranscriptionRequest,
        *,
        prompt: str | None = None,
        is_cancelled: Callable[[], bool] | None = None,
        on_progress: Callable[[int, int, float], None] | None = None,
        timeout_seconds: float = 120.0,
    ) -> TranscriptionResult:
        binary = self.resolved_binary()
        if not binary:
            raise RuntimeError(
                "whisper.cpp runtime ('whisper-cli') was not found. "
                "Download a local model in Settings → Transcription first."
            )
        model_path = self.model_path
        if not model_path or not model_path.is_file():
            raise FileNotFoundError(
                "No local GGML model loaded. Click 'Use Model' in Settings → Transcription."
            )
        if not request.pcm16_audio:
            return TranscriptionResult(
                transcript="",
                detected_language=None,
                provider_id=self.provider_id,
                model_id=self._loaded_model_id or model_path.stem,
                duration_ms=0,
            )

        started = time.monotonic()
        if on_progress:
            on_progress(0, 1, 20.0)

        spoken = (request.spoken_language or "auto").strip().lower()
        output = (request.output_language or "auto").strip().lower()
        threads = max(1, min(8, os.cpu_count() or 4))

        with tempfile.TemporaryDirectory(prefix="jusyap-wcpp-") as tmpdir:
            wav_path = Path(tmpdir) / "audio.wav"
            _write_temp_wav(wav_path, request.pcm16_audio, request.sample_rate_hz)

            cmd = [
                binary,
                "-m",
                str(model_path),
                "-f",
                str(wav_path),
                "--no-timestamps",
                "-nt",
                "-t",
                str(threads),
                "-l",
                "auto" if spoken in ("", "auto") else spoken,
            ]
            if output == "en" and spoken not in ("", "en"):
                cmd.append("-tr")
            if prompt and prompt.strip():
                cmd.extend(["--prompt", prompt.strip()])

            creationflags = _CREATE_NO_WINDOW if os.name == "nt" else 0
            bin_cwd = str(Path(binary).parent)
            proc = subprocess.Popen(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                cwd=bin_cwd,
                text=True,
                encoding="utf-8",
                errors="replace",
                creationflags=creationflags,
            )

            deadline = started + timeout_seconds
            while proc.poll() is None:
                if is_cancelled and is_cancelled():
                    proc.terminate()
                    try:
                        proc.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                    raise TranscriptionCancelledError("Transcription cancelled.")
                if time.monotonic() > deadline:
                    proc.kill()
                    raise TimeoutError(f"whisper.cpp timed out after {timeout_seconds:.0f}s.")
                time.sleep(0.08)

            stdout, stderr = proc.communicate()
            if proc.returncode != 0:
                detail = (stderr or stdout or "").strip()[-320:]
                raise RuntimeError(
                    f"whisper.cpp exited with code {proc.returncode}: {detail or 'unknown error'}"
                )

        if on_progress:
            on_progress(0, 1, 100.0)

        transcript = " ".join(line.strip() for line in stdout.splitlines() if line.strip()).strip()
        duration_ms = int((time.monotonic() - started) * 1000)
        return TranscriptionResult(
            transcript=transcript,
            detected_language=None if spoken in ("", "auto") else spoken,
            provider_id=self.provider_id,
            model_id=self._loaded_model_id or model_path.stem,
            duration_ms=duration_ms,
        )
