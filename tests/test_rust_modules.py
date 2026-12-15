"""rust/i18n and the modules of rust/theme against i18n.py and the Python app's theme/modules.py
(docs/RUST.md, R4): every text of every language as t() finds it, the system's language, and
themes of modules laid out on their grids (expand) in every language, with every look, size and
option of every module kind and card, widget for widget, field for field. i18n.py and cards.py
stay (the plugin host's) and are asked; what theme/modules.py answered is kept (golden.py)."""

from __future__ import annotations

import json
import locale
import math
import random
import struct
import sys
from pathlib import Path
from typing import Any

import golden
import pytest
from rust_check import picture, pillow_libfreetype, run

from libre_panel import cards, fonts, i18n
from libre_panel.devices import models as devices

# What the cases take from the Python app's theme/: its format, its cards and backdrops, and
# design.py's looks (as they were when its answers were kept).
THEME_FORMAT = "libre-panel-theme/1"
CARDS = ("glass", "flat", "outline", "none")
BACKDROPS = ("gradient", "flat")
LOOKS = golden.given("looks")

no_freetype = pytest.mark.skipif(
    pillow_libfreetype() is None,
    reason="Pillow's FreeType is built into it here: none for lp-check to load",
)

# The module kinds of theme/modules.py and theme/cards.py, every one.
BUILT = [
    "ring", "stat", "graph", "bars", "network", "clock", "date", "weather", "outlook", "system",
    "sun", "moon", "earth", "analog", "world", "countdown", "huge", "text", "temps", "cores",
    "drives", "processes", "netinfo", "values", "ping", "timer", "power", "ups", "mic", "battery",
    "ai", "image", "music", "volume", "agenda", "game", "playback", "forecast", "download",
    "instrument", "cards", "netcard",
]  # fmt: skip


def test_texts_in_every_language_as_python_finds_them(monkeypatch: Any) -> None:
    monkeypatch.undo()  # the real detection of the system's language, not the fixture's English
    texts = ["", "Temp", "No weather set up", "not a text of the app", "cpu_temp", "font_size"]
    for code in i18n.LANGUAGES:
        catalog = i18n.catalog(code)
        texts += sorted(catalog.get("messages", {}))[:400] + sorted(catalog.get("fields", {}))
    texts = list(dict.fromkeys(texts))
    languages = [*i18n.LANGUAGES, "xx"]
    rng = random.Random(0x118)
    envs: list[dict[str, Any]] = [{}, {"LANG": "C"}, {"LANG": "de_DE.UTF-8"}]
    values = ["", "C", "POSIX", "C.UTF-8", "de_DE", "fr", "sv_SE", "ja_JP.UTF-8", "pt_BR", "Zh"]
    for _ in range(300):
        env = {
            k: rng.choice(values) for k in ("LC_ALL", "LC_MESSAGES", "LANG") if rng.random() < 0.5
        }
        if rng.random() < 0.4:
            env["LANGUAGE"] = ":".join(rng.choice(values) for _ in range(rng.randrange(1, 4)))
        if rng.random() < 0.3:
            env["windows"] = rng.choice([0x0407, 0x0409, 0x0411, 0x0804, 0x041D, 0xFFFF])
        envs.append(env)
    case = {"op": "i18n", "locale": str(i18n.LOCALE_DIR), "texts": texts, "languages": languages}
    [ours] = run([{**case, "envs": envs}])
    for code, got in zip(languages, ours["languages"], strict=True):
        monkeypatch.setattr(i18n, "_current", code)
        assert got == {
            "t": [i18n.t(x) for x in texts],
            "fields": [i18n.field_label(x) for x in texts],
        }

    def system(env: dict[str, Any]) -> str:
        for key in ("LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"):
            monkeypatch.delenv(key, raising=False)
            if key in env:
                monkeypatch.setenv(key, env[key])
        windows = "windows" in env
        monkeypatch.setattr(sys, "platform", "win32" if windows else "linux")
        name = locale.windows_locale.get(env.get("windows", -1), "")
        monkeypatch.setattr(i18n, "_windows_language", lambda: name)
        return i18n.system_language()

    assert ours["systems"] == [system(env) for env in envs]


