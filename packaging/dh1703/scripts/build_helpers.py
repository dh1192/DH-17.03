"""Consolidated build/verification helpers for DH 17.03 packaging.

Subcommands:
    fetch-sensors <root> <out_dir>
    fetch-video   <root> <dest_dir> <cache_dir>
    check-frame   <ffmpeg_exe> <png_path>
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

PINNED_FFMPEG_SHA256 = "7b801cdd3a1a0bb54ae6f572187e68b4ed54f52086cfee133fab2180bfb429fa"


def fetch_sensors(root: Path, out: Path) -> None:
    sys.path.insert(0, str(root / "packaging" / "windows"))
    sys.path.insert(0, str(root / "packaging"))
    import fetch_lhm
    import fetch_tools

    for line in fetch_lhm.fetch(folder=out / "lhm-libs", arch="x64"):
        print(line, flush=True)
    pawnio = tuple(t for t in fetch_tools.TOOLS if t.file == "PawnIO_setup.exe")
    if len(pawnio) != 1:
        raise RuntimeError("Expected exactly one pinned PawnIO installer")
    for line in fetch_tools.fetch(folder=out / "pawnio", platform="windows", tools=pawnio):
        print(line, flush=True)
    print("PINNED_SENSOR_DEPENDENCIES_PASS", flush=True)


def fetch_video(root: Path, dest: Path, cache: Path) -> None:
    sys.path.insert(0, str(root / "packaging"))
    import fetch_tools as f

    chosen = tuple(t for t in f.TOOLS if t.platform == "windows" and t.file == "ffmpeg.exe")
    assert len(chosen) == 1
    assert chosen[0].sha256 == PINNED_FFMPEG_SHA256
    for line in f.fetch(dest, "windows", f._cached(cache, f._from_net), chosen, f.LICENSES):
        print(line, flush=True)
    print("PINNED_FFMPEG_PASS", flush=True)


def check_frame(ff: Path, png: Path) -> None:
    w, h = 1920, 462
    with png.open("rb") as f:
        header = f.read(24)
    if (
        len(header) != 24
        or header[:8] != b"\x89PNG\r\n\x1a\n"
        or int.from_bytes(header[16:20], "big") != w
        or int.from_bytes(header[20:24], "big") != h
    ):
        raise SystemExit(f"FAIL: unexpected PNG size: {png}")
    raw = subprocess.run(
        [
            str(ff),
            "-v",
            "error",
            "-nostdin",
            "-i",
            str(png),
            "-frames:v",
            "1",
            "-c:v",
            "rawvideo",
            "-threads",
            "1",
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "pipe:1",
        ],
        check=True,
        capture_output=True,
        timeout=30,
    ).stdout
    assert len(raw) == w * h * 3, f"invalid raw frame: {len(raw)}"

    def pixel(x: int, y: int) -> tuple[int, int, int]:
        start = (y * w + x) * 3
        return tuple(raw[start : start + 3])

    for x, y in [(500, 100), (960, 230), (1800, 400)]:
        r, g, b = pixel(x, y)
        assert r > 150 and g < 80 and b < 80, f"missing red video background at {x},{y}: {r,g,b}"
    r, g, b = pixel(40, 40)
    assert g > 150 and r < 80 and b < 80, f"missing green foreground: {r,g,b}"
    print(f"VIDEO_PIXEL_GATE_PASS {png}", flush=True)


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        raise SystemExit("Usage: build_helpers.py <fetch-sensors|fetch-video|check-frame> ...")
    cmd, args = argv[1], argv[2:]
    if cmd == "fetch-sensors" and len(args) == 2:
        fetch_sensors(Path(args[0]), Path(args[1]))
        return 0
    if cmd == "fetch-video" and len(args) == 3:
        fetch_video(Path(args[0]), Path(args[1]), Path(args[2]))
        return 0
    if cmd == "check-frame" and len(args) == 2:
        check_frame(Path(args[0]), Path(args[1]))
        return 0
    raise SystemExit(f"Invalid command or arguments: {argv[1:]}")


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
