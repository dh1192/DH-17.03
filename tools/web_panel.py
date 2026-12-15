"""Make the website's live panel: Libre Panel's renderer for a browser, and what it shows.

    python tools/web_panel.py [--freetype DIR] [--jpeg DIR] [--out site/live]
                              [--only program|data|catalog]

The website's panel is no clip: the page runs the crates that draw a panel's frames, built as
WebAssembly (rust/web, docs/WEBSITE.md). This makes its three files in site/live:

- panel.wasm.gz: the program. FreeType and libjpeg-turbo's decoder, which the app loads as
  libraries where it runs, are compiled into it from their sources (the releases the app's
  downloads carry, fetched from their own sites and checked; ``--freetype`` and ``--jpeg``
  name folders that have them already). Their licences go beside it, into licenses/, as the
  app's downloads carry them.
- panel.pack.gz: the files it reads, kept in memory by the page: the app's themes and fonts,
  the German words, the time zones of a world clock's places, and the demo's readings as the
  app itself tells them (lp-check, built in rust/): a snapshot with its histories, four
  minutes of it second by second, and the pictures of what plays; and the turning fan's
  pictures at half their side (made here of the app's, as the renderer takes them). It also
  lists what is too heavy to load for every visitor (later.json: the earth's maps, for the
  themes with a globe); the page fetches those when such a theme is first shown, from where
  the website's build puts them (tools/check_pages.py).
- panels.json: the catalog of the panels, for the page's panel finder (``--only catalog``
  writes it alone, after a model was added or confirmed).

It needs clang and llvm-ar with the wasm32 target, the Rust target wasm32-wasip1
(``rustup target add wasm32-wasip1``) and lp-check (``cargo build --release`` in rust/). The
files are made for a release with its pictures and clips (docs/RELEASING.md) and kept in the
repository, as those are: the website's workflow only puts the site together.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import math
import os
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
import zlib
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lp_check import ask  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "rust" / "web"

# FreeType as the app's downloads carry it (Pillow 13's): its sources, from its own site.
FREETYPE = "2.14.3"
FREETYPE_URL = f"https://download.savannah.gnu.org/releases/freetype/freetype-{FREETYPE}.tar.xz"
FREETYPE_SHA256 = "36bc4f1cc413335368ee656c42afca65c5a3987e8768cc28cf11ba775e785a5f"
# The parts of it the panel's fonts need (TrueType outlines, hinted, drawn smooth; a stroke
# for outlined lettering), each of them one file as FreeType's own build has them.
FREETYPE_SOURCES = (
    "base/ftsystem.c", "base/ftinit.c", "base/ftdebug.c", "base/ftbase.c", "base/ftglyph.c",
    "base/ftbitmap.c", "base/ftstroke.c", "base/ftbbox.c", "base/ftmm.c", "base/ftsynth.c",
    "truetype/truetype.c", "sfnt/sfnt.c", "psnames/psnames.c", "smooth/smooth.c",
    "raster/raster.c", "autofit/autofit.c", "gzip/ftgzip.c",
)  # fmt: skip
# libjpeg-turbo as the app's downloads carry it: its sources, from its own releases.
JPEG = "3.2.0"
JPEG_URL = (
    "https://github.com/libjpeg-turbo/libjpeg-turbo/releases/download/"
    f"{JPEG}/libjpeg-turbo-{JPEG}.tar.gz"
)
JPEG_SHA256 = "6f30092cef9fb839779646608f4ee14ae3cbac989c47fa05e841b0841f09878e"
# What reads a picture of 8 bits a sample, as its own build lists it. That build makes these
# for 12 and 16 bits too (rust/web/jpeg/absent.c stands in their place), and what writes a
# picture: the website has no use for either.
JPEG_SOURCES = (
    "jcomapi.c", "jerror.c", "jmemmgr.c", "jmemnobs.c", "jdapimin.c", "jdhuff.c", "jdphuff.c",
    "jdlhuff.c", "jdinput.c", "jdmarker.c", "jdmaster.c", "wrapper/jutils-8.c",
    "wrapper/jdapistd-8.c", "wrapper/jdcoefct-8.c", "wrapper/jdcolor-8.c",
    "wrapper/jddctmgr-8.c", "wrapper/jddiffct-8.c", "wrapper/jdlossls-8.c",
    "wrapper/jdmainct-8.c", "wrapper/jdmerge-8.c", "wrapper/jdpostct-8.c",
    "wrapper/jdsample-8.c", "wrapper/jidctflt-8.c", "wrapper/jidctfst-8.c",
    "wrapper/jidctint-8.c", "wrapper/jidctred-8.c", "wrapper/jquant1-8.c",
    "wrapper/jquant2-8.c",
)  # fmt: skip
# The licences of the two, by the names the app's downloads give them: where each is in its
# sources.
LICENCES = {
    "LICENSE-freetype.txt": "LICENSE.TXT",
    "FTL-freetype.txt": "docs/FTL.TXT",
    "LICENSE-libjpeg-turbo.md": "LICENSE.md",
    "README-libjpeg.ijg": "README.ijg",
}

# The demo the panel shows: from this moment on (a Friday morning; the page's own clock is on
# the panel), a second a row. The same moment each time: the same files unless the app's demo
# changes.
WHEN = 1791533304.0
SECONDS = 240
# (a quarter of an hour of history: the longest graph of the app's themes shows two minutes)
HISTORY = 900
# The fonts the app's themes are set in; the others it carries (a mono, and Liberation Sans
# for letters Barlow has none of) no theme asks for in the languages of the website.
FONTS = ("Barlow-Regular", "Barlow-Medium", "Barlow-SemiBold", "Barlow-Bold",
         "BarlowCondensed-Medium", "BarlowCondensed-SemiBold")  # fmt: skip
LANGUAGES = ("en", "de")
# The places a world clock shows where a theme names none (the modules' default_items for
# "world"), and where the program looks a time zone up (the first of zoneinfo's folders).
ZONES = ("America/New_York", "Europe/London", "Asia/Tokyo", "Australia/Sydney")
ZONEINFO = "usr/share/zoneinfo"
# What a kind of widget reads that the pack leaves to be fetched when a theme with one is
# shown: a folder under data/. The earth's four maps are 1.2 MB, half as much again as the
# rest of the data, for one theme of seventeen.
LATER = {"earth": "assets/earth"}
PACK_MAGIC = b"LPK1"
# The turning fan's pictures (rust/render/src/fan.rs): its rotor at each of its 48 positions,
# three grey layers a position, where the renderer looks for them beside the fonts. The pack
# has them at half their side, made as fan.rs takes them (FAN_FLOOR: its CORE_FLOOR, the core
# layer's darkest grey). The square frame's pictures beside them no theme of the app's asks
# for.
FAN = "assets/light3d/fan"
FAN_POSITIONS = 48
FAN_FLOOR = 0.596


def said(command: list[str], **kwargs: Any) -> None:
    done = subprocess.run(command, capture_output=True, encoding="utf-8", **kwargs)
    if done.returncode:
        raise SystemExit(f"{' '.join(command[:3])} ...: {done.stderr.strip()[-2000:]}")


# -- the program -------------------------------------------------------------------------------


def sources(work: Path, given: Path | None, name: str, url: str, sha256: str, holds: str) -> Path:
    """A library's sources (``holds``: a file of theirs): the folder given, else its release
    fetched and checked."""
    if given is not None:
        if not (given / holds).is_file():
            raise SystemExit(f"{given} does not hold the sources of {name}")
        return given
    with urllib.request.urlopen(url, timeout=120) as answer:
        data = answer.read()
    if hashlib.sha256(data).hexdigest() != sha256:
        raise SystemExit(f"{url} is not the file this was written for (its SHA-256)")
    archive = work / url.rsplit("/", 1)[1]
    archive.write_bytes(data)
    with tarfile.open(archive) as files:
        files.extractall(work, filter="data")
    return work / name


def library(out: Path, name: str, files: list[Path], flags: list[str]) -> None:
    """lib``name``.a in ``out``, for WebAssembly: each file compiled against the few C headers
    of rust/web/libc (the WASI target's C library comes with Rust, without headers)."""
    resource = subprocess.run(["clang", "-print-resource-dir"], capture_output=True,
                              encoding="utf-8", check=True).stdout.strip()  # fmt: skip
    objects = []
    for file in files:
        made = out / f"{name}-{file.stem}.o"
        said(["clang", "--target=wasm32-wasi", "-O2", "-ffreestanding", "-nostdinc",
              "-isystem", f"{resource}/include", "-isystem", str(WEB / "libc"), *flags,
              "-c", str(file), "-o", str(made)])  # fmt: skip
        objects.append(str(made))
    archive = out / f"lib{name}.a"
    archive.unlink(missing_ok=True)
    said(["llvm-ar", "rcs", str(archive), *objects])


def build_program(work: Path, freetype: Path | None, jpeg: Path | None) -> dict[str, bytes]:
    """The renderer as WebAssembly (panel.wasm): rust/web built with FreeType and
    libjpeg-turbo's decoder in it; and the licences of those two, as their sources have them."""
    libraries = work / "libraries"
    libraries.mkdir()
    found_freetype = found = sources(
        work, freetype, f"freetype-{FREETYPE}", FREETYPE_URL, FREETYPE_SHA256, "src/base/ftbase.c"
    )
    library(libraries, "freetype", [found / "src" / file for file in FREETYPE_SOURCES],
            [f"-I{WEB / 'freetype' / 'config'}", f"-I{found / 'include'}",
             "-DFT2_BUILD_LIBRARY", "-DFT_CONFIG_MODULES_H=<ftmodule.h>"])  # fmt: skip
    found = sources(work, jpeg, f"libjpeg-turbo-{JPEG}", JPEG_URL, JPEG_SHA256, "src/jdapimin.c")
    # (its configuration as rust/web/jpeg has it; no environment to read its memory's limit of)
    files = [*(found / "src" / file for file in JPEG_SOURCES), WEB / "jpeg" / "absent.c"]
    library(libraries, "jpeg", files,
            [f"-I{WEB / 'jpeg'}", f"-I{found / 'src'}", "-DNO_GETENV", "-DNO_PUTENV"])  # fmt: skip
    target = Path(os.environ.get("CARGO_TARGET_DIR") or WEB / "target")
    env = {**os.environ, "LP_WEB_LIBS": str(libraries), "CARGO_TARGET_DIR": str(target)}
    said(["cargo", "build", "--release", "--locked"], cwd=WEB, env=env)
    made = {"panel.wasm": (target / "wasm32-wasip1" / "release" / "lp_web.wasm").read_bytes()}
    for name, file in LICENCES.items():
        folder = found if "jpeg" in name else found_freetype
        made[f"licenses/{name}"] = (folder / file).read_bytes()
    return made


# -- what it shows ---------------------------------------------------------------------------


def plain(value: Any) -> Any:
    """A reading's value as lp-check wrote it, as JSON has it: a float a number with its
    point, an int an int, a text a text."""
    if isinstance(value, dict):
        return float(value["float"]) if "float" in value else str(value.get("repr", ""))
    return value


def short(number: Any) -> Any:
    """A number of the tape or a history with the five digits a panel can show of it."""
    return float(f"{number:.5g}") if isinstance(number, float) else number


def demo(pictures: Path) -> dict[str, bytes]:
    """The demo's files: its readings in each language, the histories, the tape and the
    pictures (written to ``pictures`` by lp-check)."""
    asked = {"op": "demo", "locale": str(ROOT / "data" / "locale"), "samples": HISTORY}
    first = {**asked, "times": [WHEN], "fonts": str(ROOT / "data" / "fonts"),
             "pictures_to": str(pictures)}  # fmt: skip
    cases = [{**first, "language": LANGUAGES[0]}]
    cases += [{**asked, "times": [WHEN], "language": code} for code in LANGUAGES[1:]]
    cases.append({**asked, "times": [WHEN + n for n in range(SECONDS)], "samples": 1,
                  "language": LANGUAGES[0]})  # fmt: skip
    *told, tape = ask(cases)
    files: dict[str, bytes] = {}

    def written(data: Any) -> bytes:
        return json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode("utf-8")

    for code, answer in zip(LANGUAGES, told, strict=True):
        readings = answer["snapshots"][0]["readings"]
        rows = [[key, plain(value), unit, label, origin]
                for key, value, unit, label, origin in readings]  # fmt: skip
        files[f"demo/readings-{code}.json"] = written(rows)
    history = {key: [short(float(value)) for value in values]
               for key, values in told[0]["snapshots"][0]["history"]}  # fmt: skip
    files["demo/history.json"] = written(history)
    # the tape: the numbers that change over its seconds, a row a second
    seconds = [{key: plain(value) for key, value, *_ in snapshot["readings"]}
               for snapshot in tape["snapshots"]]  # fmt: skip
    keys = [key for key, value in seconds[0].items()
            if isinstance(value, (int, float)) and not isinstance(value, bool)
            and any(second.get(key) != value for second in seconds)]  # fmt: skip
    rows = [[short(second[key]) for key in keys] for second in seconds]
    files["demo/tape.json"] = written({"keys": keys, "rows": rows})
    for picture in sorted(pictures.glob("*.png")):
        files[f"demo/pictures/{picture.name}"] = picture.read_bytes()
    return files


def reads(data: Any, kind: str) -> bool:
    """Whether a theme's data has a widget of this kind in it, or the module that lays one
    out."""
    if isinstance(data, dict):
        if data.get("type") == kind or (data.get("type"), data.get("module")) == ("module", kind):
            return True
        return any(reads(value, kind) for value in data.values())
    return isinstance(data, list) and any(reads(value, kind) for value in data)


def later(themes: Path) -> dict[str, Any]:
    """What the page fetches only when a theme that reads it is shown, by the kind of widget
    that reads it: its files (each one's path under data/ with its length) and the themes
    with such a widget (every version of one, by its folder's name)."""
    listed = {}
    for kind, folder in LATER.items():
        files = sorted((ROOT / "data" / folder).iterdir())
        listed[kind] = {
            "files": {f"{folder}/{file.name}": file.stat().st_size for file in files},
            "themes": [
                theme.parent.name
                for theme in sorted(themes.glob("*/theme.json"))
                if reads(json.loads(theme.read_text(encoding="utf-8")), kind)
            ],
        }
    return listed


def zone(key: str) -> bytes:
    """A time zone's file as this machine has it: in one of zoneinfo's folders, else in the
    tzdata package."""
    import zoneinfo
    from importlib import resources

    for folder in zoneinfo.TZPATH:
        if (Path(folder) / key).is_file():
            return (Path(folder) / key).read_bytes()
    *package, name = key.split("/")
    return resources.files(".".join(["tzdata", "zoneinfo", *package])).joinpath(name).read_bytes()


def predicted(kind: int, row: bytes, prior: bytes, i: int, step: int) -> int:
    """What PNG's filter ``kind`` predicts of a row's byte ``i`` from the bytes before it (a
    pixel of ``step`` bytes to the left, the row above, and above that pixel), each as the
    picture has them."""
    left = row[i - step] if i >= step else 0
    if kind < 2:
        return left * kind
    up = prior[i]
    if kind == 2:
        return up
    if kind == 3:
        return (left + up) >> 1
    corner = prior[i - step] if i >= step else 0
    guess = left + up - corner
    to_left, to_up, to_corner = abs(guess - left), abs(guess - up), abs(guess - corner)
    if to_left <= to_up and to_left <= to_corner:
        return left
    return up if to_up <= to_corner else corner


def png_planes(data: bytes) -> tuple[int, list[float], list[float]]:
    """A square PNG of 8 bits a sample (grey, grey and alpha, RGB or RGBA; not interlaced) as
    fan.rs reads it: its side, its grey (the mean of its colour channels) and its alpha, each
    from 0 to 1."""
    at, head, stream = 8, (), []
    while data[:8] == b"\x89PNG\r\n\x1a\n" and at < len(data):
        (length,) = struct.unpack_from(">I", data, at)
        kind, body = data[at + 4 : at + 8], data[at + 8 : at + 8 + length]
        if kind == b"IHDR":
            head = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            stream.append(body)
        at += 12 + length
    width, height, depth, colour, *_, interlaced = head or (0, 0, 0, 0, 0, 0, 0)
    channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(colour, 0)
    if not channels or depth != 8 or interlaced or width != height or not width:
        raise SystemExit("a fan's picture this does not read (8 bits a sample, square)")
    raw, stride = zlib.decompress(b"".join(stream)), width * channels
    pixels, prior = bytearray(), bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        kind, row = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride) if kind else ():
            row[i] = (row[i] + predicted(kind, row, prior, i, channels)) & 255
        pixels += row
        prior = row
    colours = 3 if channels > 2 else 1
    grey = [sum(pixels[i : i + colours]) / colours / 255 for i in range(0, len(pixels), channels)]
    if channels % 2:
        return width, grey, [1.0] * len(grey)
    return width, grey, [value / 255 for value in pixels[channels - 1 :: channels]]


