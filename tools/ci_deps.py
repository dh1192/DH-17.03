"""Leave only the compiled dependencies in rust/target, for CI's cache of them (ci.yml).

    python tools/ci_deps.py [WORKSPACE] [--target DIR] [--dry-run]

CI keeps what a run compiled of the dependencies (rust/target, with cargo's downloads) for the
runs after it, and builds the workspace's own crates from the checkout every time: cargo takes a
dependency from the kept folder only where its fingerprint (version, features, profile,
compiler, target, flags) is the same. The workspace's crates in that folder would only make the
cache bigger, so this takes them out before it is saved: the programs and everything else at the
top of the profile's folder, its incremental files, and each file or folder in ``deps``,
``build``, ``.fingerprint`` and ``examples`` named after a package or target of the workspace
(``cargo metadata --no-deps``). WORKSPACE defaults to ``rust``; the target folder to its
``target``. ``--dry-run`` says what would go and what would be kept, and changes nothing.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
from pathlib import Path

# (cargo's names: "<crate>-<16 hex digits>", then an extension, or none for a folder)
HASHED = re.compile(r"-[0-9a-f]{16}(\..*)?$")
FOLDERS = ("deps", "build", ".fingerprint", "examples")


def own_names(metadata: dict) -> set[str]:
    """Every name a crate of the workspace leaves files under: its packages' and targets' (not
    a build script's, "build-script-build", which every package's build script is called)."""
    own = set()
    for package in metadata["packages"]:
        targets = [target for target in package["targets"] if "custom-build" not in target["kind"]]
        for name in [package["name"], *(target["name"] for target in targets)]:
            own |= {name, name.replace("-", "_")}
    return own


def own_entries(profile: Path, own: set[str]) -> list[Path]:
    """What of one profile's folder (target/release) is the workspace's, not a dependency's."""
    gone = [entry for entry in profile.iterdir() if entry.is_file()]
    if (profile / "incremental").is_dir():
        gone.append(profile / "incremental")
    for folder in FOLDERS:
        for entry in sorted(profile.joinpath(folder).glob("*")):
            name = HASHED.sub("", entry.name)
            if name in own or (name.startswith("lib") and name[3:] in own):
                gone.append(entry)
    return gone


def size(path: Path) -> int:
    if path.is_file():
        return path.stat().st_size
    return sum(file.stat().st_size for file in path.rglob("*") if file.is_file())


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("workspace", nargs="?", default="rust", type=Path)
    parser.add_argument("--target", type=Path)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)
    metadata = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        cwd=args.workspace, check=True, capture_output=True, text=True,
    ).stdout  # fmt: skip
    own = own_names(json.loads(metadata))
    target = args.target or args.workspace / "target"
    gone = kept = 0
    for profile in sorted(path for path in target.iterdir() if (path / "deps").is_dir()):
        entries = own_entries(profile, own)
        gone_here = sum(size(entry) for entry in entries)
        kept_here = size(profile) - gone_here
        print(f"{profile}: {len(entries)} of the workspace's own out ({gone_here >> 20} MB), "
              f"{kept_here >> 20} MB of its dependencies kept")  # fmt: skip
        gone, kept = gone + gone_here, kept + kept_here
        if not args.dry_run:
            for entry in entries:
                shutil.rmtree(entry) if entry.is_dir() else entry.unlink()
    print(f"in all: {gone >> 20} MB out, {kept >> 20} MB kept" + (" (dry run)" * args.dry_run))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
