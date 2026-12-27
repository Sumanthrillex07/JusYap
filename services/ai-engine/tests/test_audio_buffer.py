"""Unit tests for in-memory BoundedAudioBuffer, VAD levels, and chunking."""

from __future__ import annotations

import math
import struct

from jusyap_engine.audio.buffer import (
    BoundedAudioBuffer,
    chunk_pcm16,
    compute_pcm16_levels,
    trim_silence_pcm16,
)
from jusyap_engine.audio.capture import to_mono_pcm16_16khz


def _sine_pcm16(amplitude: float = 0.5, sample_rate: int = 16_000, seconds: float = 0.25) -> bytes:
    n = int(sample_rate * seconds)
    samples = [int(max(-1.0, min(1.0, amplitude * math.sin(2 * math.pi * 440.0 * i / sample_rate))) * 32767) for i in range(n)]
    return struct.pack(f"<{n}h", *samples)


def test_levels_distinguish_silence_from_speech() -> None:
    silence = b"\x00\x00" * 1600
    s_lvl = compute_pcm16_levels(silence, elapsed_ms=100)
    assert s_lvl.rms == 0.0
    assert s_lvl.peak == 0.0
    assert s_lvl.is_speech is False

    tone = _sine_pcm16(amplitude=0.4)
    t_lvl = compute_pcm16_levels(tone, elapsed_ms=250)
    assert 0.2 < t_lvl.rms < 0.35
    assert t_lvl.peak > 0.38
    assert t_lvl.is_speech is True


def test_chunk_pcm16_preserves_order_with_no_loss_or_duplication() -> None:
    pcm = _sine_pcm16(seconds=2.5)
    chunks = chunk_pcm16(pcm, sample_rate_hz=16_000, chunk_seconds=1.0)
    assert len(chunks) == 3
    assert b"".join(chunks) == pcm


def test_bounded_buffer_soft_and_hard_limits_and_clear() -> None:
    buf = BoundedAudioBuffer(sample_rate_hz=1000, soft_limit_seconds=1, hard_limit_seconds=2)
    one_sec = b"\x01\x00" * 1000

    soft1, hard1 = buf.append(one_sec)
    assert soft1 is True
    assert hard1 is False
    assert buf.elapsed_ms == 1000

    soft2, hard2 = buf.append(one_sec + one_sec)
    assert soft2 is False  # soft warning fires only once
    assert hard2 is True
    assert buf.elapsed_ms == 2000  # hard cap strictly enforced

    buf.clear()
    assert buf.elapsed_ms == 0
    assert buf.drain() == b""


def test_downmix_and_resample_48k_stereo_to_16k_mono() -> None:
    stereo_frames = 4800  # 0.1 s at 48 kHz
    interleaved = struct.pack(f"<{stereo_frames * 2}h", *([1000, 3000] * stereo_frames))
    out = to_mono_pcm16_16khz(interleaved, src_rate_hz=48_000, src_channels=2, dst_rate_hz=16_000)
    out_samples = struct.unpack(f"<{len(out) // 2}h", out)
    assert len(out_samples) == 1600
    assert all(1999 <= s <= 2001 for s in out_samples)


def test_trim_silence_removes_dead_air_and_keeps_speech() -> None:
    silence = b"\x00\x00" * 16_000  # 1s
    assert trim_silence_pcm16(silence, sample_rate_hz=16_000) == b""

    tone = _sine_pcm16(amplitude=0.4, seconds=0.4)
    padded = silence + tone + silence
    trimmed = trim_silence_pcm16(padded, sample_rate_hz=16_000)
    assert len(tone) <= len(trimmed) < len(padded)