def png(side: int, channels: int, pixels: bytes) -> bytes:
    """A square PNG of grey (``channels`` 1) or grey and alpha (2), 8 bits a sample: each row
    with the filter that leaves the smallest numbers, as most encoders choose it."""
    stride, prior, rows = side * channels, bytes(side * channels), bytearray()

    def cost(line: bytes) -> int:
        return sum(min(value, 256 - value) for value in line)

    for y in range(side):
        row = pixels[y * stride : (y + 1) * stride]
        tried = [
            bytes([kind, *((row[i] - predicted(kind, row, prior, i, channels)) & 255
                           for i in range(stride))])
            for kind in range(5)
        ]  # fmt: skip
        rows += min(tried, key=lambda line: cost(line[1:]))  # (the first of equals)
        prior = row

    def chunk(kind: bytes, body: bytes) -> bytes:
        crc = zlib.crc32(kind + body)
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", crc)

    head = struct.pack(">IIBBBBB", side, side, 8, 4 if channels == 2 else 0, 0, 0, 0)
    compressed = zlib.compress(bytes(rows), 9)
    return b"".join([b"\x89PNG\r\n\x1a\n", chunk(b"IHDR", head), chunk(b"IDAT", compressed),
                     chunk(b"IEND", b"")])  # fmt: skip


