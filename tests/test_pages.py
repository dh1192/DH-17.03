"""tools/check_pages.py: the README, the website and the release notes name only pictures and
clips that the recipes make, links that lead somewhere, and a website that has every file it
names and loads nothing from another site. And the website's live panel (site/live, made by
tools/web_panel.py: docs/WEBSITE.md) offers what the app and its own files have."""

import gzip
import json
import re
import shutil
import struct
from collections import Counter
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"


@pytest.fixture(scope="module")
def pages():
    with pytest.MonkeyPatch.context() as patch:
        patch.syspath_prepend(str(TOOLS))
        import check_pages

        yield check_pages


@pytest.fixture(scope="module")
def recipes(pages):
    return pages.made()


def test_every_picture_and_clip_the_pages_show_is_made_by_a_recipe(pages, recipes):
    shown = pages.shown()
    assert set(shown) == {*pages.READMES, *pages.SITE, pages.NOTES}  # all of them, read
    assert ("media", "hero.gif") in shown["README.md"]  # the headline over Lumen in video mode
    assert ("media", "hero-de.gif") in shown["README.de.md"]  # (the headline in German)
    assert ("media", "light.webm") in shown["site/index.html"]  # Lumen v2 in video mode on top
    # the German page shows the same, its own where a picture has words (the top, the buttons)
    german = {(folder, name.replace("-de.", ".")) for folder, name in shown["README.de.md"]}
    assert german == shown["README.md"]
    assert shown["site/index.html"] == shown["site/de/index.html"]
    assert pages.check_recipes(recipes=recipes) == []


def test_a_clip_or_picture_no_recipe_makes_is_told(pages, recipes, tmp_path):
    (tmp_path / "README.md").write_text(
        "![a](docs/media/light.gif) ![b](docs/media/nope.gif)\n"
        '<img src="docs/images/hero.png"> <img src="docs/images/old.png">\n',
        encoding="utf-8",
    )
    (tmp_path / "site").mkdir()
    (tmp_path / "site" / "index.html").write_text(
        '<video poster="media/card-ignition.png"><source src="media/card.webm"></video>'
        '<link rel="icon" href="images/icon.png">',
        encoding="utf-8",
    )
    tag = f"{pages.RAW}v0.5.0/docs/media"  # (the release notes: the files of the tag)
    (tmp_path / "CHANGELOG.md").write_text(
        f"![x]({tag}/small-panel.gif) ![y]({tag}/x.gif)", encoding="utf-8"
    )
    assert pages.check_recipes(tmp_path, recipes) == [
        "CHANGELOG.md: media/x.gif is made by no recipe",
        "README.md: images/old.png is made by no recipe",
        "README.md: media/nope.gif is made by no recipe",
        "site/index.html: media/card.webm is made by no recipe",
    ]


def test_every_link_of_the_pages_leads_to_a_file_or_a_heading(pages):
    assert pages.check_links() == []


def test_a_link_to_no_file_or_no_heading_is_told(pages, tmp_path):
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs" / "GUIDE.md").write_text(
        "# Guide\n\n## The app's window\n", encoding="utf-8"
    )
    (tmp_path / "README.md").write_text(
        "## Install and first start\n\n"
        "[a](#install-and-first-start) [b](#nowhere) [c](docs/GUIDE.md#the-apps-window)\n"
        "[d](docs/GUIDE.md#the-window) [e](docs/MISSING.md) [f](https://example.org/#x)\n"
        "```bash\n[g](docs/IN-CODE.md)\n```\n",
        encoding="utf-8",
    )
    assert pages.check_links(tmp_path) == [
        "README.md: #nowhere leads to no heading",
        "README.md: docs/GUIDE.md#the-window leads to no heading",
        "README.md: docs/MISSING.md leads to no file",
    ]


@pytest.mark.parametrize(
    ("heading", "anchor"),
    [
        ("A 30-second tour", "a-30-second-tour"),
        ("Install and first start", "install-and-first-start"),
        ("Unterstützte Panels", "unterstützte-panels"),
        ("The app's window", "the-apps-window"),
        ("Windows sensors (GPU, power, fans)", "windows-sensors-gpu-power-fans"),
        ("`libre-panel doctor` and [more](x.md)", "libre-panel-doctor-and-more"),
    ],
)
def test_headings_get_githubs_anchors(pages, heading, anchor):
    assert pages.slug(heading) == anchor


