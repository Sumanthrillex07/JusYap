# Testing Strategy

## Current Phase 0 Automated Checks
- **IPC Schema validation:** `python scripts/validate_schemas.py`
- **Python unit & stdio subprocess tests:** `cd services/ai-engine && python -m pytest`
- **Frontend typecheck, build & component tests:** `cd apps/desktop && npm run build && npm test`
- **CI (`.github/workflows/ci.yml`):** Runs Python, Schema, Frontend, and Rust checks on `windows-latest` and `macos-14`.

## Planned Phase 1–8 Test Matrix
- **Rust:** lifecycle, global shortcuts, IPC framing/timeouts/restarts, `ApplicationContextProvider`, `TextInserter`.
- **Python:** audio chunk ordering/bounds, VAD, cancellation cleanup, provider error handling, model manager.
- **Integration:** Shortcut → Capture → Transcription → Enhancement → Active-app Insertion.
- **Real-device validation:** mic permissions, accessibility permissions, global shortcuts, multi-monitor, high-DPI, system tray, clipboard preservation. A passing build never substitutes for real-device testing.
