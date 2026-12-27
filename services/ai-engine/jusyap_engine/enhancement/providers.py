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
from typing import Any

import httpx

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
        recommended_model="llama-3.1-8b-instant",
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
    client: httpx.Client | None = None,
) -> EnhancementResult:
    spec = get_provider_spec(provider_id)
    chosen_model = (model_id or spec.recommended_model).strip()
    resolved_base = _clean_base_url(base_url or spec.default_base_url)
    key = (api_key or "").strip()

    if spec.requires_api_key and not key:
        raise PermissionError(f"API key is required for enhancement provider '{provider_id}'.")

    system_prompt = build_system_prompt(request.writing_mode, request.output_language)
    user_prompt = build_user_prompt(request.transcript, request.app_name)

    http = client or httpx.Client(timeout=request.timeout_seconds)
    should_close = client is None
    try:
        if provider_id in ("groq", "openai", "ollama", "openai_compatible"):
            headers = {"Content-Type": "application/json"}
            if key:
                headers["Authorization"] = f"Bearer {key}"
            resp = http.post(
                f"{resolved_base}/chat/completions",
                headers=headers,
                json={
                    "model": chosen_model,
                    "temperature": 0.2,
                    "messages": [
                        {"role": "system", "content": system_prompt},
                        {"role": "user", "content": user_prompt},
                    ],
                },
            )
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
                json={
                    "system_instruction": {"parts": [{"text": system_prompt}]},
                    "contents": [{"role": "user", "parts": [{"text": user_prompt}]}],
                    "generationConfig": {"temperature": 0.2},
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
                json={
                    "model": chosen_model,
                    "max_tokens": 2048,
                    "temperature": 0.2,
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
    finally:
        if should_close:
            http.close()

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
