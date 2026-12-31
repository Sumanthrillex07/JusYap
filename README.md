<div align="center">

# JusYap

### Just yap. We'll handle the typing.

A free, open-source, voice-first AI desktop app for **Windows x64** *(macOS and Linux coming in a future release)*.  
Press a shortcut, speak naturally in any language, and watch clean, ready-to-send text appear right at your cursor — **no accounts, no subscriptions, and zero permanent audio storage.**

[**Website**](https://jusyap.vercel.app) · [**Download v1.0.0**](https://github.com/Sumanthrillex07/JusYap/releases/tag/v1.0.0) · [**All Releases**](https://github.com/Sumanthrillex07/JusYap/releases)

[![CI](https://github.com/Sumanthrillex07/JusYap/actions/workflows/ci.yml/badge.svg)](https://github.com/Sumanthrillex07/JusYap/actions/workflows/ci.yml)
[![Release Build](https://github.com/Sumanthrillex07/JusYap/actions/workflows/release.yml/badge.svg)](https://github.com/Sumanthrillex07/JusYap/actions/workflows/release.yml)
[![Release](https://img.shields.io/github/v/release/Sumanthrillex07/JusYap?color=7C5CE6)](https://github.com/Sumanthrillex07/JusYap/releases/latest)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-7C5CE6.svg)](LICENSE)

</div>

---

## Download (`v1.0.0`)

Standalone installers — **no Python installation required.**

| Platform | Download | Notes |
|---|---|---|
| **Windows x64 (NSIS)** | [**`JusYap_1.0.0_x64-setup.exe`**](https://github.com/Sumanthrillex07/JusYap/releases/download/v1.0.0/JusYap_1.0.0_x64-setup.exe) | **Recommended.** Unsigned Windows build — if SmartScreen warns, click **More info → Run anyway**. |
| **Windows x64 (MSI)** | [**`JusYap_1.0.0_x64_en-US.msi`**](https://github.com/Sumanthrillex07/JusYap/releases/download/v1.0.0/JusYap_1.0.0_x64_en-US.msi) | Alternative enterprise/MSI installer for Windows 10/11 x64. |

> **macOS** and **Linux** support are planned for a future release.

---

## Quick Start

1. **Install & launch JusYap.**
2. **Add your API key (BYOK):** Open **AI Models**, paste a **Groq** *(default — ultra-fast)* or **OpenAI** API key, and click **Save**.
   - Keys are stored strictly in **Windows Credential Manager**.
   - *Prefer offline transcription?* Switch **Transcription** to **TinyASR (Local)** or **whisper.cpp (Local)** (local models are only downloaded with your explicit consent).
3. **Choose your shortcuts** in **Shortcuts** *(both support conflict detection & one-click presets)*:
   - **Dictate:** `Ctrl+Shift+Space` — presets include `Ctrl+Alt+Space` & `Ctrl+Shift+D`. Supports **Toggle-to-speak** and **Hold-to-speak**.
   - **Paste Last Transcript:** `Ctrl+Alt+V` — pastes your latest transcript at the current cursor from anywhere.
4. **Start yapping:** Click inside Notepad, VS Code, Gmail, Slack, WhatsApp, or any browser text box → press your shortcut → speak → stop → clean text lands right at your cursor.

---

## Default Keyboard Shortcuts

| Action | Shortcut (Windows) | Configurable |
|---|---|---|
| Start / Stop Dictation | `Ctrl+Shift+Space` | Yes (**Shortcuts** → presets & custom) |
| Paste Last Transcript | `Ctrl+Alt+V` | Yes (**Shortcuts** → conflict checked) |
| Transform Selected Text | `Ctrl+Alt+T` | Yes (**Shortcuts** → conflict checked) |

---

## Highlights

- **Light, Dark & System themes** — clean, minimal interface built to stay out of your way.
- **Borderless floating pill** — always-on-top dictation widget with a real microphone waveform, multi-monitor support, non-focus-stealing controls, and live streaming captions.
- **Local or cloud transcription:**
  - **TinyASR (Local)** — lightweight, live-streaming speech-to-text by Telegram with no API key required (~30–37 MB on-demand packs for English, Hindi, Telugu & more)
  - **`whisper.cpp` (Local)** — optional offline Whisper models downloaded only with your consent
  - **Groq Whisper & OpenAI (Cloud BYOK)** — ultra-fast cloud accuracy with multilingual & code-switching support
- **6 AI writing providers (BYOK)** — **Groq**, **OpenAI**, **Google Gemini**, **Anthropic Claude**, **Ollama (Local)**, and **OpenAI-Compatible**.
- **5 writing modes** — `Standard`, `Smart`, `Professional`, `Developer`, and `Casual`.
- **Context-aware app mapping** — automatically picks the right tone per app (`WhatsApp` → Casual, `Gmail` → Professional, `VS Code` → Developer, `Slack` → Casual, `Notion` → Smart, `Notepad` → Standard); fully editable.
- **Reliable cursor pasting** — pastes cleanly into your active app, with automatic clipboard fallback if a window can't accept automated typing (such as Administrator apps).
- **Recent Transcripts (Last 10)** — kept locally across restarts and accessible from the **Recent** tab, the system tray, or **`Ctrl+Alt+V`**.
- **Personal Dictionary** — teach JusYap your names, brands, acronyms, and technical terms (`lang graph → LangGraph`, `pg vector → pgvector`) with categories, search, toggles, and JSON import/export.
- **Voice-Powered Text Transformation (`Ctrl+Alt+T`)** — select text in any app, speak an instruction (*"make this polite"*, *"convert to bullet points"*, *"write as a git commit message"*), review the result (`Result` / `Original`), and click **Replace**, **Copy**, **Try again**, or **Cancel**. Nothing transformed is saved to history.

---

## Privacy & Security by Default

- **Memory-only audio** — microphone buffers live strictly in RAM, are zeroed on stop/cancel, and are **never saved to disk**.
- **OS-native credential storage** — API keys live only in **Windows Credential Manager** (never in SQLite, configs, logs, or frontend storage).
- **Local-first storage** — your last 10 final transcripts stay in local SQLite on your device; optional full **History** (`Basic` / `Advanced`) is **disabled by default**.
- **No silent cloud fallback** — explicit-only provider fallback; raw transcript preserved if enhancement fails.
- **No mandatory accounts, no telemetry** — analytics are **disabled by default** (opt-in only).
- **No local HTTP server for IPC** — Rust and Python communicate strictly over `stdin`/`stdout` NDJSON (`stderr` logs only).

---

## Tips for Best Accuracy & Speed

- **Set Spoken Language** explicitly (e.g. `en`) instead of `auto` when speaking one language for faster transcription and better accuracy on short clips.
- **Pick `Standard` or `Developer`** when you want minimal rewriting and exact terms preserved; turn enhancement off when raw speed matters most.
- **Avoid shortcut conflicts** on classic menu-bar apps by switching the dictation shortcut to `Ctrl+Shift+D`.
- **Administrator apps:** Windows blocks automated typing into elevated windows from standard apps — JusYap detects this automatically, keeps your text on the clipboard, and shows `Copied (Admin app) · Ctrl+V`.

---

## Architecture

```mermaid
flowchart LR
    WEB["Marketing Site (apps/web · Vercel)"]
    UI["Desktop UI & Floating Widget (React 19 + TS + Tailwind v4)"] <-->|Tauri commands & events| RS["Rust Shell (Tauri 2)"]
    RS <-->|NDJSON over stdin/stdout| PY["Bundled Python Sidecar"]
    RS --> OS["Global Shortcuts · Tray · Credential Manager · Active App · Text Insertion · SQLite · TinyASR (Local)"]
    PY --> AUD["In-Memory Audio Capture"]
    PY --> STT["Transcription (Groq · OpenAI · whisper.cpp)"]
    PY --> LLM["AI Enhancement (Groq · OpenAI · Gemini · Anthropic · Ollama · Compatible)"]
```

```text
JusYap/
├── apps/
│   ├── desktop/                  # Tauri 2 + React 19 + TypeScript + Tailwind v4 (see apps/desktop/README.md)
│   │   ├── src/                  # 11-section Settings UI, Onboarding, Floating Widget, tests
│   │   └── src-tauri/            # Rust IPC supervisor, shortcuts, tray, context, insertion, SQLite, keyring
│   └── web/                      # Editorial marketing website deployed to jusyap.vercel.app (see apps/web/README.md)
├── services/
│   └── ai-engine/                # Python audio, STT, LLM enhancement, stdio NDJSON server (see services/ai-engine/README.md)
├── shared/                       # JSON Schema Draft 2020-12 IPC specs, TS contracts, design tokens
├── scripts/                      # Sidecar builders (PowerShell & bash), schema validator, env check
└── .github/workflows/            # CI & Release Build workflows
```

---

## Build from Source

### Prerequisites
- **Node.js 20+** & `npm`
- **Python 3.11+** & `pyinstaller`
- **Rust (`rustup`)** — Windows: VS C++ Build Tools + Windows SDK

```bash
# 1. Validate IPC schemas & run Python tests (incl. real stdio subprocess E2E)
python scripts/validate_schemas.py
cd services/ai-engine && python -m pytest && cd ../..

# 2. Install desktop frontend dependencies, test, and build
cd apps/desktop && npm ci && npm test -- --run && npm run build && cd ../..

# 3. Build marketing site
cd apps/web && npm ci && npm run build && cd ../..

# 4. Run native Rust tests (incl. SQLite persistence & sidecar resolution)
cd apps/desktop/src-tauri && cargo test && cd ../../..

# 5. Run live desktop app in dev mode
cd apps/desktop && npm run tauri dev

# 6. Build standalone sidecar + installers (Windows x64)
pwsh scripts/build_sidecar.ps1
cd apps/desktop && npm run tauri build -- --config src-tauri/tauri.bundle.conf.json
```

---

## Contributing & License

Contributions, bug reports, and ideas are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under the **Apache License 2.0** — see [LICENSE](LICENSE). OpenAI Whisper model weights, `faster-whisper`, and `whisper.cpp` are MIT-licensed; verify third-party model licenses before redistributing weights.