def fake_repository(root: Path, recipes: dict[str, set[str]], media: bool = True) -> None:
    """The website's sources as the repository has them, with a file of a few bytes for every
    picture and clip the recipes make."""
    shutil.copytree(ROOT / "site", root / "site")
    for folder, names in recipes.items():
        if folder == "media" and not media:
            continue
        (root / "docs" / folder).mkdir(parents=True)
        for name in names:
            (root / "docs" / folder / name).write_bytes(b"x")
    fonts = root / "data" / "fonts"
    fonts.mkdir(parents=True)
    for font in (ROOT / "data" / "fonts").glob("*.ttf"):
        (fonts / font.name).write_bytes(b"x")
    (fonts / "OFL-Barlow.txt").write_text("licence", encoding="utf-8")
    (root / "data" / "assets").mkdir()
    (root / "data" / "assets" / "libre-panel.png").write_bytes(b"x")
    # (what the live panel's data names to be fetched later, as it names them: the app's own)
    shutil.copytree(ROOT / "data" / "assets" / "earth", root / "data" / "assets" / "earth")


def test_the_website_is_put_together_with_every_file_it_names(pages, recipes, tmp_path):
    fake_repository(tmp_path / "repo", recipes)
    site = tmp_path / "site"
    pages.build(tmp_path / "repo", site)
    for path in ("index.html", "de/index.html", "site.css", "site.js", "images/icon.png",
                 "images/social-preview.png", "media/light.webm", "media/light.png",
                 "fonts/Barlow-Regular.ttf", "fonts/OFL-Barlow.txt", "live/panel.js",
                 "live/panel.wasm.gz", "live/panel.pack.gz", "live/panels.json",
                 "live/assets/earth/day.jpg", "live/assets/earth/water.png",
                 "live/licenses/LICENSE-libjpeg-turbo.md",
                 "live/licenses/FTL-freetype.txt"):  # fmt: skip
        assert (site / path).is_file(), path
    assert not (site / "fonts" / "LiberationSans-Regular.ttf").exists()  # only what it uses
    assert not (site / "media" / "themes-tour.webm").exists()  # (made, but no page names it)
    assert not (site / "media" / "themes-tour.gif").exists()
    assert pages.check_site(site) == []


def test_without_the_clips_the_website_is_not_put_together(pages, recipes, tmp_path):
    fake_repository(tmp_path / "repo", recipes, media=False)
    with pytest.raises(FileNotFoundError, match="readme_media"):
        pages.build(tmp_path / "repo", tmp_path / "site")


def test_every_picture_and_clip_of_the_repository_is_named_by_something(pages):
    assert pages.check_named() == []


def test_a_picture_or_clip_nothing_names_is_told(pages, tmp_path):
    for folder in ("media", "images"):
        (tmp_path / "docs" / folder).mkdir(parents=True)
    names = ("media/hero.gif", "media/hero.png", "media/light.webm", "media/encore.png",
             "media/old.gif", "media/tagged.gif", "media/example.gif", "media/test.gif",
             "images/hero.png", "images/panels.png", "images/gone.png")  # fmt: skip
    for name in names:
        (tmp_path / "docs" / name).write_bytes(b"x")
    tag = f"{pages.RAW}v0.5.0/docs/media"  # (the file of the tag: not the one on main)
    (tmp_path / "README.md").write_text(
        '![a](docs/media/hero.gif)\n```html\n<img src="media/example.gif">\n```\n',
        encoding="utf-8",
    )
    (tmp_path / "CHANGELOG.md").write_text(f"![x]({tag}/tagged.gif)", encoding="utf-8")
    (tmp_path / "docs" / "RELEASING.md").write_text(
        "Their posters `hero.png` for less motion.", encoding="utf-8"
    )
    (tmp_path / "site").mkdir()
    (tmp_path / "site" / "index.html").write_text(
        '<video src="media/light.webm"></video>', encoding="utf-8"
    )
    (tmp_path / "tools").mkdir()
    (tmp_path / "tools" / "pictures.py").write_text(
        'TILES = {"tile.png": ("media", "encore.png")}\nOUT = "panels.png"\n', encoding="utf-8"
    )
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests" / "test_x.py").write_text(
        'PATH = "docs/media/test.gif"\n', encoding="utf-8"
    )
    assert pages.check_named(tmp_path) == [
        "docs/media/example.gif is named by nothing: remove it or name it",  # (an example)
        "docs/media/old.gif is named by nothing: remove it or name it",
        "docs/media/tagged.gif is named by nothing: remove it or name it",
        "docs/images/gone.png is named by nothing: remove it or name it",
        "docs/images/panels.png is named by nothing: remove it or name it",  # (made, not read)
    ]


