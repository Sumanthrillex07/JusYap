# JusYap AI & Audio Engine

Python sidecar engine for **JusYap** communicating strictly over line-delimited JSON-RPC (`stdin`/`stdout`).  
All diagnostic logs are emitted exclusively to `stderr` — **no local HTTP server is used.**

## Responsibilities

- **`audio/`** — In-memory microphone capture (`sounddevice`/PortAudio), exact anti-aliased `48 kHz → 16 kHz` decimation, bounded buffers, silence trimming, DC-offset removal, and quiet-mic normalization.
- **`transcription/`** — Cloud Whisper (`groq_whisper`, `openai_whisper`) with pooled keep-alive HTTP, smart `/audio/translations` model routing, hallucination filtering, plus local `faster_whisper` and `whisper_cpp` providers.
- **`enhancement/`** — 6 BYOK/local providers (Groq `openai/gpt-oss-20b` default w/ dynamic model discovery, OpenAI, Google Gemini, Anthropic Claude, Ollama, OpenAI-Compatible), `temperature=0.0`, 5 meaning-preserving writing modes, and output sanitization/hallucination guards.
- **`dictionary.py`** — Personal Dictionary vocabulary hints (~250-char Whisper budget), single-pass Unicode word-boundary replacement (Developer-mode case-safe), and relevance-filtered AI enhancement context (capped at 15 entries).
- **`models/`** — Consent-gated local model discovery, download progress/cancel, and deletion.
- **`ipc/`** — Protocol-versioned (`1.0.0`) NDJSON stdio server with non-blocking audio level emission and cancellation guards.

## Commands

```bash
pip install -e ".[audio,cloud,dev]"
python -m pytest -v
```

Build the standalone sidecar binary with `scripts/build_sidecar.ps1` (Windows x64). macOS and Linux support are planned for a future release.

See the root [README](../../README.md) and [IPC Protocol Specification](../../docs/IPC_PROTOCOL.md).
