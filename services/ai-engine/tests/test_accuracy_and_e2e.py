"""Rigorous accuracy, anti-hallucination, and real stdio IPC subprocess E2E tests."""

from __future__ import annotations

import json
import math
import os
import struct
import subprocess
import sys
from pathlib import Path

import httpx

from jusyap_engine.audio.buffer import compute_pcm16_levels, normalize_speech_pcm16
from jusyap_engine.audio.capture import to_mono_pcm16_16khz
from jusyap_engine.enhancement import EnhancementRequest, WritingMode
from jusyap_engine.enhancement.providers import (
    enhance_with_provider,
    sanitize_enhanced_text,
)
from jusyap_engine.transcription.cloud_providers import (
    filter_whisper_hallucination,
    make_groq_whisper_provider,
)
from jusyap_engine.transcription import TranscriptionRequest


def _sine(freq_hz: float, amplitude: float, rate_hz: int, seconds: float) -> bytes:
    n = int(rate_hz * seconds)
    samples = [
        int(max(-1.0, min(1.0, amplitude * math.sin(2.0 * math.pi * freq_hz * i / rate_hz))) * 32767)
        for i in range(n)
    ]
    return struct.pack(f"<{n}h", *samples)


def test_normalize_boosts_quiet_speech_and_leaves_silence_alone() -> None:
    silence = b"\x00\x00" * 1600
    assert normalize_speech_pcm16(silence) == silence

    quiet = _sine(440.0, 0.08, 16_000, 0.2)
    normed = normalize_speech_pcm16(quiet)
    lvl_before = compute_pcm16_levels(quiet)
    lvl_after = compute_pcm16_levels(normed)
    assert lvl_after.peak > lvl_before.peak * 2.5
    assert lvl_after.peak <= 0.7

    # DC-offset signal gets re-centered near zero.
    dc_samples = [min(32767, 2000 + int(1000 * math.sin(2 * math.pi * i / 40))) for i in range(400)]
    dc_bytes = struct.pack(f"<{len(dc_samples)}h", *dc_samples)
    centered = struct.unpack(f"<{len(dc_samples)}h", normalize_speech_pcm16(dc_bytes))
    assert abs(sum(centered) / len(centered)) < 10.0


def test_antialiased_decimation_suppresses_16khz_aliasing() -> None:
    # 16 kHz sine at 48 kHz sample rate (exact Nyquist fold frequency for 16 kHz target).
    # Without anti-aliasing, decimation folds it into DC/low band; with 3-sample box average,
    # energy at 16 kHz cancels almost completely.
    hf_48k = _sine(16_000.0, 0.6, 48_000, 0.1)
    out_hf = to_mono_pcm16_16khz(hf_48k, src_rate_hz=48_000, src_channels=1, dst_rate_hz=16_000)
    assert compute_pcm16_levels(out_hf).rms < 0.02

    # Normal 1 kHz speech-band tone passes cleanly.
    speech_48k = _sine(1_000.0, 0.4, 48_000, 0.1)
    out_speech = to_mono_pcm16_16khz(speech_48k, src_rate_hz=48_000, src_channels=1, dst_rate_hz=16_000)
    assert compute_pcm16_levels(out_speech).rms > 0.25


def test_filter_whisper_hallucination_preserves_real_speech() -> None:
    # Near-silent classic Whisper hallucinations are suppressed.
    assert filter_whisper_hallucination("Thank you for watching.", audio_peak=0.01) == ""
    assert filter_whisper_hallucination("Subtitles by Amara.org", audio_peak=0.03) == ""
    assert filter_whisper_hallucination("...", audio_peak=0.5) == ""
    assert filter_whisper_hallucination("you you you you you you", audio_peak=0.2) == ""

    # Genuine loud speech is ALWAYS preserved.
    assert filter_whisper_hallucination("Thank you.", audio_peak=0.4) == "Thank you."
    assert filter_whisper_hallucination("Deploy JusYap v0.1.6 now.", audio_peak=0.25) == "Deploy JusYap v0.1.6 now."


def test_sanitize_enhanced_text_cleans_leaks_and_blocks_hallucination() -> None:
    assert sanitize_enhanced_text("<transcript>Hello world.</transcript>", "hello world") == "Hello world."
    assert sanitize_enhanced_text("Here is the polished text: Ship it today.", "ship it today") == "Ship it today."
    assert sanitize_enhanced_text('"Meet at 5 PM."', "meet at 5 pm") == "Meet at 5 PM."
    # Preserve quotes when speaker explicitly used them.
    assert sanitize_enhanced_text('"Hello"', '"hello"') == '"Hello"'
    # Empty LLM response falls back safely to original.
    assert sanitize_enhanced_text("   ", "keep this") == "keep this"
    # Runaway hallucination guard falls back to original.
    runaway = " ".join(["extra"] * 40)
    assert sanitize_enhanced_text(runaway, "send the report") == "send the report"


