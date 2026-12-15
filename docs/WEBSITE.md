# The website

`site/index.html` (English) and `site/de/index.html` (German), with `site/site.css`,
`site/site.js` and `site/live/`, are the project's page on GitHub Pages. How it is put together
and published is in [RELEASING.md](RELEASING.md#website); this is how the page itself works.

It loads nothing from another site: fonts, pictures, clips, scripts and the live panel are its
own. The one request it makes elsewhere is to GitHub's API, for the latest release's files, so
that the download buttons lead straight to them; without an answer they lead to the release.

## The page's order

| Section | What it is |
|---|---|
| `#top`, `#live` | The headline, the downloads, and the live panel with its controls |
| `#how` | Why the panel on the page is no video (only where it runs) |
| `#features` | The features, one at a time: a list of tabs, a clip or picture and its words each |
| `#app` | The app's views, the same way |
| `#themes` | The built-in themes; *Live* shows one on the live panel |
| `#panels` | The panel finder over the whole catalog, the makers at a glance, two notes |
| `#install` | The downloads, the first start in four steps, the Python way folded away |
| `#more` | What is behind it, each folded until asked for: out of the box, sensors, services, privacy, hardware names, the Rust rewrite, where it started |
| `#faq` | Questions |

The ids of the old page's sections that others may have linked (`#several`, `#rust`, `#inside`,
`#privacy`, `#origin`, every feature's) are still there: a link to something inside a tab opens
the tab, and a link to something folded away unfolds it (`site.js`).

On a phone (600 px and less) the hero is in another order: the headline, the panel with its
controls, then what Libre Panel is and the downloads, which nobody uses from a phone, and the
numbers. The stylesheet orders it so (the hero's boxes dissolved, `order` on their parts), and
`site.js` moves the parts in the page to match, so that focus and a screen reader go the way
the eye does; without script the order seen is the same and the page's is the wide one.

The panel also starts as another one there. A 9.2" bar across a phone is a strip 86 px high,
so on a phone the live panel starts as the 5" (`"narrow"` in the page's `live-offer`), which
fills the width. Until it draws (while it loads, or waits where less motion or less data is
asked for) the frame has that panel's shape and shows that panel's picture: the stylesheet's
`--ar` and the `<source>` of the still's `<picture>`, for the same 600 px. The picture is
`docs/images/lumen-v2-five.png`, Lumen v2 as the app lays it out for the 5" and as the page's
program draws it (`tools/readme_images.py`, `ON_PANELS`); `tests/test_pages.py` holds the
three against the catalog's size of that panel. Once the panel has started, what it shows is
the visitor's choice, whatever the window does.

The bar on top names the sections and marks the one being read; the line under it is how far
down the page the reader is. On a window too narrow for the sections beside the name (1180 px
and less) they are a second row under the bar, to be swept sideways, and the one being read
comes to its middle.

Both pages say the same in the same order and show the same pictures and clips
(`tests/test_pages.py`); a change to one is a change to both.

Text is never fainter than 4.5 : 1 against what it stands on (WCAG AA): the faintest ink,
`--dim`, is chosen for that on every surface it is used on. What is further down rises into
place as it comes into view; focus that gets there first shows it at once.

## The live panel

The panel on top is not a recording. The page runs Libre Panel's own renderer, built as
WebAssembly, and it draws the app's own themes into a canvas, frame by frame.

| Piece | Where | What it does |
|---|---|---|
| The program | `rust/web` (`lp-web`) → `site/live/panel.wasm.gz` | `lp-theme`, `lp-render` and what they stand on, as they are, for `wasm32-wasip1`. A theme is found and laid out for a panel as the app's main loop does it; a switch plays one of the app's transitions; under the load the visitor sets, a processor past 95 °C lights the alarm's edge. |
| FreeType and libjpeg-turbo | compiled into the program | The app loads them as libraries where it runs. For the browser their sources (FreeType 2.14.3 and libjpeg-turbo 3.2.0, the releases the downloads carry) are compiled with clang and linked in: FreeType's parts for the app's fonts, and of libjpeg-turbo what reads a picture of 8 bits a sample (`rust/web/jpeg` has its three configuration headers, and stand-ins for the parts for 12 and 16 bits). `rust/web/shims/libloading` stands in for the crate that would load them, through a `[patch]` of `rust/web`'s own workspace, so the app's build never sees any of this. Their licences are beside the program (`site/live/licenses`). |
| The data | `site/live/panel.pack.gz` | What the program reads, kept in memory by the page: the app's themes with their versions for each panel size, the six fonts they are set in, the German words, the time zones of the four places a world clock shows by itself, and the demo's readings as the app itself tells them (a snapshot with its histories, four minutes second by second, the pictures of what plays); the turning fan's pictures at half their side. And a list of what comes later (`later.json`). |
| What comes later | `site/live/assets/earth` on the website (the build takes it from `data/assets/earth`) | The earth's four maps, 1.2 MB: four fifths as much again as the data, for the one theme with a globe. The data lists them with their lengths and the themes that read them; the worker fetches them when such a theme is first shown (the page says so; the panel goes on with what it shows meanwhile), once. |
| The catalog | `site/live/panels.json` | Every panel model with its size, USB ids and how far its driver is: the panel finder's list, and the count the page states. |
| The worker | `site/live/panel.js` | A WASI (preview 1) in memory for a program that only reads, the program started on the data, and the loop that draws: into the page's canvas, which it was handed (`OffscreenCanvas`), off the page's thread. |
| The page's side | `site/site.js` | The controls (theme, panel, load, transition, pause), the frame that takes the panel's shape, the dock, and when the panel may draw. |

`lp-devices` is built without its drivers there (`target_family = "wasm"`): the catalog, the
scene and the engine's words stay, USB and serial ports do not exist in a browser.

### What it draws, and when

- **The readings** are the demo's (`--demo`), told by the second and round again after four
  minutes; the clock is the visitor's. *Load* sets the processor's and graphics card's work,
  heat, power and fans over them; left alone, the knob follows the demo.
- **The time zone** is the visitor's too. What a theme works out of the moment itself (where
  the sun stands over the earth, the time in other places) needs more than the clock's
  face: the worker gives the program a time zone's file that keeps the offset the visitor's
  clock has now, where a computer has its own (`/etc/localtime`). Terra's globe is seen from
  above the visitor's part of the earth, as the app's is without a place set.
- **A switch plays its transition from the beginning**: a theme's first frame takes many
  times a later one (its letters and lights are made for the first time: up to half a second
  here), and after a frame the worker rests. The program's clock stands still while that
  frame is made, so the transition starts when the frame is there; a clock that went on had
  a third of a morph over before its second frame, and all of a fade. The worker tells the
  page how a theme opened (`opened`: its first two frames' moments by the program's clock,
  and what the first took), and the test holds the second to follow the first on the beat:
  by the worker's own numbers, not by pictures taken of the page, which a slower computer
  takes too late.
- **The turning fans come at half size**: the app's pictures of the fan
  (`data/assets/light3d/fan`, 2.8 MB: more than the program and all its other data together)
  are in the data at half their side, 76 px instead of 152: 0.55 MB more to load, where the
  full ones would be 2.8. A rotor on the panels the page offers is 13 to 40 px across, so the
  renderer averages most of a picture's detail away anyway. `tools/web_panel.py` makes them
  of the app's as the renderer takes those: each pixel is the mean of four in the renderer's
  own terms (the shape, the core from its floor up and the gloss, each times the shape's
  alpha; and that alpha), so the half-size layers are the app's averaged down, to half a
  level of 255 (the core's to 1.3, as it is stretched from its floor). The core and the gloss
  are grey alone, without the alpha the renderer does not read of them. What differs from a
  panel is the last step: the renderer averages the pictures down to the rotor with a box
  filter that takes a pixel whole or not at all, and from 76 px it takes others than from
  152, unless the rotor is a whole part of 76 (38 px: then 3 levels at most). So on the edges
  of the blades a pixel can differ by up to 97 levels (Lumen on the 12.3"), about 0.3 % of a
  frame's pixels differ at all, and side by side one sees no difference. The square frame's
  pictures stay out: no theme frames a fan with them. The renderer warns of every part it
  leaves out: the worker passes that on (the page writes it to the browser's console), and
  `tests/test_site_live.py` asks the program after every theme the page offers on every
  panel it offers, and holds it to warn of nothing.
- **A theme on a panel** is what the app would show there: `lumen-v2` on the round 2.1" is
  `lumen-v2-480x480`, on a bar on end `lumen-v2-vertical`, on a 3.5" the theme laid out anew.
  The page's `live-offer` (a JSON block in each page) names the themes and panels its
  controls offer; `tests/test_pages.py` holds it against the app's themes, the catalog and
  the data.
- **It draws only while it can be seen**: in view (or docked), in a tab that is open, and not
  paused. After each frame it rests for twice the time the frame took (`REST` in
  `panel.js`), so drawing never takes more than a third of one processor core, however heavy
  the theme and however slow the machine; the beat is 25 frames a second where that leaves
  room. The number beside *LIVE* is the measured time of a frame and the frames of the last
  second.
- **The light behind the frame** is the panel's own picture: the worker takes it in some 150
  cells five times a second, softens them in place and in time and draws them smoothly on a
  second canvas that reaches past the frame. The stylesheet puts no blur on it: a filter over
  a picture that changes is worked out anew with every change, which, measured in a browser
  that draws without a graphics card, cost more than the panel itself.
- **The dock**: with the panel out of sight above, its canvas moves to the foot of the window
  (on a wide window, or when *Live* was pressed further down), and back.

### Where it does not run

| The visitor | The page |
|---|---|
| No script | The clip of the panel (`media/light.*`) in `<noscript>`; every tab's content one under another; the makers' lists open. |
| A browser without WebAssembly, workers, `DecompressionStream` or `IntersectionObserver`, or the program failing to start | The same clip, put in by `site.js` (class `no-live` on `<html>`). |
| Asked for less motion, or to save data | The panel waits: nothing is loaded until play is pressed. |
| A narrow window with the panel below the fold | It loads when it comes into view. |

What the page says follows this: everything that speaks of a live panel has the class
`live-only`, what stands in its place `recorded-only` (the old news line, the clip's caption).

## Making the live panel's files

```bash
cargo build --release --manifest-path rust/Cargo.toml -p lp-check   # the demo's readings
rustup target add wasm32-wasip1
python tools/web_panel.py                    # all three files
python tools/web_panel.py --only data        # the themes, fonts, readings and the catalog
python tools/web_panel.py --only catalog     # panels.json alone
```

It needs clang and llvm-ar with the wasm32 target. The sources of FreeType and libjpeg-turbo
are fetched from their own sites and checked against the SHA-256 in the script; `--freetype
DIR` and `--jpeg DIR` name folders that have them already. The licences of the two are
written beside the program (`site/live/licenses`). The time zones in the data are this
machine's (zoneinfo's folders, else the `tzdata` package). The files are kept in the repository, as the pictures and clips
are, and made anew for a release (RELEASING.md); the website's workflow only puts the site
together. `panels.json` is held against the catalog by `tests/test_pages.py`: after a model is
added or confirmed, `--only catalog` writes it anew. The lists by maker are made of it:
`python tools/panel_lists.py --write` writes the READMEs' table of supported panels and the
columns under the finder on both pages (between their `<!-- panel-lists: ... -->` marks), a
model among the verified ones when its `driver` is "supported"; `--check` says which are out
of date, and so does the test. How each model is called, and in which maker's row, is kept in
that tool's tables, in English and German, with what is not supported yet: a new model needs
its line there (the test fails until every model of the catalog is in them once). The READMEs
show that table as a picture too, drawn of it: after a change to the table,
`python tools/readme_images.py --only panels.png panels-de.png panels-phone.png panels-phone-de.png`
draws it anew (a picture of another table than the README's fails the test).

CI checks that `rust/web` still compiles for the browser with the renderer as it is
(`cargo clippy` there; it does not link, so it needs neither library), and
`tests/test_site_live.py` runs the published site in Chromium: the panel draws, its controls
steer it, the German page draws in German, the globe comes with its maps, no theme misses
anything, the fans turn, the time zone is the visitor's, a transition plays from its
beginning, and the clip stands in where it cannot run.

## Changing the page

- Words: in both `site/index.html` and `site/de/index.html`.
- A picture or clip: one a recipe makes (`tools/readme_images.py`, `tools/readme_media.py`),
  named in both pages; `python tools/check_pages.py` says what is missing. The site takes
  from `docs/images` and `docs/media` only what its pages name (docs/RELEASING.md). A file
  there that nothing names any more (no page, document, test or tool) the check reports, to
  be removed; `tools/readme_media.py` does not write such a clip's files there.
- A theme or panel in the live console: the `live-offer` block of both pages (every built-in
  theme is in the data; a new one after `--only data`).
- The two download buttons on top (`.hero .actions`, each link with its `data-asset`) are the
  README's too: `tools/readme_images.py` takes their pictures from the page, as a visitor on
  Windows sees it (the page puts the visitor's own system first), and makes a third beside
  them of the page's own parts (its button, its sign that the panel is live), which leads
  from the README to this page. The README's grid of features leads to the tabs here by their
  ids, and its picture of Lumen v2 on every panel shows the panels of `live-offer`
  (`tests/test_pages.py`).
- Try it: `python tools/check_pages.py --build _site && python -m http.server -d _site`.
- Numbers on the page are counted or measured, not rounded up: the panel models and makers
  are those of `panels.json`, the sizes of the program and its data those of the files
  (`tests/test_pages.py` holds the pages against both).
