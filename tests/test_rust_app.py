"""rust/app (docs/RUST.md, R5, R6 and R9): `libre-panel`, the program of Rust, run as a
person runs it. It finds the app's files, reads config.toml, draws a theme's frame of readings
and writes it where it is told; its frames are the Rust renderer's, which test_rust_render.py
holds to the Python renderer's pixels. And with a simulated TURZX panel that Libre Panel's
engine has (tests/fake_panel.py behind its socket): its video with its start, its bit rate,
its stop and a hung decoder's restart, and its single pictures."""

from __future__ import annotations

import contextlib
import itertools
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import golden
import pytest
from PIL import Image, ImageChops, ImageStat
from rust_check import (
    find,
    pillow_libfreetype,
    pillow_libharfbuzz,
    pillow_libjpeg,
    pillow_libwebp,
    python_tzdata,
    run,
)

from libre_panel.datadir import DATA
from libre_panel.sensors.base import Reading

BUILTIN_THEMES_DIR = DATA / "themes"
# a comparison of what this computer has (its parts, its programs, its rights): what was kept
# is of CI's computers, and holds there
this_computer = pytest.mark.skipif(
    os.environ.get("GITHUB_ACTIONS") != "true",
    reason="what the Python app answered was kept on CI's computers",
)
# the services the Rust app has and the Python app never had (the light ring of Lian Li's
# screen): they are left out where the two apps' lists of services are held side by side
RUST_ONLY_SERVICES = ("lightring",)


def python_s_services(services: list[Any]) -> list[Any]:
    """The services of a catalog the Rust app gave, as the Python app lists them."""
    return [one for one in services if one.get("name") not in RUST_ONLY_SERVICES]


def _program() -> Path:
    check = find()
    if check is None:
        pytest.skip("rust/ is not built")
    program = check.with_name("libre-panel.exe" if os.name == "nt" else "libre-panel")
    if not program.is_file():
        pytest.skip("libre-panel is not built")
    return program


def _libraries() -> dict[str, str]:
    """The libraries of C the comparisons use (rust_check.run), named to the program."""
    libraries = {"LP_LIBJPEG": pillow_libjpeg(), "LP_LIBFREETYPE": pillow_libfreetype(),
                 "LP_LIBHARFBUZZ": pillow_libharfbuzz(), "LP_TZDATA": python_tzdata()}  # fmt: skip
    return {**pillow_libwebp(), **{n: f for n, f in libraries.items() if f is not None}}


def _run(home: Path, *args: str, **more: str) -> subprocess.CompletedProcess[str]:
    """The program run with its settings in ``home`` and the app's files the Python app's
    (``more``: what else its environment has)."""
    env = {**os.environ, "LIBRE_PANEL_HOME": str(home), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), **more}  # fmt: skip
    return subprocess.run([str(_program()), *args], env=env, capture_output=True,
                          encoding="utf-8", timeout=120, check=False)  # fmt: skip


NAMES = ("cpu.name", "gpu.name", "mem.name", "mem.speed")  # what sensors/hardware.py gives


def _asked(
    port: int, request: bytes, done: bool = True, wait: float = 60, left: bool = False
) -> tuple[str, dict[str, str], bytes]:
    """What the server on ``port`` answers to ``request``: its status line, its headers (but
    for the server's name and the date) and its body. ``done``: the request's end said by
    closing the way there (else it stays open, as a browser's that waits for a picture);
    ``wait``: seconds without a word from the server before it is taken for hung. ``left``:
    the browser has left by the time the server reads its request: the request is held back
    until the way there is closed, so that both arrive as one (a server that read the request
    before the end was said took the browser for waiting, now and then on a busy machine)."""
    with socket.create_connection(("127.0.0.1", port), timeout=wait) as link:
        if left and hasattr(socket, "TCP_CORK"):
            link.setsockopt(socket.IPPROTO_TCP, socket.TCP_CORK, 1)
        link.sendall(request)
        if done:
            link.shutdown(socket.SHUT_WR)
        answer = b""
        while chunk := link.recv(65536):
            answer += chunk
    if not answer.startswith(b"HTTP/"):
        return "", {}, answer  # (a request without a version: the body alone)
    head, _, body = answer.partition(b"\r\n\r\n")
    status, *lines = head.decode("latin-1").split("\r\n")
    headers = dict(line.split(": ", 1) for line in lines)
    assert headers.pop("Date").endswith(" GMT") and "LibrePanelEditor/" in headers.pop("Server")
    return status, headers, body


def _lines(done: subprocess.CompletedProcess[str]) -> list[str]:
    """What `sensors` listed, without the sky's readings (always on, and a test of their
    own)."""
    return [line for line in done.stdout.splitlines() if not line.startswith(("moon.", "sun."))]


def _kept_readings(told: dict[str, list[Any]]) -> dict[str, Reading]:
    """Readings the Python app made of what a test gives the program (kept: golden.told), each
    with its value, unit and label, in their order."""
    return {key: Reading(key, value, unit, label) for key, (value, unit, label) in told.items()}


def _checked_readings(rows: list[list[Any]]) -> dict[str, Reading]:
    """Readings as lp-check gives them (a key, a value, a unit and a label each; a float as
    Python writes it)."""

    def value(given: Any) -> Any:
        return float(given["float"]) if isinstance(given, dict) and "float" in given else given

    return {key: Reading(key, value(given), unit, label) for key, given, unit, label in rows}


def _unnamed(lines: list[str]) -> list[str]:
    """`lines` of readings without the names of this computer's parts (NAMES)."""
    return [line for line in lines if line.split()[0] not in NAMES]


# (letters want FreeType, loaded where the program runs: Pillow's own, which its Windows
# wheels have built in; docs/RUST.md, R2)
draws = pytest.mark.skipif(pillow_libfreetype() is None, reason="needs Pillow's FreeType")


@draws
@pytest.mark.parametrize("theme", ["studio", "arena"])
def test_amounts_of_data_are_said_in_mb_alone_where_config_toml_says_so(
    tmp_path: Path, theme: str
) -> None:
    """data_unit = "mb" (Settings → Panel → Amounts of data): the network's rates (Studio's
    {value:bytes}/s) and the graphics card's memory (Arena's rings) in MB alone; "auto" draws
    as config.toml without the key, to the bit."""
    drawn = {}
    for unit in ("", "auto", "mb"):
        home = tmp_path / (unit or "none")
        home.mkdir()
        (home / "config.toml").write_text(f'data_unit = "{unit}"\n' if unit else "",
                                          encoding="utf-8")  # fmt: skip
        out = home / "frame.png"
        done = _run(home, "render", "--demo", "--theme", theme, "--output", str(out),
                    LP_NOW="1760000000", TZ="UTC")  # fmt: skip
        assert done.returncode == 0, done.stderr
        with Image.open(out) as frame:
            drawn[unit] = frame.convert("RGB").tobytes()
    assert drawn["auto"] == drawn[""]
    assert drawn["mb"] != drawn["auto"]


@draws
def test_it_draws_a_theme_into_a_png_file(tmp_path: Path) -> None:
    out = tmp_path / "frames" / "frame.png"
    done = _run(tmp_path, "render", "--demo", "--theme", "lumen", "--output", str(out))
    assert done.returncode == 0, done.stderr
    assert "theme lumen" in done.stderr
    with Image.open(out) as frame:
        assert frame.size == (1920, 480) and frame.mode == "RGB"
        assert len(frame.getcolors(1 << 24)) > 500  # (a picture, not one colour)
        cover = frame.crop((87, 85, 303, 301))  # (the middle of the album's cover, 67-323)
        below = frame.crop((67, 323, 323, 345)).convert("L")
    assert not out.with_name("frame.png.tmp").exists()
    # the demo's pictures come with its readings (DemoProvider.images): the album's cover is
    # on the card as the preview shows it, where the loop drew the note that stands for none;
    # round about it the loop's frame has its glow while the track plays (render/shine.py), the
    # preview none
    assert _run(tmp_path, "preview", "lumen", "-o", str(tmp_path / "preview.png")).returncode == 0
    with Image.open(tmp_path / "preview.png") as preview:
        shown = preview.convert("RGB").crop((87, 85, 303, 301))
        dark = preview.convert("L").crop((67, 323, 323, 345))
    assert len(cover.getcolors(1 << 24)) > 2000
    assert max(ImageStat.Stat(ImageChops.difference(cover, shown)).mean) < 1.0
    assert ImageStat.Stat(below).mean[0] > ImageStat.Stat(dark).mean[0] + 10


@draws
def test_what_is_said_of_the_panel_is_in_the_apps_language(tmp_path: Path) -> None:
    """What the panel's drivers say (none found; what the pictures go to) is said in the app's
    language, as Python's drivers say it: the TURZX driver said it in English."""
    from libre_panel import i18n

    def said(text: str, **values: str) -> str:
        was = i18n.language()
        i18n.set_language("de")
        try:
            return i18n.t(text, **values)
        finally:
            i18n.set_language(was)

    config = tmp_path / "config.toml"
    start = 'theme = "lumen"\nlanguage = "de"\n[sensors]\nproviders = []\n[device]\n'
    config.write_text(start + 'driver = "virtual"\noutput = "frame.png"\n', encoding="utf-8")
    done = _run(tmp_path, "run", "--demo", "--frames", "2")
    assert done.returncode == 0, done.stderr
    target = said("PNG file {path}", path=str(tmp_path / "frame.png"))
    assert target.startswith("PNG-Datei ") and f"showing on {target}" in done.stderr, done.stderr
    # no panel there: the driver's word of it, in German
    config.write_text(start + 'driver = "turzx"\nmodel = "turing-12.3-usb"\n', encoding="utf-8")
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries()}  # fmt: skip
    with subprocess.Popen([str(_program()), "run", "--demo"], env=env, stdout=subprocess.DEVNULL,
                          stderr=subprocess.PIPE, encoding="utf-8") as program:  # fmt: skip
        try:
            assert program.stderr is not None
            lines = []
            for line in program.stderr:
                lines.append(line)
                if "panel not available" in line or len(lines) > 20:
                    break
        finally:
            program.kill()
    missing = said("no Turing/TURZX USB panel found. Is it plugged in, and is the TURZX app "
                   "closed? (it holds the device exclusively)")  # fmt: skip
    assert missing.startswith("kein Turing/TURZX-USB-Panel") and missing in lines[-1], lines


@draws
def test_a_bug_in_the_panels_loop_is_said_and_the_panel_goes_on(tmp_path: Path) -> None:
    """A bug in the panel's loop (made here at a frame named, once): its message and its place
    are said (on the standard error and in the log), and the loop starts again instead of
    leaving the panel standing still, as the loops of the panels beside it do."""
    (tmp_path / "config.toml").write_text(
        'theme = "lumen"\nfps = 20\n[device]\ndriver = "virtual"\noutput = "frame.png"\n'
        "[sensors]\nproviders = []\n",
        encoding="utf-8",
    )
    done = _run(tmp_path, "run", "--demo", "--frames", "8", LP_BUG_AT_FRAME="3")
    assert done.returncode == 0, done.stderr
    said = done.stderr
    assert "unexpected error: panicked at" in said and "mainloop.rs" in said, said
    assert "a bug at frame 3, as LP_BUG_AT_FRAME asks for" in said
    assert "the panel's loop crashed; starting again" in said
    assert said.count("libre-panel: theme lumen") == 2, said  # (shown anew after it)
    assert (tmp_path / "frame.png").is_file()


@draws
def test_preview_draws_a_theme_as_cli_py_does(tmp_path: Path) -> None:
    done = _run(tmp_path, "preview", "terra", "-o", str(tmp_path / "terra.png"))
    assert done.returncode == 0, done.stderr
    with Image.open(tmp_path / "terra.png") as frame:
        assert done.stdout == f"wrote {tmp_path / 'terra.png'} ({frame.width}x{frame.height})\n"
        assert len(frame.getcolors(1 << 24)) > 500
    # a theme's folder, and the default name of the file (in the folder the program runs in)
    done = subprocess.run([str(_program()), "preview", str(BUILTIN_THEMES_DIR / "lumen")],
                          env={**os.environ, "LIBRE_PANEL_HOME": str(tmp_path),
                               "LIBRE_PANEL_DATA": str(DATA), **_libraries()},
                          cwd=tmp_path, capture_output=True, encoding="utf-8", timeout=120,
                          check=False)  # fmt: skip
    assert done.returncode == 0, done.stderr
    with Image.open(tmp_path / "preview.png") as frame:
        assert frame.size == (1920, 480)
    missing = _run(tmp_path, "preview", "no-such-theme")
    assert missing.returncode != 0 and "no-such-theme" in missing.stderr


@draws
def test_it_follows_config_toml(tmp_path: Path) -> None:
    (tmp_path / "config.toml").write_text(
        'theme = "terra"\nfps = 5\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = ["psutil", "nope"]\n',
        encoding="utf-8",
    )
    said = _run(tmp_path, "config")
    assert said.returncode == 0, said.stderr
    assert "theme: terra" in said.stdout and "sensors: psutil, nope" in said.stdout
    done = _run(tmp_path, "run", "--frames", "3")
    assert done.returncode == 0, done.stderr
    assert "theme terra" in done.stderr
    # (a source nobody brings does not stop the panel: said in create_provider's words)
    unknown = "sensor source 'nope' not started: unknown sensor provider 'nope' (available: "
    assert unknown in done.stderr, done.stderr
    with Image.open(tmp_path / "panel.png") as frame:  # (relative: in the settings folder)
        assert frame.mode == "RGB" and frame.width > frame.height


@draws
def test_a_quarter_turn_draws_a_bars_picture_across_it_in_its_version_for_that_way(
    tmp_path: Path,
) -> None:
    """`rotate = 90` or 270 on a 9.2" bar mounted on its side puts the picture across it:
    drawn 480 x 1920 in Lumen's version for a bar on end, as `orientation = "portrait"` draws
    it, and 1920 x 480 again where the bar stands on end (the PNG file that stands in for the
    panel shows the picture upright: only a panel gets it turned). Half a turn, and a quarter
    on the square TX360, keep the picture's size and theme."""
    for model, orientation, rotate, theme, size in (
        ("turing-9.2-usb", "landscape", 0, "lumen", (1920, 480)),
        ("turing-9.2-usb", "landscape", 90, "lumen-vertical", (480, 1920)),
        ("turing-9.2-usb", "landscape", 180, "lumen", (1920, 480)),
        ("turing-9.2-usb", "", 270, "lumen-vertical", (480, 1920)),
        ("turing-9.2-usb", "portrait", 90, "lumen", (1920, 480)),
        ("jonsbo-tx360", "", 0, "lumen-480x480", (480, 480)),
        ("jonsbo-tx360", "", 90, "lumen-480x480", (480, 480)),
    ):
        (tmp_path / "config.toml").write_text(
            f'theme = "lumen"\n[device]\nmodel = "{model}"\ndriver = "virtual"\n'
            f'output = "panel.png"\norientation = "{orientation}"\nrotate = {rotate}\n'
            "[sensors]\nproviders = []\n",
            encoding="utf-8",
        )
        done = _run(tmp_path, "run", "--demo", "--frames", "2")
        what = (model, orientation, rotate)
        assert done.returncode == 0, (what, done.stderr)
        assert f"libre-panel: theme {theme}\n" in done.stderr, (what, done.stderr)
        with Image.open(tmp_path / "panel.png") as frame:
            assert frame.size == size, what


def test_with_the_highest_rights_the_picture_file_goes_only_where_others_may_not_write(
    tmp_path: Path,
) -> None:
    """device.output with the highest rights (LP_TEST_RIGHTS=admin): into a folder that
    programs without them may change no file is written, and the log says why and what to do;
    without them it is written there (lp_rights, display.rs)."""
    anyone = tmp_path / "anyone"
    anyone.mkdir()
    anyone.chmod(0o777)  # (anyone may change it: on Windows a temporary folder is so anyway)
    frame = anyone / "panel.png"
    (tmp_path / "config.toml").write_text(
        f'theme = "lumen"\n[device]\ndriver = "virtual"\noutput = {json.dumps(str(frame))}\n'
        "[sensors]\nproviders = []\n",
        encoding="utf-8",
    )
    done = _run(tmp_path, "run", "--demo", "--frames", "2", LP_TEST_RIGHTS="admin")
    assert done.returncode == 0, done.stderr
    assert not frame.exists() and not frame.with_name("panel.png.tmp").exists()
    said = f"{frame} is not written: Libre Panel runs with the highest rights"
    assert done.stderr.count(said) == 1, done.stderr
    done = _run(tmp_path, "run", "--demo", "--frames", "2", LP_TEST_RIGHTS="user")
    assert done.returncode == 0, done.stderr
    assert frame.is_file() and said not in done.stderr


def _engine() -> str:
    """Libre Panel's engine with its panel mode (its `version` says "panel" after its x264
    build): the one LIBRE_PANEL_ENGINE names, the one on PATH, or the one built in this
    checkout (engine/target/release); "" without one."""
    exe = "libre-panel-engine" + (".exe" if os.name == "nt" else "")
    built = Path(__file__).resolve().parents[1] / "engine" / "target" / "release" / exe
    named = os.environ.get("LIBRE_PANEL_ENGINE", "")
    for found in (named, shutil.which("libre-panel-engine") or "", str(built)):
        if not found or not Path(found).is_file():
            continue
        try:
            done = subprocess.run([found, "version"], capture_output=True, timeout=10,
                                  check=False)  # fmt: skip
        except (OSError, subprocess.SubprocessError):
            continue
        said = done.stdout.decode("utf-8", "replace")
        if done.returncode == 0 and "panel" in said.split("(")[-1]:
            return found
    return ""


@contextlib.contextmanager
def _running_app(path: Path) -> Iterator[None]:
    """The lock a running Libre Panel holds on `path` (libre-panel.lock in its settings
    folder, its process's number in it), held for as long as the block lasts."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "a+b") as handle:
        if sys.platform == "win32":
            import msvcrt

            handle.seek(0)
            msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl

            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        handle.seek(0)
        handle.truncate()
        handle.write(str(os.getpid()).encode())
        handle.flush()
        try:
            yield
        finally:
            if sys.platform == "win32":
                handle.seek(0)
                msvcrt.locking(handle.fileno(), msvcrt.LK_UNLCK, 1)
            else:
                fcntl.flock(handle.fileno(), fcntl.LOCK_UN)


class Rig:
    """A simulated TURZX panel (fake_panel.py, behind a socket) that Libre Panel's engine has,
    for the program: config.toml in a settings folder of its own, and the program run on it."""

    def __init__(self, home: Path, pid: int = 0x0092, native: tuple[int, int] = (480, 1920)):
        pytest.importorskip("usb.core")  # (the simulated panel speaks pyusb's errors)
        from fake_panel import FakePanel
        from panel_socket import PanelSocket

        self.engine = _engine()
        if not self.engine:
            pytest.skip("needs libre-panel-engine with its panel mode (cargo build --release)")
        self.home = home
        self.fake = FakePanel(pid=pid, native=native)
        self.sock = PanelSocket(self.fake)
        # (whether the panel is on the bus, as a file the program looks for)
        self.present = home / "panel-present"
        self._watching = True
        self._watcher = threading.Thread(target=self._watch, daemon=True)
        self._watcher.start()

    def _watch(self) -> None:
        while self._watching:
            if self.fake.present:
                self.present.touch()
            else:
                self.present.unlink(missing_ok=True)
            time.sleep(0.02)

    def env(self, **more: str) -> dict[str, str]:
        return {"LP_ENGINE_LINK": self.sock.link, "LIBRE_PANEL_ENGINE": self.engine,
                "LP_ENGINE_PRESENT": str(self.present), **more}  # fmt: skip

    def config(self, text: str) -> None:
        (self.home / "config.toml").write_text(text, encoding="utf-8")

    def run(self, *args: str, **more: str) -> subprocess.CompletedProcess[str]:
        return _run(self.home, *args, **self.env(**more))

    def close(self) -> None:
        self._watching = False
        self._watcher.join(1)
        self.sock.close()


@pytest.fixture
def rig(tmp_path: Path) -> Iterator[Rig]:
    made = Rig(tmp_path)
    yield made
    made.close()


# what a look asks: the sync, the sizes of the panel's four files, the player's state, the
# folder's listing
LOOK = [10, 98, 98, 98, 98, 112] + [99] * 20
SETTINGS, BOOT_SIGN = "usr/data/app.cfg", "usr/data/boot.sign"
BOOT_LOGO, STANDBY_CLIP = "usr/data/boot.jpg", "usr/data/standby.h264"  # (a TURZX panel's files)
BRIGHTNESS_40 = 40  # 40 % on the panel's scale of 0 to 102


def _said(out: str) -> list[str]:
    """`start-screen`'s lines without their times and the answers' bytes."""
    lines = []
    for line in out.splitlines():
        line = re.sub(r"^(\[\d+\]) \+\d+ ms: ", r"\1 ", line)
        line = re.sub(r" \[[0-9a-f ]+\] \(taken after \d+ ms, answered after \d+ ms\)$", "", line)
        line = re.sub(r" \(its listing came in \d+ ms\)$", "", line)
        line = re.sub(r", \d+\.\d s into the wait$", "", line)
        line = re.sub(r"\(it was there for \d+ ms\)", "(it was there for N ms)", line)
        lines.append(line)
    return lines


def _folder(clip: int = 0, logo: int = 0, settings: int | None = 96) -> dict[str, bytes]:
    """A 9.2"'s folder as it lists it: its settings, the boot logo, boot.sign, the clip."""
    files = {SETTINGS: bytes(settings or 0), BOOT_LOGO: bytes(logo), BOOT_SIGN: bytes(4),
             STANDBY_CLIP: bytes(clip)}  # fmt: skip
    gone = [name for name, size in ((BOOT_LOGO, logo), (STANDBY_CLIP, clip)) if not size]
    gone += [SETTINGS] if settings is None else []
    return {name: data for name, data in files.items() if name not in gone}


