# IPC Protocol Specification (v1.0.0)

Canonical schemas live in:
- `shared/schemas/ipc-envelope.schema.json`
- `shared/schemas/ipc-messages.schema.json`
- `shared/contracts/ipc.ts`
- `services/ai-engine/jusyap_engine/ipc/protocol.py`
- `apps/desktop/src-tauri/src/ipc/mod.rs`

## Transport Rules

- **Format:** UTF-8 line-delimited JSON (NDJSON), one message per `\n`-terminated line.
- **Rust → Python (`stdin`):** Request envelopes.
- **Python → Rust (`stdout`):** Response and Event envelopes **exclusively**.
- **Diagnostics (`stderr`):** Human-readable logs only. No API keys, audio, or transcripts.
- **Versioning:** Exact match on `protocol_version: "1.0.0"`. Mismatches return `VERSION_MISMATCH`.

## Envelopes

1. **Request:** `protocol_version`, `kind: "request"`, `id`, `method`, `params`, optional `timeout_ms`, `timestamp_ms`.
2. **Response:** `protocol_version`, `kind: "response"`, `id`, `ok`, either `result` (when `ok: true`) or `error` (when `ok: false`), `timestamp_ms`.
3. **Event:** `protocol_version`, `kind: "event"`, `event`, optional `operation_id`, `payload`, `timestamp_ms`.

## Methods (Requests)

| Method | Phase | Purpose |
|---|---|---|
| `engine.init` | 0 | Handshake, client platform/arch, emits `engine.ready` |
| `engine.health` | 0 | Status, uptime, active operation, loaded model |
| `engine.shutdown` | 0 | Graceful termination |
| `operation.cancel` | 0 | Cancel active/queued operation and discard audio buffers |
| `recording.start` | 2 | Begin real microphone capture |
| `recording.stop` | 2 | Stop capture and begin transcription |
| `transcription.transcribe` | 2/3 | Direct transcription invocation |
| `enhancement.enhance` | 4 | LLM enhancement with explicit writing mode |
| `model.list` / `load` / `unload` / `download` / `download.cancel` / `delete` | 3 | Local model lifecycle |
| `provider.test` | 3/4 | Validate provider reachability / credentials |

## Events (Notifications)

- `engine.ready`
- `recording.started`, `recording.stopped`, `recording.warning`
- `audio.level` (real RMS/peak levels for waveform)
- `transcription.progress`, `transcription.completed`
- `enhancement.started`, `enhancement.completed`
- `insertion.request`
- `model.download.progress`, `model.loaded`
- `operation.cancelled`
- `engine.error`

## Crash & Cancellation Separation

- **Cancellation** (`operation.cancel`) stops capture/processing, clears in-memory buffers, emits `operation.cancelled`, and never retries.
- **Sidecar Crash** is detected by Rust via unexpected process exit/EOF. Rust restarts the sidecar, re-runs `engine.init` + `engine.health`, and notifies the user that in-memory audio cannot be recovered.
