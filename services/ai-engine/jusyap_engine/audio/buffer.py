"""Bounded in-memory PCM16 audio buffer with VAD, RMS/peak levels, and chunking.

Privacy invariants:
- Audio lives strictly in RAM; never written to disk.
- Capacity is hard-bounded by `hard_limit_seconds`.
- `clear()` immediately discards all captured chunks.
"""

from __future__ import annotations

import math
import struct
import threading
from dataclasses import dataclass

DEFAULT_SAMPLE_RATE_HZ = 16_000
DEFAULT_SOFT_LIMIT_SECONDS = 600  # 10 minutes
DEFAULT_HARD_LIMIT_SECONDS = 1800  # 30 minutes
BYTES_PER_SAMPLE = 2  # PCM16 mono


@dataclass(frozen=True, slots=True)
class AudioLevels:
    rms: float
    peak: float
    elapsed_ms: int
    is_speech: bool


def compute_pcm16_levels(
    pcm16_bytes: bytes,
    *,
    elapsed_ms: int = 0,
    speech_rms_threshold: float = 0.015,
) -> AudioLevels:
    """Compute normalized RMS and peak levels [0.0, 1.0] from mono PCM16 bytes."""
    sample_count = len(pcm16_bytes) // BYTES_PER_SAMPLE
    if sample_count == 0:
        return AudioLevels(rms=0.0, peak=0.0, elapsed_ms=elapsed_ms, is_speech=False)

    # Unpack little-endian signed 16-bit samples.
    usable = sample_count * BYTES_PER_SAMPLE
    samples = struct.unpack(f"<{sample_count}h", pcm16_bytes[:usable])
    sum_sq = 0.0
    max_abs = 0
    for s in samples:
        a = -s if s < 0 else s
        if a > max_abs:
            max_abs = a
        norm = s / 32768.0
        sum_sq += norm * norm

    rms = min(1.0, math.sqrt(sum_sq / sample_count))
    peak = min(1.0, max_abs / 32768.0)
    return AudioLevels(
        rms=round(rms, 4),
        peak=round(peak, 4),
        elapsed_ms=elapsed_ms,
        is_speech=rms >= speech_rms_threshold,
    )