def test_a_turzx_panels_own_screens_are_looked_at_and_taken_off_from_the_terminal(
    rig: Rig,
) -> None:
    """`libre-panel start-screen` (issue 52): what a TURZX panel holds, asked without the
    video's start (no 110: it plays the standby clip); the sync is the first thing sent, and
    nothing follows where the answer is no TURZX panel's. `remove-clip` stops the clip the
    panel may be playing (111, as the app does at each of its starts: a file was only ever
    seen taken off a panel that was not playing it), takes the standby clip off (42) and
    asks that the clip is off; `remove-logo` takes the boot logo off.
    The settings are saved with the start as the panel came (125, start mode 0) only once
    the clip is off, and only where that is asked for (`default-start`) or the panel's
    settings file is there and empty. A step goes to the 9.2" alone, the model it was seen
    to work on, whatever model is named; a look is at any panel of the family, with
    `--model` at that model and no other. Nothing is written to the panel's files, and
    nothing goes while the app runs."""
    fake = rig.fake
    fake.files = _folder(clip=2000, logo=1000)
    # (the settings are saved with the panel's brightness as config.toml has it)
    rig.config("[device]\nbrightness = 40\n")
    saved = bytes([BRIGHTNESS_40, 0, 0, 0, 0, 0])
    off = f"take the standby clip off (42 {STANDBY_CLIP})"
    save = "save the settings with the start as the panel came (125, start mode 0)"

    def run(*words: str, **more: str) -> tuple[int, list[str]]:
        fake.commands.clear()
        fake.saved.clear()
        done = rig.run("start-screen", *words, **more)
        lines = _said(done.stdout)
        steps = [word for n, word in enumerate(words)
                 if "--model" not in (word, words[n - 1] if n else "")]  # fmt: skip
        asked = " ".join(steps) or "look"
        assert lines[0].startswith("Libre Panel ") and lines[0].endswith(f": start-screen {asked}")
        if lines[1].startswith("not done: "):  # (no panel was taken)
            return done.returncode, lines[1:]
        assert lines[1] == "[1] on the bus: the simulated panel", (done.stdout, done.stderr)
        return done.returncode, lines[2:]

    # what it holds: asked, nothing else
    assert run() == (0, [
        "[1] open",
        "[1] sync (10): firmware turzx_00",
        f"[1] {STANDBY_CLIP} (98): 2000 bytes",
        f"[1] {BOOT_LOGO} (98): 1000 bytes",
        f"[1] {SETTINGS} (98): 96 bytes",
        f"[1] {BOOT_SIGN} (98): 4 bytes",
        "[1] is its own clip playing (112): accepted",
        "[1] usr/data holds app.cfg, boot.jpg, boot.sign, standby.h264",
        "done",
    ])  # fmt: skip
    assert fake.commands == LOOK
    # the clip taken off and checked; the settings file is there with its bytes: left
    assert run("remove-clip") == (0, [
        "[1] open",
        "[1] sync (10): firmware turzx_00",
        "[1] stop the clip it may be playing (111): accepted",
        f"[1] {off}: accepted",
        f"[1] {STANDBY_CLIP} (98): none",
        f"[1] {SETTINGS} (98): 96 bytes",
        "[1] the panel's settings file has 96 bytes: its settings are left as they are "
        "(default-start saves them anew)",
        f"[1] {BOOT_LOGO} (98): 1000 bytes",
        f"[1] {BOOT_SIGN} (98): 4 bytes",
        "[1] is its own clip playing (112): accepted",
        "[1] usr/data holds app.cfg, boot.jpg, boot.sign",
        "done",
    ])  # fmt: skip
    assert fake.commands == [10, 111, 42, *LOOK[1:]]
    assert set(fake.files) == {SETTINGS, BOOT_LOGO, BOOT_SIGN} and fake.saved == []
    # the settings saved where that is asked for: the clip is asked to be off first
    code, lines = run("default-start")
    assert code == 0 and lines[2:4] == [
        f"[1] {STANDBY_CLIP} (98): none",
        f"[1] {save}: accepted",
    ]
    assert fake.commands == [10, 98, 125, *LOOK[2:]] and fake.saved == [saved]
    # ... and never beside a clip
    fake.files = _folder(clip=2000, logo=1000)
    code, lines = run("default-start")
    assert code == 1 and 125 not in fake.commands and fake.saved == []
    assert lines[3] == (
        f"[1] {save}: not sent, the standby clip is on the panel (2000 bytes; remove-clip "
        "takes it off)"
    )
    assert lines[-1] == "not done: the panel did not accept: default-start"
    # all three: the clip stopped, the files, then the settings
    code, lines = run("factory")
    assert code == 0 and fake.commands == [10, 111, 42, 42, 98, 98, 125, *LOOK[3:]]
    assert set(fake.files) == {SETTINGS, BOOT_SIGN} and fake.saved == [saved]
    assert lines[-2:] == ["[1] usr/data holds app.cfg, boot.sign", "done"]
    # a settings file that is there and empty: saved anew, though it was not asked for (the
    # folder is looked at first: a panel may say 0 bytes of a file it has not)
    fake.files = _folder(clip=2000, settings=0)
    code, lines = run("remove-clip")
    assert code == 0 and fake.saved == [saved]
    assert fake.commands == [10, 111, 42, 98, 98, *[99] * 20, 125, 98, 98, 98, 112]
    assert lines[5:9] == [
        f"[1] {SETTINGS} (98): 0 bytes",
        "[1] usr/data holds app.cfg, boot.sign",
        "[1] the panel's settings file is there and empty: saved anew",
        f"[1] {save}: accepted",
    ]
    # ... one the panel has not: left (another firmware may keep its settings elsewhere)
    fake.files = _folder(clip=2000, settings=None)
    code, lines = run("remove-clip")
    assert code == 0 and fake.saved == [] and 125 not in fake.commands
    assert lines[6] == (
        f"[1] the panel has no {SETTINGS}: its settings are left as they are (default-start "
        "saves them anew)"
    )
    # a clip the panel keeps: sent twice, said, and the settings are not saved beside it
    fake.files = _folder(clip=3000)
    fake.kept_files = {STANDBY_CLIP}
    code, lines = run("remove-clip", "default-start")
    assert code == 1 and fake.saved == [] and 125 not in fake.commands
    assert fake.commands == [10, 111, 42, 98, 42, 98, *LOOK[2:]]
    assert lines[5:9] == [
        f"[1] {off}: accepted, but the panel still has the file (3000 bytes)",
        f"[1] {off}: accepted",
        f"[1] {STANDBY_CLIP} (98): 3000 bytes",
        f"[1] {off}: accepted, but the panel still has the file (3000 bytes); not sent again",
    ]
    assert lines[9] == f"[1] {save}: not sent, the clip is still on the panel"
    assert lines[-1] == "not done: the panel did not accept: remove-clip, default-start"
    fake.kept_files = set()
    # a step goes to the 9.2" alone: another model of the family is sent nothing
    code, lines = run("remove-clip", LP_ENGINE_MODEL="turing-8.8-usb")
    assert (code, fake.commands) == (1, [])
    assert lines == ['not done: these steps are known on the Turing 9.2" only; this panel is a '
                     'Turing 8.8": nothing was sent to it']  # fmt: skip
    # ... nor with its model named: a step is for the 9.2", whatever is asked for
    code, lines = run("remove-clip", "--model", "turing-8.8-usb", LP_ENGINE_MODEL="turing-8.8-usb")
    assert (code, fake.commands) == (1, [])
    assert lines == ['not done: these steps are known on the Turing 9.2" only: nothing is sent '
                     'to a Turing 8.8"']  # fmt: skip
    # a look is at any panel of the family (the app asks the same of each of them) ...
    code, lines = run(LP_ENGINE_MODEL="turing-8.8-usb")
    assert (code, fake.commands) == (0, LOOK)
    # ... and where several are on the PC, at the model named and no other
    code, lines = run("--model", "turing-8.8-usb", LP_ENGINE_MODEL="turing-8.8-usb")
    assert (code, fake.commands) == (0, LOOK)
    code, lines = run("--model", "turing-12.3-usb")
    assert (code, fake.commands) == (1, [])
    assert lines == ['not done: no Turing 12.3" is on the bus (a Turing 9.2" is: another panel, '
                     "nothing was sent to it)"]  # fmt: skip
    fake.files = _folder(clip=3000)
    code, lines = run("remove-clip", "--model", "turing-9.2-usb")
    assert (code, fake.commands) == (0, [10, 111, 42, *LOOK[1:]])
    assert STANDBY_CLIP not in fake.files
    # a panel of another maker under the same USB vendor id is no TURZX panel
    fake.commands.clear()
    wrong = rig.run("start-screen", "--model", "lianli-universal-9.2")
    assert wrong.returncode != 0 and fake.commands == []
    assert "start-screen: --model: lianli-universal-9.2 is no TURZX USB panel" in wrong.stderr
    # ... and one that does not answer the sync as a TURZX panel does is sent nothing more
    fake.hello = b"other_00"
    code, lines = run("remove-clip")
    assert (code, fake.commands) == (1, [10])
    assert lines[-1] == (
        "not done: the panel does not answer the sync as a TURZX panel does (0a c8 6f 74 68 65 "
        "72 5f 30 30 00 00 00 00 00 00): nothing was changed on it"
    )
    fake.hello = b"turzx_00"
    # one that takes the sync and says nothing is said to be on the bus without an answer
    # (the sync is sent again for the time the first answer has: each one was taken)
    fake.unanswered = {10}
    code, lines = run()
    fake.unanswered = set()
    assert code == 1 and set(fake.commands) == {10} and len(fake.commands) > 5
    assert re.fullmatch(
        r"\[1\] sync \(10\): sent \d+ times, each taken after \d+(?: to \d+)? ms, no answer in "
        r"\d+ ms",
        lines[1],
    ), lines[1]
    assert lines[-1] == "not done: the panel is on the bus and does not answer"
    # ... and so is one whose port sends back what it gets (a port does until the panel's
    # program has set it up): what comes back is no answer, however it begins (the first
    # piece begins as the sync's answer does), and is told once. (A sync comes back in 11
    # pieces, and in 12 at one moment in 800: the time is in the packet, and its bytes are
    # written out longer then)
    fake.cooked_s = 1e9
    code, lines = run()
    fake.cooked_s = None
    assert code == 1 and set(fake.commands) == {10} and fake.unread == fake.commands
    fake.unread.clear()
    assert re.fullmatch(
        r"\[1\] sync \(10\): not read: the panel's port sent it back \(1[12] pieces, \d+ bytes, "
        r'beginning 0a c8 [0-9a-f ]+; as text "[^"]+"\)',
        lines[1],
    ), lines[1]
    assert re.fullmatch(
        r"\[1\] sync \(10\): sent (\d+) times, each taken after \d+(?: to \d+)? ms, \1 of them "
        r"sent back unread, no answer in \d+ ms",
        lines[2],
    ), lines[2]
    assert lines[3:] == ["not done: the panel is on the bus and does not answer"]
    # a word that is no step
    fake.commands.clear()
    wrong = rig.run("start-screen", "write-logo")
    assert wrong.returncode != 0 and fake.commands == []
    assert "start-screen: unrecognized argument write-logo" in wrong.stderr
    # not while the app runs: it has the panel
    with _running_app(rig.home / "libre-panel.lock"):
        refused = rig.run("start-screen", "remove-clip")
    assert refused.returncode == 1 and fake.commands == []
    assert "Libre Panel is running and has the panel: quit it first" in refused.stderr


def _waiting(rig: Rig, *words: str, **more: str) -> subprocess.Popen[str]:
    """`libre-panel start-screen WORDS --wait`, running (the panel watched for half a second
    before it is said to stay, where no other time is given)."""
    env = {**os.environ, "LIBRE_PANEL_HOME": str(rig.home), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), **rig.env(**{"LP_ENGINE_STAY_MS": "500", **more})}  # fmt: skip
    return subprocess.Popen([str(_program()), "start-screen", *words], env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                            encoding="utf-8")  # fmt: skip


def _away(rig: Rig) -> None:
    """The simulated panel off the bus, and seen to be (its file gone for a while: the rig
    looks every 20 ms, and may still write it once after the panel has left)."""
    rig.fake.unplugged = True
    gone, deadline = None, time.monotonic() + 5
    while time.monotonic() < deadline:
        if rig.present.exists():
            gone = None
        elif gone is None:
            gone = time.monotonic()
        elif time.monotonic() - gone > 0.1:
            return
        time.sleep(0.01)


def _comes_and_goes(rig: Rig, there: float, away: float) -> threading.Event:
    """The simulated panel on the bus for ``there`` seconds and off it for ``away``, over and
    over, until the event it returns is set."""
    stop = threading.Event()

    def loop() -> None:
        while not stop.is_set():
            rig.fake.unplugged = False
            if stop.wait(there):
                return
            rig.fake.unplugged = True
            stop.wait(away)

    threading.Thread(target=loop, daemon=True).start()
    return stop


def test_a_panel_that_keeps_restarting_is_met_each_time_it_comes(rig: Rig) -> None:
    """`start-screen --wait` (issue 52: a 9.2" on the USB for 2 s and gone for 1, without
    end): the panel is waited for and taken the moment it is on the bus. A step whose answer
    did not come is sent again the next time the panel comes, what it accepted or said is
    not; once no step is open the panel is only watched. One that stays is said to; one that
    still leaves, that takes no packet or that never comes is said so, with how long it was
    on the bus; one that cannot be opened in time, or says nothing, is waited for until the
    time is over, and the sync is sent again while it is there and unanswered (whether the
    panel takes the next ones tells whether anything on it reads). The sync is the first
    thing sent each time the panel comes: a panel that starts reads nothing at first (its
    port takes nothing, then sends back what it gets), so a step sent first would be lost.
    One that restarts at its clip's end stays once the clip is stopped, which is the first
    thing remove-clip does. Another panel of the family on the same PC
    is told and sent nothing."""
    fake = rig.fake
    rig.config("[device]\nbrightness = 40\n")
    saved = bytes([BRIGHTNESS_40, 0, 0, 0, 0, 0])
    stays = (
        "the panel stays for now: it was on the bus and answering 0 s after it came. Unplug "
        "it for 10 seconds and plug it in again: if it starts and stays on, it is back."
    )
    off = f"take the standby clip off (42 {STANDBY_CLIP})"
    # away: waited for; its program ends as the clip goes (no answer): the next time it comes
    # the step is sent again, after the sync, the settings follow, and it stays
    fake.files = _folder(clip=706912)
    fake.leaves_once, fake.gone_reads_fail, fake.restart_away_s = {42}, True, 0.4
    _away(rig)
    fake.commands.clear()
    with _waiting(rig, "remove-clip", "default-start", "--wait", "60") as waiting:
        time.sleep(0.7)
        assert waiting.poll() is None and fake.commands == []
        fake.unplugged = False
        out, err = waiting.communicate(timeout=60)
    assert waiting.returncode == 0, (out, err)
    assert fake.commands == [10, 111, 42, 10, 111, 42, 98, 125, *LOOK[2:], 112]
    assert set(fake.files) == {SETTINGS, BOOT_SIGN} and fake.saved == [saved]
    lines = _said(out)
    assert lines[1:5] == [
        "waiting up to 60 s for the panel: plug it in, or let it come back",
        "[1] on the bus: the simulated panel",
        "[1] open",
        "[1] sync (10): firmware turzx_00",
    ]
    assert lines[5] == "[1] stop the clip it may be playing (111): accepted"
    assert lines[6].startswith(f"[1] {off}: taken after ")
    assert lines[7:13] == [
        "[1] left the bus (it was there for N ms)",
        "[2] on the bus: the simulated panel",
        "[2] open",
        "[2] sync (10): firmware turzx_00",
        "[2] stop the clip it may be playing (111): accepted",
        f"[2] {off}: accepted",
    ]
    assert lines[-3:] == [
        "[2] still there: is its own clip playing (112): accepted",
        stays,
        "done",
    ]
    # its clip off, and it still comes and goes: watched five times more, nothing sent, then
    # said
    fake.files = _folder(clip=706912)
    fake.saved.clear()
    _away(rig)
    fake.commands.clear()
    stop = _comes_and_goes(rig, 0.3, 0.15)
    with _waiting(rig, "remove-clip", "--wait", "60") as waiting:
        out, err = waiting.communicate(timeout=60)
    stop.set()
    assert waiting.returncode == 1, (out, err)
    assert fake.commands == [10, 111, 42, *LOOK[1:]] and fake.saved == []
    lines = _said(out)
    assert re.fullmatch(
        r"not done: the panel came 6 times and did not stay \(on the bus for \d+(?: to \d+)? ms\); "
        r"2 of 2 steps are done",
        lines[-1],
    ), lines[-1]
    assert lines[-4:-1] == ["[6] on the bus: the simulated panel", "[6] open",
                            "[6] left the bus (it was there for N ms)"]  # fmt: skip
    # one that takes no packet: waited for until the time is over (nobody knows that a panel
    # which said nothing a dozen times says nothing the next time), told of line by line
    # eight times, then once for every twenty
    fake.files = _folder(clip=706912)
    fake.deaf = True
    _away(rig)
    fake.commands.clear()
    stop = _comes_and_goes(rig, 0.15, 0.1)
    with _waiting(rig, "remove-clip", "--wait", "10") as waiting:
        out, err = waiting.communicate(timeout=60)
    stop.set()
    fake.deaf = False
    assert waiting.returncode == 1 and fake.commands == [] and fake.saved == []
    lines = _said(out)
    assert re.fullmatch(r"\[1\] sync \(10\): the panel did not take the packet in \d+ ms", lines[4])
    assert len([line for line in lines if line.endswith("on the bus: the simulated panel")]) == 8
    told = lines.index(
        "the panel keeps leaving without an answer: from here on one line for every 20 times "
        "it comes, until the time is over (Ctrl+C ends it sooner)"
    )
    assert re.fullmatch(
        r"\[28\] no answer yet: it came 20 more times, was opened and left without an answer "
        r"\(on the bus for \d+(?: to \d+)? ms; its port took nothing that was sent\)",
        lines[told + 1],
    ), lines[told + 1]
    came = re.fullmatch(
        r"not done: the panel came (\d+) times and did not stay "
        r"\(on the bus for \d+(?: to \d+)? ms\)"
        r"; it answered nothing \(its port took nothing that was sent\); 0 of 2 steps are done "
        r"\(not: remove-clip\)",
        lines[-1],
    )
    assert came and int(came[1]) > 28, lines[-1]
    # one that takes what is sent and answers nothing: the sync is sent again while the panel
    # is there, and the line says that each one was taken ...
    fake.unanswered = {10}
    _away(rig)
    fake.commands.clear()
    stop = _comes_and_goes(rig, 0.55, 0.15)
    with _waiting(rig, "remove-clip", "--wait", "3") as waiting:
        out, err = waiting.communicate(timeout=60)
    stop.set()
    fake.unanswered = set()
    assert waiting.returncode == 1 and set(fake.commands) == {10} and fake.saved == []
    lines = _said(out)
    # (the panel's leaving shows on the bus, or as a read that fails: whichever is first)
    assert re.fullmatch(
        r"\[1\] sync \(10\): sent 2 times, each taken after \d+(?: to \d+)? ms, "
        r"(?:not answered|then no answer \(.+\))",
        lines[4],
    ), lines[4]
    # (the leaving is told when it happens, not when the next sync is due)
    left = re.search(r"left the bus \(it was there for (\d+) ms\)$", out.splitlines()[5])
    assert left and 450 <= int(left[1]) <= 650, out.splitlines()[5]
    # ... and one whose program does not read: its endpoint takes one packet, the next one
    # waits until the panel leaves, and the line says for how long
    fake.takes = 1
    _away(rig)
    fake.commands.clear()
    stop = _comes_and_goes(rig, 0.55, 0.15)
    with _waiting(rig, "remove-clip", "--wait", "3") as waiting:
        out, err = waiting.communicate(timeout=60)
    stop.set()
    fake.takes = None
    assert waiting.returncode == 1 and set(fake.commands) == {10}
    lines = _said(out)
    waited = re.fullmatch(
        r"\[1\] sync \(10\): taken after \d+ ms, not answered; the next was not taken: the "
        r"transfer failed after (\d+) ms \(.+\)",
        lines[4],
    )
    assert waited and 80 <= int(waited[1]) <= 450, lines[4]
    # one that says nothing a dozen times and then answers: the lines of its visits, kept
    # back since the eighth time, are said the moment it does, and the steps follow. (There
    # for 0.4 s and away for 0.35: the third sync of a visit meets no panel. The simulated
    # link outlives the panel's leaving, where a USB handle does not.)
    fake.unanswered = {10}
    _away(rig)
    fake.commands.clear()
    stop = _comes_and_goes(rig, 0.4, 0.35)

    def heals() -> None:
        fake.unanswered = set()
        stop.set()
        time.sleep(0.05)  # (the coming and going has ended)
        fake.unplugged = False

    healing = threading.Timer(7.6, heals)
    healing.start()
    with _waiting(rig, "remove-clip", "--wait", "60") as waiting:
        out, err = waiting.communicate(timeout=60)
    healing.join()
    assert waiting.returncode == 0, (out, err)
    assert STANDBY_CLIP not in fake.files
    lines = _said(out)
    told = lines.index(
        "the panel keeps leaving without an answer: from here on one line for every 20 times "
        "it comes, until the time is over (Ctrl+C ends it sooner)"
    )
    came = re.fullmatch(r"\[(\d+)\] on the bus: the simulated panel", lines[told + 1])
    assert came and int(came[1]) > 8, lines[told + 1]
    assert lines[told + 2] == f"[{came[1]}] open"
    assert lines[told + 3].startswith(f"[{came[1]}] sync (10): firmware turzx_00")
    assert lines[told + 4] == f"[{came[1]}] stop the clip it may be playing (111): accepted"
    assert lines[-2:] == [stays, "done"]
    fake.files = _folder(clip=706912)
    # one that stays on the bus and says nothing: the sync is sent again for as long as the
    # panel would be watched (a panel that answers late in its stay is heard), and then it
    # is said to be on the bus without an answer
    fake.unanswered = {10}
    _away(rig)
    fake.commands.clear()
    with _waiting(rig, "remove-clip", "--wait", "7", LP_ENGINE_STAY_MS="6000") as waiting:
        time.sleep(0.5)
        fake.unplugged = False
        out, err = waiting.communicate(timeout=60)
    fake.unanswered = set()
    assert waiting.returncode == 1 and set(fake.commands) == {10} and len(fake.commands) >= 15
    lines = _said(out)
    quiet = re.fullmatch(
        r"\[1\] sync \(10\): sent \d+ times, each taken after \d+(?: to \d+)? ms, no answer in "
        r"(\d+) ms",
        lines[4],
    )
    assert quiet and 5900 <= int(quiet[1]) <= 7000, lines[4]
    assert lines[5] == "[1] still on the bus, and it has not answered"
    assert re.fullmatch(
        r"not done: the panel is on the bus and does not answer; it answered nothing \(its port "
        r"took what was sent after \d+ ms\); 0 of 2 steps are done \(not: remove-clip\)",
        lines[6],
    ), lines[6:]
    assert len(lines) == 7
    # one whose program is up only a moment after it came (what it was sent meanwhile waits
    # in its endpoint): the sync sent again is answered, the answers to the others are passed
    # over, and the steps follow
    fake.wakes_s = 0.45
    _away(rig)
    fake.commands.clear()
    with _waiting(rig, "remove-clip", "--wait", "60") as waiting:
        time.sleep(0.5)
        fake.unplugged = False
        out, err = waiting.communicate(timeout=60)
    fake.wakes_s = None
    assert waiting.returncode == 0, (out, err)
    syncs = fake.commands.count(10)
    assert syncs in (2, 3) and fake.commands == [10] * syncs + [111, 42, *LOOK[1:], 112]
    lines = _said(out)
    assert re.fullmatch(
        rf"\[1\] sync \(10\): firmware turzx_00 \[[0-9a-f ]+\] \(sent {syncs} times, each taken "
        r"after \d+(?: to \d+)? ms; answered after \d+ ms\)",
        lines[4],
    ), lines[4]
    assert lines[5] == "[1] stop the clip it may be playing (111): accepted"
    assert lines[-2:] == [stays, "done"]
    # one that starts as a sound 9.2" was measured to: its port takes nothing at first (the
    # sync waits), then sends back what it gets, unread (the sync goes out again sooner),
    # and the panel answers a moment later. What came back is told once and is no answer;
    # the steps follow the sync's answer, and none of them was sent into the port's echo
    fake.files = _folder(clip=706912)
    fake.opens_s, fake.cooked_s, fake.wakes_s = 0.3, 0.45, 0.65
    _away(rig)
    fake.commands.clear()
    with _waiting(rig, "remove-clip", "--wait", "60") as waiting:
        time.sleep(0.5)
        fake.unplugged = False
        out, err = waiting.communicate(timeout=60)
    assert waiting.returncode == 0, (out, err)
    syncs, back = fake.commands.count(10), len(fake.unread)
    assert back in (1, 2) and set(fake.unread) == {10} and back < syncs <= back + 2
    assert fake.commands == [10] * syncs + [111, 42, *LOOK[1:], 112]
    assert STANDBY_CLIP not in fake.files
    lines = _said(out)
    assert re.fullmatch(
        r"\[1\] sync \(10\): not read: the panel's port sent it back \(1[12] pieces, \d+ bytes, "
        r'beginning 0a c8 [0-9a-f ]+; as text "[^"]+"\)',
        lines[4],
    ), lines[4]
    answered = re.fullmatch(
        rf"\[1\] sync \(10\): firmware turzx_00 \[[0-9a-f ]+\] \(sent {syncs} times, each taken "
        rf"after \d+ to (\d+) ms, {back} of them sent back unread; answered after (\d+) ms\)",
        lines[5],
    )
    assert answered and 250 <= int(answered[1]) <= 400, lines[5]
    assert 600 <= int(answered[2]) <= 1000, lines[5]
    assert lines[6] == "[1] stop the clip it may be playing (111): accepted"
    assert lines[-2:] == [stays, "done"]
    # ... and one that left as its clip went and comes back the same way: the step that is
    # still open follows the sync's answer the second time too
    fake.files = _folder(clip=706912)
    fake.unread.clear()
    fake.leaves_once = {42}
    _away(rig)
    fake.commands.clear()
    with _waiting(rig, "remove-clip", "--wait", "60") as waiting:
        time.sleep(0.5)
        fake.unplugged = False
        out, err = waiting.communicate(timeout=60)
    assert waiting.returncode == 0, (out, err)
    assert set(fake.unread) == {10} and STANDBY_CLIP not in fake.files
    assert [cmd for cmd in fake.commands if cmd != 10] == [111, 42, 111, 42, *LOOK[1:], 112]
    fake.opens_s = fake.cooked_s = fake.wakes_s = None
    fake.unread.clear()
    # one whose port only ever sends back what it gets and that never answers (a program
    # that opens its port and is gone before it reads): no answer, so its comings are told
    # of line by line eight times and then once for every twenty, with what its port did,
    # and no step is sent
    fake.files = _folder(clip=706912)
    fake.opens_s, fake.cooked_s = 0.05, 1e9
    _away(rig)
    fake.commands.clear()
    stop = _comes_and_goes(rig, 0.25, 0.1)
    with _waiting(rig, "remove-clip", "--wait", "12") as waiting:
        out, err = waiting.communicate(timeout=60)
    stop.set()
    fake.opens_s = fake.cooked_s = None
    assert waiting.returncode == 1 and set(fake.commands) == {10}, (out, err)
    assert fake.unread == fake.commands and STANDBY_CLIP in fake.files
    fake.unread.clear()
    lines = _said(out)
    echoed = r"\[1\] sync \(10\): not read: the panel's port sent it back \(1[12] pieces"
    assert re.match(echoed, lines[4]), lines[4]
    assert re.fullmatch(
        r"\[1\] sync \(10\): sent (\d+) times, each taken after \d+ to \d+ ms, \1 of them sent "
        r"back unread, (?:not answered|then no answer \(.+\))",
        lines[5],
    ), lines[5]
    assert len([line for line in lines if line.endswith("on the bus: the simulated panel")]) == 8
    told = lines.index(
        "the panel keeps leaving without an answer: from here on one line for every 20 times "
        "it comes, until the time is over (Ctrl+C ends it sooner)"
    )
    assert re.fullmatch(
        r"\[28\] no answer yet: it came 20 more times, was opened and left without an answer "
        r"\(on the bus for \d+ to \d+ ms; its port took what was sent in 20 of them, first after "
        r"\d+ to \d+ ms, and sent it back unread in 20\)",
        lines[told + 1],
    ), lines[told + 1]
    came = re.fullmatch(
        r"not done: the panel came (\d+) times and did not stay \(on the bus for \d+ to \d+ ms\)"
        r"; it answered nothing \(its port took what was sent in (\d+) of the (\d+) times it was "
        r"opened, first after \d+ to \d+ ms, and sent it back unread in (\d+)\); 0 of 2 steps "
        r"are done \(not: remove-clip\)",
        lines[-1],
    )
    assert came and int(came[1]) > 28 and came[2] == came[4], lines[-1]
    assert int(came[1]) - 1 <= int(came[3]) <= int(came[1]), lines[-1]
    # one the system never has ready to be opened while it is there: waited for until the
    # time is over (a system that sets the panel up anew may need many of its comings), told
    # of line by line eight times, then once for every twenty
    _away(rig)
    fake.commands.clear()
    stop = _comes_and_goes(rig, 0.15, 0.1)
    with _waiting(rig, "remove-clip", "--wait", "12", LP_ENGINE_LINK="tcp:127.0.0.1:9") as waiting:
        out, err = waiting.communicate(timeout=60)
    stop.set()
    assert waiting.returncode == 1 and fake.commands == []
    lines = _said(out)
    assert lines[3].startswith("[1] left the bus before it could be opened (")
    assert len([line for line in lines if line.endswith("on the bus: the simulated panel")]) == 8
    assert lines[18] == (
        "the panel keeps leaving before the system has it ready to be opened: from here on "
        "one line for every 20 times it comes"
    )
    assert re.fullmatch(
        r"\[28\] not opened yet: it came 20 more times and left before it could be opened "
        r"\(cannot reach 127\.0\.0\.1:9: .+\)",
        lines[19],
    ), lines[19]
    came = re.fullmatch(
        r"not done: the panel came (\d+) times and did not stay \(on the bus for \d+ to \d+ ms\)"
        r"; it answered nothing; 0 of 2 steps are done \(not: remove-clip\); it could not be "
        r"opened once \(cannot reach 127\.0\.0\.1:9: .+\): the system did not have it ready in "
        r"time",
        lines[-1],
    )
    assert came and int(came[1]) > 28, lines[-1]
    # one that does not come: said so, in time; the other USB devices' coming and going is
    # told meanwhile (a panel that comes back as something else shows there)
    _away(rig)
    others = rig.home / "others"
    others.write_text("1cbe:00ff|ports 1.2|\n046d:c52b|ports 3|USB Receiver\n", encoding="utf-8")
    with _waiting(rig, "--wait", "2", LP_ENGINE_OTHERS=str(others)) as waiting:
        time.sleep(0.7)
        # (put in place whole: the program looks at the bus every few milliseconds)
        later = rig.home / "others.next"
        later.write_text("046d:c52b|ports 3|USB Receiver\n"
                         "1f3a:efe8|ports 1.2|USB Device(VID_1f3a_PID_efe8)\n",
                         encoding="utf-8")  # fmt: skip
        later.replace(others)
        out, err = waiting.communicate(timeout=60)
    assert waiting.returncode == 1 and fake.commands == []
    lines = [re.sub(r"^USB \+\d+\.\d s: ", "USB: ", line) for line in out.splitlines()]
    assert lines[1:] == [
        "waiting up to 2 s for the panel: plug it in, or let it come back",
        "USB: 1cbe:00ff (ports 1.2) is on the bus",
        "USB: 1cbe:00ff (ports 1.2) left",
        'USB: 1f3a:efe8 "USB Device(VID_1f3a_PID_efe8)" (ports 1.2) came',
        "not done: the panel was not on the bus in 2 s",
    ]
    # a panel that starts, plays its clip and restarts at the clip's end (what the 9.2" of
    # issue 52 may be doing: it is on the USB for about as long as its clip is). A look
    # leaves it as it is, and tells how long it stays each time ...
    fake.files = _folder(clip=706912)
    fake.leaves_once = set()
    # (watched for longer than the clip is, as a panel is: 20 s and more)
    fake.clip_s, fake.restart_away_s = 0.6, 0.2
    fake.commands.clear()
    with _waiting(rig, "--wait", "30", LP_ENGINE_STAY_MS="1500") as waiting:
        time.sleep(0.5)
        fake.unplugged = False
        out, err = waiting.communicate(timeout=60)
    assert waiting.returncode == 1, (out, err)
    assert fake.commands == LOOK and STANDBY_CLIP in fake.files
    came = re.fullmatch(
        r"not done: the panel came 6 times and did not stay \(on the bus for (\d+) to (\d+) ms\)",
        _said(out)[-1],
    )
    assert came and 100 <= int(came[1]) <= int(came[2]) <= 1200, _said(out)[-1]
    # ... and remove-clip stops the clip before anything else: the panel stays, and its file
    # comes off at the first asking (the simulated panel does not let go of a file it plays)
    _away(rig)
    fake.clip_s = 1.0
    fake.commands.clear()
    with _waiting(rig, "remove-clip", "--wait", "60", LP_ENGINE_STAY_MS="1500") as waiting:
        time.sleep(0.5)
        assert waiting.poll() is None and fake.commands == []
        fake.unplugged = False
        out, err = waiting.communicate(timeout=60)
    assert waiting.returncode == 0, (out, err)
    assert fake.commands == [10, 111, 42, *LOOK[1:], 112] and STANDBY_CLIP not in fake.files
    lines = _said(out)
    assert not [line for line in lines if line.startswith("[2]")]
    assert lines[-2:] == [stays.replace("answering 0 s", "answering 2 s"), "done"]
    fake.clip_s, fake.restart_away_s = None, 0.4
    _away(rig)
    # two panels of the family on one PC (a 12.3" beside the 9.2"): a step waits for the 9.2"
    # and goes to it alone; the other is told, and nothing is sent to it
    fake.files = _folder(clip=5000)
    fake.leaves_once = set()
    fake.commands.clear()
    others.write_text("1cbe:0123|ports 1.2|\n", encoding="utf-8")
    with _waiting(rig, "remove-clip", "--wait", "60", LP_ENGINE_OTHERS=str(others)) as waiting:
        time.sleep(0.5)
        assert waiting.poll() is None and fake.commands == []
        fake.unplugged = False
        out, err = waiting.communicate(timeout=60)
    assert waiting.returncode == 0, (out, err)
    assert fake.commands == [10, 111, 42, *LOOK[1:], 112] and STANDBY_CLIP not in fake.files
    lines = [re.sub(r"^USB \+\d+\.\d s: ", "USB: ", line) for line in _said(out)]
    assert lines[1:4] == [
        "waiting up to 60 s for the panel: plug it in, or let it come back",
        'USB: 1cbe:0123 Turing 12.3" (ports 1.2) is on the bus: another panel, nothing is sent '
        "to it",
        "[1] on the bus: the simulated panel",
    ]
    assert lines[-2:] == [stays, "done"]
    # ... and where the 9.2" does not come, the other panel is left alone all the same
    fake.commands.clear()
    with _waiting(rig, "remove-clip", "--wait", "1", LP_ENGINE_MODEL="turing-12.3-usb") as waiting:
        out, err = waiting.communicate(timeout=60)
    assert waiting.returncode == 1 and fake.commands == []
    lines = [re.sub(r"^USB \+\d+\.\d s: ", "USB: ", line) for line in out.splitlines()]
    assert lines[1:] == [
        "waiting up to 1 s for the panel: plug it in, or let it come back",
        'USB: 1cbe:0123 Turing 12.3" (simulated) is on the bus: another panel, nothing is sent '
        "to it",
        'not done: the panel was not on the bus in 1 s (a Turing 12.3" was: another panel, '
        "nothing was sent to it)",
    ]


