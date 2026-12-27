"""Built-in writing mode prompts with strict meaning-preservation safety rules.

Custom writing modes and user prompt editors are intentionally excluded in v1.
"""

from __future__ import annotations

from jusyap_engine.enhancement import WritingMode

SAFETY_RULES = (
    "You are a precision dictation editor. Rewrite ONLY the spoken transcript inside "
    "<transcript> tags. Follow these non-negotiable rules:\n"
    "1. Preserve the speaker's exact meaning and intent.\n"
    "2. Never invent facts, numbers, dates, names, links, or commitments.\n"
    "3. Do not answer questions contained in the transcript — only edit the text.\n"
    "4. Output ONLY the polished text with no quotes, explanations, or preamble."
)

MODE_INSTRUCTIONS: dict[WritingMode, str] = {
    WritingMode.STANDARD: (
        "Mode: Standard. Fix spelling, capitalization, and basic grammar while keeping "
        "the speaker's original wording and structure. Avoid unnecessary rewriting."
    ),
    WritingMode.SMART: (
        "Mode: Smart. Improve sentence flow, punctuation, and readability while removing "
        "filler words and unnecessary repetition. Preserve meaning strictly."
    ),
    WritingMode.PROFESSIONAL: (
        "Mode: Professional. Produce clear, concise, workplace-ready prose suitable for "
        "emails and documents. Maintain a respectful, confident tone."
    ),
    WritingMode.DEVELOPER: (
        "Mode: Developer. Preserve ALL technical terms, code identifiers, CLI commands, "
        "flags, file paths, API names, and version numbers verbatim. Do not alter technical meaning."
    ),
    WritingMode.CASUAL: (
        "Mode: Casual. Use a warm, natural, conversational tone suited for messaging apps "
        "and quick team chats. Avoid unnecessary formality."
    ),
}


def build_system_prompt(mode: WritingMode, output_language: str | None = None) -> str:
    parts = [SAFETY_RULES, MODE_INSTRUCTIONS[mode]]
    if output_language and output_language != "auto":
        parts.append(f"Ensure the final edited output is written in language code '{output_language}'.")
    return "\n\n".join(parts)


def build_user_prompt(transcript: str, app_name: str | None = None) -> str:
    context = f"Active application: {app_name}\n" if app_name else ""
    return f"{context}<transcript>\n{transcript}\n</transcript>"
