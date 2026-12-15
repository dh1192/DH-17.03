"""Make the animated pictures of the README, the website and forum posts, from the real thing.

    python tools/readme_media.py [OUT] [--only NAME ...] [--gif-only] [--list]

Each clip is a named recipe: the panel in video mode (the real main loop, frame by frame on a
clock of its own, so a clip is the same on every run), the app in a browser (Playwright, a
cursor drawn on it), or a scene drawn round them (tools/media_scene.py: the README's top, the
panel as a monitor below the desk's). For each, a GIF for the README and forums (960 px wide,
25 frames a second, under 4 MB, never over 8 MB), an MP4 and a WebM for the website's ``<video
autoplay loop muted playsinline>`` (the GIF is its fallback) and a poster PNG. ``--gif-only``
makes only the GIFs. OUT is docs/media unless given; ``--list`` says what there is. Needs ffmpeg
for the videos; without it Pillow writes the GIFs. Into docs/media it writes only the files that
something names (tools/check_pages.py's ``named``, the rule its check holds the folder to), and
says which it leaves out; into another folder, all of them.

Which theme a clip shows is a parameter: ``--theme video-mode=NAME`` (two names, comma between,
for a clip that goes from one theme to another; an app clip opens the app with the theme). A
theme is a built-in theme, a folder with a theme in it, or one of the layouts made of modules in
tools/media_panel.py. Clips of the panel are in the device frame of tools/readme_images.py;
``--bare`` leaves it out.
"""

from __future__ import annotations

import argparse
import shutil
import sys
import tempfile
import time
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

import check_pages  # noqa: E402
import media_app  # noqa: E402
import media_encode as encode  # noqa: E402
import media_panel  # noqa: E402
import media_scene  # noqa: E402

# The repository's folder of clips, where only what something names is written (check_pages).
MEDIA = Path(__file__).resolve().parent.parent / "docs" / "media"

Clip = (
    media_panel.PanelClip | media_panel.PanelsClip | media_panel.StartClip | media_app.AppClip
    | media_scene.SceneClip
)  # fmt: skip


def clips() -> dict[str, Clip]:
    """Every recipe, by name."""
    return {**media_panel.CLIPS, **media_panel.PANELS_CLIPS, **media_panel.START_CLIPS,
            **media_app.CLIPS, **media_scene.CLIPS}  # fmt: skip


def parse_themes(given: list[str], known: dict[str, Clip]) -> dict[str, tuple[str, ...]]:
    """``["video-mode=studio", "theme-tube=studio,layout-bar"]`` as {clip: themes}."""
    found: dict[str, tuple[str, ...]] = {}
    for item in given:
        name, _, themes = item.partition("=")
        clip = known.get(name)
        if clip is None or not themes:
            raise SystemExit(
                f"--theme wants CLIP=THEME[,THEME], with a clip of: {', '.join(known)}"
            )
        found[name] = tuple(t.strip() for t in themes.split(",") if t.strip())
        if len(found[name]) != len(clip.themes):
            raise SystemExit(
                f"--theme: {name} shows {len(clip.themes)} theme(s), not {len(found[name])}"
            )
    return found


def describe(known: dict[str, Clip]) -> str:
    """The table ``--list`` prints."""
    lines = []
    for name, clip in known.items():
        shows = ", ".join(clip.themes)
        lines.append(f"{name:20s} {clip.kind:5s} {clip.seconds:4.1f} s  {clip.about}")
        lines.append(f"{'':20s} shows: {shows}")
    return "\n".join(lines)


def record(
    name: str,
    clip: Clip,
    settings: encode.Settings,
    folder: Path,
    themes: tuple[str, ...] | None,
) -> encode.Recorded:
    if isinstance(clip, media_panel.StartClip):
        return media_panel.record_start(name, clip, settings, folder, themes)
    if isinstance(clip, media_panel.PanelsClip):
        return media_panel.record_panels(name, clip, settings, folder, themes)
    if isinstance(clip, media_scene.SceneClip):
        return media_scene.record(name, clip, settings, folder, themes)
    module = media_panel if isinstance(clip, media_panel.PanelClip) else media_app
    return module.record(name, clip, settings, folder, themes)


