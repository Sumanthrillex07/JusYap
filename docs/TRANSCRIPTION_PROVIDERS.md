# Transcription Providers (Planned: Phase 2–3)

## Supported Providers

| Provider | Kind | License | Notes |
|---|---|---|---|
| `faster_whisper` | Local | MIT (CTranslate2 MIT) | Great CPU `int8` performance via PyAV wheels; no separate ffmpeg binary required |
| `whisper_cpp` | Local | MIT (ggml MIT) | Lightweight native C/C++ inference; needs prebuilt binary or CMake + C++ toolchain |
| `openai_whisper` | Cloud | Commercial API (BYOK) | Requires explicit user selection and privacy disclosure |
| `groq_whisper` | Cloud | Commercial API (BYOK) | Fast cloud Whisper endpoint; explicit opt-in |

## Model Licensing Note

OpenAI Whisper base model weights are released under the **MIT License**, permitting redistribution with attribution notices. Always verify the license of any third-party fine-tuned or distilled model before bundling or recommending it.

## Adding a New Provider

1. Implement the `TranscriptionProvider` protocol in `services/ai-engine/jusyap_engine/transcription/`.
2. Declare `provider_id`, `kind` (`"local"` or `"cloud"`), and `supports_live_streaming` honestly.
3. Register it in `providers/__init__.py` and add unit tests covering success, timeout, cancellation, and error mapping.
4. Never fall back silently from local to cloud.
