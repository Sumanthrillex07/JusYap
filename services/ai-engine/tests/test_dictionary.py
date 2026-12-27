"""Unit and integration tests for Personal Dictionary matching, hints, and AI context."""

from __future__ import annotations

import json

import httpx

from jusyap_engine.dictionary import (
    DictionaryEntry,
    MAX_ENHANCEMENT_ENTRIES,
    MAX_STT_HINT_CHARS,
    apply_dictionary,
    build_stt_vocabulary_hint,
    compose_stt_prompt,
    format_dictionary_context,
    parse_dictionary_entries,
    select_relevant_entries,
)
from jusyap_engine.enhancement import EnhancementRequest, WritingMode
from jusyap_engine.enhancement.providers import enhance_with_provider
from jusyap_engine.transcription import TranscriptionRequest
from jusyap_engine.transcription.cloud_providers import (
    make_groq_whisper_provider,
    make_openai_whisper_provider,
)


def _sample_entries() -> list[DictionaryEntry]:
    return [
        DictionaryEntry("LangGraph", ("lang graph", "lang graph framework", "lang graphs"), "Technology"),
        DictionaryEntry("LangChain", ("lang chain",), "Technology"),
        DictionaryEntry("pgvector", ("pg vector",), "Programming"),
        DictionaryEntry("PostgreSQL", ("post grass", "postgres"), "Technology"),
        DictionaryEntry("FastAPI", ("fast api",), "Programming"),
        DictionaryEntry("Kubernetes", ("k eight s",), "Technology"),
        DictionaryEntry("Sumanth", ("sumant",), "Names & People"),
        DictionaryEntry("Java", ("java",), "Programming"),
    ]


def test_parse_ignores_disabled_and_invalid_items() -> None:
    raw = [
        {"preferred_term": "LangGraph", "spoken_variations": ["lang graph", "  "], "enabled": True},
        {"preferred_term": "HiddenTerm", "spoken_variations": ["hidden"], "enabled": False},
        {"preferred_term": "   ", "enabled": True},
        "not-a-dict",
    ]
    parsed = parse_dictionary_entries(raw)
    assert len(parsed) == 1
    assert parsed[0].preferred_term == "LangGraph"
    assert parsed[0].spoken_variations == ("lang graph",)


def test_boundary_safe_matching_and_no_false_positives() -> None:
    entries = _sample_entries()
    # Multi-word replacement with punctuation preserved.
    assert (
        apply_dictionary(
            "Today I was working on lang graph and lang chain integration with pg vector.",
            entries,
        )
        == "Today I was working on LangGraph and LangChain integration with pgvector."
    )
    assert apply_dictionary("Post grass is the database we use.", entries) == "PostgreSQL is the database we use."
    # Must NOT match separated words or substrings inside unrelated words!
    assert apply_dictionary("The grass near the post is green.", entries) == "The grass near the post is green."
    assert apply_dictionary("We love javascript development.", entries) == "We love javascript development."
    # Hyphenated multi-word variant matches too.
    assert apply_dictionary("Deploy fast-api on k eight s.", entries) == "Deploy FastAPI on Kubernetes."


def test_overlapping_phrases_and_no_double_replacement() -> None:
    entries = _sample_entries()
    # "lang graph framework" must beat "lang graph" deterministically.
    assert (
        apply_dictionary("We adopted lang graph framework yesterday.", entries)
        == "We adopted LangGraph yesterday."
    )
    # Single-pass prevents chain substitution.
    chained = [
        DictionaryEntry("Beta", ("alpha",)),
        DictionaryEntry("Gamma", ("beta",)),
    ]
    assert apply_dictionary("Say alpha now.", chained) == "Say Beta now."


