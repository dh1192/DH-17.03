"""Write the lists of supported panels by maker from the catalog.

    python tools/panel_lists.py --write    # rewrite the lists in the READMEs and on the website
    python tools/panel_lists.py --check    # say which of them are out of date (exit 1)

The READMEs' table of supported panels (and the sentence of what is not supported yet under
it) and the website's columns by maker under the panel finder say which models are verified
on real panels and which are not yet. That comes from the catalog alone, as the website has
it (site/live/panels.json, held against the app's catalog by tests/test_pages.py): a model
whose ``driver`` is "supported" is verified. How each model is called, and in which maker's
row, is wording: the tables below, in English and German, keyed by the catalog's ids. How a
row's panels connect is wording too, held to the catalog: a row with a serial panel says
"COM port", one with any other says "USB".

After a model is added or confirmed: `python tools/web_panel.py --only catalog`, then this
with ``--write`` (a new model needs its line below first), then the pictures of the READMEs'
table (docs/WEBSITE.md). It needs nothing but Python.

The lists stand between marks in the four files, ``<!-- panel-lists: NAME ... -->`` and
``<!-- panel-lists: end -->``; what is between them is this tool's.
"""

from __future__ import annotations

import argparse
import html
import json
import re
import sys
import textwrap
from collections import Counter
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent
CATALOG = ROOT / "site" / "live" / "panels.json"
READMES = {"README.md": 0, "README.de.md": 1}  # (which language: 0 English, 1 German)
SITE = {"site/index.html": 0, "site/de/index.html": 1}

USB = "USB"
COM = ("COM port", "COM-Port")
VIDEO = ("USB, video mode", "USB, Videomodus")


class Row(NamedTuple):
    """A maker's row: its name, how its panels connect, and its panels in the order they are
    listed. Each panel is ``(model ids, words)`` or ``(model ids, words, family)``: one id or
    several that the words name together (they must then be verified or not alike), words
    in English or as (English, German), where German is English with decimal commas unless
    given. Panels of one family next to each other in a cell say the family once
    ("Trofeo Vision 6.86", 11.3")."""

    name: str | tuple[str, str]
    connects: str | tuple[str, str]
    panels: tuple[tuple, ...]


TURZX = ("turing-1.6-usb", '1.6"'), ("turing-2.1-usb", ('2.1" round', '2,1" rund')), (
    "turing-2.8-usb", ('2.8" round', '2,8" rund')), ("turing-4.6-usb", '4.6"'), (
    "turing-5.2-usb", '5.2"'), ("turing-8-usb", '8"'), ("turing-8.8-usb", '8.8"'), (
    "turing-9.2-usb", '9.2"'), ("turing-12.3-usb", '12.3"')  # fmt: skip
SMART_SCREEN = ("turing-2.1", ('2.1" round', '2,1" rund')), ("turing-3.5", '3.5"'), (
    "turing-5", '5"'), ("turing-8", ('8" in the Nox Hummer case', '8" im Gehäuse Nox Hummer')), (
    "turing-8.8", '8.8"')  # fmt: skip
UNIVERSAL = "Universal Screen"
TROFEO = "Trofeo Vision"
BEADAPANEL = tuple(f"beadapanel-{n}" for n in "2 2w 3 4 5 5s 6 7 7s 8 9 11".split())
KRAKEN = tuple(f"nzxt-kraken-{n}" for n in ("z", "2023", "elite-2024", "plus-2024"))
HONGTAI = ("hongtai-480x960", "hongtai-1920x462")

