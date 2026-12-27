"""whisper.cpp local provider adapter (MIT license).

Looks for a user-installed or bundled `whisper-cli` binary and a GGML `.bin` model.
Reports availability honestly without mocking transcripts when binaries are absent.
"""

from __future__ import annotations

import shutil
from pathlib import Path

from jusyap_engine.transcription import TranscriptionRequest, TranscriptionResult


class WhisperCppProvider:
    provider_id = "whisper_cpp"
    kind = "local"
    supports_live_streaming = False

    def __init__(
        self,
        *,
        binary_path: Path | None = None,
        model_path: Path | None = None,
    ) -> None:
        self.binary_path = binary_path
        self.model_path = model_path

    def resolved_binary(self) -> str | None:
        if self.binary_path and self.binary_path.is_file():
            return str(self.binary_path)
        return shutil.which("whisper-cli") or shutil.which("whisper-cpp")

    def is_available(self) -> bool:
        return self.resolved_binary() is not None and (
            self.model_path is None or self.model_path.is_file()
        )

    def transcribe(self, request: TranscriptionRequest) -> TranscriptionResult:
        del request
        binary = self.resolved_binary()
        if not binary:
            raise RuntimeError(
                "whisper.cpp binary ('whisper-cli') was not found. "
                "Use 'faster_whisper' for zero-build local transcription or install whisper-cli."
            )
        if not self.model_path or not self.model_path.is_file():
            raise FileNotFoundError(
                "whisper.cpp requires a local GGML model file (.bin)."
            )
        raise NotImplementedError(
            "whisper.cpp stdin-pipe execution will be enabled once a prebuilt whisper-cli binary is configured."
        )