VIDEO = (
    'theme = "lumen"\n[device]\ndriver = "turzx"\nmodel = "turing-9.2-usb"\n'
    'brightness = 70\n[video]\nmode = "on"\nfps = 25\ndevice_fps = 30\n'
    'local_clip = "usr/data/clip.h264"\n'
)


@draws
def test_it_shows_video_on_a_turzx_panel_through_the_engine(rig: Rig) -> None:
    """The video's start as devices/turzx_video.py's VideoSession sends it, pictures of the
    frames, and its stop, the last frame left on the panel as a PNG."""
    rig.config(VIDEO)
    done = rig.run("run", "--demo", "--frames", "30")
    fake = rig.fake
    assert done.returncode == 0, done.stderr
    assert rig.sock.errors == []
    assert 'showing on Turing 9.2" (firmware turzx_00), video 25 fps' in done.stderr
    # (the 9.2" shows every stream as full range: its video is made so)
    assert "video: encoding with the engine, profile high, full range, 2.0M" in done.stderr
    # the start, command by command, the brightness the loop sets, pictures, then the stop
    assert fake.commands[:9] == [10, 110, 111, 112, 14, 102, 15, 17, 14], done.stderr
    assert fake.clip_names == ["usr/data/clip.h264"]
    assert fake.brightness == [71] * 2  # (70 % on the panel's scale of 0 to 102)
    assert fake.fps_log == [30, 30]  # (the player's rate, and the power-on rate given back)
    # (pictures of H.264, Annex B: each begins with a start code)
    assert fake.commands.count(121) >= 1 and fake.blocks[0][:4] == b"\x00\x00\x00\x01"
    assert fake.commands[-3:] == [123, 15, 102]
    layer, last = fake.frames
    assert layer.size == (480, 1920) and layer.getextrema()[3] == (0, 0)
    # (the last frame: the theme's, as the panel lies, nothing see-through)
    assert last.getextrema()[3] == (255, 255) and len(last.convert("RGB").getcolors(1 << 24)) > 500
    assert "video: the engine sent" in done.stderr and "blocks" in done.stderr


@draws
def test_a_turzx_panel_is_left_black_and_unlit_as_libre_panel_quits_with_dark_on_quit(
    rig: Rig,
) -> None:
    """`[device] dark_on_quit` (app.py's go_dark): a black picture, then the light off; the
    picture left on the panel is the black one. A TURZX USB panel has no command of its own
    that turns its screen off (nor had it in the Python app)."""
    rig.config(VIDEO.replace("brightness = 70\n", "brightness = 70\ndark_on_quit = true\n"))
    done = rig.run("run", "--demo", "--frames", "30")
    fake = rig.fake
    assert done.returncode == 0, done.stderr
    assert fake.brightness == [71, 71, 0], done.stderr
    assert fake.commands[-3:] == [123, 15, 102]
    left = fake.frames[-1].convert("RGB")
    assert left.size == (480, 1920) and left.getextrema() == ((0, 0), (0, 0), (0, 0))
    assert "the panel went dark: Libre Panel quits" in done.stderr


class _SerialPanel:
    """A Turing 3.5" on a pseudo-terminal: the port's name, and every byte the program sends
    it, read as it comes. It says nothing, as a Turing 3.5" says nothing to HELLO."""

    def __init__(self) -> None:
        import pty

        self._panel, held = pty.openpty()
        self.port = os.ttyname(held)
        # (the port held open here too: between two runs the panel's end is read on, without
        # the error a pseudo-terminal that nobody has open gives)
        self._held = held
        self._got = bytearray()
        self._lock = threading.Lock()
        self._reading = True
        self._reader = threading.Thread(target=self._read, daemon=True)
        self._reader.start()

    def _read(self) -> None:
        import select

        while self._reading:
            if select.select([self._panel], [], [], 0.05)[0]:
                data = os.read(self._panel, 65536)
                with self._lock:
                    self._got += data

    def taken(self) -> bytes:
        """What it got since it was last asked, once no more comes."""
        size = -1
        while True:
            time.sleep(0.3)
            with self._lock:
                if size == len(self._got):
                    got, self._got = bytes(self._got), bytearray()
                    return got
                size = len(self._got)

    def close(self) -> None:
        self._reading = False
        self._reader.join(1)
        os.close(self._panel)
        os.close(self._held)


def _rev_a(command: int, x: int = 0) -> bytes:
    """A Turing rev. A command (turing_rev_a.py's header): its box all 0 but ``x``."""
    return bytes([x >> 2, (x & 3) << 6, 0, 0, 0, command])


@draws
@pytest.mark.skipif(os.name == "nt", reason="a pseudo-terminal stands in for the serial port")
def test_a_turing_3_5_turns_its_screen_off_as_libre_panel_quits_and_on_at_the_next_start(
    tmp_path: Path,
) -> None:
    """`[device] dark_on_quit` on a Turing 3.5" (issue 83 on GitHub, as 0.6.7 had it): its
    light to 0, then its screen off with the panel's own command, and no black picture (on a
    serial port a whole one takes half a minute); the next start turns its screen on before
    anything else is shown. Without dark_on_quit the panel is left as it is."""
    hello, screen_on, screen_off = bytes([69] * 6), _rev_a(109), _rev_a(108)
    light_off = _rev_a(110, 255)  # (0 %: 255, the darkest on the panel's scale)
    bus = tmp_path / "bus"
    bus.write_text("", encoding="utf-8")  # (nothing else on the bus)
    panel = _SerialPanel()
    try:
        device = f'[device]\nmodel = "turing-3.5"\nport = "{panel.port}"\n'
        (tmp_path / "config.toml").write_text(device + "dark_on_quit = true\n", encoding="utf-8")
        done = _run(tmp_path, "run", "--demo", "--frames", "2", LP_TEST_BUS=str(bus))
        sent = panel.taken()
        assert done.returncode == 0, done.stderr
        assert sent[:12] == hello + screen_on and len(sent) > 100_000, done.stderr
        assert sent.endswith(light_off + screen_off), sent[-24:]
        assert "the panel went dark, its screen off: Libre Panel quits" in done.stderr
        (tmp_path / "config.toml").write_text(device, encoding="utf-8")
        done = _run(tmp_path, "run", "--demo", "--frames", "2", LP_TEST_BUS=str(bus))
        sent = panel.taken()
        assert done.returncode == 0, done.stderr
        assert sent[:12] == hello + screen_on, done.stderr
        assert not sent.endswith(screen_off) and "went dark" not in done.stderr
    finally:
        panel.close()


@draws
def test_frames_go_to_the_engine_as_their_layers_and_it_composes_them_as_the_app_would(
    rig: Rig,
) -> None:
    """With an engine that composes scenes, the frames go as their pieces (render/scene.py,
    devices/engine.py's SceneSender), each piece's layers once while it stays; every frame the
    engine composed is the frame composed of them here, pixel for pixel (LP_SCENE_CHECK), but
    for the lit rings and bars it makes, as 0.8's engine made them: within two levels in a few
    pixels. With `[video] engine_layers = false` the frames go as pixels."""
    rig.config(VIDEO)
    done = rig.run("run", "--demo", "--frames", "150", LP_SCENE_CHECK="1")
    assert done.returncode == 0, done.stderr
    assert rig.sock.errors == []
    # (how many are the same to the pixel depends on the demo's readings, which follow the
    # clock: at some a ring the engine makes is a level off in a pixel for as long as its
    # reading stays; every frame is checked, and each is the same or within that)
    summed = re.search(r"scene check: (\d+) of (\d+) frames the same as composed", done.stderr)
    assert summed is not None and int(summed[2]) >= 100, done.stderr
    close = 0
    for line in done.stderr.splitlines():
        if "scene check:" not in line or "frames the same as composed here" in line:
            continue
        apart = re.search(r"differs in (\d+) pixels by up to (\d+),", line)
        assert apart is not None and int(apart[1]) <= 16 and int(apart[2]) <= 2, done.stderr
        close += 1
    assert int(summed[1]) + close == int(summed[2]), done.stderr
    went = re.search(r"video: (\d+) layers went to the engine, ([\d.]+) MB", done.stderr)
    assert went is not None, done.stderr
    # (fewer layers than frames times pieces: those that stay go once; the moving light,
    # render/shine.py, goes at each of its steps, a graph's beat and a ring's head where their
    # end moves on: ~2400 without it, ~3200 with it)
    assert 0 < int(went[1]) < 150 * 25
    assert rig.fake.commands[-1] == 102  # (the last frame left on the panel, as with pixels)
    rig.config(VIDEO + "engine_layers = false\n")
    done = rig.run("run", "--demo", "--frames", "30", LP_SCENE_CHECK="1")
    assert done.returncode == 0, done.stderr
    assert "scene check" not in done.stderr and "layers went" not in done.stderr


def _layered_as_composed(said: str) -> int:
    """How many frames went as their layers (LP_SCENE_CHECK's sum), each the frame composed
    here of the same pieces: to the pixel, or within two levels in a few pixels where the
    engine lights a ring itself."""
    summed = re.search(r"scene check: (\d+) of (\d+) frames the same as composed", said)
    assert summed is not None, said
    close = 0
    for line in said.splitlines():
        if "scene check:" not in line or "frames the same as composed here" in line:
            continue
        apart = re.search(r"differs in (\d+) pixels by up to (\d+),", line)
        assert apart is not None and int(apart[1]) <= 16 and int(apart[2]) <= 2, line
        close += 1
    assert int(summed[1]) + close == int(summed[2]), said
    return int(summed[2])


@draws
def test_a_message_in_the_card_goes_to_the_engine_as_one_more_piece(rig: Rig) -> None:
    """A message in the built-in card goes to the engine as one more piece over the frame's,
    its picture laid through its alpha as the app lays it (render/overlays.py's _over): the
    frames it shows over go as their layers too, each the frame composed here of the same
    pieces (LP_SCENE_CHECK), and the last frame left on the panel has the card on it."""
    script = rig.home / "script.json"
    script.write_text(json.dumps([[0.2, "notify", "Hello panel", "", 0, 60]]), encoding="utf-8")
    rig.config(VIDEO)
    done = rig.run("run", "--demo", "--frames", "150", LP_SCENE_CHECK="1",
                   LP_HOST_SCRIPT=str(script))  # fmt: skip
    assert done.returncode == 0, done.stderr
    assert rig.sock.errors == []
    # (all of them, the message on show in all but the first few)
    assert _layered_as_composed(done.stderr) >= 140, done.stderr
    # on a theme of one colour alone, the card is what differs from it
    folder = rig.home / "themes" / "red"
    folder.mkdir(parents=True)
    theme = {"format": "libre-panel-theme/1", "name": "Red",
             "display": {"model": "turing-9.2-usb", "width": 1920, "height": 480},
             "background": {"color": "#DC1E1E", "image": None}, "widgets": []}  # fmt: skip
    (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    rig.config(VIDEO.replace('theme = "lumen"', 'theme = "red"'))
    rig.fake.frames.clear()
    done = rig.run("run", "--demo", "--frames", "40", LP_SCENE_CHECK="1",
                   LP_HOST_SCRIPT=str(script))  # fmt: skip
    assert done.returncode == 0, done.stderr
    assert _layered_as_composed(done.stderr) >= 30, done.stderr
    data, ground = rig.fake.frames[-1].convert("RGB").tobytes(), bytes((220, 30, 30))
    other = sum(1 for at in range(0, len(data), 3) if data[at : at + 3] != ground)
    assert 2000 < other < 1920 * 480 // 4, other


@draws
@pytest.mark.parametrize(("theme", "turned"), [
    ("terra", False), ("arena", False), ("encore", False), ("lumen-v2", False),
    ("almanac", False), ("nimbus", False), ("lumen", True), ("lumen-vertical", False),
])  # fmt: skip
def test_the_engine_composes_each_theme_as_the_app_would(
    rig: Rig, theme: str, turned: bool
) -> None:
    """Every frame the engine composed of a theme's layers is the frame composed of them here
    (LP_SCENE_CHECK): Terra's turning globe the engine makes, Arena's rings, Encore's bars and
    its cover, Lumen v2's fans and graphs it keeps and grows, Almanac's month, Nimbus's moon;
    to the pixel, or within two levels in a few pixels where the engine lights a ring or a bar
    itself. Upside down (Lumen) the frame of layers is turned too."""
    config = VIDEO.replace('theme = "lumen"', f'theme = "{theme}"')
    rig.config(config.replace("brightness = 70\n", "brightness = 70\nrotate = 180\n") if turned
               else config)  # fmt: skip
    done = rig.run("run", "--demo", "--frames", "60", LP_SCENE_CHECK="1")
    assert done.returncode == 0, done.stderr
    assert rig.sock.errors == []
    assert "scene check: not composed here" not in done.stderr, done.stderr
    assert "the engine gave no frame" not in done.stderr, done.stderr
    summed = re.search(r"scene check: (\d+) of (\d+) frames the same as composed", done.stderr)
    assert summed is not None and int(summed[2]) >= 40, done.stderr
    close = 0
    for line in done.stderr.splitlines():
        if "scene check:" not in line or "frames the same as composed here" in line:
            continue
        apart = re.search(r"differs in (\d+) pixels by up to (\d+),", line)
        assert apart is not None and int(apart[1]) <= 16 and int(apart[2]) <= 2, line
        close += 1
    assert int(summed[1]) + close == int(summed[2]), done.stderr


@draws
def test_auto_finds_the_panel_and_its_video_mode_with_no_model_named(rig: Rig) -> None:
    """`model = "auto"` (none named) and the video mode "auto" with the clip's name: the
    panel on the bus is looked up (the tests' bus, LP_TEST_BUS: the 9.2" the simulated one
    is), proven, and it streams; without the clip's name it shows single pictures, and the
    log says what the video mode lacks once."""
    bus = rig.home / "bus"
    bus.write_text("turing-9.2-usb\n", encoding="utf-8")
    rig.config('theme = "lumen"\n[device]\ndriver = "turzx"\n'
               '[video]\nfps = 25\nlocal_clip = "usr/data/clip.h264"\n')  # fmt: skip
    done = rig.run("run", "--demo", "--frames", "30", LP_TEST_BUS=str(bus))
    assert done.returncode == 0, done.stderr
    assert 110 in rig.fake.commands and rig.fake.commands.count(121) >= 10, done.stderr
    rig.fake.commands.clear()
    rig.config('theme = "lumen"\n[device]\ndriver = "turzx"\n[video]\nfps = 25\n')
    done = rig.run("run", "--demo", "--frames", "10", LP_TEST_BUS=str(bus))
    assert done.returncode == 0, done.stderr
    assert 110 not in rig.fake.commands and 121 not in rig.fake.commands, done.stderr
    assert done.stderr.count("local_clip is not set") == 1, done.stderr


class _Api:
    """A running app's API: ``api(method, path, body)`` asks it (the status line and the JSON);
    ``url`` and ``token`` are where it is, for a browser."""

    def __init__(self, port: int, token: str) -> None:
        self.port, self.token, self.url = port, token, f"http://127.0.0.1:{port}/"

    def __call__(self, method: str, path: str, body: Any = None) -> tuple[str, Any]:
        text = "" if body is None else json.dumps(body)
        request = (f"{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{self.port}\r\n"
                   f"X-Libre-Panel: {self.token}\r\nContent-Type: application/json\r\n"
                   f"Content-Length: {len(text.encode())}\r\n\r\n{text}")  # fmt: skip
        status, _, answer = _asked(self.port, request.encode(), wait=60)
        return status, json.loads(answer or b"null")


@contextlib.contextmanager
def _background(rig: Rig, **more: str) -> Iterator[tuple[_Api, list[str]]]:
    """`libre-panel start` on the rig's settings (``more``: its environment besides): its app's
    API and what it says on its standard error, as it comes."""
    env = {**os.environ, **more, "LIBRE_PANEL_HOME": str(rig.home), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), **rig.env()}  # fmt: skip
    with subprocess.Popen([str(_program()), "start", "--port", "0", "--no-browser"], env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        assert program.stdout is not None and program.stderr is not None
        said: list[str] = []
        reading = threading.Thread(target=lambda: said.extend(program.stderr), daemon=True)
        reading.start()
        address = program.stdout.readline().split(" running at ")[1].split()[0]
        port, token = int(address.split(":")[2].split("/")[0]), address.split("#token=")[1]
        try:
            yield _Api(port, token), said
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            program.wait(timeout=30)
            reading.join(10)


def _until(done: Any, seconds: float = 60.0) -> Any:
    """``done()`` once it is true, waited for up to ``seconds``; its last answer otherwise."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if answer := done():
            return answer
        time.sleep(0.2)
    return done()


@draws
def test_a_panel_report_names_the_panel_the_app_shows_on(rig: Rig) -> None:
    """Report a panel (Settings → About): a panel whose port the app has open is found by no
    search of the bus (a JONSBO DS916 on its COM port), so the report said "Panel found: none"
    while the app showed on it. It names the one the app shows on: here the simulated 9.2",
    which is on no bus the search sees."""
    rig.config(VIDEO)
    with _background(rig) as (api, said):

        def found() -> str:
            status, told = api("GET", "/api/report")
            assert status == "HTTP/1.0 200 OK", told
            return told["text"] if 'Panel found: Turing 9.2"' in told["text"] else ""

        text = _until(found)
        assert text, (api("GET", "/api/report")[1], said)
        status, told = api("GET", "/api/report")
        assert told["product"] == 'Turing 9.2"' and "product=Turing" in told["form"]


@draws
def test_the_colour_check_shows_the_range_s_a_and_b_on_a_panel_showing_video(rig: Rig) -> None:
    """Settings → Panel → Check the colours on a panel that shows video (the simulated 9.2", its
    video made by the engine): no A/B of the card's conversion, the processor converts either
    way; *Is black too light on the panel? Compare* shows the test picture with limited range
    (A) and full range (B) in turn, the engine's video in each, one picture at a time; the
    answer goes into the panel's video_range, and Stop ends the picture."""
    rig.config(VIDEO)
    with _background(rig) as (api, said):
        check = "/api/colour-check?panel=1"
        state = _until(lambda: (told := api("GET", check)[1])["video"] and told)
        assert state, said
        assert (state["app"], state["in_use"]) == (True, {"encoder": "native", "running": True})
        status, told = api("POST", "/api/colour-check", {"action": "show", "panel": 1})
        refused = {"error": 'expected {"action": "range" or "stop"}'}
        assert (status, told) == ("HTTP/1.0 400 Bad Request", refused)
        status, told = api("POST", "/api/colour-check", {"action": "range", "panel": 1})
        assert status == "HTTP/1.0 200 OK", told
        show = told["show"]
        assert (show["running"], show["panel"], show["letter"], show["value"]) == (
            True, 1, "A", "limited")  # fmt: skip
        assert _until(lambda: api("GET", check)[1]["show"]["letter"] == "B", 10)
        assert api("GET", check)[1]["show"]["value"] == "full"
        status, told = api("POST", "/api/colour-check", {"action": "range", "panel": 1})
        assert (status, told) == ("HTTP/1.0 409 Conflict",
                                  {"error": "a panel shows the test picture already"})  # fmt: skip
        # (the engine's video in each range, while the picture is on the panel)
        assert _until(lambda: any("limited range" in line for line in said), 20), said
        # *B looks right*
        status, _ = api("POST", "/api/settings", {"set": {"device.video_range": "full"}})
        assert status == "HTTP/1.0 200 OK"
        api("POST", "/api/colour-check", {"action": "stop", "panel": 1})
        show = _until(lambda: (s := api("GET", check)[1]["show"])["ended"] and s, 10)
        assert (show["running"], show["panel"], show["ended"]) == (False, None, "stopped"), show
    assert 'video_range = "full"' in (rig.home / "config.toml").read_text(encoding="utf-8")
    assert "panicked" not in "".join(said)


@draws
def test_the_colour_check_s_range_on_a_panel_beside_the_first_is_that_panel_s(rig: Rig) -> None:
    """The range's A/B on the second panel (the simulated 9.2" in [[panels]], the first a
    virtual one without video): the test picture goes to that panel only, and the answer is
    written as the page writes it, video_range in that panel's own table; [device] keeps
    "auto", and the panel's video is made again in the range chosen."""
    rig.config('theme = "slate"\n[device]\ndriver = "virtual"\noutput = ""\n'
               '[video]\nfps = 25\ndevice_fps = 30\n'
               '[[panels]]\ntheme = "lumen"\ndriver = "turzx"\nmodel = "turing-9.2-usb"\n'
               'video = { mode = "on", local_clip = "usr/data/clip.h264" }\n')  # fmt: skip
    with _background(rig) as (api, said):
        check = "/api/colour-check?panel=2"
        state = _until(lambda: (told := api("GET", check)[1])["video"] and told)
        assert state, said
        assert (state["panel"], state["in_use"]["running"]) == (2, True)
        first = api("GET", "/api/colour-check?panel=1")[1]
        assert (first["panel"], first["video"]) == (1, False)
        status, told = api("POST", "/api/colour-check", {"action": "range", "panel": 2})
        assert status == "HTTP/1.0 200 OK", told
        show = told["show"]
        assert (show["panel"], show["of"], show["letter"], show["value"]) == (
            2, 2, "A", "limited")  # fmt: skip
        assert _until(lambda: api("GET", check)[1]["show"]["letter"] == "B", 10)
        assert _until(lambda: any("panel 2: video: encoding with the engine, profile high, "
                                  "limited range" in line for line in said), 20), said  # fmt: skip
        # *A looks right*: the page's change, its [[panels]] table with the panel's answer
        panels = api("GET", "/api/settings")[1]["config"]["panels"]
        panels[0]["video_range"] = "limited"
        status, _ = api("POST", "/api/settings", {"set": {"panels": panels}})
        assert status == "HTTP/1.0 200 OK"
        api("POST", "/api/colour-check", {"action": "stop", "panel": 2})
        show = _until(lambda: (s := api("GET", check)[1]["show"])["ended"] and s, 10)
        assert (show["running"], show["ended"]) == (False, "stopped"), show
        state = _until(lambda: (told := api("GET", check)[1])["video"]
                       and told["range"] == "limited" and told, 30)  # fmt: skip
        assert state and state["full"] is False, state
        assert api("GET", "/api/colour-check?panel=1")[1]["range"] == "auto"
    written = (rig.home / "config.toml").read_text(encoding="utf-8")
    device, panel = written.split("[[panels]]")
    assert "video_range" not in device and 'video_range = "limited"' in panel, written
    assert "panicked" not in "".join(said)


@draws
def test_the_bit_rate_auto_goes_on_where_the_last_run_got_to_and_follows_the_panel(
    rig: Rig,
) -> None:
    """video-state.json's rate is where "auto" begins; a panel that takes its blocks slowly
    gets a step less, into the running stream, and that is kept for the next run."""
    state = rig.home / "video-state.json"
    state.write_text(json.dumps({"rates": {"turing-9.2-usb 146 1920x480": 8.0,
                                           "other 1 2x2": 3.0}, "cards": {"kept": True}}),
                     encoding="utf-8")  # fmt: skip
    rig.config(VIDEO)
    rig.fake.block_delay = 0.05  # (each block longer than a frame at 50 a second)
    done = rig.run("run", "--demo", "--frames", "260")
    assert done.returncode == 0, done.stderr
    assert rig.sock.errors == []
    assert "full range, 8.0M" in done.stderr
    assert "video: bit rate 8.0M -> 6.0M (the panel takes less than it is sent)" in done.stderr
    kept = json.loads(state.read_text(encoding="utf-8"))
    assert kept["rates"]["turing-9.2-usb 146 1920x480"] < 8.0
    assert kept["rates"]["other 1 2x2"] == 3.0 and kept["cards"] == {"kept": True}
    assert rig.fake.commands.count(110) == 1  # (no new start for it: the same stream)


@draws
def test_single_pictures_go_as_pngs_where_no_video_is_shown(rig: Rig) -> None:
    rig.config(VIDEO.replace('mode = "on"', 'mode = "off"'))
    done = rig.run("run", "--demo", "--frames", "3")
    assert done.returncode == 0, done.stderr
    assert rig.sock.errors == []
    assert "single pictures through the engine" in done.stderr
    assert rig.fake.commands == [10, 14, 102, 102, 102], done.stderr
    for frame in rig.fake.frames:
        assert frame.size == (480, 1920) and frame.getextrema()[3] == (255, 255)
        assert len(frame.convert("RGB").getcolors(1 << 24)) > 500


@draws
def test_the_night_from_sunset_to_sunrise_begins_at_the_weathers_place_s_sunset(rig: Rig) -> None:
    """night_from = "sunset", night_to = "sunrise": the panel dims at the sunset of the
    weather's place that day (Oslo in late November: about 14:15 UTC), not at 19:00; without a
    place at 19:00, as the guide says."""
    night = (
        '[device]\nnight = true\nnight_from = "sunset"\nnight_to = "sunrise"\n'
        "night_brightness = 20\n"
    )
    oslo = "[weather]\nlatitude = 59.91\nlongitude = 10.75\n"
    config = VIDEO.replace('mode = "on"', 'mode = "off"').replace("[device]\n", night, 1)
    day, dimmed = 71, 20  # (70 % and 20 % on the panel's scale of 0 to 102)
    # 2026-11-23 at 16:00 and at 12:00 UTC, the computer's clock on UTC
    for at, place, wanted in [
        ("1795449600", oslo, dimmed),
        ("1795435200", oslo, day),
        ("1795449600", "", day),
        ("1795464000", "", dimmed),  # (20:00)
    ]:
        rig.config(config + place)
        rig.fake.brightness.clear()
        done = rig.run("run", "--demo", "--frames", "3", LP_NOW=at, TZ="UTC")
        assert done.returncode == 0, done.stderr
        assert rig.fake.brightness and set(rig.fake.brightness) == {wanted}, (at, place)


@draws
def test_a_change_of_the_brightness_alone_reaches_the_panel_without_opening_it_again(
    rig: Rig,
) -> None:
    """The brightness changed in config.toml while the app runs (Settings' slider, a shortcut)
    goes to the open panel as the loop sets it at night: the panel is not let go and opened
    again (issue #81: a MAJESTY 9.16" opened again for it stayed dark). Another change of
    `[device]`, the rotation here, opens it again as before."""
    config = VIDEO.replace('mode = "on"', 'mode = "off"')
    rig.config(config)
    env = {**os.environ, "LIBRE_PANEL_HOME": str(rig.home), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), **rig.env()}  # fmt: skip
    fake, said = rig.fake, rig.home / "said.txt"
    with said.open("w", encoding="utf-8") as out:
        program = subprocess.Popen([str(_program()), "run", "--demo"], env=env, stderr=out)
        try:

            def wait_for(what: Any, seconds: float = 30) -> None:
                end = time.monotonic() + seconds
                while not what() and time.monotonic() < end and program.poll() is None:
                    time.sleep(0.02)
                assert what(), (fake.commands, said.read_text(encoding="utf-8"))

            wait_for(lambda: fake.commands.count(102) >= 2, 60)
            assert fake.brightness == [71]  # (70 % on the panel's scale of 0 to 102)
            rig.config(config.replace("brightness = 70\n", "brightness = 30\n"))
            wait_for(lambda: 30 in fake.brightness)
            shown = fake.commands.count(102)
            wait_for(lambda: fake.commands.count(102) >= shown + 2)
            assert fake.commands.count(10) == 1  # (opened once, never let go)
            rig.config(config.replace("brightness = 70\n", "brightness = 30\nrotate = 180\n"))
            wait_for(lambda: fake.commands.count(10) == 2)
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            program.wait(30)
    text = said.read_text(encoding="utf-8")
    assert rig.sock.errors == [] and "panicked" not in text, text
    assert fake.brightness[:2] == [71, 30], fake.brightness
    assert text.count("config.toml changed: read again") == 2, text


