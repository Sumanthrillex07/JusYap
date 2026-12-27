# Development Guide

## Prerequisites

| Tool | Required For | Notes |
|---|---|---|
| Node.js 20+ & npm | Frontend & Tauri CLI | Verified with Node 24.15 / npm 11.12 |
| Python 3.11+ | AI engine & scripts | Verified with Python 3.12.1 & `uv` 0.11 |
| Rust (`rustup`) | Tauri desktop shell | Windows: `stable-x86_64-pc-windows-msvc`; macOS: `aarch64-apple-darwin` |
| VS C++ Build Tools | Windows Rust linking | Workload: "Desktop development with C++" + Windows SDK |
| WebView2 Runtime | Windows Tauri runtime | Pre-installed on Windows 11 |
| Xcode CLI Tools | macOS Rust linking | `xcode-select --install` |
| PyInstaller | Sidecar binary packaging | Phase 1+ (`pyinstaller` builds architecture-specific sidecar) |

Check your local machine anytime:

```powershell
pwsh scripts/check_env.ps1
```

## Installing Missing Windows Rust Toolchain

Run in an elevated terminal when ready to compile Phase 1+ native binaries:

```powershell
winget install --id Rustlang.Rustup --exact
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

After restarting your terminal:

```powershell
rustup default stable-x86_64-pc-windows-msvc
rustup show
```

## Disk Space Tip

Rust `target/` directories and local Whisper models can consume several GB. Keep local models in a configurable directory on a drive with sufficient free space (e.g., avoid filling small partitions).

## Running Checks

```bash
# Schema validation
python scripts/validate_schemas.py

# Python engine tests
cd services/ai-engine && python -m pytest

# Frontend typecheck, build, and tests
cd apps/desktop && npm run build && npm test

# Rust check (once Rust toolchain is installed)
cd apps/desktop/src-tauri && cargo check && cargo test
```
