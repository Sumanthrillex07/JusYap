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