# The READMEs' table, row by row.
README_ROWS = {
    "turzx": Row("Turing / TURZX", VIDEO, TURZX),
    "smart-screen": Row("Turing Smart Screen", COM, SMART_SCREEN),
    "jonsbo": Row("JONSBO", ("USB, DS916 as COM port", "USB, DS916 als COM-Port"), (
        ("jonsbo-zc360-screen", ("ZC-360, each screen its own panel",
                                 "ZC-360, jedes Display ein eigenes Panel")),
        ("jonsbo-zc360", ("ZC-360 as one picture", "ZC-360 als ein Bild")),
        ("jonsbo-ds339", "DS339"), ("jonsbo-ds916", "DS916"), ("jonsbo-tx360", "TX360"),
        ("jonsbo-tf3-pump", "TF3-360SC"),
    )),
    "waveshare": Row("Waveshare USB Monitor", USB, (
        ("waveshare-2.8-udisp", ('2.8", as a USB display', '2,8", als USB-Display')),
    )),
    "usbpcmonitor": Row("UsbPCMonitor", COM, (
        ("usbpcmonitor-3.5", '3.5"'), ("usbpcmonitor-5", '5"'), ("usbpcmonitor-7", '7"'),
    )),
    "xuanfang": Row("XuanFang", COM, (("xuanfang-3.5", '3.5"'),)),
    "kipye": Row("Kipye Qiye", COM, (("kipye-3.5", '3.5"'),)),
    "weact": Row("WeAct Display FS V1", COM, (("weact-0.96", '0.96"'), ("weact-3.5", '3.5"'))),
    "vmax": Row("VMAX", USB, (("vmax-4.6", '4.6"'),)),
    "hongtai": Row("Hongtai / Jungle Leopard", COM, (
        ("majesty-9.16", ('MAJESTY 9.16" (also sold as Jungle Leopard / TZMRIT 9.16")',
                          'MAJESTY 9,16" (auch als Jungle Leopard / TZMRIT 9,16" verkauft)')),
        (HONGTAI, ("Chill Arc 360, MSI EZ Display and more",
                   "Chill Arc 360, MSI EZ Display und mehr")),
    )),
    "lianli": Row("Lian Li", USB, (
        ("lianli-universal-8.8", '8.8"', UNIVERSAL), ("lianli-universal-9.2", '9.2"', UNIVERSAL),
        ("lianli-hydroshift2-lcd", "HydroShift II"), ("lianli-hydroshift2-oled", "OLED Curve"),
    )),
    "thermalright": Row("Thermalright", USB, (
        ("thermalright-trofeo-6.86", '6.86"', TROFEO),
        ("thermalright-trofeo-9.16", '9.16"', TROFEO),
        ("thermalright-trofeo-11.3", '11.3"', TROFEO),
    )),
    "beadapanel": Row("BeadaPanel", USB, ((BEADAPANEL, ("every model", "jedes Modell")),)),
    "kraken": Row("NZXT Kraken", USB, ((KRAKEN, ("with an LCD", "mit LCD")),)),
    "thermaltake": Row("Thermaltake", USB, (("thermaltake-lcd-6", ('6" LCD', '6"-LCD')),)),
    "aigo": Row("AIGO", USB, (
        ("aigo-xingcanchen", ('Xingcanchen case screen, 9.16"',
                              'Gehäusedisplay des Xingcanchen, 9,16"')),
    )),
    "valkyrie": Row("Valkyrie", USB, (
        ("valkyrie-b360gt-vk", ('B360-GT VK cooler screen, 3.95"',
                                'Kühlerdisplay des B360-GT VK, 3,95"')),
        ("valkyrie-b360gt-vk-ms9132", ('B360-GT VK with the MS9132 chip, 3.95"',
                                       'B360-GT VK mit MS9132-Chip, 3,95"')),
        ("valkyrie-vk03-6.2", 'VK03 6.2"'),
    )),
}  # fmt: skip

