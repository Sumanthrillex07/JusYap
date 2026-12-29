"""Local Whisper model discovery, hardware recommendation, and pure-HTTP downloads.

Design:
- Keeps the desktop installer lightweight (~35 MB) by downloading the official MIT-licensed
  `whisper.cpp` CLI runtime (~4 MB on Windows x64, SHA-256 verified) and GGML `.bin` model
  weights on demand using `httpx` + Python stdlib (no `huggingface_hub`, `faster_whisper`,
  `ctranslate2`, or `onnxruntime` required inside the bundled sidecar).
- Also detects legacy `faster-whisper` HuggingFace snapshot directories when present in
  source/dev environments.
- Never downloads anything without explicit user consent.
"""

from __future__ import annotations

import hashlib
import logging
import os
import shutil
import sys
import tempfile
import threading
import zipfile
from collections.abc import Callable
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

import httpx

from jusyap_engine.models import LocalModelSpec
from jusyap_engine.transcription.faster_whisper_provider import default_models_dir

logger = logging.getLogger(__name__)

# Official MIT-licensed ggml-org/whisper.cpp v1.8.4 Windows x64 CPU runtime (~4.0 MB).
WHISPER_CPP_WIN_X64_URL = (
    "https://github.com/ggml-org/whisper.cpp/releases/download/v1.8.4/whisper-bin-x64.zip"
)
WHISPER_CPP_WIN_X64_SHA256 = (
    "74f973345cb52ef5ba3ec9e7e7af8e48cc8c71722d1528603b80588a11f82e3e"
)
GGML_BASE_URL = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main"


@dataclass(frozen=True, slots=True)
class ModelStatusInfo:
    model_id: str
    provider_id: str
    display_name: str
    description: str
    size_bytes: int
    min_ram_gb: float
    license_id: str
    installed: bool
    recommended: bool
    compatible: bool
    hf_repo: str | None = None
    install_path: str | None = None