@draws
def test_the_5_2_takes_its_pictures_as_jpegs_under_a_clear_layer(tmp_path: Path) -> None:
    rig = Rig(tmp_path, pid=0x0050, native=(720, 1280))
    try:
        rig.config(VIDEO.replace("turing-9.2-usb", "turing-5.2-usb")
                   .replace('mode = "on"', 'mode = "auto"'))  # fmt: skip
        done = rig.run("run", "--demo", "--frames", "3")
        assert done.returncode == 0, done.stderr
        assert rig.sock.errors == []
        # (auto: no video on a model it is not proven on; its stills as JPEGs)
        assert "video mode off: the video mode is not proven on the" in done.stderr
        assert rig.fake.commands == [10, 14, 102, 101, 101, 101], done.stderr
        assert rig.fake.frames[0].getextrema()[3] == (0, 0)
        assert [jpeg.size for jpeg in rig.fake.jpegs] == [(720, 1280)] * 3
    finally:
        rig.close()


@draws
def test_a_hung_decoder_restarts_the_panel_and_the_video_starts_again(rig: Rig) -> None:
    """The engine finds the decoder hung (slow blocks, a queue stuck high); the program
    restarts the panel (11), waits for it to leave the bus and to come back, and starts the
    video anew."""
    rig.config(VIDEO)
    rig.fake.restart_away_s = 3.0
    env = {**os.environ, "LIBRE_PANEL_HOME": str(rig.home), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), **rig.env(LP_ENGINE_ARGS="--hang-blocks 4")}  # fmt: skip
    said = rig.home / "said.txt"
    with said.open("w", encoding="utf-8") as out:
        program = subprocess.Popen([str(_program()), "run", "--demo"], env=env, stderr=out)
        try:
            fake = rig.fake

            def wait_for(what: Any, seconds: float) -> None:
                end = time.monotonic() + seconds
                while not what() and time.monotonic() < end and program.poll() is None:
                    time.sleep(0.02)
                assert what(), said.read_text(encoding="utf-8")

            wait_for(lambda: fake.commands.count(121) >= 5, 30)
            fake.block_delay = 0.25  # (a hung decoder takes each block slowly)
            fake.hung_depths = itertools.repeat(24)
            wait_for(lambda: 11 in fake.commands, 60)
            hung_at = fake.commands.index(11)
            wait_for(lambda: fake.commands.count(110) == 2, 60)
            fake.block_delay = 0.0
            before = fake.commands.count(121)
            wait_for(lambda: fake.commands.count(121) >= before + 5, 30)
        finally:
            program.send_signal(signal.SIGINT)
            program.wait(30)
    text = said.read_text(encoding="utf-8")
    assert program.returncode == 0, text
    assert rig.sock.errors == []
    assert fake.commands.count(11) == 1 and fake.restarts == 1
    assert 123 not in fake.commands[:hung_at]  # nothing more is sent to a hung decoder
    assert "restarting the panel (1 of 3 in a row)" in text
    assert "the panel is back after its restart" in text
    assert fake.commands[-3:] == [123, 15, 102]  # (and the stop at its end, as ever)


def test_an_engine_that_ends_unasked_is_met_by_a_new_one_and_the_video_goes_on(rig: Rig) -> None:
    """The engine ends of itself (a crash): the next frame finds it gone, as a USB error is
    found; the program opens the panel anew through a new engine, and the video starts
    again."""
    psutil = pytest.importorskip("psutil")
    rig.config(VIDEO)
    env = {**os.environ, "LIBRE_PANEL_HOME": str(rig.home), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), **rig.env()}  # fmt: skip
    said = rig.home / "said.txt"

    def engines() -> list[Any]:
        return [child for child in psutil.Process(program.pid).children(recursive=True)
                if child.name().startswith("libre-panel-engine")]  # fmt: skip

    with said.open("w", encoding="utf-8") as out:
        program = subprocess.Popen([str(_program()), "run", "--demo"], env=env, stderr=out)
        try:
            fake = rig.fake

            def wait_for(what: Any, seconds: float) -> None:
                end = time.monotonic() + seconds
                while not what() and time.monotonic() < end and program.poll() is None:
                    time.sleep(0.02)
                assert what(), said.read_text(encoding="utf-8")

            wait_for(lambda: fake.commands.count(121) >= 5, 30)
            (first,) = engines()
            first.kill()
            wait_for(lambda: fake.commands.count(110) == 2, 60)  # (the video's start, anew)
            before = fake.commands.count(121)
            wait_for(lambda: fake.commands.count(121) >= before + 5, 30)
            (second,) = engines()
            assert second.pid != first.pid
        finally:
            program.send_signal(signal.SIGINT)
            program.wait(30)
    text = said.read_text(encoding="utf-8")
    assert program.returncode == 0, text
    assert "Libre Panel's engine stopped" in text, text
    assert fake.commands[-3:] == [123, 15, 102]  # (the stop at its end, as ever)


def test_a_write_the_panel_does_not_take_reconnects_through_a_new_engine(rig: Rig) -> None:
    """One write the panel does not take (the USB link failed): the engine says so, the program
    opens the panel anew through a new engine, starts the video in full, and counts the USB
    error."""
    psutil = pytest.importorskip("psutil")
    rig.config(VIDEO)
    env = {**os.environ, "LIBRE_PANEL_HOME": str(rig.home), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), **rig.env()}  # fmt: skip
    said = rig.home / "said.txt"

    def engines() -> list[Any]:
        return [child for child in psutil.Process(program.pid).children(recursive=True)
                if child.name().startswith("libre-panel-engine")]  # fmt: skip

    with said.open("w", encoding="utf-8") as out:
        program = subprocess.Popen([str(_program()), "run", "--demo"], env=env, stderr=out)
        try:
            fake = rig.fake

            def wait_for(what: Any, seconds: float) -> None:
                end = time.monotonic() + seconds
                while not what() and time.monotonic() < end and program.poll() is None:
                    time.sleep(0.02)
                assert what(), said.read_text(encoding="utf-8")

            wait_for(lambda: fake.commands.count(121) >= 5, 30)
            (first,) = engines()
            fake.fail_next_writes = 1
            wait_for(lambda: fake.commands.count(110) == 2, 60)  # (a full start, anew)
            before = fake.commands.count(121)
            wait_for(lambda: fake.commands.count(121) >= before + 5, 30)
            (second,) = engines()
            assert second.pid != first.pid and not first.is_running()
        finally:
            program.send_signal(signal.SIGINT)
            program.wait(30)
    text = said.read_text(encoding="utf-8")
    assert program.returncode == 0, text
    assert fake.commands[-3:] == [123, 15, 102]


def test_the_cards_encoder_where_it_cannot_start_leaves_the_stream_to_x264(rig: Rig) -> None:
    """video.engine_encoder "card": the engine encodes with the graphics card's own encoder
    where it opens (Windows' Media Foundation); where it cannot (not Windows here, or no such
    encoder), x264 encodes the same stream, and the log says which as a note of the
    engine's, no error."""
    rig.config(VIDEO + 'engine_encoder = "card"\n')
    env = {**os.environ, "LIBRE_PANEL_HOME": str(rig.home), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), **rig.env()}  # fmt: skip
    said = rig.home / "said.txt"
    with said.open("w", encoding="utf-8") as out:
        program = subprocess.Popen([str(_program()), "run", "--demo"], env=env, stderr=out)
        try:
            end = time.monotonic() + 30
            while rig.fake.commands.count(121) < 20 and time.monotonic() < end:
                time.sleep(0.02)
            assert rig.fake.commands.count(121) >= 20, said.read_text(encoding="utf-8")
        finally:
            program.send_signal(signal.SIGINT)
            program.wait(30)
    text = said.read_text(encoding="utf-8")
    assert program.returncode == 0, text
    notes = [line for line in text.splitlines() if "encoder" in line and "card" in line]
    assert notes, text
    if sys.platform != "win32":
        assert any("x264 here" in line for line in notes), notes
    assert "error" not in " ".join(notes).lower(), notes


def test_a_config_that_is_wrong_is_said_in_config_py_s_words(tmp_path: Path) -> None:
    (tmp_path / "config.toml").write_text("fps = 99\n", encoding="utf-8")
    done = _run(tmp_path, "run", "--frames", "1")
    assert done.returncode == 1
    assert "fps: must be between 1 and 60" in done.stderr


def test_it_lists_what_it_knows_as_cli_py_lists_it(tmp_path: Path) -> None:
    """`themes` (each with where it comes from and where it is), `models` (the sizes, how far
    the driver is, the protocol) and `config path` as cli.py printed them (kept: the folders
    as where they are in the data folder): the program listed names alone. The MAJESTY 9.16"
    is in the catalog of both (issue #54)."""
    themes = _run(tmp_path, "themes").stdout.splitlines()
    assert [line.split()[0] for line in themes] == sorted(
        p.name for p in BUILTIN_THEMES_DIR.iterdir() if (p / "theme.json").is_file()
    )
    folder_of = str(BUILTIN_THEMES_DIR) + os.sep
    theirs = [line.replace("<data>/themes/", folder_of) for line in golden.told("themes")]
    assert len(themes) == len(theirs)
    for mine, their in zip(themes, theirs, strict=True):
        # (the id and where it comes from in columns as wide, and the folder the same one)
        (name, source, folder), (_, _, their_folder) = mine.split(None, 2), their.split(None, 2)
        assert mine.index(folder) == their.index(their_folder) and source == "built-in", mine
        assert mine[: mine.index(folder)] == their[: their.index(their_folder)], mine
        assert Path(folder).samefile(their_folder) and Path(folder).name == name, mine
    where = Path(_run(tmp_path, "config", "path").stdout.strip())
    assert where.name == "config.toml" and where.parent.samefile(tmp_path)  # (as cli.py's)
    models = _run(tmp_path, "models").stdout.splitlines()
    assert models[0].split() == ["model", "panel", "landscape", "portrait", "driver", "protocol"]
    majesty = [line for line in models if line.startswith("majesty-9.16 ")]
    assert len(majesty) == 1 and "1920x462" in majesty[0]
    assert models == golden.told("models")


def test_config_init_writes_the_default_config_as_cli_py_does(tmp_path: Path) -> None:
    from libre_panel.config import default_config_toml

    file = tmp_path / "config.toml"
    done = _run(tmp_path, "config", "init")
    assert (done.returncode, done.stdout.strip()) == (0, f"wrote {file}"), done.stderr
    assert file.read_text("utf-8") == default_config_toml()
    again = _run(tmp_path, "config", "init")
    assert again.returncode == 1
    said = f"libre-panel: {file} already exists (use --force to overwrite)"
    assert again.stderr.strip() == said
    file.write_text('theme = "mine"\n', "utf-8")
    assert _run(tmp_path, "config", "init", "--force").returncode == 0
    assert file.read_text("utf-8") == default_config_toml()
    # with no action: where it is and what it says
    told = _run(tmp_path, "config").stdout.splitlines()
    assert told[0] == str(file) and told[1].startswith("theme: ")


def test_config_language_sets_the_apps_language_and_with_if_auto_keeps_one_chosen(
    tmp_path: Path,
) -> None:
    """`config language CODE` writes config.toml's language as Settings → Language does (a new
    config.toml with the defaults where there is none); `--if-auto` (the Windows setup's, on a
    new install) only where the app follows the system's language; with no code, which it is.
    A code it does not know, two codes or a config.toml it cannot read: an error, nothing
    written."""
    from libre_panel import i18n
    from libre_panel.config import default_config_toml

    file = tmp_path / "config.toml"

    def language() -> str:
        return re.findall(r'^language = "(\w+)"$', file.read_text("utf-8"), re.M)[-1]

    done = _run(tmp_path, "config", "language", "de", "--if-auto")
    assert (done.returncode, done.stdout) == (0, "language: de\n"), done.stderr
    assert file.read_text("utf-8") == default_config_toml().replace(
        'language = "auto"', 'language = "de"'
    )
    done = _run(tmp_path, "config", "language", "en", "--if-auto")
    assert (done.returncode, done.stdout, language()) == (0, "language: de (kept)\n", "de")
    assert _run(tmp_path, "config", "language", "auto").returncode == 0 and language() == "auto"
    system = {"LANG": "fr_FR.UTF-8", "LC_ALL": "", "LANGUAGE": ""}
    told = _run(tmp_path, "config", "language", **system)
    speaks = "fr"
    if sys.platform == "win32":  # (Windows' own language comes before the environment's)
        own = i18n._windows_language()
        speaks = own[:2].lower() if own[:2].lower() in i18n.LANGUAGES else "en" if own else "fr"
    assert told.stdout == f"language: auto (the app speaks {speaks})\n", told.stderr
    assert _run(tmp_path, "config", "language", "ja", "--if-auto").returncode == 0
    assert language() == "ja"
    for wrong in (["klingon"], ["de", "en"]):
        done = _run(tmp_path, "config", "language", *wrong)
        assert done.returncode == 1 and done.stderr.startswith("libre-panel: config language: ")
    assert language() == "ja"
    file.write_text("language = \n", "utf-8")
    assert _run(tmp_path, "config", "language", "de", "--if-auto").returncode == 1
    assert file.read_text("utf-8") == "language = \n"
    other = tmp_path / "other.toml"
    assert _run(tmp_path, "config", "language", "pl", "--config", str(other)).returncode == 0
    assert 'language = "pl"' in other.read_text("utf-8")


def test_the_command_line_helps_and_refuses_as_cli_py_does(tmp_path: Path) -> None:
    """`--help` after a command prints the help (it was "unknown option --help", and `themes
    --help` listed the themes); a command that is none ends with 2, as argparse's errors do;
    `run --once` draws one frame, `--driver` takes the place of config.toml's driver, and a
    panel that cannot be opened ends a single frame with its error (the loop tried on)."""
    usage = _run(tmp_path, "help").stdout
    assert "libre-panel run" in usage  # (no command starts the app)
    for command in ("run", "preview", "themes", "doctor"):
        for flag in ("--help", "-h"):
            done = _run(tmp_path, command, flag)
            assert (done.returncode, done.stdout) == (0, usage), (command, flag)
    nope = _run(tmp_path, "nope")
    assert nope.returncode == 2 and "unknown command nope" in nope.stderr
    config = 'theme = "lumen"\n[device]\ndriver = "nonsense"\n[sensors]\nproviders = []\n'
    (tmp_path / "config.toml").write_text(config, encoding="utf-8")
    once = _run(tmp_path, "run", "--once", "--driver", "virtual", "--demo")
    assert once.returncode == 0, once.stderr
    assert "showing on PNG file" in once.stderr
    with Image.open(tmp_path / "libre-panel-frame.png") as frame:
        assert frame.size == (1920, 480)
    failed = _run(tmp_path, "run", "--once", "--demo")
    assert failed.returncode == 1
    known = "unknown display driver 'nonsense' (available: auto, hongtai, turzx, virtual)"
    assert failed.stderr.strip().splitlines()[-1] == f"libre-panel: {known}"


def test_what_config_toml_names_and_nobody_has_is_said_in_plain_words(tmp_path: Path) -> None:
    """A sensor source or a service that is none was "not in this build yet", words of the
    time the program was written in. They are said as the Python app says them, and "demo" is
    a source by its name, as it is there."""
    config = (
        'theme = "lumen"\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = ["demo", "psutill"]\n[services]\nenabled = ["nonsense"]\n'
    )
    (tmp_path / "config.toml").write_text(config, encoding="utf-8")
    done = _run(tmp_path, "run", "--frames", "2")
    assert done.returncode == 0, done.stderr
    assert "readings from: demo," in done.stderr
    unknown = "sensor source 'psutill' not started: unknown sensor provider 'psutill'"
    assert f"{unknown} (available: audio, calendar, dell, demo, " in done.stderr
    assert "service 'nonsense': not installed" in done.stderr
    assert "this build" not in done.stderr


def test_the_doctor_says_each_step_in_the_terminal(tmp_path: Path) -> None:
    """`libre-panel doctor` printed empty lines where cli.py's doctor says each step as it
    takes it: the steps were in the report alone."""
    (tmp_path / "config.toml").write_text('[device]\ndriver = "virtual"\n', encoding="utf-8")
    report = tmp_path / "report.txt"
    done = _run(tmp_path, "doctor", "--no-questions", "--report", str(report))
    lines = done.stdout.splitlines()
    assert lines[0] == "Libre Panel doctor — close the TURZX app before starting."
    steps = [line for line in lines if re.match(r"\[( ok|FAIL|skip|info)\] ", line)]
    assert steps and steps[0].startswith("[info] environment — ")
    # each step said is one of the report's, in its order
    written = re.findall(r"^\[(?:OK|FAIL|SKIP|INFO)\] (.+)$", report.read_text("utf-8"), re.M)
    assert [re.split(r" — ", step[7:])[0] for step in steps] == written
    assert any(line.startswith("Result: ") for line in lines)