FONTS = [f"builtin:{name}" for name in fonts.builtin_fonts()] + ["MyFont.ttf", "ふぉんと"]
SIZES = sorted({m.size(w) for m in devices.MODELS for w in ("landscape", "portrait")})
SIZES += [(800, 480), (320, 240), (1000, 1000)]
TITLES = ["", "", "CPU", "Prozessor-Temperatur", "温度", "Ärger ſtrasse", "İstanbul", "a" * 40]
TARGETS = [
    "", "12-24", "2026-12-24 18:00", "2026-2-30", "٢٠٢٦-١٢-٢٤", " 12-24 ", "12-24\n", "1-1T9:05",
    "13-01", "2026-12-24 24:00", "2026-12-24 18:60", "junk", "123-4",
    "2", " 3 ", "4", "5", "\u30004\n", "2 ",  # a ping's host
]  # fmt: skip
PLACES = [
    "", "Asia/Tokyo = Tokio\nEurope/London", "# none\nUTC", "America/Argentina/Buenos_Aires",
    "Nope/Zone = X\n../etc/passwd\n/etc/localtime\nzone.tab\nEurope/Paris=Paris\x1cAsia/"
    "Kolkata Australia/Perth = ", "Europe/Berlin\r\nAsia/Seoul = 서울\vUS/Pacific",
    "Europe/Rome\nAfrica/Cairo\nAsia/Dubai\nPacific/Auckland\nAmerica/Chicago\nAsia/Shanghai",
    "photos/*.jpg", "a.png\n\n  b.jpg  \n\u2029", "  ",  # a picture's
    "playback\nforecast for 5m if weather.temperature\n# x\nnet\nring\nbogus", "download",
    "  instrument  for 90s # cpu\ncards\nnetcard", "net if net.up\x1cgame", "# nothing",  # a slot's
]  # fmt: skip


def _module(rng: random.Random, i: int, columns: int, rows: int) -> dict[str, Any]:
    m: dict[str, Any] = {
        "type": "module", "id": f"m{i}", "module": rng.choice(BUILT),
        "col": rng.randrange(0, columns), "row": rng.randrange(0, rows),
        "cols": rng.randrange(1, columns + 1), "rows": rng.randrange(1, rows + 1),
    }  # fmt: skip
    if rng.random() < 0.15:  # past the grid: kept on it
        m.update(col=rng.choice([-2, columns + 3]), cols=rng.choice([0, 99]))
    options = {
        "source": ["cpu", "gpu", "mem", "disk", "net", "sensor", "fan"],
        "sensor": ["", "cpu.temp", "gpu.fan2", "net.up"],
        "format": ["", "{value:.1f} °C", "{value:bytes}", "{value}", "{value:.0f}%", "{value}°%"],
        "title": TITLES,
        "color": [None, "#ff8800", "#0b8", "#11223380", "teal", "@accent", "@nope", "@warn"],
        "card": ["auto", "on", "off"],
        "finish": ["auto", "flat", "lit", "facet", "acrylic"],
        "fallback": ["auto", "none", "cpu", "gpu", "mem", "disk"],
        "forecast": ["auto", "days", "hours", "both", "off"],
        "step": [0, 1, 2, 3, 5, 6, 9],
        "moving": [True, False],
        "timezone": ["", "Asia/Tokyo", "Europe/Berlin", "Nowhere/Land"],
        "target": TARGETS,
        "items": PLACES,
        "text": TITLES,
        "fans": [0, 1, 2, 3, 6, 9, -1, 10**30],
        "fan_items": ["", "fan.lpc.fan_2 = Front\nfan.*"],
        "threads": [True, False],
        "total": [True, False],
        "sort": ["cpu", "memory"],
        "agent": ["both", "claude", "codex"],
        "seconds": [0, 1, 5, -3, 10**30],
        "speed": [1.0, 0.5, 2, 0],
        "time": ["total", "remaining"],
        "top": [175, 0, -5, 60.5, 10**20],
        "history": [True, False],
    }
    for key, choices in options.items():
        if rng.random() < 0.4:
            m[key] = rng.choice(choices)
    return m


