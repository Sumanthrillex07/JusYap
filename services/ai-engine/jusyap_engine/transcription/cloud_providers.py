"""Cloud transcription providers (OpenAI Whisper & Groq Whisper) using in-memory WAV.

Privacy invariants:
- Audio bytes are encoded to WAV strictly in memory via `io.BytesIO` (never written to disk).
- API keys are supplied per-call from OS secure storage and NEVER logged or stored.
- No silent fallback from local to cloud.
"""

from __future__ import annotations

import io
import time
import wave
from typing import Any

import httpx

from jusyap_engine.transcription import TranscriptionRequest, TranscriptionResult


def pcm16_to_wav_bytes(pcm16_audio: bytes, sample_rate_hz: int = 16_000) -> bytes:
    """Wrap mono PCM16 audio in a RIFF/WAV container strictly in memory."""
    buf = io.BytesIO()
    with wave.open(buf, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sample_rate_hz)
        wf.writeframes(pcm16_audio)
    return buf.getvalue()


class OpenAICompatibleTranscriptionProvider:
    """Shared implementation for OpenAI Audio Transcriptions & Groq Whisper endpoints."""

    kind = "cloud"
    supports_live_streaming = False

    def __init__(
        self,
        *,
        provider_id: str,
        endpoint_url: str,
        default_model: str,
        api_key: str | None = None,
        client: httpx.Client | None = None,
    ) -> None:
        self.provider_id = provider_id
        self.endpoint_url = endpoint_url
        self.model_id = default_model
        self._api_key = api_key
        self._client = client

    def is_available(self) -> bool:
        return bool(self._api_key and self._api_key.strip())

    def test_connection(self, api_key: str | None = None, timeout_seconds: float = 10.0) -> dict[str, Any]:
        key = (api_key or self._api_key or "").strip()
        if not key:
            return {"ok": False, "message": "API key is required for cloud transcription."}

        models_url = self.endpoint_url.rsplit("/audio/", 1)[0] + "/models"
        client = self._client or httpx.Client(timeout=timeout_seconds)
        should_close = self._client is None
        try:
            resp = client.get(models_url, headers={"Authorization": f"Bearer {key}"})
            if resp.status_code == 200:
                return {"ok": True, "message": f"Connected to {self.provider_id}."}
            if resp.status_code in (401, 403):
                return {"ok": False, "message": "Authentication failed. Check your API key."}
            return {"ok": False, "message": f"Provider returned HTTP {resp.status_code}."}
        except httpx.HTTPError as exc:
            return {"ok": False, "message": f"Network error: {exc}"}
        finally:
            if should_close:
                client.close()

    def transcribe(
        self,
        request: TranscriptionRequest,
        *,
        api_key: str | None = None,
        model_id: str | None = None,
        prompt: str | None = None,
        temperature: float = 0.0,
    ) -> TranscriptionResult:
        key = (api_key or self._api_key or "").strip()
        if not key:
            raise PermissionError(f"Missing API key for '{self.provider_id}'.")

        wav_bytes = pcm16_to_wav_bytes(request.pcm16_audio, request.sample_rate_hz)
        chosen_model = model_id or self.model_id

        # If spoken != output and output is English, use translations endpoint when supported.
        url = self.endpoint_url
        if (
            request.output_language == "en"
            and request.spoken_language not in (None, "", "auto", "en")
            and url.endswith("/transcriptions")
        ):
            url = url[: -len("/transcriptions")] + "/translations"

        data: dict[str, str] = {
            "model": chosen_model,
            "temperature": str(temperature),
            "response_format": "json",
        }
        if prompt and prompt.strip():
            data["prompt"] = prompt.strip()
        if request.spoken_language and request.spoken_language != "auto" and url.endswith("/transcriptions"):
            data["language"] = request.spoken_language

        files = {"file": ("audio.wav", wav_bytes, "audio/wav")}
        started = time.monotonic()

        client = self._client or httpx.Client(timeout=request.timeout_seconds)
        should_close = self._client is None
        try:
            resp = client.post(
                url,
                headers={"Authorization": f"Bearer {key}"},
                data=data,
                files=files,
            )
            if resp.status_code in (401, 403):
                raise PermissionError(f"Authentication failed for '{self.provider_id}'.")
            resp.raise_for_status()
            payload = resp.json()
        finally:
            del wav_bytes
            if should_close:
                client.close()

        duration_ms = int((time.monotonic() - started) * 1000)
        return TranscriptionResult(
            transcript=str(payload.get("text", "")).strip(),
            provider_id=self.provider_id,
            model_id=chosen_model,
            detected_language=payload.get("language") or request.spoken_language,
            duration_ms=duration_ms,
        )


def make_openai_whisper_provider(
    api_key: str | None = None,
    client: httpx.Client | None = None,
) -> OpenAICompatibleTranscriptionProvider:
    return OpenAICompatibleTranscriptionProvider(
        provider_id="openai_whisper",
        endpoint_url="https://api.openai.com/v1/audio/transcriptions",
        default_model="gpt-4o-mini-transcribe",
        api_key=api_key,
        client=client,
    )


def make_groq_whisper_provider(
    api_key: str | None = None,
    client: httpx.Client | None = None,
) -> OpenAICompatibleTranscriptionProvider:
    return OpenAICompatibleTranscriptionProvider(
        provider_id="groq_whisper",
        endpoint_url="https://api.groq.com/openai/v1/audio/transcriptions",
        default_model="whisper-large-v3-turbo",
        api_key=api_key,
        client=client,
    )
