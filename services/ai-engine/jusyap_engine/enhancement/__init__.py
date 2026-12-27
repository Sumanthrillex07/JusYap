"""AI text enhancement interfaces and built-in writing modes (Phase 4)."""

from __future__ import annotations

from dataclasses import dataclass
from enum import StrEnum
from typing import Protocol


class WritingMode(StrEnum):
    STANDARD = "standard"
    SMART = "smart"
    PROFESSIONAL = "professional"
    DEVELOPER = "developer"
    CASUAL = "casual"


@dataclass(frozen=True, slots=True)
class EnhancementRequest:
    operation_id: str
    transcript: str
    writing_mode: WritingMode
    output_language: str | None = None
    app_name: str | None = None
    timeout_seconds: float = 30.0


@dataclass(frozen=True, slots=True)
class EnhancementResult:
    original_text: str
    enhanced_text: str
    provider_id: str
    model_id: str
    writing_mode: WritingMode
    used_fallback: bool = False


class EnhancementProvider(Protocol):
    """Common contract for LLM enhancement providers."""

    provider_id: str

    def is_available(self) -> bool: ...

    def enhance(self, request: EnhancementRequest) -> EnhancementResult: ...