def _theme(rng: random.Random) -> dict[str, Any]:
    w, h = rng.choice(SIZES)
    look = LOOKS[rng.choice(list(LOOKS))]
    style = dict(look["style"])
    if rng.random() < 0.5:
        style.update(card=rng.choice(CARDS), radius=rng.randrange(0, 101),
                     glow=rng.choice([0, 0.3, 0.6, 1, 0.45]),
                     backdrop=rng.choice(BACKDROPS),
                     card_opacity=rng.choice([0.4, 0.7, 1, 0.85]))  # fmt: skip
    if rng.random() < 0.4:
        style.update(display_font=rng.choice(FONTS), text_font=rng.choice(FONTS))
    grid: dict[str, int] = {}
    if rng.random() < 0.8:
        grid = {"columns": rng.choice([0, 1, 2, 3, 4, 6, 8, 12, 24]),
                "rows": rng.choice([0, 1, 2, 3, 4, 6]), "gap": rng.choice([0, 4, 8, 16]),
                "margin": rng.choice([0, 8, 24])}  # fmt: skip
    columns, rows = grid.get("columns") or 4, grid.get("rows") or 2
    data: dict[str, Any] = {
        "format": THEME_FORMAT, "name": "Modules",
        "display": {"model": "custom", "orientation": "portrait" if h > w else "landscape",
                    "width": w, "height": h},
        "palette": dict(look["palette"]) if rng.random() < 0.8 else {}, "grid": grid,
        "widgets": [_module(rng, i, columns, rows) for i in range(rng.randrange(1, 7))],
    }  # fmt: skip
    if rng.random() < 0.9:
        data["style"] = style
    return data


@pytest.mark.snapshot
@no_freetype
def test_modules_laid_out_as_python_lays_them_out() -> None:
    rng = random.Random(0x40D)
    cases = [{"data": json.dumps(_theme(rng)), "light": rng.random() < 0.3,
              "language": rng.choice(list(i18n.LANGUAGES))} for _ in range(500)]  # fmt: skip
    # a battery's card no higher than its padding: Python's ZeroDivisionError, of a float
    # (wide) and of an int (narrow)
    for width in (480, 30):
        tiny = {
            "format": THEME_FORMAT,
            "name": "Tiny",
            "display": {
                "model": "custom",
                "orientation": "landscape" if width > 80 else "portrait",
                "width": width,
                "height": 80,
            },
            "grid": {"columns": 1, "rows": 2, "gap": 8, "margin": 24},
            "widgets": [{"type": "module", "id": "b", "module": "battery", "card": "on"}],
        }
        cases.append({"data": json.dumps(tiny), "light": False, "language": "en"})
    case = {"op": "theme_expand", "fonts_dir": str(fonts.FONT_DIR), "locale": str(i18n.LOCALE_DIR)}
    [ours] = run([{**case, "themes": cases}])
    answers = ours["answers"]
    # (laid out, not only refused alike: most themes hold modules that are drawn)
    assert sum("widgets" in answer for answer in answers) > 300
    assert [a["error"] for a in answers[-2:]] == ["float division by zero", "division by zero"]