def half_fan(position: int) -> dict[str, bytes]:
    """The rotor's three pictures at one position at half their side, as fan.rs takes them.

    The renderer reads of each picture its grey and alpha: the shape times its alpha, the core
    from its floor up times the shape's alpha, the gloss times the shape's alpha, and the
    shape's alpha; then it averages each of those down to the rotor's size (13 to 40 px on
    the panels the page offers). Here each pixel is the mean of a square of four of the app's
    in those terms, so what the renderer makes of the half-size pictures is what it makes of
    the full ones, as near as 8 bits allow: the alpha is the four's mean, and a layer's grey
    its mean times alpha divided by the alpha written. The core's and the gloss's own alpha
    the renderer does not read (they are grey alone), and where the shape hides everything a
    layer carries nothing (0)."""
    folder = ROOT / "data" / FAN
    named = f"rotor_{{}}_{position:02}.png".format
    side, shape, alpha = png_planes((folder / named("shape")).read_bytes())
    _, core, _ = png_planes((folder / named("core")).read_bytes())
    _, gloss, _ = png_planes((folder / named("gloss")).read_bytes())
    if side % 2 or len(core) != side * side or len(gloss) != side * side:
        raise SystemExit("the fan's pictures are not of one even side")
    span = 1 - FAN_FLOOR

    def lit(grey: float) -> float:
        """The core layer as the renderer takes it: from its floor up, 0 to 1."""
        return min(max((grey - FAN_FLOOR) / span, 0.0), 1.0)

    small = side // 2
    shapes, cores, glosses = bytearray(), bytearray(), bytearray()
    for y in range(small):
        for x in range(small):
            corner = 2 * (y * side + x)
            four = (corner, corner + 1, corner + side, corner + side + 1)
            seen = round(sum(alpha[i] for i in four) / 4 * 255)
            if not seen:
                shapes += b"\0\0"
                cores.append(0)
                glosses.append(0)
                continue
            # each layer times alpha as the four have it, divided by the alpha read back
            share = 255 / 4 / seen
            shapes += bytes([min(round(sum(shape[i] * alpha[i] for i in four) * share * 255),
                                 255), seen])  # fmt: skip
            glosses.append(min(round(sum(gloss[i] * alpha[i] for i in four) * share * 255), 255))
            # the core's grey of the two nearest that comes nearest once taken from its floor
            # (which lies between two levels: everything at it or under it is 0)
            want = sum(lit(core[i]) * alpha[i] for i in four) * share
            near = min((FAN_FLOOR + span * want) * 255, 255)
            levels = sorted({math.floor(near), math.ceil(near)})
            cores.append(min(levels, key=lambda level: abs(lit(level / 255) - want)))
    return {
        named("shape"): png(small, 2, bytes(shapes)),
        named("core"): png(small, 1, bytes(cores)),
        named("gloss"): png(small, 1, bytes(glosses)),
    }