# The website's columns: its rows (as the README's where it says the same), and their order
# in the column of the verified and in that of the others.
SITE_ROWS = {
    "turzx": Row("Turing / TURZX", VIDEO, (
        TURZX[0], ("turing-2.1-usb", ('2.1" round', 'rund 2,1"')),
        ("turing-2.8-usb", ('2.8" round', 'rund 2,8"')), *TURZX[3:],
    )),
    "smart-screen": Row("Turing Smart Screen", COM, (
        ("turing-2.1", ('2.1" round', 'rund 2,1"')), *SMART_SCREEN[1:],
    )),
    "jonsbo-zc360": Row("JONSBO ZC-360", USB, (
        ("jonsbo-zc360-screen", ("each screen its own panel", "jedes Display ein eigenes Panel")),
    )),
    "jonsbo-ds339": Row("JONSBO DS339", USB, (("jonsbo-ds339", '3.39"'),)),
    "jonsbo-ds916": Row("JONSBO DS916", COM, (("jonsbo-ds916", '9.16"'),)),
    "jonsbo-tx360": Row("JONSBO TX360", USB, (("jonsbo-tx360", '3.95"'),)),
    "jonsbo": Row("JONSBO", USB, (
        ("jonsbo-zc360", ("ZC-360 as one picture", "ZC-360 als ein Bild")),
        ("jonsbo-tf3-pump", "TF3-360SC"),
    )),
    "majesty": Row("MAJESTY", COM, (
        ("majesty-9.16", ('AIO monitor 9.16", also sold as Jungle Leopard / TZMRIT 9.16"',
                          'AIO-Monitor 9,16", auch als Jungle Leopard / TZMRIT 9,16" verkauft')),
    )),
    "hongtai": Row("Hongtai / Jungle Leopard", COM, (
        (HONGTAI, ("Chill Arc 360, MSI EZ Display and more",
                   "Chill Arc 360, MSI EZ Display und weitere")),
    )),
    "waveshare": README_ROWS["waveshare"]._replace(
        name=("Waveshare USB Monitor", "Waveshare USB-Monitor")),
    **{key: README_ROWS[key] for key in (
        "usbpcmonitor", "xuanfang", "kipye", "weact", "vmax", "lianli", "thermalright",
        "beadapanel", "kraken", "thermaltake", "aigo", "valkyrie")},
}  # fmt: skip
SITE_ORDER = {
    "verified": (
        "turzx", "smart-screen", "jonsbo-zc360", "jonsbo-ds339", "jonsbo-ds916", "jonsbo-tx360",
        "lianli",
        "majesty", "thermalright", "weact", "waveshare", "aigo", "valkyrie", "usbpcmonitor",
        "xuanfang", "kipye", "jonsbo", "vmax", "hongtai", "beadapanel", "kraken", "thermaltake",
    ),
    "unverified": (
        "turzx", "smart-screen", "usbpcmonitor", "xuanfang", "kipye", "weact", "jonsbo-zc360",
        "jonsbo-ds339", "jonsbo-ds916", "jonsbo-tx360", "jonsbo", "vmax", "majesty", "hongtai",
        "lianli",
        "thermalright", "beadapanel", "kraken", "thermaltake", "waveshare", "aigo", "valkyrie",
    ),
}  # fmt: skip

# What is not supported yet, written by hand (no model of the catalog): the maker, what of
# it, and how the READMEs' sentence names it where that is not the two together.
NOT_YET = (
    ("GUITION", '3.5"', None),
    ("Fuldho", '3.5"', None),
    ("AX206", ("picture frames", "Bilderrahmen"), (None, "AX206-Bilderrahmen")),
    ("Lian Li", "TL LCD, Galahad II LCD, Lancool 207", (
        "Lian Li's TL LCD, Galahad II LCD and Lancool 207",
        "TL LCD, Galahad II LCD und Lancool 207 von Lian Li")),
)  # fmt: skip

HEAD = (
    ("Brand", "Verified on real panels", "Supported, not yet verified", "Connects as"),
    ("Marke", "Verifiziert auf echten Panels", "Unterstützt, noch nicht verifiziert",
     "Verbunden als"),
)  # fmt: skip
NOT_YET_SAID = (("Not supported yet", ", and "), ("Noch nicht unterstützt", " sowie "))
NONE = "–"
MARK = re.compile(
    r"(<!-- panel-lists: ([\w-]+) .*?-->\n)(.*?)(^[ \t]*<!-- panel-lists: end -->)", re.S | re.M
)


