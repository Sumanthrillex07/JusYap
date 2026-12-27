# Audio Engine (Planned: Phase 2)

## Design Requirements

- **Modes:** Toggle-to-speak and hold-to-speak.
- **Limits:** Soft limit default 10 min (warn, continue); hard limit default 30 min (graceful stop & process). Both configurable.
- **Processing (lightweight by default):** 16 kHz mono PCM16 resampling, optional noise suppression, optional AGC, VAD/silence detection, ordered non-overlapping chunking for long recordings.
- **Memory-only retention:** Bounded ring/chunk buffers in RAM. Zero permanent audio files on disk. Explicit buffer clearing after processing or cancellation.
- **Device handling:** System default microphone initially, persisted user selection, hot-plug/disconnect detection, real input-level test.

## Known Platform Notes

- Windows uses WASAPI/MME via `sounddevice` (PortAudio) with real hardware devices.
- On systems with integrated graphics (e.g., AMD Ryzen 5 5500U, 15 GB RAM), CPU `int8` inference is recommended for local Whisper models.
