"""Put the time zones the Windows downloads bring into a folder, for the build.

    python packaging/zones.py FOLDER [--tzdata DIR]

Windows has no zone files that Python's zoneinfo reads: it finds the zones in the tzdata
package, which the Python app's downloads carried and the plugin host still carries
(packaging/pyinstaller/libre-panel-plugins.spec). The Rust app looks for the same files in
``tzdata`` of its own files (share/libre-panel), by the same rules (rust/py/src/zoneinfo.rs).
This copies them out of a tzdata package (DIR; by default the one this Python imports, which
the build's pip installed with Libre Panel's package) as the package has them,
``zoneinfo/<key>``: its TZif files, not its Python code nor its other files (tzdata.zi,
zone.tab and the like, which are no zone either way). ``SOURCES.txt`` beside them says which
release they are and on what terms. It fails, and leaves no FOLDER, where FOLDER is there
already or a key the package lists (its file ``zones``) has no TZif file.
"""

from __future__ import annotations

import argparse
import importlib.util
import re
import shutil
import sys
from pathlib import Path

TZIF = b"TZif"  # how a zone's file begins (RFC 8536)


class ZonesError(Exception):
    pass


def installed() -> Path:
    """The tzdata package this Python imports (as zoneinfo does where its search path has a
    key not)."""
    spec = importlib.util.find_spec("tzdata")
    if spec is None or not spec.submodule_search_locations:
        raise ZonesError("no tzdata package here (pip installs it with Libre Panel on Windows)")
    return Path(next(iter(spec.submodule_search_locations)))


def versions(package: Path) -> tuple[str, str]:
    """The package's version and the IANA release it compiles, as its __init__.py says them
    (read, not run)."""
    try:
        text = (package / "__init__.py").read_text(encoding="utf-8")
    except OSError as exc:
        raise ZonesError(f"{package} is no tzdata package: {exc}") from exc
    found = [re.search(rf'^{name} = "([^"]+)"', text, re.M)
             for name in ("__version__", "IANA_VERSION")]  # fmt: skip
    if not all(found):
        raise ZonesError(f"{package}/__init__.py does not say its version and IANA release")
    return found[0][1], found[1][1]


def copy(package: Path, folder: Path) -> tuple[list[str], int]:
    """The zones of ``package`` into the new ``folder``; their keys and their bytes."""
    version, release = versions(package)
    try:
        listed = (package / "zones").read_text(encoding="utf-8").split()
    except OSError as exc:
        raise ZonesError(f"{package} lists no zones: {exc}") from exc
    try:
        folder.mkdir(parents=True)
    except FileExistsError as exc:
        raise ZonesError(f"{folder} is there already") from exc
    try:
        source = package / "zoneinfo"
        keys, size = [], 0
        for path in sorted(source.rglob("*")):
            data = path.read_bytes() if path.is_file() else b""
            if not data.startswith(TZIF):
                continue
            key = path.relative_to(source).as_posix()
            target = folder / "zoneinfo" / key
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            keys.append(key)
            size += len(data)
        missing = sorted(set(listed) - set(keys))
        if missing or not keys:
            raise ZonesError(f"tzdata {version} lists zones that are no TZif file: {missing[:5]}")
        (folder / "SOURCES.txt").write_text(
            f"The time zones of the IANA time zone database, release {release}, as the tzdata\n"
            f"package {version} has them compiled (https://pypi.org/project/tzdata/), unchanged:\n"
            f"{len(keys)} zones in zoneinfo, each a TZif file named by its key. Libre Panel finds\n"
            "a zone here where the system has none, as Python's zoneinfo finds it in that\n"
            "package. The time zone database is in the public domain\n"
            "(https://www.iana.org/time-zones); the package's own code is not here.\n",
            encoding="utf-8",
        )
    except BaseException:
        shutil.rmtree(folder, ignore_errors=True)
        raise
    return keys, size


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("folder", type=Path)
    parser.add_argument("--tzdata", type=Path, help="the tzdata package (else this Python's)")
    args = parser.parse_args(argv)
    try:
        package = args.tzdata or installed()
        keys, size = copy(package, args.folder)
        version, release = versions(package)
    except (ZonesError, OSError) as exc:
        print(f"zones: {exc}", file=sys.stderr)
        return 1
    print(f"{len(keys)} zones of tzdata {version} (IANA {release}), {size} bytes, in {args.folder}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
