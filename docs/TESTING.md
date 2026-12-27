# Testing Strategy & Real-Device Acceptance Checklist

## Automated Checks (Verified Locally & CI)

- **IPC Schema validation:** `python scripts/validate_schemas.py`
- **Python unit & subprocess tests (`pytest`):** 20 tests covering bounded in-memory audio buffers, VAD/RMS levels, chunk ordering, 48 kHz stereo → 16 kHz mono resampling, stdio NDJSON protocol, subprocess stdout purity, `ModelManager`, in-memory WAV encoding, cloud Whisper adapters, `whisper.cpp` honesty, 6 LLM enhancement providers, safety prompts, and explicit-only fallback.
- **Frontend typecheck, multi-entry build & Vitest (`npm run build && npm test`):** 13 tests across `App`, `FloatingWidget`, and `Onboarding` (`dist/index.html` + `dist/widget.html`).
- **Rust CI (`.github/workflows/ci.yml`):** `cargo check` and `cargo test` on `windows-latest` and `macos-latest` covering IPC envelopes/parsing, app-to-mode mapping, browser detection, and SQLite history retention.

## Hardware Verified on Local Windows Machine

- Real WASAPI microphone enumeration (`AB13X USB Audio`, `AMD Audio Device`).
- Real 0.5s in-memory capture with automatic 48 kHz stereo → 16 kHz mono resampling and live RMS/peak level callbacks.
- Real PyInstaller sidecar executable (`27.05 MB`) smoke-tested over stdio pipes (`engine.ready` + `engine.init` + `engine.health` + `engine.shutdown`, exit `0`).
- Real hardware RAM (`15.3 GB`), free disk (`85.01 GB`), and model recommendation (`small`).

## Real-Device Acceptance Checklist (Pre-Release Gate)

A successful compilation does **not** prove native OS behavior. Verify on real Windows x64 and macOS Apple Silicon machines after installing VS C++ Build Tools (Windows) / Xcode CLI Tools (macOS):

- [ ] Launch JusYap (`npm run tauri dev` or signed installer).
- [ ] Grant Microphone permission (and Accessibility permission on macOS).
- [ ] Verify global shortcut in both **toggle-to-speak** and **hold-to-speak** modes.
- [ ] Confirm floating widget appears without stealing focus, shows real waveform responding to voice, and auto-dismisses after success (~1.5s).
- [ ] Test end-to-end dictation into **Notepad**, **VS Code**, **Chrome/Gmail**, **Slack**, and **WhatsApp**.
- [ ] Confirm Unicode, multilingual/code-switching, and multiline pastes work cleanly and preserve prior clipboard contents where feasible.
- [ ] Test cancellation mid-recording and mid-transcription (buffers cleared, no silent retry).
- [ ] Test transcription failure (no silent cloud fallback) and enhancement failure (original transcript preserved).
- [ ] Test insertion failure into an elevated Windows window (UIPI) — text preserved with Copy action.
- [ ] Verify multi-monitor & high-DPI widget positioning.
- [ ] Confirm closing Settings hides to tray, and **Quit JusYap** terminates Python sidecar with zero zombie processes.
- [ ] Confirm no `.wav`/audio files exist on disk, API keys reside only in Windows Credential Manager / macOS Keychain, and History remains `off` by default.