def test_a_website_that_misses_a_file_or_loads_from_elsewhere_is_told(pages, tmp_path):
    (tmp_path / "de").mkdir()
    (tmp_path / "index.html").write_text(
        '<link rel="stylesheet" href="site.css"><link rel="canonical" href="https://a.example/">'
        '<script src="https://cdn.example/x.js"></script><a href="de/">de</a>'
        '<a href="#top">top</a><a href="#gone">gone</a><img src="media/missing.gif" id="top">'
        '<div data-live="live/"></div><div data-panels="live/panels.json"></div>',
        encoding="utf-8",
    )
    (tmp_path / "site.css").write_text(
        '@font-face { src: url("fonts/Barlow-Regular.ttf"); }'
        '.x { background: url("https://fonts.example/x.png"); }',
        encoding="utf-8",
    )
    (tmp_path / "de" / "index.html").write_text('<a href="../">en</a>', encoding="utf-8")
    assert pages.check_site(tmp_path) == [
        "index.html: loads https://cdn.example/x.js from another site",
        "index.html: #gone leads to no id",
        "index.html: media/missing.gif is not there",
        "index.html: live/panel.js is not there",  # (the live panel's program and data,
        "index.html: live/panel.pack.gz is not there",  # which the page's script loads)
        "index.html: live/panel.wasm.gz is not there",
        "index.html: live/panels.json is not there",
        "site.css: loads https://fonts.example/x.png from another site",
        "site.css: fonts/Barlow-Regular.ttf is not there",
    ]


# -- the live panel ----------------------------------------------------------------------------

LIVE = ROOT / "site" / "live"


def offered(page: str) -> dict:
    """What a page's live panel offers: its themes and the panels with theirs."""
    text = (ROOT / page).read_text(encoding="utf-8")
    found = re.search(r'<script type="application/json" id="live-offer">(.*?)</script>', text)
    return json.loads(found.group(1))


def packed() -> dict[str, int]:
    """The files of the live panel's data, each with its length (the pack of
    tools/web_panel.py, as site/live/panel.js reads it)."""
    data = gzip.decompress((LIVE / "panel.pack.gz").read_bytes())
    assert data[:4] == b"LPK1"
    (count,) = struct.unpack_from("<I", data, 4)
    at, files = 8, {}
    for _ in range(count):
        (length,) = struct.unpack_from("<H", data, at)
        name = data[at + 2 : at + 2 + length].decode("utf-8")
        (size,) = struct.unpack_from("<I", data, at + 2 + length)
        files[name] = size
        at += 2 + length + 4
    assert at + sum(files.values()) == len(data)  # the files' bytes follow their list
    return files


def test_the_live_panel_offers_the_apps_own_themes_and_panels():
    from libre_panel.devices.models import MODELS

    english, german = offered("site/index.html"), offered("site/de/index.html")
    models = {model.id for model in MODELS}
    files = packed()
    themes = {path.name for path in (ROOT / "data" / "themes").iterdir() if path.is_dir()}
    assert len(english["panels"]) >= 5
    for panel in english["panels"]:
        assert panel["model"] in models, panel
        assert panel["orientation"] in ("landscape", "portrait")
        for theme in (*panel["themes"], *panel["more"]):
            assert theme in english["themes"], theme  # it has a name on the page
            assert theme in themes, theme  # the app has it
            assert f"themes/{theme}/theme.json" in files, theme  # and the page brings it
    # the German page offers the same, under its own names
    assert [{**panel, "label": ""} for panel in german["panels"]] == [
        {**panel, "label": ""} for panel in english["panels"]
    ]
    assert set(german["themes"]) == set(english["themes"])
    # the fonts the themes are set in and the demo's readings in both languages
    for name in ("fonts/Barlow-Regular.ttf", "demo/readings-en.json", "demo/readings-de.json",
                 "demo/tape.json", "locale/de.json"):  # fmt: skip
        assert files.get(name), name
    # what "show it live" asks for anywhere on the pages can be shown
    for page in pages_of():
        shows = r'data-live-show data-theme="([^"]+)" data-panel="([^"]+)"'
        for theme, panel in re.findall(shows, page):
            (asked,) = [each for each in english["panels"] if each["id"] == panel]
            assert theme in (*asked["themes"], *asked["more"]), (theme, panel)


def unpacked(name: str) -> bytes:
    """A file of the live panel's data."""
    data = gzip.decompress((LIVE / "panel.pack.gz").read_bytes())
    files = packed()
    at = len(data) - sum(files.values())
    for path, size in files.items():
        if path == name:
            return data[at : at + size]
        at += size
    raise KeyError(name)


