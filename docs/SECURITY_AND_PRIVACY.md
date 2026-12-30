# Security & Privacy

## Audio Privacy
- Audio is captured and processed strictly in memory with bounded buffers.
- No audio files are written permanently to disk.
- Buffers are cleared immediately upon completion or cancellation.

## Cloud Disclosures
- No silent switching from local to cloud providers.
- Local providers (`tinyasr`, `whisper_cpp`, and local `ollama` enhancement) process audio/text **100% offline** once their model files are downloaded.
- Cloud transcription (`groq_whisper`, `openai_whisper`) and cloud LLM enhancement **still require internet access** and clearly inform users that audio/text leaves the device to their chosen provider.
- TinyASR language packs download on demand only with explicit user consent (`user_consent: true`) from the pinned Apache-2.0 `dkaraush/tinyasr` commit (`c2e03f26442ab2e4b9e14c3919a85eede2f86d84`). No model weights are bundled in the installer.

## Credential Security
- API keys use OS-native secure storage:
  - Windows Credential Manager
  - macOS Keychain
- Keys are never written to SQLite, JSON configs, logs, or persisted React state.

## History, Recent Transcripts, Dictionary & Analytics
- Full transcription history in local SQLite is **disabled by default**.
- Basic history stores final text + timestamp; Advanced stores original transcript, enhanced text, writing mode, app context, and provider metadata. Audio is never stored.
- **Recent Transcripts** keeps the newest 10 final transcripts locally in SQLite so nothing is lost when there is nowhere to insert.
- **Personal Dictionary** entries are stored strictly in local SQLite (no cloud sync, no telemetry). Disabled or deleted entries are never sent or applied. When using a cloud transcription or AI enhancement provider, only **relevant** enabled entries (and a ~250-char STT vocabulary hint) may be included in the request.
- **Voice-Powered Text Transformation** captures selected text only when explicitly invoked via its shortcut, never persists selected text/instructions/results to SQLite, refuses to read stale clipboard content on empty selections, and never replaces original text without explicit user approval. *(Note: simulating `Ctrl+C` may overwrite non-text clipboard items such as images or files.)*
- Analytics are disabled by default (opt-in only) and never collect audio or transcripts.
- Diagnostic logs are local-only with zero API keys, audio, or transcripts.

## Open Source Disclosure
The repository is private during initial testing. Once made public, forks and copies cannot be recalled.