def data_files(work: Path) -> dict[str, bytes]:
    """Every file the program reads, by its path in the page's memory."""
    files: dict[str, bytes] = {}
    for font in FONTS:
        files[f"fonts/{font}.ttf"] = (ROOT / "data" / "fonts" / f"{font}.ttf").read_bytes()
    themes = ROOT / "data" / "themes"
    for file in sorted(themes.rglob("*")):
        if file.is_file():
            files[f"themes/{file.relative_to(themes).as_posix()}"] = file.read_bytes()
    for code in LANGUAGES[1:]:
        files[f"locale/{code}.json"] = (ROOT / "data" / "locale" / f"{code}.json").read_bytes()
    for key in ZONES:
        files[f"{ZONEINFO}/{key}"] = zone(key)
    for position in range(FAN_POSITIONS):
        for name, picture in half_fan(position).items():
            files[f"{FAN}/{name}"] = picture
    listed = json.dumps(later(themes), separators=(",", ":"))
    files["later.json"] = listed.encode("utf-8")
    pictures = work / "pictures"
    pictures.mkdir()
    files.update(demo(pictures))
    return files


def pack(files: dict[str, bytes]) -> bytes:
    """The files as one: "LPK1", how many, each one's path and length, then what is in them
    in that order (site/live/panel.js takes it apart)."""
    head = [PACK_MAGIC, struct.pack("<I", len(files))]
    for path, data in files.items():
        name = path.encode("utf-8")
        head += [struct.pack("<H", len(name)), name, struct.pack("<I", len(data))]
    return b"".join([*head, *files.values()])


