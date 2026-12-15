"""Check the README, the website and the release notes against what a release makes; put the
website together.

    python tools/check_pages.py                  # every picture and link the pages name
    python tools/check_pages.py --build _site    # the website in _site, and every file it names

The pages are written against docs/media (the clips of tools/readme_media.py) and docs/images
(the pictures of tools/readme_images.py). The release makes those files, so until it has, a
path that no recipe makes would only show as a broken picture on the published page: this
says so before. It also says which file of those two folders nothing names any more (no page,
no document, no test or tool), so that a clip a page stopped showing goes instead of staying
in every clone. The first form imports the recipes (it needs the package and Pillow); the
second needs nothing but Python, for the website's workflow. The website's live panel
(site/live, made by tools/web_panel.py: docs/WEBSITE.md) is part of site/ and checked with it;
what its data names to be fetched later (the earth's maps) is the app's own, taken from data/.
"""

from __future__ import annotations

import argparse
import gzip
import html
import json
import re
import shutil
import struct
import sys
from collections.abc import Iterator
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
READMES = ("README.md", "README.de.md")
SITE = ("site/index.html", "site/de/index.html")
NOTES = "CHANGELOG.md"
RAW = "https://raw.githubusercontent.com/syntensa/libre-panel/"
# The files tools/readme_media.py makes of each clip (its publish()): the GIF, the poster and
# the two videos.
CLIP_FILES = ("gif", "png", "mp4", "webm")
# What the website takes from elsewhere in the repository than docs/images and docs/media.
ICON = "data/assets/libre-panel.png"
FONTS = "data/fonts"

_ATTR = re.compile(r'\b(?:src|href|poster|data-poster|srcset)="([^"]*)"')
# The live panel: the folder a page names for it (data-live) and what the page's script and
# its worker load from there; the catalog the panel finder reads (data-panels).
_LIVE = re.compile(r'\bdata-live="([^"]*)"')
_PANELS = re.compile(r'\bdata-panels="([^"]*)"')
LIVE_FILES = ("panel.js", "panel.wasm.gz", "panel.pack.gz")
# The live panel's data, and the file in it that lists what the page fetches later.
PACK, LATER = "panel.pack.gz", "later.json"
_CSS_URL = re.compile(r'url\(\s*["\']?([^"\')]+)["\']?\s*\)')
_MD_LINK = re.compile(r"\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)")
_HEADING = re.compile(r"^(#{1,6})\s+(.+?)\s*#*\s*$")
_FENCE = re.compile(r"^\s*(```|~~~)")
# Who may name a picture or a clip besides the READMEs and the release notes: the documents
# (docs/), the website, and the code that reads them (tests, tools, the app's sources, its
# data, the packaging, the workflows); the kept answers of the tests are no such code.
FOLDERS = ("media", "images")
CODE = ("tests", "tools", "src", "rust", "data", "packaging", ".github")
SKIP = {"golden", "target", "node_modules", "__pycache__", ".git"}
TEXT = {".md", ".html", ".js", ".mjs", ".css", ".json", ".py", ".rs", ".toml", ".yml", ".yaml",
        ".txt", ".cfg", ".ini", ".sh", ".ps1", ".iss", ".nsi", ".spec", ".desktop",
        ".xml"}  # fmt: skip
# A picture's or a clip's name, with the folder it is in where one is written before it
# ("docs/media/hero.gif", "images/hero.png", or "hero.png" alone).
_NAME = re.compile(
    r"(?<![\w.-])(?:([\w-]+)/)?([\w-]+(?:\.[\w-]+)*\.(?:gif|png|mp4|webm|svg))(?![\w-])"
)
# What a tool takes from one of the folders as ("media", "name") (tools/readme_images.py's
# tiles, made of the clips' posters).
_PAIR = re.compile(r'\(\s*"(media|images)",\s*"([^"/]+)"')


def _targets(text: str) -> Iterator[str]:
    """Every address a page names: HTML attributes, Markdown links and pictures, CSS url()."""
    for pattern in (_ATTR, _MD_LINK, _CSS_URL):
        for match in pattern.finditer(text):
            for part in match.group(1).split(","):  # (a srcset may list several)
                address = html.unescape(part.strip().split(" ")[0])
                if address:
                    yield address


def _local(address: str) -> bool:
    return not re.match(r"^(?:[a-z][a-z0-9+.-]*:|//|#)", address, re.IGNORECASE)


