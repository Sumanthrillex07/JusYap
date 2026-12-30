# Vendored Upstream: tinyasr

- **Source repository:** https://github.com/dkaraush/tinyasr
- **Pinned commit SHA:** `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (2026-12-29)
- **License:** Apache-2.0 (see `LICENSE` in this directory)
- **Why vendored:** The upstream git repository stores ~1.3 GB of `.tzf.gz` model files inside `models/`. Vendoring only the unmodified Rust library (`Cargo.toml`, `LICENSE`, `include/`, `src/` — ~744 KB) keeps local builds and CI instantaneous while downloading only the model packs a user explicitly requests at runtime.
- **Model & training attributions:**
  - TinyASR model weights: Apache-2.0
  - Silero VAD (`silero_vad.onnx.gz`): MIT (https://github.com/snakers4/silero-vad)
  - Primary training corpus: ESPnet YODAS v3, CC BY 3.0 (https://huggingface.co/datasets/espnet/yodas3)
