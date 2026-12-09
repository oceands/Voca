# Voca Architecture

Voca is a local-first desktop voice dictation application built with **Tauri v2**, **Rust**, **React 19**, **TypeScript**, and **Zustand**, designed strictly for **Windows** and **macOS**.

---

## High-Level Data Flow

1. **Global Shortcut Capture (`shortcut/`)**:
   A single shared `handy-keys` `KeyboardListener` monitors global key-down and key-up events (plus DOM `e.code` fallback inside WebView2 shortcut recording), driving `DictationCoordinator`.
2. **State Machine Coordinator (`pipeline/coordinator.rs`)**:
   `CoordinatorCore` tracks `Idle -> Starting -> Listening -> Stopping` with push-to-talk, toggle, and smart hold/tap transitions, `PendingPress` parity across busy transition windows, and a 50 ms `RELEASE_GRACE` bounce guard.
3. **Dictation Pipeline (`pipeline/mod.rs`)**:
   - Opens/reuses warm microphone capture (`audio/capture.rs` -> 16 kHz resampled mono).
   - Optionally streams chunks into live-preview models (`moonshine-streaming-*`, `voxtral-mini-4b-realtime`).
   - Filters silence with Silero VAD (`audio/vad.rs`) and splits long clips cleanly (`audio/chunking.rs`).
   - Runs isolated out-of-process ASR (`engine/supervisor.rs` + `--voca-worker` using `transcribe-cpp`), retaining a 64-line stderr tail on crash diagnostics.
   - Applies two-pass deterministic Dictionary rules + filler cleanup (`text/cleanup.rs`), followed optionally by BYO Cloud AI Polish (`text/polish.rs`) with active-app context and exact Dictionary term preservation.
   - Injects text via native paste or keystrokes (`paste/{windows,macos,input,tx}.rs`) and persists recordings & history to SQLite (`managers/history.rs`).

---

## Backend Module Layout (`src-tauri/src/`)

| Module | Responsibility |
| --- | --- |
| `lib.rs` | Thin Tauri bootstrapper (< 250 lines), `tauri-specta` setup, state wiring, pre-run macOS activation policy |
| `cli.rs` | `clap` runtime-only CLI flags (`--start-hidden`, `--no-tray`, `--debug`) |
| `catalog/` | Unified offline `catalog.json` (schema v1) embedded via `include_str!` |
| `settings/` | `SettingsManager` with atomic saves, poison recovery, `customWords -> dictionary` migration, JSON salvage |
| `managers/` | Independently managed `Arc<T>` services: `AudioManager`, `ModelManager`, `TranscriptionManager`, `HistoryManager` (`rusqlite_migration`) |
| `pipeline/` | `DictationPipeline`, `DictationCoordinator`, and `idle_watcher` |
| `engine/` | Subprocess protocol, hardened `EngineSupervisor`, isolated `--voca-worker` |
| `text/` | `cleanup.rs` (two-pass dictionary & fillers) and `polish.rs` (BYO OpenAI-compatible client) |
| `platform/` | Native UI/OS integration: `overlay.rs` (`tauri-nspanel` / Win32 topmost), `tray.rs`, `permissions.rs`, `webview.rs` |
| `paste/` | Clipboard-preserving paste, foreground app detection, direct typing |
| `shortcut/` | Single-hook `handy-keys` listener and key mapping |
| `notices.rs` & `events.rs` | Structured `NoticeCode` system notices (UI prose lives on frontend) and typed `tauri-specta` events |
| `commands/` | Focused `#[tauri::command]` handlers injecting only the required `Arc<T>` managers |

---

## Frontend Architecture (`src/`)

- **Compile-Time IPC Contract (`src/bindings.ts`)**:
  Generated automatically by `tauri-specta` in debug builds and `cargo test`. `src/lib/bridge.ts` delegates every native call and event subscription to `bindings.ts`, while keeping a zero-Rust `localStorage` + Web Speech API fallback for browser previews (`npm run dev`).
- **Focused Zustand Stores (`src/stores/`)**:
  - `settingsStore.ts` — persisted user settings, navigation tab, app paths, OS permissions, atomic Dictionary/ModelConfig updates
  - `pipelineStore.ts` — high-frequency recording state, audio level meters, live streaming transcript, overlay test timer
  - `modelStore.ts` — unified catalog, download progress, partial/installed state, hardware compute tier detection
  - `historyStore.ts` — paginated dictation history, audio replay, and failed-clip retry
  - `noticeStore.ts` — system warning/error notices mapped through exhaustive `src/lib/notices.ts` copy
- **Standalone Overlay (`src/pill/main.tsx`)**:
  Dedicated lightweight window (`pill.html`) subscribing directly to typed Tauri events (`pipelineStateEvent`, `audioLevelsEvent`, `streamTextEvent`, `themeChangedEvent`).