def test_developer_mode_skips_single_word_case_only_replacement() -> None:
    entries = _sample_entries()
    # In Smart mode, single-word case-only variation applies.
    assert apply_dictionary("Use java and sumant.", entries, writing_mode="smart") == "Use Java and Sumanth."
    # In Developer mode, lowercase `java` stays untouched, while multi-word `lang graph` still upgrades.
    assert (
        apply_dictionary("run java with lang graph", entries, writing_mode="developer")
        == "run java with LangGraph"
    )


def test_multilingual_code_switching_hindi_english() -> None:
    entries = _sample_entries()
    mixed = "आज मैंने lang graph और pg vector use किया।"
    assert apply_dictionary(mixed, entries) == "आज मैंने LangGraph और pgvector use किया।"


def test_stt_hint_respects_budget_and_combines_with_developer_prompt() -> None:
    many = [DictionaryEntry(f"CustomTerm{i:03d}") for i in range(60)]
    hint = build_stt_vocabulary_hint(many)
    assert 0 < len(hint) <= MAX_STT_HINT_CHARS
    full = compose_stt_prompt(writing_mode="developer", entries=many)
    assert full is not None
    assert "code identifiers" in full
    assert "Vocabulary:" in full


def test_relevant_filtering_caps_large_dictionary_for_enhancement() -> None:
    many = [DictionaryEntry(f"IrrelevantTerm{i:03d}", (f"irrelevant {i}",)) for i in range(300)]
    many.extend(_sample_entries())

    relevant = select_relevant_entries(
        "Ask sumant about lang graph and pg vector.",
        many,
    )
    names = {e.preferred_term for e in relevant}
    assert "LangGraph" in names
    assert "pgvector" in names
    assert "Sumanth" in names
    assert len(relevant) <= MAX_ENHANCEMENT_ENTRIES
    assert not any(n.startswith("IrrelevantTerm") for n in names)

    ctx = format_dictionary_context(relevant)
    assert "Preferred terminology" in ctx
    assert "LangGraph" in ctx
    assert "IrrelevantTerm" not in ctx


def test_cloud_stt_providers_send_vocabulary_prompt() -> None:
    seen_bodies: list[bytes] = []

    def handler(request: httpx.Request) -> httpx.Response:
        seen_bodies.append(request.content)
        return httpx.Response(200, json={"text": "LangGraph ok"})

    client = httpx.Client(transport=httpx.MockTransport(handler))
    req = TranscriptionRequest(
        operation_id="op-v1",
        pcm16_audio=b"\x01\x00" * 400,
        sample_rate_hz=16_000,
        spoken_language="en",
        output_language="en",
    )
    groq = make_groq_whisper_provider(api_key="k", client=client)
    openai = make_openai_whisper_provider(api_key="k", client=client)
    prompt = compose_stt_prompt(writing_mode="smart", entries=_sample_entries()[:2])
    groq.transcribe(req, prompt=prompt)
    openai.transcribe(req, prompt=prompt)
    assert all(b"LangGraph" in body and b"LangChain" in body for body in seen_bodies)


def test_enhancement_injects_only_relevant_dictionary_entries() -> None:
    captured_sys = ""

    def handler(request: httpx.Request) -> httpx.Response:
        nonlocal captured_sys
        body = json.loads(request.content.decode("utf-8"))
        captured_sys = body["messages"][0]["content"]
        return httpx.Response(
            200,
            json={"choices": [{"message": {"content": "Working on LangGraph today."}}]},
        )

    client = httpx.Client(transport=httpx.MockTransport(handler))
    entries = _sample_entries()
    res = enhance_with_provider(
        EnhancementRequest(
            operation_id="op-d1",
            transcript="working on lang graph today",
            writing_mode=WritingMode.SMART,
        ),
        provider_id="groq",
        api_key="test-key",
        dictionary_entries=entries,
        client=client,
    )
    assert res.enhanced_text == "Working on LangGraph today."
    assert "LangGraph" in captured_sys
    assert "PostgreSQL" not in captured_sys
    assert "Kubernetes" not in captured_sys
