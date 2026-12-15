# What came from SPUR II

SPUR II was a private dashboard for one TURZX 9.2" panel on one PC. Libre Panel
keeps what applies to everyone and leaves out what only made sense there.

## Taken over

| SPUR II | Libre Panel |
|---|---|
| USB transport, DES command packets, ZLP fix, echo check, resync | Libre Panel's engine, `engine/src/turzx.rs` and `transport.rs`, [protocol notes](protocol/turzx-usb.md) |
| 9.2" is 480×1920, landscape = ROTATE_270, PNG must be RGBA | model catalog, driver |
| Two-layer video path (cmd 110/121 + PNG overlay), encoder settings, flow control, the shutdown sequence, the restart of a hung decoder | Libre Panel's engine, `engine/src/video.rs` and `encoder.rs` (x264, or the graphics card's), `[video]`; `mode = "auto"` turns it on by itself on the 9.2" and the 12.3" once `local_clip` is set |
| What keeps a frame on time at 50 fps: the timer at 1 ms, the garbage collector kept off what lives as long as the app, the panel's threads above normal priority | the engine's sender, `engine/src/panel.rs` (Windows), active while a panel is driven; the Rust app has no garbage collector |
| Motion: values that glide, graphs drawn from a history of 25 points a second, threshold colours that fade, one engine across screen changes | `rust/render/src/motion.rs` (each theme's renderer has a `Motion` of its own, made with the theme when it comes on) |
| LibreHardwareMonitor as the sensor source; GPU power = board power (TBP) | `rust/sensors/src/lhm.rs` and `provider.rs` |
| LibreHardwareMonitor inside the app, not a second program with its web server; a CPU sensor that reads zero without rights shows "--" | Libre Panel's sensor service (`sensorhost/`, asked by `rust/sensors/src/service.rs`): since 0.9.5 a program of its own beside the app, not inside it; the Windows downloads carry the libraries, fetched from NuGet when they are built. The web server stays the way where the service is not installed |
| Match sensors by type *and* name (two readings called "CPU": a temperature and a fan) | LHM aliases group by sensor type |
| A stopped GPU fan (0 RPM) is a valid value | kept as a reading, not treated as missing |
| CPU and GPU load ten times a second (the GPU as Task Manager shows it) | `rust/sensors/src/load.rs`, the `load` source: read only while a theme shows it, on every frame in video mode |
| The volume, by Windows' own change events | `rust/sensors/src/audio.rs`, the `audio` source (`audio.volume`, `audio.muted`): Core Audio on Windows, `wpctl` or `pactl` on Linux; in the default list |
| What is playing, with its cover and the player's icon, by the system's events | `rust/sensors/src/media.rs` and `appicon.rs` (`media.*`, the pictures `media.cover` and `media.app_icon`) |
| The game's frame rate with its slowest frame and who holds it down | `rust/sensors/src/presentmon.rs` and `frames.rs` (`game.*`) |
| Open-Meteo weather, 15-minute interval, retry after 2 minutes | `rust/sensors/src/weather.rs`, location from config, **off by default** |
| Messages: how long one stays, the hold time of one without its own, hidden or kept while a transition plays, a switch while one plays, a screen that shows a kind itself, several at once (T1 to T6) | `rust/render/src/overlays.rs` and the toast and transition parts of the [plugin API](PLUGINS.md); the scenarios run against the toasts' layer in `tests/test_rust_toasts.py` |
| The band: a glowing edge ignites, the band rolls down, the volume changes it in place | `rust/render/src/band.rs`, `"toast": {"style": "band"}` |
| The tube (a line ignites and opens onto the new screen) and the entrance (the screen closes to a line, the game's logo lights up, "Game mode" types in) | `rust/render/src/transitions.rs`: the transitions `tube` and `entrance` |
| The look: light on rings and bars, fan rotors baked once in Blender, the grid, the lettering of the wordmark | `rust/render/src/lit.rs`, `panel_look.rs`, `fan.rs`, `facets.rs`: a widget's `finish`, the theme's `look` (the panel's light and the depth dust went in 0.8.0). The colours come from the theme. The weather symbols, lit bodies from Blender at first, are frosted glass after Meteocons' outlines since 0.8 (`rust/render/src/symbols.rs`, `weather_art.rs`) |
| Messages for the volume, a new track, a sensor past a limit and a restarted panel | the `notices` service, `rust/services/src/notices.rs` |
| Game mode: the game found from a list or Steam's library, its logo, the entrance, six seconds after the game ended | the `game` service, `rust/services/src/game.rs` (with `steam.rs` and `machine.rs`) |
| Autopilot switching between screens | the `autopilot` service, `rust/services/src/autopilot.rs` |
| Messages for drives, USB devices and controllers that come and go, a full drive and a hot SSD | the `devices` service (Windows), `rust/services/src/devices.rs` and `devices_windows.rs` |
| The memory of weeks and months (minutes, games, the cooling state) and the report after a game | the `memory` service, `rust/services/src/memory.rs`, `memory_store.rs` and `round_report.rs`, with the theme `round-report` |
| Fan curves checked against what the PC did; the curves and fan names of FanControl; recording the cooling state | the `cooling` service, `rust/services/src/cooling.rs` and `fancontrol.rs`, fed by the memory: FanControl's file is only read, device names come from the readings |
| Downloads of Steam and the browsers | the `downloads` service, `rust/services/src/downloads.rs` |
| Arctic base, teal signature `#13E5D7`, equal perceived brightness of the channel colors | the Arctic look in `rust/theme/src/design.rs` (Arena, Studio, the round report); SPUR II's own screens were built in up to 0.7.10 |
| Theme (look) separate from device settings; brightness belongs to the device | `theme.json` vs. `config.toml` |
| Live reload on save | the main loop reloads config and theme |
| Local web editor with live preview from the real renderer | `libre-panel editor` |

The services are written with the plugin API only, are off until
`[services] enabled` lists them, and `libre-panel plugins` shows them as "built in"
([configuration guide](CONFIGURATION.md#built-in-services)).

## Left out (personal or machine-specific)

| SPUR II feature | Why |
|---|---|
| Weather fixed to one home location | personal; now any location via config |
| Game statistics from online trackers and game APIs | personal use case, and a network service; Libre Panel keeps its own frame-rate statistics on this PC (the `memory` service) |
| HWiNFO shared memory / bundled HWiNFO engine | 12-hour limit in the free version, proprietary engine |
| Tools that decrypt or patch the vendor application | not needed (protocol is public) and not something to redistribute |
| Hard-coded paths, device serial number, PC model names | personal data |

## Still to port

- Nothing: the rolling clock digits (roadmap 0.2) are ported, `rust/render/src/roll.rs`.
