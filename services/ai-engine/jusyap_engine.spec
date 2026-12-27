# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller spec for the JusYap stdio JSON-RPC AI engine sidecar."""

from pathlib import Path

engine_root = Path(SPECPATH)

a = Analysis(
    [str(engine_root / "jusyap_engine" / "__main__.py")],
    pathex=[str(engine_root)],
    binaries=[],
    datas=[],
    hiddenimports=[
        "pydantic",
        "pydantic_core",
        "jusyap_engine.ipc.protocol",
        "jusyap_engine.ipc.server",
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[
        "tkinter",
        "matplotlib",
        "scipy",
        "pandas",
        "jupyter",
        "notebook",
        "IPython",
        "pytest",
    ],
    noarchive=False,
    optimize=1,
)

pyz = PYZ(a.pure)

# NOTE: console=True is intentional on Windows so stdin/stdout pipes stay attached.
# The Rust supervisor spawns the sidecar with CREATE_NO_WINDOW (0x08000000) so no
# visible console window ever flashes for the user.
exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,
    [],
    name="jusyap-engine",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=True,
    disable_windowed_traceback=False,
)
