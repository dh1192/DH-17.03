# Configuration

Everything specific to you or your machine lives in one file, `config.toml`.
Without it Libre Panel runs on defaults. Create a commented one with:

```bash
libre-panel config init
libre-panel config path     # where it is
libre-panel config language de   # the app's language ("auto": the system's)
```

| System | Location |
|---|---|
| Windows | `%APPDATA%\LibrePanel\config.toml` |
| Linux | `~/.config/libre-panel/config.toml` |

The portable zip keeps everything in the folder `data` beside `libre-panel.exe` instead, as
long as the file `portable.txt` lies there too: the whole folder can move to a USB stick or
another PC. Its first start takes over the settings of a Libre Panel installed for you, once;
delete `portable.txt` to use your own folder as the setup does. Set `LIBRE_PANEL_HOME` to use
any other folder. Changes to `config.toml` and to the active theme are picked up while
running. Choose a folder that only you can change, such as one in your profile: a Libre Panel
that starts with the highest rights uses the programs this folder's settings name, and the
plugins in it, only from a folder that only administrators may change
([Running in the background](BACKGROUND.md#windows-starting-with-the-highest-rights)).

## Every setting is in the app

Most of this file needs no text editor: *Settings* in the app (the button at the top
right, or the tray's *Settings*) changes its settings and writes each with the rest of the
file, comments included, left as it is. Still set in `config.toml` are the sources that
*Settings → Sensors* marks *Set up in config.toml* (calendars, Home Assistant, MQTT, the UPS)
and the finer options of `[sensors.linux]`, `[sensors.psutil]` and
`[sensors.librehardwaremonitor]`. A setting that would make the file invalid is refused with
the reason, and nothing is written.

| Section | What it changes in `config.toml` |
|---|---|
| Panel | `accent`, `card_opacity`, `light_colours`, `graph_steps`, `[device]` (`model`, `brightness`, `orientation`, `rotate`, `motion`, `dark_on_quit`, `dark_on_sleep`, `night`, `night_from`, `night_to`, `night_brightness`, `dark_when_away`, `away_brightness`, `at` (*More panels*: where it stands); under *Advanced* `driver`, `output`, `still` (TURZX USB panels), `port`; `jpeg_quality` (a udisp USB display's *Picture quality*); `jpeg` is written by the panel test) and `[video]` (`mode`, `fps` (also for a udisp USB display), `local_clip` while smooth motion lacks it; under *Advanced* `ffmpeg`, and `local_clip` once it is set) |
| Sensors | `[sensors] providers` (which sources, and their order; those not in use under *More sources*), the hardware's names, and under *Advanced* `refresh_ms` and `[sensors.librehardwaremonitor]` (`mode`, `url`) |
| Game mode and more | `[services] enabled` and the options of each `[services.<name>]` table: switches, numbers, texts and lists of texts or numbers. The rules of the autopilot have their own page (*Edit*, under the autopilot), the warnings of `notices` and the limits of `cooling` are still written here |
| Weather and place | `[weather]` (`enabled`, `latitude`, `longitude`, `place`, `units`, `update_minutes`) |
| Start and system | `language`, `check_updates`, `[hotkeys]`, and starting with the system (`libre-panel autostart`) |
| Start (the page) | `cards`, `card_order`, `card_transition`: *Cards on the panel*, under the panel while its theme has a card slot that leaves them to you (also in *Look*) |
| About | nothing: the version, the licence, the notices, how to report a panel, and the folders (with *Open folder*) |

The running Libre Panel follows a change at once, services included (one whose options
change starts again by itself). The exceptions are the sensor sources and the weather:
they are made when the panel starts, so the app says that a change takes effect after
a restart, and its *Restart the panel* button does that without quitting Libre Panel.

## Reference

```toml
# theme = "slate"              # built-in or user theme; without one the panel's own
                               # default shows (see "The theme on the panel")
language = "auto"              # "auto" (system language), "en", "de", "fr", "es", "it", "pl", "pt", "ru", "ja", "zh"
# refresh_ms = 1000            # override the theme's refresh interval
# check_updates = true        # look once a day for a newer version (not set: Start asks)
# allow_notify = false        # other programs may show a notice (see below)
# tray_icon = false           # its icon in the notification area (the tray), with its menu
fps = 10                       # 1-60; values glide between readings
# symbols = "vivid"            # the look of the weather symbols and the moon where a theme
                               # leaves it to you: "vivid" or "classic" (Settings → Weather
                               # and place → Weather symbols and moon; THEMES.md, "Weather
                               # symbols")
# transition = "fade"          # the older name of [transitions] default: every switch
                               # that has none of its own; where both are there, the
                               # table's default wins
# accent = "system"           # every theme in one accent colour: "system" (Windows'),
                               # "#E0457B" (your own); empty or left out: each theme's own
# card_opacity = 80            # 40-100 %: how much of the background the cards cover,
                               # less lets it show through them; 0 or left out: as each
                               # theme has them (Settings → Panel → Card opacity)
# light_colours = true         # every screen in light colours, for a white PC: each
                               # theme's own colours worked out for a light ground
                               # (Settings → Panel → Colours); false or left out: as made
# graph_steps = true           # graphs take a step at each reading, gliding a moment, and
                               # rest until the next one instead of scrolling on: a video
                               # panel on which nothing else moves rests too and gets fewer
                               # frames (Settings → Panel → Graphs); a graph with its own
                               # fine course (Arena's frame rate) scrolls on. False or left
                               # out: they scroll
# data_unit = "mb"             # a network's or a drive's rate and the graphics card's
                               # memory in MB alone, on every screen (Settings → Panel →
                               # Amounts of data); "auto" or left out: each in the unit that
                               # fits it (KB/s, MB/s, GB/s; GB). A theme's own format can ask
                               # for MB too: {value:mb} (THEMES.md, "Format strings")
# cards = ["playback", "ai", "forecast", "date"]
                               # the cards of the card slots that leave them to you
                               # (Lumen's, in each of its versions), in the order they are
                               # asked: the first that has something to show is on show
                               # (Start: Cards on the panel)
# card_order = "turns"         # "first" (the default): the first with something to show;
                               # "turns": each in turn for its time, "forecast for 10m"
                               # in cards (else 5 minutes), those with nothing passed over
# card_transition = "fade"     # from one card to the next: "light" (the default, a line of
                               # light), "fade", "slide", "rise", "wipe", "cut", "random"

# [transitions]                # how the panel goes from one screen to the next
# default = "fade"             # (see "Transitions"; Settings → Panel → Transitions)

# [shine]                      # the light that moves (Settings → Panel → Moving light),
# rings = true                 # each kind on or off (left out: on): a ring's end breathes
# graphs = true                # in its colour, a light runs along it now and then, past
# music = true                 # 80 % it glows wider; a graph's newest point beats with each
# downloads = true             # reading; while a track plays its cover glows in its own
# sun = true                   # colours, three bars dance after "Playing" and a light runs
                               # along its progress; a download's sheen, the faster the
                               # faster it loads; the sun (by night the moon) glows softly
                               # and a glint runs along the day gone. A theme may show fewer
                               # (its animation.shine); nothing of it on a calm panel

# [[panels]]                   # a panel beside this one (see "More panels at once")
# theme = "lumen"
# model = "turing-3.5"

# [sequence]                   # screens in turn (see "Screens in turn"), instead of one theme
# on = true
# [[sequence.steps]]
# theme = "almanac"
# minutes = 5                  # seconds, minutes and hours, together: at least 5 seconds

[device]
model = "auto"                 # or an id from `libre-panel models`
driver = "auto"                # panel if connected, else PNG; "turzx" or "virtual" to force
brightness = 60                # 0-100
rotate = 0                     # the picture turned clockwise: 180 upside down, for a
                               # panel mounted the other way round (also in the tray menu
                               # and the app), 90 or 270 a quarter turn (see A panel on
                               # end); Design's preview and the PNG file stay upright
orientation = ""               # "portrait": a bar that stands on end, see A panel on end
motion = "auto"                # calm on the older USB serial panels (a picture a second,
                               # no gliding, moving symbols or fades), full on the others;
                               # "full" or "calm" for every panel
still = "auto"                 # TURZX USB panels without the video mode: each picture as
                               # "png" or as "jpeg" (decoded by the panel's hardware:
                               # faster); "auto" is JPEG on the 5.2", which shows no PNG,
                               # and PNG on the others
video_range = "auto"           # TURZX USB panels in video mode: the range of the video's
                               # values, "limited" (16-235) or "full" (0-255); "auto" is
                               # full on the 9.2" and the 12.3", limited on the others
                               # (see Video)
jpeg = "4:4:4"                 # udisp USB displays that take JPEG (Waveshare's USB display
                               # image): its colours at every pixel, as the protocol's
                               # drivers send them, or "4:2:0", at every second pixel each
                               # way, for a decoder that shows only that; the panel test
                               # tries "4:2:0" where the test card stays black and writes it
jpeg_quality = 90              # ... and how much of each picture's detail its JPEG keeps,
                               # 50 to 100: 95 finer at about a third more bytes a picture,
                               # 100 the most at two to three times as many (Settings →
                               # Panel → Picture quality); lower only where the display
                               # says its JPEGs may have fewer bytes
dark_on_quit = false           # true: black and its light off when Libre Panel quits
                               # (Windows shutting down too; no black picture on a USB
                               # serial panel, which takes half a minute for one); lit again
                               # at the next start; Turing 3.5" and UsbPCMonitor turn their
                               # screen off too
dark_on_sleep = true           # dark while the computer sleeps (Windows; Linux with logind),
                               # lit when it wakes
night = false                  # true: a brightness of its own at night, from night_from to
night_from = "22:00"           # night_to (over midnight too); 0 is dark. brightness holds
night_to = "07:00"             # the rest of the day. "sunset" and "sunrise": the sun's at
                               # the weather's place, day by day (without one 19:00, 7:00)
night_brightness = 10
dark_when_away = true          # the computer locked or its monitor off (Windows; on Linux
                               # the session locked, through logind): the
away_brightness = 0            # panel takes away_brightness (0: dark) until you are back
output = "libre-panel-frame.png"   # frames go here when no panel is used;
                                   # a relative path is inside the settings folder
port = ""                      # serial panels: found by their USB ids; only if that
                               # picks the wrong port: "COM5", "/dev/ttyACM0"
# at = [-275, 0]               # where it stands beside the others (More panels): its
                               # picture's top left corner, in millimetres

[sensors]
# order = priority. Without this line: ["load", "audio", "linux", "psutil"], on Windows
# ["load", "audio", "librehardwaremonitor", "presentmon", "psutil"]. More: "demo", plugins
providers = ["load", "audio", "linux", "psutil"]

[sensors.librehardwaremonitor]
# mode = "auto"                # "auto", "service", "webserver"
# poll_seconds = 1             # how often it is read
url = "http://127.0.0.1:8085/data.json"   # the web server (mode "webserver", and "auto"
                               # while the sensor service is not there or does not answer)
# stale_seconds = 5            # no answer for this long: its readings are hidden
                               # ("--" on the panel); 0 keeps the last ones
# gpu = "RTX 4070"             # with several graphics cards: the one whose name has this

[sensors.linux]
# gpu = "RX 7900"              # with several graphics cards: the one whose name has this
                               # gives the gpu.* readings (default: the one gpu.name names)
# nvidia = "auto"              # "off" never loads NVIDIA's library (NVML)

[sensors.psutil]
# disk = "C:\\"                # the drive behind disk.load (default: the system drive)
# ping = "1.1.1.1:443"         # what net.ping connects to (host:port), only while a
                               # theme shows the ping (the Ping module: net.ping.lost, the
                               # share of the last 20 tries without an answer, and its host);
                               # or up to four: ["1.1.1.1:443", "192.168.1.1:80"], the others
                               # as net.ping.2 to net.ping.4 (the module's "Which host")

[hardware]
# cpu_name = ""                # the names themes show (cpu.name, gpu.name, mem.name):
# gpu_name = ""                # found by Libre Panel itself; text here replaces what is
# memory_name = ""             # found, as you write it (empty: as found)
# [[hardware.fans]]            # a fan's own name, by the key of its speed (Settings ->
# sensor = "fan.lpc.fan_1"     # Sensors sets them); without one: FanControl's name for
# name = "Intake"              # it, else the sensor's ("Fan #1")

[weather]
enabled = false                # off unless you turn it on
provider = "open-meteo"        # or "openweathermap", with your own api_key
# api_key = ""                 # (openweathermap only; the app sets it, see Weather below)
# latitude = 0.0               # your location; find it with:
# longitude = 0.0              #   libre-panel location "Your City" (or in the app)
# place = ""                   # what the app calls it; the coordinates are what counts
units = "metric"               # or "imperial"
update_minutes = 15

[video]
mode = "auto"                  # "auto": smooth video mode by itself where it is proven (9.2", 12.3");
                               # "on": on every TURZX USB panel; "off"
fps = 25                       # frames per second in video mode
local_clip = ""                # required for "auto" and "on", see below
clip_asked = false             # true once the app has asked for local_clip (on Start)
```

## Backup

*Settings → Start and system → Backup* saves config.toml and your own themes in one file
(`libre-panel-backup-<date>.zip`), for another computer or to keep, and puts such a file back:
its config.toml takes the place of the one there (which is kept beside it as
`config.toml.before-restore`), and its themes are added, written over those of the same name.
Nothing is written from a file that is not a sound backup. config.toml holds the keys of
services (Home Assistant's) too: keep a backup to yourself. While Libre Panel runs with
administrator rights, a backup is not restored from the app.

## Light mode

Always on, with nothing to set (0.8 had a switch, `light_mode`; an old config.toml's is let be, and
it goes from the file with the next setting written). Once the app's window has been closed (or
hidden) for a minute, or was never opened since Libre Panel started (a start at login), Libre Panel
lets go of what only the app needs: its pictures of the themes, of the community's and of the start
screen. For fifteen seconds after that, what all drawing shares (the fans' rotors, the weather's
symbols, the moon, the AI signs) notes what the panel draws with; that stays, and so does whatever a
panel has drawn with before (a fan that stands still, the night's weather by day), and the rest
goes: the panel draws on as before and makes nothing again. Then the memory goes back to the system;
Windows also takes back the pages the panel does not touch, which is what Task Manager shows (they
come back as the panel touches them). The app takes a moment longer to open again.

While the window stays closed, Libre Panel also gives the heaps' free memory back every fifteen
seconds: the heap keeps what a frame's work freed for the program otherwise. A frame's large
pictures (a quarter of a megabyte and more) are kept for the next frame, and go back to the
system two seconds after they were last asked for (a paused panel's at the next of these
looks). On Linux they are blocks of the system's own: glibc's mmap threshold is held at
256 KB, unless `MALLOC_MMAP_THRESHOLD_` or `GLIBC_TUNABLES` is set in the environment, which
then decide and leave the keeping to glibc. On Windows the heap gives such blocks back by
itself. `LP_HEAP_KEEP=0` in the environment leaves all of it to the system's allocator.

## New versions

With `check_updates = true` Libre Panel asks GitHub once a day for its latest release
(`api.github.com/repos/syntensa/libre-panel/releases/latest`; a pre-release that runs asks for
the latest releases and hears of the pre-releases of its own minor version too, never of a
draft), and Start shows a newer one with what is new and the download that fits how it was
installed: the setup, the portable .zip, the AppImage or the Linux .tar.gz (installed with pip:
the command that brings it). *Update to …* there and in *Settings → About* fetches that
download, checks it and installs it on a second click ([Updating](BACKGROUND.md#updating)). The
request carries what any does (the computer's address and "libre-panel/<version>"); nothing of
you or the panel. The answer is kept in `updates.json` beside config.toml, with the version whose card
was closed (*Later*): that card does not come again, the next version's does. Without the
setting Start asks once; `false` never looks. *Settings → Start and system → New versions*
switches it and looks at once (*Look now*).

## Keyboard shortcuts

Key combinations for the whole PC, whatever window is in front: pause or resume the panel,
turn its brightness up or down a step (10 %), open Libre Panel, put the next scene on, start
or pause the [timer](#timer) and set it back, or mute the microphone and turn it on again.
Set them in *Settings → Start and system → Keyboard shortcuts* by pressing the keys, or in
config.toml:

```toml
[hotkeys]
# enabled = false             # all of them off at once; the keys below stay for later
pause = "Ctrl+Alt+P"
brightness_up = "Ctrl+Alt+Up"
brightness_down = "Ctrl+Alt+Down"
open = "Ctrl+Alt+L"
timer = "Ctrl+Alt+T"            # start or pause the timer service
timer_reset = "Ctrl+Alt+R"
mic_mute = "Ctrl+Alt+M"         # the default microphone (Windows; Linux with wpctl or pactl)
```

*Use the shortcuts* at the top of the card switches them all off and on (`enabled`): off,
Libre Panel holds no key, so every combination goes to the program in front again, and the
ones you set are kept for when you switch them back on.

A combination needs Ctrl, Alt or Win (Shift alone would take a letter from typing), except
the keys nothing types: F13 to F24, Pause and Scroll Lock. Windows registers them with the
system; on Linux the X server grabs them (X11 only: Wayland lets no program take keys for
itself). One that another program holds already is said so in Settings, not taken from it.
They work while Libre Panel runs in the background.

## Notices from other programs

With `allow_notify = true` (*Settings → Game mode and more → Notices from other programs*) a script, a
Stream Deck button or the command line shows a short notice on the panel:

```sh
libre-panel notify "Render finished" --title Blender --seconds 8
```

or as an address, for a Stream Deck's *Website* action (as a request in the background) or
anything that can open one:

```text
http://127.0.0.1:8765/api/notify?key=<the key>&text=Render%20finished&title=Blender
```

`text` (up to 160 characters) is needed; `title` (up to 40), `seconds` (1 to 60, 5 when not
given), `icon` (one of the icons themes use: `music`, `gamepad`, `temperature`, ...) and
`level` (`info`, `warning`, `error`) may come along, also posted as JSON with the key in the
`X-Libre-Panel-Notify` header. The key is a secret of its own in `notify.json` beside
config.toml, readable by you only; it lets a program show a notice and nothing else. *New key*
in Settings makes another, and the old one stops working. The app answers on this computer
only (port 8765, or the one `libre-panel` printed where that was taken), while it runs in the
background. These notices are of the kind `outside`, which a theme can switch off like any
other (`toast.off`).

## The theme on the panel

Without a `theme` in `config.toml` each panel shows its own default: **Lumen** on the bars
(such as the 8.8" and 9.2", 1920×480) and on the round panels it has a version for (480×480),
**Libre Default** on every other panel. A bar is a panel whose frame is at least 3.5 times as
long as it is high; the 12.3" (1920×720) is not one.
`libre-panel config init` and the app's first write leave the line out, and a comment in
the file says so.

```toml
theme = "slate"                # any built-in theme, or a folder in the user themes directory
```

- **A theme you name always wins**, and so does `libre-panel run --theme NAME`. The
  `theme = "libre-default"` that a `config.toml` up to 0.4 carries is such a choice and
  stays as it is; take the line out to get the panel's default.
- **Which panel it is** is the one `device.model` names. With `model = "auto"` Libre Panel
  looks for a TURZX USB panel on the bus (by its ids, without opening it); a panel that is
  known only once it connects (a serial 8.8", or one plugged in later) is taken from the
  connection, and the theme then changes once, with the `transition` of `config.toml`.
  Unplugging the panel changes nothing.
- **In the app**, *Start* asks "How should it look?" on a first start (no `theme` in
  `config.toml` yet) with the panel's default first, marked *Default*. Choosing a theme
  there, in the tray's *Theme* menu or in Design writes `theme`.
- **A theme's switches** (*Look*, *This theme's switches*): Libre Panel's own screens have
  frames around their parts, on to begin with. Switched in Look, a switch holds for every
  screen that has it; a table of a theme's own goes before it, for all its versions:

  ```toml
  [switches]
  frames = false                 # every screen without its frames ...
  [switches.lumen]
  frames = true                  # ... but Lumen, on any panel size and on end
  ```

## A panel on end

`orientation = "portrait"` in `[device]` says the panel stands upright (a bar mounted on
its end), `"landscape"` that it lies on its side; empty, each theme shows as it is made. Each
theme is then shown in its version for the way the panel is mounted where it has one: a theme
named `lumen-vertical` is Lumen's version for a panel on end, so `theme = "lumen"` shows
Lumen Vertical on an upright bar, for the normal theme, the pages and the screens in turn
alike. The app asks on a first start and has the choice on *Start* and in *Settings →
Panel*; its lists show each theme once, by the name it is chosen by.

`rotate` turns the picture on the panel on top of that, clockwise: 0, 90, 180 or 270
(*Settings → Panel → Picture turned*, for every panel). The panel gets frames of the same size
whatever it says. 180 turns either way upside down. On a square panel a quarter turn turns
the picture alone; on any other it puts the picture across the panel: drawn the other way
round (`rotate = 90` on a bar mounted on its side draws 480 × 1920 where it was 1920 × 480,
each theme in its version for a panel on end, as `orientation = "portrait"` chooses it) and
turned into the panel's way as it goes. A theme without a version for that way is laid out
on it, or fitted into it with its background round it. With `orientation = ""` a quarter turn
counts from the panel lying on its side: for a bar that stands on end, say so with
`orientation = "portrait"`. Design, the app's pictures of the panel and the plugins' screens
show the picture as it stands, upright; a plugin's display driver gets the frames turned, as
the panel does. On a TURZX USB panel in video mode a frame turned a quarter goes as its
pixels: the engine composes the layers of a frame upright or upside down only.

## More panels at once

Up to three panels can run beside the one `[device]` names, each with a theme of its own:
a `[[panels]]` table for each, with the keys of `[device]` and a `theme`. *Settings → More panels*
adds and removes them: *Add a panel* asks, step by step, which panel it is (one plugged in
that shows nothing yet first), how it is mounted and what it shows, each step with a choice
made already. With more than one panel the app's header has *Panel 1 | Panel 2*: the panel
*Start* and *Status* show and *Design* edits, in its size and the way it is mounted, with its
own pages (its theme, and those for a game, music and an alarm); *To the panel* puts the theme
on that panel.

**A companion beside the first panel.** Lumen, Arena, Encore and Almanac each have a companion
for a second panel (Lumen Companion, Arena Companion, Encore Companion, Almanac Companion), for
the 9.2" either way up and the 12.3". While a companion shows on a panel beside it, the first
panel shows its theme's pair version where it has one (Lumen's and Arena's on the bar, on end
too, on the 12.3" and the 5.2"; Encore's on the bar and the 12.3"), which leaves out what the
companion shows: Lumen without its fans (the companion has them with every core, the other
temperatures, the drives and the processes), Arena with the game and the two chips large (the
companion has the temperatures, fans, cores, the ping and the processes), Encore without the
cover (the companion shows it large, with the weather and the sun and moon); Almanac has nothing
twice and stays as it is, beside the weather of the next hours and days, the sun and moon and
your appointments. No value shows on both: a companion's cores leave out the processor's load
(the first panel's ring shows it), and its weather card says that no weather is set up instead
of showing the date while the weather is off. A panel set to *The companion of panel 1's
theme* (`follow = true`, as *Add a panel* suggests it) follows the first panel's theme and
page: Arena's beside Arena while you play, Encore's while music plays, Almanac's at rest,
unless its `game_theme`, `media_theme` (or a page in Design) names a theme of its own. A theme
chosen for it by name stays, whatever the first panel shows (`follow = false`: Arena Companion
beside Lumen); a table without `follow` follows where its theme is a companion, as before 0.8.
A companion changed in Design is saved as one of your own that is a companion still
(`lumen-mine-companion`, its name ends in `-companion`), so the first panel goes on leaving out
what it shows; a pair version put on the first panel from Design is that theme's, shown whole
again without a companion beside it. A companion that is away a moment (a reconnect) keeps the
pair for ten seconds.

**Each panel at its own pace.** The app runs each panel beside the first in a thread of its
own, within the one Libre Panel program (one entry in the Task Manager), on the first panel's
readings: two panels in the smooth mode do not wait for each other, and each draws about as
fast as it does alone. What such a panel says goes to the app's log (`panel 2: …`); one that
cannot start (its settings or its theme) says why there and is tried again after 30 seconds,
while the others go on.

```toml
[[panels]]
theme = "lumen"                # empty or left out: the panel's own default
model = "turing-3.5"           # "auto": a panel the others do not use
port = "COM6"                  # serial panels: which of two of the same kind it is
# game_theme = "lumen-vertical"  # its theme while the first panel shows a game's page,
# media_theme = "encore"       # and music's ("" or left out: its own as ever; a companion
                               # shows the companion of the first panel's theme then)
# alarm_theme = "lumen-companion"  # while a sensor is at its crit limit ("": its own)
# same_look = true             # its theme in the look of the one the first panel shows
# follow = true                # the companion of the first panel's theme, whichever that
                               # is; false: its own theme, whatever the first panel shows
# video = { mode = "auto", local_clip = "..." }  # smooth motion on it too, its own clip
                               # (and clip_asked = true, which Settings writes with the
                               # clip's name, as [video] clip_asked: Start asks for the
                               # first panel's clip alone)
# follow_brightness = true     # its brightness as the first panel's, at night and while
# brightness_offset = 10       # you are away too, with this added (-50 to 50: some panels
                               # look brighter than others at the same setting); false:
brightness = 40                # its own brightness, night and away settings
# rotate = 90, orientation, motion, still, night, dark_on_quit, dark_on_sleep,
# dark_when_away: as in [device]
# on = false                   # kept, but not shown
```

*Which is which?* there shows each panel's number for a few seconds (the first is 1, those of
`[[panels]]` 2, 3 and 4), *Swap with panel 1* lets two panels' themes change places, and a
panel plugged in that none shows anything on is offered to be set up. *Start* shows the picture
of the panel chosen in the header, the *Overview* in Settings says how each one is doing, and the
tray has a *More panels* menu: each panel's state, a switch and its theme. *Picture of all
panels* saves one picture of them where they stand, each with what it shows now, to keep or to
share.
In *Design*, a module's menu has *Copy to panel 2* and *Move to panel 2*: the module goes on
free cells of the theme that panel shows, and a theme that comes with Libre Panel gets a copy
of your own first (`lumen-own-companion`, a companion still), which the panel shows from then
on.

Above them the panels stand in their real sizes (from each model's diagonal and pixels, the
way it is mounted), with what each shows, beside a monitor to place them by (24″ to 34″, or
none; kept in the app, not in config.toml). Drag one, or move it with the arrow keys (Shift:
farther), to where it stands: in the case, under the monitor, beside it, on end. Each place is
written as `at = [x, y]`, millimetres from a point under the monitor's middle, in `[device]`
and in the panel's `[[panels]]` table; *Line them up again* takes them out.

*A picture across them…* puts one picture under the themes of all panels that are placed:
it covers them as one, its middle at theirs, and each shows the part where it stands, instead
of its theme's own background picture. It is kept in the settings folder as
`across/picture.jpg`, at most 4096 pixels on its long side and without what the file said
about itself (where and with what it was taken); *No picture* takes it away.

```toml
across = "across/picture.jpg"  # one picture across the panels that are placed; "" none
```

The sensors are read once, for all panels; each panel's graphs run at its own theme's pace.
Libre Panel never opens a panel twice: a panel that one of them has open is passed by when
another looks for its own, so two panels set to `"auto"` find one each. A panel of
`[[panels]]` that is not plugged in is waited for (its `driver` is `"turzx"` unless it says
otherwise), instead of drawing into a file meanwhile; with `driver = "virtual"` it draws into
`libre-panel-frame-2.png` (the third into `-3`, and so on) or its own `output`.

The pages (game, music, idle clock), the screens in turn, the notices and the tray's brightness
are the first panel's. Smooth motion is each panel's own: off on a panel beside the first
until it is switched on there (`video = { mode = "auto", local_clip = "..." }` in its table),
with the name of its own standby clip, asked for that panel and never taken from another, and
the first panel's rate and encoder settings; each panel in smooth motion is a video of its own,
which costs more of the computer. One given a theme
for a game or for music (`game_theme`, `media_theme`) shows it while the first panel shows
that page. While a sensor is at its critical limit (an [alarm](#notices) of the notices) a
panel shows its `alarm_theme`, Lumen Companion unless you set another (`""`: its own as ever):
the temperatures, the load and the programs that cause it. The panels keep the same beat:
a panel beside the first takes its readings a moment after the first panel's, so a value
glides on both at once, and the same fan stands the same on panels that draw at the same
rate. With `same_look` a panel's theme takes the colours of the theme the first panel
shows (its palette, by name), its background colour, its fonts and how it frames its modules
(`style`, and the module frames switched on or off for it); what is where and the pictures
stay its own, and a change saved in Design shows on both at once; while it is on, *Look* says
so for that panel, with *A look of its own* to switch it off. A change in config.toml
reaches every panel, and a panel that is added, switched on or off, or taken out starts or
ends while the others go on.

## Transitions

How the panel goes from one screen to the next. *Settings → Panel → Transitions* sets a
default, a pace, and for each occasion its own; **▶** beside each plays it on the panels, out to
a card with its name and back. A calm panel (`device.motion`, a USB serial one) switches at once.

```toml
[transitions]
default = "fade"      # every switch that has none of its own
speed = "normal"      # "fast", "normal", "slow": shorter or longer, each of them
canvas = true         # with more panels: a slide, the wipe and the light over all of them
game = ""             # a game starts or ends ("": the game's entrance, with its logo)
media = "entrance"    # music starts or stops: the cover and the track; "Music ended"
idle = "fade"         # the PC is at rest (Almanac), or in use again
sequence = "light"    # the screens in turn
autopilot = ""        # the autopilot ("": the one its options name, the tube)
report = ""           # the round report ("": the one memory's options name, the tube)
manual = ""           # a theme or scene chosen ("": the default)
random = ["fade", "wipe", "zoom", "iris", "blinds", "dissolve", "light", "tiles"]
```

| Transition | What it does |
|---|---|
| `cut` | at once |
| `fade` | the new screen comes over the old one |
| `slide`, `slide-right`, `slide-up`, `slide-down` | the new screen pushes the old one out, to the left, right, up or down |
| `wipe` | a soft edge goes across |
| `zoom` | the old screen draws back into the dark, the new one comes forward |
| `iris` | a circle opens from the middle |
| `blinds` | upright slats turn one after another |
| `dissolve` | the new screen comes through in small squares |
| `tube` | a line ignites and opens into two edges |
| `entrance` | the screen closes to a line, a band shows a picture or a title with a word typed below, then the new screen opens: a game's logo, music's cover and track, the time when the PC rests, else the new screen's name |
| `light` | a line of light runs across, the new screen behind it |
| `glitch` | a short digital fault: rows slip, the colours split |
| `tiles` | the screen turns over tile by tile |
| `shatter` | the old screen breaks into pieces that fly apart |
| `cascade` | the ground changes, then the new screen's cards come in one after another, each rising and growing into its place |
| `comet` | a comet flies across, the new screen opening behind it |
| `portal` | a ring of light opens from the middle, the new screen growing through it into its place |
| `morph` | what both screens show (the time, a ring, a number, the album cover) flies from its old place to its new one, growing or shrinking on the way; the rest fades |
| `random` | another of `random` each time |

**Over all the panels.** With more than one panel, a slide, the wipe, the iris, the line of
light, the shatter, the cascade, the comet, the portal and the morph go over all of them as
over one screen where they all change at once: a scene put on or off, a game, music or the PC
at rest coming or going, and **▶**. The panels stand as *Settings → More panels* shows them;
the new screen runs through the gap between them (a slide with a soft shadow at its edge), the
iris and the portal open from the middle of all of them, the shatter's tiles fall one after
another along them, the cascade's cards come in as a wave along them, the comet flies from one
panel into the next and what the morph carries flies from the panel that showed it to the one
that shows it now; each panel draws its part from the same moment on (0.8 s after the change,
so that each has noticed it and made its new screen; 0.4 s after **▶**). Over all of them a
slide, the wipe, the line of light, the iris, the shatter and the morph take a little longer
than on one (1.25 s; the line of light 1.4 s, the iris 1.3 s, the shatter 1.8 s, the morph
2.4 s); the cascade (1.9 s), the comet (1.7 s) and the portal (1.5 s) take as long on one panel
as over all; the pace stretches each as any other. *Across the panels* off (`canvas = false`)
plays it on each panel by itself, as does any other transition and any switch of one panel
alone.

The cascade takes the new screen's cards from how it is drawn, in any theme: what covers all of
the panel at the bottom (its background, a full-panel picture or rect, a look's grid) is the
ground that comes first, and the widgets on it, joined where they overlap, are the cards.

The morph (2.1 s) finds what the old screen and the new one both show: the time (a clock or a
face, the seconds beside it going with it), the date, a reading in the same form (a ring, a
bar, a graph, a number, a fan or an agent's sign of the same sensor), a live picture (the album
cover, a game's logo), the moon, the earth, the sun's way and the month. Each flies on a gentle
arc from where it was to where it is now, as large as its new place, turning into its new look
half way; the rest of the old screen fades out under them and the new one's comes in, and at
the end the new screen as it is now. What is shown more than once apart (a reading as a number
here and there), what covers all of the panel and what is the same on any screen (a frame, a
text, an icon) stays with its screen and fades. Two screens of other sizes, or a switch with
nothing on the panel before, simply fade.

Over all the panels the morph carries a thing from the panel that showed it to the one that
shows it now, through the gap between them: when music comes, the cover on the first panel
flies to the second where only the second shows it then. What both screens of one panel show
flies on that panel; where more than one other panel showed it, or shows it now, it fades with
its screen. The panels tell one another what their screens show; each waits for the others
until the things begin to fly (0.14 s in) and goes on with those that came.

Shown to see it (**▶**), the morph turns the screen into another of Libre Panel's themes and
back, both with the readings of the moment: Lumen into Arena's version of the same kind (the
pair into Arena's pair), Arena into Lumen's, any other into Lumen. Where the other theme cannot
be drawn for the panel, it fades to the card and back.

A plugin's transition goes by its name (`myplugin.curtain`, [Plugins](PLUGINS.md)). The old
setting `transition = "fade"` at the top of `config.toml` still names the default.

## Scenes

A scene is a theme for every panel at once ("Gaming", "Work"), put on with a click on *Start*
(*Keep as a scene* keeps what the panels show now), from the tray, or with a keyboard
shortcut that puts the next one on (`next_scene` in `[hotkeys]`).

```toml
scene = "Gaming"               # the one that is on; left out: none
[[scenes]]
name = "Gaming"
themes = ["arena", "lumen"]    # the first panel's, then those of [[panels]]; "" leaves one as it is
```

A theme chosen for a panel by itself afterwards (on *Start*, in the tray, under *More
panels*) takes the scene off, and a scene stops the screens in turn as a chosen theme does.

Where the panels are placed (*More panels*), a scene that is put on or off goes across them
as they stand: the panel farthest to the left changes first, the one farthest to the right
0.8 seconds after it, each with its own transition.

## Pages of the panel

Besides the normal theme (or the screens in turn) the panel has pages it switches to when
something happens, each with a theme of its own. In the app: *Design → Pages*, a card a page
with a switch, its theme (the screens made for it first) and its frame rate.

| Page | When | Its screen | Switched on with |
|---|---|---|---|
| In game | while a game runs | the normal theme, or one you choose | the [game service](#game-mode) and its `automatic` |
| Music | while a track plays (and for 8 s of a pause, the gap between two tracks) | Encore | `[modes.media] on = true` |
| Idle | when nobody has pressed a key or moved the mouse for `minutes` (5) | Almanac | `[modes.idle] on = true` |
| Round report | after a game | `round-report` | the [memory service](#memory-and-round-report) and its `report` |

A game goes first, then the round report after it, then music, then the idle clock; the
normal theme (or the screens in turn) when none of them is due. Music and the idle clock are
off until they are switched on. On Windows the time without input is the system's own; on
Linux it is the time since the desktop called the session idle (logind's idle hint, which
GNOME, KDE and others set after their own delay), and without one the idle page never shows.

```toml
[modes.media]
on = true
theme = "encore"          # the default

[modes.idle]
on = true
minutes = 5
theme = "almanac-analog"  # Almanac is the default
fps = 25                  # a page may have a frame rate of its own, as a mode
```

## Screens in turn

Instead of one theme the panel can show several in turn: each for its seconds, minutes or
hours, then the next, and from the top again after the last. In the app: *Start → Screens in
turn* (a row a screen: the theme, how long, up, down, remove), and the switch on its card
turns them on and off.

```toml
[sequence]
on = true
[[sequence.steps]]
theme = "almanac"
minutes = 5
[[sequence.steps]]
theme = "nimbus"
minutes = 5
[[sequence.steps]]
theme = "studio"
minutes = 10
```

- **How long:** `seconds`, `minutes` and `hours`, added up (`minutes = 1` and `seconds =
  30` is a minute and a half), at least 5 seconds a step and at most a week. The app writes
  each in the largest unit that takes it whole.
- **What goes first:** a game's theme ([game mode](#game-mode)), an [autopilot](#autopilot)
  rule that holds and any service that shows a theme of its own; the screens in turn go on
  underneath and the panel comes back to the step that is due.
- **When it begins:** with the first step when the panel starts and whenever the steps
  change; anything else changed in `config.toml` leaves it where it is. Each change of screen
  plays the `transition` of `config.toml`, and the next theme is made ready while the one
  before still shows.
- **One theme chosen** on *Start*, in the tray or in Design stops the screens in turn
  (`on = false`); their steps are kept, and the switch on the card starts them again.
- **`theme`** stays what shows when they are off.

## The panel's start screen

A TURZX USB panel has two screens of its own, shown without any program on the PC: a
**boot logo** when it is switched on, and a **standby clip** it plays when the PC starts,
until Libre Panel shows its themes. *Settings → Panel → Start screen* makes both for each USB
panel's size (the 1.6", the round 2.1" and 2.8", 4.6", 5.2", 8", 8.8", 9.2", 12.3" and the
Jonsbo TF3's pump), in the look chosen on the card, which shows them as they will look:

| Look | The boot logo | The clip |
|---|---|---|
| Libre Panel | the mark, the name and a line of light | a light runs out from the middle along the line |
| Aurora | curtains of light over a dark horizon | their rays shimmer |
| Pulse | a heartbeat on a monitor's grid (on a bar on end several, one under the other) | a light sweeps along it |
| Circuit | traces from both sides into a chip with the mark | light runs along them into the chip |
| Night | a sky of stars, a crescent moon, a glow low down | the stars twinkle |
| Levels | an equaliser's bars, teal to violet | they rise and fall |
| Dark | black, the mark faint in the middle | the mark breathes |

They are drawn in floating point and made 8 bits only at the end, with a dither of a level's
worth, so that a dark gradient has no bands and a glow no rings. The boot logo is a JPEG with
every pixel's colour, at the finest whole quality from 95 down to 85 that fits its room on the
panel; the clip is made at crf 20, and coarser, a step at a time, where it must be to fit its
room (up to 26), then a quarter of a step finer again where that still fits; in full range on
a panel whose decoder shows every stream so (the 9.2" and the 12.3", or
`video_range = "full"`): in limited range their black was grey.

**How much goes on a panel.** Both files go where the panel keeps its own settings. How much
room there is cannot be asked, and one 9.2" was full at about 718,000 bytes of these files: a
panel that is full takes no file any more, and that one has kept restarting since 0.9.1
forced a clip in (issue 52). Until then the files were made "as fine as fits in 1 MiB", the
most the command takes: 615,000 to 875,000 bytes for most looks on a 9.2". Since 0.9.4 a
panel gets what is known to fit:

| Panel | Standby clip | Boot logo | Together at most | which is |
|---|---|---|---|---|
| 9.2" | 360,000 | 120,000 | 480,000 bytes | two thirds of the 718,000 that filled one |
| 8.8" | 360,000 | 120,000 | 480,000 bytes | the 9.2"'s: its maker sells the two as one |
| 12.3" | 500,000 | 150,000 | 650,000 bytes | four fifths of the 817,587 one has held for weeks |

The looks come to 434,000 to 476,000 bytes on the 9.2" and to 606,000 to 642,000 on the 12.3",
on a panel that lies and on one on end (Dark: 59,000 and 96,000; turned round for a panel
mounted upside down, each is made the same way, in the same room), and look as they did:
against the files of 0.9.0 the clips are at most 1.7 dB apart (at 49.9 dB or better) and the
boot logos at most 2.1 dB (at 45.7 dB or better). One clip is the exception: Aurora's on a
panel mounted on end, 47.2 dB on the 9.2" where 0.9.0's had 49.6 (47.75 and 49.2 on the 12.3"),
and its finest rays are a little softer. Nothing is made coarser than crf 26 and quality 85.
**Levels**, whose thousands of small lights took 1.4 MB on a 9.2", is therefore not written to
either: chosen, the card says so, and gives no file of it.

Since 0.9.5 the files come closer to their room: every whole JPEG quality is tried, not only
95, 92, 90, 88, and the clip's crf goes on in quarter steps where a whole step left room. That
made the default look's boot logo 94 where it was 92 (0.7 to 0.8 dB finer, on either panel),
eight more logos 0.2 to 0.6 dB finer, and thirteen of the sixteen clips that were not at
crf 20 up to 0.4 dB finer (Aurora's on end 47.2 dB on the 9.2", where 0.9.4's had 46.8). A
clip takes a few seconds more to write for it: the three quarters are made at once.

**The 9.2", the 12.3" and the 8.8" are written to**: the first two are the models it has been
done on, and the 8.8" gets the 9.2"'s room, since its maker sells the two as one, with the same
framebuffer (480×1920), and its firmware is where the panel's own start screen was first read.
0.9.5's candidate is the first to write to one, so the card asks whoever does to share how it
went.

**The family's other panels** (the 1.6" to the 8", and the screen on JONSBO's TF3-360SC pump)
are written to only where you agree to try it, at your own risk, each time: how much room they
have is not known. *Put on the panel* first says what happened to the 9.2" of issue 52, whose
files left it no room, so that it no longer started and nothing sent from the PC reached it
again, and writes only on *Write at my own risk*. The files are then made for the 9.2"'s room,
by the pixels, and written and checked exactly as on the 9.2": what is on the panel is asked
before and after, a file that ends early is taken off again, and nothing is deleted to make
room. A look whose files would be too fine for that room is not offered there, as Levels is
offered nowhere: measured for each model, both ways mounted, that is Aurora on the 1.6" to the
4.6" and the pump screen, Pulse on the 4.6" and Circuit on the 1.6". Afterwards the card asks
you to switch the PC fully off and on again and to **share how it went** (also when it did not
work): *Share how it went* opens a GitHub issue form with the model, the version, the look and
what was written already filled in. A model on which start screens have worked, by such a
report, is written to like the 9.2" from the next version on, without the question.
(`LIBRE_PANEL_PANEL_WRITES=at-my-own-risk` in the environment writes there without the question,
for who looks into it on a panel of their own.)

- **Put on the panel** writes one, after a question: the panel's themes pause, the panel
  shows what was written (the logo at once, the clip playing), and *Show the themes again*
  brings them back. The boot logo appears at the next power-on; the panel starts with the
  clip from then on.
- **Factory logo again** takes Libre Panel's boot logo away; the factory logo was never
  touched and shows again.
- **The standby clip replaces** the one the panel has (`usr/data/standby.h264`, the vendor
  app's name); that one cannot be read back first. Where `video.local_clip` is empty, the
  video mode is then told this name.
- **Every write is checked**, before and after:
  - before, the panel is asked for the sizes of both files. A file larger than the one it
    replaces is not sent where both together would be more than the panel's room above. So
    on a panel that holds a 700 KB clip of 0.9.0, the clip is written first (it becomes
    smaller), then the logo: the card says so;
  - after, the size is asked again. A file the panel did not take (it has what it had: a
    panel that is full answers at once and changes nothing) is said to be not taken, and
    nothing more is sent: no clip is played, no setting saved. Where the old file has the
    new one's size, the time tells: that 9.2" wrote 700 KB in 1.2 to 2.9 s and turned them
    down in 30 to 50 ms;
  - a file that ended early is taken off again at once, so that the panel is not left full,
    and the card says how much of it the panel took. Libre Panel never deletes a file in
    order to write it again.
- **With more panels** the card is the one of the panel chosen at the top (*Panel 1 |
  Panel 2*): its own logo and clip, in its size and the way it is mounted, written to that
  panel alone, and a clip there is named in its own `[[panels]]` `video`, never in another's.
  Of two panels alike, the second is the second of that model on the USB bus, as its loop
  found it.
- **What is on the panel** lists its folder and the sizes of both files, and says when they
  are larger than Libre Panel writes now (files of 0.7.9 to 0.9.1): they can stay; written
  again, they become smaller.
- **A panel that keeps restarting** (on USB and gone again, without end) is reached from the
  terminal, with the app quit:
  - `libre-panel start-screen` says what the panel holds;
  - `libre-panel start-screen remove-clip` stops the clip the panel may be playing, takes
    it off, which makes room, and asks that it is off. Where the panel's settings file
    (`app.cfg`) is there and empty afterwards, its settings are saved anew;
  - `libre-panel start-screen remove-logo` takes its boot logo off, the factory logo again;
  - `libre-panel start-screen default-start` saves the panel's settings with the start as
    it came (no clip), once no clip is on it;
  - `libre-panel start-screen factory` does all three.

  With `--wait` each waits for the panel (up to 600 s, or the seconds given) and acts the
  moment it is on the USB: a step it accepted is not sent again the next time it comes, and
  every line says the milliseconds since it came, so the run tells how long the panel is
  there and how far it gets. It ends when the panel stays, or when its time is over: then
  it says how often the panel came, what is done and what the panel's port did. A panel
  that leaves before the system has it ready to be opened, or that says nothing, is waited
  for all that time (Windows may need many of a panel's comings to set it up, and nobody
  knows that a panel which said nothing a dozen times says nothing the next time); after
  eight such comings they are told of in one line for every twenty.

  The sync is the first thing sent each time the panel comes, and a step follows its answer.
  A panel that starts reads nothing at first: a sound 9.2" took nothing for 0.3 s, then sent
  back what it got, unread (its port is open before its program has set it up), and answered
  the next sync, sent 100 ms after that, at 0.42 s. So the sync is sent again every 300 ms
  while it is not answered, and 100 ms after one that came back; what comes back and is no
  answer is told once each time the panel comes (`not read: the panel's port sent it back`)
  and counts as none. The lines say whether the panel took each sync: an endpoint can take a
  packet or two by itself, the ones after only where something on the panel reads. No step
  starts the video, whose start plays the standby clip, and none writes a file.

  **Where the port takes nothing**, the last line says `its port took nothing that was
  sent`, and that is the answer. On the 9.2" of issue 52 it took nothing in 81 comings of
  about six seconds: the panel's program never got as far as reading its USB port before
  the panel started again, so nothing sent from a PC reaches it, from this command or any
  other program. What may still bring such a panel back is its maker's, a way to put its
  software back that is not known here
  ([more](protocol/turzx-usb.md#what-goes-on-a-panel)).

  The steps go to the Turing 9.2" alone, the panel they were seen to work on: the vendor id
  is shared by other makers' panels with other protocols, and the family's other models may
  take a command for something else. The first thing sent is the sync, and nothing follows
  where the answer is no TURZX panel's. Saving the settings with the start as the panel
  came is the one thing here no 9.2" was seen to take: the value comes from notes on other
  models of the family.

  With more TURZX panels on the PC, a step waits for the 9.2" and goes to no other, and a
  look takes the 9.2" first. `--model` names the panel to take (`libre-panel start-screen
  --model turing-12.3-usb` looks at a 12.3" beside it); the run's lines tell of the other
  panel, and nothing is sent to it.
- **Turned** (`rotate`), the panel gets both turned as its frames are: upside down for 180,
  drawn across the panel and turned into its way for 90 and 270.
- **JPEG** and **H.264** download the files as the panel takes them.

It works only on a click, never while themes run, and writes only below `usr/data/`, at most
1 MiB a file, checking each file's size afterwards ([protocol](protocol/turzx-usb.md#the-panels-own-screens)).
It was measured on the 9.2" and has been used on a 12.3"; the family's other USB panels share
the firmware but have not been tried.
A panel kept on power while the PC is off shows neither again after a restart of the PC: it
keeps its last picture.

## Sensor sources and their order

`[sensors] providers` lists the sources in order of priority: when two of them
have a value for the same key, the earlier one wins. A quicker or better source
goes first.

A configuration that names no list (no `config.toml`, or none with `providers`)
starts with `["load", "audio", "linux", "psutil"]` on Linux and
`["load", "audio", "librehardwaremonitor", "presentmon", "psutil"]` on Windows (elsewhere, where the
volume cannot be read, `["load", "psutil"]`); `libre-panel config init` writes
that list into a new file. **A list you wrote is never changed.** The exceptions are
the `["psutil"]` that `config.toml` files up to 0.4 name alone, and on Linux the
`["load", "audio", "psutil"]` that builds of 0.5 wrote before it had a source of its
own: they were the default then and not a choice, and get today's list too. Put the
sources you want in front of psutil in any other list.

| Source | Gives | Where |
|---|---|---|
| `load` | `cpu.load`, each core's `cpu.core.<n>.load` and `gpu.load`, measured ten times a second | CPU everywhere, GPU on Windows (any vendor) and on Linux (AMD, NVIDIA) |
| `psutil` | CPU, memory, drives, network, battery, the busiest programs; temperatures and fans where the system has them (on Linux the `linux` source reads those instead) | everywhere |
| `linux` | temperatures and fans of the kernel's chips (processor, mainboard, drives, memory), the processor's power and the graphics card (`gpu.*`), without root; see [below](#linux-sensors-and-panel-access) | Linux (in its default list) |
| `librehardwaremonitor` | temperatures, power, clocks and fans of CPU, GPU and mainboard | Windows (in its default list); the Windows downloads carry what it needs, see [below](#windows-sensors-gpu-power-fans) |
| `audio` | `audio.volume` (0 while muted) and `audio.muted` (1 or 0) of the default output | Windows, Linux (`wpctl` or `pactl`); in the default list of both |

**Fast load** (`load`): `cpu.load`, each core's load and `gpu.load` are measured in a
background thread ten times a second and read on every frame, so bars and graphs follow the
load as it happens (a core's over the last 0.3 s: a tenth of a second alone flickers). The
other sources give it only once per reading (`refresh_ms`) or once a second. It needs no other
program and no administrator rights.

- The processor load comes from `GetSystemTimes` on Windows and from the kernel's times
  of the processor (`/proc/stat`) on Linux.
- The GPU load is what Task Manager shows on Windows, read from the performance
  counters, for any vendor: the busiest 3D engine of the graphics card that
  has the most memory in use of its own (chosen again every minute). Where
  the counters are missing (some virtual machines), `gpu.load` is simply not
  there and the next source supplies it; the log says so. On Linux it is the
  counter of AMD's driver (`gpu_busy_percent`) or NVIDIA's library, for the card
  `gpu.name` names; Intel's drivers tell no load.
- It runs only while a theme on the panel shows `cpu.load` or `gpu.load`.
- It stands before the sources whose load it replaces, also in the default
  list. In a list of your own put it first, e.g.
  `providers = ["load", "librehardwaremonitor", "psutil"]`; behind
  LibreHardwareMonitor its readings would never be used.

**Volume** (`audio`): the volume and the mute of the default output device,
read on every frame, so a volume bar follows the volume keys at once. It is in
the default list on Windows and Linux; in a list of your own, add it:
`providers = ["load", "audio", "psutil"]`.

- `audio.volume` is 0 while the sound is muted; `audio.muted` is 1 then, else 0.
- Windows: Windows' own sound interface, no program needed. Windows reports
  every change by itself. When the default output device changes (a headset
  plugged in, speakers chosen) the volume follows it within two seconds.
- Linux: `wpctl` (PipeWire), else `pactl` (PulseAudio), asked four times a
  second. Without either tool installed there are no readings, and the log
  says so.
- It runs only while a theme on the panel shows `audio.volume` or
  `audio.muted`.

## More sensor sources

Besides the hardware, Libre Panel reads a few things from your life. The sun,
the moon and what is playing come by themselves; the others are listed in
`[sensors] providers` and set up in their own table.

**The sun and the moon** (`sun.*`, `moon.*`) are computed, no internet
needed. Sunrise and sunset need your place: `latitude` and `longitude` in
`[weather]` (also when the weather itself is off).

**What is playing** (`media.*`, the cover and the icon of the player) is read
only while a theme or a service reads it:

- Windows: the media controls of Windows, whatever the volume pop-up shows
  (Spotify, browsers, media players). Windows reports a new track, a pause or
  another player at once, so the panel follows without delay; a look every
  five seconds is only the safety net, and the position moves on by itself in
  between. The cover is read when the track changes. Libre Panel has it
  built in, a pip install too.
- Linux: any MPRIS player (Spotify, browsers, media players) through `playerctl`, asked
  once a second; where it is not installed, straight from the session's D-Bus with systemd's
  `busctl` (the player that plays, else one that is paused).

Two pictures go with it, for an image widget (`"src": "@media.cover"`):
`media.cover`, the album cover, and `media.app_icon`, the icon of the program
that plays. An image widget that shows one is all it takes for the source to read
it. The icon is found once per program, never sent anywhere, and the notices
service puts it on the cover of its "Now playing" message:

- Windows: the logo of a Store app (from its package), else the icon of the
  program that runs under the name Windows gives the player.
- Linux: the PNG that the player's desktop entry names; a player whose icon
  exists only as an SVG has none.

**Calendars** (`calendar.*`): the secret address of a calendar (Google:
settings of the calendar → "Secret address in iCal format"; Outlook:
calendar → share → publish → ICS; iCloud and Nextcloud: share as a link)
or an `.ics` file. The address is a secret: it stays in your settings file
and is never written to the log.

```toml
[sensors]
providers = ["load", "psutil", "calendar"]

[sensors.calendar]
sources = ["https://calendar.google.com/calendar/ical/.../basic.ics"]
days = 14                      # how far ahead
update_minutes = 15
```

**Home Assistant** (`ha.*`): every entity that matches `entities`, with its
unit and name. Make a token in Home Assistant under your profile →
Security → Long-lived access tokens.

```toml
[sensors]
providers = ["load", "psutil", "homeassistant"]

[sensors.homeassistant]
url = "http://homeassistant.local:8123"
token = "eyJ..."
entities = ["sensor.*", "binary_sensor.front_door", "climate.*"]
poll_seconds = 10
```

**MQTT** (`mqtt.*`): what your devices publish. Libre Panel has it built in, a pip install
too. A topic is a sensor named `mqtt.` and the topic with dots: `home/kitchen/temperature` is
`mqtt.home.kitchen.temperature`. A JSON object is taken apart into one reading per field,
the objects and lists in it too, a list by the place of each item (from 0), a space in a
name as `_`: `{"memory": {"percent": 83.0}}` on `macos/mac-studio/memory` gives
`mqtt.macos.mac-studio.memory.memory.percent`, and `{"volumes": [{"used": 40}]}` on
`nas/storage` gives `mqtt.nas.storage.volumes.0.used`. `units` gives the topics a pattern
matches a unit; a pattern can also name a field, as if it were a topic of its own
(`macos/+/memory/memory/percent`). The first pattern that matches counts. An empty message
takes a topic's readings away, as an empty retained message clears the topic on the broker.
That suits what comes and goes: give each virtual machine a topic of its own (`pve/vm/101`),
empty it when the machine stops, and the machine leaves a list of them. `tls = true` talks to
the broker through TLS, checked against the certificates the system trusts (a broker's TLS
port is usually 8883: set `port` too).

```toml
[sensors]
providers = ["load", "psutil", "mqtt"]

[sensors.mqtt]
host = "192.168.1.10"
port = 1883
username = ""
password = ""
tls = false
topics = ["home/+/temperature", "zigbee2mqtt/#", "macos/#"]
units = { "home/+/temperature" = "°C", "macos/+/memory/memory/percent" = "%" }
```

More than one broker, for machines on other networks: `[sensors.mqtt]` is the first, and each
`[[sensors.mqtt.brokers]]` under it one more, with the same keys (none is taken from
`[sensors.mqtt]`; without `host` and `topics` of its own it only holds the list, and no broker
on this PC is asked). Each broker has a connection of its own: one that is down or refuses
takes nothing from the others, and one with a wrong value is left out; the log names it by its
host and its prefix. `prefix` (any broker, the first too) puts its readings under a name of
their own, `prefix = "office"` making `home/kitchen/temperature`
`mqtt.office.home.kitchen.temperature`, so that two brokers that publish the same topic stay
apart; its `units` still match its own topics. Where two brokers without a prefix give a
reading of the same name, the first in config.toml has it, whichever spoke last.

```toml
[sensors.mqtt]
host = "192.168.1.10"
topics = ["home/+/temperature"]

[[sensors.mqtt.brokers]]
host = "10.8.0.5"
port = 8883
tls = true
topics = ["nas/#"]
```

Agents others have written put what a machine does onto MQTT:
[macos-mqtt-monitor](https://github.com/wwdaher/macos-mqtt-monitor) for a Mac and
[synology-mqtt-monitor](https://github.com/wwdaher/synology-mqtt-monitor) for a Synology NAS,
by the author of the community theme *Triple monitor*, which shows two such machines beside
this PC (it reads `mqtt.macos.<name>.system.*` and `mqtt.nas.<name>.system.*`: give `topics`
`macos/#` and `nas/#`). They are not part of Libre Panel, and Libre Panel does not check
them: read what one does before you run it.

**Game frame rate** (`game.*`, Windows): Intel's
[PresentMon](https://github.com/GameTechDev/PresentMon/releases) counts the
frames of the game you play. It listens to what Windows reports about the
frames it shows: nothing is put into the game, nothing hooks it, there is no
overlay. The Windows downloads carry its console version (MIT license) in their
`tools` folder ([below](#programs-that-come-with-the-downloads)), and Libre Panel uses
that one unless `[sensors.presentmon] path` names another. On Windows the source is on by
default (it starts PresentMon only while a theme shows `game.*`); a list of your own names it:

```toml
[sensors]
providers = ["load", "librehardwaremonitor", "presentmon", "psutil"]
```

PresentMon needs administrator rights or your account in the "Performance Log Users"
group. The Windows setup can add you to the group (sign out and in again afterwards).
Without the setup, with the zip or a pip install, do it once in a PowerShell opened as
administrator; the group is named by its well-known id, so this works in every language of
Windows:

```powershell
Add-LocalGroupMember -SID S-1-5-32-559 -Member "$env:USERDOMAIN\$env:USERNAME"
```

Uninstalling Libre Panel takes your account out of the group again, from the next sign-in,
where the setup or the app put it there; an account you added yourself, as above, stays. A pip
install carries PresentMon too, in its `tools`. For another one, download its console version
(`PresentMon-…-x64.exe`, MIT license) from the
[releases page](https://github.com/GameTechDev/PresentMon/releases) and name it (one on the
`PATH` is used only where the `tools` folder holds none):

```toml
[sensors.presentmon]
path = "C:/Tools/PresentMon-2.6.0-x64.exe"
```

Libre Panel starts this program, with the rights it has itself. If it runs as administrator,
keep PresentMon where only administrators can change it (a folder under *Program Files*, not
one you or another user may write to), and name it here in `config.toml`: the app does not
change `path` then. The one in the `tools` folder lies where Libre Panel does, and is as safe
as that installation is
([why](BACKGROUND.md#windows-starting-with-the-highest-rights)).

| Reading | |
|---|---|
| `game.fps` | frames per second over the last second |
| `game.frametime` | the mean frame time over the last second, in ms |
| `game.low` | the 1 % lows: the frame rate of the slowest hundredth of the last 30 s |
| `game.frametime_peak` | the longest frame time since the last reading, in ms. A stutter of 60 ms between two readings shows in the next one even though the readings are a second apart. It is there all the time a game runs (0 when no frame came), so a graph of it never stops |
| `game.limiter` | `cpu`, `gpu` or `cap`: who holds the frame rate down. It is judged from how long each side waits for the other, not from the load: the CPU if the GPU waits longer for it than it waits for the GPU, the GPU in the other case, and `cap` when neither waits much and both work much less than a frame takes (a frame rate limit, or vertical sync). Needs PresentMon 2 |
| `game.app` | the program |
| `game.fps_trace` | the frame rate finely, for a graph that shows every stutter: 25 points a second over the last 5 s, as a list of numbers in text, up to a quarter of a second before the reading. Each point is the rate of the frames of the tenth of a second up to it and the one under way then, so a frame that took long shows as a dip however short; the frames are placed by their own times, not by when PresentMon told them. Arena's frame rate graph draws it (a graph's `trace`, [Themes](THEMES.md)) |
| `game.fps_avg`, `game.fps_1low`, `game.fps_01low` | what every frame of the round has come to so far: the mean frame rate (all the frames over the time they took), and the 1 % and 0.1 % lows as the frame rate at the 99th and the 99.9th percentile of the frame times (the frame time that 99 % and 99.9 % of the frames do not exceed) |
| `game.frametime_avg`, `game.frametime_max` | the same round's mean frame time and its longest frame, in ms |

- **A round** is a program's frames since it began to draw: half a minute without a frame
  begins a new one. The game the `game` service found keeps its round as long as it is the
  game (paused in its menu or minimized, it is the same round), and ends it when the game is
  over. Every frame counts: each one's length is counted in steps of 0.01 ms (of 1 ms above
  100 ms), so a round of any length takes the same little memory, and its lows are exact to
  that step.
- **When it runs.** PresentMon runs while a theme on the panel shows `game.*`
  readings, or the `game` service is on (see [Game mode](#game-mode)), and
  ends a minute after neither is. The recording session has to exist
  *before* the game starts: the anti-cheat of some games refuses a new
  session while the game runs, but leaves one that is already running alone.
  That is why the service keeps it running, and why a theme that shows
  `game.*` only once the game runs may miss those games.
- **Which program counts.** With the `game` service, the program it found;
  otherwise the program with the most frames. The desktop compositor and known
  overlays never count.
- **If it cannot start.** Without administrator rights or the group it ends at
  once, and the log says so once; Libre Panel tries again with growing pauses
  (up to a minute). While a game with an anti-cheat runs, it tries every 15
  seconds, and the frame rates are there again when the game is over. PresentMon
  is stopped with Libre Panel, also if Libre Panel is killed.

On **Linux** the same readings come from [MangoHud](https://github.com/flightlessmango/MangoHud),
the overlay many games run with (`mangohud %command%` in Steam): Libre Panel reads the log
MangoHud writes while it logs, nothing else. MangoHud logs from the start with this in
`~/.config/MangoHud/MangoHud.conf` (Shift+F2 starts and stops it by hand):

```ini
output_folder=/home/you/mangologs
autostart_log=1
log_interval=100
```

Libre Panel looks in the folder MangoHud.conf names (else the home folder), or in the one
given in `[sensors.mangohud] folder = "..."`, for the newest log written in the last ten
seconds. The source needs no entry in `providers`: on Linux it is there by itself and reads
only while a theme shows `game.*`. `game.fps`, `game.frametime`, `game.low`,
`game.frametime_peak`, `game.app` (the program, from the log's name), `game.fps_trace` and the
round's figures (`game.fps_1low` ...) mean what they mean above; the lows and the fine rate are
those of MangoHud's samples (one every `log_interval` ms). There is no `game.limiter`.

On **Windows**, where [RivaTuner Statistics Server](https://www.guru3d.com/download/rtss-rivatuner-statistics-server-download/)
runs anyway (alone, or with MSI Afterburner), its frame rates are an alternative to
PresentMon's: *Settings → Sensors → Game frame rate from RTSS* (`rtss` in `providers`), off
by default. RTSS shares what it measures of the games it shows its overlay in, in a memory of
its own (`RTSSSharedMemoryV2`); Libre Panel reads it ten times a second while a theme shows
`game.*`, starts no program and needs no rights for it. The readings mean what PresentMon's
do; RTSS shares the time of each game's last frame, so the lows and the fine rate
(`game.fps_trace`) are those of the samples, and
there is no `game.limiter` (nor the round report's share of the round the GPU, the CPU or a
frame cap held it back): that needs what PresentMon sees of every frame. Sources are asked in
their order: with PresentMon before it (as switching it on puts it), PresentMon's readings come
first and RTSS's fill in where PresentMon has none (no rights for it); switched off, RTSS's
alone. To do without PresentMon: the Windows setup has a box for it (*PresentMon: frame rates
of games*, checked); left unchecked, the setup says first what will not work, then leaves it
out, and gives no membership in Performance Log Users, which only PresentMon needs. Running the
setup again with the box checked brings it back. Where it is installed, switching the source
off is enough: it is no program installed of its own but a file in the `tools` folder, and
Libre Panel never starts it then; `libre-panel system-setup --remove --perf-log-users`, as
administrator, takes the membership back from the next sign-in, and so does uninstalling
Libre Panel. RTSS needs none of it.

```toml
[sensors]
providers = ["load", "audio", "librehardwaremonitor", "presentmon", "rtss", "psutil"]
```

**Values from JSON** (`json.*`): what the address of a NAS, a router, a Proxmox host or a
second PC answers, or a file another program writes. Nothing to sign up for: the address is
asked as it is, every `update_s` seconds, in a thread of its own. With the source switched on,
*Settings → Sensors → Values from JSON* sets them up (a name, the address or file, the fields
and their units); headers stay as config.toml has them.

```toml
[sensors]
providers = ["load", "psutil", "json"]

[sensors.json]
update_s = 30

[[sensors.json.sources]]
name = "nas"
url = "http://192.168.1.10:61208/api/4/quicklook"
fields = { cpu = "cpu", temp = "sensors[0].value" }   # empty: every value it has
units = { cpu = "%", temp = "°C" }
# headers = { Authorization = "Bearer ..." }          # where the address wants one

[[sensors.json.sources]]
name = "room"
file = "C:/Data/room.json"
```

Each field is `json.<name>.<field>` (`json.nas.temp`), a number or a text (true and false as
1 and 0). A field's path goes into the answer by names and list places (`a.b[0].c`). Without
`fields` every value down to three levels is read, at most 100, named by its path
(`json.room.kitchen.temp`). Only `http://` and `https://` addresses; an answer is at most
1 MB. An address that does not answer is said once in the log, and its values stay for three
times `update_s`.

**The UPS** (`ups.*`), through [Network UPS Tools](https://networkupstools.org/): NUT's
server `upsd` says how the UPS stands to anyone on its port, on this PC, a NAS (Synology and
QNAP run one), a Raspberry Pi, or WinNUT on Windows. Nothing to sign up for:

```toml
[sensors]
providers = ["load", "psutil", "nut"]

[sensors.nut]
host = "127.0.0.1"     # where upsd runs; a NAS: its address (allow this PC in its settings)
port = 3493
ups = ""               # its name in ups.conf ("": the first upsd has)
update_s = 5
# username = "..."     # only where upsd wants one to read (upsd.users)
# password = "..."
```

The readings are `ups.charge` (%), `ups.runtime` (minutes), `ups.load` (%), `ups.power` (W,
as the UPS says, or its load of the nominal power), `ups.input` (V), `ups.on_battery` (1
while the mains is off) and `ups.status` ("On mains", "On battery", "Battery low"); the UPS
module shows them. A warning with `key = "ups.on_battery"` and `crit = 1` in the
[notices](#notices) turns the mains going off into an alarm on every panel.

**Dell's fans** (`fan.dell.*`, `temp.dell.*`, Windows): many Dell PCs show their fans to no
other program, LibreHardwareMonitor included. Where Dell Command | Monitor is installed
(Dell's own program for its PCs, from Dell's support site), Libre Panel reads the fans and
temperatures it reports, every `update_s` seconds, and names them as it does: its "Processor
Fan" is `fan.dell.processor_fan` (RPM), its "CPU Temperature" `temp.dell.cpu_temperature`
(°C), where every fan and temperature of a PC is; the names differ from PC to PC, and the log
says which there are (`dell: Dell Command | Monitor gives fan.dell.fan_speed_sensor_fan_cpu
(Fan Speed Sensor:FAN CPU), …`). Switch it on in *Settings → Sensors → Dell fans*, or name it
among the sources; a PC without Dell Command | Monitor is said once in the log. On many Dell
PCs it answers administrators only, and Libre Panel runs without those rights: there the
sensor service asks it for Libre Panel (it is set up with Libre Panel's setup, or with *Unlock
all sensors*), and the log says so. Tried on a Dell 3431, a 3240 USFF and an ECS1250 (issue
#54); on the 3431 and the 3240 USFF the setup of Dell Command | Monitor says the PC is not
supported, and it runs there all the same.

```toml
[sensors]
providers = ["load", "audio", "librehardwaremonitor", "presentmon", "psutil", "dell"]

[sensors.dell]
update_s = 2
```

Show these readings with the Dashboard module (`ha.sensor.living_room_temperature
= Living room`, one per line), a list, or any widget with a `sensor`.
`libre-panel sensors` lists what is there.

## Hardware names

`cpu.name`, `gpu.name` and `mem.name` are the names a theme can show for the
processor, the graphics card and the memory (the headings of SPUR Classic do).
Libre Panel finds them itself, once, when it starts: with no administrator
rights, no other program and nothing to install. The source is `hardware`, it is
always on and needs no place in `[sensors] providers`. It shortens the names for a
panel: "AMD Ryzen 5 7600 6-Core Processor" is "Ryzen 5 7600", "12th Gen
Intel(R) Core(TM) i7-12700K" is "Core i7-12700K", "NVIDIA GeForce RTX 4070" is
"GeForce RTX 4070". The maker, the marks (R) and (TM), "CPU", the clock, the
number of cores, the generation and "with Radeon Graphics" go.

| | Windows | Linux |
|---|---|---|
| `cpu.name` | the registry, where the processor gives its own name | `model name` in `/proc/cpuinfo`; on ARM the board or the chip it names ("Raspberry Pi 4 Model B") |
| `gpu.name` | the display adapters in the registry, the software and remote ones left out; the one with the most memory of its own: the card, not the chip in the processor | the cards in `/sys/class/drm`, named by the NVIDIA driver, by AMD's `amdgpu.ids` or by the system's `pci.ids`; a card of its own before the chip in the processor |
| `mem.name` | the memory modules in the firmware's SMBIOS table: "Kingston DDR5-5600 32 GB" | the same where `/sys/firmware/dmi/entries` may be read (usually only by root); else the size |

Where the modules cannot be read, `mem.name` is the size, "32 GB" (rounded up to a
size sold, so 15.4 GB that the system leaves visible is "16 GB"). A name that
cannot be found is no reading: the other sources' names (LibreHardwareMonitor
has `cpu.name` and `gpu.name`, tidied the same way) fill in, else a theme shows
its fallback. With several graphics cards, `gpu` under
`[sensors.librehardwaremonitor]` picks the card by its name here too.

The same table gives `mem.speed`, the speed the memory runs at in MT/s (5600 for
DDR5-5600; the slowest module's where they differ). Where the modules cannot be
read it is no reading, and a theme shows "--". The memory's temperature,
`mem.temp`, comes from LibreHardwareMonitor and needs what the processor's does
(see [Windows sensors](#windows-sensors-gpu-power-fans)).

**Your own names.** Text under `[hardware]` is the name, as you write it:

```toml
[hardware]
cpu_name = "Ryzen 5 7600"
memory_name = "Kingston Fury Beast DDR5-5600 2 x 16 GB"
gpu_name = ""                  # empty: the one found
```

A name is one line of at most 100 characters. It wins over every other source
(but with `--demo`, whose made-up names stay).
A changed `config.toml` is picked up while Libre Panel runs. The editor reads
and writes the names through `GET /api/hardware`, which answers
`{"cpu": {"detected": "Ryzen 5 7600", "custom": ""}, "gpu": {...},
"memory": {...}}`, and `POST /api/hardware` with any of `{"cpu": "text", "gpu":
"", "memory": "text"}` (an empty text gives the found name back). `POST`
answers like `GET`, refuses anything else with 400 and, like every request, needs the
access token in the header `X-Libre-Panel` ([Running in the
background](BACKGROUND.md#who-can-talk-to-the-app)). `GET /api/hardware?refresh=1` asks the computer again
(a card was changed while Libre Panel ran); Libre Panel asks once per start otherwise.

**The fans' names.** A mainboard wires its fan headers its own way, so a theme does
not name them itself: it shows each fan's name (`{label}`), and the name comes from
here. A name of your own (*Settings → Sensors → Fan names*, which shows each fan's
speed now, so one can tell them apart) is kept by the key of the fan's speed:

```toml
[[hardware.fans]]
sensor = "fan.lpc.fan_1"
name = "Intake"
```

Without one a fan goes by the name FanControl gives it (Windows; Libre Panel reads its
`userConfig.json`, where the cooling analysis finds it, or at `fancontrol` under
`[services.cooling]`), else by the sensor's own ("Fan #1"). `GET /api/hardware` lists
the fans as `"fans": [{"key", "detected", "custom", "value"}]` (`value`: the speed now,
or `null`), and `POST /api/hardware` takes `{"fans": {"fan.lpc.fan_1": "Intake"}}` (an
empty text gives the detected name back).

**How the fans turn.** Where a theme leaves a fan's look to you (`"look": "auto"`, as the
built-in themes do), the rotor is the one you choose in *Settings → Sensors → How the fans
turn*, for all fans or for one: `noctua-g2` (Noctua's NF-A12x25 / NF-A14x25 G2, the
default), `noctua-a12x25` (the first NF-A12x25), `noctua-a14` (the first 140 mm, NF-A14) or
`libre` (Libre Panel's own), in the theme's colours or the look's own (`own`: Noctua's
brown and beige):

```toml
[hardware]
fan_look = "noctua-a12x25"
fan_paint = "own"

[[hardware.fans]]
sensor = "fan.lpc.fan_2"
look = "noctua-a14"   # this one is a 140 mm fan
```

`GET /api/hardware` says them as `"fan_look": {"look", "paint", "looks"}` and each fan's
`look` and `paint` ("": as all fans); `POST /api/hardware` takes `fan_look`, `fan_paint`,
`fan_looks` and `fan_paints` (the last two by sensor), and `GET /api/fan-look?look=libre&paint=own`
is a picture of a look.

**Where it can be wrong.** Windows can keep the entry of a graphics card that was
taken out (Device Manager shows it under *Show hidden devices*); if that card had
more memory, it may be the one named. Some firmware tells no speed or no maker for
its memory, and then the name has none. Set the name yourself in these cases.

**The names are yours.** They stay on your computer: Libre Panel does not write
them to the log, and the report of `libre-panel doctor` has none. `libre-panel
sensors` lists every reading, these three too; leave them out when you paste its
output into an issue.

## Services and modes

Services are helpers that run beside the panel: Libre Panel's own
([below](#built-in-services)) and those of plugins. They are off until you
list them; each can have its own options table. A mode changes the frame
rate and optionally the theme while a service keeps it switched on. Details
are in [Plugins](PLUGINS.md).

```toml
[services]
enabled = ["gamemode"]

[services.gamemode]
poll_s = 1.0

[modes.game]
fps = 30
theme = "slate"
```

## Built-in services

Libre Panel brings a few services of its own (no plugin needed). Each is off
until `[services] enabled` lists it, and takes its settings from a table with
its name. `libre-panel plugins` lists them as "built in".

```toml
[services]
enabled = ["notices"]
```

### Notices

Short messages on the panel for what happens around it. The theme decides how
they look (the card, or the band after SPUR II: `"toast": {"style": "band"}`)
and which kinds it shows (`"toast": {"off": ["music"]}`). A screen that shows
the volume or what plays itself (one that reads `audio.volume` or `media.title`)
leaves that band out by itself: it would only cover them.

| Kind | When | The message |
|---|---|---|
| `volume` | the volume has moved by at least 1 since the last message, or is muted or unmuted; the value the service starts with is no change | the level with a bar, or "Muted" |
| `music` | a new track starts playing; not a pause, a resume, or the track that was playing at the start | title and artist, with the cover and the icon of the player when a source brings them |
| `warning` | a sensor reaches a limit you set | "CPU temperature 92 °C", in the theme's warning colour at `warn` and its critical one at `crit` |
| `microphone` | the default microphone is muted, or turned on again; the state the service starts with is no change | "Microphone muted", "Microphone on" |
| `appointment` | an appointment of the [calendars](#more-sensor-sources) begins within `appointments` minutes (once each; not a day-long one) | "In 10 min: Dentist", with its time |
| `panel` | the panel is back from a restart that cleared a hung video decoder (not from a replug) | "Panel restarted 21:05" |

```toml
[services.notices]
volume = true          # the volume; needs "audio" in [sensors] providers (the default has it)
volume_look = ""       # how the volume shows on every screen: "bar", "levels", "ring", "big",
                       # or "" for the theme's notice style
music = true           # a new track
microphone = true      # muted or on again; needs "audio" in [sensors] providers
appointments = 10      # minutes before an appointment begins (0: none); needs "calendar"
restarted = true       # "Panel restarted"
quiet_s = 120          # warnings: the same sensor is not told again within this time
alarm = true           # a crit limit reached: a red edge on every panel, and the panels
                       # beside the first show their alarm_theme

[[services.notices.warnings]]
key = "cpu.temp"       # any reading, see: libre-panel sensors
warn = 80              # a message at this value (optional if crit is set)
crit = 90              # a stronger one at this value
# name = "CPU"         # the text before the value (default: the reading's name)
# max = 100            # the value a full bar stands for (percentages need none)
# icon = "cpu"         # one of the built-in icons (default: from the key)

[[services.notices.warnings]]
key = "gpu.temp"
crit = 85
```

- A warning is told when the value reaches a limit and not again until it has
  been below `warn` (below `crit` when there is no `warn`) in between, and
  never twice within `quiet_s`. A worse level (`crit` after `warn`) is told
  at once, also in the quiet time. A sensor that is past its limit when the
  service starts is told too.
- A sensor at its `crit` limit is also an **alarm**: every panel's edge pulses red for three
  seconds (it stays still on a calm panel), and the panels of `[[panels]]` show their
  `alarm_theme` until the value has been below the limit for ten seconds. Themes can read it
  too: `alarm` is 1 while it lasts and 0 else, `alarm.text` says which sensor ("CPU
  temperature 93 °C"), for a widget with `needs = "alarm=1"`. `alarm = false` leaves it out.
- Notices look at every new reading, that is every `refresh_ms` of the theme.
  The volume is looked at on every frame it moves in, too, so its message comes
  within a frame or two of the volume key, whatever `refresh_ms` is.
- While the service runs, the sources it needs run too, although no theme shows
  them: what is playing (`media.*`), the volume (`audio.*`) and the warned
  sensors. They cost what they cost otherwise (a player is asked once a
  second); switch off `volume` or `music` to save that.
- `volume_look` draws the volume in the same look on every screen, whatever the theme's
  notice style (the other notices keep it): `bar`, a slim bar along the bottom edge; `levels`,
  bars that rise as on a mixer; `ring`, a ring that fills with the number in it; `big`, a
  large number in the middle. The app sets it in *Look → Notices → Volume* and on *Start*
  (*Show the volume*), where each is tried on the picture first.
- Texts follow the language setting. Each notice has its own `key`, so the
  same one again (the volume while it turns) changes in place instead of
  coming again.

### Timer

Minutes counted down on the panel, with a notice when they are up. With `break_minutes`
focus and break take turns: when the focus time is up the break begins by itself, and after
the break the next focus waits to be started. A [keyboard shortcut](#keyboard-shortcuts)
starts and pauses it (`timer`) and sets it back (`timer_reset`); so do the buttons on its
card in *Settings → Game mode and more*. The Timer module shows it.

```toml
[services]
enabled = ["notices", "timer"]

[services.timer]
minutes = 25
break_minutes = 5      # 0: no break, a plain timer
notice = true          # "Time is up", "Time for a break", "The break is over"
```

| Reading | |
|---|---|
| `timer.left`, `timer.text` | the time left, in seconds and as `24:13` |
| `timer.running` | 1 while it runs |
| `timer.share` | how much of the time has passed, 0 to 1 (the module's ring) |
| `timer.phase` | "Timer", or "Focus" and "Break" |
| `timer.rounds` | the focus times finished since the service started |

### Power use

The watts the PC draws, and the energy of today and of this month with what it costs. The
watts are those of the sensors (`cpu.power` and `gpu.power`: LibreHardwareMonitor on
Windows, the `linux` source) and `rest_w` for the rest of the PC: the mainboard, drives,
fans and what the power supply loses, some 40 to 80 W. It is an estimate; only a meter at
the socket knows. The Power use module shows it.

```toml
[services.power]
sensors = ["cpu.power", "gpu.power"]
rest_w = 50
price = 0.30           # per kWh; 0: no cost
currency = "€"
```

`power.watts`, `power.today` and `power.month` (kWh), with a price `power.today.cost` and
`power.month.cost`. The totals are kept in the service's folder (`plugins-data/power/`) every
minute and when it stops, so a restart loses nothing; a new day and a new month begin at
zero, and time the PC sleeps is not counted. Where the [memory](#memory-and-round-report) runs and the totals
are made of `cpu.power` and `gpu.power` (as they are unless `sensors` names others), they
start from what it recorded of today and of this month where that is more, as *Status →
History* adds them up: so "this month" is the month from its first day, also for the time
the count did not run.

### Waveshare USB monitor (experimental)

Sends the readings to a Waveshare USB monitor, which shows them in the themes on its own card
(docs/HARDWARE.md). The display's themes name their values with the keys of Waveshare's
program: `Cpu_Temp` and `Cpu温度` both get `cpu.temp`, `Cpu_Freq` the processor's load (so
Waveshare named it), `Gpu_Usedata` the graphics memory in MB, `Download_Speed` and
`Upload_Speed` KB/s, `Cpu_Fan` and `Pump_Fan` the first fan whose name says `cpu` or
`pump`, `Partition_Usage_0` to `_7` the drives `disk.1` to `disk.8`, `time`, `date` and
`week` the clock; a value Libre Panel does not have is not sent.

```toml
[services.waveshare]
port = ""              # "": the display is looked for; else "COM5", "/dev/ttyACM0"
brightness = 0         # 1-100 sets it; 0 leaves it as it is
flip = ""              # "": as it is; "normal" or "upside-down"
units = false          # the values with their units ("75%", "2934RPM")
theme = ""             # "": the theme the display shows; else one of its card's themes
rotate = []            # themes of the card shown in turn, at random
rotate_min = 0.0       # minutes for each of them; 0: no turns
every_s = 1.0
```

The brightness in percent goes to the display on its own scale of 0 to 255, as Waveshare's
program sends it, so 100 is as bright as there. The weekday goes short (`Mon`, in the app's
language), with `year`, `month` and `day` beside `date`; `units` adds the units as Waveshare's
program writes them, for themes made for that.

`theme` and `rotate` take the themes on the display's card, by their paths there
(`/data/theme/480x480/021-astronaut.Theme`); the service's options list them by name once the
display answered. With `rotate` and `rotate_min`, a theme of the list at random takes the place
of the one shown every `rotate_min` minutes, never the same twice in a row. Each theme brings
its own orientation, which the display takes on as it loads it: `flip` keeps the picture as
set through every switch.

Nothing is written on the display's card: Libre Panel has none of its commands that write
or delete there.

### Light ring

Lights the ring of 60 LEDs around Lian Li's Universal Screen 8.8" (docs/HARDWARE.md); the
same as *Settings → Game mode and more → Light ring*.

```toml
[services.lightring]
mode = "rainbow"       # "off", "color", "breathing", "rainbow", "spin" or "reading"
color = "#3C8CFF"      # the colour of "color", "breathing" and "spin"
brightness = 100       # 0-100 %
speed = 50             # 0-100 %: how fast "breathing", "rainbow" and "spin" move
reverse = false        # "rainbow" and "spin" the other way round
reading = "cpu.temp"   # the reading of "reading": green at low, red at high
low = 40.0
high = 85.0
dark_on_quit = false   # dark when Libre Panel quits; else the ring keeps its last colours
```

An unknown `mode` is the rainbow and a `color` that is not `#RRGGBB` is the default, each said
once in the log; `low` and `high` given the wrong way round are taken the right way round.

### AI activity

What Claude Code and Codex do on this PC: working, waiting for you (a question, a
permission), idle or not running; the tool at work, the model, and how much
of the plan's limits of five hours and of the week is used. The AI activity module shows it,
with a sign of its own for each state (no maker's logo); where one of them does not run, the
other alone. Lumen's card slot brings it in by itself while one works or waits for you, and two
themes are made for it, each for the 8.8" and 9.2" bars and the 12.3" panel, under *All
themes*: Agents (Claude Code and Codex side by side) and Agents Claude (Claude Code alone,
with how full its context is).

Switch it on in *Settings → Game mode and more → AI activity*, then *Set up* each program there. The app
shows what it adds before it writes it:

- **Claude Code**: hooks in `~/.claude/settings.json` (on Windows in
  `%USERPROFILE%\.claude\settings.json`) for when a session starts and ends, a prompt, a
  tool, a permission, a notice, compacting and the end of a turn; and if you like, and it has
  none of its own, its status line, which brings the plan's usage while a session runs.
- **Codex**: the same hooks but for the notice and the session's end, in
  `~/.codex/hooks.json` (or in `CODEX_HOME`). Codex asks you once to trust them.

Each hook is a `curl` (`curl.exe` on Windows) that hands the event to Libre Panel on
`127.0.0.1`, with a key of its own kept in `ai.json` beside config.toml. It runs beside the
program and does nothing when Libre Panel is not running. A copy of the file as it was is kept
beside it (`settings.json.libre-panel.bak`, once: the first copy is yours); *Remove* takes out
only Libre Panel's entries, those that call `/api/ai/`. The card says when each program last
reported. These hooks bring the sessions on this PC (in a terminal, an editor or the desktop
app); Claude Code's sessions in the cloud cannot reach it ([below](#claude-code-in-the-cloud)).
Where Libre Panel had to take another port (its own was taken when it started), the card says so and sets the hooks up again
with a click.

```toml
[services]
enabled = ["agents"]

[services.agents]
claude_usage = true   # ask Claude Code for the plan's usage every three minutes
codex_usage = true    # ask Codex's app-server every minute
task = true           # show what the session is called (ai.<agent>.task)
notice = false        # a notice on the panel when a session begins to wait for you
local_server = ""     # a model server of your own: http://192.168.1.20:8080 (llama.cpp's)
                      # or http://localhost:11434 (Ollama); "" for none
```

While a theme shows `ai.*`, the service asks the programs themselves for the plan's usage, also
without a terminal open: Claude Code (2.1.293 and later) answers a usage request that sends
no message to the model and keeps no session; Codex's `app-server` tells its limits and the
tokens of the day. One program at a time, and after a failure only every 15 minutes. Libre
Panel sends nothing off this PC; the programs ask their own servers with your sign-in.
Claude Code's status line brings the usage too, but only while it runs in a terminal (the
desktop app and editors show no status line). The card in Settings says where the usage last
came from and how long ago, or why none came: no `claude` program on the PATH to ask, a Claude
Code too old to be asked (`claude update`), signed out, or an account without the plan's
limits (an API key).

The readings, for `claude` and `codex`: `ai.<agent>.state` (`working`, `waiting`, `idle`,
`off`), `.busy` (2 waiting for you, 1 working, 0 idle, -1 off: for colours and conditions),
`.tool`, `.task` (the session's name, where it carries one, never the prompt; Claude Code may
name a session after its first prompt, so with `task = false` it reads nothing), `.since`
(seconds in the state), `.sessions`,
`.model`, `.context` (% of the context window), `.cost` ($ of the session, Claude Code's estimate), `.five_hour` and `.week` (% of the
plan's limits used), each with `_reset` (seconds until the window begins anew; show it with
`{value:duration}`) and `_age` (seconds since it was read), Claude Code's `.cost_today` (what
its sessions cost today by their status lines, an estimate: each session's cost since its last
status line, from midnight on, added up; a session Libre Panel meets later counts in full) and
Codex's `.tokens_today` and `.tokens_week`. The sessions one by one, as many as three, the one
that counts first (waiting for you before working before idle, then the one that came to it
last): `.s1.state` to `.s3.state`, with `.task` and `.since`. A widget can show a part
only in a state: `"needs": "ai.claude.state=waiting"`. The AI card of Claude Code alone lists
its other sessions where it has room under the plan's limits (the 12.3"), and shows *Today $…*
at the right of its name.

With `notice` on, a notice comes on the panel when a session begins to wait for your answer
(a question, a permission): what the session is called where `task` is on, else *Waiting for
you*. A theme that shows `ai.*` itself leaves it out, as one that shows what plays leaves out
the notice of a new track.

#### A model server of your own

With `local_server` set (in *Settings → Game mode and more → AI activity*: *Model server*), a
model that runs on this PC or another of the network is the board's third agent, `local`:
llama.cpp's server (`llama-server`) or Ollama. While a theme shows `ai.local.*`, the service
asks it every two seconds, a few GETs and nothing else sent; it says in the log once when it
stops answering, and when it answers again.

- **llama.cpp**: its slots (`/slots`) are the sessions, each working or idle, with the model
  it serves. The tokens of each task it saw (the prompt's and those it made) add up to
  `ai.local.tokens_today`. A server started with `--no-slots` says only that it runs: idle,
  with its model.
- **Ollama**: the model it holds (`/api/ps`); it does not say whether it works, so it is idle
  while it holds one.

A server that holds no model, loads one or does not answer is `off`. The readings are those of
the other agents where the server tells them: `ai.local.state` (`working`, `idle`, `off`),
`.busy`, `.tool` (the model, while it works), `.model`, `.since`, `.sessions`, `.tokens_today`,
`.s1.state` to `.s3.state` with `.task` (the slot) and `.since`, and `.server` (`llama.cpp` or
`Ollama`). The AI activity module shows it with `agent = "local"`: its sign and state, the
model, the tokens of the day, and its other slots where there is room.

#### Claude Code in the cloud

Not shown: its sessions on claude.ai/code run on a machine that cannot reach this PC. From
0.7.4 to 0.8.1rc1 they came by a relay (an ntfy topic) that did not work reliably, and a topic
that whoever knows its address can read was a risk not worth it: it is gone. An old
config.toml's `cloud` and `cloud_token` under `[services.agents]` are let be (never read, nothing
of them in the log) and go from the file with the next setting written; take the setup script
out of the cloud environment too.

### Game mode

The panel changes by itself when you play: it switches to the mode `game`
(its own frame rate and theme, `[modes.game]`) with an entrance that shows the
game's logo, and back a few seconds after you quit.

```toml
[services]
enabled = ["game"]

[services.game]
programs = ["emulator.exe = Retro Games", "othergame.exe"]  # programs that are games
steam = true           # and any game installed through Steam
# steam_path = ""      # where Steam is, if Libre Panel does not find it
launchers = true       # and the games of Epic, GOG, Ubisoft Connect, EA app, Battle.net,
                       # Rockstar, Amazon, the Xbox app, Heroic and Lutris
# folders = ["D:\\Games", "C:\\Portable\\Doom"]  # games from no launcher
# ignore = ["Wallpaper Engine"]  # games and tools in a library or folder that never count
automatic = true       # switch by itself when a game runs
force = false          # game mode on, game or not (to try the screens)
entrance = true        # the entrance; false: a "Game mode" message and the theme's transition
logo = true            # the game's logo (Steam's cache) in the entrance and on screens
linger_s = 6           # the mode stays this long after the game's program ended
poll_s = 2             # how often to look for a game (0.25 to 60)

[modes.game]
fps = 30               # frames per second while the mode is on (a video panel: 24 if not set)
theme = "slate"        # optional: another theme
```

A video panel runs at 24 frames a second at most in game mode unless `fps` says otherwise (its
own rate, `[video] fps`, outside it): hardly fewer frames than the default 25, half as many as
50, while the game wants the processor.

- **What is a game.** A program in `programs` (its file name, case does not
  matter; `name = A Better Name` sets the name to show), and with `steam` any
  program of a game installed through Steam. Steam's libraries are found
  from its own files (`libraryfolders.vdf`, `appmanifest_*.acf`), on Windows,
  Linux (also Flatpak and Snap). Tools in a library, such as Proton,
  the Steam Linux Runtime or SteamVR, are not games; `ignore` adds more.
  Windows programs under Wine and Proton are found by the folder they work in.
- **Other launchers.** With `launchers`, any program of a game that another
  launcher installed counts the same way, read from the launcher's own list
  (only read, every two minutes): Epic's manifests in ProgramData; the list of
  installed programs for GOG (without DLC), the EA app (without the app and its
  anti-cheat), Battle.net and the Rockstar Games Launcher; Ubisoft Connect's key
  in the registry; Amazon Games' database; the folder `XboxGames` the Xbox app
  installs to on a drive; Heroic's lists of its Epic, GOG and Amazon games
  (Linux, also Flatpak, and Windows) and Lutris's database (Linux, also
  Flatpak; its Steam games are Steam's). A game is named as its launcher names
  it. The formats are those Playnite's library extensions, Heroic and Lutris
  read.
- **Game folders.** For games from no launcher (portable ones, a store without
  a launcher), `folders` names their folders: a folder with programs in it
  (`.exe`, `.x86_64`, `.sh`, …) is a game of its own, named after its folder;
  any other holds a game in each of its folders (`D:\Games\Celeste`,
  `D:\Games\Hollow Knight`). A single program is a game through `programs`.
  A folder that would make half the computer a game (a drive, Program Files,
  your home) is never taken.
- **The window in front.** On Windows a game of Steam, another launcher or a
  game folder counts only once its window has been in front, because a library
  also holds programs that run all day (a wallpaper, a launcher's helper). Where
  Libre Panel cannot tell which window is in front (Linux), a running program of
  such a game is enough.
- **The beginning.** The service shows the name (`game.name`) and the logo
  (`game.logo`, an image: `"src": "@game.logo"` in an image widget) to the
  screens, then switches. While the game runs it says each second how long it
  has been played (`game.time`, from when its program started: Arena shows it
  beside the clock). The logo comes from Steam's picture cache, cut out
  and not scaled, or the game's header picture; a program that is not a Steam
  game shows its name in big letters. The switch waits for the next reading
  (at most a second) so that the first game screen already has the logo.
- **The end.** When the program has been gone for `linger_s` seconds the mode
  ends with the entrance for the end. Games restart while they are set up and
  launchers swap their process, so the mode does not follow every flicker. The
  name goes, the logo stays until the next game (or until the service stops): the
  round report that follows shows it beside the name.
- **Without the entrance** (`entrance = false`) the switch uses the
  `transition` of `config.toml`, and a message says "Game mode" (and "Game
  ended"), so the theme's toast style draws it.
- `force = true` keeps the mode on, which is how to try the game screens;
  `automatic = false` with `force = false` does nothing. A game that runs
  while `force` is on is named.
- The frame rate of the game (`game.fps` and the other `game.*` readings) comes
  from the `presentmon` source, which is a separate setting
  ([above](#more-sensor-sources)). While this service is on it keeps PresentMon
  running, ready before the game starts, and tells it which program is the game.

### Autopilot

Picks the theme that fits what you are doing: the album theme while music
plays, a big clock at night, a load display while the machine is busy. It
follows rules, and when none holds, the theme of `config.toml` shows. The
autopilot never writes your configuration.

```toml
[services]
enabled = ["autopilot"]

[services.autopilot]
hold_s = 8             # a new choice must hold this long before the panel follows
min_s = 20             # a theme then stays at least this long
quiet_after_boot_s = 240   # right after the system started the load counts for nothing
# transition = "tube"  # how the theme changes ("" is the transition of config.toml)

[[services.autopilot.rules]]     # checked from the top: the first that holds wins
name = "Music"
theme = "studio"
when = { music = true }

[[services.autopilot.rules]]
name = "Call"
theme = "slate"
when = { microphone = true }
immediate = true       # no minimum time for this one
hold_s = 2             # and its own hold time

[[services.autopilot.rules]]
name = "Busy"
theme = "column"
when = { cpu_over = 80, for_s = 30 }   # the mean load over 30 s

[[services.autopilot.rules]]
name = "Editor"
theme = "orbit"
when = { apps = ["code.exe", "devenv.exe"] }

[[services.autopilot.rules]]
name = "Night"
theme = "pico"
when = { time = "22:00-06:30" }        # may cross midnight
enabled = false        # kept, but not checked (a rule's switch on the page)
```

- **Conditions** (all of a rule's must hold, a rule needs at least one):

  | Condition | Holds when |
  |---|---|
  | `music = true` | something is playing (`media.state` is "Playing") |
  | `microphone = true` | a program is recording (Windows; elsewhere never) |
  | `cpu_over = 80`, `gpu_over = 80` | the mean load over `for_s` seconds (20 by default) is at least that; it counts once four fifths of the window has been seen, so a peak at the start is no load |
  | `apps = ["a.exe"]` | one of these programs is in front (Windows; where Libre Panel cannot tell, one of them runs). Case does not matter |
  | `time = "22:00-06:30"` | the local time is in the window, start included, end not |

  `music = false` and `microphone = false` hold when there is none. A rule
  with no condition, or with one that is not on this list, never holds; it is
  reported in the log and left out.
- **A theme that is not installed** makes its rule be skipped, with one line in
  the log; it is used as soon as it is there.
- **`enabled = false`** keeps a rule in the file and leaves it out of the checks, as its
  switch on the autopilot's page does; without the key a rule is on.
- **Game mode.** While a mode such as `game` is on, the autopilot rests: its
  choice stays and shows again right after the game, and a change in the
  meantime must hold afresh. A service that asks for a theme with a higher
  priority (a report) goes first.
- **Cost.** The load rules keep the CPU and GPU load sources running (`cpu.load`,
  `gpu.load`; the `load` source is the one that reads them ten times a second);
  a music rule keeps the media source running; `microphone` and `apps` look at
  the system once a second (the list of programs every two seconds).
- Rules are read when the service starts: change `config.toml` and it restarts
  by itself.
- **In the app.** *Settings → Game mode and more*, *Edit* under the autopilot, opens the
  page that edits these rules and the settings above, switches the service on
  and off, and shows which rule holds and what the
  autopilot sees (music, microphone, the program in front, the loads). Saving
  writes the `[[services.autopilot.rules]]` blocks and the keys that changed into
  `config.toml`; the rest of the file stays as it is, but comments inside the
  rules do not survive a save.

### Devices

Short messages when a drive, a USB device or a game controller comes or goes,
when a controller's battery runs low, when a drive is nearly full and when an
SSD runs hot. Windows only: elsewhere the service starts, says so in the log
and does nothing.

```toml
[services]
enabled = ["devices"]

[services.devices]
drives = true          # removable drives, and drives on a USB, SD or MMC bus
usb = true             # USB devices that plug in directly: phones, adapters, ...
controllers = true     # game controllers (Xbox and compatible), with their battery
storage = true         # free space and SSD temperature of the fixed drives, every minute
# usb_ignore = ["1a86:7523"]  # USB devices to say nothing about, as VID:PID
min_free_gb = 25       # "nearly full" below this much free space, or below...
min_free_percent = 5   # ...this share of the drive, whichever is more
# ssd_warn_c = 70      # "hot" from this temperature (default: the drive's own limit, else 70)
```

| What | When | The message |
|---|---|---|
| a drive | a removable drive, or a drive on a USB, SD or MMC bus, comes or goes | "USB Flash Drive · 20 GB free of 30 GB", titled "USB drive E:", with a bar for how full it is |
| a controller | it connects, disconnects, or its battery runs low | "Connected · Battery full", "Disconnected", or "Battery low" (a warning), titled "Controller · player 1" |
| a USB device | one that is no hub, no storage and no Xbox controller comes or goes | its name; a phone shows a phone and its maker |
| a full drive | free space falls below the limit | "Only 20 GB free" with a bar; an error when less than a third of the limit is left |
| a hot SSD | a fixed drive reaches its temperature limit | "88 °C · limit 70 °C" with a bar; an error from the drive's critical temperature |

Drives, controllers and USB devices are messages of the kind `device`
(`"toast": {"off": ["device"]}` switches them off in a theme), and each has a
drawn icon (`stick`, `gamepad`, `phone`, `usb`). Full drives and hot SSDs are
warnings like those of the notices service (kind `warning`).

- **Only changes.** What is plugged in when the service starts is no news, so a
  controller that has been connected for hours does not pop up at every start.
  Four changes at once (the computer woke up, a hub reset) are taken in
  silently too. A controller is told once it has stood there a moment, and one
  that comes and goes at once is not told at all.
- **One message for a stick.** A USB stick is a drive and a USB device; it is
  told once, as a drive. Hubs, mass storage and Xbox controllers are not told as
  USB devices, and neither is any panel Libre Panel drives: its own USB device
  never makes a message (`usb_ignore` adds more).
- **When it looks.** Windows reports every device that comes or goes and the
  service looks at once; a look every ten seconds catches what was missed, and
  where Windows does not report (before Windows 8) it looks every two seconds.
  Controllers' batteries and the storage (once a minute) are looked at on a
  clock. The first look at the storage can already find a full drive; that is
  told once.
- **Told once.** A full drive is told again only after its free space has risen
  more than 20 % above the limit; a hot SSD only after it has been 5 °C below
  its limit, or when it gets worse (from "hot" to critical). A battery is told
  when it reaches "low" and not again until it was "medium" or "full" in between.
- **It only looks.** A drive is asked with no access rights at all, so nothing is
  read off the disk; USB devices are read from the system's own list and never
  opened; nothing is written, and nothing is sent anywhere.

### Downloads

Notes what is downloading: a game or an update that Steam loads, and a file
that a browser saves in your Downloads folder. It publishes the download that
matters most, with its progress, speed and the time left, for a screen that
draws a download card ([Plugins](PLUGINS.md#the-downloads-state)); a theme's
`downloads` widget and its `download` and `netcard` modules are such cards
([Themes](THEMES.md#downloads)). The service shows nothing by itself. Nothing is written and nothing is sent.

```toml
[services]
enabled = ["downloads"]

[services.downloads]
min_mb = 50          # smaller downloads are not shown
steam = true         # Steam's games and updates
browser = true       # the part files of browsers in the Downloads folder
# steam_path = ""    # Steam's folder, if Libre Panel does not find it
# folder = ""        # the Downloads folder, if it is not the system's
```

- **Steam** is read from its own files, only read: `logs/content_log.txt` (what
  it does with an app: preparing, downloading, installing, and how big it is)
  and the app's `appmanifest_<id>.acf` in the libraries (its name and how much
  is loaded). Steam gives a speed in its log only once a minute, so the speed
  is the network's download (`net.down`, from the `psutil` source; it is all
  that the PC loads, and without it a Steam download has an amount but no
  speed); where the manifest stands
  still although data flows, the amount loaded is worked out from the speed and
  the state says so (`estimated`). Steam is found as the [`game`](#game-mode)
  service finds it, and `steam_path` works as there.
- **Browsers**: the part files `.crdownload` (Chrome, Edge, Brave and the other
  Chromium browsers), `.part` (Firefox) and `.partial` in the Downloads folder:
  on Windows the folder the shell names (it may have been moved), on Linux what
  `xdg-user-dir DOWNLOAD` says, otherwise `Downloads` in your home folder. How a
  file grows gives the amount and the speed. How big the whole will be is
  written only in the browser's history, and **the browser's history is never
  read**, as it holds everything you looked at: a browser download has no time
  left. Libre Panel lists the folder and asks for the size of the part files;
  no file in it is opened.
- **What counts.** Nothing below `min_mb` megabytes; a download of unknown size
  counts once it has run for 5 s at more than 1 MB/s. When it is finished it
  stays for a few seconds as "done", then the panel goes back to what it showed.
- **Data.** The name of the game or of the file is in the state, so that a card
  can show it; the state lives in memory and on the panel only. Nothing is
  written to a file or to the log, and nothing leaves the PC.
- The options are read when the service starts: change `config.toml` and it
  restarts by itself.

### Memory and round report

Keeps what happens at the desk over weeks and months, in a database on this
computer, and shows a round report when a game ends: the round against your
last rounds of the same program. Nothing is sent anywhere.

*Status → History* in the app shows what it kept: the temperature, the load and the power of
the CPU and the GPU over 24 hours, 7 days or 30 days (the time in games behind
them, gaps where the PC was off), what that came to, the games played most and the
last rounds. *Keep as a picture* beside a round with frame rates makes its round report
again, as the panel shows it (the report page's theme, in its version for the panel), in a
picture of the panel, saves it in your Pictures folder (in `Libre Panel` there; where the
system names none, `Pictures` or `Documents` in your home folder) and opens that folder. Where
the memory is off, *History* says so and switches it on.

```toml
[services]
enabled = ["game", "memory"]

[services.memory]
keep_days = 730        # minutes and games are kept this long (0: for ever)
cooling = true         # also the cooling state and FanControl's settings
cooling_days = 180     # the cooling state is kept this long (0: for ever)
music = true           # how long music plays, never what; asks the media source
# temperatures = ["temp.board.system", "temp.nvme.*"]   # more readings for the cooling state
report = true          # a round report when a game ends
report_minutes = 3     # only for rounds at least this long, and with frame rates
report_compare = 10    # against the last this many rounds of the same program
report_seconds = 30    # how long it stays on the panel
report_theme = "round-report"   # "": no theme, only the data for a screen of a plugin
report_transition = "tube"      # "" is the transition of config.toml
fps_levels = [60, 90, 120, 144, 165]   # the frame-rate ranges of the report's chart
# fancontrol = ""      # FanControl's userConfig.json, if Libre Panel does not find it
# database = ""        # where the file lies (default: the service's folder)
```

| Table | What it holds |
|---|---|
| `minutes` | a row a minute: the means, and the highest values of temperature and power, of the load, clocks, memory, network and volume; the frame rate in a game; how long music played; the outside temperature (with the weather on); each fan's speed |
| `sessions` | a row per game, written every minute while it is played and again when it ends: the game's name and its program, how long, the frame rates (mean, the 1 % quantile, the 1 % low), what every frame came to (the mean rate, the 1 % and 0.1 % lows, the mean and the longest frame time), how long at which frame rate, how long the CPU, the GPU or a frame limit held it back, the highest temperatures, power (the PC's too, with the [power service](#power-use)) and video memory, and the course of the CPU's and the GPU's temperature (60 to 120 points, each the mean of as many seconds, however long the round). A file of an older version gets the new columns when the service opens it; its rounds have none of those numbers |
| `cooling` | the cooling state whenever it moves: temperatures, power and load, each fan's speed and duty, and what each FanControl curve reads. At least 12 s apart (5 s in a game) and at least one a minute, so that a longer gap means the service did not run |
| `fancontrol` | every change to FanControl's curves and fans, with the time (FanControl's file is only read, never written) |
| `meta` | the names of the CPU, the GPU and the temperature sensors as the readings give them ("GPU Core"), noted with `cooling` on, so that the [cooling analysis](#cooling-analysis) can speak of them by name |

- **Where, and what stays out.** The file is `memory.db` in
  `plugins-data/memory/` of the settings folder; it is a plain SQLite file that
  you can open, copy or delete (stop the service first to start afresh). No
  title of a track, no window title and no file name is read, so none can be
  kept: music is only how long it played, and of a game only its name and its
  program's file name (`spacegame`). It takes about 0.3 MB a day for the minutes
  and half a megabyte to a megabyte for the cooling state; the defaults keep up
  to a few hundred MB.
- **Names of readings.** Everything comes from the readings of the panel
  (`cpu.temp`, `gpu.power`, `fan.*`, `game.fps` ...), whichever source
  supplies them; what a PC does not have is left empty. The duty of a fan
  (how hard FanControl drives it) and the temperature a curve reads come from
  LibreHardwareMonitor's outputs and FanControl's file, so Windows. On Linux the
  fan speeds are recorded, no duty.
- **Games** are those the [`game` service](#game-mode) finds (`game.name`);
  without it only minutes and the cooling state are kept. Frame rates need the
  `presentmon` source ([above](#more-sensor-sources)): a game without them is
  kept, but has no report. A game ends when its name goes, so a game that
  restarts within the service's `linger_s` is one round.
- **While a game is played** the service publishes what the round has come to so
  far, once a second: `session.time`, `session.fps`, the share of the time at each
  frame rate (`session.level.<n>`) and the highest values since it began
  (`session.cpu_temp_max` ...; the list is in [Plugins](PLUGINS.md#the-round-under-way)).
  A screen of one's own for a game can show them.
- **The report.** When a round that lasted `report_minutes` and had frame rates
  ends, the report is built from the file: this round against the mean of the
  last `report_compare` rounds of the same program that were long enough too
  (compared by the game's name where the program is not known). It shows the
  theme for `report_seconds`, ahead of an autopilot's choice and of the music
  and idle pages; a new game ends it at once, and a round that ends because Libre
  Panel quits has none. `round-report` is Libre Panel's report for 8.8" and 9.2" bars
  (with versions for the 12.3", the 5.2", 480×480 and a bar on end), in four cards: the round
  with what all its frames came to (the 1 % and 0.1 % lows, the mean and the longest frame
  time), the share of each frame rate and who held it down, the CPU's and the GPU's
  temperature over the round, and the highest values with the PC's power where the
  [power service](#power-use) runs; the game's logo (the one the [`game` service](#game-mode)
  keeps, `@game.logo`) is beside its name. A round recorded before these were counted shows
  the means of the seconds' lows instead, and a dash for the temperature. Copy it in the
  editor to change it, choose another on the round
  report's page in *Design → Pages*, or let a screen of a plugin draw the data
  ([Plugins](PLUGINS.md#the-round-report)).
- **Cost.** One sample a second, whatever the theme's `refresh_ms`. While the
  service runs the sources it needs run too, although no theme shows them: the
  load (`cpu.load`, `gpu.load`), temperatures, power and clocks, the fans, the
  game's frame rates, and with `music` the player's state (not its title). The
  PC's power (`power.watts`) is kept where the power service publishes it.
  A write that cannot be made (the disk is full, the file is locked) is said
  once in the log and never holds the panel back.
- The options are read when the service starts: change `config.toml` and it
  restarts by itself.

### Cooling analysis

Checks the fan curves of FanControl against what your PC really did, and says
what to change so that it runs quieter or cooler. It reads the cooling state that the
[memory](#memory-and-round-report) keeps, and FanControl's own settings:
**read only**. Libre Panel never writes to FanControl; you make the changes
yourself. Nothing is sent anywhere.

```toml
[services]
enabled = ["memory", "cooling"]   # the memory with cooling = true feeds it

[services.cooling]
limits = [
  { key = "cpu.temp", max = 90 },
  { key = "gpu.temp", max = 85, name = "Graphics card" },
]
# fancontrol = ""      # FanControl's userConfig.json, if Libre Panel does not find it
# database = ""        # the memory's file (default: the memory service's folder)
```

- **It answers, it does not show.** The service has no screen of its own: an
  editor page of a plugin, or a script, asks it for the analysis, for the
  recommendations or for a plain-text report ([Plugins](PLUGINS.md#the-cooling-analysis)).
  The work is done when asked and kept for 5 minutes, and until FanControl's
  settings change. The texts are in the language of the panel.
- **Everything is weighed by time**, not by rows: half an hour of the desktop
  standing still counts for half an hour, a minute of changing load for a
  minute. The recommendations look at the last 60 days of the cooling state,
  and only at what happened since FanControl was last changed (the memory
  notes every change); they say what the data before and after the change
  shows. A statement about the desktop needs 30
  minutes of desktop since the change, one about a game 20 minutes of game
  time; oscillation needs 6 hours. Until then it says that it is waiting.
- **What it looks for.** Each finding names the data it rests on ("50 min game,
  2.5 h desktop") and how certain it is.

| Rule | The question |
|---|---|
| `source` | Does a curve read the sensor of the device it should cool for? From the duty a fan really had, it calculates back the temperature its curve must have seen, and compares that with the recorded sensors; where FanControl's own reading of a curve was kept, it compares that directly. |
| `mix` | Does a mix curve pass on the higher value of its parts, as a case fan should, or does one hot part leave the fans cold? |
| `warm` | Does anything stay over its limit for more than 5 % of the time in a game? |
| `oscillation` | Does a duty keep jumping, which one hears as up and down? |
| `quieter` | Does a fan run faster on the desktop than its curve needs, and how many RPM would a gentler start save? |
| `trend` | Does the same light load at the same outside temperature get warmer over weeks (dust, a fan that slows)? It needs 14 days of data and the [weather](#weather) for the outside temperature. |

- **No fixed devices or limits.** The names of the CPU, the GPU and the sensors
  come from the readings the memory noted, the fans from FanControl's file.
  What is too warm depends on the hardware, so `limits` says: each entry names
  a reading (`cpu.temp`, `gpu.temp`, `gpu.hotspot`, or any other the memory
  keeps, see its `temperatures`), the highest temperature wanted and, if you
  like, a name. Without `limits` the starting points are 90 °C for the CPU,
  85 °C for the GPU and 100 °C for its hot spot: change them to what your
  parts are specified for.
- **Without FanControl** (it is a Windows program) or without its file there
  are no curves to check: the service still says what is too warm in a game
  and what the trend is. It finds FanControl's `userConfig.json` as the memory
  does; `fancontrol` names it if it lies elsewhere.
- **What it keeps.** Nothing of its own: it opens the memory's file read only,
  so it can run while the memory writes. Without the memory's file (or with
  `cooling = false`) it says that there is no data yet.
- The options are read when the service starts: change `config.toml` and it
  restarts by itself.

## Language

Libre Panel speaks English, German, French, Spanish, Italian, Polish,
Portuguese (Brazil), Russian, Japanese and Simplified Chinese: `"en"`, `"de"`,
`"fr"`, `"es"`, `"it"`, `"pl"`, `"pt"`, `"ru"`, `"ja"`, `"zh"`.
`language = "auto"`
follows the system language, and English where Libre Panel does not speak it;
*Settings → Start and system → Language* (and Ctrl+K) writes this setting, and so does
`libre-panel config language de` (with no language: which it is and what the app speaks;
`--if-auto`: only where it is `"auto"` or there is no `config.toml` yet). On a new install the
Windows setup gives the app the language chosen in it where that is not the one it offered
(Windows' own, else English); an update leaves the setting as it is. It
covers the app, the tray menu, messages about the panel, and the panel itself:
weekday and month names (in German with "27.", in Spanish and Portuguese with
"27 de", in Polish and Russian in the genitive, "27 września" and "27 сентября", in Chinese
and Japanese as "9月27日"), and weather descriptions; characters the built-in fonts do not have
(Chinese and Japanese, and Cyrillic in Barlow) are drawn with a font of the system. Texts
that are part of a theme (such as "CPU TEMP")
stay as the theme's author wrote them. Command-line output for diagnostics
(`models`, `devices`, `sensors`, `doctor`) is in English.

Translations live in `data/locale/<language>.json`, keyed by the
English text; a test makes sure every text has one. To add a language, copy
`de.json`, translate the values and add the language to `LANGUAGES` in
`rust/i18n/src/lib.rs` and in `src/libre_panel/i18n.py` (the plugin host's; a test holds the
two to each other).

## Video

TURZX USB panels (VID 1CBE) have a hardware video decoder. In video mode
Libre Panel sends every frame as H.264 video at up to 50 fps instead of one
PNG image per frame, which the panel accepts only about 9 times a second.
Moving things run smoothly: values glide to each new reading in about half a
second (the theme's `animation.smoothing_ms`) and graphs scroll on every frame
instead of jumping once per reading.

```toml
[video]
local_clip = "usr/data/standby.h264"
```

With `mode = "auto"` (the default) the video mode is on by itself where it is
proven, today the 9.2" and the 12.3", as soon as `local_clip` is set.
`libre-panel doctor` and the log say what is missing. `mode = "on"` tries it on
every TURZX USB panel; `"off"` keeps single frames, PNG or JPEG as `[device] still` says
(JPEG by itself on the 5.2", see [the protocol notes](protocol/turzx-usb.md#jpeg-stills-101)).
In the app, *Settings →
Panel* shows the same as *Smooth motion* (on with its frame rate, or what is still missing),
sets the mode and the frame rate (20, 25, 30, 50 or 60), and while the clip's name is missing
asks for it: the field is empty until you type a name, and *Use this name* takes the vendor
app's. Once it is set, the name is under *Advanced*.

Where the clip's name is all that the video mode lacks (a panel it is proven on,
`mode = "auto"`), *Start* asks for it once, in a card (on a first start too), and
the tray menu has a line, *Smooth motion: confirm the clip name…*, that opens it. The
card offers the name the vendor app uses, `usr/data/standby.h264`, and *The clip has another
name…* opens a field for another one; nothing is written until you press *Turn on* (which
writes `local_clip`; a panel that Libre Panel is running switches to video mode by itself,
without a restart) or *Not now* (which writes no name). Either answer sets
`clip_asked = true`, so it is not asked again; put `clip_asked = false` back to be asked once
more. A name typed in *Settings → Panel* is an answer too.

- **Libre Panel's engine** encodes the video mode; it needs no ffmpeg. **ffmpeg** plays
  what is a video already: videos in themes, the Player, the screen on the panel, the standby
  clip and clips. The Windows and Linux downloads carry one, with libx264, in their `tools`
  folder ([below](#programs-that-come-with-the-downloads)), and Libre Panel uses it before
  the one on the `PATH`. With a pip install, install ffmpeg yourself (Windows: `winget install
  ffmpeg`; Linux: the `ffmpeg` package; it must include libx264, which the usual builds do),
  or set `ffmpeg = "C:/path/to/ffmpeg.exe"`, which wins over all of them, in a download too.
  When Libre Panel runs as administrator, the app does not change this path (it starts that
  program with those rights): set it in `config.toml`.
- **`local_clip`** is the name the panel's video start command carries: the
  clip the panel plays by itself while the PC is off, if it has one (vendor
  app: standby video) and the mainboard keeps USB powered then. The command
  copies this name into the panel's memory, and the panel plays whatever
  name is there. Nothing is saved on the panel; after it loses power it is
  back to its own setting.
- When Libre Panel stops, the panel returns to its power-on frame rate and
  keeps showing the last frame for as long as it has power.
- Rarely the panel's video decoder hangs (the picture freezes). Libre Panel
  then restarts the panel, which takes about 10 seconds, and carries on. If
  that does not help three times in a row, it asks you to replug the panel.
- `video-state.json` beside `config.toml` keeps what `"auto"` found out for the next start:
  the bit rate each panel got to (the next start begins there, within the steps, instead of
  climbing them again); delete the file to have it found out anew.

| Setting | Default | |
|---|---|---|
| `mode` | `"auto"` | `"auto"`: on where proven (9.2", 12.3"), with `local_clip`; `"on"`, `"off"` |
| `fps` | 25 | frames per second (1–60). 25 looks smooth on the panels, and a graph moves a pixel a frame. Beside 25, 30 takes about a tenth more of the processor, 50 about 60 % more and 60 about 80 % more, 20 about a tenth less (Libre Panel and ffmpeg's x264 together, Lumen on the 12.3", where something moves in every frame; a screen that rests between its readings takes less at any rate); *Settings → Panel* says so under the choice. 60 is an experiment the panels do not keep up with |
| `device_fps` | 60 | the rate reported to the panel; must be at least `fps`. The panel's player never catches up once behind, so it gets a little more than it needs |
| `crf` | 20 | quality, 0–51; lower is sharper and needs more bits (20 was measured on the 12.3" and the 9.2" at about 3–4 Mbit/s at 50 fps on a screen that moves; 25 was the first measurement's). Libre Panel's engine gives x264 a constant quantizer two below it (18 at 20: on Lumen as many bits as x264's CRF 20 took, with a cleaner picture) and keeps `maxrate` itself, as a bucket of a second's bits |
| `preset` | `"superfast"` | x264 speed preset |
| `keyframe_s` | 10 | seconds between keyframes; below 3 flat backgrounds visibly pulse |
| `maxrate` | `"auto"` | highest bit rate: `"auto"` starts at 2 Mbit/s for the 9.2" (1920×480 at 50 fps) and proportionally more for a panel with more pixels or frames (the 12.3" at 50 fps: 3 Mbit/s; at the default 25 fps both start at 2), then follows the panel up the steps 3 · 4 · 6 · 8 · 12 · 16 · 24 · 32 Mbit/s: a step down while the panel takes less than it is sent, never below the start (a panel that cannot keep up there cannot keep up with the pictures: fewer `fps` help), a step up after a calm minute; the *Data rate* tile under *Status* says the cap in force. Or a fixed rate such as `"1500k"` or `"4M"` |
| `profile` | `"auto"` | (these and the rows below are also on the card *Video experiment* under Settings → Panel → *Fine-tuning for experiments*, with how the panel is doing underneath; *Run every step by itself* there tries them all in turn and judges each from the panels' numbers) the H.264 profile: `"auto"` is `"high"` on the 9.2" and the 12.3" (measured to show there; it compresses far better) and `"baseline"` elsewhere; `"main"` and `"high"` ask more of a panel's decoder (if the panel shows nothing, go back to `"baseline"`) |
| `encoder` | `"auto"` | no longer used since 0.9.0: Libre Panel's engine encodes the video of every TURZX USB panel (its encoder is `engine_encoder`, below); a config.toml that has the key loads as before |
| `pixels` | `"auto"` | no longer used since 0.9.0: Libre Panel's engine turns the frames' colours into the panel's YUV itself, on the processor, where a frame changed (see the colours below) |
| `engine_sends` | `true` | no longer used since 0.9.0: the engine has every TURZX USB panel and sends it the pictures, each on its time |
| `engine_layers` | `true` | the engine also composes the frames (stage 2 of the engine). Libre Panel sends it each piece it draws (a card, a value, a ring, a graph) once, and with every frame only the order they lie in; the engine composes the frame where a piece came or went, pixel for pixel as Libre Panel does, keeping what lies under the pieces that change. A lit gauge's ring of one colour it makes itself for each value (to a level as Libre Panel makes it), from its groove and lit sweep sent once; a scrolling graph's window it cuts from the graph's strip, sent once while it stays the same; a turning globe it makes for each step of its turn, from its lit map (sent once a light) and its air. The app's main loop takes about half the time a frame (on the 12.3" with Lumen 6.1 ms instead of 10.9), the whole way to the panel a tenth less. A message in the built-in card, in one of the volume's looks or in a plugin's style that lays it as one picture (its `layer`, see [Plugins](PLUGINS.md#toasts)) goes to the engine as one more piece, laid as Libre Panel draws it, and so does a theme's grid. Where a transition, the alarm's edge, a colour check, the panels' numbers, a message in the band or in a plugin's style that only draws, or a plugin's screen or widget type are drawn into the frame, Libre Panel composes that frame itself and sends it as before; a plugin that brings only a transition or a toast style does so only while its transition plays or its message shows. The app's picture of the panel (Start, its large view, the Player) is the engine's own frame, whole, as the panel got it: the engine composes it once more only while the picture is on show, and the app's main process composes none of it. The log says `video: the engine composes the frames from their layers, and makes the lit gauges' rings`. `false`: Libre Panel composes every frame (*Settings → Panel → Video experiment*: *The engine composes the frames*) |
| `engine_encoder` | `"auto"` | the engine's own encoder. `"auto"` the graphics card's H.264 encoder where it is AMD's (`AMDh264Encoder`: its pictures on a 12.3" and a 9.2" at 25 frames a second were as x264's to the eye, with both engines' memory a quarter less, 68 MB instead of 90) or NVIDIA's (`NVIDIA H.264 Encoder MFT`), else x264: for Intel's x264 (the log says `the graphics card's encoder (...) is not one the default takes yet; x264 instead`), and elsewhere than on Windows x264. `"x264"` on the processor; `"card"` the graphics card's H.264 encoder whichever it is, an experiment (Windows: AMD's, NVIDIA's or Intel's, the one Windows lists first, through Media Foundation; elsewhere x264). The engine still makes the panel's YUV where the frame changed and hands the card the frame; the card encodes it with the bit rate as its cap (changed in the running stream too; a card that takes no new rate while it runs is opened anew with it, from a keyframe), no B-frames, a keyframe every `keyframe_s` and where one is asked for, and the engine says the colours in every picture's SPS as Libre Panel makes them (BT.601, the panel's range) and puts the SPS and PPS before every keyframe. `crf` and `preset` are x264's. Where the card's encoder cannot start (no hardware encoder, or a Windows without Media Foundation: an N edition without its Media Feature Pack) or stops in the stream, x264 encodes, from a keyframe; the log says which encoder runs (`engine: the stream's encoder: ...`) and why x264 where the card was asked for, and the engine's line of its time a frame names it (*Settings → Panel → Video experiment*: *The engine's encoder*, on Windows: *auto*, *x264 (processor)*, *Graphics card (experiment)*) |
| `direct` | `false` | no longer used since 0.9.0: a theme that is one video alone across the panel is drawn like any other, frame by frame, and the engine encodes it |
| `rest` | `true` | no longer used since 0.9.0: resting is always on. While nothing on the panel moves (no value gliding, no graph scrolling, no notice, transition or video), the panel gets a frame when one is due: at the next reading, at the clock's next second, at least two a second, instead of the same picture at the frame rate; the panel's player shows the last picture meanwhile. Also for a udisp USB display |
| `ffmpeg` | `""` | the ffmpeg for videos in themes, the Player, the screen on the panel and the standby clip: a path (`~` is your own folder), or a program's bare name such as `ffmpeg`, looked for on the `PATH`; it comes before any other. Empty = the download's own, else look in `PATH`. One that is not there is passed over for those, so videos still play, and Settings → Overview says that the name leads nowhere; *Settings → Panel → Advanced → Video program* |
| `local_clip` | `""` | see above |
| `clip_asked` | `false` | `true` once the app has asked for `local_clip` (a name written there, or *Not now*); then it does not ask again |

**The colours.** Every stream says of itself that it is BT.601 (its colour matrix, primaries
and transfer) in the range the panel gets, so that what plays it elsewhere shows it as the
panel does. Libre Panel's engine makes the panel's YUV itself, on the processor, only where a
frame changed, also where its encoder is the graphics card's (`engine_encoder`: the card is
handed the frame in YUV); no graphics card converts the colours since 0.9.0, so there is no
conversion of a card's to check or choose. Settings → Panel → *Fine-tuning for experiments* →
*Check the colours* says so for the panel chosen at the top (*Panel 1 now: Libre Panel's
engine, its colours converted on the processor*) and holds the comparison of its range below.

**Black too light (`video_range`).** The panel's decoder shows the video's values either in
limited range (16 is black, 235 white: what video usually is) or as full range (0 to 255). A
panel that shows a limited-range video as full range shows black as dark grey and every colour
paler, in video mode only; its stills are right. `[device] video_range` (and each `[[panels]]`
table's own) says which the panel gets: `"auto"` as its model is known to show video (full on
the 9.2" and the 12.3", whose video looked washed out in limited range; limited on the others),
`"limited"` or `"full"`. Full range is made by the engine on the processor (BT.601 in full
range); the stream says so of itself. *Is black too
light on the panel? Compare* under *Check the colours* shows the test picture on that panel in
limited (A) and full range (B) every 3 seconds; *A looks right* or *B looks right* writes that
panel's `video_range`, and the panel follows at once. Where smooth motion runs on a model that
nobody has compared yet and `video_range` is `"auto"`, Start asks once (*Is black black on panel
1?*) and *Compare on the panel* starts this comparison; the panel report (*Settings → About*)
tells the answer, so the model can learn it.

The settings were measured on the 9.2" panel; the details are in
[the protocol notes](protocol/turzx-usb.md#two-layers-h264-video--png-overlay-smooth-path).

## Programs that come with the downloads

The Windows and Linux downloads (setup, zip, AppImage, tarball) carry the programs that
Libre Panel's features run, in the folder `tools` next to the program (in the folder the
setup installed to, the unpacked zip, the AppImage), so that nothing else has to be installed:

| File | For | Licence |
|---|---|---|
| `libre-panel-engine`, `libre-panel-engine.exe` | Libre Panel's own engine: it encodes the video mode and sends the pictures of the TURZX USB panels ([Video](#video)) | GPL-3.0-or-later (with libx264 in it) |
| `ffmpeg`, `ffmpeg.exe` | videos in themes, the Player, the screen on the panel, the standby clip ([Video](#video)) | GPL-3.0-or-later (a GPL build with libx264) |
| `PresentMon.exe` (Windows) | the [game frame rate](#more-sensor-sources) | MIT |
| `PawnIO_setup.exe` (Windows) | the installer of the PawnIO driver, through which LibreHardwareMonitor reads the CPU's temperature and power ([Windows sensors](#windows-sensors-gpu-power-fans)) | the driver: GPL-2.0-or-later with an exception |

`tools\SOURCES.txt` lists the files with their SHA-256 and says where their source code is;
their licence texts are in `tools\licenses`, and [NOTICE.md](../NOTICE.md) says the same.
They are the files their projects publish, unchanged, fetched when a download is built.
Uninstalling Libre Panel removes these files. What PawnIO's installer put on the PC, the
driver, stays, as other programs may use it; the membership in the group "Performance Log
Users" that the setup or the app gave goes ([above](#more-sensor-sources)).

A setting always wins: `video.ffmpeg` and `[sensors.presentmon] path` name another program.
A `video.ffmpeg` that is not there is passed over for the one in this folder or on the `PATH`,
and Settings → Overview says that the name leads nowhere. Only while Libre Panel runs with administrator rights does it pass over one that lies where
programs without those rights may change it (outside Program Files and Windows): it then
takes the one in this folder or on the `PATH` that is safe, and Settings → Overview says so.
Without them Libre Panel looks in this folder first, then on the `PATH`. It never looks in
your Downloads folder. A pip install's `tools` holds Libre Panel's engine and, on Windows,
PresentMon and PawnIO's installer, but no ffmpeg: install ffmpeg yourself.

## Windows sensors (GPU, power, fans)

On Windows the temperatures and power of the processor and the graphics card,
and the fans, come from
[LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor);
psutil has none of them there. New configurations list it
(`providers = ["load", "audio", "librehardwaremonitor", "presentmon", "psutil"]`; a file made
by an earlier version names `psutil` alone and gets the same list). Libre Panel reads it
one of three ways, chosen by `mode` under `[sensors.librehardwaremonitor]`:

| `mode` | |
|---|---|
| `"auto"` (default) | through the sensor service where it is installed, else through the web server of a LibreHardwareMonitor that you run yourself. A service that does not answer for 20 seconds is replaced by the web server until it answers again, and a service installed while Libre Panel runs takes over |
| `"service"` | the sensor service only |
| `"webserver"` | the web server only, as Libre Panel 0.4 did |

Up to 0.9.4 Libre Panel could also load LibreHardwareMonitor itself (`mode = "inprocess"`,
with pythonnet and `dll_dir`); it no longer does: the sensor service runs it, with the rights
its sensors need, and Libre Panel needs none. A file that still says `"inprocess"` is read
as `"auto"`, and the log says so once when the sensors start; *Settings → Sensors* shows
*Automatic* for it.

### Through the sensor service: every sensor, Libre Panel without administrator rights

The Windows setup installs Libre Panel's **sensor service** (a checked box), and the portable
zip offers *Unlock all sensors* on Start and in *Settings → Sensors*, which sets up the same
after one question of Windows. The service runs LibreHardwareMonitor with the rights its
sensors need and reads every kind of hardware it knows: the processor (temperature, power,
clock), the graphics cards, the mainboard's temperatures and fans, the memory modules'
temperature, the drives' temperatures, fan controllers, pumps, power supplies and a
WireView Pro II on the graphics card's cable where there are any. Libre Panel asks it for the readings over a local pipe, only for the parts a theme on
show reads, and itself runs without administrator rights. The same command sets it up from a
terminal opened as administrator:

```
libre-panel system-setup --service --pawnio --perf-log-users   # all three, or any of them
libre-panel system-setup --remove                               # the service again
libre-panel system-setup --status                               # what is in place (no rights)
libre-panel sensors --check-service                             # does it answer, with what
```

`--pawnio` installs the PawnIO driver from the download (unless version 2 or newer is there),
`--perf-log-users` puts you into *Performance Log Users*, which game frame rates
([PresentMon](#more-sensor-sources)) need. [Running in the background](BACKGROUND.md#the-sensor-service)
says what the service may and may not do, and why other users of the PC can only read
readings through it.

### Without the sensor service

Not set up yet (or removed), Libre Panel asks the web server of a LibreHardwareMonitor that
you run yourself ([below](#through-the-web-server-of-librehardwaremonitor)); without one the
readings it would give show "--", never 0, and everything else works as it does.
`libre-panel sensors` and `libre-panel doctor` say what is missing, and the tray (a line
under its status line, and its tooltip), *Start* and *Settings → Overview* say it too, in a
sentence in your language, for as long as it is the case.

The processor's temperature, power and clock, the memory's temperature and the mainboard's
fans need the **PawnIO** driver, the small signed driver through which LibreHardwareMonitor
talks to those chips. The Windows downloads and the release's wheel for Windows carry its
installer (`--pawnio` above); otherwise install it from [pawnio.eu](https://pawnio.eu) (version
2 or newer).

### With pip

The release's wheel for Windows carries the sensor service and PawnIO's installer as the
downloads do: set both up once with `libre-panel system-setup --service --pawnio` in a
terminal opened as administrator.

### Through the web server of LibreHardwareMonitor

Used while the sensor service is not installed or does not answer, and always with
`mode = "webserver"`:

1. Install LibreHardwareMonitor and run it **as administrator** (CPU
   temperatures and power need its driver).
2. *Options → Remote Web Server → Run*.
3. Check that `providers` in your `config.toml` lists `"librehardwaremonitor"`,
   ahead of `"psutil"`: `providers = ["load", "librehardwaremonitor", "psutil"]`.

Where LibreHardwareMonitor does not run, nothing else is lost: those readings
show "--". Libre Panel gives a request up after a second, asks less and less
often (every half minute at last) and writes one line to the log.

If LibreHardwareMonitor stops answering (closed, crashed, blocked), its
readings stay for `stale_seconds` (5 by default) and then disappear, so the
panel shows "--" instead of numbers that stand still. A line in the log says
so, and another when it answers again.

### Through HWiNFO

For those who run [HWiNFO](https://www.hwinfo.com/) anyway: *Settings → Sensors → HWiNFO*
(`hwinfo` in `providers`), off by default. Switch on *Shared Memory Support* in HWiNFO's
settings (the free version keeps it on for twelve hours at a time, then HWiNFO asks again);
Libre Panel reads the memory HWiNFO shares, `Global\HWiNFO_SENS_SM2`, once a second at most
and only when HWiNFO has polled anew. It starts no program and needs no rights; without HWiNFO
it reads nothing and looks again every few seconds.

Every reading HWiNFO shows comes as `hwinfo:<device>/<sensor>/<reading>`, with HWiNFO's label
(or yours where you renamed it), and the
common ones under the keys LibreHardwareMonitor's give, so a theme made for one shows the same
with the other: `cpu.temp` (Tctl/Tdie, else the package), `cpu.load`, `cpu.power`, `cpu.freq`
(the cores' average), `gpu.temp`, `gpu.hotspot`, `gpu.load`, `gpu.power` (the board's, else
the chip's), `gpu.freq`, `gpu.mem.load`, `gpu.mem.used` (MB), `gpu.fan`, `cpu.name`,
`gpu.name`, and every temperature and fan by device and name (`temp.gpu.gpu_temperature`,
`fan.lpc.chassis1` for the mainboard's). Sources are asked in their order: with both on, the one
earlier in `providers` gives a key the two have.

```toml
[sensors]
providers = ["load", "audio", "hwinfo", "librehardwaremonitor", "psutil"]
```

## Linux sensors and panel access

On Linux Libre Panel reads what the kernel lets everyone read: no administrator rights, no
extra program, no `lm-sensors`. The `linux` source (in the default list, before psutil)
finds the chips once, looks again every few seconds for new ones, and reads a few tiny files
per sample; the keys of temperatures and fans are those psutil gave in 0.4.

| Reading | Comes from | Needs |
|---|---|---|
| `cpu.temp` | the processor's chip (`k10temp`, `coretemp`, `zenpower`): the die's temperature (Tdie, else Tctl, or the package) | nothing |
| `cpu.power` | the energy counters of RAPL (Intel and AMD), else `zenpower`, `fam15h_power` or `amd_energy` | opening the counters, see [below](#one-click-for-what-needs-an-administrator) |
| `fan.lpc.fan_1` ..., `temp.<chip>.<label>` | the chip on the mainboard (Super I/O: `nct6775`, `it87`, ...) named as Windows names its fans, so Lumen and the SPUR II screens show them | the chip's driver, loaded by the setup |
| `fan.<chip>.<label>` | other fans: the board's controller (`asus_ec_sensors`), coolers and pumps on USB | their drivers, which the kernel loads itself |
| `gpu.temp`, `gpu.hotspot`, `gpu.mem.temp`, `gpu.fan`, `gpu.fan.percent`, `gpu.power`, `gpu.freq`, `gpu.mem.freq`, `gpu.mem.used`, `gpu.mem.total`, `gpu.mem.load`, `gpu.load` | **AMD** (amdgpu): edge, junction and memory temperature, the fan in RPM and per cent, power, both clocks, the video memory and the load. **Intel** (i915, xe): temperature and power where the driver tells them, the clock. **NVIDIA**: the driver's own library (`libnvidia-ml.so.1`, NVML), loaded at run time: temperature, fan (per cent, and RPM from newer drivers), power, load, video memory, both clocks | nothing; NVIDIA needs the proprietary driver |
| `temp.nvme.*` | every NVMe drive, named by its model | nothing |
| `temp.drivetemp.*` | SATA drives, only while a theme shows them (a drive in standby can wake when it is read) | the `drivetemp` driver, loaded by the setup |
| `mem.temp` | the hottest memory module's own sensor: `spd5118` (DDR5, Linux 6.8 and later) or `jc42` (DDR4) | the driver: DDR5's loads itself, DDR4's by `sudo modprobe jc42` |

`gpu.fan` is in RPM, as on Windows; where a driver tells only the speed in per cent
(NVIDIA's drivers before 555), `gpu.fan.percent` has it, and `gpu.fan` is missing rather
than made up. Several graphics cards: `gpu.*` is the card `gpu.name`
names (an NVIDIA card first, then the one with the most memory of its own); `gpu = "RX 7900"`
under `[sensors.linux]` (or, as on Windows, under `[sensors.librehardwaremonitor]`) picks
another by a part of its name, and the other cards keep the keys of their chips
(`temp.amdgpu.edge_2`). A card that is powered down to save energy, as a laptop's second one,
is never asked: that would switch it on.

### One click for what needs an administrator

Three things cannot be done without root, and the app offers them in one step. *Start* shows
a card while something is missing (the panel may not be used, no fan readings, no processor
power), and *Settings → Sensors* has the same under *Set up sensors and panel access*. The
button asks your system for the administrator's password in its own window (polkit's
`pkexec`), then runs **`libre-panel system-setup --linux`** as root. It is the command that
sets up Windows' [sensor service](#through-the-sensor-service-every-sensor-libre-panel-without-administrator-rights)
too, with the flags of each system; on Linux `--linux` is taken for granted unless a flag of
Windows' is given. The same in a terminal:

```
libre-panel system-setup --linux              # AppImage: ./Libre_Panel-x86_64.AppImage system-setup --linux
libre-panel system-setup --linux --dry-run    # only say what it would do
libre-panel system-setup --linux --status     # what is in place and what it would bring (no rights)
libre-panel system-setup --linux --remove     # take it all out again
```

What it does, and nothing else:

1. **The panel**: writes `/etc/udev/rules.d/60-libre-panel.rules` (what
   `libre-panel udev-rules` prints), makes udev read its rules again and looks at a panel that
   is plugged in again, so it need not be unplugged.
2. **The mainboard's fans and temperatures**: the chip that reads them has a driver in the
   kernel that is not loaded by itself. On a desktop board of a maker whose boards have such a
   chip (ASUS, Gigabyte, MSI, ASRock, Biostar, EVGA, Supermicro, Intel) it loads `nct6775`,
   `it87` or `nct6683`, in the order that fits the maker, and stops at the first that finds its
   chip. What `sensors-detect` has recorded counts more than that guess. The drivers that
   found a chip are written to `/etc/modules-load.d/libre-panel.conf`, so they come back at
   every start. A notebook, a virtual machine, a maker's own PC and a board whose chip is read
   already are left alone. No driver gets a parameter and none is forced: where the firmware
   keeps the chip for itself (the kernel says "resource busy"), Libre Panel says so and does
   not set `acpi_enforce_resources`.
3. **SATA drives' temperatures**: the same file gets `drivetemp`, if there are SATA drives.

**The processor's power is off unless you turn it on.** Since 2020 the kernel keeps the energy
counters of the processor (`/sys/class/powercap/intel-rapl:*/energy_uj`) from everyone but root,
because they can give away what the processor computes (CVE-2020-8694, "PLATYPUS"). The card
has a switch, *Let Libre Panel read the processor's power*, and the command has `--rapl`
(`--no-rapl` closes them again): it writes `/etc/udev/rules.d/60-libre-panel-rapl.rules`, which
makes the counters readable for every program on the PC, and opens them now. Leave it off on a
PC where you do not trust every program you run.

The password window says which program it runs: the AppImage file (root starts that file, as
the AppImage's own mount is closed to other users) or the Python of your installation. Only
that file asks for the rights, and it works out what to do by itself on the PC it runs on;
nothing from the app goes to it but its switches (`--rapl`, `--no-rapl`, `--remove`). Everything it
does is printed (with `--json` as one line of JSON, which is how the app reads it), a second
run changes nothing, and `--remove` takes out the three files and closes the counters again
(drivers stay loaded until the next start, since another program may use them). Where there
is no password window (no polkit agent, a session without a desktop) the card gives the command
for a terminal, with `sudo`.

What the setup cannot do: chips that no kernel driver supports. MSI's NCT6687D and the newer
ITE chips of many Gigabyte boards need a driver from outside the kernel (look for the
`nct6687d` and `it87` projects of your distribution); Libre Panel does not install drivers.
The log of the setup and `libre-panel sensors` say what was tried.

## Weather

Weather is off by default and nothing is sent anywhere until you enable it.
When enabled, only your coordinates go to the weather service every `update_minutes`:
Open-Meteo (`provider = "open-meteo"`, the default, no key needed) or OpenWeatherMap
(`provider = "openweathermap"`, with an API key of your own, which goes along).
In the app, *Settings → Weather and place* finds the place by its name: the name
you type goes to Open-Meteo's place search, only when you press *Search*, and the
place is kept (and sent) to about a kilometre. The sun and the moon use the place
too, also while the weather is off.
Open-Meteo's answer includes the rain in 15-minute steps, for the `weather.rain.*`
readings of the [theme guide](THEMES.md#sensor-keys).
Weather data by [Open-Meteo.com](https://open-meteo.com), CC BY 4.0, free for
non-commercial use.

### OpenWeatherMap

Get a free key at [openweathermap.org](https://home.openweathermap.org/api_keys), then choose
*OpenWeatherMap* in *Settings → Weather and place* and give the key there, or write both into
config.toml:

```toml
[weather]
provider = "openweathermap"
api_key = "your key"
```

The key stays in config.toml: the app's page is told only that there is one, and no log line
has it. It goes to OpenWeatherMap alone. A new key can take a few hours before OpenWeatherMap
takes it; until then *Status → Diagnose* says that it does not.

The readings are those Open-Meteo gives, in the same units (km/h, the WMO weather codes and
their words), so a theme shows them alike. What a key gets:

- **Any key** (the free plan): the present weather and the forecast of the next five days in
  3-hour steps. The hours between the steps are drawn from the steps either side (the
  temperature on the line between them, the rest from the nearer one); a day is shown where the
  forecast holds all of it, today with what was seen of it since Libre Panel started; there is
  no rain of the next two hours (`weather.rain.*`). Two calls each `update_minutes`.
- **A key with One Call 3.0** (OpenWeather's *One Call by Call*, a number of calls a day free):
  the hours, seven days and the rain of the next hour by the minute (and the hours' rain after
  it), as Open-Meteo gives them. One call each `update_minutes`.

Libre Panel tries One Call first and, where the key does not have it, says so once in its log and
uses the free plan's answers. Weather data by [OpenWeather](https://openweathermap.org) (ODbL).
