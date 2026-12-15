# Releasing

Libre Panel ships as the downloads of a GitHub Release; one git tag produces all of them. It
is not on PyPI: pip and pipx install the release's wheel by its link.

| Channel | For | Built by |
|---|---|---|
| GitHub Release downloads | everyone, no Python needed | `release.yml`: Windows setup + portable zip, Linux AppImage + tarball, the wheels for pip and pipx (Linux, Windows) |
| Distribution packages (winget, Flathub, AUR) | later | community / follow-up |

## One-time setup

1. **Code signing (Windows, recommended):** unsigned `.exe` files trigger
   SmartScreen warnings, and Defender's machine learning takes them for malware
   more readily (0.7.10's setup was taken for `Trojan:Win32/Bearfoos.A!ml`).
   Free signing for open source is available through
   [SignPath Foundation](https://signpath.org); add the signing step to the
   Windows job once approved.

## Cutting a release

```bash
# 1. set the version in pyproject.toml (the one place it is set); from a candidate to a
#    release or back, the update check's kept answers change with it (a release sees no
#    pre-release): LP_GOLDEN=record pytest tests/test_rust_server.py -k update_check
# 2. CHANGELOG.md: a section "## 0.1.0 — <date>"
# 3. the pictures and clips of this release (see below), looked at one by one; Libre Panel in
#    Rust draws them (cargo build --release in rust/: lp-check and libre-panel)
python tools/readme_media.py && python tools/readme_images.py && python tools/check_pages.py
# 4. the website's live panel as this release draws it (docs/WEBSITE.md): the renderer for the
#    browser, the themes and the catalog (clang with the wasm32 target, wasm32-wasip1)
python tools/web_panel.py
git add docs/images docs/media site/live
git commit -am "Release 0.1.0"
git tag v0.1.0
git push origin main v0.1.0
```

### What a panel keeps: tried on the panel first

Whatever a release changes in what goes to a panel's own storage (a file written or
deleted, its settings saved: on TURZX USB panels 40, 42, 125 and 13, on others what does
the like) is run on a real panel of that model before the release, by a person, and the
changelog names the panel and its firmware. The simulated panels prove what Libre Panel
sends, never what a panel does with it: 0.9.1 passed every test and left a 9.2" restarting
without end (issue 52). And a panel at hand proves its own state only: writing had worked
on a 9.2" and a 12.3" for months, and 0.9.1's change was for a panel that had no room left,
which neither of them was. A change made for a state is tried on a panel in that state.
Where no such panel is at hand, the change waits, or ships switched off. A command for a
panel that is already in that state (`libre-panel start-screen`) may ship untried on it,
and says so. What can be tried of it on a sound panel is tried: its look with `--wait`, the
panel plugged in while it waits, shows how the command meets a panel that starts (so
0.9.2's was found to take a starting panel's echo for an answer).

0.9.4 writes start screens again, so its candidate (0.9.4rc1) was run for exactly this, on
2026-11-16 on Windows, on a 9.2" (firmware `turzx_0001_0015`, mounted on end) and a 12.3"
(`turzx_0001_0026`): *What is on the panel*, both *Put on the panel*, the clip a second time
(the panel then has a file of that very size, and the time the write took has to say that it
was written), another look's smaller clip over a larger one, *Factory logo again* and the
logo anew, the panel unplugged and started again, and the log's `start screen:` lines, which
say how long each write took. After every write the panel said the size that was sent (98),
both panels started with what was written, and the factory logo came back where Libre
Panel's was taken off; the ten writes and their times are in the
[protocol notes](protocol/turzx-usb.md#what-goes-on-a-panel). 0.9.4 is that candidate with
the run written down: nothing it sends to a panel was changed after it. What it sends to a
panel whose room ends before the file does (42 for the file that ended early) is a command
for that state: it ships untried by us, and the protocol notes say what is known of it from
the panel of issue 52.

0.9.5 makes the files finer in the same room (every whole JPEG quality, the clip's crf in
quarter steps), so its candidate 0.9.5rc4 was run the same way on 2026-11-24, on Windows, on
the same 9.2" (mounted on end) and 12.3": both files put on the panel, the clip written again,
a smaller clip (Dark's) over a larger one (Aurora's), the factory logo again and the logo anew,
and the panels switched off and on; both started with what was written. Nothing 0.9.5 sends to
a panel changed after that candidate.

Two exceptions are the project owner's decisions, and are said wherever they apply. **The
8.8"** is written to with the 9.2"'s room although no 8.8" was at hand (0.9.5): its maker
sells the two as one, with the same framebuffer. **Models no one has tried** (the family's
1.6" to 8" and JONSBO's TF3 pump screen) are written to only by their owners, each time on *Write at my own risk*, after
the app has said what happened to issue 52's panel; the files are made for the share of the
9.2"'s room that the panel's pixels are of the 9.2"'s (never more) and sent and checked as on
the 9.2". Such a write is its owner's, not a release's: it does not
count as tried. A model goes into `ROOM` (written to without the question) only after a report
from a real panel of it, with the firmware and what was written, and into `CONFIRMED` (the card
no longer asks to share how it went) after a report that it started with both files; the
changelog names the report. A report that it did not work takes the model's question back to
a refusal until it is understood.

Once it is published: the pipx lines of the README (both languages) and of the website name
its wheels (`pipx install "libre-panel @ https://github.com/syntensa/libre-panel/releases/download/v0.1.0/libre_panel-0.1.0-py3-none-<platform>.whl"`,
`<platform>` as the release names its Linux and its Windows wheel), on `main`.

Without git: on github.com, *Releases → Draft a new release*, tag `v0.1.0`
(*Create new tag on publish*, target `main`), then *Publish release*; the
workflow fills that release in. A draft this workflow made (*Version for a draft release*,
below) keeps its files when *Publish release* on its page makes it public: the tag that
publishing makes starts `release.yml` again, which finds the release published with its files
and builds and uploads nothing, so the files and their `SHA256SUMS` stay as the draft's run
built, tried and signed for them (0.9.7's were built anew and put in their place 50 minutes
after it was published).

The tag starts `release.yml`: it checks that the tag matches the version and
that CHANGELOG.md has its section, then runs CI (`ci.yml`) whole: every test, every
comparison of the app with its snapshots, and the app's downloads built and
tried as on every push (the Windows setup installed, run and uninstalled, the portable
zip, the AppImage started with and without a tray, the Linux archive unpacked and drawn
from) and the wheels for pip and pipx (packaging/platform_wheel.py: the Rust app as the
downloads carry it, for Linux and for Windows), each installed into an environment of its own
and tried. The downloads and the wheels are the Rust app's, not the Python package's own wheel or
source (pip would install the plugin host alone of them). A release's run builds the Windows libraries
(libjpeg-turbo, libwebp, FreeType) and the Rust dependencies from their sources, taking nothing
that CI keeps of them between runs (`ci.yml`'s input `fresh`, which `release.yml` passes).
Only when all of that passed, it publishes the GitHub Release with all files and `SHA256SUMS`, the SHA-256 of each (the
app's *Update to* checks its download against it), its notes taken from the
CHANGELOG section (a hotfix's, such as 0.9.1's, followed by the sections down to
the release it fixes, and a candidate's, such as 0.9.5rc3's, by those of the
candidates before it, which were drafts no one else saw, each under its heading,
so that who updates from an older version reads all that is new; the app's update
card shows the first paragraph),
and GitHub's signed attestation for each file that this
workflow built it from this commit (`gh attestation verify FILE --repo
syntensa/libre-panel`).
The Windows programs carry a version resource (who made them, which version), an
icon and a manifest (rust/winres.rs; CI reads the version resource back): an antivirus program's
guess is less likely to take them for malware.

After a release, submit its Windows setup and the programs of its portable zip
to Microsoft as a software developer
([submit a file](https://www.microsoft.com/en-us/wdsi/filesubmission),
*Incorrectly detected as malware/malicious* where Defender already flags one):
Microsoft looks at them, and Defender learns them before people download them.

A version like `0.7.0rc1` (with a section `## 0.7.0rc1` in CHANGELOG.md) is a
pre-release to try before everyone has it: it becomes a **draft**, which only
those who may write to the repository see, with all its files. Without git: *Actions → Release → Run workflow* on `main`, with the version
(`0.7.0rc1`) in *Version for a draft release*; a pushed tag `v0.7.0rc1` does the
same. Not *Draft a new release → Publish release* on github.com: that publishes
it for everyone. *Publish release* on the draft's page makes it a public
pre-release (and makes its tag); the app's update check offers it only to an
installed pre-release of the same minor version (`0.7.0rc2` to `0.7.0rc1`), never
to a release, and an installed pre-release hears of the release that follows it
(`0.7.0` after `0.7.0rc1`). A run keeps none of the files it built: they are only
ever in a release (on a public repository anyone signed in could download a run's
files). A draft that carries the downloads of a CI run (*the CI run whose downloads it
carries*) needs a run that built them: a push runs only the jobs its difference from `main`
needs ([CONTRIBUTING.md](../CONTRIBUTING.md)), and one that changed only writing or the
website's live panel builds none; a commit that `main` was moved to is not run again there,
so name the run of the working branch.

Every download is tested on its own system before it is attached:

- the program renders a theme and starts as the background app the way
  autostart starts it, draws frames and quits through the editor API
  (`packaging/smoke_test.py`);
- Windows: the setup installs silently, the start menu entry and autostart
  entry exist, the installed app loads its LibreHardwareMonitor libraries
  (`libre-panel sensors --check-lhm`, which needs no administrator rights),
  the programs it carries work where they were installed (below), it
  runs, and the uninstaller quits a running app and removes files, shortcut
  and autostart (`packaging/windows/test_installer.py`, Inno Setup script
  `packaging/windows/libre-panel.iss`);
- Linux: the AppImage runs without a desktop and on an X11 tray, the ffmpeg in it
  works (below), its autostart entry points at the AppImage file, and
  `system-setup --linux` finds its way in the bare environment pkexec runs a program in
  (`packaging/linux/test_appimage.sh`).

**Soak test:** before a release that changes how the panels run, let the app run for a day
with two panels and look at what it did:

```bash
python tools/soak.py --hours 24          # --video: the first panel in video mode (needs pyusb)
```

It starts the background app (the program built in `rust/`; `LIBRE_PANEL_PROGRAM` names
another) in a settings folder of its own (two 9.2" bars, Lumen and Lumen Companion, on the demo
readings, with the notices, the timer and the power service; virtual ones, or with `--video` the
first a simulated TURZX whose video goes through the engine, every packet checked), notes its
memory and its engine's, threads, open files and the panels' frame times every minute, and
writes `soak/soak.md` with a chart: it passes when the memory of neither grows by 5 MB an hour
or more after the first ten minutes, the threads and the open files stay level and every panel
kept showing.

What a frame costs, and what a second panel beside it costs the first:

```bash
python tests/frame_load.py --app rust/target/release/libre-panel \
    --engine engine/target/release/libre-panel-engine --demo \
    --beside lumen-companion@turing-12.3-usb  # Lumen on a 12.3", Lumen Companion on end
```

It runs Lumen on a simulated 12.3" in video mode, first alone, then with the panels of
`--beside` (virtual, each in its thread as the app runs them), and prints for each run the
processor and memory of the app and its engine, where a frame's time goes (the app's profile)
and how many pictures reached the panel late; a frame beside the other should stay well below
its time (40 ms at 25 frames a second) on the machines it is made for.

**Dry run:** start *Release* by hand (Actions → Release → Run workflow) with the
version left empty. It builds and tests everything but publishes nothing and
keeps no files.

The icons come from `packaging/make_icons.py` (the logo is drawn in
`rust/render/src/branding.rs`); rerun it after changing the logo.

## LibreHardwareMonitor's libraries (Windows)

The Windows downloads carry LibreHardwareMonitor's .NET libraries beside the sensor service
(`sensorhost/`), so that the GPU, temperatures, power and fans need no other program. They are
not in the repository: CI's job `sensor-host` runs `packaging/windows/fetch_lhm.py` before it
builds the sensor service, which downloads the pinned packages from NuGet, checks each against
the SHA-256 written into the script and takes out the .NET Framework build. The build puts the
result beside the service as `lhm` (`sensorhost/LibrePanel.Sensors.csproj`), and the job has
the service read the hardware through it (`--check`).

To move to other versions:

1. Read the licence of every package in the new set (the `.nuspec` on
   nuget.org, the project's licence file, a notice in the files), and that of
   anything embedded in LibreHardwareMonitorLib.dll (its
   `THIRD-PARTY-NOTICES.txt`). Do not ship what is unclear or does not go with
   the GPL; update NOTICE.md.
2. Find what the new LibreHardwareMonitorLib's .NET Framework build really refers
   to: its assembly references (read them from the file, e.g. with `dnfile`),
   not only the dependencies in its `.nuspec`. Whatever it asks for beyond the
   .NET Framework itself has to be in the set, in the version it asks for. Change
   `LIBRARIES` in `fetch_lhm.py` and `Libraries.All` in `sensorhost/src/Program.cs`
   (the order is the load order; `tests/test_fetch_lhm.py` holds the two to each other).
3. Change the versions in the table, run
   `python packaging/windows/fetch_lhm.py --print-pins` and copy the SHA-256 it
   prints for each package and library into the table. Run the script as the job
   does, build the sensor service and run `libre-panel-sensors.exe --check` on a Windows
   machine.

## ffmpeg, PresentMon and PawnIO's installer

Every download but the wheels for pip and pipx carries ffmpeg (videos in themes, the Player,
the screen on the panel, the standby clip); the Windows ones also
PresentMon (game frame rates) and the installer of the PawnIO driver (the CPU's sensors). They
are in a `tools` folder next to the program, and not in the repository: the jobs that put the
downloads' programs together (`rust-windows`, `appimage`) run `packaging/fetch_tools.py` first. It downloads the pinned files from their
projects' release pages, checks each against the SHA-256 written into the script, takes only the
program out of ffmpeg's archive (it holds ffprobe, ffplay and documentation too) and checks that
ffmpeg is the GPL build with libx264 and without the non-free parts, with its licence text. The
jobs copy the result next to the program as `tools`, where the app looks before the `PATH`
(`rust/devices/src/h264.rs`, `rust/sensors/src/presentmon.rs`; `video.ffmpeg` and
`[sensors.presentmon] path` still win).
CI's jobs run it with `--cache`, in a folder GitHub keeps between runs: a file a run before
downloaded is taken again where it is the one the table pins (its SHA-256), else downloaded
anew, so a release page that fails for a while fails no tests. A release's run takes them from
there too, each only where it is the pinned one.

`packaging/check_tools.py` proves it on what the Windows setup installed and on the files of
the AppImage: every file listed in `tools/SOURCES.txt` is the one that was fetched, the program
started from that folder finds its programs there and not on the `PATH` (`libre-panel tools`),
ffmpeg lists libx264, makes the standby clip with the app's own command (`libre-panel tools
clip`) to a stream with one slice per picture and reads it back, the engine encodes frames as
the video mode feeds it, and PresentMon starts and says its version. PawnIO's installer is
checked for its hash (the program finds it only as the file it has pinned) and not run. `packaging/smoke_test.py --tools` also asks the running app whether
its video mode lacks anything.

ffmpeg is FFmpeg-Builds' `win64-gpl-8.1` and `linux64-gpl-8.1` build, from the last build of a month:
the project keeps those for two years and the daily builds for 14 days, and the `latest`
assets change every day, so never pin those. The source an ffmpeg download has to offer is
FFmpeg at the commit in the file name, the recipe at the commit of the release's tag (its
`scripts.d` names every library in the build with its version or commit) and x264 at the
commit in `scripts.d/50-x264.sh`; all three are in `SOURCES.txt` and NOTICE.md.

To move to other versions:

1. Read the licences again: an ffmpeg that is built `--enable-gpl --enable-version3` and not
   `--enable-nonfree`, PresentMon's `LICENSE.txt` and `THIRD_PARTY.txt` of the new tag, the
   licence of PawnIO's driver and what its release page says about the installer. Update
   NOTICE.md (and its copy in `data/assets`) and the texts in
   `packaging/tools-licenses`. Do not ship what is unclear or does not go with the GPL.
2. Change the addresses, versions and source addresses in the table of `fetch_tools.py`, run
   `python packaging/fetch_tools.py --print-pins` and copy the SHA-256 it prints (a release of
   FFmpeg-Builds has the same in its `checksums.sha256`, PresentMon's page shows them next to
   the files). PawnIO's installer has its SHA-256 a second time, as `PAWNIO_SETUP_SHA256` in
   `rust/app/src/system_setup.rs`: the app checks the file against it before it is run with
   administrator rights, and a test there says if the two differ.
3. Run `python packaging/fetch_tools.py` as the jobs do, build, and run
   `python packaging/check_tools.py` on the program's folder. A new PresentMon may name its CSV
   columns differently: `rust/sensors/src/frames.rs` reads the names of 2.3 and of 2.6 for
   the waits, and the test with the header of the version that is carried says what changed.

## The time zones (Windows)

Windows has no zone files that the app reads: Python's zoneinfo finds its zones there in the
`tzdata` package, which the Python app's downloads carried and the plugin host still carries.
The Windows downloads (setup, portable zip, wheel) bring them in `share/libre-panel/tzdata`,
where the app looks after the system's folders (`rust/py/src/zoneinfo.rs`). They are not in
the repository: the job `rust-windows` runs `packaging/zones.py` on the tzdata package that
pip installed there with Libre Panel's package (`pyproject.toml` asks for it on Windows). It
copies the zones, each a TZif file, and none of the package's code, checks that every zone the
package lists is among them, and writes `SOURCES.txt` beside them with the package's version
and the IANA release; the job checks that `Europe/Istanbul` is there. The wheel takes the same
folder (`platform_wheel.py --zones`). The installed setup's smoke test asks the running app for
a world clock of Istanbul without telling it where zones are. The zone data is in the public
domain; the package's code (Apache-2.0) is not carried.

A newer tzdata comes in by itself: each build takes the newest on PyPI, as the plugin host's
does, and the job's log and `SOURCES.txt` say which (`... zones of tzdata 2026.6 (IANA 2026f)`).
Before a release, see that it is the newest IANA release (<https://www.iana.org/time-zones>):
when a country changes its clocks at short notice, a new release follows within days, and a
download built before it keeps the old rules. To hold the downloads to one version, pin it
where the job installs Libre Panel's package (`tzdata==2026.6`, as Pillow is pinned there).

## Versioning

[Semantic versioning](https://semver.org). The theme format has its own version
(`libre-panel-theme/1`); only a breaking theme change bumps it, and older
formats keep loading.

## Website

`site/index.html` (English) and `site/de/index.html` (German), with `site/site.css`,
`site/site.js` and the live panel in `site/live` ([WEBSITE.md](WEBSITE.md): Libre Panel's
renderer as WebAssembly, made by `tools/web_panel.py`), are the project's page on GitHub Pages.
`pages.yml` puts the site together with
`python tools/check_pages.py --build _site`: the pictures of `docs/images` in `images/` and the
clips of `docs/media` in `media/` that the pages name (no others), the app's icon and the fonts
the stylesheet names (the page loads nothing from another site). It then checks that every
file a page names is there, the live panel's among them, and publishes whenever one of them changes on `main`. Without the clips in `docs/media` the build fails and the
published site stays as it was, so commit them with the release (below). Pages needs turning on
once: *Settings → Pages → Source: GitHub Actions*, then run the *Website* workflow (*Actions →
Website → Run workflow*).

## The release's pictures and clips

The README (both languages), the website and the release notes show pictures from `docs/images`
(made by `python tools/readme_images.py`) and clips from `docs/media` (made by
`python tools/readme_media.py`). Neither folder is kept up to date between releases: make both
for every release, the clips first (the stills of the feature grid, `tile-*.png`, are made of
their posters), look at each picture, and commit them before the tag, so that the README, the
website and the release notes all show the release's own look. `--only NAME ...` makes some of
the pictures (`--only tile-cards.png panels-at-once.png`).

| Where | What it shows |
|---|---|
| README.md, README.de.md | `docs/media/hero.gif` on top (`hero-de.gif` in German; their posters `hero.png` and `hero-de.png` for those who ask for less motion, and on a narrow window `docs/images/hero-phone.png` and `hero-phone-de.png`: the headline in two lines over Lumen v2 on the 5"); under it three buttons, `docs/images/button-live.png` to the website's live panel and the website's download buttons `button-windows.png` and `button-linux.png` (each `-de` in German), and the icons `icon-check.svg`, `icon-blocks.svg` and `icon-lock.svg`; `live-panels.png`, Lumen v2 on every panel the live panel offers; the features as a grid of stills (`tile-*.png`), each leading to its clip on the website; the app's `app-drag-module.gif` with the posters `app-look.png` and `app-command-palette.png`; `gallery.png` and `module-catalog.png`; the supported panels as a picture drawn of the README's own table (`panels.png`, `panels-phone.png` on a narrow window, each `-de` in German), the table folded under it; the table is written from the catalog by `python tools/panel_lists.py --write` (docs/WEBSITE.md), so after a model is added or confirmed that, then these four pictures |
| site/, site/de/ | the live panel on top (`site/live`, not a clip), and `docs/media/light` in its place where a browser cannot run it; a clip for each feature as WebM and MP4 with its poster (`*.png`), the GIF only where a browser has no script or no video; from `docs/images` `panels-at-once`, `zc360-screens`, `vertical`, `round-screens`, `hero`, the themes (`lumen`, `studio`, `encore`, `nimbus`, `almanac`, `terra`, `arena`, `lumen-companion`, `agents`, `contrast`, `libre-default`, `slate`, `orbit`, `column`, `pico`), `looks`, `studio-adapts`, `editor-new` and, for links shared elsewhere, `social-preview` |
| CHANGELOG.md (the release notes) | GIFs of `docs/media` on the tag (raw.githubusercontent.com, so the tag must hold them), in the highlights at the top of the version's section |
| The repository's social preview | `docs/images/social-preview.png`, uploaded by hand in *Settings → General → Social preview* |

`python tools/check_pages.py` checks that every picture and clip these pages name is one a recipe
makes (and that every link of theirs leads to a file or a heading), and that every file of
`docs/images` and `docs/media` is named by something: a page, a document in `docs/`, a link of
the release notes to `docs/` (not one to the tag), or a test or tool that reads it by its path
(`docs/media/x.gif`, `("media", "x.png")`). The rest is in every clone and goes, also when the
README on main showed it once: what links to a picture of the README from elsewhere breaks then,
so the release notes take theirs from the tag. `readme_media.py` holds to the same rule
(check_pages' `named`): into `docs/media` it writes only the files of a clip that something
names, removes an old one that nothing does, and says which it left out (into another folder,
for a forum, it writes them all). `tests/test_pages.py` runs the same checks in
CI. Rename a clip or a picture and the test says
which page still names the old one.

## Animated pictures

The GIFs of the README and of forum posts, and the small videos of the website, are made by
`python tools/readme_media.py` into `docs/media` (`--list` says what there is). A clip is a
recipe: the panel in video mode in `tools/media_panel.py` (Libre Panel's own main loop,
`libre-panel clip`, frame by frame on a clock of its own, so a clip is the same on every run), the
app in a browser in `tools/media_app.py`, or a scene drawn round them in `tools/media_scene.py`:
the README's top (the website's headline over Lumen in video mode, in English and German) and the
panel as a monitor of its own (the desktop's monitor, the panel below it, the app and the website in
their windows). The Player's clip plays made-up videos, drawn frame by frame in
`tools/media_samples.py`, so that nothing of anybody else's is in it. Each clip gives a GIF (960 px wide, 25 frames a second, under 4 MB, and
the run stops if one cannot be made smaller than 8 MB, what a forum takes), an MP4 and a WebM
for the website, and a poster (into `docs/media` only those something names: see above).
ffmpeg makes the videos and the best GIFs (without it Pillow writes
the GIFs); the app's clips and the scenes need `pip install playwright` and `playwright install
chromium` (without them they are skipped, with a word about it).

Make them again for every release, so that they show the release's look and nothing else:

- A clip shows the theme its recipe names (Lumen on the bars, Libre Default on the small panel,
  Studio for the notice). When Libre Panel's own screens change, or to try another:
  `--theme video-mode=NAME`, a built-in theme or a folder with a theme in it; a clip that goes
  from one theme to another takes two names (`--theme theme-tube=lumen,studio`).
- `--only NAME ...` makes some of them, `--gif-only` the GIFs for a forum, `--bare` leaves the
  device frame out, `--draft` is half the size and half the frames to try a recipe, and
  `--keep-frames DIR` keeps the pictures a clip was made of.
- Only demo values are drawn: the hardware has the names the demo gives it, and nothing of the
  machine that makes the clips is in them. Look at each clip before it goes in: a recipe cannot
  tell whether a screen reads well.

The README links the GIFs. The website's page takes the videos, with the GIF where a browser
cannot play them:

```html
<video autoplay loop muted playsinline poster="media/video-mode.png">
  <source src="media/video-mode.webm" type="video/webm">
  <source src="media/video-mode.mp4" type="video/mp4">
  <img src="media/video-mode.gif" alt="The panel in video mode">
</video>
```

Below the first screen the page loads a clip only when it comes into view (`preload="none"`,
its poster set by `site/site.js`), plays it while it is in view, and not at all for a visitor
who asks for less motion; each clip has a button to pause it.
