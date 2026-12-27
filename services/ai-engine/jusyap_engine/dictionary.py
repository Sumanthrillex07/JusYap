"""Personal Dictionary engine for vocabulary hints, deterministic matching,
and relevance-filtered AI enhancement context.

Design invariants:
- Pure in-memory helpers; persistence lives strictly in local SQLite (Rust side).
- Disabled or malformed entries are ignored cleanly.
- Single-pass Unicode word-boundary regex prevents substring corruption and
  double-replacement conflicts; longest phrases always win deterministically.
- In `developer` writing mode, single-word case-only replacements are skipped
  so intentional lowercase code identifiers are never unexpectedly altered.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Any, Sequence

MAX_STT_HINT_CHARS = 250
MAX_ENHANCEMENT_ENTRIES = 15
MAX_NOTE_HINT_CHARS = 80

_WORD_RE = re.compile(r"[\w]+", re.UNICODE)


@dataclass(frozen=True, slots=True)
class DictionaryEntry:
    preferred_term: str
    spoken_variations: tuple[str, ...] = ()
    category: str | None = None
    notes: str | None = None
    enabled: bool = True


def parse_dictionary_entries(raw: Any) -> list[DictionaryEntry]:
    """Safely parse IPC JSON dictionary payloads into enabled `DictionaryEntry` objects."""
    if not isinstance(raw, list):
        return []
    entries: list[DictionaryEntry] = []
    for item in raw:
        if not isinstance(item, dict):
            continue
        if not item.get("enabled", True):
            continue
        preferred = str(item.get("preferred_term", "")).strip()
        if not preferred:
            continue
        raw_vars = item.get("spoken_variations", [])
        variations: list[str] = []
        if isinstance(raw_vars, list):
            for v in raw_vars:
                sv = str(v).strip()
                if sv:
                    variations.append(sv)
        cat_raw = item.get("category")
        cat = str(cat_raw).strip() if isinstance(cat_raw, str) and cat_raw.strip() else None
        note_raw = item.get("notes")
        note = str(note_raw).strip() if isinstance(note_raw, str) and note_raw.strip() else None
        entries.append(
            DictionaryEntry(
                preferred_term=preferred,
                spoken_variations=tuple(variations),
                category=cat,
                notes=note,
                enabled=True,
            )
        )
    return entries


def build_stt_vocabulary_hint(
    entries: Sequence[DictionaryEntry],
    *,
    max_chars: int = MAX_STT_HINT_CHARS,
) -> str:
    """Build a compact comma-separated preferred-term hint within Whisper's token budget."""
    if not entries or max_chars <= 0:
        return ""
    chosen: list[str] = []
    seen: set[str] = set()
    used = 0
    for entry in entries:
        if not entry.enabled:
            continue
        term = entry.preferred_term.strip()
        if not term:
            continue
        key = term.lower()
        if key in seen:
            continue
        sep = 2 if chosen else 0  # ", "
        if used + sep + len(term) > max_chars:
            if not chosen:
                continue
            break
        chosen.append(term)
        seen.add(key)
        used += sep + len(term)
    return ", ".join(chosen)


def compose_stt_prompt(
    *,
    writing_mode: str,
    entries: Sequence[DictionaryEntry],
    max_vocab_chars: int = MAX_STT_HINT_CHARS,
) -> str | None:
    """Combine optional Developer-mode guidance with a budgeted vocabulary hint."""
    parts: list[str] = []
    if writing_mode == "developer":
        parts.append(
            "Technical dictation preserving code identifiers, CLI commands, flags, file paths, and API names."
        )
    vocab = build_stt_vocabulary_hint(entries, max_chars=max_vocab_chars)
    if vocab:
        parts.append(f"Vocabulary: {vocab}.")
    return " ".join(parts) if parts else None


def _phrase_to_pattern(phrase: str) -> str:
    """Convert a phrase to a boundary-safe regex allowing flexible whitespace/hyphens between words."""
    tokens = phrase.strip().split()
    if len(tokens) > 1:
        # Allow spaces or hyphens between multi-word spoken variations (e.g. "lang graph" / "lang-graph").
        inner = r"[\s\-]+".join(re.escape(tok) for tok in tokens)
    else:
        inner = re.escape(phrase.strip())
    return rf"(?<!\w){inner}(?!\w)"


def _is_single_word_case_only(variation: str, preferred: str) -> bool:
    """True when `variation` and `preferred` are the same single word differing only in case."""
    v = variation.strip()
    p = preferred.strip()
    if " " in v or "-" in v or " " in p or "-" in p:
        return False
    return v.lower() == p.lower()