def test_it_lists_librehardwaremonitor_s_readings_as_the_python_app_names_them(
    tmp_path: Path,
) -> None:
    """`libre-panel sensors` with LibreHardwareMonitor's web server as the source: the
    readings the Python app makes of the same tree, in the Python app's lines."""
    import http.server
    import threading

    def sensor(sensor_id: str, kind: str, text: str, value: str, **more: object) -> dict:
        return {"Text": text, "SensorId": sensor_id, "Type": kind, "Value": value, **more}

    tree = {"Text": "Sensor", "Children": [{"Text": "PC", "Children": [
        {"Text": "AMD Ryzen 7 7800X3D 8-Core Processor", "HardwareId": "/amdcpu/0", "Children": [
            sensor("/amdcpu/0/temperature/2", "Temperature", "Core (Tctl/Tdie)", "61,5 °C"),
            sensor("/amdcpu/0/load/0", "Load", "CPU Total", "12,3 %"),
            sensor("/amdcpu/0/clock/1", "Clock", "Core #1", "4875,0 MHz"),
            sensor("/amdcpu/0/clock/2", "Clock", "Core #2", "5012,5 MHz"),
            sensor("/amdcpu/0/power/0", "Power", "Package", "48,7 W")]},
        {"Text": "NVIDIA GeForce RTX 4080", "HardwareId": "/gpu-nvidia/0", "Children": [
            sensor("/gpu-nvidia/0/temperature/0", "Temperature", "GPU Core", "54,0 °C"),
            sensor("/gpu-nvidia/0/smalldata/1", "SmallData", "GPU Memory Used", "3120,0 MB"),
            sensor("/gpu-nvidia/0/fan/1", "Fan", "GPU Fan 1", "1240 RPM")]},
        {"Text": "Ethernet", "HardwareId": "/nic/%7B1%7D", "Children": [
            sensor("/nic/%7B1%7D/throughput/7", "Throughput", "Download Speed", "1,2 MB/s",
                   RawValue=1258291.2)]},
        {"Text": "DIMM 1", "HardwareId": "/memory/dimm/0", "Children": [
            sensor("/memory/dimm/0/temperature/0", "Temperature", "DIMM #1", "41,2 °C")]},
    ]}]}  # fmt: skip
    body = json.dumps(tree).encode()

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self) -> None:  # noqa: N802 - the handler's name for GET
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args: object) -> None:
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        (tmp_path / "config.toml").write_text(
            '[sensors]\nproviders = ["librehardwaremonitor"]\n[sensors.librehardwaremonitor]\n'
            f'mode = "webserver"\nurl = "http://127.0.0.1:{server.server_port}/data.json"\n'
            'poll_seconds = 0.2\n[hardware]\ncpu_name = "My own processor"\n',
            encoding="utf-8",
        )
        done = _run(tmp_path, "sensors")
    finally:
        server.shutdown()
    assert done.returncode == 0, done.stderr
    # (the lines the Python app made of the tree's readings; the names of this computer's
    # parts, which win over LibreHardwareMonitor's, are the computer's own, and the
    # processor's the one config.toml gives)
    lines = _lines(done)
    assert _unnamed(lines) == _unnamed(golden.told("listed"))
    assert any(line.startswith("cpu.name") and "My own processor" in line for line in lines)
    assert any(line.startswith("mem.temp") for line in lines)


@pytest.mark.skipif(not sys.platform.startswith(("linux", "win")), reason="no load source")
def test_the_load_source_measures_the_processor(tmp_path: Path) -> None:
    """`[sensors] providers = ["load"]`: the processor's load, measured by the source's own
    thread while something reads it (`sensors` asks for it as a theme would)."""
    (tmp_path / "config.toml").write_text('[sensors]\nproviders = ["load"]\n', encoding="utf-8")
    done = _run(tmp_path, "sensors")
    assert done.returncode == 0, done.stderr
    [line] = [line for line in _lines(done) if line.startswith("cpu.load ")]
    key, value, unit, *label = line.split()
    assert 0.0 <= float(value) <= 100.0 and unit == "%" and label == ["CPU", "load"]


@pytest.mark.live  # (this computer's own readings)
@this_computer
def test_the_computer_s_own_readings_are_those_of_the_python_source(tmp_path: Path) -> None:
    """`[sensors] providers = ["psutil", ...]`: the keys of this computer's readings with the
    units and labels the Python app's sensors/psutil_provider.py gave their kind (kept by the
    keys' shapes: a core's, a drive's and an adapter's number as N), and values that are
    what they tell of."""
    (tmp_path / "config.toml").write_text(
        '[sensors]\nproviders = ["psutil", "nope"]\n', encoding="utf-8"
    )
    done = _run(tmp_path, "sensors")
    assert done.returncode == 0, done.stderr
    ours = {line[:40].strip(): line[41:] for line in _lines(done)}
    kinds = golden.told("kinds")  # (a key's shape: its unit, and its label where it has no number)
    known = 0
    for key, rest in ours.items():
        shape = re.sub(r"\d+", "N", key)
        if key in NAMES or shape not in kinds:
            continue  # (a part this computer has and the one the kinds were kept on had not)
        unit, label = kinds[shape]
        end = f" {unit:<5} {label}" if shape == key else f" {unit:<5} "
        assert end in " " + rest, (key, rest)
        known += 1
    assert known > 20 and known >= len(ours) - len(NAMES) - 10, sorted(ours)
    assert float(ours["cpu.cores"].split()[0]) >= 1 and float(ours["mem.total"].split()[0]) > 0
    assert {"cpu.core.1.load", "disk.1.name", "net.today.down", "sys.uptime"} <= set(ours)


def test_programs_ping_and_link_are_read_while_a_theme_shows_them(tmp_path: Path) -> None:
    """What the psutil source reads only while something shows it: the programs that use the
    most processor time and memory, the time a connection to a host takes, how the PC is
    connected; under the keys sensors/psutil_provider.py gives them."""
    import socket

    with socket.socket() as server:
        server.bind(("127.0.0.1", 0))
        server.listen(8)
        port = server.getsockname()[1]
        (tmp_path / "config.toml").write_text(
            '[sensors]\nproviders = ["psutil", "nope"]\n[sensors.psutil]\n'
            f'ping = ["127.0.0.1:{port}", "127.0.0.1:1", "[::1]"]\n',
            encoding="utf-8",
        )
        done = _run(tmp_path, "sensors", LP_SENSORS_WANT="proc.*,net.ping*,net.link*")
    assert done.returncode == 0, done.stderr
    ours = {line[:40].strip(): (line[41:55].strip(), line[56:61].strip(), line[62:])
            for line in _lines(done)}  # fmt: skip
    assert ours["net.ping.host"] == ("127.0.0.1", "", "Ping host")
    value, unit, label = ours["net.ping"]
    assert 0.0 <= float(value) < 2000.0 and (unit, label) == ("ms", "Ping 127.0.0.1")
    assert ours["net.ping.lost"] == ("0", "%", "Ping lost")
    # (nothing listens on port 1: no answer, all of its tries lost)
    assert ours["net.ping.2"] == ("None", "ms", "Ping")
    assert ours["net.ping.2.lost"] == ("100", "%", "Ping lost")
    assert ours["net.ping.3.host"] == ("::1", "", "Ping host")
    rows = {line[:40].strip(): line[41:] for line in done.stdout.splitlines()}
    for sort in ("cpu", "mem"):
        # (a program's name may be longer than the column of the values: its label is whole)
        name = rows[f"proc.{sort}.1.name"].rsplit(" " * 7, 1)[-1]
        assert name and rows[f"proc.{sort}.1.name"] == f"{name:>14} {'':<5} {name}"
        value, unit, label = ours[f"proc.{sort}.1.value"]
        assert 0.0 <= float(value) and (unit, label) == ("%", name)
    assert float(ours["proc.mem.1.value"][0]) >= float(ours["proc.mem.2.value"][0])
    if "net.link" in ours:  # (a default route: how the PC is connected)
        assert ours["net.link.kind"][0] in ("lan", "wlan")
        assert ours["net.link.text"][0].startswith(ours["net.link"][0])


@pytest.mark.skipif(os.name == "nt", reason="the tools of Linux")
def test_the_volume_is_read_from_the_tool_on_the_path(tmp_path: Path) -> None:
    """`[sensors] providers = ["audio"]`: the volume as wpctl says it, while something reads
    it (`sensors` asks for audio.* as a theme would)."""
    tools = tmp_path / "bin"
    tools.mkdir()
    (tools / "wpctl").write_text(
        '#!/bin/sh\n[ "$2" = "@DEFAULT_AUDIO_SINK@" ] && echo "Volume: 0.37" || '
        'echo "Volume: 0.80 [MUTED]"\n',
        encoding="utf-8",
    )
    (tools / "wpctl").chmod(0o755)
    (tmp_path / "config.toml").write_text('[sensors]\nproviders = ["audio"]\n', encoding="utf-8")
    path = f"{tools}{os.pathsep}{os.environ.get('PATH', '')}"
    done = _run(tmp_path, "sensors", PATH=path, LP_SENSORS_WANT="audio.mic.*")
    assert done.returncode == 0, done.stderr
    ours = {line[:40].strip(): (line[41:55].strip(), line[56:61].strip(), line[62:])
            for line in _lines(done)}  # fmt: skip
    ours = {key: said for key, said in ours.items() if key.startswith("audio.")}
    assert ours == {
        "audio.volume": ("37.00", "%", "Volume"), "audio.muted": ("0", "", "Muted"),
        "audio.mic.volume": ("80.00", "%", "Microphone level"),
        "audio.mic.muted": ("1", "", "Microphone muted"),
    }  # fmt: skip
    assert "audio: the volume is read by polling" in done.stderr


@pytest.mark.skipif(os.name == "nt", reason="a stand-in program written for the shell")
def test_a_games_frames_come_from_the_presentmon_named(tmp_path: Path) -> None:
    """`[sensors] providers = ["presentmon"]` with a `path`: the program is started as
    PresentMon is (frames of every program to its output, the one session), its rows are
    counted while something reads game.*, and it is ended with the program."""
    stand_in = tmp_path / "PresentMon"
    stand_in.write_text(
        "#!/bin/sh\n"
        f'echo "$$ $*" > "{tmp_path}/started"\n'
        'echo "Application,ProcessID,MsBetweenPresents,MsGPUBusy"\n'
        'while :; do echo "Game.exe,7,10.0,4.0"; echo "dwm.exe,4,16.6,1.0"; sleep 0.01; done\n',
        encoding="utf-8",
    )
    stand_in.chmod(0o755)
    (tmp_path / "config.toml").write_text(
        f'[sensors]\nproviders = ["presentmon"]\n[sensors.presentmon]\npath = "{stand_in}"\n',
        encoding="utf-8",
    )
    done = _run(tmp_path, "sensors", LP_SENSORS_WANT="game.fps")
    assert done.returncode == 0, done.stderr
    ours = {line[:40].strip(): (line[41:55].strip(), line[56:61].strip(), line[62:])
            for line in _lines(done)}  # fmt: skip
    assert ours["game.fps"] == ("100.00", "fps", "Frames per second"), ours
    assert ours["game.frametime"][:2] == ("10.00", "ms")
    assert ours["game.app"][0] == "Game"
    pid, _, arguments = (tmp_path / "started").read_text(encoding="utf-8").strip().partition(" ")
    assert arguments == (
        "--output_stdout --no_console_stats --session_name LibrePanel --stop_existing_session"
    )
    assert not Path(f"/proc/{pid}").exists()  # (ended with the program that started it)

    # Nothing reads game.*: PresentMon is not started at all.
    (tmp_path / "started").unlink()
    done = _run(tmp_path, "sensors")
    assert done.returncode == 0 and not (tmp_path / "started").exists()
    assert not any(key.startswith("game.") for key in done.stdout.split())


@pytest.mark.live  # (this computer's own readings)
@this_computer
@pytest.mark.skipif(not sys.platform.startswith("linux"), reason="the kernel's own files")
def test_a_linux_pcs_sensors_are_those_of_the_python_sources(tmp_path: Path) -> None:
    """`[sensors] providers = ["linux", "psutil", ...]`: this computer's readings from the
    kernel's files and from the system, each kind with the unit the Python app's sources gave
    it (kept by the keys' shapes: a number in one as N), and its label where the key has no
    number. The chips are the computer's own: a kind that was not kept is passed over."""
    (tmp_path / "config.toml").write_text(
        '[sensors]\nproviders = ["linux", "psutil", "nope"]\n', encoding="utf-8"
    )
    done = _run(tmp_path, "sensors")
    assert done.returncode == 0, done.stderr
    ours = {line[:40].strip(): line[41:] for line in _lines(done)}
    kinds = golden.told("kinds")
    known = 0
    for key, rest in ours.items():
        shape = re.sub(r"\d+", "N", key)
        if key in NAMES or shape not in kinds:
            continue
        unit, label = kinds[shape]
        end = f" {unit:<5} {label}" if shape == key else f" {unit:<5} "
        assert end in " " + rest, (key, rest)
        known += 1
    assert known > 20, sorted(ours)
    assert {"cpu.load", "mem.total", "sys.uptime"} <= set(ours)


@pytest.mark.skipif(os.name == "nt", reason="a machine laid out as Linux has it")
def test_a_machine_laid_out_in_a_folder_is_read_as_the_python_source_reads_it(
    tmp_path: Path,
) -> None:
    """The Linux source in the program: a processor's chip, the mainboard's fans, a drive and
    an AMD card with its hwmon chip, read from a folder; every reading as sensors/linux.py
    gave it."""
    root = tmp_path / "pc"
    hwmon, card = "sys/class/hwmon/", "sys/class/drm/card1/device/"
    files = {
        hwmon + "hwmon0/name": "k10temp", hwmon + "hwmon0/temp1_input": "61500",
        hwmon + "hwmon0/temp1_label": "Tctl", hwmon + "hwmon1/name": "nct6798",
        hwmon + "hwmon1/fan1_input": "840", hwmon + "hwmon1/fan2_input": "1320",
        hwmon + "hwmon1/fan2_label": "CPU Fan", hwmon + "hwmon1/temp1_input": "0",
        hwmon + "hwmon2/name": "nvme", hwmon + "hwmon2/temp1_input": "38850",
        hwmon + "hwmon2/temp1_label": "Composite",
        hwmon + "hwmon2/device/model": "Samsung SSD 990 PRO 2TB",
        hwmon + "hwmon3/name": "amdgpu", hwmon + "hwmon3/temp1_input": "54000",
        hwmon + "hwmon3/temp1_label": "edge", hwmon + "hwmon3/temp2_input": "66000",
        hwmon + "hwmon3/temp2_label": "junction", hwmon + "hwmon3/fan1_input": "912",
        hwmon + "hwmon3/pwm1": "97", hwmon + "hwmon3/power1_average": "187000000",
        hwmon + "hwmon3/freq1_input": "2400000000", hwmon + "hwmon3/freq1_label": "sclk",
        card + "vendor": "0x1002", card + "device": "0x744c",
        card + "uevent": "DRIVER=amdgpu\nPCI_SLOT_NAME=0000:03:00.0",
        card + "gpu_busy_percent": "37", card + "mem_info_vram_total": str(24 * 2**30),
        card + "mem_info_vram_used": str(3 * 2**30), card + "hwmon/hwmon3/name": "amdgpu",
    }  # fmt: skip
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text + "\n", encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        '[sensors]\nproviders = ["linux", "hardware"]\n', encoding="utf-8"
    )
    done = _run(tmp_path, "sensors", LP_LINUX_ROOT=str(root))
    assert done.returncode == 0, done.stderr
    lines = golden.told("folder")  # (the lines of what the Python app's source read there)
    ours = [line for line in _lines(done) if not line.startswith(NAMES)]
    assert ours == lines
    keys = {line.split()[0] for line in ours}
    assert {"cpu.temp", "gpu.temp", "gpu.hotspot", "gpu.load", "gpu.power", "gpu.mem.used",
            "fan.lpc.fan_2", "temp.nvme.composite"} <= keys  # fmt: skip


def test_the_card_gpu_name_names_is_the_one_the_gpu_readings_come_from(tmp_path: Path) -> None:
    """With two cards, `gpu` under `[sensors.linux]` picks the card of the gpu.* readings on
    Linux, and gpu.name names that card too (as `gpu` under `[sensors.librehardwaremonitor]`
    does); without either, the card with the most memory of its own."""
    machine = tmp_path / "machine.json"
    cards = [
        ["AMD Radeon RX 7900 XTX", 24 * 2**30, True],
        ["NVIDIA GeForce RTX 4070", 12 * 2**30, True],
    ]
    machine.write_text(json.dumps({"cpu": "8-Core Processor", "adapters": cards}), encoding="utf-8")
    for table, named in (("", "7900"), ("linux", "4070"), ("librehardwaremonitor", "4070")):
        chosen = f'[sensors.{table}]\ngpu = "RTX"\n' if table else ""
        (tmp_path / "config.toml").write_text(
            '[sensors]\nproviders = ["hardware"]\n' + chosen, encoding="utf-8"
        )
        done = _run(tmp_path, "sensors", LP_HARDWARE=str(machine))
        assert done.returncode == 0, done.stderr
        [line] = [line for line in _lines(done) if line.startswith("gpu.name")]
        assert named in line, (table, line)


def test_the_sun_and_the_moon_are_always_there(tmp_path: Path) -> None:
    """The sky's source is on without being named: the moon everywhere, the sun for the
    place `[weather]` has; the readings the sky gives at that moment (lp-check's sky, which
    test_rust_sensors.py holds to what sensors/sky.py gave)."""
    (tmp_path / "config.toml").write_text(
        '[sensors]\nproviders = ["nope"]\n[weather]\nlatitude = 52.52\nlongitude = 13.405\n',
        encoding="utf-8",
    )

    def sky_now() -> dict[str, list[Any]]:
        [told] = run([{"op": "sky", "moments": [[time.time(), 52.52, 13.405]]}], checked=False)
        return {key: rest for key, *rest in told["moments"][0]}

    before = sky_now()
    done = _run(tmp_path, "sensors")
    after = sky_now()
    assert done.returncode == 0, done.stderr
    # (a value longer than its column, as "Waxing Crescent", moves the rest along: each line
    # ends in its unit and its label)
    ours = {line[:40].strip(): line[41:]
            for line in done.stdout.splitlines() if line.startswith(("moon.", "sun."))}  # fmt: skip
    assert list(ours) == sorted(before) and {"sun.rise", "sun.set", "moon.phase"} <= set(ours)
    for key, rest in ours.items():
        _, unit, label = before[key]
        tail = f" {unit:<5} {label}"
        assert rest.endswith(tail), (key, rest)
        value = rest[: -len(tail)].strip()
        said = [f"{v:.2f}" if isinstance(v, float) else str(v)
                for v, *_ in (before[key], after[key])]  # fmt: skip
        if key != "sun.elevation":  # (it moves by the second)
            assert value in said, key


@pytest.mark.skipif(not sys.platform.startswith("linux"), reason="MangoHud is Linux's")
def test_a_games_frames_come_from_mangohuds_log_as_it_grows(tmp_path: Path) -> None:
    """The MangoHud source is on without being named: the newest log of the folder
    `[sensors.mangohud]` names is read while something shows game.*, from where it was when
    the reading began."""
    folder = tmp_path / "mangologs"
    folder.mkdir()
    log = folder / "Stray_2026-10-21_19-04-33.csv"
    log.write_text("os,cpu\nLinux,Ryzen\nfps,frametime,cpu_load\n100,999.0,5\n", encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        f'[sensors]\nproviders = ["nope"]\n[sensors.mangohud]\nfolder = "{folder}"\n',
        encoding="utf-8",
    )
    stop = threading.Event()

    def game() -> None:
        with log.open("a", encoding="utf-8") as file:
            while not stop.wait(0.01):
                file.write("100,10.0,5\n")
                file.flush()

    writer = threading.Thread(target=game)
    writer.start()
    try:
        done = _run(tmp_path, "sensors", LP_SENSORS_WANT="game.fps")
    finally:
        stop.set()
        writer.join()
    assert done.returncode == 0, done.stderr
    ours = {line[:40].strip(): (line[41:55].strip(), line[56:61].strip(), line[62:])
            for line in _lines(done)}  # fmt: skip
    assert ours["game.app"][0] == "Stray"
    assert ours["game.frametime"][:2] == ("10.00", "ms")  # (not the 999 ms logged before)
    assert ours["game.fps"] == ("100.00", "fps", "Frames per second")
    assert "mangohud: reading the log of Stray" in done.stderr


@pytest.mark.skipif(os.name == "nt", reason="stand-in tools written for the shell")
def test_what_plays_is_read_from_playerctl_or_else_from_busctl(tmp_path: Path) -> None:
    """The media source is on without being named: what plays as playerctl says it, and where
    that is not installed as busctl gives the players of the session's D-Bus (the one that
    plays, not the one that is paused); read only while something shows media.*."""
    tools = tmp_path / "bin"
    tools.mkdir()
    line = "\x1f".join(["Playing", "Daft Punk", "Voyager", "Discovery", "61500000",
                        "227000000", "", "spotify"])  # fmt: skip
    (tools / "playerctl").write_text(
        f'#!/bin/sh\n[ "$1" = "metadata" ] && printf \'%s\\n\' "{line}"\n', encoding="utf-8"
    )
    (tools / "playerctl").chmod(0o755)
    (tmp_path / "config.toml").write_text('[sensors]\nproviders = ["nope"]\n', encoding="utf-8")

    def listed(done: subprocess.CompletedProcess[str]) -> dict[str, tuple[str, str, str]]:
        assert done.returncode == 0, done.stderr
        return {line[:40].strip(): (line[41:55].strip(), line[56:61].strip(), line[62:])
                for line in _lines(done) if line.startswith("media.")}  # fmt: skip

    ours = listed(_run(tmp_path, "sensors", PATH=str(tools), LP_SENSORS_WANT="media.title"))
    wanted = _kept_readings(golden.told("wanted"))  # (of playerctl's line, as it began)
    assert list(ours) == sorted(wanted)
    for key in ("media.title", "media.artist", "media.album", "media.source", "media.state",
                "media.playing", "media.duration"):  # fmt: skip
        r = wanted[key]
        value = f"{r.value:.2f}" if isinstance(r.value, float) else str(r.value)
        assert ours[key] == (value, r.unit, r.label), key
    assert 61.5 < float(ours["media.position"][0]) < 66.0  # (it moved on since it was asked)
    assert listed(_run(tmp_path, "sensors", PATH=str(tools))) == {}

    def player(status: str, title: str) -> str:
        properties = {
            "PlaybackStatus": {"type": "s", "data": status},
            "Position": {"type": "x", "data": 5_000_000},
            "Metadata": {"type": "a{sv}", "data": {
                "xesam:title": {"type": "s", "data": title},
                "xesam:artist": {"type": "as", "data": ["Air", "Beck"]},
                "mpris:length": {"type": "x", "data": 300_000_000},
            }},
        }  # fmt: skip
        return json.dumps({"type": "a{sv}", "data": [properties]})

    names = {"type": "as", "data": [["org.freedesktop.DBus", "org.mpris.MediaPlayer2.vlc",
                                     "org.mpris.MediaPlayer2.firefox.instance_1"]]}  # fmt: skip
    (tools / "playerctl").unlink()
    (tools / "busctl").write_text(
        "#!/bin/sh\n"
        f"case \"$*\" in\n*ListNames*) printf '%s\\n' '{json.dumps(names)}';;\n"
        f"*MediaPlayer2.vlc*) printf '%s\\n' '{player('Paused', 'Quiet')}';;\n"
        f"*firefox*) printf '%s\\n' '{player('Playing', 'Loud')}';;\nesac\n",
        encoding="utf-8",
    )
    (tools / "busctl").chmod(0o755)
    ours = listed(_run(tmp_path, "sensors", PATH=str(tools), LP_SENSORS_WANT="media.title"))
    assert ours["media.title"] == ("Loud", "", "Title")
    assert ours["media.artist"] == ("Air, Beck", "", "Artist")
    assert ours["media.source"] == ("Firefox", "", "Player")
    assert ours["media.duration"] == ("300.00", "s", "Length")


