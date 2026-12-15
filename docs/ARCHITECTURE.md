# Architecture

```
 sensors ─┐                                   ┌─ devices (drivers)
 Linux    │   Snapshot    ┌──────────┐ frame  │  virtual (PNG)
 LHM      ├──────────────▶│ Renderer │───────▶│  TURZX USB → the engine (H.264, JPEG)
 weather  │  readings +   └──────────┘        │  Hongtai, MAJESTY, … serial
 plugins ─┘  history           ▲              │  other makers' USB screens (NZXT, udisp, …)
                               │ theme.json   └─ a plugin's driver (plugin host)
                        ┌──────┴──────┐
                        │ theme model │◀── the app (local web app, same renderer)
                        └─────────────┘◀── the website's live panel (rust/web, same renderer)
```

Libre Panel is a program in Rust ([RUST.md](RUST.md) says how it came from the Python app and
what each part replaced), the engine that drives the TURZX USB panels, the sensor service on
Windows, and the plugin host, in which Python plugins run.

| Part | Responsibility |
|---|---|
| `rust/config` | `config.toml`: every setting, its default and its errors; where the settings are (a portable copy keeps them beside the program). No defaults that point at a person or place. |
| `rust/theme` | Theme format, validation, safe asset paths, saving; adapting a theme to another panel; which theme a panel shows when `config.toml` names none (Lumen on a bar and on a round panel it has a version for, Libre Default elsewhere); the modules and cards laid out. |
| `rust/render` | The renderer and every widget, effect, motion and transition; the same code serves the panel and the app's pictures. Safe format strings. What moves (gliding values, fading colours, graph histories) is kept from frame to frame and theme to theme. |
| `rust/pixels`, `rust/decode`, `rust/text` | Pillow's operations, picture files and letters as Pillow has them, to the bit: the themes look as they did. |
| `rust/sensors` | The sensor sources, merged by priority, with history for graphs: on Linux the kernel's files without root (hwmon, the graphics cards, NVML, RAPL), on Windows LibreHardwareMonitor through the sensor service, and the others (load, audio, what is playing, PresentMon, MangoHud, the sky, the weather from Open-Meteo or OpenWeatherMap, off by default, …). |
| `rust/services` | Libre Panel's own services, off until `config.toml` lists them (`rust/app`'s `services` names them): notices, game mode, autopilot, devices, memory (a SQLite file on this PC), cooling (FanControl's curves, read only), downloads, timer, power, AI activity (`agents`), the light ring of Lian Li's 8.8" (`lightring`), Waveshare's USB monitors (`waveshare`). |
| `rust/devices` | The panel catalog (`table.rs`), the drivers (TURZX through the engine, the Hongtai family and the MAJESTY, the serial panels, Lian Li, Thermalright, Thermaltake, NZXT, JONSBO, AIGO, Valkyrie, BeadaPanel, MS9132, Waveshare, udisp, virtual: a PNG file), the parts of a frame that changed (`changes`), USB and serial discovery, and `rights` (the crate `rust/rights`, which `rust/text` and `rust/decode` ask too): what a run with the highest rights holds back, what the environment may say then, and where the libraries are loaded from. |
| `rust/app` | The program `libre-panel`: the command line; the main loop (`mainloop`: sample → render → diff → send, a panel's own default theme, its state); the app's server (127.0.0.1 only, and only for requests with the run's secret token: `access`) and its API; the background app, the tray, autostart, one instance at a time; the *Player* and the *Screen* (`mirror`, `capture`, `extend`, `wayland`); `meter` (how the loop is doing); the Linux setup (`linux_setup`); the plugin host's client (`plugins`). |
| `rust/desktop` | The app's window and the tray icon, programs of their own: `libre-panel-window` (WebView2, WebKitGTK) and `libre-panel-tray`. |
| `rust/i18n`, `rust/py`, `rust/net`, `rust/check` | The app's languages; Python's rules that the files and messages depend on (values, repr, JSON, TOML, zones); a file from the web; `lp-check`, the comparison program of the tests: it runs the crates' operations one JSON line at a time (`tests/rust_check.py`, `tools/lp_check.py`). |
| `rust/web` | `lp-web`, the website's live panel: the crates that draw a panel's frames, built as WebAssembly, in a Cargo workspace of its own that the app's build never sees; `tools/web_panel.py` makes `site/live` of it ([WEBSITE.md](WEBSITE.md)). |
| `engine/` | Libre Panel's engine for the TURZX USB panels (the program `libre-panel-engine`, a crate outside the `rust/` workspace): compositing, YUV, H.264, USB. |
| `sensorhost/` | The sensor service on Windows (C#): LibreHardwareMonitor with the rights its sensors need. |
| `data/` | The app's pages (`editor`, `pages`: ES modules, no build step; the app's own with Preact and htm), the themes, fonts, translations (`locale/<lang>.json`) and `assets` (the udev rules, the earth's maps, NOTICE.md's copy). |
| `src/libre_panel` | The plugin host and the plugin API (Python): plugins run there, in a process of their own ([Plugins](PLUGINS.md)). The tests also ask some of its modules (`config`, `cards`, `devices/models`) what the Rust crates must match. |
| `tests/` | pytest. The `test_rust_*.py` files run the crates through `lp-check`: those marked `snapshot` against the app's answers as last recorded in `tests/golden` (first the Python app's, since its removal the Rust app's; `golden.py`; `given/` what the cases were made of, `linux/` and `win32/` the answers by system), others against Pillow and Python's own library. A snapshot test passes while the app answers the same; a change meant to be seen is accepted by recording anew: `LP_GOLDEN=record` here, CI's run by hand with "answers" for both systems (`golden.py take`). |
| `tools/` | Programs for the project, not the app: `check_pages.py` (the README's, the website's and the release notes' links and pictures), `web_panel.py`, `readme_images.py` and `readme_media.py` (the pictures and clips), `design.py`, `themes_v2.py`, `community_theme.py`, `soak.py` and others. |
| `site/` | The website on GitHub Pages, English and German (`de/`), with `live/`, the live panel ([WEBSITE.md](WEBSITE.md)). |
| `community/themes` | The community's themes: `index.json` and each theme's zip and picture, which the app lists and installs ([Community themes](THEMES.md#community-themes)). |
| `packaging/` | The downloads: the Windows setup (`windows/`), the AppImage (`linux/`), the plugin host's build (`pyinstaller/`), the programs they carry and their licences ([RELEASING.md](RELEASING.md)). |
| `.github/workflows` | CI (`ci.yml`), the website (`pages.yml`), the release (`release.yml`), the check of a shared theme (`community-theme.yml`). |

## For someone new

### How a frame comes about

The panel's loop is `rust/app/src/mainloop.rs`. For every frame:

1. **Sensors.** Each source is a module of `rust/sensors/src`. Which ones run is
   `sensors.providers` in `config.toml`; `Hub::of` in `rust/app/src/sensors.rs` makes them
   (one arm per source's name).
2. **Snapshot.** `Hub::snapshot` (same file) reads every source once, merges the readings by
   the sources' order (a source's `overrides` win) and adds the numbers to their histories for
   the graphs: a `Snapshot` (`rust/render/src/snapshot.rs`).
3. **Theme.** The loop finds the theme's version for the panel (`theme_for`, `find_theme` in
   `rust/theme/src/versions.rs`), reads it (`load_theme`, `rust/theme/src/model.rs`) and dresses
   it in the person's accent, light colours and card opacity (`versions.rs` again).
4. **Renderer.** `Renderer::new` (`rust/render/src/renderer.rs`) lays the theme's modules out
   as plain widgets (`expand`, `rust/theme/src/modules/mod.rs`); `render_shared` draws the
   frame of the snapshot, each widget in `Renderer::draw`, one arm per widget type.
5. **What changed.** The renderer says which areas changed (`changed`); `show_changed` in
   `rust/app/src/display.rs` passes them to a TURZX panel; for the drivers behind `Driver` that
   do not stream, it works out the boxes that differ from the last frame sent
   (`rust/devices/src/changes.rs`) and sends only those.
6. **Driver or engine.** `rust/app/src/display.rs` sends the frame where it goes: a PNG file
   (`rust/devices/src/png.rs`), the Hongtai family (`hongtai.rs`), another driver behind the
   `Driver` trait (`rust/devices/src/driver.rs`, opened by its protocol in `other`), a plugin's
   driver (`PluginDisplay`, `rust/app/src/plugins.rs`), or a TURZX panel: `turzx.rs` and
   `engine.rs` hand it to the program `libre-panel-engine panel` (`engine/src/panel.rs`).

### Where to start

- **A new panel model.** The catalog is `rust/devices/src/table.rs` (`MODELS`, `PROTOCOLS`)
  and, the same, `src/libre_panel/devices/models.py`: `tests/test_rust_theme.py` compares
  every model of the two. A new protocol is a module of `rust/devices/src` that implements
  `Driver`, opened in `other` in `rust/app/src/display.rs`. Tests:
  `tests/test_rust_usb_drivers.py` or `tests/test_rust_serial_drivers.py`, and
  `tests/test_models.py`. Read [HARDWARE.md](HARDWARE.md) first; a driver as a plugin:
  [PLUGINS.md](PLUGINS.md#display-drivers).
- **A new widget or module for themes.** A widget type is an arm of `Renderer::draw` and
  usually a file of `rust/render/src`; its fields are in `rust/theme/src/tables.rs`, which
  `tests/test_rust_theme.py` holds to `tests/golden/given/theme_tables.json`. A module is in
  `kind_of` in `rust/theme/src/modules/mod.rs` and its group's file there. Tests:
  `tests/test_rust_render.py`, `tests/test_rust_modules.py`, `tests/test_rust_theme.py`.
  Read [THEMES.md](THEMES.md#widgets) and [THEMES.md](THEMES.md#modules); a widget type as a
  plugin: [PLUGINS.md](PLUGINS.md#widget-types).
- **A text in the app's pages.** The pages are `data/editor/app` (the app) and
  `data/pages/web` (the console); a text is written in English as `t("…")`
  (`data/editor/app/core/i18n.js`) and is its own key. Its nine translations go into
  `messages` of each `data/locale/<lang>.json`. Tests: `tests/test_i18n.py` (German, held to
  the texts the code uses, which `tests/i18n_keys.py` collects) and `tests/test_locales.py`
  (the other eight); what a person sees: `tests/test_app_ux_*.py` (Playwright).
- **A new sensor source.** A module of `rust/sensors/src`, made in `Hub::of` in
  `rust/app/src/sensors.rs` and named in `PROVIDERS` in `rust/app/src/settings.rs` (what
  Settings offers). Tests: `tests/test_rust_app.py` (for example
  `test_home_assistant_and_json_sources_are_asked_and_read`) and the module's own Rust tests.
  Read [CONFIGURATION.md](CONFIGURATION.md); a source as a plugin: [Plugins](#plugins) below.

How the Rust crates came from the Python app and were held to it: [RUST.md](RUST.md). Releases and the
website's build: [RELEASING.md](RELEASING.md), [WEBSITE.md](WEBSITE.md).

## Design rules

- **Nothing personal in code.** Location, sensor names, fan labels and
  thresholds are config or theme data.
- **Drivers only move pixels.** A driver never knows about themes or sensors,
  so a new panel family is one class.
- **Themes are untrusted input.** No code, no paths outside the theme folder,
  locked-down format strings, size limits in the editor server.
- **The editor's server answers only the person who started Libre Panel.** It listens
  on 127.0.0.1, which the programs of every user of the PC and any website can reach.
  Each run makes a secret token that every request but the app's own files must carry
  (`rust/app`'s `access`, [the console API](#the-console-api)). Run with the highest rights, it
  also leaves the settings that name a program or a file to `config.toml`: a request does not
  change them.
- **With the highest rights, nothing that others can change is loaded or started**
  (`rights`). On Windows every program the same user runs may write to the user's profile,
  where `config.toml` and the plugin folders lie. So while Libre Panel runs as administrator
  (or as root), it loads no plugin folders from there and starts ffmpeg, PresentMon and the
  AI agents' programs only from folders that only administrators may change: in Program
  Files and Windows where no one else may change them or a folder above them (their owner
  and DACL), and its own folder (as root: folders that belong to root all the way up). A
  `video.ffmpeg` elsewhere is passed over for one that is safe, and Settings → Overview says
  what was held back. It starts the path it checked, loads its libraries and writes the
  panel's picture file only there too, believes the tests' and developers' variables only
  where no program without the rights can have set them, and follows no junction in the
  profile that a program without the rights made (`rust/rights`).
- **A broken part never blanks the panel.** A failing sensor or widget is
  logged and skipped.
- **Optional features are plugins.** Anything that serves one setup (special
  fan analysis, game statistics, media players) belongs in a separate package
  registered under the `libre_panel.services`, `libre_panel.sensors` or
  `libre_panel.devices` entry points ([Plugins](PLUGINS.md)).

## Plugins

```toml
# pyproject.toml of a plugin package
[project.entry-points."libre_panel.sensors"]
myfans = "my_plugin:FanProvider"
```

```python
from libre_panel.sensors import Reading, SensorProvider


class FanProvider(SensorProvider):
    name = "myfans"
    api = 1  # the plugin API it is written for (docs/PLUGINS.md)

    def read(self):
        return {"fan.front": Reading("fan.front", 1200.0, "RPM", "Front fan")}
```

Users enable it with `providers = ["myfans", "psutil"]`. A plugin folder can
bring sensor sources too (`[entry-points."libre_panel.sensors"]` in its
`plugin.toml`). A source whose `read` is cheap and whose values must follow
at once (a volume) sets `every_frame = True`: it is then also read on every
frame between the `refresh_ms` snapshots (graphs keep one value per
snapshot). `every_frame = "video"` does so only in video mode, where every
frame reaches the panel anyway (the `load` source).

Where two sources have a reading for a key, the one earlier in the list wins.
A source whose reading must win over those before it (the user said so, or it
is surely right) names the keys in `overrides = ("cpu.name",)`: the built-in
`hardware` source does so for `cpu.name`, `gpu.name` and `mem.name`, which come
from the computer itself or from `[hardware]` in `config.toml`. A source that
reads settings outside its own `[sensors.<name>]` table gets the loaded
`Config` in `follow_config(config)`, once when it is made and again whenever
`config.toml` changes while the panel runs.

## The console API

The editor's own pages (`pages`) answer under `/api/plugins/<page>/` with JSON, one route
for each thing a screen shows or does, so a screen of any design can use them. They are
plain editor-page routes ([Plugins](PLUGINS.md#editor-pages)): the same server, the same
rules.

- **Every request carries the run's access token** in the header `X-Libre-Panel: <token>`,
  `GET` as much as `POST`. The token is new at every start of the server (256 random bits).
  The window, the tray and `libre-panel editor` give it to the page in the address, after a
  `#` (`/#token=…`), which a browser does not send; `libre-panel quit` and a window that
  starts later read it from `private/editor.json` in the settings folder, which only the
  user can open. A request without it or with another is answered **403**, whatever the
  route, a route that does not exist included; only the app's own files (`/`, `/app/…`,
  `/static/…` and the files of plugins' pages under `/plugins/…`) come without it, and the
  notices of other programs, which bring a key of their own instead (`/api/notify`,
  `/api/ai/hook`, `/api/ai/status`). An `<img>` or a link to a file cannot send a header, so
  the routes of pictures and of files to keep also take it as `?token=<token>`: a theme's
  preview and files (`/api/themes/<id>/preview`, `/api/themes/<id>/assets/<file>`), the
  community's previews and looks (`/api/community/themes/<id>/preview`,
  `/api/community/themes/<id>/look`), the drawings of Settings (`/api/fan-look`,
  `/api/symbols-look`), the picture of all panels (`/api/panels/photo`), the Player's
  pictures (`/api/player/picture`), the picture across the panels (`/api/across/picture`),
  the start screen's picture and file (`/api/start-screen/picture`,
  `/api/start-screen/file`), the backup and the log to keep (`/api/backup/file`,
  `/api/logs/file`) and the `GET` routes of a plugin's page; no other route does (the routes
  made with `picture` in `rust/app/src/server.rs`).
- **Reading** is `GET`. **Writing** is `POST`, with a JSON object as the body (`{}` when there
  is nothing to say). Two `GET` routes write all the same: `/api/notify-key` makes the notify
  key where there is none yet, and `/api/notify` shows another program's notice on the panel
  (a Stream Deck's button can only ask for an address). The server answers only to the host name it listens on
  (`127.0.0.1:<port>`, `localhost:<port>`), and a browser's request only from a page of the
  app itself (`Origin`).
- An answer is an object with named keys. An error is `{"error": "<text in the user's
  language>"}` with the status **400** (the request is wrong; nothing was written),
  **403** (the access token is missing or wrong), **404** (not there: no picture yet, an
  unknown service, no services in this editor) or **409** (config.toml cannot be read or
  written).
- `background` is true when the running app (the tray, `libre-panel start`) serves the
  editor. In a plain `libre-panel editor` there is no panel, no sources and no running
  service: `panel` is `null`, `sources` is empty, a service's `state` is `unknown`. The
  theme per mode, the switches in config.toml and the log work all the same.
- What a screen changes goes into config.toml, so it is kept, and the running app
  follows within a second or two (services too, also while the panel is paused).
- Polling: `panel` once a second (the numbers are made once a second), `services` and
  `sources` every two, `log` while it is open. Ask for the next `live` picture when the
  last one has come (the panel draws `target_fps` at most). Answers are sent with
  `Cache-Control: no-store`; no cache-buster is needed.

`/api/plugins/control/`:

| Route | Asks | Answers |
|---|---|---|
| `GET control/panel` | | `{background, panel}`; `panel` is `{state, detail, hint, target, theme, default_theme, missing_theme, notice, frames, mode, stats}`. `state` is `starting`, `showing`, `waiting`, `paused`, `error` or `stopped`; `hint` is `""` or one sentence in the user's language about readings that show "--" and what to do (Windows: the CPU's temperature and power need administrator rights and the PawnIO driver, LibreHardwareMonitor did not start, its web server is not running); `mode` is `null` or `"game"`; `theme` is the one on show (a service such as the autopilot may choose it); `default_theme` is the one a `config.toml` without a `theme` shows on this panel (Lumen on a bar, Libre Default elsewhere; `""` until the panel loop has worked it out); `missing_theme` is a theme `config.toml` names that is not installed (`""` when there is none), shown as `default_theme` instead, and `notice` says so in one sentence in the user's language. `stats` is `{}` while the panel does not run, else `fps`, `target_fps`, `streaming`, `render_ms`, `render_peak_ms` (milliseconds to draw a frame), `kbps` (KB sent per second), `blocks_per_s`, `max_depth`, `waits`, `drops` (the video link), `usb_errors`, `panel_restarts`, `ffmpeg_restarts` (always 0: Libre Panel's engine makes the video; kept for the pages that read it), `uptime_s`; `null` is "nothing counts this". `more` lists the panels beside this one (`[[panels]]`) while it runs: `{index, state, detail, target, theme, fps}` each, `index` its place in `[[panels]]` |
| `GET control/live` | `w` (160 to 1920, default 960), `format` (`jpeg`, the default, or `png`), `panel` (1, the default, to 4: which one, as *Which is which?* numbers them) | the picture on the panel now (after transitions and messages, the right way up) as that file; 404 before the first frame and while the panel is paused |
| `GET control/sources` | | `{background, sources}`: each `{name, readings, status, details, hint, problem}`: the readings taken from it in the last snapshot, what it says about itself (`status`, or `null`), the same in words (`details`: `[label, value]` pairs), a hint when readings are missing (`hint`, or `null`: the `hint` of `panel`, on the LibreHardwareMonitor row) and whether it needs attention. LibreHardwareMonitor's `status` is `{mode, elevated, ring0, pawnio, error, service, version}`: `"service"` (the sensor service) or `"webserver"`; whether it runs with administrator rights (the service always does); whether the CPU's sensors give real values; the version of the PawnIO driver (`null`: none installed, `""`: unknown); why it could not start or does not answer; why the installed sensor service is not what is read now (`""` when it is, or there is none); the version the sensor service said (`""`: none has, as in the other modes) |
| `GET control/services` | | `{background, services, config_problem}`: each service `{name, state, detail, enabled, installed, restartable, summary}`. `enabled` is what config.toml says, `state` what runs: `running`, `stopped`, `failed` (`detail` says why), `not-installed`, `off`, `pending` (config.toml says one thing and the app has not followed yet) or `unknown` (this editor runs no services). `restartable` is true for `running`, `stopped` and `failed`; `summary` is what a running service says it is doing (`Service.summary()`, e.g. the display the Waveshare service found), else null |
| `GET control/probes` | | `{probes}`: the kinds of test message, each `{kind, label}` |
| `GET control/themes` | | `{available, normal, game, shown, mode, config_problem}`: the installed themes, the theme for the normal mode (config.toml's, else the panel's own default) and in config.toml for the game mode (`""`: the normal one's), the one on show and the mode now |
| `GET control/log` | `lines` (1 to 1000, default 60) | `{lines, path, exists}`: the end of the log the tray app writes |
| `GET control/status` | | the parts above in one answer, for a page that polls once: `{background, panel, config_problem, services, sources, probes, themes, log}` (`log` is `{path, exists}`) |
| `POST control/probe` | `{kind}` | `{kind, name, shown, reason, message}`: a message of that kind goes to the panel the way a service's does, and the answer says whether it will show. `reason` is `""`, `"theme"` (the theme switches that kind off), `"screen"` (the screen shows the kind itself) or `"no-panel"`; `message` says it in words |
| `POST control/services/enable` | `{service, enabled}` | `{service, enabled, state, detail}`: writes `services.enabled`; the state is `pending` until the app has followed (a moment). Asking twice writes once; an unknown service cannot be switched on (404) |
| `POST control/services/restart` | `{service}` | `{service, state, detail}`: stops the service and starts it again (404 when it is not enabled or this editor runs no services) |
| `POST control/theme` | `{mode, theme}` | `{mode, theme}`: `mode` is `"normal"` or `"game"`; for `"game"` an empty `theme` means the normal one's |
| `POST control/shortcut` | `{action}` | `{action, done}`: does what that keyboard shortcut does, from a button of the app: `timer` (start or pause the timer), `timer_reset`, `mic_mute` (404 when this editor runs no services) |

`/api/plugins/autopilot/` (the rules are `[[services.autopilot.rules]]` in config.toml,
[Configuration](CONFIGURATION.md)):

| Route | Asks | Answers |
|---|---|---|
| `GET autopilot/settings` | | `{background, enabled, state, detail, status, options, rules, problems, themes, transitions}`: whether the service is switched on, its settings and its rules, what is wrong with each rule (`problems`, `""` when nothing), the installed themes and the transitions it may use |
| `POST autopilot/settings` | `{enabled, options, rules}`, each optional | the same as `GET`. Every rule is checked first; one that is wrong refuses everything (400, `"Rule <name>: ..."`). Changes reach the file in one write, and rules that did not change keep their comments |
| `GET autopilot/status` | | `{background, enabled, state, detail, status}`: `state` as for a service; `status` is what the service does now, `{rule, theme, since_s, candidate, resting, signals}` (`null` while it does not run) |

## The settings routes

The app's *Settings* talk to the editor's server (`rust/app`'s `settings`) through these
routes. The rules of the console API above hold: every request needs the access token in
the header `X-Libre-Panel`; an error is `{"error": "<text>"}` with **400** (the request is
wrong), **403** (Libre Panel runs with administrator rights, and the setting names a program
or a file, see `/api/settings`), **409** (config.toml cannot be read, or the change would
break it), **501** (a folder that cannot be opened here) or **502** (the place search cannot
be reached); nothing is written on an error.

The table and the paragraphs after it name the routes someone new to the code meets first,
not all of them. The whole list is `ROUTES` in `rust/app/src/server.rs`; the others are told
of in [RUST.md](RUST.md) (R9, the app), each where it was made, and a test
(`tests/test_rust_server.py`) holds every route to being named here or there.

| Route | Methods | What it is |
|---|---|---|
| `/api/settings` | GET, POST | `GET` gives `{config, catalog, restart}`: config.toml's values with the defaults filled in (`device`, `video`, `sensors.providers`, `sensors.librehardwaremonitor`, `refresh_ms`, `weather`, `services.enabled` and `services.options`, `language`); the `catalog` to choose from (the sources, the drivers, the services with the `options` each declares); and `restart`, the written settings that wait for the panel to start again (`sensors.*` and `weather.*`, which are made when it starts; a new start of the panel loop clears them). `POST {"set": {"device.brightness": 70, "refresh_ms": null}}` writes any number of settings in one go, each by its name in config.toml; `null` takes a setting out where that is a thing (`refresh_ms`, `weather.latitude`, `weather.longitude`, `weather.place`, any option of a service). Each setting has a rule (type, range, the choices; `psutil` alone is refused, since the app reads it as the usual list), and one that fails refuses them all. The answer is that of `GET`. **While Libre Panel runs with administrator rights (root on Linux) a setting that names a program, a library or a file is not changed** (403, "set it in config.toml"): `video.ffmpeg`, `device.output`, and an option of a service whose name says it is a path (`database`, `fancontrol`, `folder`, `steam_path` and the like); saying what it is already is no change. Anything else is written as before |
| `/api/panel` | GET | the panel on the bus, looked for without opening it (`found`), the one the settings go by (`model`: the chosen one, else the found one), `configured` (`"auto"` or a model), `running` (what the app says of the panel) and the video mode `{mode, fps, on, usb, streams, gaps, ffmpeg, ffmpeg_path, ffmpeg_error, ffmpeg_named_missing, range_unseen}`, where `gaps` are what it still needs: `clip`, or `model` (not proven on this panel); `ffmpeg` says whether ffmpeg is found for the videos, `ffmpeg_path` the one in use (else `null`) and `ffmpeg_error` why there is none; `ffmpeg_named_missing` is the same sentence where `video.ffmpeg` names a program that is not there, also while another is taken instead; `weather_theme` is the theme on the panel (else the normal one) when it shows the weather, else `null` (the app says so while the weather is off) |
| `/api/colour-check` | GET, POST | *Check the colours* (`colours.rs`). `GET ?panel=n` (1 the first) gives `{panel, app, video, in_use, range, full, show}`: whether the running app is there, whether panel `n` shows video, `in_use` `{encoder, running}` (what it runs, `"native"`: Libre Panel's engine, which converts the colours itself on the processor; or what it would start; `null` without the engine), `range` its `video_range` as set and `full` whether it gets full range, and `show`, the range's A/B `{running, panel, of, letter, value, left_s, seconds, switch_s, ended}`. `POST {"action": "range", "panel": n}` shows the test picture on that panel in limited (A) and full range (B) in turn, the running app only and on a panel that shows video (409 and the reason otherwise); `{"action": "stop"}` ends it; any other action is refused (400). The answer is that of `GET` |
| `/api/clip` | GET | whether *Start* is to ask for the name of the panel's standby clip: `{ask, name}`. `ask` is true while the video mode lacks nothing but that name on a panel it is proven on (the one named in `device.model`, else the one on the bus), `video.mode` is `auto`, `device.driver` is `auto` or `turzx`, and nobody has answered (`video.clip_asked`). `name` is the one the vendor app uses, which the question offers; asking writes nothing, the answer is a `POST /api/settings` of `video.local_clip` ("Use it") and `video.clip_asked`, which "Not now" writes alone |
| `/api/system` | GET, POST | starting with the system: `{kind, enabled, elevated, can_elevate, location, command, program, risky, held_back, language}`; `held_back` is `{plugins, programs}`, the plugin folders this run did not load and the settings whose program it does not start because it runs with the highest rights (`rights`; empty without them). `POST {"autostart": true}` or `{"elevated": true}` do what `libre-panel autostart enable` does; the highest rights only for an administrator (409 and the reason otherwise) |
| `/api/unlock` | GET, POST | the sensor service (Windows): `{platform, available, service, pawnio, frame_rates, presentmon, job, command}`: whether this download can set it up (`available`), the service as Windows has it (`null`: not installed, else `{state, disabled}`), the PawnIO driver's version (`null`: none), whether this account may record game frame rates (`"yes"`, `"sign-in"`: from the next sign-in, `"no"`), whether PresentMon, which reads them, is there (`presentmon`), how the last run went (`{action, running, code, cancelled, error}`, or `null`) and the command that does the same in a terminal. `POST {"action": "unlock"}` (or `"remove"`) runs `libre-panel system-setup` with Windows' question for administrator rights and answers at once; 409 where this is no Windows download. **On Linux** the same route carries the one-click setup of the system (`libre-panel system-setup --linux`, [Configuration](CONFIGURATION.md#linux-sensors-and-panel-access)): `GET` gives `{platform: "linux", available, offers, installed, granted, method, command, removal, job}`; `offers` are what the setup would bring this computer (`usb` the panel's permission, `fans` the mainboard's chip with the `modules` it tries, `drives`, `power` with `opt_in`), each with `needed` when something is missing now; `installed` the files it has put in and `granted` whether the energy counters are open; `method` is `pkexec` where the app can show polkit's dialog (else empty), `command` and `removal` what to type in a terminal; `job` has the words of Windows' run (`action`, `running`, `code`, `cancelled`, `error`) and `state` (idle, running, done, failed, cancelled: the dialog was closed, or unavailable: no polkit agent), `result` (the report of the setup, step by step) and `detail`. `POST {"action": "unlock", "rapl": true}` (`rapl` false closes the energy counters again, absent leaves them) or `{"action": "remove"}` starts a run: pkexec asks the person for the password and runs the setup as root in the background, which only ever recomputes what to do itself (nothing of the request goes to root but those two switches). Refused with **403** while Libre Panel itself runs as root, **409** where there is no way to ask for the rights (the answer has the command for a terminal) or a run is going on |
| `/api/location` | POST | `{"query": "name"}` gives up to six places `{name, latitude, longitude}` from Open-Meteo's place search, the coordinates kept to about a kilometre. It goes out to the internet only when the person asks, as do `/api/update` and `/api/update/install` (GitHub's releases) and the community's routes (the list on GitHub, below) |
| `/api/about` | GET | `{version, license, notice, links, doctor, folders}`; `notice` is NOTICE.md, of which the package keeps a copy in `assets/` (a test makes sure it is the same) |
| `/api/report` | GET | what a report of a panel says of this computer: `{text, product, form, platform}`; `text` is Libre Panel's version, the system, the panel found and the USB serial ports and USB panels plugged in, by their ids and the models they could be (what `libre-panel devices` lists, without serial numbers); `product` the panel found (empty: none), `form` the report form's address with both filled in. The bus is only looked at, nothing is sent to a panel |
| `/api/scenes` | GET, POST | the scenes: `{scenes: [{name, themes}], on}`, `themes` the first panel's first; POST `{action: "on" | "save" | "delete", name}` puts one on (`""`: none), keeps what the panels show as one (and puts it on), or takes one out, and answers the same |
| `/api/open` | POST | `{"folder": "config"}` (or `themes`, `logs`) shows that folder in the file manager |

Beside them, *More panels* takes the picture across the panels with `POST /api/across` (a
picture's file, its bytes: kept as `across/picture.jpg` in the settings folder without its
metadata, named in config.toml as `across`, answered with `{across, stamp}`) and shows it,
small, from `GET /api/across/picture` (with the token in the query too); `{"set": {"across":
null}}` takes it away. `GET /api/panels/photo` is one PNG of all panels that are on, where they
stand, each with what it shows now (404 while none shows a picture), for *Picture of all
panels* there. Status → History reads what the memory kept from `GET /api/history?span=day`
(`week`, `month`; each round with its `id`), and `POST /api/history/picture {"id": ...}` keeps
a round's report as the panel shows it, in such a picture of the panel, in the person's
Pictures folder (in `Libre Panel` there) and opens that folder: `{file, folder, opened}`
(404 for a round that is not kept or had no frame rates).

*Start → Themes* shares themes ([Sharing a theme](THEMES.md#sharing-a-theme)):
`GET /api/themes/<id>/export` is a theme as a `.zip` (`Content-Disposition: attachment`),
`POST /api/themes/import` takes one as the body (its bytes; `?name=` the file's name) and
answers `{id, name, files}`, the folder it now has among the person's themes (`rust/app`'s `share`
checks the file first; 413 above 20 MB, 400 with the reason in words). A theme named `import`
is still saved at `POST /api/themes/import`: its body is JSON, an import's a zip. The
community's themes ([Community themes](THEMES.md#community-themes)) come through the server,
never from the page: `GET /api/community/themes` is `{themes: [{id, name, author,
description, sizes}], offline}` from the list on GitHub (asked only then, kept an hour,
`rust/app`'s `community`), an entry installed among the person's themes with `installed`,
`"current"` or `"older"` (the themes folder's `.community.json` keeps the SHA-256 each came
with); `GET /api/community/themes/<id>/preview` is an entry's PNG, and `POST
/api/community/install` with `{"id": ...}` downloads its zip from beside the list, checks the
SHA-256 and imports it, answering as an import does. `POST /api/community/update` with
`{"id": ...}` does the same for an entry installed in an older version and puts it in place of
that copy, in its folder; 400 for one that is not installed.