def _without_code(text: str) -> str:
    """Markdown without its fenced code: a command in a block is no link."""
    out, fenced = [], False
    for line in text.splitlines():
        if _FENCE.match(line):
            fenced = not fenced
            continue
        if not fenced:
            out.append(line)
    return "\n".join(out)


# -- what the pages show ---------------------------------------------------------------------


def shown(root: Path = ROOT) -> dict[str, set[tuple[str, str]]]:
    """The pictures and clips each page shows, as (folder, file) with folder "media" or
    "images": docs/... in the READMEs, media/... and images/... on the website, and the
    release's own copies in the release notes (raw.githubusercontent.com on the tag)."""
    found: dict[str, set[tuple[str, str]]] = {}
    for name in READMES + SITE + (NOTES,):
        page = root / name
        if not page.exists():
            continue
        text = page.read_text(encoding="utf-8")
        files = found.setdefault(name, set())
        for address in _targets(text):
            if address.startswith(RAW):
                address = "/".join(address[len(RAW) :].split("/")[1:])  # without the tag
            elif not _local(address):
                continue
            address = address.split("#")[0].split("?")[0]
            if name in SITE:
                address = re.sub(r"^(?:\.\./)+", "", address)
                match = re.fullmatch(r"(media|images)/([^/]+)", address)
            else:
                match = re.fullmatch(r"docs/(media|images)/([^/]+)", address)
            if match:
                files.add((match.group(1), match.group(2)))
    return found


def made() -> dict[str, set[str]]:
    """What the recipes make: {"media": names, "images": names}. Imports the tools."""
    saved = list(sys.path)
    sys.path[:0] = [str(ROOT / "tools"), str(ROOT / "src")]
    try:
        import readme_images
        import readme_media
    finally:
        sys.path[:] = saved
    clips = {f"{clip}.{kind}" for clip in readme_media.clips() for kind in CLIP_FILES}
    return {"media": clips, "images": set(readme_images.pictures())}


def check_recipes(root: Path = ROOT, recipes: dict[str, set[str]] | None = None) -> list[str]:
    """A line for every picture or clip a page shows that no recipe makes."""
    recipes = recipes if recipes is not None else made()
    problems = []
    for page, files in sorted(shown(root).items()):
        for folder, name in sorted(files):
            if page in SITE and (folder, name) == ("images", "icon.png"):
                continue  # the app's icon, from the package
            if name not in recipes[folder]:
                problems.append(f"{page}: {folder}/{name} is made by no recipe")
    return problems


def _names(text: str, alone: bool) -> set[tuple[str, str]]:
    """The pictures and clips ``text`` names, as (folder, file). A name with its folder before
    it names the file of that folder; ``alone``, a name without a folder names the file of
    either (a document says "`hero-de.gif`"); a name in another folder names neither."""
    found = {(m.group(1), m.group(2)) for m in _PAIR.finditer(text)}
    for match in _NAME.finditer(text):
        folder, name = match.groups()
        if folder in FOLDERS:
            found.add((folder, name))
        elif folder is None and alone:
            found |= {(each, name) for each in FOLDERS}
    return found


def _texts(root: Path, top: str) -> Iterator[Path]:
    """The text files under ``root/top``, without build folders or the tests' kept answers."""
    for path in sorted((root / top).rglob("*")):
        relative = path.relative_to(root).parts
        if path.suffix in TEXT and not SKIP & set(relative) and path.is_file():
            yield path


def named(root: Path = ROOT) -> set[tuple[str, str]]:
    """Every picture and clip something in the repository names, as (folder, file): the
    READMEs, the documents and the website by the file's name; the release notes by a link of
    their own to docs/ (not one to raw.githubusercontent.com: that is the file of a tag, which
    stays there whatever happens on main); the code by the file's name with its folder
    ("docs/media/hero.gif", "media/hero.gif") or as ("media", "hero.gif"), as it reads it."""
    found: set[tuple[str, str]] = set()
    documents = [root / name for name in READMES] + list(_texts(root, "docs"))
    for page in documents:
        if page.is_file():
            found |= _names(_without_code(page.read_text(encoding="utf-8")), alone=True)
    for page in _texts(root, "site"):
        found |= _names(page.read_text(encoding="utf-8", errors="replace"), alone=True)
    notes = root / NOTES
    if notes.is_file():
        local = [a for a in _targets(notes.read_text(encoding="utf-8")) if _local(a)]
        found |= _names("\n".join(local), alone=False)
    for top in CODE:
        for path in _texts(root, top):
            found |= _names(path.read_text(encoding="utf-8", errors="replace"), alone=False)
    return found