def test_the_weather_comes_from_the_forecast_of_the_place(tmp_path: Path) -> None:
    """With `[weather]` on, the forecast is asked for the place in the settings (here of a
    server of the test's own, which sees what is asked) and read as the crate reads it (whose
    address and readings test_rust_sensors.py holds against weather/open_meteo.py's); an
    answer that is none is said and nothing more."""
    from datetime import UTC, datetime, timedelta
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

    from libre_panel import i18n

    start = datetime.now(UTC).replace(minute=0, second=0, microsecond=0, tzinfo=None)
    start -= timedelta(hours=start.hour)
    data = {
        "utc_offset_seconds": 0,
        "current_units": {
            "temperature_2m": "°C",
            "wind_speed_10m": "km/h",
            "relative_humidity_2m": "%",
            "apparent_temperature": "°C",
        },  # fmt: skip
        "current": {
            "temperature_2m": 18.5,
            "apparent_temperature": 17,
            "weather_code": 61,
            "relative_humidity_2m": 70,
            "wind_speed_10m": 12.25,
            "is_day": 1,
        },  # fmt: skip
        "hourly_units": {"temperature_2m": "°C", "precipitation_probability": "%"},
        "hourly": {
            "time": [(start + timedelta(hours=h)).strftime("%Y-%m-%dT%H:%M") for h in range(72)],
            "temperature_2m": [h / 2 for h in range(72)],
            "weather_code": [3] * 72,
            "precipitation_probability": [40] * 72,
            "is_day": [1] * 72,
        },  # fmt: skip
        "daily_units": {"temperature_2m_max": "°C", "temperature_2m_min": "°C"},
        "daily": {
            "time": [(start + timedelta(days=d)).strftime("%Y-%m-%d") for d in range(3)],
            "temperature_2m_max": [20.5, 21, 22],
            "temperature_2m_min": [10, 11.5, 12],
            "weather_code": [61, 3, 0],
            "precipitation_probability_max": [80, 20, 0],
        },  # fmt: skip
        "minutely_15": {
            "time": [
                (start + timedelta(minutes=15 * s)).strftime("%Y-%m-%dT%H:%M") for s in range(288)
            ],
            "precipitation": [1.5] * 288,
        },  # fmt: skip
    }
    asked: list[tuple[str, str]] = []
    answer = [json.dumps(data).encode()]

    class Forecast(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            asked.append((self.path, self.headers.get("User-Agent", "")))
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(answer[0])))
            self.end_headers()
            self.wfile.write(answer[0])

        def log_message(self, *args: Any) -> None:
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Forecast)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        (tmp_path / "config.toml").write_text(
            '[sensors]\nproviders = ["nope"]\n[weather]\nenabled = true\nlatitude = 52.52\n'
            'longitude = 13.405\nunits = "imperial"\n',
            encoding="utf-8",
        )
        url = f"http://127.0.0.1:{server.server_address[1]}/v1/forecast"
        env = {"LP_WEATHER_URL": url, "NO_PROXY": "127.0.0.1", "no_proxy": "127.0.0.1"}
        before = time.time()
        done = _run(tmp_path, "sensors", **env)
        after = time.time()
        assert done.returncode == 0, done.stderr
        [made] = run([{"op": "weather", "locale": str(i18n.LOCALE_DIR), "language": "en",
                       "urls": [[52.52, 13.405, True]], "iso": [],
                       "answers": [[json.dumps(data), at] for at in (before, after)]}])  # fmt: skip
        [(path, agent)] = asked
        [address] = made["urls"]
        assert path == "/v1/forecast?" + address.split("?", 1)[1] and "fahrenheit" in path
        assert agent.startswith("libre-panel/")
        ours = {line[:40].strip(): line[41:]
                for line in done.stdout.splitlines() if line.startswith("weather.")}  # fmt: skip
        wanted = [_checked_readings(current + forecast)
                  for current, forecast in made["answers"]]  # fmt: skip
        assert sorted(ours) in [sorted(readings) for readings in wanted]
        assert {"weather.temperature", "weather.hour.1.time", "weather.day.0.name",
                "weather.rain.text"} <= set(ours)  # fmt: skip
        for key, rest in ours.items():  # (the value, its unit, its label)
            said = [f"{r.value:.2f}" if isinstance(r.value, float) else str(r.value)
                    for r in (readings[key] for readings in wanted if key in readings)]  # fmt: skip
            reading = wanted[0].get(key) or wanted[1][key]
            assert any(rest.lstrip().startswith(text) for text in said), key
            assert rest.endswith(f" {reading.unit:<5} {reading.label}"), key

        asked.clear()
        answer[0] = b"<html>no forecast today</html>"
        done = _run(tmp_path, "sensors", **env)
        assert done.returncode == 0, done.stderr
        assert len(asked) == 1 and "weather." not in done.stdout
        assert "weather update failed" in done.stderr
    finally:
        server.shutdown()
        server.server_close()


def test_the_weather_comes_from_openweathermap_with_the_key(tmp_path: Path) -> None:
    """`provider = "openweathermap"` with a key: OpenWeatherMap (here a server of the test's
    own) is asked for the place with it. A key without One Call 3.0 gets the free plan's present
    weather and 3-hour forecast, read into the same readings as Open-Meteo's (km/h from m/s, the
    WMO code of its condition, the hours between its steps, the days it holds whole); a key with
    it gets One Call's, its rain of the next hour by the minute too. A key it does not take is
    said, and so is a provider with no key; the key is in nothing the program writes."""
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

    key = "0123456789abcdef0123456789abcdef"
    now = int(time.time())
    step = 3 * 3600
    first = (now // step + 1) * step  # the forecast's steps, as the free plan's fall
    day = now - now % 86400
    current = {"main": {"temp": 18.46, "feels_like": 17.2, "humidity": 70},
               "wind": {"speed": 3.5}, "weather": [{"id": 501, "icon": "10d"}],
               "timezone": 0, "dt": now}  # fmt: skip
    forecast = {"city": {"timezone": 0, "sunrise": day + 6 * 3600, "sunset": day + 18 * 3600},
                "list": [{"dt": first + n * step, "main": {"temp": 10 + n % 8},
                          "weather": [{"id": 800 if n % 2 else 601}], "pop": n % 5 / 10,
                          "sys": {"pod": "d"}} for n in range(40)]}  # fmt: skip
    hour = now - now % 3600
    onecall = {"timezone_offset": 0,
               "current": {"temp": 5.04, "feels_like": 2, "humidity": 90, "wind_speed": 10,
                           "weather": [{"id": 300, "icon": "09n"}]},
               "minutely": [{"dt": now - now % 60 + 60 * m, "precipitation": 0 if m < 20 else 3}
                            for m in range(60)],
               "hourly": [{"dt": hour + 3600 * h, "temp": h, "pop": 0.5,
                           "weather": [{"id": 802, "icon": "02d"}], "rain": {"1h": 1}}
                          for h in range(48)],
               "daily": [{"dt": day + 12 * 3600 + 86400 * d, "temp": {"min": d, "max": 10 + d},
                          "pop": 0.2, "weather": [{"id": 804}]} for d in range(8)]}  # fmt: skip
    asked: list[str] = []
    answers: dict[str, tuple[int, Any]] = {}

    class OpenWeatherMap(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            asked.append(self.path)
            status, data = answers.get(self.path.split("?")[0], (404, {}))
            body = json.dumps(data).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args: Any) -> None:
            pass

    def readings(done: subprocess.CompletedProcess[str]) -> dict[str, str]:
        return {line[:40].strip(): line[41:].strip()
                for line in done.stdout.splitlines() if line.startswith("weather.")}  # fmt: skip

    refused = {"cod": 401, "message": "Invalid API key."}
    server = ThreadingHTTPServer(("127.0.0.1", 0), OpenWeatherMap)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        config = ('language = "en"\n[sensors]\nproviders = ["nope"]\n[weather]\nenabled = true\n'
                  'latitude = 35.68\nlongitude = 139.76\n'
                  'provider = "openweathermap"\n')  # fmt: skip
        (tmp_path / "config.toml").write_text(config + f'api_key = "{key}"\n', encoding="utf-8")
        base = f"http://127.0.0.1:{server.server_address[1]}/data"
        env = {"LP_OPENWEATHERMAP_URL": base, "NO_PROXY": "127.0.0.1", "no_proxy": "127.0.0.1"}

        # the free plan: One Call refused, the present weather and the forecast in 3-hour steps
        answers.update({"/data/3.0/onecall": (401, refused), "/data/2.5/weather": (200, current),
                        "/data/2.5/forecast": (200, forecast)})  # fmt: skip
        done = _run(tmp_path, "sensors", **env)
        assert done.returncode == 0, done.stderr
        assert [path.split("?")[0] for path in asked] == [
            "/data/3.0/onecall", "/data/2.5/weather", "/data/2.5/forecast"]  # fmt: skip
        assert all("lat=35.68&lon=139.76&units=metric" in path and f"appid={key}" in path
                   for path in asked)  # fmt: skip
        ours = readings(done)
        temperature, wind = ours["weather.temperature"], ours["weather.wind_speed"]
        assert temperature.startswith("18.5") and "°C" in temperature
        assert wind.startswith("12.6") and "km/h" in wind
        assert ours["weather.code"].startswith("63")
        assert ours["weather.description"].startswith("Rain")
        assert ours["weather.is_day"].startswith("1")
        assert {"weather.hour.1.temperature", "weather.hour.1.time", "weather.day.0.high",
                "weather.day.1.high", "weather.day.3.low",
                "weather.day.1.name"} <= set(ours)  # fmt: skip
        assert not any(name.startswith("weather.rain.") for name in ours)  # (not in 3-hour steps)
        assert "free plan" in done.stderr
        assert key not in done.stdout + done.stderr

        # One Call 3.0: its answer, the rain of the next hour by the minute
        asked.clear()
        answers["/data/3.0/onecall"] = (200, onecall)
        done = _run(tmp_path, "sensors", **env)
        assert done.returncode == 0, done.stderr
        assert [path.split("?")[0] for path in asked] == ["/data/3.0/onecall"]
        ours = readings(done)
        assert ours["weather.temperature"].startswith("5.0")
        assert ours["weather.wind_speed"].startswith("36.0")
        assert ours["weather.description"].startswith("Light drizzle")
        assert ours["weather.is_day"].startswith("0")
        assert ours["weather.rain.text"].startswith(("Rain in", "Rain for"))
        assert {"weather.hour.24.temperature", "weather.day.6.high"} <= set(ours)
        assert key not in done.stdout + done.stderr

        # a key it does not take
        asked.clear()
        answers.update({"/data/3.0/onecall": (401, refused), "/data/2.5/weather": (401, refused)})
        done = _run(tmp_path, "sensors", **env)
        assert done.returncode == 0, done.stderr
        assert "weather." not in done.stdout
        assert "does not take the API key (HTTP 401" in done.stderr
        assert key not in done.stdout + done.stderr

        # no key: nothing asked, and said why
        asked.clear()
        (tmp_path / "config.toml").write_text(config, encoding="utf-8")
        done = _run(tmp_path, "sensors", **env)
        assert done.returncode == 0, done.stderr
        assert asked == [] and "weather." not in done.stdout
        assert "OpenWeatherMap needs your API key" in done.stderr
    finally:
        server.shutdown()
        server.server_close()


def test_home_assistant_and_json_sources_are_asked_and_read(tmp_path: Path) -> None:
    """`homeassistant` and `json` among the sources: Home Assistant's states are asked for
    with the token, each JSON source at its address (with its headers) or in its file; the
    readings are those sensors/homeassistant.py and sensors/json_source.py make of the
    answers, and a source that cannot be is said."""
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

    states = [
        {"entity_id": "sensor.living_room", "state": "21.5",
         "attributes": {"friendly_name": "Living room", "unit_of_measurement": "°C"}},
        {"entity_id": "binary_sensor.door", "state": "on", "attributes": {}},
        {"entity_id": "climate.hall", "state": "heat",
         "attributes": {"friendly_name": "Hall", "current_temperature": 19.5, "min_temp": 7,
                        "preset": "eco"}},
        {"entity_id": "light.kitchen", "state": "off", "attributes": {"brightness": 0}},
    ]  # fmt: skip
    nas = {"cpu": {"total": 12.5, "cores": [1, 2]}, "sensors": [{"value": 1}, {"value": 48}],
           "host": "nas", "up": True}  # fmt: skip
    values = {"power": 230, "note": "fine", "deep": {"a": {"b": {"c": 1}}}}
    asked: list[tuple[str, str, str]] = []

    class Answers(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            headers = self.headers
            asked.append((self.path, headers.get("Authorization", ""), headers.get("X-Key", "")))
            body = json.dumps(states if self.path == "/api/states" else nas).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args: Any) -> None:
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Answers)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        base = f"http://127.0.0.1:{server.server_address[1]}"
        file = tmp_path / "values.json"
        file.write_bytes(b"\xef\xbb\xbf" + json.dumps(values).encode())
        entries = [
            {"name": "nas", "url": f"{base}/nas", "headers": {"X-Key": "abc"},
             "fields": {"cpu": "cpu.total", "temp": "sensors[1].value", "host": "host",
                        "gone": "nothing.here"},
             "units": {"cpu": "%", "temp": "°C", "host": "?"}},
            {"name": "My file", "file": file.as_posix()},
            {"name": "bad", "url": "ftp://nope"},
        ]  # fmt: skip

        def toml(value: Any) -> str:
            if isinstance(value, str):
                return json.dumps(value)
            return (
                "{ "
                + ", ".join(f"{json.dumps(k)} = {json.dumps(v)}" for k, v in value.items())
                + " }"
            )

        tables = "".join(
            "[[sensors.json.sources]]\n"
            + "".join(f"{key} = {toml(value)}\n" for key, value in entry.items())
            for entry in entries
        )
        (tmp_path / "config.toml").write_text(
            '[sensors]\nproviders = ["homeassistant", "json"]\n'
            f'[sensors.homeassistant]\nurl = "{base}/"\ntoken = "secret-token"\n'
            'entities = ["sensor.*", "climate.*"]\n'
            f"[sensors.json]\nupdate_s = 5\n{tables}",
            encoding="utf-8",
        )
        done = _run(tmp_path, "sensors", NO_PROXY="127.0.0.1", no_proxy="127.0.0.1")
        assert done.returncode == 0, done.stderr
        assert sorted(set(asked)) == [("/api/states", "Bearer secret-token", ""),
                                      ("/nas", "", "abc")]  # fmt: skip
        wanted = _kept_readings(golden.told("wanted"))  # (of the states and the two answers)
        listed = [line for line in done.stdout.splitlines() if line.startswith(("ha.", "json."))]
        ours = {line[:40].strip(): line[41:] for line in listed}
        assert sorted(ours) == sorted(wanted) and len(ours) == 9
        for key, rest in ours.items():  # (the value, its unit, its label)
            reading = wanted[key]
            value = reading.value
            text = f"{value:.2f}" if isinstance(value, float) else str(value)
            assert rest.lstrip().startswith(text), key
            assert rest.endswith(f" {reading.unit:<5} {reading.label}"), key
        assert "json: json source 'bad': the url must start with http://" in done.stderr

        (tmp_path / "config.toml").write_text(
            '[sensors]\nproviders = ["homeassistant", "json"]\n'
            '[sensors.homeassistant]\npoll_seconds = "often"\n[sensors.json]\nsources = [5]\n',
            encoding="utf-8",
        )
        done = _run(tmp_path, "sensors", NO_PROXY="127.0.0.1", no_proxy="127.0.0.1")
        assert done.returncode == 0, done.stderr
        assert "ha." not in done.stdout and "json." not in done.stdout
        assert 'sensor source "homeassistant" not started' in done.stderr
        assert "json: sources[1] is no table, left out" in done.stderr
    finally:
        server.shutdown()
        server.server_close()


def test_a_ups_is_asked_of_upsd(tmp_path: Path) -> None:
    """`nut` among the sources: upsd (here one of the test's own) is asked as sensors/nut.py
    asks it, with the user's name where one is set and for the first UPS where none is
    named; the readings are Python's, and a server that is not there is said."""
    import socketserver

    variables = {"battery.charge": "87", "battery.runtime": "1530", "ups.load": "23",
                 "ups.realpower.nominal": "405", "input.voltage": "231.5",
                 "ups.status": "OB DISCHRG", "ups.model": 'Back-UPS "ES" 700G'}  # fmt: skip
    heard: list[str] = []

    class Upsd(socketserver.StreamRequestHandler):
        def handle(self) -> None:
            for raw in self.rfile:
                line = raw.decode().rstrip("\n")
                heard.append(line)
                if line.startswith(("USERNAME ", "PASSWORD ")):
                    answer = "OK\n"
                elif line == "LIST UPS":
                    answer = 'BEGIN LIST UPS\nUPS desk "The desk\'s UPS"\nEND LIST UPS\n'
                elif line == "LIST VAR desk":
                    rows = "".join('VAR desk {} "{}"\n'.format(name, value.replace('"', '\\"'))
                                   for name, value in variables.items())  # fmt: skip
                    answer = f"BEGIN LIST VAR desk\n{rows}END LIST VAR desk\n"
                elif line == "LOGOUT":
                    answer = "OK Goodbye\n"
                else:
                    answer = "ERR UNKNOWN-UPS\n"
                self.wfile.write(answer.encode())

    server = socketserver.ThreadingTCPServer(("127.0.0.1", 0), Upsd)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        port = server.server_address[1]

        def said_goodbye() -> None:
            """Waits until the server has heard a talk to its end."""
            until = time.monotonic() + 5
            while "LOGOUT" not in heard and time.monotonic() < until:
                time.sleep(0.01)

        # (what the Python app's source asked this upsd, line by line, and read of it)
        asked, wanted = golden.told("asked")
        wanted = _kept_readings(wanted)
        heard.clear()
        (tmp_path / "config.toml").write_text(
            f'[sensors]\nproviders = ["nut"]\n[sensors.nut]\nport = {port}\n'
            'username = "panel"\npassword = "pw"\n',
            encoding="utf-8",
        )
        done = _run(tmp_path, "sensors")
        assert done.returncode == 0, done.stderr
        said_goodbye()
        assert heard[: len(asked)] == asked and asked[0] == "USERNAME panel"
        ours = {line[:40].strip(): line[41:]
                for line in done.stdout.splitlines() if line.startswith("ups.")}  # fmt: skip
        assert list(ours) == sorted(wanted) and len(ours) == 7
        for key, rest in ours.items():  # (the value, its unit, its label)
            reading = wanted[key]
            value = reading.value
            text = f"{value:.2f}" if isinstance(value, float) else str(value)
            assert rest.lstrip().startswith(text), key
            assert rest.endswith(f" {reading.unit:<5} {reading.label}"), key

        heard.clear()
        (tmp_path / "config.toml").write_text(
            f'[sensors]\nproviders = ["nut"]\n[sensors.nut]\nport = {port}\nups = "attic"\n',
            encoding="utf-8",
        )
        done = _run(tmp_path, "sensors")
        assert done.returncode == 0, done.stderr
        said_goodbye()
        assert heard[:2] == ["LIST VAR attic", "LOGOUT"] and "ups." not in done.stdout
        assert f"nut: 127.0.0.1:{port} does not answer: UNKNOWN-UPS" in done.stderr
    finally:
        server.shutdown()
        server.server_close()


def _mqtt_text(value: bytes) -> bytes:
    """A text as MQTT sends one: its length in two bytes, then its bytes."""
    return len(value).to_bytes(2, "big") + value


@contextlib.contextmanager
def _mqtt_broker(
    messages: list[tuple[str, bytes]], heard: list[bytes], refuse: list[bool] | None = None
) -> Iterator[int]:
    """A broker of the test's own, on the port it gives: it greets each client (or, while
    ``refuse[0]``, refuses it), takes its two subscriptions, sends it ``messages`` in two
    pieces and its SUBACKs, and holds on until the client leaves. ``heard``: the clients'
    packets."""
    refuse = refuse or [False]

    def packet(first: int, body: bytes) -> bytes:
        length, size = b"", len(body)
        while True:
            size, low = divmod(size, 128)
            length += bytes([low | (0x80 if size else 0)])
            if not size:
                return bytes([first]) + length + body

    listener = socket.create_server(("127.0.0.1", 0))
    listener.settimeout(0.2)
    done_serving = threading.Event()

    def packets_of(stream: socket.socket, count: int) -> None:
        """Reads `count` packets from the client into `heard`."""
        for _ in range(count):
            first = stream.recv(1)
            size, shift = 0, 0
            while True:
                byte = stream.recv(1)[0]
                size |= (byte & 0x7F) << shift
                shift += 7
                if not byte & 0x80:
                    break
            body = b""
            while len(body) < size:
                body += stream.recv(size - len(body))
            heard.append(first + body)

    def serve() -> None:
        while not done_serving.is_set():
            try:
                stream, _ = listener.accept()
            except TimeoutError:
                continue
            except OSError:
                return  # (the test is over: the listener is closed)
            with stream:
                stream.settimeout(10)
                try:
                    packets_of(stream, 1)
                    if refuse[0]:
                        stream.sendall(b"\x20\x02\x00\x05")
                        continue
                    stream.sendall(b"\x20\x02\x00\x00")
                    packets_of(stream, 2)
                    sent = b"".join(packet(0x30, _mqtt_text(topic.encode()) + payload)
                                    for topic, payload in messages)  # fmt: skip
                    stream.sendall(sent[:7])
                    time.sleep(0.05)
                    stream.sendall(sent[7:] + b"\x90\x03\x00\x01\x00\x90\x03\x00\x02\x00")
                    while stream.recv(64):  # (until the client leaves)
                        pass
                except (OSError, IndexError):
                    pass

    broker = threading.Thread(target=serve, daemon=True)
    broker.start()
    try:
        yield listener.getsockname()[1]
    finally:
        done_serving.set()
        broker.join(5)
        listener.close()


def _mqtt_listed(stdout: str) -> dict[str, str]:
    """The `mqtt.` readings `libre-panel sensors` listed: by key, the value, its unit and its
    label."""
    return {line[:40].strip(): line[41:] for line in stdout.splitlines()
            if line.startswith("mqtt.")}  # fmt: skip


def test_mqtt_messages_come_from_a_broker(tmp_path: Path) -> None:
    """`mqtt` among the sources: the broker (here one of the test's own) is greeted as MQTT
    3.1.1 asks, with the user's name, and the topics are subscribed; its messages, in
    pieces and long ones too, become the readings sensors/mqtt.py makes of them. A broker
    that refuses is said."""
    messages = [("home/kitchen/temperature", b"21.5"), ("home/hall/temperature", b" 19 "),
                ("zigbee2mqtt/plug", b'{"power": 12.5, "state": "ON", "note": "' + b"x" * 200
                 + b'"}'), ("home/kitchen/light", b"on")]  # fmt: skip
    heard: list[bytes] = []
    refuse = [False]
    with _mqtt_broker(messages, heard, refuse) as port:
        (tmp_path / "config.toml").write_text(
            f'[sensors]\nproviders = ["mqtt"]\n[sensors.mqtt]\nhost = "127.0.0.1"\nport = {port}\n'
            'username = "panel"\npassword = "pw"\n'
            'topics = ["home/+/temperature", "zigbee2mqtt/#"]\n'
            'units = { "home/+/temperature" = "°C", "zigbee2mqtt/#" = "W" }\n',
            encoding="utf-8",
        )
        done = _run(tmp_path, "sensors")
        assert done.returncode == 0, done.stderr
        connect, first, second = heard[:3]
        assert connect[:11] == b"\x10" + _mqtt_text(b"MQTT") + b"\x04\xc2\x00\x3c"
        assert connect.endswith(_mqtt_text(b"panel") + _mqtt_text(b"pw"))
        assert b"libre-panel-" in connect
        assert first == b"\x82\x00\x01" + _mqtt_text(b"home/+/temperature") + b"\x00"
        assert second == b"\x82\x00\x02" + _mqtt_text(b"zigbee2mqtt/#") + b"\x00"
        wanted = _kept_readings(golden.told("wanted"))  # (of the messages, with the units)
        ours = _mqtt_listed(done.stdout)
        assert list(ours) == sorted(wanted) and len(ours) == 6
        for key, rest in ours.items():  # (the value, its unit, its label)
            reading = wanted[key]
            value = reading.value
            said = f"{value:.2f}" if isinstance(value, float) else str(value)
            assert rest.lstrip().startswith(said), key
            assert rest.endswith(f" {reading.unit:<5} {reading.label}"), key

        refuse[0] = True
        done = _run(tmp_path, "sensors")
        assert done.returncode == 0, done.stderr
        assert "mqtt." not in done.stdout
        assert f"MQTT: 127.0.0.1:{port}: the broker refused the connection (5)" in done.stderr


def test_the_readings_of_several_mqtt_brokers_come_together_a_prefix_keeping_them_apart(
    tmp_path: Path,
) -> None:
    """`[[sensors.mqtt.brokers]]` after `[sensors.mqtt]`: each broker is spoken to on its own
    connection and their readings come together, those of a broker with a `prefix` named
    `mqtt.<prefix>.`, its `units` matching its own topics. Two brokers without a prefix that
    give a reading of the same name: the first in config.toml has it, whichever spoke last."""
    topics = 'topics = ["home/+/temperature", "zigbee2mqtt/#"]\n'
    home = [("home/kitchen/temperature", b"21.5"), ("zigbee2mqtt/plug", b'{"power": 12.5}')]
    nas = [("zigbee2mqtt/plug", b'{"power": 3}'), ("home/kitchen/temperature", b"19"),
           ("home/hall/temperature", b"18")]  # fmt: skip
    heard_home: list[bytes] = []
    heard_nas: list[bytes] = []
    with _mqtt_broker(home, heard_home) as first, _mqtt_broker(nas, heard_nas) as second:

        def run_with(prefix: str) -> dict[str, str]:
            (tmp_path / "config.toml").write_text(
                f'[sensors]\nproviders = ["mqtt"]\n[sensors.mqtt]\nhost = "127.0.0.1"\n'
                f'port = {first}\n{topics}units = {{ "zigbee2mqtt/#" = "W" }}\n'
                f'[[sensors.mqtt.brokers]]\nhost = "127.0.0.1"\nport = {second}\n{topics}'
                f'units = {{ "home/+/temperature" = "°C" }}\n{prefix}',
                encoding="utf-8",
            )
            done = _run(tmp_path, "sensors")
            assert done.returncode == 0, done.stderr
            assert "MQTT" not in done.stderr, done.stderr
            return {key: " ".join(rest.split()) for key, rest in _mqtt_listed(done.stdout).items()}

        assert run_with('prefix = "nas"\n') == {
            "mqtt.home.kitchen.temperature": "21.50 home/kitchen/temperature",
            "mqtt.nas.home.hall.temperature": "18.00 °C home/hall/temperature",
            "mqtt.nas.home.kitchen.temperature": "19.00 °C home/kitchen/temperature",
            "mqtt.nas.zigbee2mqtt.plug.power": "3.00 zigbee2mqtt/plug power",
            "mqtt.zigbee2mqtt.plug.power": "12.50 W zigbee2mqtt/plug power",
        }
        # (each broker greeted on a connection of its own)
        assert heard_home[0][:1] == heard_nas[0][:1] == b"\x10"
        assert run_with("") == {
            "mqtt.home.hall.temperature": "18.00 °C home/hall/temperature",
            "mqtt.home.kitchen.temperature": "21.50 home/kitchen/temperature",
            "mqtt.zigbee2mqtt.plug.power": "12.50 W zigbee2mqtt/plug power",
        }


