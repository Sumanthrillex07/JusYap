"""AI text enhancement providers in strict product order:
1. Groq
2. OpenAI
3. Google Gemini
4. Anthropic Claude
5. Ollama (local)
6. Generic OpenAI-compatible

All API keys are passed per-call from OS secure storage (never logged or persisted).
Fallback runs ONLY when explicitly configured by the user.
"""

from __future__ import annotations

from dataclasses import asdict, dataclass
import re
import threading
from typing import Any

import httpx

from jusyap_engine.dictionary import DictionaryEntry, select_relevant_entries
from jusyap_engine.enhancement import EnhancementRequest, EnhancementResult, WritingMode
from jusyap_engine.enhancement.prompts import build_system_prompt, build_user_prompt


@dataclass(frozen=True, slots=True)
class EnhancementProviderSpec:
    provider_id: str
    display_name: str
    recommended_model: str
    requires_api_key: bool
    is_local: bool
    default_base_url: str
    privacy_note: str


ENHANCEMENT_PROVIDER_SPECS: tuple[EnhancementProviderSpec, ...] = (
    EnhancementProviderSpec(
        provider_id="groq",
        display_name="Groq",
        recommended_model="openai/gpt-oss-20b",
        requires_api_key=True,
        is_local=False,
        default_base_url="https://api.groq.com/openai/v1",
        privacy_note="Transcript text is sent to Groq (BYOK).",
    ),
    EnhancementProviderSpec(
        provider_id="openai",
        display_name="OpenAI",
        recommended_model="gpt-4o-mini",
        requires_api_key=True,
        is_local=False,
        default_base_url="https://api.openai.com/v1",
        privacy_note="Transcript text is sent to OpenAI (BYOK).",
    ),
    EnhancementProviderSpec(
        provider_id="gemini",
        display_name="Google Gemini",
        recommended_model="gemini-2.5-flash",
        requires_api_key=True,
        is_local=False,
        default_base_url="https://generativelanguage.googleapis.com/v1beta",
        privacy_note="Transcript text is sent to Google Gemini (BYOK).",
    ),
    EnhancementProviderSpec(
        provider_id="anthropic",
        display_name="Anthropic Claude",
        recommended_model="claude-3-5-haiku-latest",
        requires_api_key=True,
        is_local=False,
        default_base_url="https://api.anthropic.com/v1",
        privacy_note="Transcript text is sent to Anthropic (BYOK).",
    ),
    EnhancementProviderSpec(
        provider_id="ollama",
        display_name="Ollama (Local)",
        recommended_model="llama3.2",
        requires_api_key=False,
        is_local=True,
        default_base_url="http://127.0.0.1:11434/v1",
        privacy_note="Runs locally via Ollama. Text stays on your device.",
    ),
    EnhancementProviderSpec(
        provider_id="openai_compatible",
        display_name="OpenAI-Compatible",
        recommended_model="default",
        requires_api_key=True,
        is_local=False,
        default_base_url="https://api.openai.com/v1",
        privacy_note="Transcript text is sent to your configured endpoint.",
    ),
)


def get_provider_spec(provider_id: str) -> EnhancementProviderSpec:
    for spec in ENHANCEMENT_PROVIDER_SPECS:
        if spec.provider_id == provider_id:
            return spec
    raise ValueError(f"Unknown enhancement provider '{provider_id}'")


def list_enhancement_provider_specs() -> list[dict[str, Any]]:
    return [asdict(s) for s in ENHANCEMENT_PROVIDER_SPECS]


_NON_CHAT_TOKENS = (
    "whisper",
    "tts",
    "orpheus",
    "guard",
    "safeguard",
    "embed",
    "playai",
    "compound",
    "distil-whisper",
)

_SHARED_CLIENT_LOCK = threading.Lock()
_SHARED_HTTP_CLIENT: httpx.Client | None = None

_MODEL_CACHE: dict[tuple[str, str], str] = {}

_PREAMBLE_RE = re.compile(
    r"^(?:here(?:'s| is)\s+(?:the\s+)?(?:polished|edited|revised|corrected|clean(?:ed)?|final)\s*(?:text|version|transcript)?\s*[:\-]\s*|"
    r"(?:polished|edited|revised|corrected|output|final\s+text)\s*[:\-]\s*)",
    re.IGNORECASE,
)


