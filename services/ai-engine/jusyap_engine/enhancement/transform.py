"""Voice-Powered Text Transformation prompts and execution helpers.

Reuses all 6 existing AI enhancement providers and Personal Dictionary
relevance filtering without duplicating provider logic or silently switching providers.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Any

import httpx

from jusyap_engine.dictionary import (
    DictionaryEntry,
    format_dictionary_context,
    select_relevant_entries,
)
from jusyap_engine.enhancement import WritingMode
from jusyap_engine.enhancement.providers import (
    EnhancementError,
    _MODEL_CACHE,
    _clean_base_url,
    _discover_active_chat_model,
    _get_shared_client,
    get_provider_spec,
)

DELETE_ALL_TOKEN = "<DELETE_ALL>"

TRANSFORM_SYSTEM_RULES = (
    "You are a precise writing transformation assistant. "
    "Transform ONLY the text inside <selected_text> according to the instruction inside <instruction>.\n"
    "Rules:\n"
    "1. Follow the user's instruction accurately (tone, length, formatting, grammar, translation, simplification, etc.).\n"
    "2. Preserve the original meaning, facts, intent, names, numbers, and technical identifiers unless the instruction asks to change them.\n"
    "3. Never invent facts, dates, names, links, or commitments.\n"
    "4. Return ONLY the transformed text — no XML tags, no preamble, no explanations, no commentary, and no markdown code fences unless explicitly requested.\n"
    "5. If the instruction is genuinely empty or ambiguous and cannot be applied safely, ask a brief one-line clarification question.\n"
    f"6. If the user explicitly asks to delete, remove, erase, scratch, or clear ALL of the selected text, return EXACTLY the token {DELETE_ALL_TOKEN} and nothing else. Never return an empty response."
)

_DELETE_ALL_RE = re.compile(r"^\s*<delete_all\s*/?>\s*$", re.IGNORECASE)

_TAG_STRIP_RE = re.compile(r"</?(?:selected_text|instruction|transformed_text)>", re.IGNORECASE)
_PREAMBLE_RE = re.compile(
    r"^(?:here(?:'s| is)\s+(?:the\s+)?(?:transformed|rewritten|revised|updated|polished|edited)\s*(?:text|version)?\s*[:\-]\s*|"
    r"(?:transformed|rewritten|revised|updated|output)\s*[:\-]\s*)",
    re.IGNORECASE,
)


@dataclass(frozen=True, slots=True)
class TransformRequest:
    operation_id: str
    selected_text: str
    instruction: str
    writing_mode: WritingMode = WritingMode.SMART
    output_language: str | None = None
    timeout_seconds: float = 30.0


@dataclass(frozen=True, slots=True)
class TransformResult:
    original_text: str
    instruction: str
    transformed_text: str
    provider_id: str
    model_id: str
    used_fallback: bool = False
    is_deletion: bool = False


def is_delete_all_response(raw: str) -> bool:
    """Return True when the model emitted the explicit <DELETE_ALL> sentinel."""
    return bool(_DELETE_ALL_RE.match(raw or ""))


def _format_empty_response_error(
    *,
    provider_id: str,
    model_id: str,
    finish_reason: str | None,
    has_reasoning_content: bool = False,
    reasoning_tokens: int | None = None,
) -> str:
    reason = (finish_reason or "").strip()
    reason_lower = reason.lower()
    if reason_lower in ("length", "max_tokens"):
        if has_reasoning_content or (reasoning_tokens is not None and reasoning_tokens > 0):
            detail = (
                f" ({reasoning_tokens} reasoning tokens)"
                if reasoning_tokens is not None and reasoning_tokens > 0
                else " (consumed by internal reasoning)"
            )
            return (
                f"Provider '{provider_id}' ({model_id}) ran out of token budget before writing "
                f"the transformed text{detail}. Try a shorter selection or another model."
            )
        return (
            f"Provider '{provider_id}' ({model_id}) ran out of token budget before returning text "
            f"(finish_reason={reason}). Try a shorter selection or another model."
        )
    if reason_lower in ("content_filter", "safety", "recitation"):
        return (
            f"Provider '{provider_id}' ({model_id}) blocked the response "
            f"(finish_reason={reason})."
        )
    reason_label = reason or "unknown"
    if has_reasoning_content:
        return (
            f"Provider '{provider_id}' ({model_id}) returned reasoning only with no final text "
            f"(finish_reason={reason_label}). Please try again or switch models."
        )
    return (
        f"Provider '{provider_id}' ({model_id}) returned an empty response "
        f"(finish_reason={reason_label}). No text was changed."
    )


def build_transform_system_prompt(
    *,
    writing_mode: WritingMode = WritingMode.SMART,
    output_language: str | None = None,
    dictionary_entries: list[DictionaryEntry] | None = None,
) -> str:
    parts = [
        TRANSFORM_SYSTEM_RULES,
        f"Baseline writing style hint (only when the instruction does not specify another style): {writing_mode.value}.",
    ]
    if dictionary_entries:
        dict_ctx = format_dictionary_context(dictionary_entries)
        if dict_ctx:
            parts.append(dict_ctx)
    if output_language and output_language != "auto":
        parts.append(
            f"Unless the instruction requests a different language, write the output in language code '{output_language}'."
        )
    return "\n\n".join(parts)


def build_transform_user_prompt(selected_text: str, instruction: str) -> str:
    return (
        f"<instruction>\n{instruction.strip()}\n</instruction>\n\n"
        f"<selected_text>\n{selected_text}\n</selected_text>"
    )


def sanitize_transformed_text(raw: str, instruction: str) -> str:
    """Clean accidental wrapper tags, preambles, or unrequested code fences.

    Unlike dictation's runaway-expansion guard, intentional expansions
    (e.g. 'turn this into a full polite email' or bullet lists) are preserved.
    """
    text = raw.strip()
    if not text:
        return ""
    text = _TAG_STRIP_RE.sub("", text).strip()
    text = _PREAMBLE_RE.sub("", text).strip()

    # Strip unrequested triple-backtick fences around the entire response.
    lower_inst = instruction.lower()
    wants_code_fence = any(k in lower_inst for k in ("code block", "markdown", "```", "fence"))
    if not wants_code_fence and text.startswith("```") and text.endswith("```"):
        lines = text.splitlines()
        if len(lines) >= 2:
            text = "\n".join(lines[1:-1]).strip()
    return text


def transform_with_provider(
    request: TransformRequest,
    *,
    provider_id: str,
    model_id: str | None = None,
    api_key: str | None = None,
    base_url: str | None = None,
    dictionary_entries: list[DictionaryEntry] | None = None,
    client: httpx.Client | None = None,
) -> TransformResult:
    if not request.selected_text.strip():
        raise ValueError("Selected text is empty.")
    if not request.instruction.strip():
        raise ValueError("Transformation instruction is empty.")

    spec = get_provider_spec(provider_id)
    chosen_model = (model_id or spec.recommended_model).strip()
    resolved_base = _clean_base_url(base_url or spec.default_base_url)
    key = (api_key or "").strip()

    if spec.requires_api_key and not key:
        raise PermissionError(f"API key is required for provider '{provider_id}'.")

    # Select dictionary entries relevant to EITHER the selected text OR the spoken instruction.
    relevant_dict = (
        select_relevant_entries(
            f"{request.selected_text}\n{request.instruction}",
            dictionary_entries,
        )
        if dictionary_entries
        else None
    )
    system_prompt = build_transform_system_prompt(
        writing_mode=request.writing_mode,
        output_language=request.output_language,
        dictionary_entries=relevant_dict,
    )
    user_prompt = build_transform_user_prompt(request.selected_text, request.instruction)

    http = client or _get_shared_client(request.timeout_seconds)
    is_reasoning_model = provider_id == "groq" and "gpt-oss" in chosen_model.lower()
    max_tokens = (
        max(1024, min(4096, len(request.selected_text) * 4 + 512))
        if is_reasoning_model
        else max(512, min(4096, len(request.selected_text) * 4 + 256))
    )
    finish_reason: str | None = None
    has_reasoning_content = False
    reasoning_tokens: int | None = None
    try:
        if provider_id in ("groq", "openai", "ollama", "openai_compatible"):
            headers = {"Content-Type": "application/json"}
            if key:
                headers["Authorization"] = f"Bearer {key}"
            cache_key = (provider_id, resolved_base)
            if not model_id and cache_key in _MODEL_CACHE:
                chosen_model = _MODEL_CACHE[cache_key]

            def _post_chat(model_name: str) -> httpx.Response:
                payload: dict[str, Any] = {
                    "model": model_name,
                    "temperature": 0.1,
                    "max_tokens": max_tokens,
                    "messages": [
                        {"role": "system", "content": system_prompt},
                        {"role": "user", "content": user_prompt},
                    ],
                }
                if provider_id == "groq" and "gpt-oss" in model_name.lower():
                    payload["reasoning_effort"] = "low"
                return http.post(
                    f"{resolved_base}/chat/completions",
                    headers=headers,
                    timeout=request.timeout_seconds,
                    json=payload,
                )

            resp = _post_chat(chosen_model)
            if resp.status_code == 404 and not model_id:
                _MODEL_CACHE.pop(cache_key, None)
                discovered = _discover_active_chat_model(
                    http,
                    provider_id=provider_id,
                    base_url=resolved_base,
                    headers=headers,
                )
                if discovered and discovered != chosen_model:
                    chosen_model = discovered
                    resp = _post_chat(chosen_model)

            if resp.status_code in (401, 403):
                raise PermissionError(f"Authentication failed for '{provider_id}'.")
            if resp.status_code >= 400:
                detail = resp.text[:240].strip()
                raise EnhancementError(
                    f"Provider '{provider_id}' returned HTTP {resp.status_code}: {detail}"
                )
            data = resp.json()
            choice = data["choices"][0]
            msg = choice.get("message") or {}
            raw_content = msg.get("content")
            raw_text = raw_content.strip() if isinstance(raw_content, str) else ""
            finish_reason = choice.get("finish_reason")
            has_reasoning_content = bool(msg.get("reasoning") or msg.get("reasoning_content"))
            usage = data.get("usage") or {}
            comp_details = usage.get("completion_tokens_details") or {}
            if isinstance(comp_details.get("reasoning_tokens"), int):
                reasoning_tokens = comp_details["reasoning_tokens"]

        elif provider_id == "gemini":
            resp = http.post(
                f"{resolved_base}/models/{chosen_model}:generateContent",
                params={"key": key},
                timeout=request.timeout_seconds,
                json={
                    "system_instruction": {"parts": [{"text": system_prompt}]},
                    "contents": [{"role": "user", "parts": [{"text": user_prompt}]}],
                    "generationConfig": {"temperature": 0.1, "maxOutputTokens": max_tokens},
                },
            )
            if resp.status_code in (401, 403):
                raise PermissionError("Authentication failed for 'gemini'.")
            resp.raise_for_status()
            data = resp.json()
            candidate = data["candidates"][0]
            finish_reason = candidate.get("finishReason")
            parts = (candidate.get("content") or {}).get("parts") or []
            raw_content = parts[0].get("text") if parts and isinstance(parts[0], dict) else ""
            raw_text = raw_content.strip() if isinstance(raw_content, str) else ""

        elif provider_id == "anthropic":
            resp = http.post(
                f"{resolved_base}/messages",
                headers={
                    "x-api-key": key,
                    "anthropic-version": "2023-06-01",
                    "content-type": "application/json",
                },
                timeout=request.timeout_seconds,
                json={
                    "model": chosen_model,
                    "max_tokens": max_tokens,
                    "temperature": 0.1,
                    "system": system_prompt,
                    "messages": [{"role": "user", "content": user_prompt}],
                },
            )
            if resp.status_code in (401, 403):
                raise PermissionError("Authentication failed for 'anthropic'.")
            resp.raise_for_status()
            data = resp.json()
            finish_reason = data.get("stop_reason")
            blocks = data.get("content") or []
            raw_content = blocks[0].get("text") if blocks and isinstance(blocks[0], dict) else ""
            raw_text = raw_content.strip() if isinstance(raw_content, str) else ""

        else:
            raise EnhancementError(f"Unsupported transformation provider '{provider_id}'")
    except (PermissionError, EnhancementError, ValueError):
        raise
    except httpx.HTTPError as exc:
        raise EnhancementError(f"Request to '{provider_id}' failed: {exc}") from exc
    except (KeyError, IndexError, ValueError, TypeError) as exc:
        raise EnhancementError(f"Unexpected response format from '{provider_id}': {exc}") from exc

    if is_delete_all_response(raw_text):
        return TransformResult(
            original_text=request.selected_text,
            instruction=request.instruction,
            transformed_text="",
            provider_id=provider_id,
            model_id=chosen_model,
            used_fallback=False,
            is_deletion=True,
        )

    cleaned = sanitize_transformed_text(raw_text, request.instruction)
    if not cleaned:
        raise EnhancementError(
            _format_empty_response_error(
                provider_id=provider_id,
                model_id=chosen_model,
                finish_reason=finish_reason,
                has_reasoning_content=has_reasoning_content,
                reasoning_tokens=reasoning_tokens,
            )
        )

    return TransformResult(
        original_text=request.selected_text,
        instruction=request.instruction,
        transformed_text=cleaned,
        provider_id=provider_id,
        model_id=chosen_model,
        used_fallback=False,
        is_deletion=False,
    )


def transform_with_explicit_fallback(
    request: TransformRequest,
    *,
    primary_provider: str,
    primary_model: str | None = None,
    primary_api_key: str | None = None,
    primary_base_url: str | None = None,
    fallback_provider: str | None = None,
    fallback_model: str | None = None,
    fallback_api_key: str | None = None,
    fallback_base_url: str | None = None,
    dictionary_entries: list[DictionaryEntry] | None = None,
    client: httpx.Client | None = None,
) -> TransformResult:
    """Execute transformation on primary provider, falling back ONLY if explicitly configured."""
    try:
        return transform_with_provider(
            request,
            provider_id=primary_provider,
            model_id=primary_model,
            api_key=primary_api_key,
            base_url=primary_base_url,
            dictionary_entries=dictionary_entries,
            client=client,
        )
    except Exception as primary_exc:
        if not fallback_provider:
            raise primary_exc
        res = transform_with_provider(
            request,
            provider_id=fallback_provider,
            model_id=fallback_model,
            api_key=fallback_api_key,
            base_url=fallback_base_url,
            dictionary_entries=dictionary_entries,
            client=client,
        )
        return TransformResult(
            original_text=res.original_text,
            instruction=res.instruction,
            transformed_text=res.transformed_text,
            provider_id=res.provider_id,
            model_id=res.model_id,
            used_fallback=True,
            is_deletion=res.is_deletion,
        )
