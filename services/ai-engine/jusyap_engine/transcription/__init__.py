"""Transcription provider interfaces (Phase 2/3)."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Literal, Protocol


@dataclass(frozen=True, slots=True)
class TranscriptionRequest:
    operation_id: str
    pcm16_audio: bytes
    sample_rate_hz: int
    spoken_language: str | None = None
    output_language: str | None = None
    timeout_seconds: float = 60.0


@dataclass(frozen=True, slots=True)
class TranscriptionResult:
    transcript: str
    provider_id: str
    model_id: str
    detected_language: str | None
    duration_ms: int


class TranscriptionProvider(Protocol):
    """Common contract for local (whisper.cpp, faster-whisper) and cloud providers."""

    provider_id: str
    kind: Literal["local", "cloud"]
    supports_live_streaming: bool

    def is_available(self) -> bool: ...

    def transcribe(self, request: TranscriptionRequest) -> TranscriptionResult: ...
