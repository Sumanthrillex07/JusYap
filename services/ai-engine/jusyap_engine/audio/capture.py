"""Real microphone capture using sounddevice (PortAudio).

Audio stays strictly in memory as PCM16 mono 16 kHz frames.
If a device (e.g., Windows WASAPI) rejects 16 kHz directly, we open it at its
native sample rate and channel count, downmix to mono, and resample to 16 kHz
in memory. If sounddevice is unavailable or no input device exists, explicit
errors are raised.
"""

from __future__ import annotations

import logging
import threading
import time
from collections.abc import Callable

from jusyap_engine.audio import AudioDeviceInfo
from jusyap_engine.audio.buffer import (
    DEFAULT_HARD_LIMIT_SECONDS,
    DEFAULT_SAMPLE_RATE_HZ,
    DEFAULT_SOFT_LIMIT_SECONDS,
    AudioLevels,
    BoundedAudioBuffer,
    compute_pcm16_levels,
)

logger = logging.getLogger(__name__)


class AudioCaptureError(RuntimeError):
    """Raised when real microphone capture cannot start or continue."""


def _import_sounddevice():
    try:
        import sounddevice as sd

        return sd
    except ImportError as exc:
        raise AudioCaptureError(
            "Microphone capture requires 'sounddevice'. Install with: pip install sounddevice"
        ) from exc