def _get_shared_client(timeout_seconds: float) -> httpx.Client:
    """Reuse a keep-alive HTTP client across calls to eliminate repeated TLS handshakes."""
    global _SHARED_HTTP_CLIENT
    with _SHARED_CLIENT_LOCK:
        if _SHARED_HTTP_CLIENT is None or _SHARED_HTTP_CLIENT.is_closed:
            _SHARED_HTTP_CLIENT = httpx.Client(
                timeout=max(15.0, timeout_seconds),
                limits=httpx.Limits(max_connections=8, max_keepalive_connections=4),
            )
        return _SHARED_HTTP_CLIENT


def sanitize_enhanced_text(raw: str, original: str) -> str:
    """Clean LLM formatting leaks and guard against runaway hallucinated rewrites."""
    orig = original.strip()
    text = raw.strip()
    if not text:
        return orig

    # Strip accidental XML wrapper echo.
    text = re.sub(r"</?transcript>", "", text, flags=re.IGNORECASE).strip()
    # Strip common single-line preambles.
    text = _PREAMBLE_RE.sub("", text).strip()
    # Strip wrapping quotes only if the speaker didn't include them.
    if (
        len(text) >= 2
        and text[0] == text[-1]
        and text[0] in ('"', "'", "“")
        and not (orig.startswith(text[0]) and orig.endswith(text[-1]))
    ):
        text = text[1:-1].strip()
    if len(text) >= 2 and text.startswith("“") and text.endswith("”") and not orig.startswith("“"):
        text = text[1:-1].strip()

    if not text:
        return orig

    # Runaway hallucination guard: never let enhancement balloon a short dictation into an essay.
    orig_words = len(orig.split())
    out_words = len(text.split())
    if orig_words > 0 and out_words > max(int(orig_words * 2.8), orig_words + 18):
        return orig

    return text


def _pick_chat_model(model_ids: list[str]) -> str | None:
    """Choose the best active chat model from an OpenAI-compatible `/models` response."""
    candidates = [
        m for m in model_ids if m and not any(tok in m.lower() for tok in _NON_CHAT_TOKENS)
    ]
    if not candidates:
        return None
    for preferred in (
        "openai/gpt-oss-120b",
        "openai/gpt-oss-20b",
        "llama-3.3-70b-versatile",
        "llama-3.1-8b-instant",
    ):
        if preferred in candidates:
            return preferred
    for prefix in ("qwen/", "openai/gpt-oss", "llama-", "meta-llama/"):
        for c in candidates:
            if c.lower().startswith(prefix):
                return c
    return candidates[0]


def _discover_active_chat_model(
    http: httpx.Client,
    *,
    provider_id: str,
    base_url: str,
    headers: dict[str, str],
) -> str | None:
    cache_key = (provider_id, base_url)
    if cache_key in _MODEL_CACHE:
        return _MODEL_CACHE[cache_key]
    try:
        resp = http.get(f"{base_url}/models", headers=headers)
        if resp.status_code != 200:
            return None
        items = resp.json().get("data", [])
        ids = [str(item.get("id", "")) for item in items if isinstance(item, dict)]
        chosen = _pick_chat_model(ids)
        if chosen:
            _MODEL_CACHE[cache_key] = chosen
        return chosen
    except Exception:
        return None


def _clean_base_url(url: str) -> str:
    return url.rstrip("/")


class EnhancementError(RuntimeError):
    """Raised when an enhancement provider request fails."""


