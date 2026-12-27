# JusYap Desktop App

Tauri 2 + React 19 + TypeScript + Tailwind CSS v4 desktop shell and floating recording widget for **JusYap**.

## Structure

- `src/` — 12-section Settings UI (General, Voice, **Recent**, Shortcuts, Transcription, AI Models, Writing, **Dictionary**, Applications, Appearance, Privacy, About), 10-step Onboarding, Ivory & Soft Violet theme tokens (`src/styles/tokens.css`).
- `src/widget/` — Frameless, non-activating (`WS_EX_NOACTIVATE`), borderless floating desktop widget (`widget.html`) driven by a race-safe `widgetStateMachine`.
- `src-tauri/` — Native Rust core handling the stdio NDJSON sidecar supervisor, global shortcuts (`Ctrl+Shift+Space` dictation + `Ctrl+Alt+V` paste-last), system tray (with live Recent-5 submenu), active-app detection, hardened Win32 cursor pasting, OS keychain BYOK storage, and SQLite persistence.

## Commands

```bash
npm ci                 # Install dependencies
npm test -- --run      # Run Vitest suite (19 tests)
npm run build          # Type-check & Vite build
npm run tauri dev      # Launch live desktop app (dev mode)
cargo test             # (from src-tauri/) Run Rust unit & SQLite tests (10 tests)
```

To build standalone installers (after running `scripts/build_sidecar.ps1` / `.sh`):

```bash
npm run tauri build -- --config src-tauri/tauri.bundle.conf.json
```

See the root [README](../../README.md) and [Development Guide](../../docs/DEVELOPMENT.md).