def has(data, kind: str) -> bool:
    """Whether a theme's data has a widget of this kind in it, or the module that lays one
    out."""
    if isinstance(data, dict):
        if data.get("type") == kind or (data.get("type"), data.get("module")) == ("module", kind):
            return True
        return any(has(value, kind) for value in data.values())
    return isinstance(data, list) and any(has(value, kind) for value in data)


def test_what_only_some_themes_read_comes_later_and_is_the_apps_own(pages, recipes, tmp_path):
    """The earth's maps are 1.2 MB, for the themes with a globe. The data does not carry them:
    it lists them (each with its length, and the themes that read them), the page fetches them
    when such a theme is shown, and the website's build puts the app's own beside the data."""
    listed = json.loads(unpacked("later.json"))
    assert set(listed) == {"earth"}
    earth = ROOT / "data" / "assets" / "earth"
    assert listed["earth"]["files"] == {
        f"assets/earth/{file.name}": file.stat().st_size for file in sorted(earth.iterdir())
    }
    assert not [path for path in packed() if path.startswith("assets/earth/")]  # (not twice)
    readers = sorted(
        theme.parent.name
        for theme in (ROOT / "data" / "themes").glob("*/theme.json")
        if has(json.loads(theme.read_text(encoding="utf-8")), "earth")
    )
    assert listed["earth"]["themes"] == readers and "terra" in readers
    # the worker asks for a theme by its name before the program chooses its version for the
    # panel's size: every version's name begins with its theme's
    themes = set(offered("site/index.html")["themes"])
    for reader in readers:
        assert any(reader == theme or reader.startswith(theme + "-") for theme in themes), reader
    # the build takes them from data/, and the check holds a site to them
    assert pages.later(LIVE / "panel.pack.gz") == listed["earth"]["files"]
    assert pages.later(tmp_path / "none.gz") == {}
    fake_repository(tmp_path / "repo", recipes)
    site = tmp_path / "site"
    pages.build(tmp_path / "repo", site)
    for path, size in listed["earth"]["files"].items():
        assert (site / "live" / path).stat().st_size == size
    (site / "live" / "assets" / "earth" / "night.jpg").write_bytes(b"another")
    (site / "live" / "assets" / "earth" / "day.jpg").unlink()
    assert pages.check_site(site) == [
        f"{page}: {live}assets/earth/{name}"
        for page, live in (("de/index.html", "../live/"), ("index.html", "live/"))
        for name in ("day.jpg is not there", "night.jpg is not the file the data names")
    ]
    workflow = (ROOT / ".github" / "workflows" / "pages.yml").read_text(encoding="utf-8")
    assert '- "data/assets/earth/**"' in workflow  # (changed maps publish the site anew)


def test_what_the_data_takes_from_the_app_is_the_apps_as_it_is_now():
    """The data is made of the app's files (tools/web_panel.py) and kept in the repository, so
    it can fall behind them: a word of the German catalog changed, a theme, a font, and the
    page still has the old one. Every file of the data that the app has under the same path
    is that file, but the fan's pictures, which the tool makes smaller: after a change to
    one of them, `python tools/web_panel.py --only data` makes the data anew."""
    made = "assets/light3d/fan/"  # (at half their side: the test below)

    def lines(data: bytes) -> bytes:
        return data.replace(b"\r\n", b"\n")  # (a checkout on Windows ends a text's lines so)

    stale = [
        path
        for path in packed()
        if not path.startswith(made)
        and (ROOT / "data" / path).is_file()
        and lines(unpacked(path)) != lines((ROOT / "data" / path).read_bytes())
    ]
    assert stale == []
    assert sum((ROOT / "data" / path).is_file() for path in packed()) > 300  # (most of it)


def fan_planes(shape: bytes, core: bytes, gloss: bytes):
    """A position of the rotor as rust/render/src/fan.rs takes its pictures before it averages
    them down: the shape, the core from its floor up and the gloss, each times the shape's
    alpha, and that alpha; 0 to 1."""
    import io

    import numpy as np
    from PIL import Image

    def read(data: bytes):
        pixels = np.asarray(Image.open(io.BytesIO(data)).convert("RGBA")) / 255
        return pixels[..., :3].mean(axis=-1), pixels[..., 3]

    (grey, alpha), (lit, _), (shine, _) = read(shape), read(core), read(gloss)
    lit = np.clip((lit - 0.596) / (1 - 0.596), 0, 1)  # (fan.rs's CORE_FLOOR)
    return np.stack([grey * alpha, lit * alpha, shine * alpha, alpha])


