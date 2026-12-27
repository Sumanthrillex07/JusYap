"""Audio capture, preprocessing, VAD, and chunking interfaces (Phase 2+).

Invariants:
- Audio exists only in memory using bounded buffers.
- Audio is never written permanently to disk.
- Cancellation discards in-flight audio buffers immediately.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Protocol


@dataclass(frozen=True, slots=True)
class AudioDeviceInfo:
    device_id: str
    name: str
    channels: int
    sample_rate_hz: int
    is_default: bool


class AudioCaptureBackend(Protocol):
    """Contract for platform microphone capture backends."""

    def list_devices(self) -> list[AudioDeviceInfo]: ...

    def start(self, device_id: str | None = None, sample_rate_hz: int = 16_000) -> None: ...

    def stop(self) -> bytes: ...

    def cancel(self) -> None: ...
