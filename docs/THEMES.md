# Themes

A theme is a folder with a `theme.json` and optional files (images, fonts):

```
my-theme/
  theme.json
  assets/
    logo.png
    Inter-Regular.ttf
```

Built-in themes live in `data/themes/`; your own go into the user
themes folder (`libre-panel config path` shows where `config.toml` is, themes are in
the `themes/` folder beside it), and so do the themes you import or install from the
community ([Sharing a theme](#sharing-a-theme)). A user theme with the same name as a
built-in one wins. The editor writes this format for you; this page is for people who want
to write or review themes by hand.

## Every built-in theme

Libre Panel's own themes, what each is made for and what it shows (the README lists them in
short). Every theme moves to any other panel from the panel button at the top of *Design*.

| Theme | Made for | |
|---|---|---|
| **Lumen** | 8.8" and 9.2" bars (1920×480); the default there | Libre Panel's own: what plays, else the weather, else the day; the time with the load scrolling past as light and the fans turning; lit rings for CPU, GPU and RAM named after your hardware, over the network |
| **Studio** | 8.8" and 9.2" bars | calm: a large clock, the card slot and lit rings for CPU, RAM and GPU |
| **Encore** | 8.8" and 9.2" bars | for music: the cover large and its colours behind the whole screen, the time with rolling digits, the volume as levels that rise |
| **Nimbus** | 8.8" and 9.2" bars | for the weather: now and the next hours, the next days, the moon as it is lit tonight, a small clock |
| **Almanac** | 8.8" and 9.2" bars | a clock with the month: the time large, or on a face whose second hand glides (**Almanac Analog**), beside the month with today and the week |
| **Terra** | 8.8" and 9.2" bars, 12.3", on end and round | the earth as it is now, turning slowly: lit by the sun where it stands, the cities' lights on its night side, your place marked and whether it is day or night there; the time in other places, the moon tonight and the time |
| **Arena** | 8.8" and 9.2" bars | for game mode: the game's frame rate large with its 1% low, frame time and course, CPU and GPU as instruments, every core, the temperatures and, small in a corner, the time |
| **Agents** | 8.8" and 9.2" bars, 12.3" | what Claude Code and Codex do: a moving sign for each (working, waiting for you, idle), the tool at work, how much of the plan's limits is used and when they begin anew, beside the time; **Agents Claude** shows Claude Code alone, with how full its context is ([AI activity](CONFIGURATION.md#ai-activity)) |
| **Libre Default** | 3.5" (480×320); the default on every other panel | two lit rings, temperature, disk and network, a history that scrolls; what plays, the weather or the day in the corner |
| **Slate** | 5" (800×480) | four cards: CPU, GPU, memory and network |
| **Orbit** | round 2.1" and 2.8" | three rings around a large clock |
| **Round versions** | round 2.1" and 2.8" (480×480: Turing's, Waveshare's USB monitor); Lumen is the default there | Lumen, Encore, Nimbus, Almanac, Arena, Terra and the round report laid out for the circle: lit rings for CPU, GPU and RAM under the time, the cover in a ring that fills as the track plays, the sky and the next three days, the time with the minute round the rim, the frame rate with the load as arcs along the rim, the earth turning over the time, the round's report. Each is taken by itself where its screen comes up |
| **Column** | 3.5" portrait | the clock, a row per resource and the network |
| **Pico** | 0.96" (160×80) | CPU with its temperature, and memory |
| **Companions** | a panel beside the first, 9.2" either way up and 12.3" | Lumen Companion (every core, the temperatures with the fans, the drives, the processes), Arena Companion, Encore Companion and Almanac Companion: what the first panel's screen leaves out, while it leaves out what they show ([more panels at once](CONFIGURATION.md#more-panels-at-once)) |
| **Lumen v2, Arena v2, Encore v2** | every size and version Lumen, Arena and Encore have, the companions too | the same screens over a light that drifts slowly across all your panels as one, cool at rest and warmer under load (*The light flows*, *The light follows the load*), their cards a little more see-through so it shows; Encore v2's light takes the colours of the cover that plays, in place of the blurred cover |
| **High Contrast** | every size from 2.1" to 12.3", upright too | white on black in very large digits, to read from across the room: the temperatures of the processor and the graphics card, orange when warm and red when hot, and the time |

Also built in: the round report after a game ([Libre Panel's screens](#libre-panels-screens)).

## theme.json

```json
{
  "format": "libre-panel-theme/1",
  "name": "My theme",
  "author": "you",
  "license": "CC-BY-4.0",
  "description": "What it shows and for which panel.",
  "display": { "model": "turing-3.5", "orientation": "landscape", "width": 480, "height": 320 },
  "palette": { "bg": "#0b1016", "text": "#f1f5f9", "accent": "#22d3ee" },
  "font": "builtin:Barlow-Medium",
  "background": { "color": "@bg", "image": null },
  "refresh_ms": 1000,
  "animation": { "smoothing_ms": 400 },
  "widgets": [
    { "type": "clock", "id": "clock", "x": 240, "y": 20, "format": "%H:%M", "font_size": 48,
      "align": "center", "color": "@text", "glow": 0.3 }
  ]
}
```

- `display.model` is an id from `libre-panel models` (or `"custom"` with an
  explicit `width`/`height`). With a model, the size follows from
  `orientation`; a conflicting width/height is an error.
- Colours are `#rgb`, `#rrggbb` or `#rrggbbaa` — or `@name` for an entry of the
  theme's `palette`. Change a palette colour and every widget using it follows.
  `@cover` is the colour the cover on show carries (a small strong area of it, not
  its average; the palette's `accent` while there is no cover or it is grey): it
  follows the track. Use it for bars, rings and icons; a text keeps the colour it
  was first drawn in.
- `background`: a `color`, over it an optional `gradient` of two colours (top to bottom,
  `"gradient_direction": "horizontal"` left to right), and over both an optional `image`
  from the theme's folder, fitted to the panel. A gradient here is drawn by Libre Panel and
  has no bands: in video mode with a level's worth of noise, as a dark one across a large
  panel would otherwise show its few levels as stripes (Libre Panel's own themes keep the
  editor's dot grid as their `image` over `["#0A0E13", "#06090D"]`). A gradient baked into
  the picture keeps its levels as it has them.
- Optional: `background.field` puts a light under the theme: soft pools of light that drift
  slowly across all the panels standing together, as one (each panel shows its part of it,
  where it stands in *Settings → More panels*; by itself, its own size), calm and cool at rest,
  warmer and brighter while the computer works (the higher of the CPU's and the GPU's load over
  the last ten readings).
  `{"look": "lumen", "moves": "switch.light_flows", "load": "switch.light_load"}`: `look` is
  `lumen` or `arena` (the pools in the CPU, GPU and memory colours of Lumen's or Arena's look);
  `moves` and `load` are conditions as a widget's `needs`, under which it drifts and follows the
  load (always, where left out); `"colours": "@media.cover"` gives the pools that picture's
  colours while it is there (its three that carry it most, as bright as they can be, the light
  stronger), gliding over two seconds from one picture's colours to the next. The light is the
  ground: `color` is what it shines on, and an `image` or `gradient` is not drawn under it.
  It is made at an eighth of the panel, 6.25 times a second, and moves only where the frames
  stream to the panel (video mode); on a panel sent a whole picture at each change it stands
  and takes each reading's load. Lumen v2, Arena v2 and Encore v2 are made with it
  (`python tools/themes_v2.py --write` makes them from Lumen's, Arena's and Encore's versions).
- `font` is the default for all text; `builtin:Barlow-Regular`, `-Medium`,
  `-SemiBold`, `-Bold`, `builtin:BarlowCondensed-Medium`, `-SemiBold`,
  `builtin:JetBrainsMono-Medium`, `-Bold`, `builtin:LiberationSans-Regular`,
  `-Bold` (the widths of Arial's letters) ship with Libre Panel (SIL OFL), or
  use a `.ttf`/`.otf` inside the theme folder.
- A character the font has no glyph for is drawn with a font of the computer, at the size
  and weight of the text and on its baseline, wherever text is drawn (widgets, cards, lists,
  notices, `facet` and `acrylic` lettering). A track, an artist or a hardware name in
  Cyrillic, Greek, Chinese, Japanese, Korean, Arabic, Hebrew or Thai, an emoji (in one
  colour) or a symbol such as ♪ or → no longer comes out as boxes. The bundled fonts carry
  Latin (Liberation Sans and JetBrains Mono also Greek and Cyrillic, Liberation Sans Hebrew);
  the rest is looked for once among the fonts of the computer: Segoe UI, Segoe UI Symbol,
  Yu Gothic, Microsoft YaHei, Malgun Gothic, Nirmala UI, Ebrima and Segoe UI Emoji on
  Windows; on Linux what fontconfig names for the character (`fc-match`), else Noto Sans and
  DejaVu Sans. A computer that has no font for a script (a Linux without Noto CJK) still
  shows boxes for it: install one. A theme needs no setting, and a font of the theme that has
  the glyph draws it.
- Right-to-left text (Arabic, Hebrew) is shaped and reordered only where the computer has
  the FriBiDi library, which Windows has not: there its letters stand apart, in
  the order they are written, from the left (Arabic unjoined). Letters that join are never
  set one by one: a text with Arabic letters ignores `letter_spacing` and `tabular` and is
  not lettered in facets.
- `refresh_ms` is how often sensors are read; `animation.smoothing_ms` is how
  long bars, rings and numbers with `smooth` glide to a new value (95 % of the
  way; 0 = jump), in video mode as on still frames: a reading is there in about
  half a second and then holds. In video mode graphs draw the gliding value
  25 times a second: the curve moves on every frame (in half-pixel steps) and its
  newest point is the value the numbers show now. A graph's `seconds` is the
  time it spans in video mode, the same at any frame rate (`0`: a point a pixel
  apart, 25 a second, `(w - 1) / 25` seconds); a 900 px graph moves 25 px a second
  at `36`. `per_frame` (older themes) no longer has an effect: `seconds = 0` does
  what `"per_frame": true` did. Without video mode a graph shows `history` readings. While its
  sensor has no value, a graph in video mode moves on with a gap.
- Optional: `animation.shine` names the kinds of moving light the theme shows, of
  `"rings"`, `"graphs"`, `"music"`, `"downloads"` and `"sun"` (`["rings", "sun"]`);
  `true` or left out: all of them, `false`: none. The light falls on the widgets as
  they are: a ring gauge's end breathes in its colour and a light runs along its
  arc (past 80 % its end glows wider), a graph's newest point beats once a reading,
  an album cover (`"src": "@media.cover"`, not blurred) glows round about in its own
  colours while a track plays, with three bars after the `media.state` text and a
  light on the `media.progress` bar, a download's progress has a sheen, and a
  `sunpath` sun or moon glows with a glint along the day gone. The user turns each
  kind on or off (`[shine]`, *Settings → Panel → Moving light*); a panel shows the
  kinds both allow. It costs little: each light is made once per strength (12) and
  only laid anew where it moves; a widget turned with `rotate` has none, and a calm
  panel or the editor's pictures none at all.
- Optional: `"collection"` names a set the theme belongs to (themes made to
  go together), and galleries keep the set apart, at their end. Leave it out
  for a theme on its own.
- Widgets are drawn in list order: later ones are on top.
- Unknown fields are ignored with a warning, so newer themes still load.
- Optional: `"toast"` sets how messages from services show (in the app: *Look →
  Notices* for the style, *Fine-tuning → Notices* for the rest): `"anchor"`
  places them (`top-right` by default; also
  `top-left`, `bottom-right`, `bottom-left`, `top`, `bottom`; they keep
  clear of the strip a panel's bezel hides), `"seconds"` is how long each
  stays (4), `"queue": false` lets a new message of the same or a higher
  rank take over at once and drops lower ones (one after another by
  default), `"off"` lists kinds the theme does not show (`["music"]`), and
  `"style"` with `"options"` names the toast style: the built-in card
  (the default), `"band"` or one from a plugin. The card is as wide as its text
  needs, at most two thirds of the panel; a longer text ends with "…".
- The band (`"style": "band"`) is a band across the panel in the look of
  SPUR II: a glowing edge ignites from the centre and the band rolls down
  from it, with a title, a picture or icon, the text and a progress bar
  when the message brings them. It lies at the bottom with an anchor
  starting `bottom`, else at the top, and takes the theme's palette
  (`bg`, `text`, `accent`, `warn`, `crit`, `track`). Its options
  are `roll_in` (0.45 s) and `roll_out` (0.32 s):

  ```json
  "toast": { "style": "band", "anchor": "bottom", "queue": false, "seconds": 2,
             "options": { "roll_in": 0.45, "roll_out": 0.32 } }
  ```
- Optional: `"screen": {"name": "...", "options": {...}}` lets an installed
  plugin draw the whole frame; the widgets are drawn on top. Widget types
  with a dot in the name (`"myplugin.ring"`) also come from plugins. A theme
  that needs a plugin you do not have still loads; those parts are not drawn.
  See [Plugins](PLUGINS.md).
- Optional: `"look"` lays SPUR II's grid over the background; a widget's
  `finish` draws it lit or faceted. See [Look and finish](#look-and-finish).

## Widgets

Every widget has `id` (unique), `type`, `x`, `y`, `visible`, `locked` (editor
only), `hide_if_missing` (hide when its sensor has no value, e.g. weather
switched off), `needs`, `rotate` and the effects `opacity` (0–1), `glow` (0–1)
with `glow_radius`, and `shadow` (a colour) with `shadow_offset` and
`shadow_blur`.

`rotate` turns a widget, in degrees clockwise, from -360 to 360: `90` is a
quarter turn to the right, `-90` or `270` one to the left, `15` a slant. It
turns about the middle of its box; a text (`text`, `metric`, `clock`,
`countdown`, `weather`) about the point it is aligned at, `x` with its `align`,
halfway down its line, so a value that grows or shrinks stays where it starts;
a module turns as a whole, about its middle. A quarter turn is exact to the
pixel, any other angle smooth. Its glow and shadow turn with it, and so does
what lies over a bar or a graph (its mark, its end dot). In the editor it is
under *Position and size*, with buttons that turn it 15° either way (the arrow
keys too); a turned widget is sized there, not by its corners on the panel.
Each widget turns about its own point: to turn a label with its card, give both
the same angle and move the label. A Libre Panel older than this shows such a
theme upright (it leaves `rotate` aside).

`needs` shows a widget only while a sensor has a value, even a widget without
a sensor of its own: `"needs": "gpu.load"` on a card, its label and its icon
hides the whole GPU section on a PC that reports no GPU. With `!` in front it
works the other way round: `"needs": "!weather.temperature"` shows something
else while the weather is off. Several conditions, separated by commas, must
all hold: `"needs": "cpu.load, !gpu.load"`. Themes that use it fit each PC
without editing.

A condition may also compare a reading with a number: `"needs": "media.playing=1"`
shows a widget only while a track plays, `"cpu.temp>80"` only while the processor
is hot (`=`, `==`, `!=`, `>`, `>=`, `<`, `<=`). A reading that is no number
never holds, and `!` in front says the opposite. A state that a service has
taken back (`null`) has no value, so `"needs": "downloads"` is true only while
something downloads. `@` in front of a name asks for a picture a source has:
`"needs": "!@media.app_icon"` is true while the player has no icon.

`=` and `!=` also compare with a word: `"needs": "game.limiter=gpu"` holds while
the reading is that text (in any case), so a word in the colour of whoever holds the
frame rate down shows only while it does. A game's name can stand where its logo is
missing: `"needs": "!@game.logo"`.

A theme can offer **switches**, which the person turns on or off in *Look* (under *This
theme's switches*) without changing the theme: `"switches": {"frames": {"label": "Frames
around every part", "on": true}}` at the top of `theme.json`, at most eight. `label` is what
Look shows (in the app's language where Libre Panel knows the words), `on` how the theme
begins. A widget with `"needs": "switch.frames"` shows while the switch is on,
`"!switch.frames"` while it is off. The choice is kept in `config.toml`: under `[switches]`
for every theme that has the switch (what Look writes), under `[switches.<theme>]` for one
theme and all its versions. Libre Panel's own screens frame their parts this way.

The editor keeps a module detached into widgets in `"detached"` (by its id) and gives its
parts that id as their `group`, so *Put the module back together* can bring it back as it was.

Text-like widgets share `font` (empty = the theme font), `font_size`, `color`,
`align` (`left`, `center`, `right`; `x` is the left edge, centre or right edge
accordingly; `y` is the top of the line), `letter_spacing` (pixels, also
fractions of one) and `tabular` (equal-width digits so numbers do not jitter;
on by default for values).
`max_width` (0 = any) keeps text within so many pixels: `fit` `shrink` makes
the font smaller, `ellipsis` cuts the text with "…" (for hardware names).

| Type | Fields | |
|---|---|---|
| `text` | `text`, `translate`, `uppercase`, `glow_area` | a label, may contain line breaks, and readings named in braces: each as Libre Panel writes it by itself, with its unit (`{cpu.load}` 45%, `{cpu.temp}` 61°C), or in a spec of a [format](#format-strings) (`{cpu.load:.0f}`, `{mqtt.nas.memory:bytes}`), so `{mqtt.pve.vms.101.name} · {mqtt.pve.vms.101.status} · {mqtt.pve.vms.101.cpu:.0f} %` is one line of three readings (`web · running · 12 %`), drawn anew when the text they make changes; only a name with a dot in it is a reading, `{{` and `}}` are braces there, and any other brace stays as it is written; a reading without a value shows `--`, and `hide_if_missing` hides the text while any of them has none; with `translate` one of Libre Panel's own words (`Nothing playing`, `Week`) is shown in the panel's language (Es läuft nichts, KW), a text it does not know stays as it is (one that names readings is not translated: the translations know texts as they are written, a weather's word in it is in the panel's language as a value's); `uppercase` sets it in capitals, the readings' texts too; `glow_area` see [Look and finish](#look-and-finish) |
| `metric` | `sensor`, `format`, `fallback`, `smooth`, `glide_ms`, `color_rules`, `glow_area` | a sensor value as text; with `smooth` the number glides between readings together with the sensor's bars and rings (give `format` a precision, e.g. `{value:.0f}`); `glide_ms` gives a smooth widget a glide of its own instead of the theme's `smoothing_ms`; the volume's (`audio.volume`) go their own way on every screen: a number follows each step at once and says MUTE in the `crit` colour while muted (unless its `needs` mention `audio.muted`, for a screen that shows muting itself), a bar or ring glides for 320 ms |
| `bar` | `sensor`, `w`, `h`, `min`, `max`, `scale`, `color`, `color2`, `background`, `radius`, `direction`, `segments`, `segment_gap`, `rising`, `smooth`, `glide_ms`, `color_rules`, `glow_area`, `mark`, `mark_color`, `mark_width`, `end_dot` | progress bar; `color2` makes a gradient along the track, `segments` an LED-style bar; `rising` (0 to 1) lets the segments rise as levels on a mixer, as the volume's message shows them: the first that share of the bar's thickness, the last all of it, standing on its lower edge (its left one, upright; flat finish); `glow_area` see [Look and finish](#look-and-finish); `mark` names a second reading that is drawn as a thin line across the bar, at its value on the bar's own scale (the average of earlier rounds, a limit), `mark_width` px wide (2) in `mark_color`, reaching a fifth of the bar's thickness beyond it on both sides; it lies over the bar in any finish, and is gone with the bar or while its reading has no number; `end_dot` (a radius in px, 0: none) gives the bar a head, a dot of its colour at its end, placed in quarter pixels; on `time.second` (0 to 60, `smooth` off) a bar runs through the minute, as Studio's seconds run |
| `gauge` | `sensor`, `w`, `h`, `min`, `max`, `scale`, `start_angle`, `end_angle`, `thickness`, `color`, `color2`, `background`, `cap`, `ticks`, `tick_color`, `smooth`, `glide_ms`, `color_rules` | ring; angles clockwise from 3 o'clock, default 135→405; `cap` round or flat |
| `graph` | `sensor`, `w`, `h`, `min`, `max`, `scale`, `history`, `seconds`, `color`, `fill`, `fill_fade`, `fill_alpha`, `direction`, `inset`, `clip`, `end_dot`, `smooth`, `per_frame`, `trace`, `range_step`, `line_width`, `grid`, `grid_color`, `background` | history; `min`/`max` `null` = automatic: the values with a tenth of their span as room, wider at once where they leave it, narrower only once they have used little of it for three seconds, gliding from one range to the next instead of jumping (a peak coming into the window or leaving it moves the scale smoothly), `clip` keeps the glow between the box's sides (a graph from one edge of its card to the other), a reading whose value is a list of numbers as text (`"[61.5, 63.0, null, 64.2]"`, `null` a gap: a course a service publishes whole, such as the round's temperatures `report.course.cpu_temp`) is drawn whole across the box, the first number at the left, and stands still, in video mode too, `smooth` draws a curve, `fill_alpha` 0 to 1 sets how opaque the fill is (0: the default, a flat fill 0.25, a fade 0.45 at its top), `direction` `down` hangs the curve from the top edge and fills it from there (upload above a line, download below it), `inset` off lets the range span the box (a line at an edge is cut in half there) as SPUR II's charts, `end_dot` (a radius in px, 0: none) ends the line in a dot of its colour at the newest value, with the graph's `glow` around it, as the ends of SPUR II's Horizon curves, `seconds` see above (`per_frame` no longer has an effect), `trace` names a reading with the value's course finely (`game.fps_trace`: 25 points a second), which a graph in video mode draws instead of the value's glide from reading to reading, shown later by about a reading so its newest end is always one that came: every stutter as measured, `range_step` keeps an automatic range in whole steps of it (Arena's frame rate: 30), so it changes seldom, and starts the fill's fade at the range's top instead of the curve's peak, which moved with every new piece of the curve |
| `clock` | `format`, `timezone`, `uppercase`, `digits`, `digits_seconds` | date/time with [strftime codes](https://strftime.org), e.g. `%H:%M:%S`, `%A %d %B`; `timezone` e.g. `Asia/Tokyo` (empty: this computer's); `uppercase` sets the weekday and month in capitals, in the language of the panel (MONTAG · 28. SEPTEMBER); `digits` is what the characters that change on the second do: `jump` (the default), `roll` (the old one moves up and out, the new one comes in from below, soft at the edges; all that change roll together) or `fade`, for `digits_seconds` after the second (0.42, as SPUR II's clocks; at most 1); the rest of the second the clock is the plain text, and a text that changes its length jumps |
| `analog` | `w`, `h`, `timezone`, `color`, `color2`, `face`, `marks`, `seconds`, `hand`, `digits_seconds` | a clock face with hands; `color2` the second hand; `hand` is what the second hand does: `tick` (the default) jumps on the second, `glide` moves to it in `digits_seconds` (0.42) as a clock's rolling digits do and rests for the rest of it, `sweep` goes round without stopping; the face and the other hands are kept, so a moving hand costs a millisecond or two a frame |
| `countdown` | `target`, `part`, `done` | the time left until `target` (`2026-12-24`, `2026-12-24 18:00`, or `12-24` for every year); `part`: `number` (76, 5:12, 12:33), `unit` (days, hours, minutes), `clock` (05:12:33 left in the day), `text` ("76 days"), `days`, `date`; `done` is shown once it is there ("Today", "Now") |
| `moon` | `size`, `sensor`, `color`, `color2`, `mirror`, `pack` | the moon as it is lit (`moon.phase`); `mirror` as seen south of the equator; `pack` its look, as a [weather symbol's](#weather-symbols) |
| `earth` | `size`, `spin`, `clouds`, `lights`, `place`, `color`, `color2` | the earth as it is now (`rust/render/src/earth.rs`): a globe lit by the sun where it stands this minute, the cities' lights on its night side (`lights`), the clouds (`clouds`), the air bright at the rim of its day side in `color`, your place (`[weather]` latitude and longitude) marked in `color2` (`place`). With `spin` 0 it faces your place (without one, your time zone's longitude) and is made again whenever the line between day and night has moved a pixel at its rim; with `spin` (seconds a turn) it turns where the panel moves, seen from above your latitude (at most 30° from the equator), the day and the night staying where they are on the earth at this moment: a step a pixel at its middle, a frame only for each step (a video panel rests between). The maps are NASA's Blue Marble and Black Marble ([NOTICE](../NOTICE.md)) |
| `sunpath` | `w`, `h`, `sensor`, `thickness`, `color`, `color2`, `background`, `night` | the sun's way over the sky today: an arc over the horizon from sunrise (left) to sunset (right), the day gone in a line of the sun's light from `color2` (empty: `color`, deeper) to `color`, the rest dotted in `background`, the sun where it stands (`sensor`, `sun.progress`: how much of the day has gone); by night the arc lies dim and the moon's crescent stands over it in `night`; under the midnight sun the sun stands at its height. Without the sun's times (`[weather]` latitude and longitude) it is not drawn. Its picture is made once for each of 500 steps of the day |
| `agent` | `size`, `sensor`, `color`, `color2`, `muted` | the sign of an AI agent in the state of `sensor` (`ai.claude.state`): three lights that run round a ring while it works, a ring in `color2` that breathes while it waits for you, calm while idle, faint in `muted` while it is not running ([AI activity](CONFIGURATION.md#ai-activity)) |
| `fan` | `sensor`, `w`, `h`, `color`, `max_rpm`, `frame`, `look`, `paint` | a fan that turns with its speed (default `gpu.fan`), see [Fans](#fans) |
| `image` | `src`, `w`, `h`, `fit`, `align`, `radius`, `blur`, `slides`, `seconds`, `speed` | a picture from the theme folder, or one a sensor source has (`@media.cover`: the album cover); an animated GIF (or WebP, or PNG) plays its frames, each as long as it says, and a video (`.mp4`, `.webm`, `.mov`, `.m4v`, `.mkv`) plays through ffmpeg (the downloads carry it), both round and round: fully on a panel that is sent every frame (video mode, a USB display), as many frames a second as it is sent (up to 60) and no more than the video's own, on another at the moment it is drawn; a preview shows a video's first frame (Design's too); without ffmpeg the theme shows without its videos, and the log says why; `w`/`h` 0 = original size (a video's within the theme's, its shape kept); `fit` `stretch`, `contain` or `cover`; `align` `left`, `center` (the default) or `right` says where a `contain`ed picture stands in its box when it does not fill it, as a logo that is wider or narrower than its slot; `slides`: more pictures, one per line (`photos/*.jpg` takes a folder), each shown `seconds`; where one of them moves, each that moves plays whole rounds from its start, as many as take `seconds` at least, so a longer video plays to its end before the next; `speed` (0.25 to 4, 1 by default) plays videos and animated pictures slower or faster; with `needs` a video plays only while it shows, and from its start when it has been away a few seconds; `blur` (px, up to 64) blurs it into a backdrop of its colours, as Encore lays the cover behind the whole screen: worked out once per picture, and on another panel it fills its box rather than keep its shape |
| `weather` | `field`, `format`, `fallback` | `temperature`, `apparent_temperature`, `humidity`, `wind_speed`, `description`, `code` |
| `icon` | `icon`, `sensor`, `size`, `color`, `stroke` | line icons: cpu, gpu, ram, disk, network, download, upload, temperature, fan, power, clock, sun, moon, cloud, partly, rain, snow, storm, fog, humidity, wind, battery, plug, list, grid, signal, ethernet, wifi, wifi-1, wifi-2, uptime, sunrise, sunset, hourglass, image, globe, music, calendar, home, gamepad, agent, usb, stick, phone, ssd, play, pause, up, down, volume, mute, mic, mic_off — and `weather`, which follows the live weather, or the code in `sensor` (e.g. `weather.day.1.code`), by day or night; `link`, which follows the network connection: a cable's plug, or Wi-Fi with as many arcs lit as its signal is strong (`net.link.kind`, `net.wifi.signal`) |
| `symbol` | `sensor`, `size`, `color`, `moving`, `offset`, `pack` | a weather symbol that moves (default `weather.code`), see [Weather symbols](#weather-symbols) |
| `downloads` | `state`, `w`, `h`, `font`, `label_font`, `color`, `muted`, `color2`, `done`, `background`, `empty` | a download as the Studio's inset shows it: name, progress, rate, time left and the speed of the last minutes; it reads the state of the `downloads` service, see [Downloads](#downloads) |
| `calendar` | `w`, `h`, `font`, `font_size`, `color`, `color2`, `muted`, `first_day` | the month as a grid of days, today marked in `color2`; weekday names in `muted` and the language; `first_day` `monday` or `sunday` |
| `list` | `w`, `h`, `items`, `style`, `columns`, `max_items`, `sort`, `format`, `detail`, `detail_format`, `min`, `max`, `scale`, `levels`, `smooth`, `hide_unused`, `font`, `font_size`, `label_font`, `uppercase`, `color`, `muted`, `color2`, `background`, `empty`, `color_rules` | readings found by name or pattern, as many as fit, see [Lists](#lists) |
| `rect` | `w`, `h`, `color`, `color2`, `gradient`, `radius`, `outline`, `outline_width`, `backdrop_blur` | cards, frames, separators; `backdrop_blur` gives frosted glass |
| `module` | `module`, `col`, `row`, `cols`, `rows`, `source`, `sensor`, `format`, `min`, `max`, `title`, `text`, `color`, `fallback`, `card`, `forecast`, `step`, `items`, `fans`, `fan_items`, `sort`, `threads`, `total`, `history`, `top`, `timezone`, `target`, `seconds`, `speed`, `moving`, `hold`, `change`, `slide`, `order`, `turn`, `transition`, `time`, `agent` | a building block on the grid, see [Modules](#modules) and [Cards](#cards): `fans` and `fan_items` the fans of `temps`, `timezone` the place of `analog`, `target` the day of `countdown` and the host of `ping`, `seconds` and `speed` how long each picture of `image` stays and how fast its videos play, `agent` which agent `ai` shows |

`scale` is `linear`, `sqrt` or `log`: the latter two keep small values visible
on huge ranges such as network rates.

`bar`, `gauge`, `graph`, `icon`, `symbol`, `downloads`, `text`, `metric`,
`clock`, `weather`, `countdown` and `module` also take `finish`: how their
shape is drawn, see [Look and finish](#look-and-finish).

`color_rules` change the colour by value; the highest matching threshold wins
(and replaces a gradient). Crossing a threshold fades the colour in a fifth
of a second, the same for a bar and a number of one sensor with the same
rules:

```json
"color_rules": [{ "above": 70, "color": "@warn" }, { "above": 85, "color": "@crit" }]
```

### Lists

A `list` shows readings whose number is not known beforehand: every
temperature sensor, every drive, every core, the busiest programs. `items`
holds one entry per line:

```text
cpu.temp = CPU      a reading, with the name to show
temp.*              every reading that matches, in natural order (core 2 before core 10)
!temp.acpitz.*      none of these
```

A reading that repeats another under a friendlier key (`cpu.temp` is one of
the `temp.*` readings) is shown once; `!cpu.temp` leaves it out under either key
(Lumen Companion lists the temperatures Lumen does not show so). Without a name on its line, the name
comes from a reading beside it (`disk.1.name` for `disk.1.load`), else from
the sensor's label.

- `style`: `rows` (name and value), `bars` (with a bar below, or beside the
  name when a row is wide), `columns` (upright bars side by side, the cores
  of a processor), `cells` (tiles, filled as high as their value) or `fans`
  (each fan turning with its speed beside its name and number, as Lumen's;
  its ring shows the speed up to `max`, 3000 RPM in the temperature module)
- `columns` 0 lays rows out side by side when they do not fit one under the
  other; `max_items` 0 shows as many as fit
- `sort`: `none` (as listed), `high`, `low` or `name`
- `format` `auto` shows a value the usual way for its unit (`45%`, `61°C`,
  `2.4 MB/s`, `3h 5m`); `detail` names a reading beside each one to show
  after its name (`free` for `disk.1.free`) with `detail_format`
- `format` and `detail_format` may name other readings too: one by its key
  (`{cpu.load}`), and with a dot first the reading beside each entry's, as
  `detail` finds it (`{.cpu}` beside `mqtt.pve.vms.101.status` is
  `mqtt.pve.vms.101.cpu`), each as Libre Panel writes it or in a spec
  (`{.cpu:.0f}`); one without a value shows `--`. With
  `"items": "mqtt.pve.vms.*.status"`, `"format": "{value} · {.cpu:.0f} % · {.memory:bytes}"`
  shows every virtual machine the pattern finds as one entry of three readings
  (`running · 12 % · 2.1 GB`)
- `min`/`max` give the bars' range; `max` at or below `min` lets the largest
  value fill its bar. `levels` off shows numbers only. `smooth` (on unless
  turned off) lets the bars glide to a new reading on the panel, as a bar's
  do; the numbers say the reading
- `hide_unused` leaves out the fans that have stood still since Libre Panel started (a
  header of the mainboard with nothing on it); the graphics card's fan stays
- `empty`: a text while nothing is found

### Facets

`"finish": "facet"` gives a widget the raised look of SPUR II's lettering: a
flat top in the exact colour and a sharp 45-degree bevel inside the outline,
lit from the top left. Where the bevel faces the light it is lighter, where it
faces away darker. `"flat"` is the default and draws as ever.

- Text (`text`, `metric`, `clock`, `weather`, `countdown`) keeps the outline
  of the flat text pixel for pixel; the bevel lies inside it. It is bright
  metal that mirrors its surroundings, as the "SPUR" of the wordmark: a bevel
  that faces up takes on the sky (the palette's `accent`, a third of the way
  to white), one that faces down the ground (the theme's background colour), so
  the edges look milled instead of shaded grey. The bevel is about 2 px wide at
  a font size of 58 and takes at most a half of a stroke. Small text gets a
  light touch (up to 28 px: a faint highlight and shade, no mirror) and the
  full look comes at 52 px; use a bold font for it. Text under 20 px, with
  line breaks, or in a bitmap font stays flat: a bevel there is only mush.
- `"finish": "acrylic"` is the same lettering lit from within, as the "II" of
  the wordmark: the bevels that face the light lighter still and the others
  hardly darker, nothing mirrored. It is for text only; on anything else the
  theme loader warns and the widget is drawn flat. The glow round the
  wordmark is not part of either finish: put a copy of the text in the accent
  colour below it with `glow` and `glow_radius`.
- A `bar` is raised in a milled track (its `background`), with straight
  bevelled ends (`radius` does not apply), as blocks with `segments`. A `color2`
  gradient runs along the whole track and `color_rules` work as before. A bar
  under 6 px thick stays flat.
- A `gauge`'s arc is raised in a milled track with straight bevelled ends,
  whatever its `cap`; `ticks` stay flat.
- A `graph`'s line becomes a ridge on the plateau of its fill: bright on the
  flank away from the fill, dark on the one towards it, then a band a little
  brighter than the fill, and a soft halo of the line's colour round it all,
  which ends a line and two pixels beyond the curve's highest and lowest
  points, as SPUR II works a curve out. A graph that hangs from its top
  (`direction` `down`) has the ridge mirrored, its light still from above.
  `fill_alpha` (0 to 1) sets how opaque the plateau is: SPUR II's is 0.41 with
  `fill_fade` off. A graph wider than 1200 px (a bar panel) gets a slimmer,
  single-band ridge.

Every shape is built once per font, size and colour and kept, so a gliding
bar or a changing number costs no more than a flat one.

The milled groove a value lies in is the renderer's own (`groove_bar` and `groove_ring` in
`rust/render/src/facets.rs`); a plugin cannot call it. A bar under 6 px or over 400 px thick
gets a flat track instead.

### Fans

A `fan` draws a rotor of lit blades in its `color` that turns with a fan's
speed (`sensor`, in RPM; `gpu.fan` by default). It is not the real speed (1200
RPM would be 20 turns a second, a flicker at 50 frames a second) but a calm one
between a fifth of a turn and a turn a second that rises with the RPM, follows
it with inertia, runs out slowly and stands still at 0 RPM. Fast, the blades
blur towards a disc. `max_rpm` (3000) is the speed the ring is full at.

`frame` is `ring` (the default: a groove with a glowing arc as long as the
fan's share of `max_rpm`), `square` (a lit housing that is the brighter the
faster the fan runs) or `none`. `w` and `h` set the size (48 px; the smaller
counts). A fan without a reading stands dimmed and still, a stopped one dimmer
than a running one. It turns where the panel is driven faster than once a
second (video mode, or `fps` above 1); in the editor's preview and on a
panel that gets one picture a second it stands, its ring and its blur showing
the speed. In the editor, *Fan with speed* adds a fan with its name and RPM.

`look` is the rotor's: `noctua-g2` (the nine blades of Noctua's NF-A12x25 / NF-A14x25 G2,
SPUR II's rotor), `noctua-a12x25` (the first NF-A12x25: nine broad blades swept forward,
with grooves near their tips), `noctua-a14` (the first 140 mm, NF-A14: seven blades with
wider gaps) or `libre` (Libre Panel's own: six round-tipped blades with a lit ridge round a
hub with a ring of light). `paint` is `theme` (the widget's `color`, a lighter one on the
hub) or `own` (the look's own colours: Noctua's brown rotor in a beige frame with brown
pads, Libre Panel's white blades round a cyan hub). Both default to `auto`: what the user
chose for that fan, or for all fans (*Settings → Sensors → How the fans turn*, see
[Configuration](CONFIGURATION.md#hardware-names)), else `noctua-g2` in the theme's colour.
The ring that shows the load is always in `color`. The looks are drawings of their own;
Noctua and the model names are their owner's trademarks.

### Libre Panel's screens

Libre Panel's own themes show what 0.5 can do in its own look: the app's
colours (`#2EE6D6` and its dark greys) and Barlow, flat frames, values as
light. Each is plain JSON; none names a piece of hardware.

| Theme | Panel | Shows |
|---|---|---|
| `lumen` | 8.8" / 9.2" bar | the signature screen: on the left a slot of cards (what plays, else the weather with its moving symbols and the next hours, else a calendar sheet); in the middle the time with its seconds, the load of the CPU and GPU as light that scrolls past at SPUR II's pace, and the fans; on the right lit [instruments](#cards) for the CPU, GPU and RAM with their readings and the names of the hardware (`cpu.name`, `gpu.name`, `mem.name`), over the network card, which shows a download while one runs |
| `studio` | 8.8" / 9.2" bar | a large clock with the date and the network, a slot of cards (what plays, the weather, the day) and lit rings for the CPU, RAM and GPU (the disk on a PC without GPU readings) with the hardware's names |
| `encore` | 8.8" / 9.2" bar | for music: the cover large, the state (in the panel's language), title, artist, album, the app and the progress with the time left; the cover's colours blurred behind the whole screen while a track plays; the time large with rolling digits, its seconds and a line through the minute; the [volume](#modules) as levels that rise, a crossed speaker while muted |
| `nimbus` | 8.8" / 9.2" bar | for the weather: the [weather card](#cards) (now, with its moving symbol, and the next hours), the next days one under the other with their symbols, rain, low and high, the moon as it is lit tonight with the days until the next full and new moon, and a small clock; without a place a calendar sheet with the month and a line that says where the weather is set |
| `almanac` | 8.8" / 9.2" bar | a clock: the time large with rolling digits and its seconds, the date and a line through the minute, and the month in a card with today marked and the week (KW 42 in German) |
| `almanac-analog` | 8.8" / 9.2" bar | Almanac with a clock face whose second hand glides to each second, the time and the date beside it |
| `terra` | 8.8" / 9.2" bar | the earth: the [earth module](#modules) on the stars (the globe as it is now, turning once in three minutes where the panel moves, with whether it is day or night at your place, the sunrise, the sunset and the day's length beside it), the time in four other places on clock faces, the time with its seconds and the date, and the moon as it is lit tonight. Without a place the globe faces your time zone and stands alone. `terra-1920x720` (12.3"), `terra-vertical` and `terra-480x480` (round: the globe over the time) |
| `arena` | 8.8" / 9.2" bar | for game mode, made of [modules](#modules): the game's frame rate large with its 1% low, frame time and its course, the CPU and the GPU as instruments, every core's load and the temperatures; the first screen game mode's page offers |
| `round-report` | 8.8" / 9.2" bar | what the `memory` service shows after a game (`report_theme`), in four cards: the round (the game's name, with its logo where the `game` service kept one, when and how long it was, the average frame rate large against the average of the earlier rounds, and what all its frames came to: the 1% and 0.1% lows, the mean and the longest frame time, each against the earlier rounds), the share of the round at each frame rate with a tick where the earlier rounds' average stands and who held the rate down as one bar (the GPU's share from the left and the CPU's from the right, the frame cap's between them), the CPU's and the GPU's temperature over the round as two curves on one scale, and the highest temperatures, power (the PC's last, with the power service) and video memory against their average. A round recorded before its frames were counted shows the means of the seconds' 1% lows and frame times, and a dash for the temperature. It reads the `report.*` readings ([Plugins](PLUGINS.md#the-round-report)), so its headings follow the language of the panel; a first round says so and shows no comparison |
| `lumen-companion` | 8.8" / 9.2" bar | for a [second panel](CONFIGURATION.md#more-panels-at-once) beside Lumen, what Lumen does not show: every core of the processor, the temperatures with the fans turning, the drives and the processes that take the most; the app offers it for a panel added beside Lumen |
| `arena-companion` | 8.8" / 9.2" bar | for a second panel beside Arena while a game runs: the temperatures large with the fans turning, every core and what takes the most besides the game; a panel added gets it for the game's page (`game_theme`) |
| `libre-default` | 3.5" | two lit rings, the CPU's temperature, the disk and the network, a history that scrolls past at SPUR II's pace, and a small slot in the corner: what plays, the weather or the day |

Each screen of the bars has a version for a bar on end (480×1920): `lumen-vertical`,
`studio-vertical`, `encore-vertical`, `nimbus-vertical`, `almanac-vertical`,
`almanac-analog-vertical`, `arena-vertical`, `terra-vertical`, `round-report-vertical`, `lumen-companion-vertical`
and `arena-companion-vertical`, laid out anew, clear of the strip the 9.2" bar's frame hides on the left. A
theme of your own gets one the same way: a theme named `<id>-vertical` is shown in place of
`<id>` where `device.orientation = "portrait"` ([a panel on
end](CONFIGURATION.md#a-panel-on-end)), and the lists show the two as one.

**Every panel in its own size.** On a panel that has no version of its own, a theme of Libre
Panel's shows its version made for the shape nearest to the panel's, laid out on the panel's
size (as *adapt* in the editor scales it): the 12.3"'s on the 4.6" (960×320) and Thermalright's
6.86" (1280×480), the 5.2"'s on the 5", 7" and 8", the 9.2"'s on the 11.3" bars, the round
2.1"'s on NZXT's round screens, the bar on end's on the 4.6" on end. Before, such a panel got
the theme of another shape scaled into its frame, with bars round it. A version made for a
size goes first; the ZC-360's small screens (640×180) have their own and lend them to none.
A square version (made for the round panels, its rings round the rim) is laid out on square
panels only: the 4:3 pump screen of JONSBO's TF3 (640×480) takes the 5.2"'s. Lumen, Studio,
Encore, Nimbus, Almanac, Arena and Terra each have a version for the 12.3", the 5.2" (16:9),
the round 2.1" and 2.8", bars on end and WeAct's 0.96" (160×80: each family's one thing
large, `lumen-160x80` and the others), so every panel Libre Panel drives shows them laid out
for it, but the ZC-360's long strip (1920×180), which Lumen alone has a version for.

**Versions: one theme, a layout for each shape.** This is the format of a theme that fits
every panel, Libre Panel's own and yours alike. A theme's versions are folders beside it,
named after it with the size each is made for (`mine-1920x720`, `mine-480x480`) or, for a
bar on end, with `-vertical`. A panel shows the version made for its size; on a panel no
version is made for, the version for the nearest shape (long bar, very long bar, 16:9, 3:2,
square, round, on end) is laid out on its size; a version made by hand for a size always
wins there. To make one, open *Every panel size* in Design (the theme's menu) and click
*Make a version for this size* under a panel: the version begins as that panel shows the
theme now (laid out from the nearest shape, or scaled into it), the panel shows it from then
on, and Design opens it for you to change. A theme of your own with versions for more than
one size is laid out like Libre Panel's own; one made for a single size is drawn as it is,
scaled into the panel (adapt it in Design).

A `config.toml` without a `theme` shows `lumen` on the bars (a frame at least 3.5 times as
long as it is high, such as 1920×480) and on the round panels it has a version for, and
`libre-default` on every other panel
([the theme on the panel](CONFIGURATION.md#the-theme-on-the-panel)).

A few things they do that a theme of your own can do too:

- **What plays, else the weather, else the day.** A `cards` slot with the items
  `playback`, `forecast` and `date` (Studio, Libre Default): the day takes the card
  when there is neither a track nor weather (the weather is off until you set a
  place). Lumen's slot leaves its `items` empty and so takes the cards you choose on
  Start (*Cards on the panel*, config.toml `cards`: `playback`, `ai`, `forecast` and
  `date` unless you change them), one choice for every version of Lumen: the first with
  something to show, or each in turn for its minutes, with the transition you choose.
- **A date that steps aside.** Studio's date under the clock is two widgets,
  one with `"needs": "weather.temperature"`, one with `"needs":
  "!weather.temperature, media.title"`: the date shows while the card shows
  something else, and steps aside while the card shows the day.
- **Fans by the names they have.** Lumen turns `gpu.fan` and the board's
  first three fans as LibreHardwareMonitor names them (`fan.lpc.fan_1` ...;
  Linux names the fans of the mainboard's Super I/O chip the same way),
  each with `"needs"` on its own reading, so a fan that is not there leaves
  no gap behind; their names come from the readings (`"format":
  "{label:upper}"`): the user's own, else FanControl's, else the sensor's
  ([hardware names](CONFIGURATION.md#hardware-names)), as the SPUR II
  themes do too. Where a PC names its fans otherwise (the board's
  controller, a cooler on USB), a [list](#lists) of `fan.*` with `"needs":
  "!gpu.fan, !fan.lpc.fan_1"` shows them instead.
- **The cover behind everything.** Encore's first widget is the cover (`@media.cover`)
  across the whole panel with `"blur": 56` and `"needs": "media.title"`, under a veil (a
  `rect` whose `color` and `color2` run from a light to a dark shade of the background,
  `"gradient": "horizontal"`): the colours of what plays fill the screen, and the clock on the
  far side stays calm.
- **Their own words in your language.** A `text` with `"translate": true` shows Libre Panel's
  own words in the panel's language (Encore's "Nothing playing", Almanac's "Week"); the state
  of the player is a reading the renderer translates (`media.state`, as `{value:upper}`).
- **A backdrop of their own.** Lumen's background is a picture in its folder
  (`assets/backdrop.png`): the dark gradient of the app with a dot every 22 px,
  as the editor's stage has it.
- **The grid as a ruler.** The cards are modules on a fine grid (96 × 48
  cells on Lumen), placed where the plain widgets around them leave room. A
  module that covers fewer than two rows of cells keeps its compact looks:
  Libre Default's corner is one row of a 5 × 4 grid with `"forecast": "off"`,
  so the weather in it is a symbol, a temperature and the sky, and the day a
  calendar sheet without the month.

On a smaller panel (*adapt* in the editor) the modules lay themselves out for
their new size, and the other widgets, and the room their texts may take,
scale with the panel.

### Weather symbols

A `symbol` draws the weather of a code sensor (`weather.code` by default, or
`weather.hour.3.code`, `weather.day.1.code` ...) as the weather card of SPUR II
does, and it moves: the sun's rays turn, rain, drizzle and snow fall, clouds
drift and breathe, stars twinkle at night, fog sways and a bolt flashes every few
seconds. It shows a clear sky, mostly clear, partly cloudy, overcast, fog,
drizzle, rain, snow or a thunderstorm, by day or by night: the forecast's `.day`
reading says which for its hours, `weather.is_day` for now, else the clock. A
code it does not know, or no reading at all, is a cloud.

- `size` (64) is its edge; `color` is the colour of the clouds and the moon. The
  sun and bolts take the palette's `warn`, rain its `accent`, snow its `text`.
- `moving` off lets it stand. It moves where the panel is driven faster than once
  a second (video mode, or `fps` above 1); in the editor's preview and on a panel
  that gets one picture a second it stands, in its resting places.
- `offset` shifts its motion by that many seconds: give the symbols of a row
  different ones, or six clouds drift in step.
- Its shapes are [Meteocons'](https://meteocons.com/) (Bas Milius, MIT): a cloud
  of one clean outline, a sun with eight round rays, a crescent moon. `finish`
  `lit` makes them frosted glass lit from above: the fill lighter at the top, a
  fine edge of light along the top of each outline, a sun that glows, a bolt that
  flashes brighter. A cloud is milky glass: the sun or the moon behind it shows
  through only as its glow, where the cloud is at that moment, and the cloud in
  front shades the one behind it. The default draws them flat, each shape in its
  colour. `facet` and `acrylic` are not there for a symbol.
- `pack` is its look: `classic`, the first, as above, or `vivid`, with more to
  it: the sun glows in a corona that breathes, a bolt lights its cloud from
  within, snow falls as crystals that turn. From 120 px it has more still: the
  rays pulse, rain falls near and far and splashes where it lands, crystals sink
  near and far, a storm pours, fog has a fifth band, and on a clear night more
  stars shine and a shooting star crosses now and then. `auto` (the default)
  takes the look the user chose (*Settings → Weather and place*, `symbols` in
  config.toml), else `vivid`. A `moon` widget takes the same.

A symbol is made of layers drawn once for a kind of weather, a size and the
colours, and kept; a frame only moves, turns and fades them over each other, and
the picture of a step of 1/25 s is kept too, so a panel at 50 frames a second
draws every second frame for free. Small symbols (under 120 px) move a little
quicker than big ones: the paths are the same share of the size, but of a third of
the pixels.

### Downloads

A `downloads` widget draws a download as the inset of SPUR II's Studio screen
does. At the top stand the phase (Download, Paused, Installation, Done), the
source (Steam or Browser) and, to the right, the name, with `+2` where more
downloads run; under them a progress, and under that two readings: the rate and
the time left (or, where the time is not known, what is loaded), and the loaded
amount against the whole (`9.3 / 24.1 GB`, with a `≈` in front where it is
worked out from the rate). A finished download shows its size and how long it
took, one that is being installed what it loaded and how long it took. On the
right the rate of the last three minutes is a curve that grows from its bottom
edge, on a scale of its own highest value.

It reads the state that the built-in `downloads` service publishes
([Plugins](PLUGINS.md#the-downloads-state)); `state` names another state of that
shape. Where nothing downloads it draws nothing, or `empty` (for example "No
download running"). A state that is not what the service sends (a missing or odd
field) is read as far as it goes: the widget never fails.

- The progress is the share of `total` that is loaded, in `color2`; `done`
  colours a finished download and `muted` a paused one. A download of unknown
  size (a browser's) has no share: a stretch of light runs to and fro in the
  groove, and stands while it is paused. `background` is the groove.
- `font` sets the heading and the numbers, `label_font` the names, `color` the
  numbers and `muted` their names.
- The card is laid out in the numbers of the inset (596 × 130 px) and scaled to
  `w` × `h`. A box that is less than 2.4 times as wide as it is high puts the
  graph under the readings and the name on a line of its own, so a tall
  card is as legible as a wide one.
- `finish` `lit` makes the progress light in its groove (`glow` its glow), as
  a lit bar; the default draws a flat bar. Everything but a running stretch is
  drawn once per state (the service publishes one a second) and kept.

## Modules

A module is a building block that fills cells of the theme's grid and lays
itself out for its size, the way home-screen widgets do: the larger it is,
the more it shows. A CPU ring of 1×1 cells shows the load; 2×1 adds the
processor's name, temperature and power; 3×1 or 2×2 a history graph.

```json
"grid": { "columns": 8, "rows": 2 },
"widgets": [
  { "type": "module", "id": "clock", "module": "clock", "col": 0, "row": 0, "cols": 3 },
  { "type": "module", "id": "cpu", "module": "ring", "source": "cpu", "col": 5, "row": 0, "cols": 3 },
  { "type": "module", "id": "gpu", "module": "ring", "source": "gpu", "col": 5, "row": 1, "cols": 3 }
]
```

| `module` | shows | `source` |
|---|---|---|
| `clock` | time, seconds when wide, date; hours over minutes when tall | |
| `date` | a calendar sheet: day, weekday, month; the month's days beside or under it when large | |
| `weather` | symbol, temperature, sky; feels-like, humidity and wind; a forecast when there is room: as columns when long (3 × 1) or big, as rows when tall; days and hours together on a big wide one (4 × 2); a calendar while the weather is off | `fallback` (`none`: it says that no weather is set up instead of showing the date, for a screen beside one with the date) |
| `outlook` | the next days, today first, at most a week: each with its name, a symbol that moves, the high and the low and the chance of rain; side by side when long, one under the other when tall or big; while the weather is off, a line that says where it is set. Lit by itself, as the cards | |
| `ring` | a ring with the load; details, the hardware's name and a history graph as it grows | `cpu`, `gpu`, `mem`, `disk`, or `sensor`: a reading of your own, see below |
| `stat` | a large number; a bar, a history graph and details as it grows | as `ring`, `net`, or `sensor` with `sensor` and `format` |
| `huge` | one reading as large as the card allows, its name small above it; orange from 80 °C and red from 90 °C (a share: 85 and 95 %), as High Contrast shows the temperatures | as `stat` |
| `graph` | a history graph under its name and value | as `stat` |
| `bars` | rows with bars for CPU, RAM, disk and GPU, as many as fit | |
| `network` | download and upload; graphs when wide or large | |
| `system` | names of processor and graphics card, uptime; the memory's name too when there is room for a fourth row | |
| `text` | a title (`text`) with an accent line | |
| `temps` | every temperature as a bar, CPU and GPU first, warm and hot in `warn` and `crit`; the fans beside them when long, below when big, each turning with its speed (as Lumen's) | `items`; `fans` (at most so many, 6; 0: none) and `fan_items` (which, as `items`; empty: the GPU fan first, then the others) |
| `cores` | the load of every core (its threads together, where the processor says which they are: `cpu.pcore.*`): tiles when small, columns when wide; the processor's load beside the title and its history when big | `threads` (every thread instead), `total` (`false`: without the processor's load and its history, for a screen beside one that shows them); `items` (the cores' readings of your own instead, another computer's for one: `mqtt.proxmox.cpu.core.*`, as in a list) and `sensor` (the whole processor's load to go with them; empty: this PC's) |
| `drives` | every drive: how full and how much is free; reading and writing when big | `items` |
| `processes` | the programs that use the most processor time, or memory (`sort`: `cpu` or `memory`); a program's processes count once | |
| `netinfo` | IP address, ping, download, upload, today's traffic, as many as fit; the ping's history when big | |
| `battery` | a battery filled to its charge, charging or not, the time left; its history when wide or big; "No battery" on a desktop | |
| `values` | readings of your choice as tiles: a small dashboard (`items`, default CPU, GPU, RAM, temperatures, download), each in `format` where it has one (a list's: `{value} · {.cpu:.0f} %` makes a tile of two readings for each entry) | `items`, `format` |
| `sun` | sunrise and sunset under the day's arc, the moon's phase beside or below; daylight and the next full moon when big. Needs the place in `[weather]` (latitude, longitude) for the sun; without it the moon alone | |
| `moon` | the moon as it is lit tonight, large: its phase, how much of it is lit, and the days until the next full moon and new moon; it needs no place | |
| `earth` | the earth as it is now: the globe (the [`earth` widget](#widgets)), and beside or under it whether it is day or night at your place, the sunrise and sunset and the day's length; it turns once in three minutes where the panel moves (`moving` off: it faces your place). Without a place (`[weather]` latitude and longitude) the globe faces your time zone and stands alone. A [card](#cards) too | `moving` |
| `analog` | a clock face; time and date beside it when wide (`timezone` for another place's time) | |
| `world` | the time in other places: rows, tiles, or clock faces when big (`items`: `Asia/Tokyo = Tokyo`, one per line) | `items` |
| `countdown` | the days, hours or minutes until `target`; the time left in the day for a time, the date when there is room. The `title` names it | |
| `image` | a picture filling the cells, or several in turn (`items`: one per line from the theme folder, `assets/*.jpg` takes a folder; `seconds` each; `speed` plays videos and animated pictures slower or faster, as the `image` widget's); the `title` as a caption | |
| `music` | what is playing: cover, title, artist, album, progress and times; "Nothing playing" otherwise | |
| `volume` | the volume: a speaker, the level in percent and levels that rise as on a mixer; muted, the speaker crossed and the word; upright in a tall module. Read by the `audio` source | |
| `agenda` | the next events of your calendars, the one going on marked; two columns when long | |
| `game` | the frame rate of the game being played, its 1% lows and frame time; the history when long or big; "No game running" otherwise ([PresentMon](CONFIGURATION.md#more-sensor-sources), MangoHud on Linux) | `top`: the history from 0 to this many frames a second, its scale fixed (175; 0: a top of its own, in steps of 30 fps) |
| `ping` | how long the internet takes to answer (`net.ping`, the host of `[sensors.psutil] ping`), the share of tries without an answer and the host; the history when long or big | `target`: which host of `[sensors.psutil] ping` (1, the first, to 4) |
| `timer` | the time left of the [timer](CONFIGURATION.md#timer) in a ring that fills as it runs, whether it is focus or break, and the rounds when long | |
| `mic` | whether the microphone is muted: the crossed symbol and "Muted" in the critical colour while it is, calm while it is on, "No microphone" where there is none (`audio.mic.muted`) | |
| `power` | the watts the PC draws now; the energy of today and of the month and what they cost, where there is room; the history when long ([Power use](CONFIGURATION.md#power-use)) | |
| `ups` | the battery of the UPS in large numbers; its runtime, load, power and state where there is room; the history when long ([the UPS](CONFIGURATION.md#more-sensor-sources)) | |
| `ai` | what Claude Code and Codex do: the sign of each (working, waiting for you, idle, not running), the tool at work or the model, what the session is called where there is room for it, and the plan's limits of five hours and of the week with the time until they begin anew; side by side when wide; of both, while one is not running, the other alone across the module; one alone (Claude Code) also how full its context is; `local`: a model server of your own (llama.cpp's, Ollama) with its model and the tokens of the day ([AI activity](CONFIGURATION.md#ai-activity), [a model server of your own](CONFIGURATION.md#a-model-server-of-your-own)) | `agent` (`both`, `claude`, `codex` or `local`) |
| `playback` | the playback card of SPUR II's Studio screen: cover, state, title, artist, app and progress ([Cards](#cards)); the music module where it is small | |
| `forecast` | the weather card of the Studio screen: a moving symbol, the temperature and the day's range, the details, the rain and the sun, the next hours ([Cards](#cards)); the weather module where it is small | |
| `download` | the download card: the Studio's inset for a download ([Cards](#cards)); "No download running" otherwise | |
| `instrument` | a ring with its number inside and the readings of the part beside or below it, or a fan with its speed ([Cards](#cards)) | `cpu`, `gpu`, `mem`, `disk`, `fan` (with `sensor`), or `sensor`: a reading of your own |
| `cards` | a slot that shows one of several cards (`items`) and changes with the ignition line ([Cards](#cards)) | `items` |
| `netcard` | a slot of a download card and the network card ([Cards](#cards)) | |

- `col`, `row` place the module, `cols`, `rows` give its size in cells. A
  module that would reach past the grid is moved in.
- `title` replaces the module's own name, `color` (a colour or `@palette`
  entry) the look's colour for its source.
- `source` `sensor` on a `ring` or an `instrument`: the ring shows `sensor`, any reading (an
  MQTT value, `fan.dell.*`), from `min` (empty: 0) at its start to `max` (empty: 100) when it
  is full; the number in it in `format`, else as Libre Panel shows the reading elsewhere, else
  with the unit it comes with, the number and its unit in the middle of the ring for what they
  show ("6.9 %" as "3204 MHz"); under it `title`, else the reading's name: Libre Panel's,
  else the last part of its key, or the part before it where the last only says how it is
  counted (`percent`, `pct`, `value`, `state`: `mqtt.mac.system.cpu.percent` is "cpu"). A ring
  module shows its history as it grows, an instrument the rows `items` names (none of a
  part's; the numbers of a reading with a unit of its own in a column four digits wide, as
  MHz and RPM have). In Design: *Shows → Any sensor*, with *Title* beside *Sensor*.
- `fallback`: what a module shows when its source has no readings. `auto`
  shows the disk instead of a missing GPU; `none` leaves the cells empty; or
  name a source. The weather module's `none` says that no weather is set up
  where the date would stand in for it.
- `card`: `auto` (cards for all but `clock`, `text`, `analog` and `image`), `on` or `off`.
- `forecast` (weather): `auto` (days; days and hours on a big wide module),
  `days`, `hours`, `both` or `off`; `step` is the hours between two hourly
  columns (1–6; 0, the default, is 3 for the weather module and 1 for the
  weather card).
- `items` (temps, drives, values): the readings to show, written as for a
  [list](#lists); empty shows the module's own. For `world` the places, for
  `image` the pictures, for `cards` the cards.
- `format` (temps, drives, values): the entries' format, written as for a
  [list](#lists), with the readings beside each entry's (`{.cpu}`); empty: the
  module's own (`{value:.0f}°C`, `{value:.0f}%`, `auto`). The fans of `temps`
  keep theirs. For a module of a `sensor` its number's, see `source` above.
- `timezone` (analog), `target` (countdown), `seconds` (image): see the table.
- `time` (playback, music): the time at the right of the progress, `total` (the track's
  length, `3:47`; the default) or `remaining` (what is left, `-2:24`).
- Labels follow the language: "Temp" reads "Temp." in German.

### Cards

The cards of SPUR II's Studio screen are modules (Lumen's card slot and Studio show them). A card is laid out in the numbers
of the card it comes from (376 px tall on the 1920 × 480 bar) and scaled with its
module, so it looks as that card does at its size. Where the module is too small or
too narrow for that, the older module of its kind takes over: the weather card is
the weather module, the playback card the music module, the network card the
network module. Cards are lit by themselves: a module's `finish` is `auto` (its
kind's own: `lit` for a card, flat for the others), and the theme may name one.
Values are light in their grooves, the weather symbols are frosted glass, and frames
are flat thin lines in their colour: a card has no bevel and no trough.

- **`playback`** (3 × 2): the cover (`media.cover`; a note where there is none),
  a sign and a word for the state (*Now playing* or *Paused*), the title and the
  artist, the app that plays it with its icon (`media.app_icon`) and name, the
  progress (`media.progress`) with the time played and the length, or with `time`
  `remaining` the time left, counting down with a minus (`-2:24`, from
  `media.remaining`). Without a track: a note and "Nothing playing". The state's sign and
  the progress are in the colour the cover carries (`@cover`), as in the Studio;
  `color` sets one.
- **`forecast`** (3 × 2): a moving symbol ([Weather symbols](#weather-symbols)),
  the temperature with the day's high and low, the sky, how it feels, the wind and
  the humidity, the rain of the next two hours (`weather.rain.text`, in the `gpu`
  colour where it will rain), the sun's way today (a `sunpath`: on a tall card
  beside the rain with sunrise's and sunset's times, on the bar's under the symbol
  with the time that comes next, `sun.set` by day and `sun.next_rise` by night; in
  words where it has no room), and under them the next hours as columns: time,
  symbol, temperature and the chance of rain as a bar. As many hours fit as the
  width allows, `step` hours apart (1); `moving` off lets the symbols stand. It has
  no heading (what it shows is plain to see), unless `title` gives it one: then
  the title stands over the temperature, which is a little smaller for it. Without
  weather it is a calendar sheet.
- **`instrument`** (1 × 2): a ring with the load of `source` (`cpu`, `gpu`, `mem`,
  `disk`) as light in its groove, the number inside with a small unit, the name
  under it and the part's readings (temperature, power, clock ...) as rows, as many
  as fit; a wide module puts the name and rows beside the ring. The temperature
  goes warm and hot. The RAM's rows are what is free (`mem.free`), the modules'
  temperature (`mem.temp`) and the speed they run at (`mem.speed`, in MT/s); a
  reading the PC cannot give stays on show as `--` with its name, as in the Studio,
  where the other parts leave such a row out. `items` names the rows yourself, a reading a
  line and a name if you like (`cpu.load = Load`, `mqtt.nas.storage.volumes.0.used = Vol 1`):
  a reading Libre Panel shows somewhere of its own keeps its format and name from there
  (`cpu.load` 38 %, `gpu.fan` in RPM), any other shows its number with the unit it comes with
  (`{value:auto} {unit}`); in Design it is the module's *Readings*. `source` `fan` makes it a fan: the rotor of the
  [`fan` widget](#fans) in its ring, which turns with the speed, with the fan's
  name and its speed in RPM beside it or under it; `sensor` names the fan
  (`fan.cpu`; default `gpu.fan`), `color` sets its colour.
- **`download`** (2 × 1): the [download widget](#downloads) in a card, with the
  `net` colour.
- **`netcard`** (2 × 1): a slot of the download card and **`net`**, the network:
  how the PC is connected at the top left (its symbol, a cable's plug or Wi-Fi's
  arcs as strong as its signal, and `net.link.text`), the upload and the download
  with their rates, each by its arrow on a faint disc of its tone, and beside them
  the history of both as the rows stand, the upload above a line in a paler tone of
  the `net` colour, the download hanging below it in the colour itself, each with a
  dot at its newest end. It has no heading: what it shows is plain to see.

**Slots.** `cards` holds the cards its `items` name, one per line (`playback`,
`forecast`, `download`, `instrument`, `net`, ... any module kind but a slot), and
shows the first that has something to show, else the first one in its empty look.
With `order` `turns` (`first` by default) the cards take turns instead, as the screens of
a [sequence](CONFIGURATION.md#screens-in-turn) do: each is on show for its time, then the
next that has something to show; one with nothing to show is passed over, and the card on
show gives way at once when it runs out (the music stops). A line names its card's time
after `for` (`forecast for 5m`, `analog for 90s`, `date for 1h`; a bare number is minutes,
5 s to 24 h), else the slot's `turn` minutes (5). Empty `items` leave the cards to the
person: those chosen on Start (config.toml `cards`, `card_order` and `card_transition`),
as Lumen's do, so one choice holds for all of them; drawn without settings, `playback`,
`ai`, `forecast` and `date`, the first with something to show, with the line of light.

| card | has something to show |
|---|---|
| `playback`, `music` | a track plays, or was paused less than `hold` minutes ago (2): a paused track stays, you will want it again |
| `forecast`, `weather` | the weather is there (`weather.temperature`) |
| `ai` | Claude Code or Codex works or waits for you (`ai.<agent>.busy` 1 or 2), or did so less than 45 s ago: between two prompts the card stays ([AI activity](CONFIGURATION.md#ai-activity)) |
| `download` | a download runs (a finished one for 6 s) |
| any other | always |

A line brings its own rule after `if`: `forecast if weather.temperature` or
`playback if media.playing=1, !game.fps`: conditions as `needs` has them, separated
by commas; the rule replaces the card's own. The time comes before it: `forecast for 10m
if weather.temperature`. A line that names no card is left out, `#` starts a comment.

**A change** takes `change` seconds (0.6) and moves as `transition` says; by default
(`light`) as the Studio screen does: a line of light ignites at the slot's top edge, the
card on show rolls up into it, and the new card rolls down out of it. What the old card
shows while it goes is what it showed last: its track is gone from the readings, its words
are not. The time is the frame's planned time, so a change takes as long at 50 frames a
second as at 5; on a panel that gets one picture a second it is a cut. A change that is
under way is finished before the next begins.

| `transition` | from one card to the next |
|---|---|
| `light` | the old card rolls up into a line of light at the top edge, the new one rolls down out of it (the default) |
| `fade` | the old card fades out and the new one in, the second beginning as the first ends |
| `slide` | the new card comes in from the right and pushes the old one out to the left, a gap between them |
| `rise` | the new card comes up from below and pushes the old one out at the top |
| `wipe` | a beam of light sweeps across from the left, the new card behind it |
| `cut` | the new card is there at once |
| `random` | one of `light`, `fade`, `slide`, `rise` and `wipe`, another each time |

**A new track** on the playback card that stays on show does not roll: with `slide` (seconds;
0, none, by default) the content of the card moves out to the left and
the new track's moves in from the right, a gap between them (48 px on a panel 480 px tall,
scaled with it) that closes as it arrives, as SPUR II's Studio does it: one movement for a new
track, none while a track plays. What moves out is what the card showed last; the frame stays
and changes its colour with the cover as above. A pause, a cover that comes late and a change
of cards are no new track. It takes the frame's planned time, and is a cut where a change is.

The slot's frame is a thin flat line in the colour of the card on show: the colour
that carries the cover, the weather's (the sun's by day, the clouds' by night, rain's,
snow's, a storm's, grey for overcast), the network's, else `accent`; `color` sets one
for all cards. It changes its colour over half a second, also for a new track. With
`"style": {"card": "flat"}` or `"none"` a slot has no frame line, only the light.

Only the card on show is drawn. Every card of a slot is made once with the first
frame, so the first change does not stall the panel; pieces are kept as for any
widget. Both paths work: video mode plays the change at the panel's frame rate and
the picture-a-second path cuts.

**The grid.** `"grid": {"columns": 0, "rows": 0, "gap": 0, "margin": 0}`; 0
means automatic: cells of about half the panel's short side (8×2 on a 9.2"
bar, 3×2 on a 3.5" panel) that keep clear of strips the bezel hides. In
Design, a theme without a grid gets a fine one with its first module: 48 cells
along the short side, a pixel apart (`"gap": 1`), as Lumen's big themes have,
so a module goes anywhere (the automatic grid gave it four places on a
480×480 panel). *Finer grid* under the theme's *Grid of the modules* splits
the cells of a coarse grid, the gap and margins kept and each module on the
same pixels in as many more cells.

**The look.** Modules paint with palette roles: `bg`, `bg2` (the backdrop's
gradient), `surface`, `line`, `track`, `text`, `text2`, `text3`, `accent`,
`cpu`, `gpu`, `mem`, `disk`, `net`, `warn`, `crit`; missing roles come from
the Arctic look. `"style"` sets the rest:

```json
"style": { "card": "glass", "radius": 18, "glow": 0.6, "backdrop": "gradient",
           "display_font": "builtin:Barlow-SemiBold", "text_font": "builtin:Barlow-Medium" }
```

`card` is `glass`, `flat`, `outline` or `none`; `radius` is the corner of a
card 200 px tall (smaller cards get smaller corners); `glow` 0–1 scales the
light on rings, graphs and the clock; `card_opacity` (0.4–1, 1 when left
out) is how much of the background the cards cover: the module cards'
surface, and every rect filled with the palette's `@surface`, which is how a
theme's own frames are cards; what is on them stays as it is. Libre Panel's
own themes let a little of it through, just enough to be seen (Terra 0.6, Lumen,
Almanac and Nimbus 0.7, Arena and the round report 0.8, Studio and Agents 0.85,
Encore 0.9, whose cards lie over the cover; the contrast of the text against
what is behind it falls by 3 % at most), the v2 screens more, so their light shows (Lumen v2
0.58, Arena v2 0.68, Encore v2 0.78); High Contrast covers it.
The person's `card_opacity` in config.toml (*Settings → Panel → Card
opacity*) holds for every theme and goes before the theme's. The editor's
looks (Arctic, Libre, Neon, Graphite, Paper, Sunset, Mono, High Contrast) set
palette and style in one go.

**One design.** The looks are in `rust/theme/src/design.rs`, and with them the
look each family of built-in themes wears and what it has of its own: Lumen,
Encore, Almanac, Nimbus, Terra (its accent the blue of the sea), Libre Default,
Column, Orbit, Slate and Pico wear Libre, the app's own colours; Arena, the round
report (it follows a game on Arena), Agents and Studio (its frames lighter, the disk
green) wear Arctic; High Contrast wears its own. A built-in theme holds its colours and cards in its
theme.json as every theme does, its background as `@bg` and `@bg2`;
`python tools/design.py --write` writes the design into the themes, and a test
checks that each holds its family's, so a colour changed in the design reaches
every theme that wears it. The start screens, the app's icon, the editor's
building blocks and a message's card on a theme without colours for it are in the
Libre look. A module's type and room come from one measure each: its small labels
are 7.5 % of its box's shorter side (9 to 22 px), every size of type in it a
multiple of theirs, and its card's padding 10 % (6 to 26 px).

### Light colours

For a white PC, `light_colours = true` in config.toml (*Settings → Panel →
Colours → Light colours*) draws every theme on a light ground, each in its own
colours (`rust/theme/src/light.rs`). Each colour is worked out anew in OKLab by
the job it does: the ground (the palette's `bg`, `bg2` and `surface`, and any
colour darker than a lightness of 0.26) turns light in the same order, the gaps
between its colours wider, so a card a shade lighter than the ground on black
is white on light grey; ink (lines, tracks, texts, nearly grey colours) turns
dark, the brightest text the darkest; colours keep their hue, at a lightness
that reads on a light ground (0.56, yellows and greens a little lighter) and a
little more saturated. Black, the ground of the plainest themes, turns white.
A dark look turned light this way comes within 0.05 of the lightness of the
Paper look, made by hand for a light ground, role by role; over the built-in
themes, the texts read at least 4:1 against the ground and the cards, the
colours of the readings at least 2.5:1.

What gives light on a dark ground is drawn for a light one: the `lit` finish's
rings and bars are drawn `flat` (their light runs towards white), glows are a
third as strong, and a background picture goes (the gradient of its colours
stays). The weather's symbols stay lit, their clouds and the moon a light grey.
A theme of your own is drawn the same way; for a light theme made by hand, make
it with light colours and leave `light_colours` off.

Modules and plain widgets mix: plain widgets are drawn in their order, a
module's parts where the module is in the list.

## Look and finish

The look of SPUR II in two parts: the theme's `look` block for the whole
panel, and a widget's `finish` for its shape. A theme with neither costs
nothing extra. The app's *Look* view sets them: the grid, and the finish and
glow of each kind of element.

```json
"look": {
  "grid": { "spacing": 8, "major": 5 }
}
```

A block that is missing (or `false`) is off; `true` or `{}` turns it on with
its defaults. Blocks this version does not know are kept with a warning, so
a theme from a newer version loses nothing when the editor saves it. The
panel light (`light`), the depth dust (`dust`) and the ridges of rects
(`ridge`) went in 0.8.0: a theme that has them loads without them,
and without a warning.

**`grid`** lays thin lines every `spacing` px (2–400, default 8) from the top
left, every `major`-th one stronger (0: none; default 5). They lie over the
backdrop (full-panel `rect`s at the start of the widget list) and under every
other widget, and are drawn once. `color` and `major_color` default to the
palette's `grid` and `grid_major`, else to a breath away from the background
colour (the strong lines twice as far); `alpha` (0–1) dims both.

**`finish`** is `flat` (the default: the widget as it always looked), `lit`,
`facet` or `acrylic`. A widget keeps its place and size in any finish. `facet`
is a flat top in the widget's own colour with a sharp bevel and `acrylic` its
lettering lit from within, see [Facets](#facets).

`lit` draws SPUR II's light, in the widget's colours and at its size. A
value is light, not a body: a core that runs towards white in a soft halo of
its colour, lying in a groove (the widget's `background`), its scale.

- A `bar`'s value is a pill of light with round ends along the middle of its
  groove (0.62 of its thickness); its end moves in fractions of a pixel, and
  `segments` are pills of their own. `color2` and `color_rules` colour it as
  they colour a flat bar. `glow` (with `glow_radius`) is SPUR II's bar glow,
  light added over the bar: dim along the lit part, rising to the head,
  which runs towards white. `glow_area` (`[x, y, w, h]` on the panel) keeps
  it inside that box, worked out over it at a quarter of the size, as SPUR
  II's glow zones; without it, the glow lies around the bar.
- A `gauge`'s value is a thin arc of the same light on the middle of its
  groove (0.6 of `thickness`), from `start_angle`, with square ends; the
  glow is the arc's own halo.
- A `graph` keeps its fill; its line is light (its core runs towards white)
  in a soft halo of its colour (`glow`, `glow_radius`).
- A `text` or `metric` glows as SPUR II's headings and labels do: its
  colours, blurred by `glow_radius` and `glow` of them, are light added over
  the text and around it (flat, the glow lies beneath the text), inside its
  `glow_area` if it has one. `opacity` fades the letters and not their
  light: at `0` only the light is left, so a copy of a word glows over the
  word itself, as SPUR II's wordmark does.
- Weather icons (`icon` `weather` and the symbols `sun`, `moon`, `partly`,
  `cloud`, `fog`, `rain`, `snow`, `storm`) are the [weather
  symbols](#weather-symbols) of their kind, lit and standing still: clouds and
  the moon in the icon's `color`, the sun and bolts in the palette's `warn`,
  rain in `accent`, snow in `text`; fog is a cloud over bands of mist. Other
  icons stay line icons.
- A `downloads` widget's progress is light in its groove, as a bar's.
- A `module` hands its finish to its parts: a weather module with
  `"finish": "lit"` shows a lit symbol, a ring module a lit ring. The default for
  a module is `auto`: its kind's own, which is `lit` for a [card](#cards) and flat
  for the rest.

Where light does not read, a widget is drawn flat: bars and rings thinner
than 2 px, icons under 16 px. A finish a type does not have (`lit` on a
line icon) draws it flat, and the theme loader warns once per type. The weather
symbols' layers are made before the first frame, a few milliseconds each, and
kept.

## Format strings

`format` uses Python format syntax with the fields `{value}`, `{unit}` and
`{label}`: the reading, its unit and its name. A list's `format` and
`detail_format` (and a list module's `format`) may also name other readings, by
their keys and beside each entry's ([Lists](#lists)), and a `text` names readings
in braces ([Widgets](#widgets)), each in any of these specs: `{cpu.load:.0f}`,
`{mqtt.nas.memory:bytes}`.

| Format | Result |
|---|---|
| `{value:.0f}{unit}` | `64°C` |
| `{value:.1f} GiB` | `15.3 GiB` |
| `{value:bytes}/s` | `2.4 MB/s` |
| `{value:bytes}` | `1.2 MB`; of a reading that comes in GB or MB (the memory's, a graphics card's) `16.4 GB` |
| `{value:duration}` | `3d 5h` |
| `{value:clock}` | `3:07` (a song's length) |
| `{value:gb}` | `13.5` (a size in GB, whatever unit the reading comes in) |
| `{value:mb} MB/s`, `{value:mb} MB` | `2.4` and `6234` (a rate or a size in MB, whatever unit the reading comes in: of a count of bytes the MB `{value:bytes}` says, a decimal below 100) |
| `{value:rate}` and `{value:rate_unit}` | `519` and `KB/s`, from 1 MB/s `1.2` and `MB/s` (a data rate: the number and its unit apart, so each can have its own font) |
| `{value:count}` | `987`, `48.2k`, `2.4M` (a count said short, the same in every language: in thousands and millions from a thousand on, a decimal below 100) |
| `{value:upper}` | `ROUND REPORT` (a text in capitals; `{label:upper}` does so for a reading's name) |
| `{value:auto} {unit}` | `83 %`, `7.3 GB` (the number as Libre Panel writes it by itself: a decimal below 10 where there is one, else none) |
| `{label}: {value:.0f}` | `CPU load: 38` |

Where the app says amounts of data in MB alone (`data_unit = "mb"`, Settings → Panel →
Amounts of data), `{value:bytes}` says a count of bytes in MB (`0.4 MB`, `2400 MB`) and
`{value:rate}` with `{value:rate_unit}` a rate in MB/s; a reading that comes in GB stays in GB.

For safety, attribute or index access (`{value.x}`, `{value[0]}`), other field
names and huge widths are rejected; the widget then shows its `fallback`.

## Sensor keys

`libre-panel sensors` lists every key available on your machine. Common ones:

| Key | Unit | Source |
|---|---|---|
| `cpu.load`, `cpu.freq`, `cpu.temp`, `cpu.power` | %, MHz, °C, W | psutil (`cpu.load`, `cpu.freq`), LibreHardwareMonitor (Windows), the `linux` source (`cpu.temp`, and `cpu.power` from the energy counters, see [Linux](CONFIGURATION.md#linux-sensors-and-panel-access)); `cpu.load` also ten times a second from `load` |
| `gpu.load`, `gpu.temp`, `gpu.power`, `gpu.fan`, `gpu.mem.load` | %, °C, W, RPM, % | LibreHardwareMonitor (Windows), the `linux` source (AMD, Intel and NVIDIA); `gpu.load` also from `load` (Windows, any vendor; Linux, AMD and NVIDIA) |
| `gpu.freq`, `gpu.mem.freq`, `gpu.mem.used`, `gpu.mem.total` | MHz, MHz, MB, MB | the card's clocks and video memory: LibreHardwareMonitor (`gpu.freq`, `gpu.mem.used`), the `linux` source |
| `gpu.fan.percent`, `gpu.mem.temp` | %, °C | the `linux` source: the fan's speed in per cent, for the drivers that tell only that (NVIDIA's before 555; `gpu.fan` is then missing, not made up), and the temperature of the card's memory (AMD) |
| `gpu.hotspot` | °C | the hottest spot of the graphics chip ("GPU Hot Spot" in LibreHardwareMonitor, "junction" in AMD's Linux driver; none where the card has no such sensor), the one of the card `gpu.temp` is read from |
| `gpu.cable.power`, `gpu.cable.current`, `gpu.cable.pin<n>.current`, `gpu.cable.pin<n>.voltage`, `gpu.cable.pin.max` | W, A, A, V, A | what flows through the graphics card's 12V-2x6 cable, measured by Thermal Grizzly's WireView Pro II between it and the card: power, current, each of the six pins (`pin1` ... `pin6`) and the pin that carries the most, the first to show a connector that is not seated well. LibreHardwareMonitor through the sensor service or its web server (Windows); the same keys whichever port it is plugged into. Its temperatures and fan are `temp.powermonitor.<name>` and `fan.powermonitor.fan` |
| `mem.load`, `mem.used`, `mem.free`, `mem.total`, `swap.load` | %, GiB | psutil; `free` is what programs can still take without the system swapping, so used and free add up to the total |
| `mem.temp`, `mem.speed` | °C, MT/s | the memory: the temperature of its hottest module (from the module's own thermal sensor, DDR4 and DDR5: LibreHardwareMonitor with administrator rights and the PawnIO driver as for the CPU's temperature; on Linux the `spd5118` and `jc42` drivers) and the speed it runs at (the firmware's SMBIOS table, the slowest module's: see [Configuration](CONFIGURATION.md#hardware-names)) |
| `disk.load`, `disk.used`, `disk.total`, `disk.read`, `disk.write` | %, GiB, B/s | psutil |
| `net.down`, `net.up` | B/s | psutil |
| `fan.<device>.<name>`, `temp.<device>.<name>` | RPM, °C | every fan and temperature: the `linux` source (`temp.k10temp.tctl`, `temp.nvme.composite`, `fan.amdgpu.0`, and the mainboard's fans as `fan.lpc.fan_1` ...), LibreHardwareMonitor (e.g. `temp.cpu.package`, `fan.gpu.gpu_fan_1`), Dell Command \| Monitor on Dell PCs (`fan.dell.processor_fan`, the [`dell` source](CONFIGURATION.md#more-sensor-sources)) |
| `cpu.core.<n>.load` | % | each core (thread), from 1; ten times a second from `load`, over the last 0.3 s |
| `cpu.pcore.<n>.load` | % | each physical core, the mean of its threads; from `load`, where a core has two and Windows or Linux tells which |
| `disk.<n>.name`, `.load`, `.used`, `.free`, `.total` | text, %, GiB | each drive, the system drive first |
| `proc.cpu.<n>.name`, `.value`; `proc.mem.<n>.name`, `.value` | text, % | the eight busiest programs by processor time (of the whole processor) and by memory; counted only while a theme shows them |
| `net.ip`, `net.ping`, `net.today.down`, `net.today.up` | text, ms, B | the address towards the internet; ping (a connection to `ping`, see the configuration; only while shown); traffic since midnight or since Libre Panel started |
| `net.ping.lost`, `net.ping.host` | %, text | of the last 20 tries of the ping, the share without an answer; the host it connects to |
| `net.ping.2` to `net.ping.4`, each with `.lost` and `.host` | ms, %, text | the other hosts `[sensors.psutil] ping` names, as the first |
| `net.link`, `net.link.kind`, `net.link.speed`, `net.link.text`, `net.wifi.signal` | text, text, Mbit/s, text, % | how the PC reaches the internet (its default route): "LAN" or "Wi-Fi" in the language, `lan` or `wlan`, the link's speed (Wi-Fi: its rate; on Linux from `iw` where it is installed), both as one says it ("Wi-Fi · 866 Mbit/s"), and the Wi-Fi's signal; read every ten seconds, only while shown |
| `battery.load`, `battery.state`, `battery.left`, `battery.plugged`, `sys.uptime` | %, text, s, 1/0, s | psutil; `state` is "On battery", "Charging" or "Charged" in the language |
| `audio.volume`, `audio.muted` | %, 1/0 | the volume of the default output (0 while muted) and whether it is muted; needs `"audio"` in `providers` (the default list has it on Windows and Linux), see [Configuration](CONFIGURATION.md#sensor-sources-and-their-order) |
| `audio.mic.muted`, `audio.mic.volume` | 1/0, % | whether the default microphone is muted, and its level; by the same source, only while shown |
| `sun.rise`, `sun.set`, `sun.noon`, `sun.next_rise`, `sun.daylight`, `sun.up`, `sun.progress`, `sun.elevation` | "07:42", s, 1/0, 0–1, ° | computed for the place in `[weather]` (no internet needed); `progress` is how much of the day has passed, empty at night |
| `time.second` | s | the seconds of the minute with their fraction (0 to 60), at the time of each frame: a bar on it runs through the minute without steps (Studio's seconds run) |
| `moon.phase`, `moon.illumination`, `moon.name`, `moon.age`, `moon.full_in`, `moon.new_in` | 0–1, %, text, days | computed; `phase` 0 new, 0.5 full; `name` in the language |
| `media.title`, `.artist`, `.album`, `.source`, `.state`, `.playing`, `.position`, `.duration`, `.remaining`, `.progress` | text, 1/0, s, 0–1 | what is playing, while a theme shows it; the cover is the picture `@media.cover`, the icon of the player `@media.app_icon` |
| `calendar.<n>.title`, `.when`, `.day`, `.time`, `.location`, `.calendar`, `.start`, `.minutes`, `.now`; `calendar.events`, `calendar.today` | text, s, min | the next events (1 = the next or the one going on), [calendars](CONFIGURATION.md#more-sensor-sources) |
| `ha.<entity id>`, `ha.<entity id>.<attribute>` | as Home Assistant says | [Home Assistant](CONFIGURATION.md#more-sensor-sources) |
| `mqtt.<topic with dots>` (`.field`, `.field.inner`, `.list.0` for JSON) | | [MQTT](CONFIGURATION.md#more-sensor-sources) |
| `game.fps`, `game.frametime`, `game.low`, `game.app` | fps, ms, fps, text | the game being played, through [PresentMon](CONFIGURATION.md#more-sensor-sources) (Windows) or MangoHud's log (Linux) |
| `json.<name>.<field>` | as the answer says | [values from JSON](CONFIGURATION.md#more-sensor-sources): an address or a file |
| `ups.charge`, `ups.runtime`, `ups.load`, `ups.power`, `ups.input`, `ups.on_battery`, `ups.status` | %, min, %, W, V, 1/0, text | [the UPS](CONFIGURATION.md#more-sensor-sources) through Network UPS Tools |
| `timer.left`, `.text`, `.running`, `.share`, `.phase`, `.rounds` | s, "24:13", 1/0, 0-1, text | the [timer](CONFIGURATION.md#timer) service |
| `power.watts`, `power.today`, `power.month`, `power.today.cost`, `power.month.cost` | W, kWh, the currency | the [power use](CONFIGURATION.md#power-use) service |
| `game.frametime_peak`, `game.limiter` | ms, text | the longest frame time since the last reading (0 while a game runs and no frame came: a graph of it never stops), and who holds the frame rate down: `cpu`, `gpu` or `cap` |
| `game.fps_avg`, `game.fps_1low`, `game.fps_01low`, `game.frametime_avg`, `game.frametime_max` | fps, fps, fps, ms, ms | what every frame of the round has come to so far: the mean frame rate, the 1 % and 0.1 % lows (the frame rate at the 99th and the 99.9th percentile of the frame times), the mean and the longest frame time ([Configuration](CONFIGURATION.md#more-sensor-sources) says what a round is) |
| `game.name` | text | the name of the game while the `game` service has the panel in game mode ([Configuration](CONFIGURATION.md#game-mode)); its logo is the picture `@game.logo`, which stays after the game for the round report, until the next one |
| `game.time` | s | how long the game has been played, each second, from when its program started (where that can be told, else from when it was found); from the `game` service, while it finds the game. `{value:clock}` shows it as 1:07:32 |
| `session.time`, `session.fps`, `session.level.<n>`, `session.<peak>_max` | s, fps, %, °C / W / GB | the game being played, added up while it is: how long, the mean frame rate, the share of the time at each frame-rate range, the highest temperature, power and video memory since it began; published by the `memory` service ([Plugins](PLUGINS.md#the-round-under-way)) |
| `cpu.name`, `gpu.name`, `mem.name` | text | the names of the processor, graphics card and memory, shortened for a panel ("Ryzen 5 7600", "GeForce RTX 4070", "Kingston DDR5-5600 32 GB"; `mem.name` is the size, "32 GB", where the modules cannot be read): found by Libre Panel itself, or the text you give under `[hardware]`, see [Configuration](CONFIGURATION.md#hardware-names); LibreHardwareMonitor's two fill in where nothing is found |
| `weather.temperature`, `.apparent_temperature`, `.humidity`, `.wind_speed`, `.code`, `.description`, `.is_day` | °C, %, km/h | Open-Meteo or OpenWeatherMap, when enabled |
| `weather.hour.<n>.temperature`, `.code`, `.rain`, `.day`, `.time` | °C, %, 1/0, "15:00" | the hour `n` hours ahead (1 = the next full hour, up to 24) |
| `weather.day.<n>.high`, `.low`, `.code`, `.rain`, `.name` | °C, % | day `n` (0 = today, up to 6); `name` is "Today" or the short weekday |
| `weather.rain.minutes`, `weather.rain.text` | min, text | the rain of the next two hours: `minutes` counts to the rain starting (dry now) or stopping (raining now), and is absent when neither happens in those two hours; `text` says it in the language: "Rain in 20 min", "Rain stops in 40 min", "No rain for the next 2 h" |
| `lhm:/<sensor id>` | | any LibreHardwareMonitor sensor |

`gpu.power` is the whole board (TBP), like LibreHardwareMonitor's "GPU Package".

The forecast keys are counted from the moment they are read, so "the next
hour" stays true between two weather updates. `rain` is the chance of
rain in percent, and `weather.rain.minutes` is counted the same way.

## Sharing a theme

On *Start → Themes*, **Export…** on a theme's card (the arrow beside *Edit*) saves it as
`<name>.zip`, yours as much as a built-in one: the theme folder with its `theme.json` and
the pictures and fonts the theme names (a background, an image, a font, the lines of a
slideshow, `photos/*.jpg` for a folder of them), nothing else of the folder. The `theme.json`
in it is the theme as the editor saves it, without the lines that name a whole path (a slide
from `C:/Users/…`, which no other computer has) or one of your own folders (your home or the
settings folder): they would say who made it and where. Only include fonts and pictures you
may redistribute, and put the license in `theme.json`.

**Import…** at the top of the page (or the file dropped on the page) adds such a `.zip` to
your themes, and the gallery shows it marked. The theme's folder takes the name of the folder
in the zip (`aurora`), else of the file; where that name is taken, by a theme of yours or a
built-in one, a number follows it (`lumen-2`, so an exported Lumen comes back beside the
built-in one). A zip of a folder made by hand works too: `theme.json` at its top or in one
folder.

An import trusts nothing in the file and checks it all before anything is written:

- at most 20 MB, and 50 MB unpacked, in at most 1000 files;
- no path that leaves the folder (`../`), names a whole path (`/…`, `C:…`) or uses `\`, no
  links, nothing locked with a password;
- only `theme.json`, pictures (`.png`, `.jpg`, `.jpeg`, `.gif`, `.webp`), videos (`.mp4`,
  `.mov`, `.m4v`, `.webm`, `.mkv`) and fonts (`.ttf`, `.otf`), each what its name says (by its
  first bytes); anything else, a `.svg` or a program, refuses the whole file, while what macOS
  and Windows put into a zip by themselves (`__MACOSX/`, `.DS_Store`, `Thumbs.db`,
  `desktop.ini`) is left out;
- a `theme.json` Libre Panel loads (UTF-8, without a byte order mark, at most 2 MB).

Of the pictures and fonts, only those the theme names are kept. What is refused is said in
words, and nothing of it is left behind. Themes cannot run code, and file references cannot
leave the theme folder, so a shared theme is as safe as a picture. *Open a theme file* on
Start and *Import…* in the theme menu still open a lone `theme.json` in Design, without its
pictures and fonts.

## Community themes

*Start → Themes → Community themes* lists the themes people share in the project's
repository: `community/themes/index.json` on GitHub, beside each theme's `.zip` and picture.
The section is closed until you open it, and only then does Libre Panel ask GitHub for the
list (the app's page never talks to GitHub itself: Libre Panel's server asks, and passes the
list and the pictures on). It keeps the list and the pictures for an hour; without an answer
(offline, GitHub away) the section says so, and Libre Panel asks again a minute later at the
soonest. The requests carry what any does (the computer's address, `libre-panel/<version>`),
nothing of you or your panel.

Each theme shows with its picture, its name, its author, the panel sizes it is made for and
what it shows. Those made for the panel chosen in the header come first, marked *Fits*; the
others wait under *All sizes*, and where none fits the section says so. **Install** downloads
its zip from beside the list (a redirect to another host is not followed), checks it against
the SHA-256 the list names and that the theme in it is made for the sizes the list names (a
file that differs is not installed) and then imports it as above, so it lands among your
themes, marked, in a folder named as the list names it; **Show on the panel** then puts it on
the chosen panel. One made for another size asks first, as it would be scaled.

Your themes folder keeps which of its themes came from the list and the SHA-256 of the zip each
came with (`.community.json`, beside the themes and in none of them: an export or a backup does
not take it along). So a card tells a theme you have in the version listed, which shows **Show
on the panel**, from an older copy, which shows **Update…** instead of Install. Update puts the
version listed in place of your copy, in the same folder: it keeps its name, and every panel
that shows it shows the new version within a second. It is downloaded and checked as an install
is, and adapted again to the panel your copy was adapted to; the new version is unpacked beside
your copy first and only then do the two change places, so whatever fails on the way leaves
your copy as it was. Where the folder cannot be moved (on Windows, while the panel uses a font
or a video in it), the new version is written into it file by file instead, its theme.json
last: a failure before that leaves the theme.json as it was, and a file of the old version
still in use stays in the folder (the log names it). What you changed in your copy is lost, so
Update asks first. A theme installed before Libre Panel kept this counts as an older copy where
it has the name the list gives it.

To share yours with everyone: *Share with everyone…* (the globe on its card, on your own
themes) asks what it is called, who made it and what it shows, saves it as a `.zip` and opens
GitHub's *Share a theme* form, filled in, for the file to be dragged in. A workflow checks it
in a job that may write nothing, draws its picture with the demo readings and opens the pull
request; someone looks at it before it is merged. A new version of one that is listed already:
share it the same way and write the listed theme's name under *Replaces*; it then takes that
one's place in the list instead of being added beside it. By hand: export it, add the zip and a
picture under `community/themes/` in a pull request, with an entry in `index.json`. How, and
the format of the list, are in [community/themes/README.md](../community/themes/README.md).