def said(words: str | tuple[str, str], language: int) -> str:
    """Words in a language: the English with decimal commas in German, unless given."""
    if isinstance(words, tuple):
        return words[language]
    return re.sub(r"(\d)\.(\d)", r"\1,\2", words) if language else words


def catalog(path: Path = CATALOG) -> dict[str, str]:
    """Each model's id and whether it is verified, as the website's catalog says."""
    return {model["id"]: model["driver"] for model in json.loads(path.read_text("utf-8"))}


def serial(path: Path = CATALOG) -> set[str]:
    """The models that a computer shows as a COM port: those whose protocol is a serial one."""
    models = json.loads(path.read_text("utf-8"))
    return {model["id"] for model in models if "serial" in model["protocol"].lower()}


def misconnected(rows: dict[str, Row], ports: set[str]) -> list[str]:
    """The rows whose words for how their panels connect are not what the catalog says of
    them: "COM" where a panel of the row is a serial one, "USB" where one is not."""
    wrong = []
    for key, row in rows.items():
        models = [model for panel in row.panels for model in ids(panel)]
        com, usb = any(m in ports for m in models), any(m not in ports for m in models)
        for words in (said(row.connects, 0), said(row.connects, 1)):
            if ("COM" in words) != com or ("USB" in words) != usb:
                serial_ones = sorted(set(models) & ports)
                wrong.append(f"{key} says {words!r}: its serial panels {serial_ones}")
    return wrong


def ids(panel: tuple) -> tuple[str, ...]:
    return (panel[0],) if isinstance(panel[0], str) else panel[0]


def unworded(rows: dict[str, Row], drivers: dict[str, str]) -> list[str]:
    """What is wrong with a table of rows against the catalog: a model in it not once."""
    count = Counter(model for row in rows.values() for panel in row.panels for model in ids(panel))
    return [
        f"{model} is in the table {count[model]} times, not once"
        for model in drivers
        if count[model] != 1
    ] + [f"{model} is not in the catalog" for model in count if model not in drivers]


def verified(panel: tuple, drivers: dict[str, str]) -> bool:
    """Whether the panel (one model, or several named together) is verified."""
    kinds = {drivers[model] for model in ids(panel)}
    if not kinds <= {"supported", "unverified"} or len(kinds) != 1:
        raise ValueError(f"{ids(panel)}: drivers {sorted(kinds)}; name them apart")
    return kinds == {"supported"}


def cell(panels: list[tuple], language: int) -> str:
    """The panels of one cell, in their words: a comma between them, a semicolon where their
    words have a comma of their own; a family named once for those next to each other."""
    shown: list[str] = []
    family_before = None
    for panel in panels:
        family = panel[2] if len(panel) > 2 else None
        words = said(panel[1], language)
        shown.append(f"{family} {words}" if family and family != family_before else words)
        family_before = family
    text = shown[0] if shown else NONE
    for before, words in zip(shown, shown[1:], strict=False):
        text += ("; " if ", " in before or ", " in words else ", ") + words
    return text


def split(row: Row, drivers: dict[str, str], language: int) -> tuple[str, str]:
    """A row's verified panels and its others, each as a cell."""
    yes = [panel for panel in row.panels if verified(panel, drivers)]
    no = [panel for panel in row.panels if not verified(panel, drivers)]
    return cell(yes, language), cell(no, language)


def readme_table(drivers: dict[str, str], language: int) -> str:
    """The READMEs' table and the sentence of what is not supported yet, between blank lines
    (an HTML comment beside a table would end it on GitHub)."""
    lines = ["| " + " | ".join(HEAD[language]) + " |", "|---|---|---|---|"]
    for row in README_ROWS.values():
        yes, no = split(row, drivers, language)
        name, connects = said(row.name, language), said(row.connects, language)
        lines.append(f"| **{name}** | {yes} | {no} | {connects} |")
    first, last = NOT_YET_SAID[language]
    named = [
        readme[language] if readme and readme[language] else f"{maker} {said(what, language)}"
        for maker, what, readme in NOT_YET
    ]
    sentence = f"**{first}:** " + ", ".join(named[:-1]) + last + named[-1] + "."
    # (to 94 columns: so the German breaks where the English does, as they were by hand)
    wrapped = textwrap.fill(sentence, 94, break_long_words=False, break_on_hyphens=False)
    return "\n" + "\n".join(lines) + "\n\n" + wrapped + "\n\n"