@no_freetype
def test_a_ring_shows_a_reading_of_one_s_own_from_its_start_to_its_end() -> None:
    """A ring and an instrument of one's own reading (issue 54): the ring spans `min` to `max`
    (0 to 100 where they are none), the number in it is in the format Libre Panel shows that
    reading in elsewhere, else with the unit it comes with, the name under it Libre Panel's
    or the last part of the key; an instrument has the rows one names and none of a part's.
    A ring of the CPU is as it was."""
    key, fan = "mqtt.mac.system.temperature.cpu_celsius", "fan.dell.fan_speed_sensor_fan_cpu"
    modules = [
        {"id": "r", "module": "ring", "source": "sensor", "sensor": key, "min": 20, "max": 95.5},
        {"id": "i", "module": "instrument", "source": "sensor", "sensor": fan, "max": 3000,
         "min": None, "rows": 2},
        {"id": "k", "module": "instrument", "source": "sensor", "sensor": "cpu.temp",
         "items": "cpu.power = Power", "rows": 2},
        {"id": "c", "module": "ring", "source": "cpu"},
    ]  # fmt: skip
    theme = {
        "format": THEME_FORMAT, "name": "Own",
        "display": {"model": "custom", "orientation": "landscape", "width": 1920, "height": 480},
        "grid": {"columns": 4, "rows": 2},
        "widgets": [{"type": "module", "col": n, "row": 0, **m} for n, m in enumerate(modules)],
    }  # fmt: skip
    case = {"op": "theme_expand", "fonts_dir": str(fonts.FONT_DIR), "locale": str(i18n.LOCALE_DIR)}
    [ours] = run([{**case, "themes": [{"data": json.dumps(theme), "light": False,
                                       "language": "en"}]}])  # fmt: skip
    parts = {w["id"]: w for w in json.loads(ours["answers"][0]["widgets"])}
    ring = parts["r/ring"]
    assert (ring["sensor"], ring["min"], ring["max"]) == (key, 20, 95.5)
    assert parts["r/value"]["format"] == "{value:auto} {unit}"
    assert parts["r/label"]["text"].lower() == "cpu celsius"  # (in capitals, as the look has it)
    gauge = parts["i/ring"]
    assert (gauge["sensor"], gauge["min"], gauge["max"]) == (fan, 0, 3000)
    assert (parts["i/value"]["format"], parts["i/unit"]["format"]) == ("{value:auto}", "{unit}")
    assert parts["i/title"]["text"].lower() == "fan speed sensor fan cpu"
    assert not [n for n in parts if n.startswith("i/r") and n[3:4].isdigit()]  # (no part's rows)
    assert parts["k/ring"]["sensor"] == "cpu.temp" and parts["k/value"]["format"] == "{value:.0f}"
    assert parts["k/unit"]["text"] == "°C" and parts["k/r0"]["sensor"] == "cpu.power"
    assert "k/r1" not in parts
    cpu = parts["c/ring"]
    assert (cpu["sensor"], cpu["min"], cpu["max"]) == ("cpu.load", 0, 100)


OWN = "mqtt.macos.mac-studio"  # (the keys of readings an MQTT agent of a Mac sends)


def _own_theme(folder: Path) -> Path:
    """An instrument and a ring of readings of one's own on the 9.16" bar on end (462x1920) as
    Arena lays them out (issue 54)."""
    arena = json.loads((Path(__file__).parent.parent / "data" / "themes" / "arena-vertical"
                        / "theme.json").read_text(encoding="utf-8"))  # fmt: skip
    rows = f"{OWN}.temperature.cpu_celsius = Temp\n{OWN}.cpu.power.watts = Watt\n"
    rows += f"{OWN}.cpu.frequency.mhz = Freq"
    own = {"type": "module", "source": "sensor", "min": 0, "max": 100, "format": "{value} %"}
    theme = {
        "format": THEME_FORMAT, "name": "Own",
        "display": {"model": "custom", "orientation": "portrait", "width": 462, "height": 1920},
        "palette": arena["palette"], "style": arena["style"],
        "widgets": [
            {**own, "id": "i", "module": "instrument", "col": 0, "row": 3, "cols": 1, "rows": 2,
             "sensor": f"{OWN}.system.cpu.percent", "items": rows},
            {**own, "id": "r", "module": "ring", "col": 1, "row": 3, "cols": 1, "rows": 1,
             "sensor": f"{OWN}.system.memory.percent"},
        ],
    }  # fmt: skip
    folder.mkdir()
    (folder / "theme.json").write_text(json.dumps(theme), encoding="utf-8")
    return folder