def enhance_with_provider(
    request: EnhancementRequest,
    *,
    provider_id: str,
    model_id: str | None = None,
    api_key: str | None = None,
    base_url: str | None = None,
    dictionary_entries: list[DictionaryEntry] | None = None,
    client: httpx.Client | None = None,
) -> EnhancementResult:
    spec = get_provider_spec(provider_id)
    chosen_model = (model_id or spec.recommended_model).strip()
    resolved_base = _clean_base_url(base_url or spec.default_base_url)
    key = (api_key or "").strip()

    if spec.requires_api_key and not key:
        raise PermissionError(f"API key is required for enhancement provider '{provider_id}'.")

    relevant_dict = (
        select_relevant_entries(request.transcript, dictionary_entries)
        if dictionary_entries
        else None
    )
    system_prompt = build_system_prompt(
        request.writing_mode,
        request.output_language,
        dictionary_entries=relevant_dict,
    )
    user_prompt = build_user_prompt(request.transcript, request.app_name)

    http = client or _get_shared_client(request.timeout_seconds)
    max_tokens = max(256, min(2048, len(request.transcript) * 3 + 64))
    try:
        if provider_id in ("groq", "openai", "ollama", "openai_compatible"):
            headers = {"Content-Type": "application/json"}
            if key:
                headers["Authorization"] = f"Bearer {key}"
            cache_key = (provider_id, resolved_base)
            if not model_id and cache_key in _MODEL_CACHE:
                chosen_model = _MODEL_CACHE[cache_key]

            def _post_chat(model_name: str) -> httpx.Response:
                return http.post(
                    f"{resolved_base}/chat/completions",
                    headers=headers,
                    timeout=request.timeout_seconds,
                    json={
                        "model": model_name,
                        "temperature": 0.0,
                        "max_tokens": max_tokens,
                        "messages": [
                            {"role": "system", "content": system_prompt},
                            {"role": "user", "content": user_prompt},
                        ],
                    },
                )

            resp = _post_chat(chosen_model)
            # If the default model is missing/deprecated on this account (e.g. Groq 404),
            # dynamically pick an active chat model from the SAME provider (never switches providers).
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
            text = str(data["choices"][0]["message"]["content"]).strip()

        elif provider_id == "gemini":
            resp = http.post(
                f"{resolved_base}/models/{chosen_model}:generateContent",
                params={"key": key},
                timeout=request.timeout_seconds,
                json={
                    "system_instruction": {"parts": [{"text": system_prompt}]},
                    "contents": [{"role": "user", "parts": [{"text": user_prompt}]}],
                    "generationConfig": {"temperature": 0.0, "maxOutputTokens": max_tokens},
                },
            )
            if resp.status_code in (401, 403):
                raise PermissionError("Authentication failed for 'gemini'.")
            resp.raise_for_status()
            data = resp.json()
            text = str(data["candidates"][0]["content"]["parts"][0]["text"]).strip()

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
                    "temperature": 0.0,
                    "system": system_prompt,
                    "messages": [{"role": "user", "content": user_prompt}],
                },
            )
            if resp.status_code in (401, 403):
                raise PermissionError("Authentication failed for 'anthropic'.")
            resp.raise_for_status()
            data = resp.json()
            text = str(data["content"][0]["text"]).strip()

        else:
            raise EnhancementError(f"Unsupported enhancement provider '{provider_id}'")
    except (PermissionError, EnhancementError):
        raise
    except httpx.HTTPError as exc:
        raise EnhancementError(f"Request to '{provider_id}' failed: {exc}") from exc
    except (KeyError, IndexError, ValueError, TypeError) as exc:
        raise EnhancementError(f"Unexpected response format from '{provider_id}': {exc}") from exc

    text = sanitize_enhanced_text(text, request.transcript)
    if not text:
        raise EnhancementError(f"Provider '{provider_id}' returned an empty response.")

    return EnhancementResult(
        original_text=request.transcript,
        enhanced_text=text,
        provider_id=provider_id,
        model_id=chosen_model,
        writing_mode=request.writing_mode,
        used_fallback=False,
    )


def enhance_with_explicit_fallback(
    request: EnhancementRequest,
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
) -> EnhancementResult:
    """Run primary enhancement, invoking fallback ONLY when explicitly configured."""
    try:
        return enhance_with_provider(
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
        res = enhance_with_provider(
            request,
            provider_id=fallback_provider,
            model_id=fallback_model,
            api_key=fallback_api_key,
            base_url=fallback_base_url,
            dictionary_entries=dictionary_entries,
            client=client,
        )
        return EnhancementResult(
            original_text=res.original_text,
            enhanced_text=res.enhanced_text,
            provider_id=res.provider_id,
            model_id=res.model_id,
            writing_mode=res.writing_mode,
            used_fallback=True,
        )


def test_enhancement_provider(
    provider_id: str,
    *,
    api_key: str | None = None,
    base_url: str | None = None,
    model_id: str | None = None,
    client: httpx.Client | None = None,
) -> dict[str, Any]:
    spec = get_provider_spec(provider_id)
    if spec.requires_api_key and not (api_key and api_key.strip()):
        return {"ok": False, "provider_id": provider_id, "message": "API key is required."}

    req = EnhancementRequest(
        operation_id="provider-test",
        transcript="hello world",
        writing_mode=WritingMode.STANDARD,
        timeout_seconds=12.0,
    )
    try:
        res = enhance_with_provider(
            req,
            provider_id=provider_id,
            model_id=model_id,
            api_key=api_key,
            base_url=base_url,
            client=client,
        )
        return {
            "ok": True,
            "provider_id": provider_id,
            "model_id": res.model_id,
            "message": f"Connected to {spec.display_name} ({res.model_id}).",
        }
    except Exception as exc:
        return {"ok": False, "provider_id": provider_id, "message": str(exc)}
