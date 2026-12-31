# JusYap Desktop App

Tauri 2 + React 19 + TypeScript + Tailwind CSS v4 desktop shell and floating recording widget for **JusYap**.

## Structure

- `src/` — 12-section Settings UI (General, Voice, **Recent**, Shortcuts, Transcription, AI Models, Writing, **Dictionary**, Applications, Appearance, Privacy, About), 10-step Onboarding, Light/Dark/System themes (`src/styles/tokens.css`).
- `src/widget/` — Frameless, non-focus-stealing floating desktop widget (`widget.html`).
- `src-tauri/` — Native Rust core handling the local sidecar, global shortcuts (`Ctrl+Shift+Space`, `Ctrl+Alt+V`, `Ctrl+Alt+T`), system tray, active-app detection, cursor pasting, OS keychain storage, SQLite, and TinyASR.

## Commands

```bash
npm ci                 # Install dependencies
npm test -- --run      # Run Vitest suite
npm run build          # Type-check & Vite build
npm run tauri dev      # Launch live desktop app (dev mode)
cargo test             # (from src-tauri/) Run Rust unit & SQLite tests
```

To build standalone installers (after running `scripts/build_sidecar.ps1` / `.sh`):

```bash
npm run tauri build -- --config src-tauri/tauri.bundle.conf.json
```

See the root [README](../../README.md).
