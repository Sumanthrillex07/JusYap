# Security & Privacy

## Audio Privacy
- Audio is captured and processed strictly in memory with bounded buffers.
- No audio files are written permanently to disk.
- Buffers are cleared immediately upon completion or cancellation.

## Cloud Disclosures
- No silent switching from local to cloud providers.
- Cloud transcription/enhancement clearly informs users that audio/text leaves the device to their chosen provider.

## Credential Security
- API keys use OS-native secure storage:
  - Windows Credential Manager
  - macOS Keychain
- Keys are never written to SQLite, JSON configs, logs, or persisted React state.

## History & Analytics
- Transcription history in local SQLite is **disabled by default**.
- Basic history stores final text + timestamp; Advanced stores original transcript, enhanced text, writing mode, app context, and provider metadata. Audio is never stored.
- Analytics are disabled by default (opt-in only) and never collect audio or transcripts.
- Diagnostic logs are local-only with zero API keys, audio, or transcripts.

## Open Source Disclosure
The repository is private during initial testing. Once made public, forks and copies cannot be recalled.
