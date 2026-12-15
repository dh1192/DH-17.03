"""History in a real browser: what it says while nothing is kept and the switch that keeps it,
then the course of a week of readings, what it came to and the games, and a round's report kept
as a picture; skipped without Playwright or Chromium."""

import functools
import json
import sqlite3
import subprocess
import time

import pytest

pytest.importorskip("playwright.sync_api")

from playwright.sync_api import expect  # noqa: E402
from test_app_browser import (  # noqa: E402, F401
    PICTURE,
    app_url,
    browser_page,
    choose_theme,
    opened_paths,
    settings_config,
    waits_for,
)


@functools.cache
def memory_tables():
    """The tables of the memory's database and the columns of its minutes, as the app keeps
    them (lp-check asks its Rust code)."""
    from rust_check import find

    exe = find()
    if exe is None:
        pytest.skip("needs lp-check (cargo build --release in rust/)")
    done = subprocess.run([str(exe)], input='{"op": "memory_schema"}\n', capture_output=True,
                          encoding="utf-8", timeout=60, check=True)  # fmt: skip
    return json.loads(done.stdout)


def minute(ts, cpu=50.0, gpu=60.0, game=None, peak=None):
    """A row of ``minutes`` with the CPU and the GPU at ``cpu`` and ``gpu`` degrees and load."""
    tables = memory_tables()
    values = dict.fromkeys(tables["means"])
    values.update(cpu_temp=cpu, gpu_temp=gpu, cpu_load=cpu, gpu_load=gpu, cpu_power=cpu * 2)
    peaks = dict.fromkeys(tables["peaks"])
    peaks.update(cpu_temp=peak or cpu, gpu_temp=gpu)
    return [ts, 60, "game" if game else "normal", game, *values.values(), *peaks.values(),
            None, None, 0, None, None]  # fmt: skip


def session(started, game, seconds, fps, low, cpu_max=80.0, gpu_max=70.0):
    """A round of ``game`` (a row of ``sessions``)."""
    return {
        "id": started * 1000, "game": game, "program": f"{game}.exe", "started": started,
        "ended": started + seconds, "duration_s": seconds, "fps_s": seconds, "fps_mean": fps,
        "fps_p01": low - 5, "fps_low_mean": low, "cpu_temp_max": cpu_max,
        "gpu_temp_max": gpu_max, "closed": 1,
    }  # fmt: skip


def kept(home, days=3):
    """A memory with ``days`` of minutes up to now (an hour of a game each evening) and rounds."""
    folder = home / "plugins-data" / "memory"
    folder.mkdir(parents=True, exist_ok=True)
    con = sqlite3.connect(folder / "memory.db")
    con.executescript(memory_tables()["schema"])
    now = int(time.time()) // 60 * 60
    rows = []
    for i in range(days * 1440):
        playing = 60 <= i % 1440 < 120  # an hour a day, an hour before now
        rows.append(
            minute(
                now - i * 60,
                cpu=72 if playing else 45,
                gpu=70 if playing else 40,
                game="Cyber Racer" if playing else None,
                peak=84 if playing else 50,
            )
        )
    con.executemany(f"INSERT INTO minutes VALUES ({','.join('?' * len(rows[0]))})", rows)
    for day in range(days):
        row = session(now - day * 86400 - 7200, "Cyber Racer", 3600, 140.0, 96.0, cpu_max=84.0)
        con.execute(
            f"INSERT INTO sessions ({', '.join(row)}) VALUES ({','.join('?' * len(row))})",
            list(row.values()),
        )
    con.commit()
    con.close()  # fmt: skip


def test_without_the_memory_history_says_so_and_switches_it_on(app_url, isolated_home):  # noqa: F811
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "live/history", allow=PICTURE) as page:
        off = page.locator("[data-history='off']")
        expect(off).to_contain_text("No history is kept yet")
        expect(off).to_contain_text("on this computer only")
        off.get_by_role("button", name="Keep a history").click()
        waits_for(page, lambda: "memory" in settings_config().services.enabled)
        expect(page.locator("[data-history='empty']")).to_contain_text(
            "Nothing kept in this time yet"
        )


def test_live_leads_to_history_and_back(app_url, isolated_home):  # noqa: F811
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "live", allow=PICTURE) as page:
        switch = page.locator(".live-switch")
        expect(switch.get_by_role("link", name="Now")).to_have_attribute("aria-current", "page")
        switch.get_by_role("link", name="History").click()
        page.wait_for_selector(".history")
        assert page.url.endswith("#/live/history")
        expect(page.locator(".tabs .tab[aria-current='page']")).to_have_text("Status")
        page.locator(".live-switch").get_by_role("link", name="Now").click()
        page.wait_for_selector(".live-main")


def test_a_day_and_a_week_of_readings_with_the_games(app_url, isolated_home):  # noqa: F811
    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "lumen")
    set_config_value("services.enabled", ["memory"])
    kept(isolated_home)
    with browser_page(app_url, "live/history", allow=PICTURE) as page:
        tiles = page.locator(".history-tile")
        expect(tiles.nth(0)).to_contain_text("CPU temperature")
        expect(tiles.nth(0)).to_contain_text("peak 84 °C")
        expect(tiles.nth(2)).to_contain_text("24 h")  # a day kept, a minute at a time
        expect(tiles.nth(2)).to_contain_text("of which 1 h in games")
        for chart in ("temp", "load", "power"):
            line = page.locator(f"[data-chart='{chart}'] path.history-line").first
            assert len(line.get_attribute("d")) > 20, chart
        temp = page.locator("[data-chart='temp']")
        expect(temp.locator("svg")).to_have_attribute(
            "aria-label", "Temperature: CPU 45 to 72 °C, GPU 40 to 70 °C"
        )
        box = temp.locator("svg").bounding_box()
        page.mouse.move(box["x"] + box["width"] * 0.6, box["y"] + 40)
        expect(temp.locator(".history-tip")).to_contain_text("CPU")
        expect(page.locator(".history-games tbody tr")).to_have_count(1)
        expect(page.locator(".history-games tbody tr")).to_contain_text("Cyber Racer")
        expect(page.locator(".history-round-list li")).to_have_count(1)  # today's
        with page.expect_request(lambda r: "/api/history?span=week" in r.url):
            page.get_by_role("radio", name="7 days").click()
        assert page.url.endswith("#/live/history/week")
        expect(page.locator(".history-round-list li")).to_have_count(3)
        expect(tiles.nth(2)).to_contain_text("72 h")


def test_a_last_round_is_kept_as_a_picture_and_its_folder_opens(
    opened_paths,  # noqa: F811
    app_url,  # noqa: F811
    isolated_home,
    tmp_path,
    monkeypatch,
):
    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "lumen")
    set_config_value("services.enabled", ["memory"])
    kept(isolated_home, days=1)
    pictures = tmp_path / "Pictures"
    # (the Rust app's Pictures folder: the home's, where it has one)
    pictures.mkdir()
    monkeypatch.setenv("HOME", str(tmp_path))
    with browser_page(app_url, "live/history", allow=PICTURE) as page:
        rounds = page.locator(".history-round-list li")
        expect(rounds).to_have_count(1)
        rounds.first.get_by_role("button", name="Keep as a picture").click()
        expect(page.locator(".toast")).to_contain_text("The round report is kept as a picture in")
        waits_for(page, lambda: opened_paths() == [pictures / "Libre Panel"])
    (picture,) = (pictures / "Libre Panel").iterdir()
    assert picture.name.startswith("Cyber Racer ") and picture.suffix == ".png"
