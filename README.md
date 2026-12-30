<div align="center">

# JusYap

### Just yap. We'll handle the typing.

A free, open-source, voice-first AI desktop app for **Windows x64** *(macOS and Linux coming in a future release)*.  
Press a shortcut, speak naturally in any language, and watch clean, ready-to-send text appear right at your cursor — **no accounts, no subscriptions, and zero permanent audio storage.**

[**Website**](https://jusyap.vercel.app) · [**Download v1.0.0**](https://github.com/Sumanthrillex07/JusYap/releases/tag/v1.0.0) · [**All Releases**](https://github.com/Sumanthrillex07/JusYap/releases) · [**Documentation**](docs/ARCHITECTURE.md)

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

- **Editorial Ivory & Soft Violet UI** — matches [jusyap.vercel.app](https://jusyap.vercel.app) (`#F8F7F2`, `#171717`, `#A78BFA`, `#7C5CE6`, `#D9CCFF`) with a complementary obsidian-violet **Dark mode** and **System** preference.
- **Borderless, non-focus-stealing floating pill** — frameless always-on-top widget with 10 distinct states, real RMS microphone waveform, active-monitor positioning (`MonitorFromWindow`), `WS_EX_NOACTIVATE` (clicking Stop/Cancel never steals focus), zero Windows 11 ghost DWM borders, and automatic native hiding.
- **High-accuracy, low-latency speech pipeline:**
  - Exact anti-aliased **3:1 decimation (`48 kHz → 16 kHz`)** for crisp speech on Windows WASAPI mics
  - DC-offset removal and gentle **quiet-mic normalization** without clipping or boosting silence
  - Non-blocking audio level emission so stdout backpressure can never drop mic frames
  - Pooled keep-alive HTTP connections (eliminates repeated TLS handshakes)
  - Dead-air **Whisper hallucination filter** & repetition-loop suppression
  - Defaults to **Groq Whisper** (`whisper-large-v3` for multilingual/auto-detect, `whisper-large-v3-turbo` for English) with `temperature=0`, UTF-8 support (Hindi, Telugu, English, emojis, code-switching), and proper `/audio/translations` model routing (`whisper-1` / `whisper-large-v3`).
- **6 AI enhancement providers (BYOK)** — **Groq** (`openai/gpt-oss-20b` default w/ dynamic model discovery) → **OpenAI** → **Google Gemini** → **Anthropic Claude** → **Ollama (Local)** → **OpenAI-Compatible**, running at `temperature=0.0` with XML/preamble/quote cleanup and a runaway-rewrite guard.
- **5 safety-hardened writing modes** — `Standard`, `Smart`, `Professional`, `Developer` *(preserves code identifiers, paths, flags, and APIs)*, and `Casual`.
- **Context-aware app mapping** — detects your foreground app and browser window title (`WhatsApp` → Casual, `Gmail` → Professional, `VS Code` → Developer, `Slack` → Casual, `Notion` → Smart, `Notepad` → Standard); fully editable.
- **Resilient cursor pasting** — per-operation saved target `HWND` restoration (`SW_RESTORE` + `BringWindowToTop` + `SetForegroundWindow`), UIPI elevation detection, modifier-release waiting with `Alt`/`Win` mask, scan-code `Ctrl+V` synthesis, `1.5s–2.2s` sequence-guarded clipboard restore, and honest `Copied · press Ctrl+V` / `Copied (Admin app) · Ctrl+V` fallback feedback.
- **Recent Transcripts (Last 10) + System Tray** — last 10 final transcripts persisted locally in SQLite across restarts (saved *before* insertion so nothing is ever lost), accessible from the **Recent** tab (**Copy / Paste / Delete / Paste Latest / Clear All**), the tray **Recent Transcripts** submenu, and **`Ctrl+Alt+V`**.
- **Personal Dictionary** — teach JusYap your names, products, acronyms, and technical terms (`lang graph → LangGraph`, `pg vector → pgvector`). Stored locally in SQLite with preset & custom categories, search, enable/disable toggles, and JSON import/export. Integrates across the pipeline: budgeted pre-STT vocabulary hints (`groq_whisper`, `openai_whisper`, `faster_whisper`), boundary-safe deterministic single-pass replacement (works even when AI enhancement is off, skipping case-only single-word edits in `Developer` mode), relevance-filtered AI enhancement context (capped at 15 entries), and a gentle post-enhancement safety check.
- **Voice-Powered Text Transformation (`Ctrl+Alt+T`)** — select text in any Windows app, press `Ctrl+Alt+T`, speak (or type) an open-ended instruction (*"make this polite"*, *"convert to bullet points"*, *"write as a git commit message"*), review the result with a compact **`Result` / `Original`** toggle inside a dedicated floating window, and click **Replace**, **Copy**, **Try again**, or **Cancel**. Uses `GetClipboardSequenceNumber()` to detect empty selections safely without reading stale clipboard data, restores previous text clipboards *(note: non-text items like images/files may be replaced when simulating `Ctrl+C`)*, integrates relevant Personal Dictionary entries, and **never persists** selected text, instructions, or transformed results.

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

- **Set Spoken Language** explicitly (e.g. `en`) instead of `auto` when speaking one language — switches Groq to faster `whisper-large-v3-turbo` and avoids language drift on short clips.
- **Pick `Standard` or `Developer`** when you want minimal rewriting and exact terms preserved; turn enhancement off when raw speed matters most.
- **Avoid `Alt` conflicts** on classic menu-bar apps by switching the dictation shortcut to `Ctrl+Shift+D`.
- **Elevated (Administrator) apps:** Windows UIPI blocks `SendInput` from standard apps into Admin windows — JusYap detects this automatically, keeps the transcript in your clipboard, and displays `Copied (Admin app) · Ctrl+V`.

---

## Architecture

```mermaid
flowchart LR
    WEB["Marketing Site (apps/web · Vercel)"]
    UI["Desktop UI & Floating Widget (React 19 + TS + Tailwind v4)"] <-->|Tauri commands & events| RS["Rust Shell (Tauri 2)"]
    RS <-->|NDJSON over stdin/stdout| PY["Bundled Python Sidecar"]
    RS --> OS["Global Shortcuts · Tray · Keychain/Credential Manager · Active App · Win32 Insertion · SQLite"]
    PY --> AUD["In-Memory Audio (WASAPI / CoreAudio · Anti-Aliased 48k→16k)"]
    PY --> STT["Transcription (Groq Whisper · OpenAI · Faster-Whisper · whisper.cpp)"]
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
├── docs/                         # Architecture, IPC, providers, security, build, testing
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

See [Development Guide](docs/DEVELOPMENT.md) and [Build & Release](docs/BUILD_AND_RELEASE.md) for details.

---

## Documentation

| Doc | Contents |
|---|---|
| [Architecture](docs/ARCHITECTURE.md) | Monorepo layout, process boundaries, lifecycle |
| [Development Guide](docs/DEVELOPMENT.md) | Local setup & build guide |
| [IPC Protocol](docs/IPC_PROTOCOL.md) | NDJSON `stdin`/`stdout` message schemas (`v1.0.0`) |
| [Audio Engine](docs/AUDIO_ENGINE.md) | Capture, resampling, silence trimming, limits |
| [Transcription Providers](docs/TRANSCRIPTION_PROVIDERS.md) | Cloud & local STT setup and extension guide |
| [AI Providers](docs/AI_PROVIDERS.md) | 6 enhancement providers, modes, safety rules |
| [Security & Privacy](docs/SECURITY_AND_PRIVACY.md) | Threat model, key storage, retention invariants |
| [Build & Release](docs/BUILD_AND_RELEASE.md) | Packaging, signing, notarization, channels |
| [Testing](docs/TESTING.md) | Unit, integration, E2E, and real-device checklist |

---

## Release Status

- [x] **Phase 0:** Monorepo, Apache 2.0 `LICENSE`, IPC `v1.0.0` schemas, design tokens, CI
- [x] **Phase 1:** Rust stdio IPC supervisor, PyInstaller sidecar, system tray, Settings shell
- [x] **Phase 2:** Global shortcuts (`toggle`/`hold`), real in-memory capture, `faster-whisper`, clipboard-paste insertion
- [x] **Phase 3:** Cloud Whisper (`groq_whisper`, `openai_whisper`), `whisper_cpp`, spoken/output languages, consent-gated model manager
- [x] **Phase 4:** 6 AI enhancement providers, meaning-preservation prompts, OS keychain BYOK, explicit-only fallback
- [x] **Phase 5:** Signature floating widget (`widget.html`), 10 states, real RMS waveform, multi-monitor, zero DWM ghost border
- [x] **Phase 6:** Native `ApplicationContextProvider`, browser title matching, editable app-to-mode mappings, hardened Win32 cursor insertion
- [x] **Phase 7:** 12-section Settings UI (incl. **Recent** & **Dictionary**), 10-screen Onboarding, SQLite recent-10 + optional History
- [x] **Phase 8:** Public **`v1.0.0`** release — Windows x64 `.exe`/`.msi` with **TinyASR local live-streaming STT** (direct pure-Rust, zero temp files, on-demand ~30–37 MB packs, Apache-2.0, exact-first mic selection, Indic boundary-safe dictionary, clean temp-file cleanup), **Option A clean provider list** (hides unavailable `Faster-Whisper`), **persistent SQLite settings across restarts** (all non-secret preferences incl. selected mic name; API keys stay strictly in OS Credential Manager), **synced IPC Draft 2020-12 schemas**, **on-demand `whisper.cpp` offline models**, **privacy-safe local `jusyap.log` + Open Logs Folder**, **fast idempotent close/quit + full Windows process-tree shutdown**, **signed in-app auto-updater**, unified `jusyap.` branding matching [jusyap.vercel.app](https://jusyap.vercel.app), single-instance focus, live engine state sync, SQLite WAL + resilient Recent Transcripts, Personal Dictionary, and Voice-Powered Text Transformation (`Ctrl+Alt+T`)
- [ ] **Future:** macOS and Linux support

---

## Contributing & License

Contributions, bug reports, and ideas are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under the **Apache License 2.0** — see [LICENSE](LICENSE). OpenAI Whisper model weights, `faster-whisper`, and `whisper.cpp` are MIT-licensed; verify third-party model licenses before redistributing weights.
