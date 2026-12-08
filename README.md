# Voca

**Open-source, local-first voice-to-text dictation desktop app** powered by **Rust**, **Tauri v2**, **Silero VAD**, **whisper.cpp**, and **TypeScript / React**.

Speak anywhere on your desktop via a global shortcut (`Ctrl+Shift+Space` / `Cmd+Shift+Space`), filter silence locally with Silero VAD ONNX, transcribe offline with local model weights, and paste directly into the active window.

---

## Features

- **100% Local Audio Pipeline (Rust):** `cpal` 16 kHz mono mic capture → Silero VAD v5 (`ort` ONNX Runtime) silence trimming → `whisper-rs` (`whisper.cpp`) inference → clipboard-preserving paste (`arboard` + `enigo`).
- **Configurable Global Shortcut:** Smart Hold/Tap (`>= 300 ms` hold releases to stop; short tap toggles), Hold-only, Toggle-only, and recording-scoped `Escape` cancel.
- **Unified Model Registry (`models-registry.json`):** Single JSON manifest backing all 29 cataloged speech models with Hugging Face download URLs, original Voca 0–100 Resonance language scores, and pluggable backend dispatch (`src-tauri/src/engines/`).
- **Dashboard & Insights:** Dictation history feed, Words Dictated, Avg/Peak WPM, daily streak, time saved, and **Obsidian Dark** / **Pearl Light** themes.

---

## Architecture

| Layer | Location | Responsibility |
| --- | --- | --- |
| **Model Registry** | `models-registry.json` | Single source of truth for Hugging Face URLs, filenames, engines, and runtime readiness |
| **Native Backend (Rust)** | `src-tauri/src/` | Audio capture (`audio.rs`), VAD (`vad.rs`), downloader (`downloader.rs`), engines (`engines/mod.rs`, `whisper_engine.rs`), paste (`paste.rs`), tray & shortcuts (`lib.rs`) |
| **Desktop UI (TypeScript / React)** | `src/` | Views (`HomeView`, `InsightsView`, `ModelsView`, `GeneralView`, `AdvancedView`, `AboutView`), `pill.html` floating overlay, Tauri IPC bridge (`src/lib/bridge.ts`) |

---

## Prerequisites

- **Node.js** 20+ & `npm`
- **Rust** (`rustup` stable toolchain)
- **Windows:** Visual Studio 2022 Build Tools (`Desktop development with C++` + Windows 10/11 SDK), CMake, LLVM (`LIBCLANG_PATH` pointing to `LLVM\bin`)
- **macOS:** Xcode Command Line Tools & CMake (`brew install cmake`)
- **Linux:** `build-essential`, `cmake`, `clang`, `libwebkit2gtk-4.1-dev`, `libasound2-dev`, `libxdo-dev`

---

## Development vs Standalone `.exe`

Because Voca compiles your UI and Rust code into a native desktop binary, there are **two distinct workflows**:

1. **Hot-reload development (`npm run dev:app` / `npm run tauri dev`):**
   - Starts a local Vite dev server on `http://localhost:1420` **inside** the native Tauri window.
   - Edits in `src/` hot-reload immediately in the running app window; edits in `src-tauri/src/` automatically recompile and restart `voca.exe`.
2. **Standalone distributable `.exe` (`npm run build:exe` / `npm run tauri build`):**
   - Bundles the compiled React UI (`dist/`) directly into `src-tauri/target/release/voca.exe` (and installers under `src-tauri/target/release/bundle/`).
   - **No Vite server or browser needed** — you can double-click `voca.exe` anywhere.
   - Because `dist/` is baked into the binary at build time, **code changes do NOT update a previously built `.exe` until you re-run `npm run build:exe`**.

---

## Where Data & Models Live

Voca stores everything locally in Tauri's standard app data directory:

- **Windows:** `%APPDATA%\com.voca.desktop\` (`C:\Users\<user>\AppData\Roaming\com.voca.desktop\`)
  - `models\<model-id>\` — downloaded Hugging Face weights + `models\vad\silero_vad.onnx`
  - `settings.json` — shortcuts, language selection, theme, model config
  - `dictations.json` — local dictation log
- **macOS:** `~/Library/Application Support/com.voca.desktop/`
- **Linux:** `~/.local/share/com.voca.desktop/`

---

## Contributing

We welcome PRs — especially new Rust inference runners (`onnx-tdt`, `onnx-ctc`, `audio-llm`) and new model entries! See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