def test_the_data_brings_the_turning_fans_pictures_at_half_their_side():
    """The rotor's pictures are 2.8 MB, more than the program and the rest of its data; the
    data brings them at half their side, where the renderer looks for them beside the fonts.
    What the renderer makes of each pixel is the mean of what it makes of the app's four, as
    near as 8 bits allow (the core a step of its grey further: it is taken from its floor up,
    stretched). The square frame's pictures stay out: no theme frames a fan with them."""
    app = ROOT / "data" / "assets" / "light3d" / "fan"
    # (the tool takes the core from the floor the renderer takes it from: one number in both)
    renderer = (ROOT / "rust" / "render" / "src" / "fan.rs").read_text(encoding="utf-8")
    tool = (ROOT / "tools" / "web_panel.py").read_text(encoding="utf-8")
    floor = re.search(r"^const CORE_FLOOR: f64 = ([0-9.]+);$", renderer, re.M)[1]
    assert re.search(r"^FAN_FLOOR = ([0-9.]+)$", tool, re.M)[1] == floor == "0.596"
    files = packed()
    layers = ("core", "gloss", "shape")
    assert sorted(path for path in files if path.startswith("assets/light3d/")) == [
        f"assets/light3d/fan/rotor_{layer}_{n:02}.png" for layer in layers for n in range(48)
    ]
    assert not [
        theme
        for theme in (ROOT / "data" / "themes").glob("*/theme.json")
        if re.search(r'"frame":\s*"square"', theme.read_text(encoding="utf-8"))
    ]
    for n in (0, 29):
        names = [f"rotor_{layer}_{n:02}.png" for layer in ("shape", "core", "gloss")]
        full = fan_planes(*((app / name).read_bytes() for name in names))
        half = fan_planes(*(unpacked(f"assets/light3d/fan/{name}") for name in names))
        side = full.shape[1]
        assert half.shape == (4, side // 2, side // 2)
        mean = full.reshape(4, side // 2, 2, side // 2, 2).mean(axis=(2, 4))
        apart = abs(half - mean).max(axis=(1, 2)) * 255
        assert (apart <= [0.5 + 1e-6, 0.5 / (1 - 0.596) + 1e-6, 0.5 + 1e-6, 0.5 + 1e-6]).all()


def test_the_data_has_the_time_zones_of_a_world_clocks_places():
    """A world clock without places of its own shows four (the modules' default), each by its
    time zone's file, which a computer has and a browser has not: the data carries those four,
    where the program looks a zone up."""
    modules = (ROOT / "rust" / "theme" / "src" / "modules" / "mod.rs").read_text(encoding="utf-8")
    default = re.search(r'"world",\s*"((?:[^"\\]|\\.)*)"', modules, re.S).group(1)
    zones = re.findall(r"([A-Z][A-Za-z_]+/[A-Za-z_]+) =", default)
    assert len(zones) == 4
    files = packed()
    assert sorted(path for path in files if path.startswith("usr/")) == sorted(
        f"usr/share/zoneinfo/{zone}" for zone in zones
    )
    for zone in zones:
        assert unpacked(f"usr/share/zoneinfo/{zone}")[:4] == b"TZif"


def test_the_live_panels_program_comes_with_the_licences_of_what_is_built_into_it():
    """FreeType and libjpeg-turbo's decoder are compiled into the program the page loads: their
    licences are beside it, as the app's downloads carry them, and the notice the page's foot
    links to says so in the words those licences ask for."""
    licences = {
        file.name: file.read_text(encoding="utf-8") for file in (LIVE / "licenses").iterdir()
    }
    assert sorted(licences) == [
        "FTL-freetype.txt", "LICENSE-freetype.txt", "LICENSE-libjpeg-turbo.md",
        "README-libjpeg.ijg",
    ]  # fmt: skip
    assert "The FreeType Project LICENSE" in licences["FTL-freetype.txt"]
    assert "Independent JPEG Group" in licences["README-libjpeg.ijg"]
    notice = " ".join((ROOT / "NOTICE.md").read_text(encoding="utf-8").split())
    assert "based in part on the work of the Independent JPEG Group" in notice
    assert "The FreeType Project (www.freetype.org)" in notice
    assert "site/live/licenses" in notice
    for page in pages_of():
        assert "blob/main/NOTICE.md" in page


def test_on_a_phone_the_live_panel_starts_as_one_that_fills_the_width(pages):
    """A bar across a phone is a strip. There the panel starts as another (the offer's
    "narrow"), and until it draws the window shows that panel's picture in a frame of its
    shape: the page's source for it, the stylesheet's shape and the frames the recipe draws
    are all the catalog's size of that panel."""
    import readme_images
    from PIL import Image

    catalog = json.loads((LIVE / "panels.json").read_text(encoding="utf-8"))
    english, german = offered("site/index.html"), offered("site/de/index.html")
    assert english["narrow"] == german["narrow"]
    (panel,) = [each for each in english["panels"] if each["id"] == english["narrow"]]
    theme = english["panels"][0]["themes"][0]
    assert panel["themes"][0] == theme  # the same theme as on a wide window, on another panel
    assert panel["orientation"] == "landscape"
    (model,) = [model for model in catalog if model["id"] == panel["model"]]
    size = (model["width"], model["height"])
    (name,) = [
        name
        for name, (shown, on, frames) in readme_images.ON_PANELS.items()
        if (shown, on, frames) == (theme, panel["model"], size)
    ]
    source = (
        '<source media="(max-width: 600px)" srcset="{up}images/{name}" width="{w}" height="{h}">'
    )
    for page, up in zip(pages_of(), ("", "../"), strict=True):
        assert source.format(up=up, name=name, w=size[0], h=size[1]) in page
    css = (ROOT / "site" / "site.css").read_text(encoding="utf-8")
    assert f".device {{ --ar: {size[0]} / {size[1]}; }}" in css
    with Image.open(ROOT / "docs" / "images" / name) as picture:
        assert picture.size == size


def listed(page: str) -> list[tuple[str, str, str]]:
    """The panels a README or a page of the website lists by maker: each row's maker, what it
    says is verified and what it says is not yet."""
    text = (ROOT / page).read_text(encoding="utf-8")
    if page.endswith(".md"):
        (table,) = re.findall(r"^\| (?:Brand|Marke) \|.*\n\|[-|]+\|\n((?:\|.*\n)+)", text, re.M)
        return re.findall(r"^\| \*\*(.+?)\*\* \| (.*?) \| (.*?) \| .*? \|$", table, re.M)
    (makers,) = re.findall(r'<details[^>]* id="makers".*?</details>', text, re.S)
    verified, not_yet, *_ = re.findall(r'<ul class="makers">(.*?)</ul>', makers, re.S)
    row = r'<li><b>(.*?)</b>.*?<span class="desc">(.*?)</span></li>'
    return [(maker, said, "") for maker, said in re.findall(row, verified)] + [
        (maker, "", said) for maker, said in re.findall(row, not_yet)
    ]


@pytest.fixture(scope="module")
def panel_lists():
    with pytest.MonkeyPatch.context() as patch:
        patch.syspath_prepend(str(TOOLS))
        import panel_lists

        yield panel_lists


def test_the_lists_of_panels_by_maker_are_as_the_tool_writes_them(panel_lists, tmp_path):
    """The READMEs' table of supported panels and the website's columns by maker are written
    by tools/panel_lists.py from the catalog: after a model is added or confirmed,
    `python tools/web_panel.py --only catalog` and `python tools/panel_lists.py --write`."""
    assert panel_lists.stale() == []
    for page in (*panel_lists.READMES, *panel_lists.SITE):
        assert len(listed(page)) >= 17, page
        (tmp_path / page).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(ROOT / page, tmp_path / page)
    # a list changed by hand is told
    readme = tmp_path / "README.md"
    readme.write_text(readme.read_text("utf-8").replace('9.2", 12.3"', '9.2"'), "utf-8")
    assert panel_lists.stale(root=tmp_path) == ["README.md: table"]


def test_every_model_of_the_catalog_is_worded_once_in_each_list(panel_lists):
    drivers = panel_lists.catalog()
    for rows in (panel_lists.README_ROWS, panel_lists.SITE_ROWS):
        named = Counter(
            model
            for row in rows.values()
            for panel in row.panels
            for model in panel_lists.ids(panel)
        )
        assert named == Counter(set(drivers)), sorted(set(named) ^ set(drivers))
    for order in panel_lists.SITE_ORDER.values():
        assert sorted(order) == sorted(panel_lists.SITE_ROWS)
    # a model new to the catalog cannot be left out of the lists
    with pytest.raises(ValueError, match="new-model is in the table 0 times"):
        panel_lists.lists({**drivers, "new-model": "unverified"})
    # how a row says its panels connect is what the catalog says of them: a COM port for a
    # serial panel, USB for the others (the README's JONSBO row has both)
    ports = panel_lists.serial()
    assert "jonsbo-ds916" in ports and "jonsbo-ds339" not in ports
    for rows in (panel_lists.README_ROWS, panel_lists.SITE_ROWS):
        assert panel_lists.misconnected(rows, ports) == []
    assert panel_lists.misconnected(panel_lists.README_ROWS, ports - {"jonsbo-ds916"}) == [
        "jonsbo says 'USB, DS916 as COM port': its serial panels []",
        "jonsbo says 'USB, DS916 als COM-Port': its serial panels []",
    ]


def test_a_models_column_follows_its_driver(panel_lists):
    """Each model stands among the verified in the lists when the catalog calls it supported,
    among those not yet verified otherwise, and moves when it is confirmed."""
    drivers = panel_lists.catalog()
    lists = (
        ("README.md", 0, panel_lists.README_ROWS),
        ("README.de.md", 1, panel_lists.README_ROWS),
        ("site/index.html", 0, panel_lists.SITE_ROWS),
        ("site/de/index.html", 1, panel_lists.SITE_ROWS),
    )
    for page, language, rows in lists:
        shown = listed(page)
        for row in rows.values():
            name = panel_lists.said(row.name, language)
            yes = [said for maker, said, _ in shown if maker == name]
            no = [later for maker, _, later in shown if maker == name]
            for panel in row.panels:
                family = f"(?:{panel[2]} )?" if len(panel) > 2 else ""
                words = re.escape(panel_lists.said(panel[1], language))
                each = re.compile(rf"(?:^|[,;] ){family}{words}(?:$|[,;] )")
                supported = {drivers[model] for model in panel_lists.ids(panel)} == {"supported"}
                assert any(map(each.search, yes)) == supported, (page, panel)
                assert any(map(each.search, no)) != supported, (page, panel)
    # confirmed, a model moves to the verified ones, in its place among its row's panels
    made = panel_lists.lists({**drivers, "turing-2.1-usb": "supported", "vmax-4.6": "supported"})
    table = made["README.md"]["table"]
    assert '| **Turing / TURZX** | 2.1" round, 8.8", 9.2", 12.3" | 1.6", 2.8" round,' in table
    assert '| **VMAX** | 4.6" | – | USB |' in table
    assert "<b>VMAX</b>" in made["site/de/index.html"]["verified"]
    assert "<b>VMAX</b>" not in made["site/de/index.html"]["unverified"]
    # panels named together are confirmed together, or named apart
    with pytest.raises(ValueError, match="name them apart"):
        panel_lists.lists({**drivers, "beadapanel-2": "supported"})


def test_the_readmes_picture_of_every_panel_shows_the_panels_the_live_panel_offers(pages):
    """docs/images/live-panels.png leads to the website's live panel: it shows Lumen v2 on
    the panels that panel offers, each as it is mounted there."""
    import readme_images

    catalog = {
        model["id"]: (model["width"], model["height"])
        for model in json.loads((LIVE / "panels.json").read_text(encoding="utf-8"))
    }
    offer = offered("site/index.html")["panels"]
    assert [panel["id"] for panel in offer] == list(readme_images.LIVE_PANELS)
    for panel in offer:
        theme, model, frames = readme_images.LIVE_PANELS[panel["id"]]
        assert model == panel["model"], panel
        wide, high = catalog[model]
        assert frames == ((high, wide) if panel["orientation"] == "portrait" else (wide, high))
        assert theme.startswith(offer[0]["themes"][0]), theme  # the theme, or its version
        assert (ROOT / "data" / "themes" / theme / "theme.json").is_file(), theme
    for page in ("README.md", "README.de.md"):
        text = (ROOT / page).read_text(encoding="utf-8")
        assert 'src="docs/images/live-panels.png"' in text, page
        # and on a narrow window the top is the phone's own
        assert re.search(
            r'<source media="\(max-width: 600px\)" srcset="docs/images/hero-phone(-de)?\.png">',
            text,
        ), page


def test_the_picture_of_the_supported_panels_is_drawn_of_the_readmes_table(pages):
    """The READMEs show their table of supported panels as a picture, and keep the table
    under it, folded away: the picture is drawn of that table (tools/readme_images.py), wide
    and for a narrow window, and says which table it was drawn of. After a change to the
    table: `python tools/readme_images.py --only panels.png panels-de.png panels-phone.png
    panels-phone-de.png`."""
    import numpy as np
    import readme_images
    from PIL import Image

    for language, page in readme_images.READMES.items():
        table = readme_images.panels_table(language)
        assert [tuple(row[:3]) for row in table["rows"]] == listed(page)  # every maker's row
        assert len(table["head"]) == 2 and all(table["none"])
        text = (ROOT / page).read_text(encoding="utf-8")
        for name, (of, narrow) in readme_images.PANEL_LISTS.items():
            if of != language:
                continue
            shown = f'srcset="docs/images/{name}"' if narrow else f'src="docs/images/{name}"'
            assert shown in text, (page, name)
            with Image.open(ROOT / "docs" / "images" / name) as kept:
                assert kept.text.get("libre-panel-table") == readme_images.panels_digest(of), (
                    f"{name} was drawn of another table: make it anew"
                )
                assert kept.width == (1000 if narrow else 2000)
    # drawn: a card for each maker, a lit dot where panels are verified, a ring where not yet
    table = readme_images.panels_table("en")
    wide, narrow = (readme_images.panels_picture("en", flag) for flag in (False, True))
    assert wide.width == 2000 and narrow.width == 1000 and narrow.height > 2 * wide.height
    drawn = np.asarray(wide, np.int16)
    lit = np.all(drawn == (52, 211, 153), axis=-1).sum()
    ring = np.all(drawn == (245, 196, 107), axis=-1).sum()
    verified = sum(1 for row in table["rows"] if row[1] != "–") + 1  # (and the one that says so)
    others = sum(1 for row in table["rows"] if row[2] != "–") + 1
    assert verified * 300 < lit < verified * 900, lit  # a dot of 13 px across each
    assert others * 60 < ring < others * 600, ring
    german = readme_images.panels_picture("de")
    assert german.size != wide.size or np.asarray(german).tobytes() != np.asarray(wide).tobytes()


def pages_of() -> list[str]:
    return [
        (ROOT / page).read_text(encoding="utf-8")
        for page in ("site/index.html", "site/de/index.html")
    ]


def test_the_numbers_the_pages_state_are_those_of_the_files():
    listed = json.loads((LIVE / "panels.json").read_text(encoding="utf-8"))
    models, makers = len(listed), len({model["vendor"] for model in listed})
    program = (LIVE / "panel.wasm.gz").stat().st_size
    both = program + (LIVE / "panel.pack.gz").stat().st_size
    english, german = pages_of()
    assert f"<b>{models}</b><span>panel models from {makers} makers</span>" in english
    assert f"<b>{models}</b><span>Panel-Modelle von {makers} Herstellern</span>" in german
    for page, point in ((english, "."), (german, ",")):
        sizes = [f"{size / 1e6:.1f} MB".replace(".", point) for size in (program, both)]
        assert f"{sizes[0]} for the program, {sizes[1]} with" in page or (
            f"{sizes[0]} für das Programm, {sizes[1]} mit" in page
        )
        assert page.count(f"({sizes[1]})") == 2  # (the words of loading and of waiting)


def test_the_panel_models_and_the_looks_the_readmes_and_the_site_state_are_those_of_the_files():
    """The panel models are the catalog's (site/live/panels.json, held to it above), and the
    colour worlds are the looks the Look view lists: every one in rust/theme's LOOKS_JSON."""
    models = len(json.loads((LIVE / "panels.json").read_text(encoding="utf-8")))
    design = (ROOT / "rust" / "theme" / "src" / "design.rs").read_text(encoding="utf-8")
    table = re.search(r'LOOKS_JSON: &str = r###"(.*?)"###', design).group(1)
    looks = len(json.loads(table))
    words = {6: ("six", "sechs"), 7: ("seven", "sieben"), 8: ("eight", "acht"), 9: ("nine", "neun")}
    english, german = words[looks]
    readme, readme_de = (
        (ROOT / name).read_text(encoding="utf-8") for name in ("README.md", "README.de.md")
    )
    assert f"the drivers of all {models} panel models" in readme
    assert f"die Treiber aller {models} Panel-Modelle" in readme_de
    assert f"<b>Look</b>: {english} colour worlds" in readme
    assert f"<b>Look</b>: {german} Farbwelten" in readme_de
    site, site_de = pages_of()
    assert f"<strong>Look</strong>{english.capitalize()} colour worlds" in site
    assert f"<strong>Look</strong>{german.capitalize()} Farbwelten" in site_de
    assert f" · {looks} looks</span>" in site and f" · {looks} Looks</span>" in site_de


def test_the_panel_finder_lists_the_catalog_as_it_is():
    """site/live/panels.json is what the website says of every panel; when a model is added
    or confirmed, `python tools/web_panel.py --only catalog` writes it anew."""
    from libre_panel.devices.models import MODELS

    listed = json.loads((LIVE / "panels.json").read_text(encoding="utf-8"))
    assert {(model["id"], model["driver"]) for model in listed} == {
        (model.id, model.driver) for model in MODELS
    }
    for model in listed:
        assert model["width"] >= model["height"] > 0, model  # (as it lies: landscape)
        assert model["label"] and model["vendor"], model
