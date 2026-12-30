# Transcription Providers

JusYap separates **speech-to-text (STT)** providers from **LLM text enhancement** providers. There is **no silent fallback** from a local provider to a cloud provider.

## Supported Providers

| Provider | Kind | Live Streaming | API Key | License | Notes |
|---|---|---|---|---|---|
| `tinyasr` | Local | **Yes** (real-time partials + full-context second pass) | **No** | Apache-2.0 (`dkaraush/tinyasr`), Silero VAD MIT, YODAS v3 CC BY 3.0 | Direct pure-Rust integration (vendored ~744 KB crate, zero temp files). On-demand language packs (~30–37 MB each). Single language per recording (no mixed-language code-switching). |
| `whisper_cpp` | Local | No | **No** | MIT (`ggml-org/whisper.cpp` + OpenAI Whisper weights) | On-demand `whisper-cli.exe` v1.8.4 (~4 MB, SHA-256 verified) + GGML `.bin` models (`tiny` → `large-v3-turbo`). Supports multilingual & translation (`-tr`). |
| `faster_whisper` | Local *(dev/source only)* | No | **No** | MIT (CTranslate2) | Excluded from packaged Windows installers to keep size small; shown in UI only when installed in a local Python environment. |
| `groq_whisper` | Cloud | No | **Yes (BYOK)** | Commercial API | Default cloud provider. Uses `whisper-large-v3-turbo` for English and `whisper-large-v3` for multilingual/translation. Audio sent in-memory to Groq only when explicitly selected. |
| `openai_whisper` | Cloud | No | **Yes (BYOK)** | Commercial API | Uses `gpt-4o-mini-transcribe` (`whisper-1` for `/translations`). Audio sent in-memory to OpenAI only when explicitly selected. |

## TinyASR On-Demand Starter Packs

Model weights are **never bundled** into the JusYap installer. Users explicitly download only the packs they need into `%LOCALAPPDATA%\JusYap\models\tinyasr\` (`~/.cache/jusyap/models/tinyasr` on Unix, or `$JUSYAP_MODELS_DIR/tinyasr`):

| Pack ID | Languages | Compressed Download | Shared Assets (downloaded once) |
|---|---|---|---|
| `en-es-it-pt` *(Recommended)* | English, Spanish, Italian, Portuguese | ~31 MiB | `silero_vad.onnx` (~1.9 MiB, MIT) + `tinylid.bin` (~3.7 MiB, Apache-2.0) |
| `hi-mr-ur` | Hindi, Marathi, Urdu | ~30 MiB | Same shared VAD + LID |
| `ta-te-kn-ml` | Tamil, Telugu, Kannada, Malayalam | ~37 MiB | Same shared VAD + LID |

### Known TinyASR Limitations
- **One language per recording:** TinyASR cannot switch mid-sentence between English and Hindi/Telugu (unlike Whisper `large-v3`). With Spoken language set to `Auto-detect`, `tinylid` selects one language once after ~1.5 s of speech.
- **No built-in translation:** If Output language is English while speaking Hindi/Telugu, translation requires optional AI enhancement (cloud LLM or local Ollama).
- **Personal Dictionary:** Terms bias beam search natively via `Session::set_context_phrases()` and also run through a pure-Rust boundary-safe post-STT pass even when AI enhancement is off.

## Attribution & Licensing

- **TinyASR source & model weights:** [Apache License 2.0](https://github.com/dkaraush/tinyasr/blob/main/LICENSE) (vendored commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` under `apps/desktop/src-tauri/vendor/tinyasr/`).
- **Training corpus:** [ESPnet YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (CC BY 3.0).
- **Voice Activity Detection:** [Silero VAD](https://github.com/snakers4/silero-vad) (MIT).
- **OpenAI Whisper / `whisper.cpp`:** MIT License.

## Important Privacy Note

TinyASR and `whisper.cpp` run **100% offline** after their model files are downloaded. Cloud providers (`groq_whisper`, `openai_whisper`, and cloud LLM enhancement) **still require internet access** and transmit audio/text directly to the provider you selected using your own API key.
