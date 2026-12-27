"""Local Whisper model discovery, hardware recommendation, download, and deletion.

Rules:
- Never download large models automatically without explicit user consent.
- Verify licenses in catalog metadata (OpenAI Whisper weights: MIT).
- Support custom storage directory so users can avoid filling small partitions.
"""

from __future__ import annotations

import logging
import shutil
import threading
from collections.abc import Callable
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

from jusyap_engine.models import LocalModelSpec
from jusyap_engine.transcription.faster_whisper_provider import default_models_dir

logger = logging.getLogger(__name__)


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
            provider_id="faster_whisper",
            display_name="Whisper Tiny (int8)",
            description="Fastest local model (~75 MB). Best for quick English notes on modest CPUs.",
            size_bytes=75_000_000,
            min_ram_gb=2.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-tiny",
    ),
    (
        LocalModelSpec(
            model_id="base",
            provider_id="faster_whisper",
            display_name="Whisper Base (int8)",
            description="Balanced speed and accuracy (~145 MB). Recommended default for laptops.",
            size_bytes=145_000_000,
            min_ram_gb=4.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-base",
    ),
    (
        LocalModelSpec(
            model_id="small",
            provider_id="faster_whisper",
            display_name="Whisper Small (int8)",
            description="Strong multilingual & code-switching accuracy (~465 MB). Needs ~6+ GB RAM.",
            size_bytes=465_000_000,
            min_ram_gb=6.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-small",
    ),
    (
        LocalModelSpec(
            model_id="medium",
            provider_id="faster_whisper",
            display_name="Whisper Medium (int8)",
            description="High accuracy (~1.5 GB). Slower on CPU; recommended with 16 GB RAM.",
            size_bytes=1_500_000_000,
            min_ram_gb=12.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-medium",
    ),
    (
        LocalModelSpec(
            model_id="large-v3-turbo",
            provider_id="faster_whisper",
            display_name="Whisper Large v3 Turbo",
            description="Best multilingual accuracy (~1.6 GB). Requires fast CPU or GPU and 16+ GB RAM.",
            size_bytes=1_600_000_000,
            min_ram_gb=16.0,
            license_id="MIT",
        ),
        "Systran/faster-whisper-large-v3-turbo",
    ),
)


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


class ModelManager:
    """Manages local Faster-Whisper model discovery, consent-gated downloads, and removal."""

    def __init__(self, models_dir: Path | None = None) -> None:
        self.models_dir = models_dir or default_models_dir()
        self._cancel_flags: dict[str, threading.Event] = {}
        self._lock = threading.Lock()

    def set_models_dir(self, path: Path) -> None:
        self.models_dir = path

    def _model_cache_path(self, hf_repo: str) -> Path:
        slug = "models--" + hf_repo.replace("/", "--")
        return self.models_dir / slug

    def _is_installed(self, hf_repo: str | None) -> tuple[bool, Path | None]:
        if not hf_repo:
            return False, None
        candidate = self._model_cache_path(hf_repo)
        if candidate.is_dir() and any(candidate.rglob("model.bin")):
            return True, candidate
        return False, None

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
            installed, install_path = self._is_installed(repo)
            info = ModelStatusInfo(
                model_id=spec.model_id,
                provider_id=spec.provider_id,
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
            "models": items,
        }

    def cancel_download(self, model_id: str) -> bool:
        with self._lock:
            flag = self._cancel_flags.get(model_id)
            if flag is None:
                return False
            flag.set()
            return True

    def download_model(
        self,
        model_id: str,
        *,
        on_progress: Callable[[dict[str, Any]], None] | None = None,
    ) -> Path:
        entry = self.get_catalog_entry(model_id)
        if entry is None:
            raise ValueError(f"Unknown model_id '{model_id}'")
        spec, hf_repo = entry
        if not hf_repo:
            raise ValueError(f"Model '{model_id}' does not support automated download.")

        cancel_event = threading.Event()
        with self._lock:
            self._cancel_flags[model_id] = cancel_event

        def emit(downloaded: int, total: int, status: str) -> None:
            pct = 0.0 if total <= 0 else round(min(100.0, (downloaded / total) * 100.0), 1)
            if on_progress:
                on_progress(
                    {
                        "model_id": model_id,
                        "downloaded_bytes": max(0, downloaded),
                        "total_bytes": max(0, total),
                        "percent": pct,
                        "status": status,
                    }
                )

        try:
            self.models_dir.mkdir(parents=True, exist_ok=True)
            emit(0, spec.size_bytes, "queued")

            from huggingface_hub import snapshot_download

            emit(0, spec.size_bytes, "downloading")
            local_dir = snapshot_download(
                repo_id=hf_repo,
                cache_dir=str(self.models_dir),
                allow_patterns=[
                    "config.json",
                    "model.bin",
                    "tokenizer.json",
                    "vocabulary.*",
                    "preprocessor_config.json",
                ],
            )
            if cancel_event.is_set():
                emit(0, spec.size_bytes, "cancelled")
                raise RuntimeError(f"Download cancelled for '{model_id}'.")

            emit(spec.size_bytes, spec.size_bytes, "completed")
            logger.info("Downloaded model '%s' to %s", model_id, local_dir)
            return Path(local_dir)
        except Exception:
            if cancel_event.is_set():
                emit(0, spec.size_bytes, "cancelled")
            else:
                emit(0, spec.size_bytes, "failed")
            raise
        finally:
            with self._lock:
                self._cancel_flags.pop(model_id, None)

    def delete_model(self, model_id: str) -> bool:
        entry = self.get_catalog_entry(model_id)
        if entry is None:
            raise ValueError(f"Unknown model_id '{model_id}'")
        _, hf_repo = entry
        if not hf_repo:
            return False
        target = self._model_cache_path(hf_repo)
        if not target.exists():
            return False
        shutil.rmtree(target)
        logger.info("Deleted model '%s' at %s", model_id, target)
        return True
