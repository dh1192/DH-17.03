# DH 17.03 — Architecture

[Home](../../README.md) · [Verification](VERIFICATION.md)

## Runtime boundaries

```mermaid
flowchart LR
  HW[CPU / GPU / sensors] --> S[Privileged C# sensorhost]
  S --> R[Local Rust runtime]
  C[Codex CLI profiles] --> A[AI quota services]
  L[Claude CLI profiles] --> A
  G[Current agy CLI session] --> A
  A --> R
  M[Theme assets / FFmpeg] --> R
  R --> E[Editor / Start preview]
  R --> D[Display driver]
  D --> P[MAJESTY USB panel]
```

The application is not an AI model runner. Its AI adapter requests provider-reported subscription usage using authenticated local CLI sessions. It separates the runtime, rendering and provider concerns; uses per-profile home directories and identity checks for supported Codex/Claude profiles, and does not merge Google quota into independent providers. Sequential polling and freshness rules are deliberate; no guarantee every provider exposes every metric. Unknown/stale values must remain unavailable. Design's live snapshot should not substitute demo readings.

## Components

| Path | Role |
| --- | --- |
| `rust/app/` | CLI, Windows entry point, runtime, local editor server, settings, preview and service wiring |
| `rust/desktop/` | Desktop window and tray process |
| `rust/services/` | AI adapters, profile state, hooks and quota polling |
| `rust/sensors/` | Sensor acquisition/aggregation |
| `sensorhost/` | C# host using LibreHardwareMonitorLib; separate system service |
| `rust/theme/`, `rust/render/`, `rust/decode/`, `rust/text/` | Theme parsing, composition, image/video decoding and native rendering |
| `rust/devices/` | Panel driver/protocol implementation; physical USB output |
| `rust/config/`, `rust/i18n/`, `rust/net/` | Configuration, translations and networking |
| `data/editor/app/` | Editor UI and settings, branding, account editor |
| `data/themes/` | Built-in themes including `ai-monitor-chanh-huy-bao`, `duyhai-majesty-1920x462`, `dh1703-multi-accounts` |
| `packaging/dh1703/` | Native build, dependency fetch, installer, manifests and verification |

The original Python engine/components, tools, legacy tests and site are retained for provenance and compatibility/reference. See upstream [Rust](../RUST.md), [architecture](../ARCHITECTURE.md) and [hardware](../HARDWARE.md) docs; verify differences for DH, rather than assuming every upstream feature or deployment instruction is supported.

## Render pipeline

Theme JSON defines display dimensions and background/widgets. FFmpeg supplies video frames when the runtime is configured to play motion; static images use native image decoding. The compositor overlays the current sensor/quota snapshot. Display rotation, brightness and transport adaptation occur in the panel path; preview need not mirror physical orientation. MAJESTY output uses its native 1920 × 462 geometry. USB bandwidth can limit motion. Design renders a still frame and the fixture preview gate checks composition; neither proves sustained hardware playback.

## Configuration and trust

User settings/themes live outside source. Compatibility names `DuyHaiAIMonitor`, `libre-panel.exe`, `LIBRE_PANEL_HOME`, `LIBRE_PANEL_DATA`, `LibrePanelSensors` remain functional. Do not mass rename. The privileged sensor service is installed in a protected path; main app/AI CLIs stay normal user. The local editor server and access token must stay local. No upstream auto-update or enabled original GitHub workflow in the DH release snapshot. See [Security](../../SECURITY.md).

## Build boundaries

Cargo build generates EXEs but not all Windows runtime dependencies. Native graphics DLLs, FFmpeg, C# sensorhost and dependencies are assembled before Inno Setup. The local-package path checks runtime data and frame composition; source-build path also validates source manifest and compiles. Neither is a guarantee of exact reproducibility without a full verified build and release record.
