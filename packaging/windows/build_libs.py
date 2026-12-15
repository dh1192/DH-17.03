"""Build libjpeg-turbo, libwebp and FreeType on Windows, for CI's job rust (windows-latest).

    python packaging/windows/build_libs.py SOURCES OUT

SOURCES holds the three source folders as their archives unpack (CI fetches and checks the
archives first). Windows' Pillow has libjpeg-turbo and libwebp built in, where Linux's has them
as files for lp-check to load: they are built here as Pillow's wheel has them (the same
versions, MSVC, libjpeg-turbo's SIMD), so that the JPEG and WebP comparisons run on Windows too.
Windows has no FreeType of its own either: libre-panel.exe draws its letters with this one, the
version Pillow 13.0 has (the letters' comparisons with Pillow do not run with it yet: docs/RUST.md,
R2).

Each library is built in SOURCES (``jpeg``, ``webp``, ``freetype``), and its DLLs are copied to
OUT as ``<library>/Release/<name>.dll``, the place the later steps take them from.

The commands live in this file rather than in the workflow so that CI can keep what they build
between runs: the cache's key is this file's hash with the archives' and the runner image's
(ci.yml), and a change here, however small, builds the libraries anew. Python rather than a
shell script, because a checkout on Windows may turn a script's line ends into CRLF, which bash
does not run.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

NASM = r"C:\Program Files\NASM"

# (the folder it builds in, the source folder, CMake's options)
LIBRARIES = (
    (
        "jpeg",
        "libjpeg-turbo-3.2.0",
        ["-DENABLE_STATIC=OFF", "-DWITH_TURBOJPEG=OFF", "-DREQUIRE_SIMD=ON"],
    ),
    (
        "webp",
        "libwebp-1.6.0",
        [
            "-DBUILD_SHARED_LIBS=ON",
            "-DWEBP_BUILD_ANIM_UTILS=OFF",
            "-DWEBP_BUILD_CWEBP=OFF",
            "-DWEBP_BUILD_DWEBP=OFF",
            "-DWEBP_BUILD_GIF2WEBP=OFF",
            "-DWEBP_BUILD_IMG2WEBP=OFF",
            "-DWEBP_BUILD_VWEBP=OFF",
            "-DWEBP_BUILD_WEBPINFO=OFF",
            "-DWEBP_BUILD_WEBPMUX=OFF",
            "-DWEBP_BUILD_EXTRAS=OFF",
        ],
    ),
    (
        "freetype",
        "freetype-2.14.3",
        [
            "-DBUILD_SHARED_LIBS=ON",
            "-DFT_DISABLE_ZLIB=ON",
            "-DFT_DISABLE_BZIP2=ON",
            "-DFT_DISABLE_PNG=ON",
            "-DFT_DISABLE_HARFBUZZ=ON",
            "-DFT_DISABLE_BROTLI=ON",
        ],
    ),
)


def build(sources: Path, out: Path, run=subprocess.run) -> list[Path]:
    """Build each library in ``sources`` and copy its DLLs to ``out``; returns the copies."""
    # (libjpeg-turbo's SIMD is assembled with NASM, which the runner does not have)
    run(["choco", "install", "nasm", "-y", "--no-progress"], check=True, stdout=subprocess.DEVNULL)
    env = {**os.environ, "PATH": os.environ.get("PATH", "") + os.pathsep + NASM}
    copied = []
    for folder, source, options in LIBRARIES:
        # (CMake builds with the newest Visual Studio the runner has, and says which)
        # (its long report only where it fails; its errors always)
        configured = run(
            ["cmake", "-S", source, "-B", folder, "-A", "x64", *options],
            cwd=sources, env=env, stdout=subprocess.PIPE, text=True,
        )  # fmt: skip
        for line in configured.stdout.splitlines():
            if configured.returncode or line.startswith(("-- Building for", "-- SIMD extensions")):
                print(f"{folder}: {line}")
        if configured.returncode:
            raise SystemExit(f"{folder}: CMake failed ({configured.returncode})")
        run(
            ["cmake", "--build", folder, "--config", "Release", "--parallel"],
            cwd=sources, env=env, check=True, stdout=subprocess.DEVNULL,
        )  # fmt: skip
        built = sorted((sources / folder / "Release").glob("*.dll"))
        if not built:
            raise SystemExit(f"{folder}: no DLL in {sources / folder / 'Release'}")
        target = out / folder / "Release"
        target.mkdir(parents=True, exist_ok=True)
        for dll in built:
            copied.append(Path(shutil.copy2(dll, target / dll.name)))
    return copied


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    for dll in build(Path(argv[1]), Path(argv[2])):
        print(dll)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
