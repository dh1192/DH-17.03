# DH 17.03 — Hardware & AI Monitor

Windows x64 personal monitor for the MAJESTY 9.16-inch USB display, derived from Libre Panel. This repository is a complete source snapshot consolidated through the Video Fix patch (2026-12-15), not a new independent upstream project.

## Features
- Native 1920 x 462 MAJESTY theme, 1920 x 480 original theme, separate multi-account theme, orientation controls.
- Codex and Claude CLI quota profiles (up to 4 per provider), Antigravity current CLI login. The app does not bundle AI credentials or logins.
- Sensorhost with LibreHardwareMonitorLib; the optional privileged service reads actual hardware. PawnIO is an optional signed driver.
- FFmpeg-backed video backgrounds, static live-data design preview; physical video motion and USB behavior remain to be validated.

## Package the current installed build (no Rust rebuild)
Install Inno Setup 6/7 (https://jrsoftware.org/inno-setup/downloads). In ordinary CMD at the repository root:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\BUILD_SETUP.ps1
```

The script copies runtime files from `%LOCALAPPDATA%\Programs\DuyHaiAIMonitor`, checks the expected UI/theme file hashes, verifies MP4 composition through both CLI and windowed EXEs, and builds `%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe` with a SHA-256 sidecar. It does not install or terminate the running app. This path archives existing local binaries, and does not prove that every binary was compiled from this exact source.

For a private installer including the local HUY BAO theme, append `-IncludePersonalTheme`. It selects exactly one local theme named HUY BAO and its files, never the global configuration or AI credentials. Review rights and content before sharing. Do not use the private installer as a public release without reviewing its assets.

## Build a release from this source
Prerequisites: Windows x64, Rust MSVC (use the `rust-version` in `rust/Cargo.toml`), Visual Studio C++ build tools/CMake, Python 3.10+, .NET SDK 8+ including .NET Framework targeting dependencies, Inno Setup 6/7, internet for pinned dependencies and Cargo/NuGet. NASM is optional. Run from ordinary CMD, after exiting the installed app:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\BUILD_FROM_SOURCE.ps1
```

This builds Rust, the native DLLs, and the C# sensorhost; downloads pinned FFmpeg/LHM/PawnIO dependencies and builds the installer. Windows execution of this new combined script has not yet been verified. Review logs and run clean-install tests before distributing. The previous individual build stages were tested by the user on Windows; no claim of a new successful Windows build is made here.

Setup installs for the current Windows user in the existing compatible app directory. It keeps existing `%APPDATA%\DuyHaiAIMonitor` settings/themes and registers optional autostart at sign-in. On a fresh installation, default motion is full at 5 FPS, and sensor source is service. Setup offers sensor service and optional PawnIO installation; it asks for administrator permission only for system components. It reuses an existing compatible service. On uninstall the shared sensor service/PawnIO are intentionally retained; remove separately only after confirming no other app relies on them. App executables are not code-signed by this project. Windows 10/11 x64, WebView2 Runtime and .NET Framework 4.7.2+ (see sensorhost project) required on target; AI CLIs must be installed and logged in separately if desired.

## Repository layout
- `rust/`: main app, renderer, sensors, display drivers and AI integrations.
- `data/`: editor UI, built-in themes, fonts and resources.
- `sensorhost/`: C# hardware sensor service.
- `packaging/dh1703/`: Windows packaging scripts, installer configuration, final source/runtime manifest and default settings.
- `packaging/`, `src/`, `engine/`, `tests/`, `docs/`: retained upstream build tools, legacy components, tests and documentation.
- `docs/upstream/workflows/`: original GitHub workflows archived outside `.github/workflows`; no upstream release or Pages jobs are activated by uploading this repo.

## Provenance and licensing
Base commit `426db4f00877979ea2b6d8e1006ac276e45f093e` from https://github.com/syntensa/libre-panel. The verified source archive was overlaid using Build V2, DH 17.03 Update, Sensor Update, Video Update, and Video Fix manifests. All 71 final manifest records were verified. The existing upstream copyright notices and licenses remain intact. See `LICENSE`, `NOTICE.md`, `README.upstream.md` and dependency source/license files. Do not remove attribution or represent the derivative as the upstream project. GPL-3.0-or-later requirements apply when distributing corresponding executable and source; third-party components have their own terms. Preserve the exact corresponding source and build scripts alongside public releases. Check the rights of any personal image/video assets before publishing. This snapshot excludes local configuration, account tokens, logs and private HUY BAO changes.
