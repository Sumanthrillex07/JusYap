"""Unit tests for ModelManager, WAV encoding, cloud providers, and whisper.cpp."""

from __future__ import annotations

import io
import json
import wave
from pathlib import Path

import httpx
import pytest

from jusyap_engine.models.manager import ModelManager, recommend_model_id
from jusyap_engine.providers.registry import list_transcription_providers
from jusyap_engine.transcription import TranscriptionRequest
from jusyap_engine.transcription.cloud_providers import (
    make_groq_whisper_provider,
    make_openai_whisper_provider,
    pcm16_to_wav_bytes,
)
from jusyap_engine.transcription.whisper_cpp_provider import WhisperCppProvider


def test_model_recommendations_match_ram() -> None:
    assert recommend_model_id(4.0) == "tiny"
    assert recommend_model_id(8.0) == "base"
    assert recommend_model_id(16.0) == "small"


def test_model_manager_catalog_install_detection_and_delete(tmp_path: Path) -> None:
    mgr = ModelManager(models_dir=tmp_path)
    listing = mgr.list_models()
    assert listing["models_dir"] == str(tmp_path)
    ids = {m["model_id"] for m in listing["models"]}
    assert {"tiny", "base", "small", "medium", "large-v3-turbo"} == ids
    assert all(m["license_id"] == "MIT" for m in listing["models"])
    assert all(m["installed"] is False for m in listing["models"])

    # Simulate an installed base model snapshot directory.
    fake_model_dir = tmp_path / "models--Systran--faster-whisper-base" / "snapshots" / "abc"
    fake_model_dir.mkdir(parents=True)
    (fake_model_dir / "model.bin").write_bytes(b"weights")

    after = mgr.list_models()
    base = next(m for m in after["models"] if m["model_id"] == "base")
    assert base["installed"] is True

    assert mgr.delete_model("base") is True
    assert mgr.delete_model("base") is False


def test_pcm16_to_wav_bytes_produces_valid_in_memory_wav() -> None:
    pcm = b"\x00\x00" * 1600
    wav = pcm16_to_wav_bytes(pcm, sample_rate_hz=16_000)
    with wave.open(io.BytesIO(wav), "rb") as wf:
        assert wf.getnchannels() == 1
        assert wf.getsampwidth() == 2
        assert wf.getframerate() == 16_000
        assert wf.getnframes() == 1600


def test_cloud_provider_transcribes_and_routes_translation() -> None:
    seen_urls: list[str] = []

    def handler(request: httpx.Request) -> httpx.Response:
        seen_urls.append(str(request.url))
        assert request.headers.get("authorization") == "Bearer test-key"
        return httpx.Response(200, json={"text": "Hello world", "language": "en"})

    client = httpx.Client(transport=httpx.MockTransport(handler))
    provider = make_openai_whisper_provider(api_key="test-key", client=client)

    req_same = TranscriptionRequest(
        operation_id="op-1",
        pcm16_audio=b"\x00\x00" * 800,
        sample_rate_hz=16_000,
        spoken_language="en",
        output_language="en",
    )
    res1 = provider.transcribe(req_same)
    assert res1.transcript == "Hello world"
    assert seen_urls[-1].endswith("/audio/transcriptions")

    req_translate = TranscriptionRequest(
        operation_id="op-2",
        pcm16_audio=b"\x00\x00" * 800,
        sample_rate_hz=16_000,
        spoken_language="hi",
        output_language="en",
    )
    res2 = provider.transcribe(req_translate)
    assert res2.transcript == "Hello world"
    assert seen_urls[-1].endswith("/audio/translations")


def test_cloud_provider_rejects_bad_auth_and_missing_key() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        del request
        return httpx.Response(401, content=json.dumps({"error": "invalid"}).encode())

    client = httpx.Client(transport=httpx.MockTransport(handler))
    groq = make_groq_whisper_provider(api_key="bad", client=client)
    test = groq.test_connection()
    assert test["ok"] is False
    assert "Authentication failed" in test["message"]

    no_key = make_groq_whisper_provider(api_key=None)
    with pytest.raises(PermissionError):
        no_key.transcribe(
            TranscriptionRequest(
                operation_id="op-3",
                pcm16_audio=b"\x00\x00" * 100,
                sample_rate_hz=16_000,
            )
        )


def test_whisper_cpp_and_registry_report_honest_metadata() -> None:
    wc = WhisperCppProvider(binary_path=Path("/nonexistent/whisper-cli"))
    assert wc.is_available() is False
    providers = list_transcription_providers()
    assert [p["provider_id"] for p in providers] == [
        "faster_whisper",
        "whisper_cpp",
        "openai_whisper",
        "groq_whisper",
    ]


def test_model_manager_downloads_ggml_and_detects_checksum_mismatch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import hashlib
    import zipfile

    from jusyap_engine.models import manager as mgr_mod

    # Simulate Windows x64 safely on Linux/macOS CI without mutating stdlib os/sys globals
    # (which breaks pathlib.Path and shutil.which on POSIX).
    monkeypatch.setattr(mgr_mod, "_is_windows", lambda: True)
    monkeypatch.setattr(mgr_mod.shutil, "which", lambda _name: None)

    # Create a fake whisper-cli.exe inside a zip and verify SHA-256 checking.
    zip_buf = io.BytesIO()
    with zipfile.ZipFile(zip_buf, "w") as zf:
        zf.writestr("Release/whisper-cli.exe", b"MZ-fake-cli")
        zf.writestr("Release/ggml.dll", b"dll")
        zf.writestr("../../evil.txt", b"should-skip")
    zip_bytes = zip_buf.getvalue()
    real_sha = hashlib.sha256(zip_bytes).hexdigest()

    def handler(request: httpx.Request) -> httpx.Response:
        if str(request.url).endswith(".zip"):
            return httpx.Response(200, content=zip_bytes)
        return httpx.Response(
            200,
            headers={"content-length": "12"},
            content=b"ggml-weights",
        )

    mgr = ModelManager(models_dir=tmp_path)
    old_sha = mgr_mod.WHISPER_CPP_WIN_X64_SHA256
    try:
        # Wrong SHA-256 must abort safely.
        mgr_mod.WHISPER_CPP_WIN_X64_SHA256 = "0" * 64
        with pytest.raises(RuntimeError, match="checksum mismatch"):
            mgr.download_model(
                "tiny",
                client=httpx.Client(transport=httpx.MockTransport(handler)),
            )
        assert not (tmp_path / "ggml-tiny.bin").exists()

        # Valid SHA-256 extracts runtime + downloads GGML atomically with progress events.
        events: list[dict[str, object]] = []
        mgr_mod.WHISPER_CPP_WIN_X64_SHA256 = real_sha
        out = mgr.download_model(
            "tiny",
            on_progress=events.append,
            client=httpx.Client(transport=httpx.MockTransport(handler)),
        )
        assert out == tmp_path / "ggml-tiny.bin"
        assert out.read_bytes() == b"ggml-weights"
        assert (tmp_path / "bin" / "whisper-cli.exe").is_file()
        assert not (tmp_path / "evil.txt").exists()
        assert events[-1]["status"] == "completed"
        assert any(e["status"] == "installing_runtime" for e in events)
        assert any(e["status"] == "downloading" for e in events)

        listing = mgr.list_models()
        tiny = next(m for m in listing["models"] if m["model_id"] == "tiny")
        assert tiny["installed"] is True
        assert tiny["provider_id"] == "whisper_cpp"
        assert mgr.delete_model("tiny") is True
        assert not out.exists()
    finally:
        mgr_mod.WHISPER_CPP_WIN_X64_SHA256 = old_sha
