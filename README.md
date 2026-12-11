# Voca

**Turn your voice into text anywhere you can type.** Voca is a free, open-source desktop dictation app for Windows and macOS. Press a shortcut, speak naturally, and Voca transcribes your words and pastes them into the app you’re using.

Speech recognition runs on your computer with the model you choose. After downloading a model, you can dictate without an internet connection. No account or subscription is needed for local dictation.

[![CI](https://github.com/oceands/Voca/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/oceands/Voca/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/License-MIT-00cdb2.svg)](LICENSE)

## See Voca

<p align="center">
  <img src="brand/screens/home-dark.png" alt="Voca home screen showing dictation history and shortcuts" width="1000">
</p>

Choose a speech model that fits your languages and computer. Voca shows each model’s supported languages, download size, and community-facing scores in the app.

<p align="center">
  <img src="brand/screens/models-dark.png" alt="Voca model library showing model choices and download sizes" width="1000">
</p>

## What you can do

- **Dictate in your everyday apps.** Voca pastes completed text into the active window.
- **Choose how the shortcut works.** Hold it while speaking, tap to start and stop, or use Smart mode for either style. The default shortcut is **Ctrl + Shift + Space** on Windows and **Command + Shift + Space** on macOS.
- **Pick a speech model.** Browse, download, and switch between models in Voca. Model size and language support vary.
- **Use live previews with supported models.** See recognized text while you are speaking.
- **Keep useful words consistent.** Add names and specialist terms to your dictionary and clean up common filler words.
- **Review past dictations.** Search, copy, replay, retry, export, or delete items from your local history.
- **Make it yours.** Choose a light or dark appearance and adjust recording behavior.

## Privacy, in plain language

Voca recognizes speech on your computer using the model you selected. Model files are downloaded when you choose them; after that, local dictation can work offline. Your settings, dictation history, downloaded models, and saved recordings are kept in your local app data folder.

There is an optional AI text-polishing feature for people who configure a compatible provider and turn it on. When used, the transcript text is sent to that provider for editing. You do not need this feature for normal dictation.

## Get Voca

When a release is available, download it from **[GitHub Releases](https://github.com/oceands/Voca/releases)**. Choose the installer for your computer:

| Computer | Download |
| --- | --- |
| Windows 64-bit | `.exe` or `.msi` installer |
| Windows ARM | ARM64 `.exe` or `.msi` installer |
| Mac with Apple silicon | `.dmg` installer |
| Intel Mac | `.dmg` installer |

The first launch guides you through choosing languages, downloading a speech model, and setting up your microphone and shortcut. Models can be large, so their download size is shown before you choose one. The app itself does not include every speech model.

**Note:** Current builds are not signed with paid platform certificates. Windows or macOS may show an additional security warning when you open an installer or app.

## Want to help?

You don’t need to know the whole codebase to make a useful contribution. Some good first steps:

- Try the app on Windows or macOS and report confusing setup steps or bugs.
- Improve a screen, keyboard interaction, or accessibility detail.
- Improve the help text or add a screenshot for a feature.
- Add a speech model to the catalog with its source, license, supported languages, and verified file checksum.
- Fix a small issue or add a regression test.

See the [contribution guide](CONTRIBUTING.md) for setup instructions, checks, and model catalog rules. If you are unsure where to begin, open an issue describing what you would like to work on before making a large change.

## Build Voca from source

### What you need

- **Node.js 22 or newer** and npm
- **Rust stable** with `rustfmt` and `clippy`
- **Windows:** Visual Studio Build Tools with C++, CMake, and LLVM/libclang
- **macOS:** Xcode Command Line Tools

Voca currently targets Windows and macOS. Linux is not a supported desktop target yet.

### Run the desktop app

```bash
git clone https://github.com/oceands/Voca.git
cd Voca
npm ci
npm run tauri dev
```

To preview only the web interface in a browser, run `npm run dev`. Some native features, including microphone capture and global shortcuts, require the desktop app.

### Run the checks

```bash
npm test
npx tsc --noEmit
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

The same checks run on Windows and macOS in [GitHub Actions](https://github.com/oceands/Voca/actions/workflows/ci.yml).

## Where Voca saves your data

Voca keeps app data on your computer:

- **Windows:** `%APPDATA%\com.voca.desktop\`
- **macOS:** `~/Library/Application Support/com.voca.desktop/`

This folder contains your settings, local history database, recordings, and downloaded speech models. You can manage your history from inside the app; the About page also provides access to the data folder.

## Project details

Voca is built with **Rust**, **Tauri**, **React**, and **TypeScript**. The Rust side handles microphone capture, speech processing, local model downloads, history, and pasting text; the React interface provides setup, dictation history, model choices, and settings.

The app is licensed under the [MIT License](LICENSE). Speech models are distributed under their own licenses; check the model details in Voca before downloading or using one.