def test_enhancement_uses_zero_temperature_and_active_groq_model() -> None:
    captured: dict[str, object] = {}

    def handler(request: httpx.Request) -> httpx.Response:
        body = json.loads(request.content.decode("utf-8"))
        captured.update(body)
        return httpx.Response(
            200,
            json={"choices": [{"message": {"content": "Clean output."}}]},
        )

    client = httpx.Client(transport=httpx.MockTransport(handler))
    res = enhance_with_provider(
        EnhancementRequest(
            operation_id="op-t1",
            transcript="clean output",
            writing_mode=WritingMode.SMART,
        ),
        provider_id="groq",
        api_key="test-key",
        client=client,
    )
    assert res.enhanced_text == "Clean output."
    assert captured["temperature"] == 0.0
    assert captured["model"] == "openai/gpt-oss-20b"


def test_cloud_transcription_routes_english_output_translation_on_full_model() -> None:
    seen_urls: list[str] = []

    def handler(request: httpx.Request) -> httpx.Response:
        seen_urls.append(str(request.url))
        return httpx.Response(200, json={"text": "Hello in English"})

    client = httpx.Client(transport=httpx.MockTransport(handler))
    provider = make_groq_whisper_provider(api_key="k", client=client)
    res = provider.transcribe(
        TranscriptionRequest(
            operation_id="op-tr",
            pcm16_audio=_sine(440.0, 0.3, 16_000, 0.2),
            sample_rate_hz=16_000,
            spoken_language="auto",
            output_language="en",
        ),
        model_id="whisper-large-v3",
    )
    assert res.transcript == "Hello in English"
    assert seen_urls[0].endswith("/audio/translations")


def test_real_engine_subprocess_ipc_end_to_end() -> None:
    """Spawn the real Python engine over stdio NDJSON and validate full lifecycle."""
    engine_root = Path(__file__).resolve().parents[1]
    requests = [
        {
            "protocol_version": "1.0.0",
            "kind": "request",
            "id": "r1",
            "method": "engine.init",
            "params": {"client_version": "0.1.6", "platform": "windows", "arch": "x86_64"},
            "timestamp_ms": 1,
        },
        {
            "protocol_version": "1.0.0",
            "kind": "request",
            "id": "r2",
            "method": "engine.health",
            "params": {},
            "timestamp_ms": 2,
        },
        {
            "protocol_version": "1.0.0",
            "kind": "request",
            "id": "r3",
            "method": "model.list",
            "params": {},
            "timestamp_ms": 3,
        },
        {
            "protocol_version": "1.0.0",
            "kind": "request",
            "id": "r4",
            "method": "operation.cancel",
            "params": {"operation_id": "op-utf8-हिंदी-🚀"},
            "timestamp_ms": 4,
        },
        {
            "protocol_version": "1.0.0",
            "kind": "request",
            "id": "r5",
            "method": "engine.shutdown",
            "params": {},
            "timestamp_ms": 5,
        },
    ]
    payload = "\n".join(json.dumps(r, ensure_ascii=False) for r in requests) + "\n"
    proc = subprocess.run(
        [sys.executable, "-m", "jusyap_engine"],
        input=payload.encode("utf-8"),
        capture_output=True,
        timeout=20,
        cwd=str(engine_root),
        env={**os.environ, "PYTHONUTF8": "1", "PYTHONIOENCODING": "utf-8"},
    )
    assert proc.returncode == 0, f"stderr={proc.stderr.decode('utf-8', errors='replace')}"
    lines = [ln.strip() for ln in proc.stdout.decode("utf-8").splitlines() if ln.strip()]
    messages = [json.loads(ln) for ln in lines]
    responses = {m["id"]: m for m in messages if m.get("kind") == "response"}
    events = [m for m in messages if m.get("kind") == "event"]

    assert responses["r1"]["ok"] is True
    assert responses["r2"]["ok"] is True
    assert responses["r2"]["result"]["status"] == "ready"
    assert responses["r3"]["ok"] is True
    assert len(responses["r3"]["result"]["enhancement_providers"]) == 6
    assert responses["r4"]["ok"] is True
    assert responses["r5"]["ok"] is True
    event_names = [e["event"] for e in events]
    assert "engine.ready" in event_names
    assert "operation.cancelled" in event_names