def apply_dictionary(
    text: str,
    entries: Sequence[DictionaryEntry],
    *,
    writing_mode: str = "smart",
) -> str:
    """Apply enabled dictionary entries in a deterministic, single-pass, boundary-safe scan.

    - Longest variation/phrase always wins when entries overlap.
    - Never replaces substrings inside unrelated words.
    - Skips single-word case-only replacements in `developer` writing mode so intentional
      lowercase code identifiers stay untouched.
    - Never double-replaces already substituted output.
    """
    if not text or not entries:
        return text

    is_dev = writing_mode == "developer"
    # Map normalized key -> (source_phrase, preferred_term, is_case_only_single_word)
    rule_map: dict[str, tuple[str, str, bool]] = {}

    for entry in entries:
        if not entry.enabled:
            continue
        preferred = entry.preferred_term.strip()
        if not preferred:
            continue

        candidates = list(entry.spoken_variations)
        # Also allow matching the preferred term itself for consistent casing (e.g. "langgraph" -> "LangGraph"),
        # unless it is a single-word case-only rule in Developer mode.
        candidates.append(preferred)

        for raw_var in candidates:
            var = raw_var.strip()
            if not var:
                continue
            case_only = _is_single_word_case_only(var, preferred)
            if is_dev and case_only:
                continue
            key = re.sub(r"[\s\-]+", " ", var.lower())
            # Deterministic conflict resolution: keep first (entries arrive newest-updated first)
            # unless identical length wasn't set yet.
            if key not in rule_map:
                rule_map[key] = (var, preferred, case_only)

    if not rule_map:
        return text

    # Sort longest phrases first so e.g. "lang graph framework" beats "lang graph".
    ordered_rules = sorted(
        rule_map.values(),
        key=lambda r: (len(r[0].split()), len(r[0])),
        reverse=True,
    )

    group_patterns: list[str] = []
    group_targets: dict[str, str] = {}
    for idx, (phrase, preferred, _) in enumerate(ordered_rules):
        gname = f"m{idx}"
        group_patterns.append(f"(?P<{gname}>{_phrase_to_pattern(phrase)})")
        group_targets[gname] = preferred

    combined = re.compile("|".join(group_patterns), re.IGNORECASE | re.UNICODE)

    def _replace(match: re.Match[str]) -> str:
        gname = match.lastgroup
        if not gname:
            return match.group(0)
        return group_targets[gname]

    return combined.sub(_replace, text)


def _norm_tokens(text: str) -> list[str]:
    return [tok.lower() for tok in _WORD_RE.findall(text)]


def _entry_relevance_score(entry: DictionaryEntry, lower_text: str, text_tokens: set[str]) -> int:
    """Return a positive relevance score if the entry may apply to `text`, else 0."""
    score = 0
    phrases = [entry.preferred_term, *entry.spoken_variations]
    for phrase in phrases:
        p = phrase.strip().lower()
        if not p:
            continue
        p_norm = re.sub(r"[\s\-]+", " ", p)
        if re.search(_phrase_to_pattern(p_norm), lower_text, re.IGNORECASE | re.UNICODE):
            return 100
        # Handle slight STT distortion (e.g. "langgraph" vs "lang graph", or shared distinctive prefix).
        compact_p = re.sub(r"[\s\-]+", "", p)
        if len(compact_p) >= 4 and compact_p in re.sub(r"[\s\-]+", "", lower_text):
            score = max(score, 85)
            continue
        p_tokens = _norm_tokens(p)
        if p_tokens:
            overlap = sum(1 for t in p_tokens if t in text_tokens)
            if overlap == len(p_tokens):
                score = max(score, 75)
            elif overlap > 0 and len(p_tokens) >= 2:
                # Only count partial overlap on multi-word entries when a meaningful token (>=4 chars) matches.
                if any(len(t) >= 4 and t in text_tokens for t in p_tokens):
                    score = max(score, 40)
            elif len(p_tokens) == 1 and len(p_tokens[0]) >= 5:
                # Prefix match catches minor Whisper suffix/ending slips (e.g. "sumant" / "sumanth").
                pt = p_tokens[0]
                prefix = pt[:4]
                if any(tok.startswith(prefix) and abs(len(tok) - len(pt)) <= 2 for tok in text_tokens):
                    score = max(score, 55)
    return score


def select_relevant_entries(
    transcript: str,
    entries: Sequence[DictionaryEntry],
    *,
    max_entries: int = MAX_ENHANCEMENT_ENTRIES,
) -> list[DictionaryEntry]:
    """Select only entries relevant to `transcript`, capped to control prompt size and cost."""
    if not transcript.strip() or not entries or max_entries <= 0:
        return []
    lower_text = transcript.lower()
    text_tokens = set(_norm_tokens(lower_text))
    scored: list[tuple[int, int, DictionaryEntry]] = []
    for idx, entry in enumerate(entries):
        if not entry.enabled or not entry.preferred_term.strip():
            continue
        sc = _entry_relevance_score(entry, lower_text, text_tokens)
        if sc > 0:
            scored.append((sc, -idx, entry))
    scored.sort(reverse=True)
    return [item[2] for item in scored[:max_entries]]


def format_dictionary_context(entries: Sequence[DictionaryEntry]) -> str:
    """Format selected relevant entries concisely for AI enhancement system prompts."""
    if not entries:
        return ""
    lines = [
        "Preferred terminology (use exact spelling ONLY where relevant; never force into unrelated text):"
    ]
    for entry in entries:
        parts = [f"- {entry.preferred_term}"]
        if entry.spoken_variations:
            shown = ", ".join(entry.spoken_variations[:4])
            parts.append(f"(spoken: {shown})")
        if entry.notes:
            note = entry.notes.replace("\n", " ").strip()
            if len(note) > MAX_NOTE_HINT_CHARS:
                note = note[: MAX_NOTE_HINT_CHARS - 1].rstrip() + "…"
            parts.append(f"— {note}")
        lines.append(" ".join(parts))
    return "\n".join(lines)
