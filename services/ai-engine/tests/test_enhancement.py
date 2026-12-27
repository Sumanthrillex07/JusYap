"""Unit tests for built-in writing modes, 6 AI enhancement providers, and explicit fallback."""

from __future__ import annotations

import httpx
import pytest

from jusyap_engine.enhancement import EnhancementRequest, WritingMode
from jusyap_engine.enhancement.prompts import build_system_prompt
from jusyap_engine.enhancement.providers import (
    ENHANCEMENT_PROVIDER_SPECS,
    enhance_with_explicit_fallback,
    enhance_with_provider,
)


def _req(mode: WritingMode = WritingMode.SMART, text: str = "um hello world") -> EnhancementRequest:
    return EnhancementRequest(operation_id="op-e1", transcript=text, writing_mode=mode)


def test_provider_order_matches_product_spec() -> None:
    assert [p.provider_id for p in ENHANCEMENT_PROVIDER_SPECS] == [
        "groq",
        "openai",
        "gemini",
        "anthropic",
        "ollama",
        "openai_compatible",
    ]


def test_prompts_enforce_meaning_preservation_and_developer_safety() -> None:
    dev = build_system_prompt(WritingMode.DEVELOPER)
    assert "Never invent facts" in dev
    assert "code identifiers" in dev
    assert "file paths" in dev


def test_openai_compatible_and_ollama_adapters() -> None:
    seen: list[str] = []

    def handler(request: httpx.Request) -> httpx.Response:
        seen.append(str(request.url))
        return httpx.Response(
            200,
            json={"choices": [{"message": {"content": "Hello, world."}}]},
        )

    client = httpx.Client(transport=httpx.MockTransport(handler))
    res_groq = enhance_with_provider(_req(), provider_id="groq", api_key="k", client=client)
    assert res_groq.enhanced_text == "Hello, world."
    assert res_groq.provider_id == "groq"

    res_ollama = enhance_with_provider(_req(), provider_id="ollama", api_key=None, client=client)
    assert res_ollama.enhanced_text == "Hello, world."
    assert "127.0.0.1:11434" in seen[-1]


def test_gemini_and_anthropic_adapters() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        url = str(request.url)
        if "generativelanguage" in url:
            return httpx.Response(
                200,
                json={"candidates": [{"content": {"parts": [{"text": "Gemini output"}]}}]},
            )
        assert request.headers.get("x-api-key") == "ant-key"
        return httpx.Response(200, json={"content": [{"text": "Claude output"}]})

    client = httpx.Client(transport=httpx.MockTransport(handler))
    g = enhance_with_provider(_req(), provider_id="gemini", api_key="gem-key", client=client)
    c = enhance_with_provider(_req(), provider_id="anthropic", api_key="ant-key", client=client)
    assert g.enhanced_text == "Gemini output"
    assert c.enhanced_text == "Claude output"


def test_fallback_runs_only_when_explicitly_configured() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        if "groq" in str(request.url):
            return httpx.Response(503, json={"error": "down"})
        return httpx.Response(
            200,
            json={"choices": [{"message": {"content": "Recovered via OpenAI."}}]},
        )

    client = httpx.Client(transport=httpx.MockTransport(handler))

    # No fallback configured -> error MUST propagate (no silent fallback!).
    with pytest.raises(Exception):
        enhance_with_explicit_fallback(
            _req(),
            primary_provider="groq",
            primary_api_key="k1",
            fallback_provider=None,
            client=client,
        )

    # Explicit fallback configured -> succeeds with used_fallback=True.
    res = enhance_with_explicit_fallback(
        _req(),
        primary_provider="groq",
        primary_api_key="k1",
        fallback_provider="openai",
        fallback_api_key="k2",
        client=client,
    )
    assert res.enhanced_text == "Recovered via OpenAI."
    assert res.used_fallback is True
    assert res.provider_id == "openai"


def test_discovers_active_chat_model_on_404_same_provider() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        if request.method == "GET" and request.url.path.endswith("/models"):
            return httpx.Response(
                200,
                json={
                    "data": [
                        {"id": "whisper-large-v3"},
                        {"id": "openai/gpt-oss-20b"},
                    ]
                },
            )
        body = request.content.decode()
        if "openai/gpt-oss-20b" in body:
            return httpx.Response(
                200,
                json={"choices": [{"message": {"content": "Polished via discovered model."}}]},
            )
        return httpx.Response(404, json={"error": {"code": "model_not_found"}})

    client = httpx.Client(transport=httpx.MockTransport(handler))
    res = enhance_with_provider(_req(), provider_id="groq", api_key="k", client=client)
    assert res.enhanced_text == "Polished via discovered model."
    assert res.model_id == "openai/gpt-oss-20b"
    assert res.provider_id == "groq"