def test_an_mqtt_broker_that_is_down_or_wrong_takes_nothing_from_the_others(
    tmp_path: Path,
) -> None:
    """Of several brokers, one where nothing listens is said by its place and its prefix, one
    with a wrong value in config.toml is left out and said by its host; the first broker's
    readings come all the same."""
    with socket.create_server(("127.0.0.1", 0)) as closed:
        down = closed.getsockname()[1]  # (a port where nothing listens, once it is closed)
    heard: list[bytes] = []
    with _mqtt_broker([("home/kitchen/temperature", b"21.5")], heard) as port:
        (tmp_path / "config.toml").write_text(
            f'[sensors]\nproviders = ["mqtt"]\n[sensors.mqtt]\nhost = "127.0.0.1"\n'
            f'port = {port}\ntopics = ["home/#", "x"]\n'
            f'[[sensors.mqtt.brokers]]\nhost = "127.0.0.1"\nport = {down}\nprefix = "nas"\n'
            'topics = ["nas/#"]\n'
            '[[sensors.mqtt.brokers]]\nhost = "10.8.0.5"\nport = "x"\ntopics = ["nas/#"]\n',
            encoding="utf-8",
        )
        done = _run(tmp_path, "sensors")
    assert done.returncode == 0, done.stderr
    assert list(_mqtt_listed(done.stdout)) == ["mqtt.home.kitchen.temperature"]
    assert f"libre-panel: MQTT: 127.0.0.1:{down} (nas): " in done.stderr
    assert (
        'libre-panel: sensor source "mqtt": the broker 10.8.0.5 not started: port is no port'
        in done.stderr
    )


def test_the_next_events_come_from_calendars(tmp_path: Path) -> None:
    """`calendar` among the sources: an .ics file and an address (webcal:// asked as
    https:// would be; here a server of the test's own) give the next events as the crate
    reads them (whose events and readings test_rust_sensors.py holds against
    sensors/calendar.py's); a calendar that is not there is said by its number, not by its
    address."""
    from datetime import UTC, datetime, timedelta
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

    from libre_panel import i18n

    def event(title: str, start: datetime, rule: str = "") -> str:
        lines = ["BEGIN:VEVENT", f"UID:{title}", f"SUMMARY:{title}",
                 f"DTSTART:{start.strftime('%Y%m%dT%H%M%SZ')}", "DURATION:PT1H"]  # fmt: skip
        return "\r\n".join(lines + ([f"RRULE:{rule}"] if rule else []) + ["END:VEVENT"])

    start = datetime.now(UTC).replace(second=0, microsecond=0)
    work = "\r\n".join(["BEGIN:VCALENDAR", "X-WR-CALNAME:Work",
                        event("Stand-up", start + timedelta(hours=3), "FREQ=DAILY;COUNT=3"),
                        event("Review", start - timedelta(minutes=20)),
                        "END:VCALENDAR"])  # fmt: skip
    home = "\r\n".join(["BEGIN:VCALENDAR", event("Dentist", start + timedelta(days=2)),
                        "BEGIN:VEVENT", "SUMMARY:Holiday", "LOCATION:Sea",
                        f"DTSTART;VALUE=DATE:{(start + timedelta(days=4)).strftime('%Y%m%d')}",
                        "END:VEVENT", "END:VCALENDAR"])  # fmt: skip
    asked: list[str] = []

    class Calendars(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            asked.append(self.path)
            body = home.encode() if self.path == "/secret/home.ics" else b"gone"
            self.send_response(200 if self.path == "/secret/home.ics" else 404)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args: Any) -> None:
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Calendars)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        base = f"http://127.0.0.1:{server.server_address[1]}"
        file = tmp_path / "work.ics"
        file.write_text(work, encoding="utf-8")
        (tmp_path / "config.toml").write_text(
            '[sensors]\nproviders = ["calendar"]\n[sensors.calendar]\ndays = 7\n'
            f'sources = ["{file.as_posix()}", "{base}/secret/home.ics",\n'
            f'           "{base}/secret/gone.ics"]\n',
            encoding="utf-8",
        )
        before = datetime.now()
        done = _run(tmp_path, "sensors", NO_PROXY="127.0.0.1", no_proxy="127.0.0.1")
        after = datetime.now()
        assert done.returncode == 0, done.stderr
        assert sorted(set(asked)) == ["/secret/gone.ics", "/secret/home.ics"]
        assert "calendar 3 not loaded: the server's answer 404" in done.stderr
        assert "secret" not in done.stderr
        listed = [line for line in done.stdout.splitlines() if line.startswith("calendar.")]
        ours = {line[:40].strip(): line[41:] for line in listed}
        moments = [[now.year, now.month, now.day, now.hour, now.minute, now.second,
                    now.microsecond] for now in (before, after)]  # fmt: skip
        [made] = run([{"op": "calendar", "locale": str(i18n.LOCALE_DIR), "language": "en",
                       "cases": [[[work, home], now, 7, ""] for now in moments]}])  # fmt: skip
        wanted = [_checked_readings(case["readings"]) for case in made["cases"]]
        assert sorted(ours) in [sorted(readings) for readings in wanted]
        assert ours["calendar.events"].lstrip().startswith("6.00")
        assert ours["calendar.1.title"].lstrip().startswith("Review")
        assert "calendar.1.now" in ours and "calendar.6.location" in ours
        for key, rest in ours.items():  # (the value, its unit, its label)
            said = [f"{r.value:.2f}" if isinstance(r.value, float) else str(r.value)
                    for r in (readings[key] for readings in wanted)]  # fmt: skip
            if not key.endswith(".minutes"):  # (they pass)
                assert any(rest.lstrip().startswith(text) for text in said), key
            reading = wanted[0][key]
            assert rest.endswith(f" {reading.unit:<5} {reading.label}"), key
    finally:
        server.shutdown()
        server.server_close()


@pytest.mark.skipif(os.name != "nt", reason="a memory shared by its name is Windows'")
def test_a_games_frames_come_from_the_memory_rtss_shares(tmp_path: Path) -> None:
    """`rtss` among the sources: the memory of the name `[sensors.rtss] mapping` gives (here
    one the test shares as RTSS does) is opened and read while something shows game.*; the
    program whose entry goes on is the game, its last frame's time the frame time."""
    import mmap
    import struct

    def memory(time1: int) -> bytes:
        entry = struct.pack("<I260s5I", 4242, b"C:\\Games\\Witcher 3\\bin\\witcher3.exe", 0,
                            time1 - 1000, time1, 100, 10_000)  # fmt: skip
        idle = struct.pack("<I260s5I", 77, b"C:\\Windows\\idle.exe", 0, 5, 6, 1, 50_000)
        header = struct.pack("<5I", 0x52545353, 0x00020007, 300, 32, 3) + b"\0" * 12
        return header + entry.ljust(300, b"\0") + b"\0" * 300 + idle.ljust(300, b"\0")

    name = f"LibrePanelTestRTSS{os.getpid()}"
    shared = mmap.mmap(-1, 4096, tagname=name)
    first = memory(1000)
    shared[: len(first)] = first
    (tmp_path / "config.toml").write_text(
        f'[sensors]\nproviders = ["rtss"]\n[sensors.rtss]\nmapping = "{name}"\n', encoding="utf-8"
    )
    stop = threading.Event()

    def game() -> None:
        time1 = 1000
        while not stop.wait(0.02):
            time1 += 20
            shared[: len(first)] = memory(time1)

    writer = threading.Thread(target=game)
    writer.start()
    try:
        done = _run(tmp_path, "sensors", LP_SENSORS_WANT="game.fps")
    finally:
        stop.set()
        writer.join()
        shared.close()
    assert done.returncode == 0, done.stderr
    ours = {line[:40].strip(): (line[41:55].strip(), line[56:61].strip(), line[62:])
            for line in _lines(done)}  # fmt: skip
    assert ours["game.app"][0].startswith("witcher3")
    assert ours["game.frametime"][:2] == ("10.00", "ms")
    assert ours["game.fps"] == ("100.00", "fps", "Frames per second")
    assert "rtss: reading RivaTuner's frame rates" in done.stderr


def test_the_loop_shows_what_a_service_asks_for(tmp_path: Path) -> None:
    """A service (here one that follows the test's script) through its host: a theme of its
    own for a while, a mode with the page config.toml has for it, a message; the switches
    fade as `[transitions]` says, and the panel is back at config.toml's theme after each."""
    for name, colour in (("red", "#DC1E1E"), ("blue", "#1E1EDC")):
        folder = tmp_path / "themes" / name
        folder.mkdir(parents=True)
        theme = {"format": "libre-panel-theme/1", "name": name.title(),
                 "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                             "height": 480},
                 "palette": {"bg": colour}, "font": "builtin:Barlow-Medium",
                 "background": {"color": "@bg", "image": None}, "refresh_ms": 1000,
                 "widgets": []}  # fmt: skip
        (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        'theme = "red"\nfps = 20\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = []\n[services]\nenabled = ["nope"]\n'
        '[transitions]\ndefault = "fade"\nspeed = "slow"\ngame = "fade"\n'
        '[modes.game]\ntheme = "blue"\n',
        encoding="utf-8",
    )
    script = tmp_path / "script.json"
    script.write_text(json.dumps([
        [0.8, "theme", "blue", None, 0, "*"],
        [3.0, "theme", None],
        [5.0, "mode", "game", None],
        [7.0, "mode", None],
        [9.0, "notify", "Hello panel", "", 0, 30],
    ]), encoding="utf-8")  # fmt: skip
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), "LP_HOST_SCRIPT": str(script)}  # fmt: skip
    seen: list[tuple[int, int, int]] = []
    last: list[Image.Image] = []
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        try:
            until = time.monotonic() + 11
            while time.monotonic() < until:
                try:
                    with Image.open(tmp_path / "panel.png") as frame:
                        picture = frame.convert("RGB")
                    seen.append(picture.getpixel((400, 240)))
                    last[:] = [picture]
                except (OSError, SyntaxError, ValueError):
                    pass  # (not there yet, or being put in its place)
                time.sleep(0.02)
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    wanted = ["theme red", "service script: shows theme 'blue'", "theme blue",
              "service script: restores the theme", "theme red", "mode: game", "theme blue",
              "mode: normal", "theme red"]  # fmt: skip
    lines = [line.removeprefix("libre-panel: ") for line in said.splitlines()]
    assert [line for line in lines if line in wanted] == wanted, said
    assert "service 'nope': not installed" in said and "failed" not in said
    red, blue = (220, 30, 30), (30, 30, 220)
    assert red in seen and blue in seen
    # between them, the fades: both colours mixed
    mixed = [c for c in seen if 60 < c[0] < 190 and 60 < c[2] < 190 and abs(c[1] - 30) < 3]
    assert len(set(mixed)) >= 3, sorted(set(seen))
    # the message on the theme's ground at the end
    [picture] = last
    data, ground = picture.tobytes(), bytes(red)
    other = sum(1 for at in range(0, len(data), 3) if data[at : at + 3] != ground)
    assert 500 < other < 800 * 480 // 2, other


def test_a_panel_beside_the_first_shows_its_companion_on_the_first_panels_readings(
    tmp_path: Path,
) -> None:
    """A panel of [[panels]] runs in a loop of its own beside the first panel's: the companion
    of the theme the first panel shows, while the first shows its pair version (without what
    the companion shows), as app.py picks them; taken out of config.toml, its loop ends and
    the first panel's theme is whole again."""
    from libre_panel.devices.models import find_model

    head = 'theme = "lumen"\nfps = 2\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
    head += 'model = "turing-9.2-usb"\n[sensors]\nproviders = []\n'
    beside = '[[panels]]\ntheme = "lumen-companion"\ndriver = "virtual"\noutput = "beside.png"\n'
    beside += 'model = "turing-5"\n'
    config = tmp_path / "config.toml"
    config.write_text(head + beside, encoding="utf-8")
    size, beside_size = (find_model(name).size("landscape") for name in
                         ("turing-9.2-usb", "turing-5"))  # fmt: skip
    # (the versions of Lumen the Python app picked: for the panel alone, for it with one
    # beside it, and the companion's for the other)
    alone, paired, companion = golden.told("versions")
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries()}  # fmt: skip
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        try:
            time.sleep(8)
            with Image.open(tmp_path / "beside.png") as frame:
                assert frame.size == beside_size
            config.write_text(head, encoding="utf-8")  # (taken out)
            time.sleep(13)
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    lines = [line.removeprefix("libre-panel: ") for line in said.splitlines()]
    first = [line for line in lines if line.startswith("theme ")]
    second = [line for line in lines if line.startswith("panel 2: theme ")]
    assert paired != alone and first[:2] == [f"theme {alone}", f"theme {paired}"], said
    assert first[-1] == f"theme {alone}", said  # (the pair held a while, then whole again)
    assert second == [f"panel 2: theme {companion}"], said
    assert "panel 2: showing on PNG file" in said and "did not stop in time" not in said


def _plain_theme(name: str, bg: str, fg: str, font: str) -> dict[str, Any]:
    """A theme of a ground and a word, in colours of its palette and a font of its own."""
    return {"format": "libre-panel-theme/1", "name": name,
            "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                        "height": 480},
            "palette": {"bg": bg, "fg": fg}, "font": font,
            "background": {"color": "@bg", "image": None}, "refresh_ms": 1000,
            "widgets": [{"type": "text", "id": "word", "x": 40, "y": 160, "text": "Look",
                         "font_size": 120, "color": "@fg"}]}  # fmt: skip


@draws
def test_a_panel_beside_the_first_in_its_look_takes_the_look_of_the_theme_the_first_shows(
    tmp_path: Path,
) -> None:
    """`same_look` (Settings → Panel, "Look as panel 1's"): the second panel shows its own
    theme in the look of the theme the first panel shows (versions.with_look: its colours,
    its background, its font), frame for frame what lp-check's with_look makes of the two;
    it follows when the first panel's theme changes and when that theme is saved anew
    (Design); off, its own look."""
    themes = tmp_path / "themes"
    plain = {"red": ("#DC1E1E", "#FFFFFF", "builtin:Barlow-Bold"),
             "green": ("#1EA03C", "#101010", "builtin:JetBrainsMono-Bold"),
             "lime": ("#9BE01E", "#202020", "builtin:JetBrainsMono-Bold"),
             "blue": ("#1E3CDC", "#FFD200", "builtin:Barlow-Regular")}  # fmt: skip
    for name, (bg, fg, font) in plain.items():
        (themes / name).mkdir(parents=True)
        theme = _plain_theme(name.title(), bg, fg, font)
        (themes / name / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    # what with_look makes of Blue in each look, as themes of their own, drawn alone
    case = {"op": "theme_versions", "user": str(themes), "builtin": str(BUILTIN_THEMES_DIR),
            "fonts_dir": str(DATA / "fonts"), "names": [], "sizes": [],
            "variants": [{"folder": str(themes / "blue"), "look": str(themes / look)}
                         for look in ("red", "green", "lime")]}  # fmt: skip
    [made] = run([case], checked=False)
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries()}  # fmt: skip
    expected = {}
    for look, variant in zip(("red", "green", "lime"), made["variants"], strict=True):
        (themes / f"blue-in-{look}").mkdir()
        (themes / f"blue-in-{look}" / "theme.json").write_text(variant["dict"], encoding="utf-8")
    for name in ("blue", "blue-in-red", "blue-in-green", "blue-in-lime"):
        out = tmp_path / f"{name}.png"
        done = _run(tmp_path, "render", "--theme", name, "--output", str(out))
        assert done.returncode == 0, done.stderr
        with Image.open(out) as frame:
            expected[name] = frame.convert("RGB").tobytes()
    assert len(set(expected.values())) == 4  # (four looks, told apart)

    head = 'theme = "{}"\nfps = 4\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
    head += 'model = "turing-5"\n[sensors]\nproviders = []\n'
    beside = '[[panels]]\ntheme = "blue"\nsame_look = {}\ndriver = "virtual"\n'
    beside += 'output = "beside.png"\nmodel = "turing-5"\n'
    config = tmp_path / "config.toml"
    config.write_text(head.format("red") + beside.format("true"), encoding="utf-8")

    def shows(name: str, within: float = 15) -> bool:
        until = time.monotonic() + within
        while time.monotonic() < until:
            try:
                with Image.open(tmp_path / "beside.png") as frame:
                    if frame.convert("RGB").tobytes() == expected[name]:
                        return True
            except (OSError, SyntaxError, ValueError):
                pass  # (not there yet, or being put in its place)
            time.sleep(0.1)
        return False

    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        try:
            assert shows("blue-in-red")
            config.write_text(head.format("green") + beside.format("true"), encoding="utf-8")
            assert shows("blue-in-green")  # (it follows the first panel's theme)
            lime = (themes / "lime" / "theme.json").read_text(encoding="utf-8")
            (themes / "green" / "theme.json").write_text(lime, encoding="utf-8")
            assert shows("blue-in-lime")  # (and that theme saved anew)
            config.write_text(head.format("green") + beside.format("false"), encoding="utf-8")
            assert shows("blue")
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert "panel 2: theme blue" in said and "own look" not in said, said


def test_the_timer_runs_and_says_when_its_time_is_up(tmp_path: Path) -> None:
    """`timer` among the services: started by its shortcut (here pressed by the test's
    script), it counts its minutes down and shows its notice on the panel when they are
    up."""
    folder = tmp_path / "themes" / "red"
    folder.mkdir(parents=True)
    theme = {"format": "libre-panel-theme/1", "name": "Red",
             "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                         "height": 480},
             "palette": {"bg": "#DC1E1E"}, "font": "builtin:Barlow-Medium",
             "background": {"color": "@bg", "image": None}, "refresh_ms": 1000,
             "widgets": []}  # fmt: skip
    (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        'theme = "red"\nfps = 10\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = []\n[services]\nenabled = ["timer"]\n'
        "[services.timer]\nminutes = 0.02\n",
        encoding="utf-8",
    )
    script = tmp_path / "script.json"
    script.write_text(json.dumps([[1.0, "shortcut", "timer"]]), encoding="utf-8")
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), "LP_HOST_SCRIPT": str(script)}  # fmt: skip
    ground = bytes((220, 30, 30))
    others: list[tuple[float, int]] = []
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        began = time.monotonic()
        try:
            while time.monotonic() < began + 5:
                try:
                    with Image.open(tmp_path / "panel.png") as frame:
                        data = frame.convert("RGB").tobytes()
                    other = sum(1 for at in range(0, len(data), 3) if data[at : at + 3] != ground)
                    others.append((time.monotonic() - began, other))
                except (OSError, SyntaxError, ValueError):
                    pass  # (not there yet, or being put in its place)
                time.sleep(0.05)
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert "service 'timer' started" in said, said
    # nothing but the theme's ground until its time is up, then the notice on it
    assert others and all(other == 0 for at, other in others if at < 1.5), others[:20]
    assert any(other > 500 for at, other in others if at > 2.0), others[-20:]


def test_power_is_counted_and_kept(tmp_path: Path) -> None:
    """`power` among the services: the watts another source reports (here the test's script)
    with the rest of the PC add up, sample after sample, to the energy of the day, which is
    kept in the service's folder when the program ends."""
    (tmp_path / "config.toml").write_text(
        'theme = "slate"\nfps = 2\nrefresh_ms = 200\n[device]\ndriver = "virtual"\n'
        'output = "panel.png"\n[sensors]\nproviders = []\n[services]\nenabled = ["power"]\n'
        "[services.power]\nrest_w = 3500\nprice = 0.3\n",
        encoding="utf-8",
    )
    script = tmp_path / "script.json"
    script.write_text(json.dumps([[0.0, "publish", "cpu.power", 100.0, "W", "CPU"]]),
                      encoding="utf-8")  # fmt: skip
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), "LP_HOST_SCRIPT": str(script)}  # fmt: skip
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        time.sleep(4)
        if os.name == "nt":
            program.terminate()
            program.communicate(timeout=30)
            pytest.skip("ended at once on Windows: the totals are kept every minute")
        program.send_signal(signal.SIGINT)
        said = program.communicate(timeout=30)[1]
    assert "service 'power' started" in said, said
    kept = json.loads((tmp_path / "plugins-data" / "power" / "power.json").read_text("utf-8"))
    assert kept["day"] == time.strftime("%Y-%m-%d") and kept["month"] == time.strftime("%Y-%m")
    # 3600 W for some three seconds: about a watt hour a second
    assert 1.5 < kept["today_wh"] < 4.5 and kept["month_wh"] == kept["today_wh"], kept


@pytest.mark.skipif(os.name == "nt", reason="stand-in programs written for the shell")
def test_ai_activity_comes_from_the_board_and_the_agents_programs(tmp_path: Path) -> None:
    """`agents` among the services: what an agent's status line and hooks say (here the
    test's script) and, while the theme shows `ai.*`, the plan's usage the programs on the
    PATH answer with: Claude Code asked headless with its own reports off, Codex's
    app-server asked for its limits."""
    folder = tmp_path / "themes" / "red"
    folder.mkdir(parents=True)

    def bar(row: int, sensor: str, colour: str) -> dict[str, object]:
        return {"type": "bar", "id": f"bar{row}", "x": 0, "y": row * 60, "w": 800, "h": 40,
                "sensor": sensor, "color": colour, "background": "#000000",
                "radius": 0}  # fmt: skip

    theme = {"format": "libre-panel-theme/1", "name": "Red",
             "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                         "height": 480},
             "palette": {"bg": "#DC1E1E"}, "font": "builtin:Barlow-Medium",
             "background": {"color": "@bg", "image": None}, "refresh_ms": 200,
             "widgets": [bar(0, "ai.claude.five_hour", "#00FF00"),
                         bar(1, "ai.codex.week", "#0000FF"),
                         bar(2, "ai.claude.context", "#FFFF00")]}  # fmt: skip
    (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        'theme = "red"\nfps = 10\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = []\n[services]\nenabled = ["agents"]\n',
        encoding="utf-8",
    )
    tools = tmp_path / "bin"
    tools.mkdir()
    usage = {"type": "control_response",
             "response": {"request_id": "libre-panel-usage", "subtype": "success",
                          "response": {"rate_limits_available": True, "rate_limits": {
                              "five_hour": {"utilization": 62.5,
                                            "resets_at": "2099-01-01T00:00:00Z"}}}}}  # fmt: skip
    limits = {"id": 2, "result": {"rateLimits": {"secondary": {
        "usedPercent": 40, "windowDurationMins": 10080, "resetsAt": 4070908800}}}}  # fmt: skip
    (tools / "claude").write_text(
        "#!/bin/sh\n"
        'if [ "$1" = "--version" ]; then echo "2.1.300 (Claude Code)"; exit 0; fi\n'
        f'echo "$@" > "{tmp_path}/claude.args"\n'
        'echo "$DISABLE_TELEMETRY-$CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC" '
        f'> "{tmp_path}/claude.env"\n'
        f'read line\necho "$line" > "{tmp_path}/claude.in"\n'
        """echo '{"type": "system", "subtype": "init"}'\n"""
        f"echo '{json.dumps(usage)}'\nsleep 20\n",
        encoding="utf-8",
    )
    (tools / "codex").write_text(
        "#!/bin/sh\n"
        f'echo "$@" > "{tmp_path}/codex.args"\n'
        "while read line; do\n"
        '  case "$line" in\n'
        """    *'"id": 1'*) echo '{"id": 1, "result": {}}';;\n"""
        f"""    *'"id": 2'*) echo '{json.dumps(limits)}';;\n"""
        """    *'"id": 3'*) echo '{"id": 3, "result": {"dailyUsageBuckets": []}}';;\n"""
        "  esac\ndone\n",
        encoding="utf-8",
    )
    for tool in ("claude", "codex"):
        (tools / tool).chmod(0o755)
    script = tmp_path / "script.json"
    script.write_text(json.dumps([
        [0.5, "status", "claude", {"session_id": "s", "context_window": {"used_percentage": 25}}],
        [0.6, "hook", "claude", {"hook_event_name": "PreToolUse", "session_id": "s"}],
    ]), encoding="utf-8")  # fmt: skip
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), "LP_HOST_SCRIPT": str(script),
           "PATH": f"{tools}{os.pathsep}{os.environ.get('PATH', '')}",
           "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "DISABLE_TELEMETRY": "0"}  # fmt: skip
    colours = {bytes((0, 255, 0)): 500, bytes((0, 0, 255)): 320, bytes((255, 255, 0)): 200}
    counts: dict[bytes, int] = {}
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        began = time.monotonic()
        try:
            while time.monotonic() < began + 20:
                try:
                    with Image.open(tmp_path / "panel.png") as frame:
                        data = frame.convert("RGB").tobytes()
                    dots = [data[at : at + 3] for at in range(0, len(data), 3)]
                    counts = {colour: dots.count(colour) for colour in colours}
                except (OSError, SyntaxError, ValueError):
                    pass  # (not there yet, or being put in its place)
                if counts and all(abs(counts[c] - columns * 40) <= 80
                                  for c, columns in colours.items()):  # fmt: skip
                    break
                time.sleep(0.1)
        finally:
            program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert "service 'agents' started" in said, said
    # each bar as long as its share: 62.5 % of the 5 hours, 40 % of the week, a quarter of
    # the context window
    assert {c: round(n / 40) for c, n in counts.items()} == colours, (counts, said)
    assert "AI activity: the first word from claude (statusLine)" in said, said
    assert (tmp_path / "claude.args").read_text() == (
        "--safe-mode --no-session-persistence -p --input-format stream-json --output-format "
        "stream-json --verbose\n"
    )
    assert json.loads((tmp_path / "claude.in").read_text()) == {
        "type": "control_request", "request_id": "libre-panel-usage",
        "request": {"subtype": "get_usage", "skip_behaviors": True}}  # fmt: skip
    # (its own reports off, and without the switch that would keep it from asking)
    assert (tmp_path / "claude.env").read_text() == "1-\n"
    assert (tmp_path / "codex.args").read_text() == "app-server\n"


