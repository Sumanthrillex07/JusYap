# Build & Release

## Targets
1. **Windows x64** (`x86_64-pc-windows-msvc`) — MSI/NSIS installer *(available now)*
2. **macOS** & **Linux** — planned for a future release

## Sidecar Packaging (Phase 1+)
Build the target-triple-suffixed sidecar binary into `apps/desktop/src-tauri/binaries/`:

```powershell
pwsh scripts/build_sidecar.ps1
```

Outputs:
- `jusyap-engine-x86_64-pc-windows-msvc.exe`
- `jusyap-engine-aarch64-apple-darwin`

On Windows, the PyInstaller spec uses `console=True` so `stdin`/`stdout`/`stderr` pipes remain attached, while the Rust supervisor spawns the process with `CREATE_NO_WINDOW` (`0x08000000`) so no console window flashes.

When bundling the final installer with Tauri, merge `tauri.bundle.conf.json` (which enables `bundle.externalBin: ["binaries/jusyap-engine"]`) so fresh source checkouts can still run `cargo check` before building the sidecar binary:

```bash
cd apps/desktop
npm run tauri build -- --config src-tauri/tauri.bundle.conf.json
```

## Signing, Notarization & Updates (Phase 8)
- Code-sign Windows binaries before public distribution.
- Sign and notarize macOS app bundles/DMGs with Apple Developer ID.
- Use Tauri updater plugin with signed updates, manual + automatic checks, explicit user confirmation, and `stable` / opt-in `beta` channels.