def chunk_pcm16(
    pcm16_bytes: bytes,
    *,
    sample_rate_hz: int = DEFAULT_SAMPLE_RATE_HZ,
    chunk_seconds: float = 30.0,
) -> list[bytes]:
    """Split PCM16 mono audio into ordered, non-overlapping, sample-aligned chunks."""
    if not pcm16_bytes:
        return []
    frame_aligned_len = (len(pcm16_bytes) // BYTES_PER_SAMPLE) * BYTES_PER_SAMPLE
    chunk_samples = max(1, int(sample_rate_hz * chunk_seconds))
    chunk_bytes = chunk_samples * BYTES_PER_SAMPLE

    chunks: list[bytes] = []
    for offset in range(0, frame_aligned_len, chunk_bytes):
        end = min(offset + chunk_bytes, frame_aligned_len)
        chunks.append(pcm16_bytes[offset:end])
    return chunks


def trim_silence_pcm16(
    pcm16_bytes: bytes,
    *,
    sample_rate_hz: int = DEFAULT_SAMPLE_RATE_HZ,
    frame_ms: int = 30,
    rms_threshold: float = 0.002,
    pad_ms: int = 250,
) -> bytes:
    """Trim leading and trailing silence in memory to cut hallucinations and latency."""
    if not pcm16_bytes:
        return b""
    frame_samples = max(1, int(sample_rate_hz * frame_ms / 1000))
    frame_bytes = frame_samples * BYTES_PER_SAMPLE
    total_len = (len(pcm16_bytes) // BYTES_PER_SAMPLE) * BYTES_PER_SAMPLE
    if total_len <= frame_bytes * 2:
        return pcm16_bytes[:total_len]

    first_active: int | None = None
    last_active: int | None = None
    for offset in range(0, total_len, frame_bytes):
        chunk = pcm16_bytes[offset : min(offset + frame_bytes, total_len)]
        if compute_pcm16_levels(chunk, speech_rms_threshold=rms_threshold).is_speech:
            if first_active is None:
                first_active = offset
            last_active = offset + len(chunk)

    if first_active is None or last_active is None:
        # Whole buffer is silence — avoid hallucinated Whisper text on dead air.
        return b""

    pad_bytes = int(sample_rate_hz * pad_ms / 1000) * BYTES_PER_SAMPLE
    start = max(0, first_active - pad_bytes)
    end = min(total_len, last_active + pad_bytes)
    start = (start // BYTES_PER_SAMPLE) * BYTES_PER_SAMPLE
    end = (end // BYTES_PER_SAMPLE) * BYTES_PER_SAMPLE
    return pcm16_bytes[start:end]


def normalize_speech_pcm16(
    pcm16_bytes: bytes,
    *,
    min_peak: float = 0.015,
    target_peak: float = 0.65,
    max_gain: float = 4.0,
) -> bytes:
    """Remove DC offset and gently boost quiet speech without clipping or lifting silence."""
    sample_count = len(pcm16_bytes) // BYTES_PER_SAMPLE
    if sample_count == 0:
        return b""
    usable = sample_count * BYTES_PER_SAMPLE
    samples = struct.unpack(f"<{sample_count}h", pcm16_bytes[:usable])
    mean = sum(samples) / sample_count
    centered = [s - mean for s in samples]
    max_abs = max((abs(s) for s in centered), default=0.0)
    peak = max_abs / 32768.0
    if peak < min_peak or peak >= target_peak:
        if abs(mean) < 12.0:
            return pcm16_bytes[:usable]
        gain = 1.0
    else:
        gain = min(max_gain, target_peak / peak)
    out = [max(-32768, min(32767, int(round(s * gain)))) for s in centered]
    return struct.pack(f"<{sample_count}h", *out)


class BoundedAudioBuffer:
    """Thread-safe bounded in-memory PCM16 buffer with soft/hard duration limits."""

    def __init__(
        self,
        *,
        sample_rate_hz: int = DEFAULT_SAMPLE_RATE_HZ,
        soft_limit_seconds: int = DEFAULT_SOFT_LIMIT_SECONDS,
        hard_limit_seconds: int = DEFAULT_HARD_LIMIT_SECONDS,
    ) -> None:
        if soft_limit_seconds <= 0 or hard_limit_seconds <= 0:
            raise ValueError("Recording limits must be positive")
        if soft_limit_seconds > hard_limit_seconds:
            soft_limit_seconds = hard_limit_seconds

        self.sample_rate_hz = sample_rate_hz
        self.soft_limit_bytes = soft_limit_seconds * sample_rate_hz * BYTES_PER_SAMPLE
        self.hard_limit_bytes = hard_limit_seconds * sample_rate_hz * BYTES_PER_SAMPLE
        self._lock = threading.Lock()
        self._chunks: list[bytearray] = []
        self._total_bytes = 0
        self._soft_warned = False
        self._hard_reached = False

    def append(self, pcm16_bytes: bytes) -> tuple[bool, bool]:
        """Append PCM16 bytes.

        Returns `(soft_limit_just_triggered, hard_limit_reached)`.
        """
        if not pcm16_bytes:
            return False, self._hard_reached

        aligned = (len(pcm16_bytes) // BYTES_PER_SAMPLE) * BYTES_PER_SAMPLE
        if aligned == 0:
            return False, self._hard_reached

        soft_triggered = False
        with self._lock:
            remaining = self.hard_limit_bytes - self._total_bytes
            if remaining <= 0:
                self._hard_reached = True
                return False, True

            slice_len = min(aligned, remaining)
            slice_len = (slice_len // BYTES_PER_SAMPLE) * BYTES_PER_SAMPLE
            if slice_len > 0:
                self._chunks.append(bytearray(pcm16_bytes[:slice_len]))
                self._total_bytes += slice_len

            if not self._soft_warned and self._total_bytes >= self.soft_limit_bytes:
                self._soft_warned = True
                soft_triggered = True

            if self._total_bytes >= self.hard_limit_bytes:
                self._hard_reached = True

            return soft_triggered, self._hard_reached

    @property
    def elapsed_ms(self) -> int:
        with self._lock:
            samples = self._total_bytes // BYTES_PER_SAMPLE
        return int((samples / self.sample_rate_hz) * 1000)

    def drain(self) -> bytes:
        """Return contiguous PCM16 audio bytes and immediately clear internal memory."""
        with self._lock:
            data = b"".join(bytes(c) for c in self._chunks)
            for c in self._chunks:
                for i in range(len(c)):
                    c[i] = 0
            self._chunks.clear()
            self._total_bytes = 0
            self._soft_warned = False
            self._hard_reached = False
            return data

    def clear(self) -> None:
        """Zero out and discard all buffered audio immediately."""
        with self._lock:
            for c in self._chunks:
                for i in range(len(c)):
                    c[i] = 0
            self._chunks.clear()
            self._total_bytes = 0
            self._soft_warned = False
            self._hard_reached = False
