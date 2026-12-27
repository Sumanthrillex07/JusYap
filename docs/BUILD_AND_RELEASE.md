# Build & Release

## Targets
1. **Windows x64** (`x86_64-pc-windows-msvc`) — MSI/NSIS installer
2. **macOS Apple Silicon** (`aarch64-apple-darwin`) — DMG

## Sidecar Packaging (Phase 1+)
Tauri expects target-triple-suffixed sidecar binaries inside `apps/desktop/src-tauri/binaries/`:
- `jusyap-engine-x86_64-pc-windows-msvc.exe`
- `jusyap-engine-aarch64-apple-darwin`

PyInstaller builds these per architecture so end users do not need Python installed.

## Signing, Notarization & Updates (Phase 8)
- Code-sign Windows binaries before public distribution.
- Sign and notarize macOS app bundles/DMGs with Apple Developer ID.
- Use Tauri updater plugin with signed updates, manual + automatic checks, explicit user confirmation, and `stable` / opt-in `beta` channels.