def to_mono_pcm16_16khz(
    pcm16_bytes: bytes,
    *,
    src_rate_hz: int,
    src_channels: int,
    dst_rate_hz: int = DEFAULT_SAMPLE_RATE_HZ,
) -> bytes:
    """Downmix interleaved PCM16 audio to mono and anti-alias resample to target rate."""
    if not pcm16_bytes:
        return b""
    import numpy as np

    samples = np.frombuffer(pcm16_bytes, dtype=np.int16).astype(np.float32)
    if src_channels > 1:
        frame_count = (samples.size // src_channels) * src_channels
        if frame_count == 0:
            return b""
        samples = samples[:frame_count].reshape(-1, src_channels).mean(axis=1)

    if src_rate_hz != dst_rate_hz and samples.size > 1:
        if src_rate_hz > dst_rate_hz and src_rate_hz % dst_rate_hz == 0:
            # Exact box-average decimation (e.g. 48 kHz -> 16 kHz = 3:1) prevents
            # high-frequency hiss/sibilance from aliasing down into the speech band.
            factor = src_rate_hz // dst_rate_hz
            usable = (samples.size // factor) * factor
            if usable == 0:
                return b""
            samples = samples[:usable].reshape(-1, factor).mean(axis=1)
        else:
            if src_rate_hz > dst_rate_hz:
                # Lightweight moving-average low-pass pre-filter before linear resample.
                k = max(2, int(round(src_rate_hz / dst_rate_hz)))
                kernel = np.ones(k, dtype=np.float32) / float(k)
                samples = np.convolve(samples, kernel, mode="same")
            out_len = max(1, int(round(samples.size * (dst_rate_hz / src_rate_hz))))
            src_x = np.linspace(0.0, 1.0, num=samples.size, endpoint=False)
            dst_x = np.linspace(0.0, 1.0, num=out_len, endpoint=False)
            samples = np.interp(dst_x, src_x, samples)

    return np.clip(np.round(samples), -32768, 32767).astype(np.int16).tobytes()


def list_input_devices() -> list[AudioDeviceInfo]:
    """Enumerate real OS audio input devices, preferring clean host APIs (WASAPI on Windows)."""
    sd = _import_sounddevice()
    devices = sd.query_devices()
    hostapis = sd.query_hostapis()
    default_pair = sd.default.device
    default_input = default_pair[0] if isinstance(default_pair, (list, tuple)) else default_pair

    preferred_api_idx: int | None = None
    for idx, api in enumerate(hostapis):
        if "wasapi" in str(api.get("name", "")).lower():
            preferred_api_idx = idx
            break
    if preferred_api_idx is None:
        preferred_api_idx = getattr(sd.default, "hostapi", None)

    result: list[AudioDeviceInfo] = []
    seen_names: set[str] = set()
    for idx, dev in enumerate(devices):
        max_in = int(dev.get("max_input_channels", 0))
        if max_in <= 0:
            continue
        if preferred_api_idx is not None and dev.get("hostapi") != preferred_api_idx:
            continue
        name = str(dev.get("name", f"Input {idx}")).strip()
        if not name or name.startswith("@System32") or name in seen_names:
            continue
        seen_names.add(name)
        result.append(
            AudioDeviceInfo(
                device_id=str(idx),
                name=name,
                channels=max_in,
                sample_rate_hz=int(dev.get("default_samplerate", DEFAULT_SAMPLE_RATE_HZ)),
                is_default=(idx == default_input),
            )
        )

    if not result:
        for idx, dev in enumerate(devices):
            max_in = int(dev.get("max_input_channels", 0))
            if max_in <= 0:
                continue
            result.append(
                AudioDeviceInfo(
                    device_id=str(idx),
                    name=str(dev.get("name", f"Input {idx}")).strip(),
                    channels=max_in,
                    sample_rate_hz=int(dev.get("default_samplerate", DEFAULT_SAMPLE_RATE_HZ)),
                    is_default=(idx == default_input),
                )
            )
    return result


class SoundDeviceRecorder:
    """In-memory real microphone recorder backed by sounddevice."""

    def __init__(
        self,
        *,
        on_level: Callable[[AudioLevels], None] | None = None,
        on_soft_limit: Callable[[int], None] | None = None,
        on_hard_limit: Callable[[], None] | None = None,
        on_error: Callable[[str], None] | None = None,
    ) -> None:
        self._on_level = on_level
        self._on_soft_limit = on_soft_limit
        self._on_hard_limit = on_hard_limit
        self._on_error = on_error
        self._lock = threading.Lock()
        self._active = threading.Event()
        self._stream = None
        self._buffer: BoundedAudioBuffer | None = None
        self._last_level_emit = 0.0
        self.sample_rate_hz = DEFAULT_SAMPLE_RATE_HZ

    @property
    def is_recording(self) -> bool:
        return self._active.is_set()

    def start(
        self,
        *,
        device_id: str | None = None,
        sample_rate_hz: int = DEFAULT_SAMPLE_RATE_HZ,
        soft_limit_seconds: int = DEFAULT_SOFT_LIMIT_SECONDS,
        hard_limit_seconds: int = DEFAULT_HARD_LIMIT_SECONDS,
    ) -> None:
        sd = _import_sounddevice()
        with self._lock:
            if self._active.is_set() or self._stream is not None:
                raise AudioCaptureError("Recording is already active.")

            dev_arg: int | None = None
            if device_id is not None and device_id != "":
                try:
                    dev_arg = int(device_id)
                except ValueError as exc:
                    raise AudioCaptureError(f"Invalid device_id '{device_id}'") from exc

            buf = BoundedAudioBuffer(
                sample_rate_hz=sample_rate_hz,
                soft_limit_seconds=soft_limit_seconds,
                hard_limit_seconds=hard_limit_seconds,
            )
            self._buffer = buf
            self.sample_rate_hz = sample_rate_hz
            self._last_level_emit = 0.0

        # Build candidate (rate, channels) configs OUTSIDE self._lock so audio
        # callbacks can never deadlock against start()/stop()/cancel().
        candidates: list[tuple[int, int]] = [(sample_rate_hz, 1)]
        try:
            info = (
                sd.query_devices(dev_arg, kind="input")
                if dev_arg is not None
                else sd.query_devices(kind="input")
            )
            native_rate = int(info.get("default_samplerate", sample_rate_hz))
            native_ch = max(1, int(info.get("max_input_channels", 1)))
            for pair in ((native_rate, 1), (native_rate, min(native_ch, 2))):
                if pair not in candidates:
                    candidates.append(pair)
        except Exception:
            pass

        stream = None
        last_exc: Exception | None = None
        opened_rate = sample_rate_hz
        opened_ch = 1
        active_flag = self._active

        for cand_rate, cand_ch in candidates:
            def _make_callback(src_rate: int, src_ch: int):
                def _callback(indata, frames, time_info, status) -> None:  # noqa: ANN001
                    del frames, time_info
                    if status and self._on_error:
                        logger.warning("Audio input status: %s", status)
                    if not active_flag.is_set():
                        return

                    raw = bytes(indata)
                    pcm_bytes = (
                        raw
                        if (src_rate == sample_rate_hz and src_ch == 1)
                        else to_mono_pcm16_16khz(
                            raw,
                            src_rate_hz=src_rate,
                            src_channels=src_ch,
                            dst_rate_hz=sample_rate_hz,
                        )
                    )
                    soft_trig, hard_hit = buf.append(pcm_bytes)

                    now = time.monotonic()
                    if self._on_level and (now - self._last_level_emit) >= 0.065:
                        self._last_level_emit = now
                        levels = compute_pcm16_levels(pcm_bytes, elapsed_ms=buf.elapsed_ms)
                        try:
                            self._on_level(levels)
                        except Exception:
                            pass

                    if soft_trig and self._on_soft_limit:
                        self._on_soft_limit(buf.elapsed_ms)
                    if hard_hit and self._on_hard_limit:
                        threading.Thread(target=self._on_hard_limit, daemon=True).start()

                return _callback

            try:
                active_flag.set()
                stream = sd.RawInputStream(
                    samplerate=cand_rate,
                    channels=cand_ch,
                    dtype="int16",
                    blocksize=1024,
                    device=dev_arg,
                    callback=_make_callback(cand_rate, cand_ch),
                )
                stream.start()
                opened_rate = cand_rate
                opened_ch = cand_ch
                break
            except Exception as exc:
                active_flag.clear()
                if stream is not None:
                    try:
                        stream.close()
                    except Exception:
                        pass
                last_exc = exc
                stream = None

        if stream is None:
            active_flag.clear()
            buf.clear()
            with self._lock:
                self._buffer = None
            raise AudioCaptureError(f"Failed to open microphone: {last_exc}") from last_exc

        with self._lock:
            self._stream = stream
        logger.info(
            "Started microphone capture (device=%s, open=%dHz/%dch -> %dHz/1ch)",
            dev_arg,
            opened_rate,
            opened_ch,
            sample_rate_hz,
        )

    def stop(self) -> bytes:
        self._active.clear()
        with self._lock:
            stream = self._stream
            self._stream = None
            buf = self._buffer
            self._buffer = None

        if stream is not None:
            try:
                stream.stop()
                stream.close()
            except Exception as exc:
                logger.warning("Error closing audio stream: %s", exc)

        if buf is None:
            return b""
        return buf.drain()

    def cancel(self) -> None:
        self._active.clear()
        with self._lock:
            stream = self._stream
            self._stream = None
            buf = self._buffer
            self._buffer = None

        if stream is not None:
            try:
                stream.abort()
                stream.close()
            except Exception as exc:
                logger.warning("Error aborting audio stream: %s", exc)

        if buf is not None:
            buf.clear()
        logger.info("Cancelled microphone capture and cleared in-memory audio buffers")
