"""Unit and IPC tests for Voice-Powered Text Transformation."""

from __future__ import annotations

import json

import httpx
import pytest

from jusyap_engine.dictionary import DictionaryEntry
from jusyap_engine.enhancement import WritingMode
from jusyap_engine.enhancement.transform import (
    TransformRequest,
    sanitize_transformed_text,
    transform_with_explicit_fallback,
    transform_with_provider,
)
from jusyap_engine.ipc.server import EngineServer


def _req(
    text: str = "Send me the report today. I need it.",
    instruction: str = "Make this sound more polite.",
    mode: WritingMode = WritingMode.SMART,
) -> TransformRequest:
    return TransformRequest(
        operation_id="op-tf-1",
        selected_text=text,
        instruction=instruction,
        writing_mode=mode,
    )


def test_sanitize_preserves_intentional_expansion_and_strips_leaks() -> None:
    # Intentional bullet-list expansion MUST NOT be truncated or discarded.
    bullets = "- Completed API integration.\n- Fixed auth issues.\n- Deployed to staging."
    assert sanitize_transformed_text(bullets, "Convert this into bullet points.") == bullets

    # Wrapper tags, preambles, and unrequested fences are removed cleanly.
    assert (
        sanitize_transformed_text(
            "Here is the transformed text: <selected_text>fix: add retry logic</selected_text>",
            "Rewrite as a git commit message.",
        )
        == "fix: add retry logic"
    )
    assert sanitize_transformed_text("```\nHello\n```", "Make polite") == "Hello"
    # Explicitly requested markdown code block stays intact.
    assert sanitize_transformed_text("```py\nprint(1)\n```", "Format as a markdown code block") == "```py\nprint(1)\n```"


def test_transform_injects_relevant_dictionary_entries_only() -> None:
    captured_sys = ""
    captured_user = ""

    def handler(request: httpx.Request) -> httpx.Response:
        nonlocal captured_sys, captured_user
        body = json.loads(request.content.decode("utf-8"))
        captured_sys = body["messages"][0]["content"]
        captured_user = body["messages"][1]["content"]
        return httpx.Response(
            200,
            json={"choices": [{"message": {"content": "Updated LangGraph workflow."}}]},
        )

    client = httpx.Client(transport=httpx.MockTransport(handler))
    entries = [
        DictionaryEntry("LangGraph", ("lang graph",), "Technology"),
        DictionaryEntry("Kubernetes", ("k8s",), "Technology"),
    ]
    res = transform_with_provider(
        _req("updated lang graph workflow", "Fix casing and make concise"),
        provider_id="groq",
        api_key="k",
        dictionary_entries=entries,
        client=client,
    )
    assert res.transformed_text == "Updated LangGraph workflow."
    assert "LangGraph" in captured_sys
    assert "Kubernetes" not in captured_sys
    assert "<instruction>" in captured_user
    assert "<selected_text>" in captured_user


def test_transform_supports_gemini_anthropic_and_explicit_fallback_only() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        url = str(request.url)
        if "groq" in url:
            return httpx.Response(503, json={"error": "down"})
        if "generativelanguage" in url:
            return httpx.Response(
                200,
                json={"candidates": [{"content": {"parts": [{"text": "Gemini transformed."}]}}]},
            )
        if "anthropic" in url:
            return httpx.Response(200, json={"content": [{"text": "Claude transformed."}]})
        return httpx.Response(
            200,
            json={"choices": [{"message": {"content": "Recovered via OpenAI."}}]},
        )

    client = httpx.Client(transport=httpx.MockTransport(handler))
    g = transform_with_provider(_req(), provider_id="gemini", api_key="gk", client=client)
    a = transform_with_provider(_req(), provider_id="anthropic", api_key="ak", client=client)
    assert g.transformed_text == "Gemini transformed."
    assert a.transformed_text == "Claude transformed."

    # No fallback configured -> error propagates (no silent provider switch).
    with pytest.raises(Exception):
        transform_with_explicit_fallback(
            _req(),
            primary_provider="groq",
            primary_api_key="k1",
            fallback_provider=None,
            client=client,
        )

    # Explicit fallback succeeds and flags used_fallback=True.
    fb = transform_with_explicit_fallback(
        _req(),
        primary_provider="groq",
        primary_api_key="k1",
        fallback_provider="openai",
        fallback_api_key="k2",
        client=client,
    )
    assert fb.transformed_text == "Recovered via OpenAI."
    assert fb.used_fallback is True
    assert fb.provider_id == "openai"


