# JusYap

> **Speak naturally. Write effortlessly.**

JusYap is a local-first, voice-first AI desktop productivity application built with **Tauri 2 (Rust)**, **React + TypeScript + Tailwind CSS**, and a bundled **Python** audio/AI engine communicating over structured **stdio JSON-RPC IPC** (no local HTTP server).

**Status:** Phase 8 — Hardening, Packaging & Release Workflows Complete (see real-device checklist in [`docs/TESTING.md`](docs/TESTING.md)).

## Core Principles

- Real native desktop app (Windows x64 & macOS Apple Silicon ARM64)
- Local-first, no mandatory accounts, no mandatory backend, BYOK API keys
- Memory-only audio processing — audio is never permanently saved to disk
- No silent cloud fallback — users explicitly control transcription & AI providers
- Original **Soft Utility** (Warm Beige Minimalism) design language with Light, Dark, and System themes
- Zero fake waveforms, mock transcripts, or dead UI controls

## Repository Layout

```text
jusyap/
├── apps/desktop/                 # Tauri 2 + React + TypeScript + Tailwind CSS
│   ├── src/                      # Frontend UI, theme tokens, tests
│   └── src-tauri/                # Rust shell, IPC types, context & insertion traits
├── services/ai-engine/           # Python audio, transcription, enhancement, IPC server
│   ├── jusyap_engine/
│   │   ├── audio/
│   │   ├── transcription/
│   │   ├── enhancement/
│   │   ├── providers/
│   │   ├── models/
│   │   ├── orchestration/
│   │   └── ipc/
│   └── tests/
├── shared/
│   ├── contracts/                # TypeScript IPC contracts & design tokens JSON
│   └── schemas/                  # JSON Schema Draft 2020-12 IPC specs
├── docs/                         # Architecture, IPC, providers, security, build, testing
├── scripts/                      # Environment checks & schema validation
└── .github/workflows/            # Multi-platform CI (Windows x64 + macOS ARM64)
```

## Quick Start (Phase 0)

1. Check local tools:
   ```powershell
   pwsh scripts/check_env.ps1
   ```
2. Validate IPC schemas:
   ```bash
   python scripts/validate_schemas.py
   ```
3. Run Python engine tests:
   ```bash
   cd services/ai-engine
   python -m pytest
   ```
4. Build and test the frontend:
   ```bash
   cd apps/desktop
   npm install
   npm run build
   npm test
   ```
5. Native desktop build (requires Rustup + MSVC Build Tools on Windows, Xcode CLT on macOS):
   ```bash
   cd apps/desktop
   npm run tauri dev
   ```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Development Guide](docs/DEVELOPMENT.md)
- [IPC Protocol](docs/IPC_PROTOCOL.md)
- [Audio Engine](docs/AUDIO_ENGINE.md)
- [Transcription Providers](docs/TRANSCRIPTION_PROVIDERS.md)
- [AI Providers](docs/AI_PROVIDERS.md)
- [Security & Privacy](docs/SECURITY_AND_PRIVACY.md)
- [Build & Release](docs/BUILD_AND_RELEASE.md)
- [Testing Strategy](docs/TESTING.md)

## Roadmap

- [x] **Phase 0:** Repository inspection, architecture, IPC schemas, design tokens, skeleton builds
- [x] **Phase 1:** Desktop foundation, Rust IPC supervisor, PyInstaller sidecar builder, system tray, settings shell
- [x] **Phase 2:** First real voice vertical slice (global shortcuts, in-memory `sounddevice` capture, `faster-whisper` local STT, clipboard-paste insertion)
- [x] **Phase 3:** Transcription providers (`faster_whisper`, `whisper_cpp`, `openai_whisper`, `groq_whisper`), separate spoken/output languages, consent-gated local model manager
- [x] **Phase 4:** AI text enhancement (Groq, OpenAI, Gemini, Anthropic, Ollama, OpenAI-compatible), OS keychain BYOK storage, 5 safety-hardened writing modes, explicit-only fallback
- [x] **Phase 5:** Signature floating desktop widget (`widget.html`), all 10 states, real RMS waveform, multi-monitor positioning, animation levels & reduced motion
- [x] **Phase 6:** Native `ApplicationContextProvider` (Windows Win32 + macOS `osascript`), browser title matching, editable app-to-mode mappings, resilient clipboard insertion
- [x] **Phase 7:** Complete 10-section Settings UI, 10-screen guided Onboarding, local SQLite history (off by default, no audio)
- [x] **Phase 8:** Hardening, security audit, release channels, cross-platform release workflow (`.github/workflows/release.yml`), macOS/Windows sidecar scripts, real-device acceptance checklist

## License

Apache License 2.0 — see [LICENSE](LICENSE). Before distributing any local model weights or third-party binaries, verify their individual licenses (e.g. OpenAI Whisper, `faster-whisper`, and `whisper.cpp` are MIT-licensed; see `docs/TRANSCRIPTION_PROVIDERS.md`).

> **Note on Open Source Release:** This repository is kept private during initial testing. Once made public, forks and copies cannot be recalled.