def _own_readings(cpu: Any) -> dict[str, Any]:
    def typed(v: Any) -> dict[str, Any]:
        return {"f": struct.pack(">d", v).hex()} if isinstance(v, float) else {"i": str(v)}

    given = {"system.cpu.percent": (cpu, "%"), "system.memory.percent": (80.3, "%"),
             "temperature.cpu_celsius": (34, "°C"), "cpu.power.watts": (0.1, "W"),
             "cpu.frequency.mhz": (3204, "MHz")}  # fmt: skip
    return {"readings": {f"{OWN}.{k}": {"v": typed(v), "unit": u} for k, (v, u) in given.items()},
            "now": [2026, 11, 30, 12, 0, 0, 0]}  # fmt: skip


def _ink(frame: Any, box: tuple[int, int, int, int], colour: str) -> tuple[int, int, int, int]:
    """Where the pixels of about `colour` lie in `box`: left, top, right, bottom."""
    import numpy as np

    pixels = np.asarray(frame.crop(box).convert("RGB")).astype(int)
    rgb = np.array([int(colour[i : i + 2], 16) for i in (1, 3, 5)])
    ys, xs = np.nonzero(np.abs(pixels - rgb).sum(axis=2) < 40)
    return (box[0] + xs.min(), box[1] + ys.min(), box[0] + xs.max() + 1, box[1] + ys.max() + 1)


@pytest.mark.snapshot
@no_freetype
def test_a_ring_of_one_s_own_reading_has_its_number_and_unit_in_the_middle(tmp_path: Any) -> None:
    """Issue 54 as it was seen: the number of one's own reading and its unit lie as a pair in
    the middle of the instrument's ring whatever the number ("6.9", "100", "3204", "-12": it
    was laid out for two digits); the rows' numbers of a unit of their own are in line and
    of one size, four digits as well as one; the names are what the keys name ("cpu",
    "memory", not "percent"). The ring module centres its one text."""
    folder = _own_theme(tmp_path / "own")
    case = {"op": "theme_expand", "fonts_dir": str(fonts.FONT_DIR), "locale": str(i18n.LOCALE_DIR)}
    data = (folder / "theme.json").read_text(encoding="utf-8")
    [laid] = run([{**case, "themes": [{"data": data, "light": False, "language": "en"}]}])
    parts = {w["id"]: w for w in json.loads(laid["answers"][0]["widgets"])}
    assert (parts["i/title"]["text"], parts["r/label"]["text"]) == ("CPU", "MEMORY")
    assert parts["i/value"]["_pair"] == ["i/unit", 3]  # (laid out where it is drawn)
    values = [6.9, 100, 3204, -12]
    frames = [{"folder": str(folder), "snapshot": _own_readings(v), "bytes": True} for v in values]
    [drawn] = run([{"op": "render_frame", "frames": frames, "fonts_dir": str(fonts.FONT_DIR),
                    "language": "en", "locale": str(i18n.LOCALE_DIR)}])  # fmt: skip
    palette = json.loads(data)["palette"]
    for value, got in zip(values, drawn["frames"], strict=True):
        assert got["warnings"] == []
        frame = picture(got["frame"])
        ring, number = parts["i/ring"], parts["i/value"]
        inset = ring["w"] * 7 // 100
        box = (ring["x"] + inset, number["y"], ring["x"] + ring["w"] - inset,
               number["y"] + number["font_size"])  # fmt: skip
        digits = _ink(frame, box, palette["text"])
        unit = _ink(frame, (digits[2], digits[1], box[2], digits[3] + 2), palette["text3"])
        middle = (digits[0] + unit[2]) / 2
        assert abs(middle - (ring["x"] + ring["w"] / 2)) <= 2, value
        if value == 6.9:
            heights = []
            for i in range(3):
                row = parts[f"i/r{i}"]
                line = (parts["i/card"]["x"], row["y"], row["x"], row["y"] + row["font_size"])
                ink = _ink(frame, line, palette["text"])
                assert row["x"] - 8 < ink[2] <= row["x"]  # (right-aligned; a "1" is narrow)
                heights.append(ink[3] - ink[1])
            assert len(set(heights)) == 1  # ("3204" as large as "34" and "0.1")
            ring_module = parts["r/value"]
            middle = parts["r/ring"]["x"] + parts["r/ring"]["w"] / 2
            assert ring_module["align"] == "center" and abs(ring_module["x"] - middle) <= 1


