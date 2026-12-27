"""Provider registry and ordering metadata."""

from __future__ import annotations

ENHANCEMENT_PROVIDER_ORDER: tuple[str, ...] = (
    "groq",
    "openai",
    "gemini",
    "anthropic",
    "ollama",
    "openai_compatible",
)

LOCAL_TRANSCRIPTION_PROVIDERS: tuple[str, ...] = (
    "whisper_cpp",
    "faster_whisper",
)

CLOUD_TRANSCRIPTION_PROVIDERS: tuple[str, ...] = (
    "openai_whisper",
    "groq_whisper",
)