def site_column(drivers: dict[str, str], language: int, column: str) -> str:
    """The rows of a column under the website's panel finder, as its list's items."""
    item = (
        '              <li><b>{}</b><span class="chip chip-quiet">{}</span>'
        '<span class="desc">{}</span></li>\n'
    )
    if column == "not-supported":
        return "".join(
            f'              <li><b>{html.escape(maker, False)}</b><span class="desc">'
            f"{html.escape(said(what, language), False)}</span></li>\n"
            for maker, what, _ in NOT_YET
        )
    out = ""
    for key in SITE_ORDER[column]:
        row = SITE_ROWS[key]
        yes, no = split(row, drivers, language)
        shown = yes if column == "verified" else no
        if shown != NONE:
            words = (said(row.name, language), said(row.connects, language), shown)
            out += item.format(*(html.escape(each, False) for each in words))
    return out


def lists(drivers: dict[str, str]) -> dict[str, dict[str, str]]:
    """What stands between the marks of each file, by the marks' names."""
    for rows in (README_ROWS, SITE_ROWS):
        if wrong := unworded(rows, drivers):
            raise ValueError("; ".join(wrong))
    for column, order in SITE_ORDER.items():
        if sorted(order) != sorted(SITE_ROWS):
            raise ValueError(f"SITE_ORDER[{column!r}] does not list every row of SITE_ROWS once")
    made = {page: {"table": readme_table(drivers, language)} for page, language in READMES.items()}
    for page, language in SITE.items():
        made[page] = {
            column: site_column(drivers, language, column)
            for column in ("verified", "unverified", "not-supported")
        }
    return made


def rewritten(text: str, regions: dict[str, str]) -> str:
    """A file's text with its marked lists as they are made."""
    found = [match.group(2) for match in MARK.finditer(text)]
    if sorted(found) != sorted(regions):
        raise ValueError(f"marks {found}, not {sorted(regions)}")
    return MARK.sub(lambda m: m.group(1) + regions[m.group(2)] + m.group(4), text)


def stale(drivers: dict[str, str] | None = None, root: Path = ROOT) -> list[str]:
    """The files whose lists are not as the catalog and the tables make them."""
    made = lists(catalog() if drivers is None else drivers)
    out = []
    for page, regions in made.items():
        text = (root / page).read_text(encoding="utf-8")
        kept = dict(match.group(2, 3) for match in MARK.finditer(text))
        rewritten(text, regions)  # (every mark is there)
        if changed := [name for name in regions if kept[name] != regions[name]]:
            out.append(f"{page}: {', '.join(changed)}")
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    what = parser.add_mutually_exclusive_group(required=True)
    what.add_argument("--write", action="store_true", help="rewrite the lists")
    what.add_argument("--check", action="store_true", help="say which lists are out of date")
    args = parser.parse_args()
    try:
        if wrong := [*misconnected(README_ROWS, serial()), *misconnected(SITE_ROWS, serial())]:
            raise ValueError("; ".join(wrong))
        made = lists(catalog())
        if args.check:
            out = stale()
            for each in out:
                print(f"out of date: {each} (python tools/panel_lists.py --write)")
            return 1 if out else 0
        for page, regions in made.items():
            path = ROOT / page
            text = path.read_text(encoding="utf-8")
            new = rewritten(text, regions)
            if new != text:
                path.write_text(new, encoding="utf-8", newline="\n")
                print(f"wrote {page}")
    except ValueError as error:
        print(f"panel_lists: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
