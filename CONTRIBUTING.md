# Contributing to Voca

Thank you for helping build **Voca**, an open-source, local-first voice dictation app for **Windows** and **macOS**.

## Supported Platforms

Voca targets **Windows 10/11 (x86_64)** and **macOS (Apple Silicon / Universal)** exclusively. Please keep pull requests scoped to Windows and macOS cleanly without introducing Linux, X11, or Wayland dependencies.

## Prerequisites

### Common
- **Node.js 22+** and `npm`
- **Rust stable** (`rustup toolchain install stable`) with `rustfmt` and `clippy`

### Windows
- **Visual Studio Build Tools 2022** (Desktop development with C++)
- **CMake** on `PATH`
- **LLVM / libclang** (`LIBCLANG_PATH="C:\Program Files\LLVM\bin"`)

### macOS
- **Xcode Command Line Tools** (`xcode-select --install`)

## Development Workflow

```bash
# Install frontend dependencies
npm install

# Run the desktop app in development mode (auto-generates src/bindings.ts)
npm run tauri dev

# Run browser UI preview without compiling Rust (uses localStorage fallback)
npm run dev
```

### Runtime CLI Flags
Voca accepts optional runtime flags that override behavior for the current session without modifying `settings.json`:
- `--start-hidden` — start silently in the tray without opening the main window
- `--no-tray` — disable the tray / menu bar icon for this session
- `--debug` — enable verbose debug logging (`RUST_LOG` overrides if set)

## Checks & Tests

Run all checks locally before opening a PR:

```bash
# Frontend
npm test
npx tsc --noEmit
npm run build

# Rust backend
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

> Note: Running `cargo test` executes `export_bindings_to_frontend`, which keeps `src/bindings.ts` synchronized with Rust IPC commands and events.

## Adding or Updating ASR Models

All offline model metadata, Resonance Scores, capabilities, and Hugging Face artifact URLs live in a single unified catalog:

1. Edit [`src-tauri/src/catalog/catalog.json`](src-tauri/src/catalog/catalog.json).
2. Pin every artifact URL to an immutable commit hash (`resolve/<commit>/...`) and include its exact lowercase 64-character `sha256` hex digest.
3. Verify the catalog integrity tests with `cargo test --manifest-path src-tauri/Cargo.toml catalog` and `npm test`.