CATALOG: tuple[tuple[LocalModelSpec, str | None], ...] = (
    (
        LocalModelSpec(
            model_id="tiny",
            provider_id="whisper_cpp",
            display_name="Whisper Tiny",
            description="Fastest local model (~75 MB). Best for quick English notes on modest CPUs.",
            size_bytes=77_691_713,
            min_ram_gb=2.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-tiny",
    ),
    (
        LocalModelSpec(
            model_id="base",
            provider_id="whisper_cpp",
            display_name="Whisper Base",
            description="Balanced speed and accuracy (~145 MB). Recommended default for laptops.",
            size_bytes=147_951_465,
            min_ram_gb=4.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-base",
    ),
    (
        LocalModelSpec(
            model_id="small",
            provider_id="whisper_cpp",
            display_name="Whisper Small",
            description="Strong multilingual & code-switching accuracy (~465 MB). Needs ~6+ GB RAM.",
            size_bytes=487_601_967,
            min_ram_gb=6.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-small",
    ),
    (
        LocalModelSpec(
            model_id="medium",
            provider_id="whisper_cpp",
            display_name="Whisper Medium",
            description="High accuracy (~1.5 GB). Slower on CPU; recommended with 16 GB RAM.",
            size_bytes=1_533_763_059,
            min_ram_gb=12.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-medium",
    ),
    (
        LocalModelSpec(
            model_id="large-v3-turbo",
            provider_id="whisper_cpp",
            display_name="Whisper Large v3 Turbo",
            description="Best multilingual accuracy (~1.6 GB). Requires fast CPU and 16+ GB RAM.",
            size_bytes=1_624_555_275,
            min_ram_gb=16.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-large-v3-turbo",
    ),
)

GGML_FILENAMES: dict[str, str] = {
    "tiny": "ggml-tiny.bin",
    "base": "ggml-base.bin",
    "small": "ggml-small.bin",
    "medium": "ggml-medium.bin",
    "large-v3-turbo": "ggml-large-v3-turbo.bin",
}


def detect_system_ram_gb() -> float:
    """Best-effort total RAM detection in GB without failing if psutil is absent."""
    try:
        import psutil

        return round(psutil.virtual_memory().total / (1024**3), 1)
    except Exception:
        return 8.0


def recommend_model_id(total_ram_gb: float) -> str:
    if total_ram_gb >= 12.0:
        return "small"
    if total_ram_gb >= 6.0:
        return "base"
    return "tiny"


def _is_windows() -> bool:
    return os.name == "nt" or sys.platform == "win32"


def _safe_extract_zip(zip_path: Path, dest_dir: Path) -> None:
    """Extract zip safely without allowing path traversal (Zip Slip)."""
    dest_resolved = dest_dir.resolve()
    with zipfile.ZipFile(zip_path, "r") as zf:
        for member in zf.infolist():
            if member.is_dir():
                continue
            target = (dest_dir / Path(member.filename).name).resolve()
            if dest_resolved not in target.parents and target != dest_resolved:
                continue
            # Only extract the executable and its runtime DLLs/shared libs.
            suffix = target.suffix.lower()
            if suffix in (".exe", ".dll", ".dylib", ".so") or target.name.startswith("whisper-cli"):
                with zf.open(member, "r") as src, target.open("wb") as out:
                    shutil.copyfileobj(src, out)


class ModelManager:
    """Manages on-demand whisper.cpp runtime + GGML Whisper model downloads and cleanup."""

    def __init__(self, models_dir: Path | None = None) -> None:
        self.models_dir = models_dir or default_models_dir()
        self._cancel_flags: dict[str, threading.Event] = {}
        self._lock = threading.Lock()

    def set_models_dir(self, path: Path) -> None:
        self.models_dir = path

    @property
    def bin_dir(self) -> Path:
        return self.models_dir / "bin"

    def ggml_model_path(self, model_id: str) -> Path | None:
        filename = GGML_FILENAMES.get(model_id)
        if not filename:
            return None
        return self.models_dir / filename

    def whisper_cpp_binary_path(self) -> Path | None:
        if self.bin_dir.is_dir():
            for name in ("whisper-cli.exe", "whisper-cli"):
                candidate = self.bin_dir / name
                if candidate.is_file():
                    return candidate
        which = shutil.which("whisper-cli") or shutil.which("whisper-cpp")
        return Path(which) if which else None

    def _model_cache_path(self, hf_repo: str) -> Path:
        slug = "models--" + hf_repo.replace("/", "--")
        return self.models_dir / slug

    def _is_installed(self, model_id: str, hf_repo: str | None) -> tuple[bool, Path | None, str]:
        ggml = self.ggml_model_path(model_id)
        if ggml and ggml.is_file() and ggml.stat().st_size > 0:
            return True, ggml, "whisper_cpp"
        if hf_repo:
            candidate = self._model_cache_path(hf_repo)
            if candidate.is_dir() and any(candidate.rglob("model.bin")):
                return True, candidate, "faster_whisper"
        return False, None, "whisper_cpp"

    def get_catalog_entry(self, model_id: str) -> tuple[LocalModelSpec, str | None] | None:
        for spec, repo in CATALOG:
            if spec.model_id == model_id:
                return spec, repo
        return None

    def list_models(self) -> dict[str, Any]:
        ram_gb = detect_system_ram_gb()
        recommended_id = recommend_model_id(ram_gb)
        free_bytes = 0
        try:
            for ancestor in (self.models_dir, *self.models_dir.parents):
                if ancestor.exists():
                    free_bytes = shutil.disk_usage(ancestor).free
                    break
        except OSError:
            pass

        items: list[dict[str, Any]] = []
        for spec, repo in CATALOG:
            installed, install_path, resolved_provider = self._is_installed(spec.model_id, repo)
            info = ModelStatusInfo(
                model_id=spec.model_id,
                provider_id=resolved_provider,
                display_name=spec.display_name,
                description=spec.description,
                size_bytes=spec.size_bytes,
                min_ram_gb=spec.min_ram_gb,
                license_id=spec.license_id,
                installed=installed,
                recommended=(spec.model_id == recommended_id),
                compatible=(ram_gb >= spec.min_ram_gb),
                hf_repo=repo,
                install_path=str(install_path) if install_path else None,
            )
            items.append(asdict(info))

        return {
            "models_dir": str(self.models_dir),
            "system_ram_gb": ram_gb,
            "free_disk_bytes": free_bytes,
            "recommended_model_id": recommended_id,
            "whisper_cpp_ready": self.whisper_cpp_binary_path() is not None,
            "models": items,
        }

    def cancel_download(self, model_id: str) -> bool:
        with self._lock:
            flag = self._cancel_flags.get(model_id)
            if flag is None:
                return False
            flag.set()
            return True

    def ensure_whisper_cpp_runtime(
        self,
        *,
        cancel_event: threading.Event | None = None,
        client: httpx.Client | None = None,
    ) -> Path:
        existing = self.whisper_cpp_binary_path()
        if existing:
            return existing
        if not _is_windows():
            raise RuntimeError(
                "Automatic whisper.cpp download is currently supported on Windows x64 only. "
                "Install 'whisper-cli' manually on this OS."
            )

        self.bin_dir.mkdir(parents=True, exist_ok=True)
        owns_client = client is None
        http = client or httpx.Client(follow_redirects=True, timeout=httpx.Timeout(30.0, read=60.0))
        try:
            with tempfile.TemporaryDirectory(prefix="jusyap-wcpp-dl-") as tmpdir:
                zip_path = Path(tmpdir) / "whisper-bin-x64.zip"
                hasher = hashlib.sha256()
                with http.stream("GET", WHISPER_CPP_WIN_X64_URL) as resp:
                    resp.raise_for_status()
                    with zip_path.open("wb") as out:
                        for chunk in resp.iter_bytes(chunk_size=131_072):
                            if cancel_event and cancel_event.is_set():
                                raise RuntimeError("Runtime download cancelled.")
                            out.write(chunk)
                            hasher.update(chunk)

                digest = hasher.hexdigest().lower()
                if digest != WHISPER_CPP_WIN_X64_SHA256:
                    raise RuntimeError(
                        "whisper.cpp runtime checksum mismatch — download aborted for safety."
                    )
                _safe_extract_zip(zip_path, self.bin_dir)
        finally:
            if owns_client:
                http.close()

        binary = self.whisper_cpp_binary_path()
        if not binary:
            raise RuntimeError("whisper.cpp archive extracted, but 'whisper-cli.exe' was not found.")
        logger.info("Installed whisper.cpp runtime at %s", binary)
        return binary

    def download_model(
        self,
        model_id: str,
        *,
        on_progress: Callable[[dict[str, Any]], None] | None = None,
        client: httpx.Client | None = None,
    ) -> Path:
        entry = self.get_catalog_entry(model_id)
        if entry is None:
            raise ValueError(f"Unknown model_id '{model_id}'")
        spec, _ = entry
        target = self.ggml_model_path(model_id)
        filename = GGML_FILENAMES.get(model_id)
        if not target or not filename:
            raise ValueError(f"Model '{model_id}' does not support automated download.")

        cancel_event = threading.Event()
        with self._lock:
            self._cancel_flags[model_id] = cancel_event

        def emit(
            downloaded: int,
            total: int,
            status: str,
            error: str | None = None,
        ) -> None:
            pct = 0.0 if total <= 0 else round(min(100.0, (downloaded / total) * 100.0), 1)
            if on_progress:
                payload: dict[str, Any] = {
                    "model_id": model_id,
                    "downloaded_bytes": max(0, downloaded),
                    "total_bytes": max(0, total),
                    "percent": pct,
                    "status": status,
                }
                if error:
                    payload["error"] = error
                on_progress(payload)

        part_path = target.with_suffix(".bin.part")
        owns_client = client is None
        http = client or httpx.Client(follow_redirects=True, timeout=httpx.Timeout(30.0, read=120.0))
        try:
            self.models_dir.mkdir(parents=True, exist_ok=True)
            emit(0, spec.size_bytes, "queued")

            # Step 1: Ensure the tiny (~4 MB) official whisper.cpp runtime is ready.
            if not self.whisper_cpp_binary_path():
                emit(0, spec.size_bytes, "installing_runtime")
                self.ensure_whisper_cpp_runtime(cancel_event=cancel_event, client=http)

            if cancel_event.is_set():
                emit(0, spec.size_bytes, "cancelled")
                raise RuntimeError(f"Download cancelled for '{model_id}'.")

            # Step 2: Stream the GGML model file atomically to `.part` then rename.
            url = f"{GGML_BASE_URL}/{filename}"
            downloaded = 0
            last_emit_bytes = 0
            with http.stream("GET", url) as resp:
                resp.raise_for_status()
                header_len = resp.headers.get("content-length")
                total_bytes = int(header_len) if header_len and header_len.isdigit() else spec.size_bytes
                emit(0, total_bytes, "downloading")
                with part_path.open("wb") as out:
                    for chunk in resp.iter_bytes(chunk_size=262_144):
                        if cancel_event.is_set():
                            raise RuntimeError(f"Download cancelled for '{model_id}'.")
                        out.write(chunk)
                        downloaded += len(chunk)
                        if downloaded - last_emit_bytes >= 512_000 or downloaded >= total_bytes:
                            last_emit_bytes = downloaded
                            emit(downloaded, total_bytes, "downloading")

            if part_path.stat().st_size == 0:
                raise RuntimeError(f"Downloaded file for '{model_id}' was empty.")
            part_path.replace(target)
            emit(downloaded, downloaded, "completed")
            logger.info("Downloaded GGML model '%s' to %s", model_id, target)
            return target
        except Exception as exc:
            if part_path.exists():
                try:
                    part_path.unlink()
                except OSError:
                    pass
            if cancel_event.is_set():
                emit(0, spec.size_bytes, "cancelled")
            else:
                emit(0, spec.size_bytes, "failed", error=str(exc))
            raise
        finally:
            if owns_client:
                http.close()
            with self._lock:
                self._cancel_flags.pop(model_id, None)

    def delete_model(self, model_id: str) -> bool:
        entry = self.get_catalog_entry(model_id)
        if entry is None:
            raise ValueError(f"Unknown model_id '{model_id}'")
        _, hf_repo = entry
        removed = False
        ggml = self.ggml_model_path(model_id)
        if ggml and ggml.exists():
            ggml.unlink()
            removed = True
        part = ggml.with_suffix(".bin.part") if ggml else None
        if part and part.exists():
            part.unlink()
        if hf_repo:
            legacy = self._model_cache_path(hf_repo)
            if legacy.exists():
                shutil.rmtree(legacy)
                removed = True
        if removed:
            logger.info("Deleted model '%s'", model_id)
        return removed
