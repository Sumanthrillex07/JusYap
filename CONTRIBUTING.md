# Contributing to JusYap

Thank you for your interest in contributing to JusYap.

## Engineering Rules

1. Keep Rust, Python, and React responsibilities strictly separated.
2. All Rust↔Python communication must follow `shared/schemas/ipc-*.schema.json` over stdio NDJSON. Never introduce a local HTTP server for IPC.
3. Send logs strictly to `stderr` in Python; keep `stdout` exclusively for IPC messages.
4. Never commit API keys, secrets, audio files, model weights, or SQLite databases.
5. Never add fake audio waveforms, mock transcripts, or silent cloud fallbacks in production code.
6. Run relevant tests (`python scripts/validate_schemas.py`, `pytest`, `npm run build`, `npm test`, `cargo test`) before submitting changes.

## Submitting Changes

1. Fork or branch from `main` using a descriptive branch name.
2. Keep pull requests focused and include tests for behavior changes.
3. Update relevant READMEs or inline comments when architecture, IPC, or provider interfaces change.

## License

By contributing, you agree that your contributions will be licensed under the [Apache License 2.0](LICENSE).