def check_named(root: Path = ROOT) -> list[str]:
    """A line for every file of docs/media and docs/images that nothing names (:func:`named`,
    the rule tools/readme_media.py writes there by too): a clip a page stopped showing, a
    picture no page took up. Each is in every clone of the repository and every new version of
    it too, so it goes (or a page names it)."""
    names, problems = named(root), []
    for folder in FOLDERS:
        for path in sorted((root / "docs" / folder).glob("*")):
            if path.is_file() and (folder, path.name) not in names:
                problems.append(
                    f"docs/{folder}/{path.name} is named by nothing: remove it or name it"
                )
    return problems


# -- links -------------------------------------------------------------------------------------


def slug(heading: str) -> str:
    """The anchor GitHub gives a heading: its text in lower case, without punctuation, with
    a hyphen for each space."""
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", heading)  # a link: its text
    text = re.sub(r"<[^>]+>", "", text).replace("`", "")
    text = html.unescape(text).strip().lower()
    return re.sub(r"[^\w\- ]", "", text).replace(" ", "-")


def anchors(page: Path) -> set[str]:
    """The anchors of a Markdown file (GitHub's, numbered when a heading comes again) or of an
    HTML page (its ids)."""
    text = page.read_text(encoding="utf-8")
    if page.suffix != ".md":
        return set(re.findall(r'\bid="([^"]+)"', text))
    found: set[str] = set()
    seen: dict[str, int] = {}
    for line in _without_code(text).splitlines():
        match = _HEADING.match(line)
        if not match:
            continue
        base = slug(match.group(2))
        count = seen.get(base, 0)
        seen[base] = count + 1
        found.add(base if count == 0 else f"{base}-{count}")
    return found


def check_links(root: Path = ROOT) -> list[str]:
    """A line for every link of the READMEs, the release notes and the website that leads to no
    file or no anchor in the repository (docs/media and docs/images aside: the recipes make
    them, see :func:`check_recipes`)."""
    problems = []
    for name in READMES + (NOTES,) + SITE:
        page = root / name
        if not page.exists():
            continue
        text = page.read_text(encoding="utf-8")
        if page.suffix == ".md":
            text = _without_code(text)
        for address in _targets(text):
            if address.startswith("#"):
                target, anchor = page, address[1:]
            elif _local(address):
                path, _, anchor = address.partition("#")
                path = path.split("?")[0]
                if name in SITE:
                    continue  # (the website's own files: see check_site)
                if re.match(r"docs/(media|images)/", path):
                    continue
                target = root / path
                if not target.exists():
                    problems.append(f"{name}: {address} leads to no file")
                    continue
            else:
                continue
            if anchor and target.is_file() and target.suffix in (".md", ".html"):
                if anchor not in anchors(target):
                    problems.append(f"{name}: {address} leads to no heading")
    return problems


# -- the website -------------------------------------------------------------------------------


def later(pack: Path) -> dict[str, int]:
    """What the live panel's data names to be fetched later: each file's path (under data/ in
    the repository, beside the data on the website) with its length. Nothing where there is
    no such data, or none that lists any (tools/web_panel.py's pack: "LPK1", how many files,
    each one's path and length, then what is in them)."""
    try:
        data = gzip.decompress(pack.read_bytes())
    except (OSError, EOFError):
        return {}
    if data[:4] != b"LPK1":
        return {}
    (count,) = struct.unpack_from("<I", data, 4)
    at, index = 8, []
    for _ in range(count):
        (length,) = struct.unpack_from("<H", data, at)
        name = data[at + 2 : at + 2 + length].decode("utf-8")
        index.append((name, struct.unpack_from("<I", data, at + 2 + length)[0]))
        at += 6 + length
    for name, size in index:
        if name == LATER:
            listed = json.loads(data[at : at + size])
            return {path: n for kind in listed.values() for path, n in kind["files"].items()}
        at += size
    return {}