def test_the_cpu_cores_are_another_computer_s_where_the_module_names_them() -> None:
    """The CPU cores module of one's own readings (issue 54): its columns show the lines of
    `items` that name readings, as a list does, its `sensor` the whole processor's load beside
    the title and in its history; a module that names none shows this PC's cores as before,
    and one that names only the cores keeps this PC's whole load."""
    cores = "\n".join(["mqtt.proxmox.cpu.core.* = Core", "!mqtt.proxmox.cpu.core.7", "# mine",
                       "assets/photo.jpg", "Asia/Tokyo = Tokyo", "forecast for 2.5m"])  # fmt: skip
    whole = "mqtt.proxmox.cpu.load"
    modules = [
        {"id": "p", "module": "cores", "items": cores, "sensor": whole, "cols": 2, "rows": 2},
        {"id": "o", "module": "cores", "items": cores},
        {"id": "c", "module": "cores"},
    ]  # fmt: skip
    theme = {
        "format": THEME_FORMAT, "name": "Own cores",
        "display": {"model": "custom", "orientation": "landscape", "width": 1920, "height": 480},
        "grid": {"columns": 4, "rows": 2},
        "widgets": [{"type": "module", "col": c, "row": 0, **m}
                    for c, m in zip([0, 2, 3], modules, strict=True)],
    }  # fmt: skip
    case = {"op": "theme_expand", "fonts_dir": str(fonts.FONT_DIR), "locale": str(i18n.LOCALE_DIR)}
    [ours] = run([{**case, "themes": [{"data": json.dumps(theme), "light": False,
                                       "language": "en"}]}])  # fmt: skip
    parts = {w["id"]: w for w in json.loads(ours["answers"][0]["widgets"])}
    named = "mqtt.proxmox.cpu.core.* = Core\n!mqtt.proxmox.cpu.core.7"
    assert parts["p/cores"]["items"] == named and "p/threads" not in parts
    assert parts["p/value"]["sensor"] == whole and parts["p/history"]["sensor"] == whole
    assert parts["o/cores"]["items"] == named and parts["o/value"]["sensor"] == "cpu.load"
    assert parts["c/cores"]["items"] == "cpu.pcore.*.load"
    assert parts["c/threads"]["items"] == "cpu.core.*.load"
    assert parts["c/value"]["sensor"] == "cpu.load"


CARD_LINES = [
    "playback", "forecast for 5m", "bogus", " net if net.up ", "# c", "ring for 2h if x",
    "download\u2028", "clock for 90s # a comment", "cards", "netcard", "instrument for 4s",
    "agenda for 1e1m if calendar.events, weather.temperature", "moon  for  2.5 min", "",
]  # fmt: skip
TIMES = [
    "5m", "90s", "1h", "2.5 min", " 10 ", "3", "4", "86401s", "24h", "1440", "1441", "1e1m",
    "inf", "nan", "-5m", "\u0661\u0660m", "5 M", "5mins", "5 sec", "5 secs", "1_0m", "1__0m",
    "_10m", "10_m", "0x10", "", "m", "m5", "5.m", ".5h", "5.e1s", "5 h ", "\u200a5m", "5\u00b5s",
    "İ5m", "6 MIN", "4.999s", "5s", "86400s", "1.4e3", "2 h", "1 hour", "5\x00m",
]  # fmt: skip


