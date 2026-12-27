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
        "httpx",
        "sounddevice",
        "numpy",
        "psutil",
        "jusyap_engine.ipc.protocol",
        "jusyap_engine.ipc.server",
        "jusyap_engine.audio.buffer",
        "jusyap_engine.audio.capture",
        "jusyap_engine.transcription.cloud_providers",
        "jusyap_engine.transcription.whisper_cpp_provider",
        "jusyap_engine.enhancement.prompts",
        "jusyap_engine.enhancement.providers",
        "jusyap_engine.models.manager",
        "jusyap_engine.providers.registry",
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[
        # Keep the bundled cloud-default sidecar lightweight and avoid PyInstaller
        # onnxruntime/pyarrow crashes; optional local faster-whisper stays importable
        # in source/dev environments.
        "faster_whisper",
        "onnxruntime",
        "ctranslate2",
        "av",
        "tokenizers",
        "huggingface_hub",
        "hf_xet",
        "pyarrow",
        "tkinter",
        "matplotlib",
        "scipy",
        "pandas",
        "jupyter",
        "jupyter_core",
        "jupyter_client",
        "notebook",
        "IPython",
        "ipykernel",
        "ipywidgets",
        "debugpy",
        "zmq",
        "tornado",
        "PIL",
        "pytest",
        "pygame",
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
