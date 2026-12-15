"""What the Rust app's frames cost on this computer: Lumen on a simulated 12.3" at 25 fps, made
into video by the engine and sent to the fake panel of fake_panel.py, the app's process measured
for a while (CPU, page faults, memory) and its own profile said (LP_PROFILE: where a frame's
time goes, per part). Without ``--engine``, the frames are drawn for a virtual 12.3" and shown
nowhere: what drawing costs alone.

CI runs it: the job `rust` without the engine, before the comparisons; the Windows job `try`
with the downloads' programs::

    python tests/frame_load.py --app libre-panel-rust/libre-panel.exe \
        --engine libre-panel-rust/tools/libre-panel-engine.exe

``--env NAME=VALUE`` (repeatable) runs it again with that set, after a run without, so the two
can be compared on the same machine (``--only``: that run alone). ``--demo`` takes the app's demo
readings instead of the computer's: the weather with its symbol, readings that jump about,
graphs whose own range glides (as on a computer that works). ``--background`` measures the
background app (``start``: with the app's server, and light mode, which gives memory back
while no page of the app is open) instead of the panel's loop alone (``run``);
``LP_LIGHT_S=4,2`` has light mode begin after four seconds and tidy every two, so that half a
minute shows what it costs the frames. ``--beside THEME@MODEL`` (repeatable) runs it again with
those panels beside the first, virtual ones drawing for nowhere, each in its thread as the app
runs them: what panels beside it cost the first panel's frames (Lumen Companion on a 12.3" on
end is the pair most people have: ``--beside lumen-companion@turing-12.3-usb``).
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
import tempfile
import threading
import time

import psutil

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fake_panel import FakePanel  # noqa: E402
from panel_socket import PanelSocket  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def measure(
    app: str,
    engine: str | None,
    seconds: float,
    theme: str,
    extra: dict[str, str],
    demo: bool = False,
    background: bool = False,
    beside: tuple[str, ...] = (),
) -> bool | None:
    """One run: with ``engine`` the video through it to the simulated panel; without, the
    frames drawn for a virtual 12.3" and shown nowhere (what drawing costs alone). False where
    no video reached the simulated panel (nothing was measured), None where the app ended."""
    home = tempfile.mkdtemp(prefix="lp-load-")
    # (the panels beside the first: virtual, their frames drawn for nowhere)
    panels = "".join(
        f'[[panels]]\ntheme = "{other.split("@")[0]}"\ndriver = "virtual"\n'
        f'model = "{other.split("@")[1]}"\noutput = ""\n'
        for other in beside
    )
    if beside:
        extra = {**extra, "beside": " ".join(beside)}  # (said in the run's label)
    if engine is None:
        with open(os.path.join(home, "config.toml"), "w", encoding="utf-8") as f:
            f.write(
                f'theme = "{theme}"\nfps = 25\n[device]\ndriver = "virtual"\n'
                'model = "turing-12.3-usb"\noutput = ""\n[sensors]\nproviders = ["psutil"]\n'
                + panels
            )
        return run(app, home, {}, seconds, theme, extra, demo, background)
    fake = FakePanel(pid=0x0123, native=(720, 1920))
    sock = PanelSocket(fake)
    present = os.path.join(home, "panel-present")
    alive = True

    def watch() -> None:  # (the app sees the simulated panel plugged in through this file)
        while alive:
            if fake.present:
                open(present, "a").close()
            elif os.path.exists(present):
                os.unlink(present)
            time.sleep(0.02)

    threading.Thread(target=watch, daemon=True).start()
    with open(os.path.join(home, "config.toml"), "w", encoding="utf-8") as f:
        f.write(
            f'theme = "{theme}"\n[device]\ndriver = "turzx"\nmodel = "turing-12.3-usb"\n'
            '[video]\nmode = "on"\nfps = 25\ndevice_fps = 30\nlocal_clip = "usr/data/clip.h264"\n'
            '[sensors]\nproviders = ["psutil"]\n' + panels
        )
    linked = {"LP_ENGINE_LINK": sock.link, "LIBRE_PANEL_ENGINE": engine}
    got = run(app, home, {**linked, "LP_ENGINE_PRESENT": present}, seconds, theme, extra, demo,
              background)  # fmt: skip
    alive = False
    sock.close()
    return got


def run(
    app: str,
    home: str,
    more: dict[str, str],
    seconds: float,
    theme: str,
    extra: dict[str, str],
    demo: bool = False,
    background: bool = False,
) -> bool | None:
    """The app run with its settings in ``home`` and ``more`` in its environment (with its demo
    readings where ``demo``; ``background``: the background app with its server, not the
    panel's loop alone), measured for ``seconds`` once it is warm, and what its profile said."""
    env = {
        **os.environ,
        "LIBRE_PANEL_HOME": home,
        "LIBRE_PANEL_DATA": os.path.join(ROOT, "data"),
        "LP_PROFILE": "1",
        **more,
        **{k: v for k, v in extra.items() if k != "beside"},
    }
    env.pop("DISPLAY", None)
    p = subprocess.Popen(
        [
            app,
            *(("start", "--port", "0", "--no-browser") if background else ("run",)),
            *(["--demo"] if demo else []),
        ],  # fmt: skip
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
    )
    lines: list[str] = []
    threading.Thread(target=lambda: lines.extend(p.stderr), daemon=True).start()
    time.sleep(12)  # (the panel found, the stream begun, the caches warm)

    def sample(q: psutil.Process) -> tuple[float, int]:
        t = q.cpu_times()
        faults = getattr(q.memory_info(), "num_page_faults", 0)  # (Windows)
        return t.user + t.system, faults

    try:
        me = psutil.Process(p.pid)
        procs = [me, *me.children(recursive=True)]
        before = {q.pid: sample(q) for q in procs}
    except psutil.Error:
        # (it ended by itself: said, not measured; the tests say whether the app runs)
        said = [line.rstrip() for line in lines][:40]
        print(f"== {theme} ({os.path.basename(app)}): the app ended before it was measured",
              *said, sep="\n    ")  # fmt: skip
        return None
    t0 = time.monotonic()
    time.sleep(seconds)
    span = time.monotonic() - t0
    label = " ".join(f"{k}={v}" for k, v in extra.items()) or "as shipped"
    if demo:
        label += ", demo readings"
    if background:
        label += ", the background app"
    label += f" ({os.path.basename(app)})"
    print(f"== {theme}, {label}: over {span:.0f} s")
    for q in procs:
        try:
            cpu, faults = sample(q)
            mem = q.memory_info()
        except psutil.Error:
            continue
        c0, f0 = before[q.pid]
        private = getattr(mem, "private", getattr(mem, "rss", 0))
        print(
            f"  {q.name()}: {100 * (cpu - c0) / span:.1f} % of a core, "
            f"{(faults - f0) / span:.0f} page faults/s, private {private / 2**20:.0f} MB"
        )
    p.terminate()
    try:
        p.wait(20)
    except subprocess.TimeoutExpired:
        p.kill()
    for q in procs[1:]:  # (an engine the app had no time to end)
        try:
            q.kill()
        except psutil.Error:
            pass
    for line in lines:
        if line.startswith(("profile ", "heap:")) or "video:" in line:
            print("  " + line.rstrip())
    if more and not any("video:" in line for line in lines):
        # (no video went to the simulated panel: what the app said instead; the numbers above
        # are of an app that drew nothing, and the run fails)
        said = [line.rstrip() for line in lines if not line.startswith(("profile ", "heap:"))]
        print("  no video to the panel; the app said:", *said[:40], sep="\n    ")
        return False
    return True


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--app", required=True)
    ap.add_argument("--engine", help="the engine; without, a virtual panel (drawing alone)")
    ap.add_argument("--seconds", type=float, default=40)
    ap.add_argument("--theme", default="lumen")
    ap.add_argument("--env", action="append", default=[], help="NAME=VALUE for a second run")
    ap.add_argument("--demo", action="store_true", help="the app's demo readings")
    ap.add_argument(
        "--background",
        action="store_true",
        help="the background app (start) instead of the panel's loop alone (run)",
    )
    ap.add_argument("--only", action="store_true", help="the run with --env alone")
    ap.add_argument("--beside", action="append", default=[],
                    help="THEME@MODEL: a panel beside the first, for a second run")  # fmt: skip
    args = ap.parse_args()
    measured = []
    if not (args.only and args.env):
        measured.append(measure(args.app, args.engine, args.seconds, args.theme, {}, args.demo,
                                args.background))  # fmt: skip
    if args.env:
        extra = dict(item.split("=", 1) for item in args.env)
        measured.append(measure(args.app, args.engine, args.seconds, args.theme, extra,
                                args.demo, args.background))  # fmt: skip
    if args.beside:
        measured.append(measure(args.app, args.engine, args.seconds, args.theme, {}, args.demo,
                                args.background, tuple(args.beside)))  # fmt: skip
    if False in measured:
        sys.exit(
            "no video reached the simulated panel: those runs measured an app that drew nothing"
        )


if __name__ == "__main__":
    main()
