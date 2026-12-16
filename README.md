<div align="center">
  <img src="packaging/icons/libre-panel-512.png" width="104" alt="DH 17.03 app icon">
  <h1>DH 17.03</h1>
  <p><strong>Hardware & AI Monitor · Windows x64</strong></p>
  <p>CPU / GPU telemetry · AI subscription quotas · Custom USB display themes</p>
  <p><a href="README.vi.md">Tiếng Việt</a> · <a href="docs/guides/USER_GUIDE.md">User Guide</a> · <a href="docs/guides/BUILD_GUIDE.md">Build &amp; Verify</a> · <a href="docs/project/CHANGELOG.md">Changes</a></p>
</div>

> **Development snapshot · 0.1.0.** See [Build &amp; Verification](docs/guides/BUILD_GUIDE.md) for current build and validation status.

## Overview

DH 17.03 is a personal desktop and USB-panel monitor, adapted from the open-source Libre Panel project. Its primary target is the MAJESTY AIO 9.16-inch display (1920 × 462). It combines local hardware readings, editable themes and subscription-usage information from locally authenticated AI CLIs in one application. AI credentials remain managed by the respective CLIs; no AI subscription or login is included.

![DH 17.03 system overview (illustration, not measured data)](docs/architecture/overview.svg)

## What it provides

| Area | Capabilities and scope |
| --- | --- |
| Hardware | CPU/GPU load, temperature, frequency and power where supported; fan readings and other sensors via the optional LibreHardwareMonitorLib service |
| AI accounts | Up to four Codex and four Claude profiles; one current Antigravity CLI session. Separate identity checks and quota state per supported profile |
| Quota | Five-hour and weekly windows when reported by the provider; reset time and unavailable/stale states. Antigravity group quotas are not independent Codex/Claude quotas |
| Display | MAJESTY native 1920 × 462 theme, original 1920 × 480 theme, Multi Accounts theme; brightness, rotation (0°/90°/180°/270°), theme editor and tray operation |
| Media | Image backgrounds and FFmpeg-backed MP4/WebM/MOV/M4V/MKV backgrounds. Design renders a still preview; continuous motion on physical hardware is not yet accepted |
| Windows | Per-user installation, optional autostart at sign-in, separate privileged sensor service and optional PawnIO driver |

## Quick start

1. Obtain a trusted `DH_17.03_Setup.exe` and verify its SHA-256. No prebuilt installer is bundled in this repository. If none is available, use [BUILD_GUIDE.md](docs/guides/BUILD_GUIDE.md).
2. Install under your Windows user account; choose the sensor service and autostart if wanted. Approve elevation only for the system component. Do not run the main app or AI CLIs as Administrator.
3. Attach your MAJESTY USB display and close competing display software. In **Start**, choose a theme and set its rotation and brightness.
4. In **Settings → Sensors → Advanced**, choose **Sensor service** and verify the CPU sensor status. For AI monitoring, install and sign in to the official CLIs separately, then use **Settings → Game mode and more → AI activity**.
5. For multiple accounts, video backgrounds, or troubleshooting, follow [USER_GUIDE.md](docs/guides/USER_GUIDE.md).

## Requirements

- Windows 10/11 x64 (Windows 10 requires an appropriate WebView2 Runtime); .NET Framework 4.7.2+ for sensorhost. The operating system must be supported by its vendor for secure use.
- A supported USB panel; MAJESTY 9.16 is this derivative's target. Other upstream models are inherited, not certified here.
- Optional: Codex CLI (0.174.0 was used on the development PC), Claude Code ≥ 2.1.293 and Antigravity CLI ≥ 1.5.28. A provider must support the required CLI commands and account entitlement. No API-key profile quota support is promised.
- Optional system components: sensor service and signed PawnIO driver. Drivers and readings depend on hardware, permissions and compatibility.

## Build and package

From the repository root on Windows, with Rust MSVC ≥ 1.87, C++ build tools, CMake, Python 3.10+, .NET SDK 8+, Inno Setup 6/7 with `ISCC.exe`, and internet access for dependencies:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\scripts\BUILD_FROM_SOURCE.ps1
```

To package the currently installed, matching DH 17.03 binary instead of rebuilding:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\scripts\BUILD_SETUP.ps1
```

To quickly rebuild Rust Release and sync `data/` + `scripts/` directly into `%LOCALAPPDATA%\Programs\DuyHaiAIMonitor`:

```cmd
UPDATE_DH1703.cmd
```

These installer scripts target `%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe`. Follow [BUILD_GUIDE.md](docs/guides/BUILD_GUIDE.md) before publishing.

## Documentation

| Document | Purpose |
| --- | --- |
| [README.vi.md](README.vi.md) | Vietnamese overview |
| [docs/guides/USER_GUIDE.md](docs/guides/USER_GUIDE.md) | Installation, themes, sensors, multi-account AI & troubleshooting |
| [docs/guides/BUILD_GUIDE.md](docs/guides/BUILD_GUIDE.md) | Toolchain, quick update, installer creation & verification |
| [docs/architecture/ARCHITECTURE.md](docs/architecture/ARCHITECTURE.md) | Runtime and source boundaries |
| [docs/project/CHANGELOG.md](docs/project/CHANGELOG.md) | Development history |
| [docs/project/SECURITY.md](docs/project/SECURITY.md) | Privacy and security policy |
| [docs/project/PROVENANCE.md](docs/project/PROVENANCE.md) | Upstream origin and license/asset review |

## Source layout

```text
rust/
  app/                 CLI, desktop runtime, local editor server, settings
  desktop/             Desktop window and tray process
  services/src/
    ai/                Codex, Claude, Antigravity slots, Chrome login & overflow
    hardware/          Cooling, devices, fancontrol, lightring, power
    system/            Autopilot, game mode, memory store, notices, timer
  render/, theme/      Theme parser, compositor, widgets, native rendering
data/                  Editor UI, themes, fonts, locales, assets
sensorhost/            C# hardware sensor service (LibreHardwareMonitorLib)
packaging/dh1703/
  scripts/             Build, native DLLs, setup & slot provisioning scripts
  installer/           Inno Setup script, default config & license bundle
  manifests/           Pinned SHA-256 source and runtime manifests
tools/dh1703_accounts/ Multi-account relay CLI & unified DH_ACCOUNTS.cmd
docs/                  architecture/, guides/, project/
```

## License and credits

GPL-3.0-or-later. DH 17.03 derives from [Libre Panel](https://github.com/syntensa/libre-panel), pinned to commit `426db4f00877979ea2b6d8e1006ac276e45f093e`. See [LICENSE](LICENSE), [NOTICE.md](NOTICE.md), [PROVENANCE.md](docs/project/PROVENANCE.md) and third-party notices. Names and identifiers retained internally are compatibility requirements, not separate user-facing products. This derivative is not endorsed by the upstream project, display vendors or AI providers. Review rights to media and dependency distribution requirements before a public release. No warranty; keep a private backup and test on your own hardware.