def build(root: Path, out: Path) -> None:
    """The website as it is published: site/, in images/ and media/ the pictures and clips its
    pages name (of docs/images and docs/media, not the others: :func:`check_site` says which
    one a page names that is not there), the icon and the fonts the stylesheet names, and
    beside the live panel's data what it names to be fetched later.
    Raises FileNotFoundError when docs/media, a font or one of those is missing."""
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(root / "site", out)
    if not any((root / "docs" / "media").glob("*")):
        raise FileNotFoundError(
            "docs/media has no clips: make them with tools/readme_media.py (docs/RELEASING.md)"
        )
    wanted: set[tuple[str, str]] = set()
    for page in _texts(root, "site"):  # (the social preview by the site's own address too)
        wanted |= _names(page.read_text(encoding="utf-8", errors="replace"), alone=False)
    for folder in FOLDERS:
        (out / folder).mkdir()
    for folder, name in sorted(wanted):
        source = root / "docs" / folder / name
        if source.is_file():
            shutil.copy2(source, out / folder / name)
    shutil.copy2(root / ICON, out / "images" / "icon.png")
    (out / "fonts").mkdir()
    css = (root / "site" / "site.css").read_text(encoding="utf-8")
    fonts = sorted({Path(url).name for url in _CSS_URL.findall(css) if url.startswith("fonts/")})
    for font in fonts:
        shutil.copy2(root / FONTS / font, out / "fonts" / font)
    for licence in (root / FONTS).glob("OFL-*.txt"):
        shutil.copy2(licence, out / "fonts" / licence.name)
    for live in sorted(pack.parent for pack in out.rglob(PACK)):
        for path in later(live / PACK):
            (live / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(root / "data" / path, live / path)


def check_site(site: Path) -> list[str]:
    """A line for every file a page or the stylesheet of the website ``site`` names that is not
    there (the live panel's program and data among them), every anchor of its own that leads
    nowhere, and everything it would load from another site (it loads nothing from elsewhere:
    fonts, pictures and scripts are its own)."""
    problems = []
    for page in sorted([*site.rglob("*.html"), *site.rglob("*.css")]):
        text = page.read_text(encoding="utf-8")
        where = page.relative_to(site).as_posix()  # (as the page is addressed, on Windows too)
        loads = set(re.findall(r'<(?:img|video|source|script)\b[^>]*\bsrc="([^"]+)"', text))
        for tag in re.findall(r"<link\b[^>]*>", text):  # (not canonical or alternate: no load)
            rel, href = re.search(r'\brel="([^"]+)"', tag), re.search(r'\bhref="([^"]+)"', tag)
            if rel and href and set(rel.group(1).split()) & {"stylesheet", "preload", "icon"}:
                loads.add(href.group(1))
        loads |= set(re.findall(r'\bposter="([^"]+)"', text))
        for sources in re.findall(r'\bsrcset="([^"]+)"', text):
            loads |= {part.strip().split(" ")[0] for part in sources.split(",") if part.strip()}
        loads |= set(_CSS_URL.findall(text))
        for address in sorted(loads):
            if not _local(address) and not address.startswith("#"):
                problems.append(f"{where}: loads {address} from another site")
        ids = set(re.findall(r'\bid="([^"]+)"', text))
        for address in _targets(text):
            if address.startswith("#"):
                if address[1:] and address[1:] not in ids:
                    problems.append(f"{where}: {address} leads to no id")
                continue
            if not _local(address):
                continue
            path = address.split("#")[0].split("?")[0]
            target = (page.parent / path).resolve()
            if path.endswith("/"):
                target = target / "index.html"
            if not target.exists():
                problems.append(f"{where}: {address} is not there")
        named = [folder + name for folder in _LIVE.findall(text) for name in LIVE_FILES]
        for address in sorted({*named, *_PANELS.findall(text)}):
            if not _local(address):
                problems.append(f"{where}: loads {address} from another site")
            elif not (page.parent / address).resolve().is_file():
                problems.append(f"{where}: {address} is not there")
        # what the live panel's data names to be fetched later, each with the length it states
        for folder in sorted(set(_LIVE.findall(text))):
            if not _local(folder):
                continue
            for path, size in later(page.parent / folder / PACK).items():
                file = (page.parent / folder / path).resolve()
                if not file.is_file():
                    problems.append(f"{where}: {folder}{path} is not there")
                elif file.stat().st_size != size:
                    problems.append(f"{where}: {folder}{path} is not the file the data names")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--build", type=Path, metavar="DIR", help="put the website together in DIR")
    args = parser.parse_args(argv)
    if args.build:
        try:
            build(ROOT, args.build)
        except FileNotFoundError as error:
            print(f"error: {error}", file=sys.stderr)
            return 1
        problems = check_site(args.build)
    else:
        problems = check_recipes() + check_links() + check_named()
    for line in problems:
        print(line, file=sys.stderr)
    print(f"{len(problems)} problem(s)" if problems else "all pictures, clips and links are there")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