def catalog() -> list[dict[str, Any]]:
    """The panels of the catalog as the page's finder shows them: what each is, its frames,
    how it is connected, its USB ids and how far its driver is."""
    (answer,) = ask([{"op": "theme_tables"}])
    panels = []
    for model in json.loads(answer["tables"])["MODELS"]:
        width, height = model["landscape"]
        panels.append({
            "id": model["id"], "vendor": model["vendor"], "label": model["label"],
            "inch": model["size_inch"], "round": model["shape"] == "round",
            "width": width, "height": height, "driver": model["driver"],
            "protocol": model["protocol_name"], "usb": model["usb_ids"],
        })  # fmt: skip
    return panels


def squeezed(data: bytes) -> bytes:
    """gzip, the same bytes for the same data (no time, no name)."""
    return gzip.compress(data, compresslevel=9, mtime=0)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--freetype", type=Path, help="FreeType's sources, unpacked")
    parser.add_argument("--jpeg", type=Path, help="libjpeg-turbo's sources, unpacked")
    parser.add_argument("--out", type=Path, default=ROOT / "site" / "live")
    parser.add_argument(
        "--only", choices=("program", "data", "catalog"), help="make only this part"
    )
    args = parser.parse_args(argv)
    args.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        if args.only in (None, "program"):
            made = build_program(work, args.freetype, args.jpeg)
            program = made.pop("panel.wasm")
            (args.out / "panel.wasm.gz").write_bytes(squeezed(program))
            print(f"panel.wasm.gz: {len(program)} bytes of program")
            (args.out / "licenses").mkdir(exist_ok=True)
            for name, text in made.items():
                (args.out / name).write_bytes(text)
        if args.only in (None, "data"):
            files = data_files(work)
            (args.out / "panel.pack.gz").write_bytes(squeezed(pack(files)))
            print(f"panel.pack.gz: {len(files)} files, {sum(map(len, files.values()))} bytes")
        if args.only in (None, "data", "catalog"):
            panels = catalog()
            text = json.dumps(panels, ensure_ascii=False, separators=(",", ":"))
            (args.out / "panels.json").write_text(text + "\n", encoding="utf-8")
            print(f"panels.json: {len(panels)} panels")
    for name in ("panel.wasm.gz", "panel.pack.gz", "panels.json"):
        if (args.out / name).is_file():
            print(f"{name}: {(args.out / name).stat().st_size} bytes to load")
    shutil.rmtree(WEB / "target" / "wasm32-wasip1" / "release" / "incremental", ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