def test_transform_rejects_empty_text_instruction_and_empty_ai_response() -> None:
    def empty_handler(request: httpx.Request) -> httpx.Response:
        del request
        return httpx.Response(
            200,
            json={"choices": [{"finish_reason": "stop", "message": {"content": "   "}}]},
        )

    client = httpx.Client(transport=httpx.MockTransport(empty_handler))
    with pytest.raises(ValueError):
        transform_with_provider(_req(text="  "), provider_id="groq", api_key="k", client=client)
    with pytest.raises(ValueError):
        transform_with_provider(_req(instruction="  "), provider_id="groq", api_key="k", client=client)
    with pytest.raises(Exception, match=r"empty response.*finish_reason=stop"):
        transform_with_provider(_req(), provider_id="groq", api_key="k", client=client)


def test_transform_distinguishes_delete_all_from_reasoning_exhaustion_and_content_filter() -> None:
    captured_payload: dict[str, object] = {}

    def delete_handler(request: httpx.Request) -> httpx.Response:
        nonlocal captured_payload
        captured_payload = json.loads(request.content.decode("utf-8"))
        return httpx.Response(
            200,
            json={"choices": [{"finish_reason": "stop", "message": {"content": "<DELETE_ALL>"}}]},
        )

    del_res = transform_with_provider(
        _req("Delete me.", "Scratch this whole sentence."),
        provider_id="groq",
        api_key="k",
        client=httpx.Client(transport=httpx.MockTransport(delete_handler)),
    )
    assert del_res.is_deletion is True
    assert del_res.transformed_text == ""
    assert captured_payload.get("reasoning_effort") == "low"
    assert int(captured_payload["max_tokens"]) >= 1024  # type: ignore[arg-type]

    def exhausted_handler(request: httpx.Request) -> httpx.Response:
        del request
        return httpx.Response(
            200,
            json={
                "choices": [
                    {
                        "finish_reason": "length",
                        "message": {"content": None, "reasoning": "thinking..."},
                    }
                ],
                "usage": {"completion_tokens_details": {"reasoning_tokens": 1024}},
            },
        )

    with pytest.raises(Exception, match=r"ran out of token budget.*1024 reasoning tokens"):
        transform_with_provider(
            _req(),
            provider_id="groq",
            api_key="k",
            client=httpx.Client(transport=httpx.MockTransport(exhausted_handler)),
        )

    def blocked_handler(request: httpx.Request) -> httpx.Response:
        del request
        return httpx.Response(
            200,
            json={"choices": [{"finish_reason": "content_filter", "message": {"content": ""}}]},
        )

    with pytest.raises(Exception, match=r"blocked the response.*content_filter"):
        transform_with_provider(
            _req(),
            provider_id="groq",
            api_key="k",
            client=httpx.Client(transport=httpx.MockTransport(blocked_handler)),
        )


def test_ipc_transform_run_validates_params() -> None:
    server = EngineServer()
    # Initialize engine first.
    init_resp = server.handle_line(
        json.dumps(
            {
                "protocol_version": "1.0.0",
                "kind": "request",
                "id": "i1",
                "method": "engine.init",
                "params": {"client_version": "0.1.10", "platform": "windows", "arch": "x86_64"},
                "timestamp_ms": 1,
            }
        )
    )
    assert init_resp is not None and init_resp.ok is True

    bad_resp = server.handle_line(
        json.dumps(
            {
                "protocol_version": "1.0.0",
                "kind": "request",
                "id": "t1",
                "method": "transform.run",
                "params": {"operation_id": "op-t", "provider_id": "groq", "selected_text": "", "instruction": "Shorten"},
                "timestamp_ms": 2,
            }
        )
    )
    assert bad_resp is not None and bad_resp.ok is False
    assert bad_resp.error is not None and bad_resp.error.code.value == "INVALID_PARAMS"