def test_notices_say_the_volume_and_a_sensor_past_its_limit(tmp_path: Path) -> None:
    """`notices` among the services: the volume another source reports (here the test's
    script) is news when it moves, not at its first value; a sensor at its crit limit is a
    warning on the panel and the alarm in the log."""
    folder = tmp_path / "themes" / "red"
    folder.mkdir(parents=True)
    theme = {"format": "libre-panel-theme/1", "name": "Red",
             "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                         "height": 480},
             "palette": {"bg": "#DC1E1E"}, "font": "builtin:Barlow-Medium",
             "background": {"color": "@bg", "image": None}, "refresh_ms": 200,
             "widgets": []}  # fmt: skip
    (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        'theme = "red"\nfps = 10\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = []\n[services]\nenabled = ["notices"]\n'
        '[services.notices]\nwarnings = [{ key = "cpu.temp", crit = 90 }]\n',
        encoding="utf-8",
    )
    script = tmp_path / "script.json"
    script.write_text(json.dumps([
        [0.3, "publish", "audio.volume", 30.0, "%", "Volume"],
        [0.3, "publish", "cpu.temp", 60.0, "°C", "CPU"],
        [2.5, "publish", "audio.volume", 60.0, "%", "Volume"],
        [9.0, "publish", "cpu.temp", 95.0, "°C", "CPU"],
    ]), encoding="utf-8")  # fmt: skip
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), "LP_HOST_SCRIPT": str(script)}  # fmt: skip
    ground = bytes((220, 30, 30))
    others: list[tuple[float, int]] = []
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        began = time.monotonic()
        try:
            while time.monotonic() < began + 11.5:
                try:
                    with Image.open(tmp_path / "panel.png") as frame:
                        data = frame.convert("RGB").tobytes()
                    other = sum(1 for at in range(0, len(data), 3) if data[at : at + 3] != ground)
                    others.append((time.monotonic() - began, other))
                except (OSError, SyntaxError, ValueError):
                    pass  # (not there yet, or being put in its place)
                time.sleep(0.05)
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert "service 'notices' started" in said, said
    # the first volume is no news; the second is, for a while; then the warning
    assert others and all(other == 0 for at, other in others if at < 2.3), others[:40]
    assert any(other > 500 for at, other in others if 2.6 < at < 5.0), others
    assert any(other == 0 for at, other in others if 6.0 < at < 9.0), others
    assert any(other > 500 for at, other in others if at > 9.3), others[-40:]
    if os.name != "nt":  # (ended at once on Windows: what it said last may be lost)
        assert "alarm: CPU 95 °C" in said, said


@pytest.mark.skipif(os.name == "nt", reason="a stand-in game copied from the shell's sleep")
def test_game_mode_comes_with_a_game_and_goes_with_it(tmp_path: Path) -> None:
    """`game` among the services: a program from its list starts, and the panel shows the
    theme of `[modes.game]`; some seconds after it ended, config.toml's theme is back."""
    import shutil

    sleep = shutil.which("sleep")
    if sleep is None:
        pytest.skip("no sleep to stand in for a game")
    for name, colour in (("red", "#DC1E1E"), ("blue", "#1E1EDC")):
        folder = tmp_path / "themes" / name
        folder.mkdir(parents=True)
        theme = {"format": "libre-panel-theme/1", "name": name.title(),
                 "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                             "height": 480},
                 "palette": {"bg": colour}, "font": "builtin:Barlow-Medium",
                 "background": {"color": "@bg", "image": None}, "refresh_ms": 200,
                 "widgets": []}  # fmt: skip
        (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        'theme = "red"\nfps = 10\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = []\n[services]\nenabled = ["game"]\n'
        '[services.game]\nprograms = ["MyGame.bin = My Game"]\nsteam = false\n'
        "launchers = false\npoll_s = 0.3\nlinger_s = 1.0\nentrance = false\n"
        '[transitions]\ndefault = "cut"\n[modes.game]\ntheme = "blue"\n',
        encoding="utf-8",
    )
    stand_in = tmp_path / "MyGame.bin"
    shutil.copy(sleep, stand_in)
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries()}  # fmt: skip
    colours = {(220, 30, 30): "red", (30, 30, 220): "blue"}
    seen: list[tuple[float, str]] = []

    def look(began: float) -> str:
        try:
            with Image.open(tmp_path / "panel.png") as frame:
                counted = frame.convert("RGB").getcolors(1 << 16) or []
        except (OSError, SyntaxError, ValueError):
            return ""  # (not there yet, or being put in its place)
        most, colour = max(counted, default=(0, None))
        whole = most > 0.9 * sum(count for count, _ in counted)
        shown = colours.get(colour, "other") if whole else "other"
        seen.append((time.monotonic() - began, shown))
        return shown

    def wait_for(colour: str, began: float, seconds: float) -> bool:
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            if look(began) == colour:
                return True
            time.sleep(0.05)
        return False

    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        began = time.monotonic()
        game = None
        try:
            assert wait_for("red", began, 10), seen[-20:]
            time.sleep(1.0)
            assert look(began) == "red", seen[-20:]
            game = subprocess.Popen([str(stand_in), "60"])
            there = wait_for("blue", began, 10)
            game.kill()
            game.wait()
            ended = time.monotonic()
            back = there and wait_for("red", began, 10)
            took = time.monotonic() - ended
        finally:
            if game is not None and game.poll() is None:
                game.kill()
            program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert "service 'game' started" in said, said
    assert there, (seen[-20:], said)
    assert back and took > 0.5, (took, seen[-20:], said)
    assert "game: My Game" in said and "game over" in said, said


def test_the_autopilot_shows_the_theme_of_the_rule_that_holds(tmp_path: Path) -> None:
    """`autopilot` among the services: while music plays (here said by the test's script),
    the theme of its rule shows; config.toml's is back when it stops."""
    for name, colour in (("red", "#DC1E1E"), ("blue", "#1E1EDC")):
        folder = tmp_path / "themes" / name
        folder.mkdir(parents=True)
        theme = {"format": "libre-panel-theme/1", "name": name.title(),
                 "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                             "height": 480},
                 "palette": {"bg": colour}, "font": "builtin:Barlow-Medium",
                 "background": {"color": "@bg", "image": None}, "refresh_ms": 200,
                 "widgets": []}  # fmt: skip
        (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        'theme = "red"\nfps = 10\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = []\n[services]\nenabled = ["autopilot"]\n'
        '[services.autopilot]\nhold_s = 0.5\nmin_s = 0\ntransition = ""\n'
        'rules = [{ name = "music", theme = "blue", when = { music = true } },\n'
        '         { theme = "nowhere", when = { music = false } }]\n',
        encoding="utf-8",
    )
    script = tmp_path / "script.json"
    script.write_text(json.dumps([
        [0.2, "publish", "media.state", "Paused", "", "State"],
        [2.5, "publish", "media.state", "Playing", "", "State"],
        [6.0, "publish", "media.state", "Paused", "", "State"],
    ]), encoding="utf-8")  # fmt: skip
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), "LP_HOST_SCRIPT": str(script)}  # fmt: skip
    colours = {(220, 30, 30): "red", (30, 30, 220): "blue"}
    seen: list[tuple[float, str]] = []
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        began = time.monotonic()
        try:
            while time.monotonic() < began + 9.5:
                try:
                    with Image.open(tmp_path / "panel.png") as frame:
                        counted = frame.convert("RGB").getcolors(1 << 16) or []
                    most, colour = max(counted, default=(0, None))
                    if most > 0.9 * sum(count for count, _ in counted):
                        seen.append((time.monotonic() - began, colours.get(colour, "other")))
                except (OSError, SyntaxError, ValueError):
                    pass  # (not there yet, or being put in its place)
                time.sleep(0.05)
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert "service 'autopilot' started" in said, said
    assert seen and all(shown == "red" for at, shown in seen if at < 2.4), seen[:40]
    assert any(shown == "blue" for at, shown in seen if 3.0 < at < 6.0), seen
    assert all(shown == "red" for at, shown in seen if at > 8.0), seen[-40:]
    assert any(at > 8.0 for at, _ in seen), seen[-5:]
    if os.name != "nt":  # (ended at once on Windows: what it said last may be lost)
        assert "rule 'music': theme 'blue'" in said, said
        assert "rule 'rule 2' skipped: theme 'nowhere' is not installed" in said, said
        assert "no rule holds: the theme of config.toml" in said, said


def test_a_browsers_download_is_on_the_panel_while_it_loads(tmp_path: Path) -> None:
    """`downloads` among the services: a part file in the folder named is a download on the
    theme's download module; once the file it was becoming is there, it is done for a few
    seconds, then the module is as it was."""
    looks = golden.given("looks")  # (the app's looks, as its design.py had them)
    look = looks[sorted(looks)[0]]
    folder = tmp_path / "themes" / "loads"
    folder.mkdir(parents=True)
    theme = {"format": "libre-panel-theme/1", "name": "Loads",
             "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                         "height": 480},
             "palette": dict(look["palette"]), "style": dict(look["style"]),
             "grid": {"columns": 1, "rows": 1, "gap": 8, "margin": 24}, "refresh_ms": 200,
             "widgets": [{"type": "module", "id": "m0", "module": "download", "col": 0, "row": 0,
                          "cols": 1, "rows": 1, "finish": "flat"}]}  # fmt: skip
    (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    loads = tmp_path / "dl"
    loads.mkdir()
    (tmp_path / "config.toml").write_text(
        'theme = "loads"\nfps = 10\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = []\n[services]\nenabled = ["downloads"]\n'
        f"[services.downloads]\nsteam = false\nfolder = {json.dumps(str(loads))}\nmin_mb = 0\n",
        encoding="utf-8",
    )
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries()}  # fmt: skip
    seen: list[tuple[float, bytes]] = []
    part = loads / "film.mkv.part"
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        began = time.monotonic()
        try:
            while (at := time.monotonic() - began) < 17.5:
                if 3.0 < at < 7.0:
                    with open(part, "ab") as stream:  # (it grows while it loads)
                        stream.write(bytes(200_000))
                elif at >= 7.0 and part.exists():
                    part.rename(loads / "film.mkv")
                try:
                    with Image.open(tmp_path / "panel.png") as frame:
                        seen.append((at, frame.convert("RGB").tobytes()))
                except (OSError, SyntaxError, ValueError):
                    pass  # (not there yet, or being put in its place)
                time.sleep(0.05)
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert "service 'downloads' started" in said, said
    before = [frame for at, frame in seen if 1.0 < at < 2.9]
    assert before and all(frame == before[-1] for frame in before), len(before)
    # the download, then that it is done: neither is the module with nothing to show
    loading = [frame for at, frame in seen if 5.0 < at < 6.9]
    done = [frame for at, frame in seen if 9.0 < at < 12.0]
    assert loading and all(frame != before[-1] for frame in loading), len(loading)
    assert done and all(frame != before[-1] for frame in done), len(done)
    assert not set(done) & set(loading)
    after = [frame for at, frame in seen if at > 16.0]
    assert after and all(frame == before[-1] for frame in after), len(after)


def test_the_memory_keeps_a_round_and_shows_its_report(tmp_path: Path) -> None:
    """`memory` among the services: while a game is told (here by the test's script), its
    round is recorded; when it ends, the report's theme shows for `report_seconds`, then
    config.toml's is back; the database holds the round and the minute."""
    import sqlite3

    for name, colour in (("red", "#DC1E1E"), ("blue", "#1E1EDC")):
        folder = tmp_path / "themes" / name
        folder.mkdir(parents=True)
        theme = {"format": "libre-panel-theme/1", "name": name.title(),
                 "display": {"model": "turing-5", "orientation": "landscape", "width": 800,
                             "height": 480},
                 "palette": {"bg": colour}, "font": "builtin:Barlow-Medium",
                 "background": {"color": "@bg", "image": None}, "refresh_ms": 200,
                 "widgets": []}  # fmt: skip
        (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    (tmp_path / "config.toml").write_text(
        'theme = "red"\nfps = 10\n[device]\ndriver = "virtual"\noutput = "panel.png"\n'
        '[sensors]\nproviders = []\n[services]\nenabled = ["memory"]\n'
        '[services.memory]\nreport_minutes = 0\nreport_seconds = 3\nreport_theme = "blue"\n'
        'report_transition = ""\n',
        encoding="utf-8",
    )
    script = tmp_path / "script.json"
    script.write_text(json.dumps([
        [0.0, "publish", "cpu.temp", 55.0, "°C", "CPU"],
        [1.0, "publish", "game.name", "Doom", "", "Game"],
        [1.0, "publish", "game.app", "Doom.exe", "", "Program"],
        [1.0, "publish", "game.fps", 100.0, "fps", "FPS"],
        [3.0, "publish", "game.fps", 140.0, "fps", "FPS"],
        [5.5, "unpublish", "game.name"],
    ]), encoding="utf-8")  # fmt: skip
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries(), "LP_HOST_SCRIPT": str(script)}  # fmt: skip
    colours = {(220, 30, 30): "red", (30, 30, 220): "blue"}
    seen: list[tuple[float, str]] = []
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        began = time.monotonic()
        try:
            while time.monotonic() < began + 13.5:
                try:
                    with Image.open(tmp_path / "panel.png") as frame:
                        counted = frame.convert("RGB").getcolors(1 << 16) or []
                    most, colour = max(counted, default=(0, None))
                    if most > 0.9 * sum(count for count, _ in counted):
                        seen.append((time.monotonic() - began, colours.get(colour, "other")))
                except (OSError, SyntaxError, ValueError):
                    pass  # (not there yet, or being put in its place)
                time.sleep(0.05)
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert "service 'memory' started" in said, said
    assert seen and all(shown == "red" for at, shown in seen if at < 5.4), seen[:40]
    assert any(shown == "blue" for at, shown in seen if 7.2 < at < 9.0), seen
    assert all(shown == "red" for at, shown in seen if at > 12.0), seen[-40:]
    assert any(at > 12.0 for at, _ in seen), seen[-5:]
    connection = sqlite3.connect(tmp_path / "plugins-data" / "memory" / "memory.db")
    try:
        rounds = connection.execute(
            "SELECT game, program, closed, fps_s, fps_mean, cpu_temp_max FROM sessions"
        ).fetchall()
        minutes = connection.execute("SELECT samples, cpu_temp, mode FROM minutes").fetchall()
        cooling = connection.execute("SELECT mode, game, cpu_temp FROM cooling").fetchall()
    finally:
        connection.close()
    [(game, program, closed, fps_s, fps_mean, warmest)] = rounds
    assert (game, program, closed, warmest) == ("Doom", "doom", 1, 55.0), rounds
    assert 3 <= fps_s <= 6 and 100.0 < fps_mean < 140.0, rounds
    assert ("game", "Doom", 55.0) in cooling and ("normal", None, 55.0) in cooling, cooling
    if os.name != "nt":  # (ended at once on Windows: the minute under way is not written)
        # (a sample taken before the script's first reading came holds no temperature: a
        # minute of only such samples has none, as Python's memory writes it)
        warm = [row for row in minutes if row[1] is not None]
        assert warm and all(row[1] == 55.0 for row in warm), minutes
        assert all(row[0] <= 2 for row in minutes if row[1] is None), minutes
        assert "round report: Doom, 0 min, 1" in said, said


def test_the_cooling_analysis_starts_and_names_the_file_it_reads(tmp_path: Path) -> None:
    """`cooling` among the services: it does nothing on its own (a page asks it), and says
    at its start which file it reads: the memory service's, unless another is named."""
    (tmp_path / "config.toml").write_text(
        'theme = "slate"\nfps = 2\nrefresh_ms = 200\n[device]\ndriver = "virtual"\n'
        'output = "panel.png"\n[sensors]\nproviders = []\n[services]\nenabled = ["cooling"]\n'
        '[services.cooling]\nlimits = [{ key = "cpu.temp", max = 95 }, 5]\n',
        encoding="utf-8",
    )
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries()}  # fmt: skip
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        time.sleep(3)
        if os.name == "nt":
            program.terminate()
        else:
            program.send_signal(signal.SIGINT)
        said = program.communicate(timeout=30)[1]
    assert "service 'cooling' started" in said, said
    reads = tmp_path / "plugins-data" / "memory" / "memory.db"
    assert f"cooling analysis: reads {reads}" in said, said
    assert "limits[2]: needs a reading and a maximum" in said, said


def test_the_devices_are_looked_at_where_windows_tells_them(tmp_path: Path) -> None:
    """`devices` among the services: on Windows it asks the system for the drives, the
    controllers, the USB devices and the storage (what is there at the start is taken in
    silently); elsewhere it says that it works on Windows only."""
    (tmp_path / "config.toml").write_text(
        'theme = "slate"\nfps = 2\nrefresh_ms = 200\n[device]\ndriver = "virtual"\n'
        'output = "panel.png"\n[sensors]\nproviders = []\n[services]\nenabled = ["devices"]\n'
        '[services.devices]\nusb_ignore = ["1a86:7523", "nothing"]\n',
        encoding="utf-8",
    )
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries()}  # fmt: skip
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        time.sleep(5)
        alive = program.poll() is None
        if os.name == "nt":
            program.terminate()
        else:
            program.send_signal(signal.SIGINT)
        said = program.communicate(timeout=30)[1]
    assert alive and "panicked" not in said, said
    assert "service 'devices' started" in said, said
    assert "usb_ignore: 'nothing' is no USB id" in said, said
    assert ("devices: this works on Windows only" in said) == (os.name != "nt"), said


def test_the_waveshare_display_is_looked_for_and_its_absence_said_once(tmp_path: Path) -> None:
    """`waveshare` among the services: with no display on a port, it says once that none is
    connected, and goes on looking."""
    (tmp_path / "config.toml").write_text(
        'theme = "slate"\nfps = 2\nrefresh_ms = 200\n[device]\ndriver = "virtual"\n'
        'output = "panel.png"\n[sensors]\nproviders = []\n[services]\nenabled = ["waveshare"]\n'
        '[services.waveshare]\nbrightness = 50\nflip = "normal"\n',
        encoding="utf-8",
    )
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           **_libraries()}  # fmt: skip
    with subprocess.Popen([str(_program()), "run"], env=env, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        time.sleep(7)
        alive = program.poll() is None
        if os.name == "nt":
            program.terminate()
        else:
            program.send_signal(signal.SIGINT)
        said = program.communicate(timeout=30)[1]
    assert alive and "panicked" not in said, said
    assert "service 'waveshare' started" in said, said
    assert said.count("Waveshare USB monitor: no Waveshare USB monitor is connected") == 1, said


def test_the_background_app_follows_its_shortcuts(tmp_path: Path) -> None:
    """`libre-panel start`: the panel's loop beside the services and the keyboard shortcuts.
    A shortcut pauses the panel (its frames stop) and resumes it, turns the brightness down a
    step in config.toml and puts the next scene on; the state says what the panel does, the
    brightness and the shortcuts that are held; a config.toml that is wrong when the panel
    starts is said and waited for."""
    config = tmp_path / "config.toml"
    config.write_text(
        'theme = "slate"\nfps = 2\nrefresh_ms = 200\n[device]\ndriver = "virtual"\n'
        'output = "panel.png"\nbrightness = 50 # half\n[sensors]\nproviders = []\n'
        '[services]\nenabled = ["timer"]\n[hotkeys]\npause = "Ctrl+Alt+Shift+F22"\n'
        '[[scenes]]\nname = "Work"\nthemes = ["slate"]\n[[scenes]]\nname = "Film"\n'
        'themes = ["slate"]\n',
        encoding="utf-8",
    )
    env = {**os.environ, "LIBRE_PANEL_HOME": str(tmp_path), "LIBRE_PANEL_DATA": str(DATA),
           "LIBRE_PANEL_CONTROL": "stdin", **_libraries()}  # fmt: skip
    picture = tmp_path / "panel.png"

    def until(done: Any, seconds: float = 20.0) -> bool:
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if done():
                return True
            time.sleep(0.1)
        return bool(done())

    with subprocess.Popen([str(_program()), "start", "--port", "0", "--no-browser"], env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          encoding="utf-8") as program:  # fmt: skip
        assert program.stdin is not None and program.stdout is not None
        assert " running at http://127.0.0.1:" in program.stdout.readline()  # (the app's server)

        def told(*lines: str) -> dict[str, Any]:
            for line in (*lines, "state"):
                program.stdin.write(line + "\n")
            program.stdin.flush()
            return json.loads(program.stdout.readline())

        try:
            assert until(picture.exists)
            assert until(lambda: told()["panel"]["state"] == "showing")
            state = told()
            assert state["brightness"] == 50 and state["panel"]["theme"] == "slate"
            keys = state["hotkeys"]
            assert keys["supported"] or keys["why"]
            assert until(lambda: "pause" in told()["hotkeys"]["keys"])
            assert told()["hotkeys"]["keys"]["pause"]["combo"] == "Ctrl+Alt+Shift+F22"
            # paused: the frames stop, the services go on
            state = told("shortcut pause")
            assert state["panel"]["state"] == "paused"
            stamp = picture.stat().st_mtime_ns
            time.sleep(1.5)
            assert picture.stat().st_mtime_ns == stamp
            assert told("shortcut brightness_down")["brightness"] == 40
            assert "brightness = 40 # half" in config.read_text(encoding="utf-8")
            # the keys pressed: the panel runs again
            assert told("press pause")["panel"]["state"] in ("paused", "starting", "showing")
            assert until(lambda: told()["panel"]["state"] == "showing")
            assert until(lambda: picture.stat().st_mtime_ns != stamp)
            told("shortcut next_scene")
            assert 'scene = "Work"' in config.read_text(encoding="utf-8")
            told("shortcut next_scene", "shortcut timer", "shortcut open")
            good = config.read_text(encoding="utf-8")
            assert 'scene = "Film"' in good
            # a config that is wrong when the panel starts: said, and waited for
            told("pause")
            config.write_text(good.replace("fps = 2", "fps = 2000"), encoding="utf-8")
            told("resume")
            assert until(lambda: told()["panel"]["state"] == "error")
            assert "fps" in told()["panel"]["detail"]
            assert told("shortcut brightness_up")["brightness"] is None
            config.write_text(good, encoding="utf-8")
            assert until(lambda: told()["panel"]["state"] == "showing")
            alive = program.poll() is None
        finally:
            if os.name == "nt":
                program.terminate()
            else:
                program.send_signal(signal.SIGINT)
            said = program.communicate(timeout=30)[1]
    assert alive and "panicked" not in said, said
    assert "shortcut: pause" in said and "scene: Work" in said and "scene: Film" in said, said
    assert "service 'timer' started" in said and "the shortcut for brightness_up failed" in said
    assert "panel stopped: " in said and "(waiting for the config or theme to change)" in said


@draws
def test_each_panel_shows_its_part_of_the_picture_across_the_panels(tmp_path: Path) -> None:
    """A picture across the panels (config.toml across) and a panel placed (at): the panel
    shows its part of the picture under its theme, fitted to its frames, as the Python app's
    arrangement.py cut it and its renderer fitted it."""
    import hashlib

    folder = tmp_path / "themes" / "plain"
    folder.mkdir(parents=True)
    theme = {"format": "libre-panel-theme/1", "name": "Plain",
             "display": {"model": "turing-9.2-usb", "orientation": "landscape", "width": 1920,
                         "height": 480},
             "palette": {"bg": "#000000"}, "font": "builtin:Barlow-Medium",
             "background": {"color": "@bg", "image": None}, "refresh_ms": 1000,
             "widgets": []}  # fmt: skip
    (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    picture = Image.effect_mandelbrot((1600, 900), (-2.0, -1.0, 1.0, 1.0), 30).convert("RGB")
    (tmp_path / "across").mkdir()
    picture.save(tmp_path / "across" / "picture.jpg", quality=95)
    (tmp_path / "config.toml").write_text(
        'theme = "plain"\nacross = "across/picture.jpg"\n[device]\ndriver = "virtual"\n'
        'model = "turing-9.2-usb"\nat = [0, 0]\noutput = "panel.png"\n'
        '[[panels]]\n[panels.device]\ndriver = "virtual"\nmodel = "turing-9.2-usb"\n'
        'at = [240, 30]\noutput = "panel2.png"\n[sensors]\nproviders = []\n',
        encoding="utf-8",
    )
    done = _run(tmp_path, "run", "--frames", "3")
    assert done.returncode == 0, done.stderr
    with Image.open(tmp_path / "panel.png") as frame:
        shown = hashlib.sha256(frame.convert("RGB").tobytes()).hexdigest()
    assert frame.size == (1920, 480) and shown == golden.told("part")  # (its pixels' digest)


@pytest.mark.skipif(os.name != "nt", reason="Windows' sensor service")
@this_computer
def test_windows_system_setup_tells_what_is_in_place_as_setup_py_does(tmp_path: Path) -> None:
    """`system-setup --status` on Windows: the sensor service, PawnIO, the group game frame
    rates need and what this program carries, as sensorservice/setup.py tells them; a SID that
    is none, a Linux flag and nothing to do refused in the same words."""
    done = _run(tmp_path, "system-setup", "--status")
    assert done.returncode == 0, done.stderr
    ours = json.loads(done.stdout)
    theirs = golden.told("status")  # (sensorservice/setup.py's of this computer)
    assert ours == theirs, (ours, theirs)
    for args, code, said in ((["--user-sid", "nobody", "--service"], 1, "is not a SID"),
                             (["--rapl"], 2, "is for Linux"),
                             ([], 1, "say what to set up")):  # fmt: skip
        done = _run(tmp_path, "system-setup", *args)
        assert done.returncode == code and said in done.stderr, (args, done.stderr)
