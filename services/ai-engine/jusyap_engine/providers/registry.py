"""Transcription provider metadata and registry (zero silent cloud fallbacks)."""

from __future__ import annotations

from dataclasses import asdict, dataclass
from typing import Any

from jusyap_engine.transcription.faster_whisper_provider import FasterWhisperProvider
from jusyap_engine.transcription.whisper_cpp_provider import WhisperCppProvider


@dataclass(frozen=True, slots=True)
class TranscriptionProviderMeta:
    provider_id: str
    display_name: str
    kind: str  # "local" | "cloud"
    supports_live_streaming: bool
    requires_api_key: bool
    license_note: str
    privacy_note: str
    available: bool


def list_transcription_providers(
    faster_whisper: FasterWhisperProvider | None = None,
    whisper_cpp: WhisperCppProvider | None = None,
) -> list[dict[str, Any]]:
    fw = faster_whisper or FasterWhisperProvider()
    wc = whisper_cpp or WhisperCppProvider()

    entries = [
        TranscriptionProviderMeta(
            provider_id="faster_whisper",
            display_name="Faster-Whisper (Local)",
            kind="local",
            supports_live_streaming=False,
            requires_api_key=False,
            license_note="MIT (CTranslate2 + OpenAI Whisper weights)",
            privacy_note="Audio stays on your device.",
            available=fw.is_available(),
        ),
        TranscriptionProviderMeta(
            provider_id="whisper_cpp",
            display_name="whisper.cpp (Local)",
            kind="local",
            supports_live_streaming=False,
            requires_api_key=False,
            license_note="MIT (ggml + OpenAI Whisper weights)",
            privacy_note="Audio stays on your device.",
            available=wc.is_available(),
        ),
        TranscriptionProviderMeta(
            provider_id="openai_whisper",
            display_name="OpenAI Transcription (Cloud)",
            kind="cloud",
            supports_live_streaming=False,
            requires_api_key=True,
            license_note="BYOK OpenAI API",
            privacy_note="Audio is sent to OpenAI only when explicitly selected.",
            available=True,  # selectable once user provides API key
        ),
        TranscriptionProviderMeta(
            provider_id="groq_whisper",
            display_name="Groq Whisper (Cloud)",
            kind="cloud",
            supports_live_streaming=False,
            requires_api_key=True,
            license_note="BYOK Groq API",
            privacy_note="Audio is sent to Groq only when explicitly selected.",
            available=True,
        ),
    ]
    return [asdict(e) for e in entries]