def _bits(x: float | None) -> str | None:
    return None if x is None else struct.pack(">d", x).hex()


def _card(card: Any) -> list[Any] | None:
    return None if card is None else [card.name, card.rule, _bits(card.seconds)]


@pytest.mark.snapshot
def test_what_the_editor_asks_of_the_modules_as_python_answers() -> None:
    grids = [(c, r) for c in range(1, 13) for r in range(1, 7)] + [(24, 6), (16, 12), (1, 24)]
    slots = [{"module": "cards", "items": x} for x in [*CARD_LINES, "\n".join(CARD_LINES)]]
    slots += [{"module": "netcard", "items": "ring"}, {"module": "cards", "items": "# only"}]
    rng = random.Random(0x5107)
    seconds = [5.0, 90.0, 300.0, 3600.0, 7200.0, 5.5, 86400.0, 1e-5, 1e22, -0.0, 0.0, 61.0,
               math.inf, -math.inf, math.nan, 123456789.0, 2.5e-300]  # fmt: skip
    seconds += [rng.choice([60, 3600, 1]) * rng.uniform(0, 3000) for _ in range(300)]
    seconds += [float(rng.randrange(1, 100000)) for _ in range(300)]
    languages = list(i18n.LANGUAGES)
    case = {"op": "module_app", "fonts_dir": str(fonts.FONT_DIR), "locale": str(i18n.LOCALE_DIR),
            "languages": languages, "grids": grids, "lines": CARD_LINES + TIMES,
            "modules": [json.dumps(m) for m in slots], "times": TIMES + CARD_LINES,
            "seconds": [_bits(x) for x in seconds], "themes": []}  # fmt: skip
    [ours] = run([case])
    for got in ours["languages"]:  # (what modules.py told of them and offered: kept)
        assert json.loads(got["info"]) and len(got["templates"]) == len(grids)
    assert len(ours["slot_cards"]) == len(slots)
    # cards.py stays, and is asked
    assert ours["lines"] == [_card(cards.card_line(x)) for x in CARD_LINES + TIMES]
    assert ours["times"] == [_bits(cards.card_time(x)) for x in TIMES + CARD_LINES]


@pytest.mark.snapshot
@no_freetype
def test_modules_detached_and_the_person_s_cards_as_python_has_them() -> None:
    rng = random.Random(0xDE7)
    cases = []
    for _ in range(200):
        data = _theme(rng)
        if rng.random() < 0.6:  # a card slot: open to the person's cards (empty), or its own
            items = rng.choice(["", "  ", "\n", "ring", "playback\nforecast for 5m"])
            data["widgets"].append({"type": "module", "id": "slot", "module": "cards",
                                    "col": 0, "row": 0, "cols": 2, "items": items})  # fmt: skip
        ids = [w["id"] for w in data["widgets"]] + ["nope", ""]
        cases.append({"data": json.dumps(data), "light": rng.random() < 0.3,
                      "language": rng.choice(list(i18n.LANGUAGES)), "id": rng.choice(ids),
                      "cards": rng.sample(CARD_LINES, rng.randrange(0, 5)),
                      "order": rng.choice(["first", "turns", "x"]),
                      "transition": rng.choice(["light", "fade", "random", "zz"])})  # fmt: skip
    case = {"op": "module_app", "fonts_dir": str(fonts.FONT_DIR), "locale": str(i18n.LOCALE_DIR)}
    [ours] = run([{**case, "themes": cases}])
    answers = ours["themes"]
    assert sum("detach" in a and a["detach"] != "[]" for a in answers) > 50  # (parts, not none)
    assert sum(a.get("changed", False) for a in answers) > 20  # (cards chosen in open slots)
