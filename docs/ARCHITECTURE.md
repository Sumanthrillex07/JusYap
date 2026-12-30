# JusYap Architecture

## High-Level System Design

JusYap separates native OS integration, audio/AI processing, and presentation into three clean processes/layers:

```mermaid
flowchart LR
    UI["React + TypeScript (WebView)"] <-->|Tauri commands & events| RS["Rust Desktop Shell (Tauri 2)"]
    RS <-->|NDJSON over stdin/stdout| PY["Python AI & Audio Engine Sidecar"]
    RS --> OS["OS APIs: Shortcuts, Tray, Keychain/Credential Manager, Active App, Insertion, SQLite"]
    PY --> AUD["In-Memory Audio Capture & VAD"]
    PY --> STT["Transcription Providers (Local / Cloud)"]
    PY --> LLM["AI Enhancement Providers (BYOK / Ollama)"]
```

## Layer Responsibilities

### Rust (`apps/desktop/src-tauri/`)
- Application lifecycle, single-instance guard, system tray, autostart
- Main settings window, frameless always-on-top floating `widget` window, and `transform` popup
- **Direct TinyASR local engine (`tinyasr_engine/`):** vendored Apache-2.0 pure-Rust `tinyasr` crate + `cpal` 16 kHz capture + `flate2` on-demand pack downloader (`silero_vad.onnx`, `tinylid.bin`, starter `.tzf` packs), real-time streaming partials, `ContextGraph` dictionary biasing, pure-Rust post-STT dictionary pass, and zero temp audio files
- Global shortcuts (`toggle` and `hold` modes)
- OS permissions (microphone, accessibility on macOS)
- Active application detection via `ApplicationContextProvider`
- Text insertion via `TextInserter` (native API first, clipboard paste fallback)
- Credential storage via Windows Credential Manager / macOS Keychain
- Local SQLite persistence for 19 non-secret settings, Recent Transcripts (last 10), Personal Dictionary, & optional history (disabled by default)
- Rotating redacted local diagnostic logs (`<app_data_dir>/logs/jusyap.log`)
- Signed Ed25519 auto-updater (`tauri-plugin-updater`)
- Python sidecar spawning, health checks, crash recovery, and graceful shutdown

### Python (`services/ai-engine/`)
- Real microphone capture into bounded in-memory buffers (never written to disk)
- Optional lightweight preprocessing: resampling, noise suppression, AGC, VAD, chunking
- Pluggable transcription providers (`whisper.cpp`, `faster-whisper`, OpenAI, Groq)
- Pluggable AI enhancement providers (Groq, OpenAI, Gemini, Anthropic, Ollama, OpenAI-compatible)
- Local model discovery, download progress/cancellation, lazy load/unload
- Strict stdout NDJSON protocol server; all logs go to `stderr`

### React (`apps/desktop/src/`)
- Soft Utility (Warm Beige Minimalism) design system across Light, Dark, and System themes
- Settings utility, guided onboarding, floating widget presentation, optional history UI
- Zero secret persistence on disk; zero fake audio or AI progress

## Why stdio NDJSON Instead of Local HTTP?

- Eliminates open localhost ports, firewall prompts, CORS complexity, and port collisions.
- Ties sidecar lifetime tightly to the parent Rust process (EOF on `stdin` triggers clean exit).
- Prevents accidental exposure of transcripts or audio to other local processes.

## Platform Notes

- **Windows x64:** Primary supported platform. Requires `rustup` (`x86_64-pc-windows-msvc`), Visual Studio C++ Build Tools, and WebView2 Runtime.
- **macOS & Linux:** Planned for a future release.
