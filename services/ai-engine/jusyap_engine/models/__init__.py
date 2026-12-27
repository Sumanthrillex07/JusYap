"""Local model discovery, hardware recommendation, and lifecycle interfaces (Phase 3)."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True, slots=True)
class LocalModelSpec:
    model_id: str
    provider_id: str
    display_name: str
    description: str
    size_bytes: int
    min_ram_gb: float
    license_id: str
    installed: bool = False
