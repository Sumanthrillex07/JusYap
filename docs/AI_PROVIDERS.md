# AI Enhancement Providers (Planned: Phase 4)

## Provider Display Order

1. **Groq** (`groq`)
2. **OpenAI** (`openai`)
3. **Google Gemini** (`gemini`)
4. **Anthropic Claude** (`anthropic`)
5. **Ollama** (`ollama`) — local
6. **Generic OpenAI-compatible** (`openai_compatible`)

## Built-in Writing Modes

- **Standard:** Spelling & basic grammar, minimal rewriting.
- **Smart:** Improved structure and readability without losing meaning.
- **Professional:** Workplace clarity and polished tone.
- **Developer:** Preserves code identifiers, commands, file paths, and API names strictly.
- **Casual:** Natural, conversational tone.

## Safety Guarantees

- Preserve user meaning. Never invent facts, dates, names, or commitments.
- If enhancement fails, preserve and offer the original transcript.
- Fallback providers run **only** when explicitly configured by the user.
- API keys live exclusively in Windows Credential Manager / macOS Keychain — never in SQLite, config files, logs, or persisted frontend state.
