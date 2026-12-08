# Contributing to Voca

Thank you for helping build **Voca**! This guide explains the project layout, how to run checks, how to add new models, and how to wire new Rust inference backends.

---

## Quick Setup

```bash
git clone https://github.com/<your-org>/voca.git
cd voca
npm install
```

### Useful NPM Scripts

| Command | Purpose |
| --- | --- |
| `npm run dev:app` | Launch the native Tauri desktop app with hot-reloading UI & auto-rebuilt Rust |
| `npm run build:exe` | Compile standalone release binary (`src-tauri/target/release/voca.exe`) & installers |
| `npm run check:ui` | Type-check the React / TypeScript frontend (`tsc -b`) |
| `npm run check:rust` | Type-check the Rust backend (`cargo check`) |
| `npm run build` | Build production frontend assets into `dist/` |

> **Note:** On Windows dev machines with fresh toolchains, ensure `cargo`, `cmake`, and `clang` (`LIBCLANG_PATH=C:\Program Files\LLVM\bin`) are in your `PATH`.

---

## How to Add a New Model

Voca splits model metadata into two synced places:

1. **Download Manifest — `models-registry.json`:**
   Add an entry under `"models"` with a unique `"id"`, `"repo"`, `"engine"` (`whisper-ggml`, `onnx-tdt`, `onnx-ctc`, or `audio-llm`), `"runtimeReady"` boolean, and the exact `"files"` array pointing to public Hugging Face `resolve/main/...` URLs:

   ```json
   {
     "id": "my-model-id",
     "repo": "org/my-model-repo",
     "engine": "whisper-ggml",
     "runtimeReady": true,
     "files": [
       {
         "name": "ggml-model.bin",
         "url": "https://huggingface.co/org/my-model-repo/resolve/main/ggml-model.bin"
       }
     ]
   }
   ```

   Both Rust (`src-tauri/src/downloader.rs` via `include_str!`) and TypeScript (`src/data/modelsCatalog.ts`) read `models-registry.json` automatically at compile time.

2. **UI Catalog & Scoring — `src/data/modelsCatalog.ts`:**
   Add a matching entry to `RAW_MODELS_CATALOG` with `id`, `name`, `description`, `supportedLanguages`, `scores` (`0–100` Voca Resonance Score per language), `speed` (`1–4`), `sizeLabel`, `sizeMb`, `engine`, and `defaultParams`.

---

## How to Add a New Inference Engine (`onnx-tdt`, `onnx-ctc`, `audio-llm`)

Currently **`whisper-ggml`** models run offline via `whisper-rs` (`whisper.cpp`). All 29 models download real weights from Hugging Face to `<data_dir>/models/<model-id>/`, and non-Whisper engines route through `src-tauri/src/engines/mod.rs`.

To implement a new engine (for example Parakeet TDT or SenseVoice CTC via `ort`):

1. Implement the `TranscriptionBackend` trait (`id`, `is_loaded`, `unload`, `transcribe`) in a new module under `src-tauri/src/engines/` (e.g. `src-tauri/src/engines/onnx_tdt.rs`).
2. Wire your module in `src-tauri/src/engines/mod.rs` inside `EngineRouter::transcribe`.
3. Flip `"runtimeReady": true` for the supported model IDs in `models-registry.json`.

---

## Before Opening a Pull Request

Run both checks and confirm they exit `0`:

```bash
npm run check:ui
npm run check:rust
npm run build
```
