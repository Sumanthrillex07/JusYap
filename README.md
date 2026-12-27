# JusYap

> **Speak naturally. Write effortlessly.** · [**Website**](https://jusyap.vercel.app) · [**Download v0.1.8**](https://github.com/Sumanthrillex07/JusYap/releases/latest)

[![CI](https://github.com/Sumanthrillex07/JusYap/actions/workflows/ci.yml/badge.svg)](https://github.com/Sumanthrillex07/JusYap/actions/workflows/ci.yml)
[![Release Build](https://github.com/Sumanthrillex07/JusYap/actions/workflows/release.yml/badge.svg)](https://github.com/Sumanthrillex07/JusYap/actions/workflows/release.yml)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-82705E.svg)](LICENSE)

**JusYap** is a free, open-source, voice-first AI desktop utility for **Windows x64** and **macOS Apple Silicon (ARM64)**. Press a global shortcut, speak naturally in any language, and watch polished text drop straight into whichever app your cursor is in — no accounts, no subscriptions, and zero permanent audio storage.

---

## Download

Grab the latest installers from [**GitHub Releases (`v0.1.8`)**](https://github.com/Sumanthrillex07/JusYap/releases/latest):

| Platform | Installer | Notes |
|---|---|---|
| **Windows x64** | `JusYap_0.1.8_x64-setup.exe` *(NSIS)* · `JusYap_0.1.8_x64_en-US.msi` *(MSI)* | Standalone bundle — no Python required. Windows SmartScreen may warn on unsigned v0.1.x builds (*More info → Run anyway*). |
| **macOS Apple Silicon (ARM64)** | `JusYap_0.1.8_aarch64.dmg` | Standalone bundle — unsigned v0.1.x builds require right-click → *Open* the first time, plus Microphone & Accessibility permissions. |

---

## Quick Start

1. **Install & launch JusYap.**
2. **Add an API key (BYOK):** Open **AI Models**, paste your **Groq** (default — ultra-fast) or **OpenAI** API key, and click **Save**. Keys are stored strictly in **Windows Credential Manager** / **macOS Keychain**.
   - *Want offline mode instead?* In **Transcription**, select **Faster-Whisper (Local)** or **whisper.cpp** (local models are downloaded only with your explicit consent; dev/source installs support `faster-whisper`).
3. **Pick your shortcut:** Open **Shortcuts** (default `Ctrl+Shift+Space` / `Cmd+Shift+Space`, with one-click presets like `Ctrl+Alt+Space` and `Ctrl+Shift+D` if a hotkey conflicts). Choose **Toggle-to-speak** or **Hold-to-speak**.
4. **Dictate anywhere:** Focus Notepad, VS Code, Gmail, Slack, WhatsApp, or any text box → press your shortcut → speak → stop → your polished text appears right at your cursor.

---

## Highlights

- **Signature Soft Utility design** — warm cream Light mode, charcoal Dark mode, System preference, Plus Jakarta Sans & Instrument Serif typography.
- **Real floating desktop widget** — frameless, always-on-top, non-focus-stealing window with 10 distinct states and a real RMS microphone waveform (zero fake animations).
- **Cloud-first speed, local option** — defaults to **Groq Whisper** (`whisper-large-v3` for multilingual/auto-detect, `whisper-large-v3-turbo` for English) with `temperature=0`, in-memory silence trimming, and full UTF-8 support for Hindi, Telugu, English, emojis, and code-switching.
- **6 AI enhancement providers (BYOK)** — **Groq → OpenAI → Google Gemini → Anthropic Claude → Ollama (Local) → OpenAI-Compatible**, with dynamic active-model discovery, explicit-only fallback, and automatic raw-transcript preservation if enhancement fails.
- **5 safety-hardened writing modes** — `Standard`, `Smart`, `Professional`, `Developer` (preserves code identifiers/paths/CLI flags), and `Casual`.
- **Context-aware app mapping** — automatically detects your foreground app and browser window title (`WhatsApp` → Casual, `Gmail` → Professional, `VS Code` → Developer, `Slack` → Casual, `Notion` → Smart, `Notepad` → Standard), fully editable.
- **Resilient text insertion** — auto-insert via clipboard paste (restoring previous clipboard text when feasible), preview-first, or clipboard-only mode. Preserves text with a **Copy** button if insertion ever fails (e.g., elevated Windows UIPI windows).
- **Privacy by default:**
  - Memory-only audio capture — **zero audio files saved to disk**
  - OS-native secure API key storage (never in SQLite, configs, logs, or frontend storage)
  - Optional local SQLite history is **disabled by default**
  - Analytics are **disabled by default** (opt-in only)
  - No local HTTP server for IPC — pure `stdin`/`stdout` NDJSON

---

## Architecture

```mermaid
flowchart LR
    UI["React + TypeScript + Tailwind CSS"] <-->|Tauri commands & events| RS["Rust Shell (Tauri 2)"]
    RS <-->|NDJSON over stdin/stdout| PY["Bundled Python Sidecar"]
    RS --> OS["Shortcuts · Tray · Keychain/Credential Manager · Active App · Insertion · SQLite"]
    PY --> AUD["In-Memory Audio Capture (WASAPI / CoreAudio)"]
    PY --> STT["Transcription (Groq Whisper · OpenAI · Faster-Whisper · whisper.cpp)"]
    PY --> LLM["AI Enhancement (Groq · OpenAI · Gemini · Anthropic · Ollama · Compatible)"]
```

```text
jusyap/
├── apps/desktop/                 # Tauri 2 + React 19 + TypeScript + Tailwind v4
│   ├── src/                      # Settings UI, Onboarding, Floating Widget, tests
│   └── src-tauri/                # Rust IPC supervisor, shortcuts, tray, context, insertion, SQLite, keyring
├── services/ai-engine/           # Python audio capture, STT, LLM enhancement, stdio NDJSON server
├── shared/                       # JSON Schema Draft 2020-12 IPC specs, TS contracts, design tokens
├── docs/                         # Architecture, IPC, providers, security, build, testing
├── scripts/                      # Sidecar builders (PowerShell & bash), schema validator, env check
└── .github/workflows/            # Multi-platform CI & Release Build (Windows x64 + macOS ARM64)
```

---

## Build from Source

### Prerequisites
- **Node.js 20+** & `npm`
- **Python 3.11+** & `pyinstaller`
- **Rust (`rustup`)** — Windows: VS C++ Build Tools + Windows SDK; macOS: Xcode Command Line Tools

```bash
# 1. Validate IPC schemas & run Python tests
python scripts/validate_schemas.py
cd services/ai-engine && python -m pytest && cd ../..

# 2. Install frontend dependencies, build, and test
cd apps/desktop && npm ci && npm run build && npm test && cd ../..

# 3. Run native Rust tests
cd apps/desktop/src-tauri && cargo test && cd ../../..

# 4. Run live desktop app (dev mode)
cd apps/desktop && npm run tauri dev

# 5. Package standalone sidecar + installer
pwsh scripts/build_sidecar.ps1        # Windows x64
# bash scripts/build_sidecar.sh       # macOS ARM64
cd apps/desktop && npm run tauri build -- --config src-tauri/tauri.bundle.conf.json
```

See [Development Guide](docs/DEVELOPMENT.md) and [Build & Release](docs/BUILD_AND_RELEASE.md) for details.

---

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Development Guide](docs/DEVELOPMENT.md)
- [IPC Protocol](docs/IPC_PROTOCOL.md)
- [Audio Engine](docs/AUDIO_ENGINE.md)
- [Transcription Providers](docs/TRANSCRIPTION_PROVIDERS.md)
- [AI Providers](docs/AI_PROVIDERS.md)
- [Security & Privacy](docs/SECURITY_AND_PRIVACY.md)
- [Build & Release](docs/BUILD_AND_RELEASE.md)
- [Testing & Real-Device Checklist](docs/TESTING.md)

---

## Roadmap & Status

- [x] **Phase 0:** Monorepo, Apache 2.0 `LICENSE`, IPC v1.0.0 schemas, Soft Utility design tokens, CI
- [x] **Phase 1:** Rust stdio IPC supervisor, PyInstaller sidecar, system tray, Settings shell
- [x] **Phase 2:** Global shortcuts (`toggle`/`hold`), real in-memory capture w/ 48k→16k resampling, `faster-whisper`, clipboard-paste insertion
- [x] **Phase 3:** Cloud Whisper (`groq_whisper`, `openai_whisper`), `whisper_cpp`, independent spoken/output languages, consent-gated model manager
- [x] **Phase 4:** 6 AI enhancement providers, meaning-preservation prompts, OS keychain BYOK storage, explicit-only fallback
- [x] **Phase 5:** Signature floating desktop widget (`widget.html`), 10 states, real RMS waveform, multi-monitor positioning
- [x] **Phase 6:** Native `ApplicationContextProvider` (Windows Win32 + macOS `osascript`), browser title matching, editable app-to-mode mappings
- [x] **Phase 7:** Complete 10-section Settings UI, 10-screen Onboarding, local SQLite history (off by default)
- [x] **Phase 8:** Cross-platform CI & Release installers (Windows x64 `.exe`/`.msi` + macOS ARM64 `.dmg`), UTF-8 multilingual stdio, cloud-default `v0.1.8`

---

## Contributing & License

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under the **Apache License 2.0** — see [LICENSE](LICENSE). OpenAI Whisper model weights, `faster-whisper`, and `whisper.cpp` are MIT-licensed; verify third-party model licenses before redistributing weights.