def publish(
    name: str,
    recorded: encode.Recorded,
    out: Path,
    settings: encode.Settings,
    wanted: set[str] | None = None,
) -> list[tuple[Path, str]]:
    """The files of one clip in ``out``, with a line about each: those of ``wanted`` (file
    names), or all of them. One not wanted is not made, and an old one in ``out`` goes. Raises
    :class:`~media_encode.GifTooLarge`; a missing ffmpeg is told, not raised."""
    frames, files = recorded.frames, []

    def left_out(kind: str) -> bool:
        path = out / f"{name}.{kind}"
        if wanted is None or path.name in wanted:
            return False
        said = "left out: nothing names it"
        if path.exists():  # (made before the page stopped showing it)
            path.unlink()
            said += ", the old one removed"
        files.append((path, said))
        return True

    if not left_out("gif"):
        gif = encode.write_gif(frames, out / f"{name}.gif", settings)
        colours = f"{gif.look.colors} colours" if gif.look.colors < 256 else "256 colours"
        note = "" if gif.within_target else f", OVER the {encode.human(settings.target)} target"
        files.append((gif.path, f"{gif.fps} frames a second, {colours}{note}"))
    if settings.gif_only:
        return files
    if not left_out("png"):
        files.append((encode.write_poster(frames, recorded.poster, out / f"{name}.png"), "poster"))
    videos = [kind for kind in ("mp4", "webm") if not left_out(kind)]
    if videos and encode.find_ffmpeg(settings.ffmpeg) is None:
        files.append((out / f"{name}.{videos[0]}", "NOT made: MP4 and WebM need ffmpeg"))
        return files
    write = {"mp4": encode.write_mp4, "webm": encode.write_webm}
    for kind in videos:
        files.append(
            (write[kind](frames, out / f"{name}.{kind}", settings), f"{frames.fps} frames a second")
        )
    return files


def make(
    names: list[str],
    out: Path,
    settings: encode.Settings,
    themes: dict[str, tuple[str, ...]] | None = None,
    keep: Path | None = None,
    say=print,  # noqa: ANN001
    wanted: set[str] | None = None,
) -> int:
    """Record and publish the clips ``names`` into ``out``; returns the program's exit status
    (1 if a clip failed: a GIF too large for a forum, an app clip that could not run). Into
    docs/media only the files something names (check_pages), unless ``wanted`` names them."""
    known, themes, failed = clips(), themes or {}, 0
    if wanted is None and out.resolve() == MEDIA.resolve():
        wanted = {name for folder, name in check_pages.named() if folder == "media"}
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="readme-media-frames-") as scratch:
        for name in names:
            clip = known[name]
            folder = (keep or Path(scratch)) / name
            if folder.exists():
                shutil.rmtree(folder)
            say(f"{name}: recording {clip.seconds:.1f} s ...")
            began = time.perf_counter()
            try:
                recorded = record(name, clip, settings, folder, themes.get(name))
                files = publish(name, recorded, out, settings, wanted)
            except encode.GifTooLarge as error:
                say(f"  ERROR: {error}")
                failed += 1
                continue
            except media_app.Unavailable as error:
                say(f"  skipped: {error}")
                continue
            say(f"  {recorded.frames.count} frames in {time.perf_counter() - began:.0f} s")
            for path, what in files:
                size = path.stat().st_size if path.exists() else 0
                say(f"  {path}  {encode.human(size):>8}  {what}")
            if keep is None:
                shutil.rmtree(folder, ignore_errors=True)
    return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:
    known = clips()
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", nargs="?", default="docs/media", type=Path,
                        help="where the files go (default docs/media)")  # fmt: skip
    parser.add_argument("--only", nargs="+", metavar="NAME", help="make only these clips")
    parser.add_argument("--list", action="store_true", help="say what clips there are, and stop")
    parser.add_argument("--gif-only", action="store_true", help="only the GIFs (for forums)")
    parser.add_argument("--bare", action="store_true", help="panel clips without the device frame")
    parser.add_argument("--theme", action="append", default=[], metavar="CLIP=THEME[,THEME]",
                        help="show this theme in a panel clip (repeat for more clips)")  # fmt: skip
    parser.add_argument("--ffmpeg", metavar="PATH", help="the ffmpeg to use (default: on the PATH)")
    parser.add_argument(
        "--keep-frames",
        type=Path,
        metavar="DIR",
        help="keep the PNG frames of each clip in DIR/NAME",
    )
    parser.add_argument(
        "--draft", action="store_true", help="half the size, half the frames: to try a recipe"
    )
    args = parser.parse_args(argv)
    if args.list:
        print(describe(known))
        return 0
    names = args.only or list(known)
    if unknown := [n for n in names if n not in known]:
        parser.error(f"no such clip: {', '.join(unknown)} (there are: {', '.join(known)})")
    settings = encode.Settings(bare=args.bare, gif_only=args.gif_only, ffmpeg=args.ffmpeg)
    if args.draft:
        settings = replace(settings, scale=0.5, fps=25, gif_width=480, quick=True)
    return make(names, args.out, settings, parse_themes(args.theme, known), args.keep_frames)


if __name__ == "__main__":
    sys.exit(main())
