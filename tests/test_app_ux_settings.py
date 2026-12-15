"""Settings and Status as a person meets them (0.6.0's pass over them): the overview of what
needs attention, the plain words of each section, the report of a panel and Status's line. In a
real browser, as test_app_browser.py; skipped when Playwright or Chromium are missing."""

import contextlib
import json
import os

import pytest

pytest.importorskip("playwright.sync_api")

from playwright.sync_api import expect  # noqa: E402
from test_app_browser import (  # noqa: E402, F401
    PICTURE,
    a_panel_app,
    app_answer,
    app_url,
    background,
    browser_page,
    choose_theme,
    no_setup_card,
    server_language,
    settings_config,
    unlock_route,
    waits_for,
    windows_download,
)


def answer(data):
    """A route's handler that answers ``data`` as JSON, whatever is asked."""

    def handler(route, request):
        route.fulfill(status=200, content_type="application/json", body=json.dumps(data))

    return handler


def health(page):
    """The ids of what the overview lists, in its order."""
    return page.locator(".health-item").evaluate_all("rows => rows.map((r) => r.dataset.health)")


# -- the overview: what needs attention ------------------------------------------------------------


HEALTH_OF = """async (facts) => {
  const { healthOf } = await import("/app/views/settings/health.js");
  const panel = { state: "showing", on_panel: true, stats: {} };
  const base = { app: { available: true, panel }, themes: [],
    panelInfo: null, unlockInfo: null, settings: null, settingsError: null, sourceStates: null,
    serviceStates: null, clipQuestion: null };
  const { ready, items, good } = healthOf({ ...base, ...facts });
  const rows = items.map((item) => [item.id, item.tone, item.action?.label ?? null]);
  return { ready, good, items: rows };
}"""

PANEL = {
    "configured": "auto",
    "found": None,
    "model": None,
    "running": {"state": "showing", "detail": ""},
    "video": {"mode": "auto", "fps": 50, "on": False, "usb": True, "gaps": []},
    "weather_theme": None,
}
CLIP = "usr/data/standby.h264"  # the name the vendor app gives the panel's standby clip
TURING = {"id": "turing-9.2-usb", "label": 'Turing 9.2"', "size": [1920, 480], "shape": "rect"}


def config(**changes):
    """What /api/settings says (the parts the overview reads), on Windows."""
    data = {
        "device": {"driver": "auto"},
        "sensors": {"providers": ["load", "librehardwaremonitor", "psutil"]},
        "services": {"enabled": ["game"], "options": {}},
        "weather": {"enabled": False, "latitude": None, "longitude": None, "place": None},
    }
    for path, value in changes.items():
        part, key = path.split(".")
        data[part][key] = value
    return {"config": data, "catalog": {"platform": "win32", "services": []}, "restart": []}


def test_the_overview_tells_each_thing_with_what_mends_it(app_url):  # noqa: F811
    """Each thing that keeps the panel from what it should do, in the order of how bad it is,
    with its click or the way to where it is done; nothing at all when all is well."""
    found = {**PANEL, "found": TURING, "model": TURING}
    with browser_page(app_url, "home", allow=PICTURE) as page:

        def of(**facts):
            return page.evaluate(HEALTH_OF, facts)

        assert of() == {"ready": False, "good": True, "items": []}  # nothing known yet
        assert of(panelInfo=found) == {"ready": True, "good": True, "items": []}
        # no panel, or another one than the settings name: the next step, or the click
        waiting = {"available": True, "panel": {"state": "waiting", "stats": {}}}
        missing = [["no-panel", "warn", "Report a panel"]]
        assert of(panelInfo=PANEL, app=waiting)["items"] == missing
        # (a panel the background app's frames go to is there, whatever the bus said here)
        assert of(panelInfo=PANEL)["items"] == []
        # (the PNG file that stands in for one is no panel)
        on_file = {"available": True, "panel": {"state": "showing", "on_panel": False, "stats": {}}}
        assert of(panelInfo=PANEL, app=on_file)["items"] == missing
        chosen = {**found, "model": {**TURING, "id": "turing-8.8-usb", "label": 'Turing 8.8"'}}
        assert of(panelInfo=chosen)["items"] == [["other-panel", "warn", "Use the Turing 9.2″"]]
        # the panel paused, or stopped with a fault
        paused = {"available": True, "panel": {"state": "paused"}}
        assert of(panelInfo=found, app=paused)["items"] == [["paused", "warn", "Resume panel"]]
        broken = {"available": True, "panel": {"state": "error", "detail": "no USB library"}}
        assert of(panelInfo=found, app=broken)["items"] == [["error", "error", "Show the log"]]
        # Libre Panel not in the background: said, with what to do in words (no command)
        alone = of(panelInfo={**found, "running": None}, app={"available": False})
        assert alone["items"] == [["background", "warn", None]]
        # a download that lacks a program it carries: the worst, with the way to it again
        releases = "https://github.com/syntensa/libre-panel/releases/latest"
        whole = {**found, "download": {"lacks": [], "page": releases}}
        assert of(panelInfo=whole)["items"] == []
        torn = {**found, "download": {"lacks": ["ffmpeg"], "page": releases}}
        assert of(panelInfo=torn) == {
            "ready": True,
            "good": False,
            "items": [["download", "error", "Download again"]],
        }
        # smooth motion: the clip's name (only where it is asked for); ffmpeg missing is none
        # of its business (Libre Panel's engine encodes), so it says nothing of ffmpeg
        video = {**found, "video": {**PANEL["video"], "gaps": ["clip"]}}
        assert of(panelInfo=video)["items"] == []  # asked before, and "Not now"
        asked = {"ask": True, "name": CLIP}
        clip = ["video-clip", "warn", "Turn on"]
        assert of(panelInfo=video, clipQuestion=asked)["items"] == [clip]
        on = {**video, "video": {**video["video"], "mode": "on"}}
        assert of(panelInfo=on, clipQuestion={**asked, "ask": False})["items"][0][0] == "video-clip"
        smooth = {**found, "video": {**PANEL["video"], "mode": "on", "on": True, "ffmpeg": False}}
        assert of(panelInfo=smooth)["items"] == []
        # the theme on the panel plays a video and there is no ffmpeg: said, with what to do in
        # words; not for a theme without a video, nor where the download's item says it
        film = {"state": "showing", "on_panel": True, "theme": "film", "stats": {}}
        showing = {"available": True, "panel": film}
        themes = [{"id": "film", "name": "Film", "video": True}, {"id": "slate", "video": False}]
        no_ffmpeg = {**found, "video": {**PANEL["video"], "ffmpeg": False}}
        facts = {"panelInfo": no_ffmpeg, "app": showing, "themes": themes}
        assert of(**facts)["items"] == [["theme-video", "warn", "Advanced"]]
        slate = {"available": True, "panel": {**film, "theme": "slate"}}
        assert of(**{**facts, "app": slate})["items"] == []
        ffmpeg = {**found, "video": {**PANEL["video"], "ffmpeg": True}}
        assert of(**{**facts, "panelInfo": ffmpeg})["items"] == []
        torn_ffmpeg = {**no_ffmpeg, "download": {"lacks": ["ffmpeg"], "page": releases}}
        items = of(**{**facts, "panelInfo": torn_ffmpeg})["items"]
        assert items == [["download", "error", "Download again"]]
        # ffmpeg named under Advanced that is not there: said with its own words, whatever the
        # theme; one held back from administrator rights is the rights' item's alone
        named = config()
        named["config"]["video"] = {"ffmpeg": "/nowhere/ffmpeg"}
        gone = {**no_ffmpeg, "video": {**no_ffmpeg["video"], "ffmpeg_error": "not at /nowhere"}}
        named_facts = {**facts, "panelInfo": gone, "settings": named}
        assert ["ffmpeg-path", "warn", "Advanced"] in of(**named_facts)["items"]
        assert "theme-video" not in [item[0] for item in of(**named_facts)["items"]]
        held_ffmpeg = {"held_back": {"plugins": [], "programs": ["video.ffmpeg"]}}
        ids = [item[0] for item in of(**named_facts, system=held_ffmpeg)["items"]]
        assert "rights" in ids and "ffmpeg-path" not in ids and "theme-video" not in ids
        # one named that is not there while another ffmpeg plays the videos: a note, no fault
        stale = {**ffmpeg, "video": {**ffmpeg["video"], "ffmpeg_path": "/usr/bin/ffmpeg",
                                     "ffmpeg_named_missing": "not at /nowhere"}}  # fmt: skip
        told = of(**{**named_facts, "panelInfo": stale})
        assert ["ffmpeg-path", "info", "Advanced"] in told["items"]
        assert "theme-video" not in [item[0] for item in told["items"]]
        told = of(**{**named_facts, "panelInfo": stale}, system=held_ffmpeg)
        assert "ffmpeg-path" not in [item[0] for item in told["items"]]
        # with administrator rights: the video program held back, plugin folders not loaded
        start = "Start and system"
        back = {"held_back": {"plugins": ["fans"], "programs": ["video.ffmpeg"]}}
        assert of(panelInfo=found, system=back)["items"] == [["rights", "warn", start]]
        ffmpeg_only = {"held_back": {"plugins": [], "programs": ["video.ffmpeg"]}}
        assert of(panelInfo=found, system=ffmpeg_only)["items"] == [["rights", "warn", start]]
        nothing = {"held_back": {"plugins": [], "programs": []}}
        assert of(panelInfo=found, system=nothing)["items"] == []
        proving = {**found, "video": {**PANEL["video"], "gaps": ["model"]}}
        assert of(panelInfo=proving)["items"] == []  # not proven on it: off is no fault
        # sensors: the sensor service, else the hint of the running app
        locked = windows_download()
        assert of(panelInfo=found, unlockInfo=locked)["items"] == [
            ["sensor-service", "warn", "Unlock all sensors"]
        ]
        stopped = windows_download(service={"state": "stopped", "disabled": False})
        assert of(panelInfo=found, unlockInfo=stopped)["items"] == [
            ["sensor-service", "warn", "Set up again"]
        ]
        hint = {"available": True, "panel": {"state": "showing", "hint": "CPU sensors need …"}}
        assert of(panelInfo=found, app=hint)["items"] == [["readings", "warn", "Sensor settings"]]
        # games without a frame rate: its source off, PresentMon missing, the permission
        assert of(panelInfo=found, settings=config())["items"] == [
            ["game-fps", "warn", "Switch it on"]
        ]
        reading = config(**{"sensors.providers": ["presentmon", "psutil"]})
        running = {"state": "running", "disabled": False}
        missing = windows_download(service=running, presentmon=False)
        assert of(panelInfo=found, settings=reading, unlockInfo=missing)["items"] == [
            ["game-fps", "warn", None]
        ]
        sign_in = {**missing, "presentmon": True, "frame_rates": "sign-in"}
        result = of(panelInfo=found, settings=reading, unlockInfo=sign_in)
        assert result == {"ready": True, "good": True, "items": [["game-fps", "info", None]]}
        # RTSS as their source (PresentMon switched off, or not installed): a choice, no fault
        rtss = config(**{"sensors.providers": ["rtss", "psutil"]})
        assert of(panelInfo=found, settings=rtss, unlockInfo=missing)["items"] == []
        # the weather: a theme that shows it while it is off, with a place or without
        weather = {**found, "weather_theme": "nimbus"}
        assert of(panelInfo=weather, settings=config())["items"][-1] == [
            "weather",
            "info",
            "Choose a place",
        ]
        placed = config(**{"weather.latitude": 1.0, "weather.longitude": 2.0, "weather.place": "X"})
        assert of(panelInfo=weather, settings=placed)["items"][-1] == [
            "weather",
            "info",
            "Turn on the weather",
        ]
        # what runs by itself: a service that stopped is the worst, and has its Restart
        services = {
            "background": True,
            "services": [
                {"name": "notices", "state": "failed", "detail": "a fault", "enabled": True},
                {"name": "devices", "state": "stopped", "detail": "", "enabled": False},
            ],
        }
        items = of(panelInfo=PANEL, app=waiting, serviceStates=services)["items"]
        assert items == [
            ["service-notices", "error", "Restart"],
            ["no-panel", "warn", "Report a panel"],
        ]


def test_the_overview_mends_what_it_can_with_one_click(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """Settings opens on the overview: another panel than the one chosen is mended with one
    click, a theme that shows the weather leads to the place, and the count beside the overview
    says how much is left while another section is open."""
    from test_app_browser import panel_on_the_bus

    from libre_panel.config import set_config_value

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    choose_theme(isolated_home, "nimbus")
    set_config_value("device.model", "turing-8.8-usb")
    routes = {"**/api/app": a_panel_app()}  # the app runs: no "not in the background"
    with browser_page(app_url, "settings", routes=routes, allow=PICTURE) as page:
        assert page.locator("#settings-title").inner_text() == "Overview"
        page.wait_for_selector(".health-item")
        assert health(page) == ["other-panel", "weather"]
        expect(page.locator("#health-title")).to_have_text("What needs attention")
        item = page.locator("[data-health='other-panel']")
        expect(item).to_contain_text("The settings name the Turing 8.8″")
        item.get_by_role("button", name="Use the Turing 9.2″").click()
        waits_for(page, lambda: settings_config().device.model == "auto")
        expect(page.locator("[data-health='other-panel']")).to_have_count(0)
        # the 9.2" takes smooth motion, which waits for the name of its standby clip
        expect(page.locator("[data-health='video-clip']")).to_have_count(1)
        # the theme on the panel shows the weather, which has no place yet
        weather = page.locator("[data-health='weather']")
        expect(weather).to_contain_text("Nimbus can show the weather")
        # at a glance, each part with the way to its section
        glance = page.locator("[data-glance='panel']")
        expect(glance).to_contain_text("Turing 9.2″, connected")
        page.goto(f"{app_url}#/settings/about")
        expect(page.locator(".settings-nav-count")).to_have_text("1")  # the clip is left
        page.locator(".settings-nav button", has_text="Overview").click()
        weather.get_by_role("button", name="Choose a place").click()
        page.wait_for_function("location.hash === '#/settings/weather'")
        # the clip's name is written only on the click, and it is the one offered
        page.goto(f"{app_url}#/settings/overview")
        clip = page.locator("[data-health='video-clip']")
        expect(clip).to_contain_text(CLIP)
        assert settings_config().device.video.local_clip == ""
        clip.get_by_role("button", name="Turn on").click()
        waits_for(page, lambda: settings_config().device.video.local_clip == CLIP)
        expect(page.locator("#health-title")).to_have_text("All good")
        assert health(page) == ["weather"]  # (a suggestion, nothing that needs attention)
        expect(page.locator(".settings-nav-count")).to_have_count(0)


def test_a_video_without_ffmpeg_leads_to_where_ffmpeg_is_named(
    app_url,  # noqa: F811
    isolated_home,
):
    """ffmpeg named under Advanced that is not there: the overview says so in the words of the
    server and leads to the field; where another ffmpeg plays the videos instead, it says which,
    as a note. A theme on the panel that plays a video while there is no ffmpeg: said, with the
    same way to Advanced."""
    from libre_panel.config import set_config_value

    choose_theme(isolated_home)
    gone = isolated_home / "nowhere" / "ffmpeg"
    set_config_value("video.ffmpeg", str(gone))

    def none_instead(route, request):
        told = route.fetch().json()
        if told["video"]["ffmpeg"]:  # (as on a computer without another)
            told["video"].update(ffmpeg=False, ffmpeg_path=None,
                                 ffmpeg_error=told["video"]["ffmpeg_named_missing"])  # fmt: skip
        route.fulfill(status=200, content_type="application/json", body=json.dumps(told))

    routes = {"**/api/app": a_panel_app(), "**/api/panel": none_instead}
    with browser_page(app_url, "settings", routes=routes, allow=PICTURE) as page:
        item = page.locator("[data-health='ffmpeg-path']")
        expect(item).to_contain_text("The video program named under Advanced is not there")
        expect(item).to_contain_text(str(gone))
        expect(item).to_have_class("health-item warn")
        item.get_by_role("button", name="Advanced").click()
        page.wait_for_function("location.hash === '#/settings/panel/panel-advanced'")
        expect(page.get_by_label("Video program (ffmpeg)")).to_have_value(str(gone))

    def another(route, request):
        told = route.fetch().json()
        told["video"].update(ffmpeg=True, ffmpeg_path="/opt/ffmpeg/bin/ffmpeg")  # (found)
        route.fulfill(status=200, content_type="application/json", body=json.dumps(told))

    routes = {"**/api/app": a_panel_app(), "**/api/panel": another}
    with browser_page(app_url, "settings", routes=routes, allow=PICTURE) as page:
        item = page.locator("[data-health='ffmpeg-path']")
        expect(item).to_contain_text("The video program named under Advanced is not there")
        expect(item).to_contain_text("Videos play with /opt/ffmpeg/bin/ffmpeg instead")
        expect(item).to_have_class("health-item info")
    set_config_value("video.ffmpeg", "")
    film = isolated_home / "themes" / "film"
    film.mkdir(parents=True)
    widgets = [{"type": "image", "src": "assets/clip.mp4"}]
    (film / "theme.json").write_text(json.dumps({"name": "Film", "widgets": widgets}), "utf-8")
    answer = app_answer()
    answer["panel"]["theme"] = "film"

    def no_ffmpeg(route, request):
        told = route.fetch().json()
        told["video"]["ffmpeg"] = False  # (as on a computer without one)
        route.fulfill(status=200, content_type="application/json", body=json.dumps(told))

    def on_film(route, request):
        if request.method != "GET":
            return route.continue_()
        route.fulfill(status=200, content_type="application/json", body=json.dumps(answer))

    routes = {"**/api/app": on_film, "**/api/panel": no_ffmpeg}
    with browser_page(app_url, "settings", routes=routes, allow=PICTURE) as page:
        item = page.locator("[data-health='theme-video']")
        expect(item).to_contain_text("Film shows no video")
        expect(item).to_contain_text("or name where it is under Advanced")
        item.get_by_role("button", name="Advanced").click()
        page.wait_for_function("location.hash === '#/settings/panel/panel-advanced'")


def test_the_overview_says_all_good_calmly_and_the_short_form_says_nothing(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    from test_app_browser import panel_on_the_bus

    from libre_panel.config import set_config_value

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    choose_theme(isolated_home, "almanac")  # (no weather on it)
    set_config_value("video.local_clip", "usr/data/standby.h264")
    with browser_page(
        app_url, "settings/overview", routes={"**/api/app": a_panel_app()}, allow=PICTURE
    ) as page:
        expect(page.locator("#health-title")).to_have_text("All good")
        assert health(page) == []
        expect(page.locator("[data-glance='video']")).to_contain_text("On, 25 fps")
        page.evaluate(SHORT_FORM)
        page.wait_for_function("window.libre.store.get().serviceStates !== null")
        page.wait_for_timeout(500)
        assert page.locator("#short-form").inner_text() == ""  # nothing while all is well


def test_a_panel_the_app_draws_on_is_connected_though_no_search_finds_it(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """The JONSBO DS339 chosen by hand (a USB display chip no search finds) while the app's
    frames go to it: the overview and Settings → Panel say it is connected, nothing that it is
    not."""
    from test_app_browser import panel_on_the_bus

    from libre_panel.config import set_config_value

    panel_on_the_bus(monkeypatch)  # the search finds none
    set_config_value("device.model", "jonsbo-ds339")

    def driven(route, request):
        answer = route.fetch().json()
        assert answer["found"] is None
        answer["running"] = {"state": "showing", "detail": "", "size": [376, 960], "more": [],
                             "on_panel": True}  # fmt: skip
        route.fulfill(status=200, content_type="application/json", body=json.dumps(answer))

    routes = {"**/api/app": a_panel_app(target="JONSBO DS339"), "**/api/panel": driven}
    with browser_page(app_url, "settings/overview", routes=routes, allow=PICTURE) as page:
        glance = page.locator("[data-glance='panel']")
        expect(glance).to_contain_text("DS339")
        expect(glance).to_contain_text(", connected")
        expect(page.locator("[data-health='no-panel']")).to_have_count(0)
        page.goto(f"{app_url}#/settings/panel")
        expect(page.locator(".panel-found-name")).to_contain_text("DS339")
        expect(page.locator(".panel-found-detail")).to_contain_text("Connected")


# The short form of the card, as Start is to show it, drawn into a box of its own.
SHORT_FORM = """async () => {
  const { html, render } = await import("/app/lib/preact.js");
  const { HealthCard } = await import("/app/views/settings/health.js");
  const box = document.createElement("div");
  box.id = "short-form";
  document.body.append(box);
  render(html`<${HealthCard} compact />`, box);
}"""


def test_the_short_form_lists_what_needs_attention_with_its_clicks(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """For Start: what needs attention (no suggestions), each with its click."""
    from test_app_browser import panel_on_the_bus

    panel_on_the_bus(monkeypatch)  # none
    choose_theme(isolated_home, "nimbus")
    hint = "CPU temperature, power and fans need the sensor service."
    routes = {
        "**/api/app": a_panel_app(hint=hint),
        "**/api/unlock": unlock_route(windows_download(), []),
    }
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        page.evaluate(SHORT_FORM)
        box = page.locator("#short-form")
        box.locator("[data-health='sensor-service']").wait_for()
        assert box.locator("h2").inner_text() == "What needs attention"
        ids = box.locator(".health-item").evaluate_all("rows => rows.map((r) => r.dataset.health)")
        assert ids == ["sensor-service"]  # (the panel shows a theme; Nimbus's weather is no fault)
        expect(box.get_by_role("button", name="Unlock all sensors")).to_be_visible()
        box.get_by_role("button", name="Settings").click()
        page.wait_for_function("location.hash === '#/settings/overview'")


def test_the_overview_speaks_german(app_url, isolated_home):  # noqa: F811

    choose_theme(isolated_home, "nimbus")
    server_language(app_url, "de")
    with browser_page(app_url, "settings", allow=PICTURE) as page:
        expect(page.locator("#settings-title")).to_have_text("Übersicht")
        page.wait_for_selector("[data-health='background']")
        expect(page.locator("#health-title")).to_have_text("Was Aufmerksamkeit braucht")
        expect(page.locator("[data-health='background']")).to_contain_text(
            "Libre Panel läuft nicht im Hintergrund"
        )
        expect(page.locator("[data-health='weather']")).to_contain_text(
            "Nimbus kann das Wetter zeigen"
        )
        expect(page.locator("#glance-title")).to_have_text("Auf einen Blick")


# -- report a panel: three steps, what is connected listed by the app ---------------------------


def test_report_a_panel_is_three_steps_with_what_is_connected_listed(app_url, monkeypatch):  # noqa: F811
    """The app lists what is connected itself (no command to run for it), says how to run the
    doctor step by step, and the form opens with the list filled in."""
    from test_app_browser import panel_on_the_bus, plugged_in

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    plugged_in(monkeypatch, usb=[{"vid": "1cbe", "pid": "0092"}])
    with browser_page(app_url, "settings/about") as page:
        card = page.locator("#about-report")
        steps = card.locator(".report-step").evaluate_all("rows => rows.map((r) => r.dataset.step)")
        assert steps == ["list", "doctor", "send"]
        listed = card.locator(".report-list")
        expect(listed).to_contain_text("usb  1cbe:0092  -> turing-9.2-usb")
        expect(listed).to_contain_text('Panel found: Turing 9.2"')
        assert "No serial numbers" in card.locator("[data-step='list']").inner_text()
        # the doctor sends the panel test pictures: it runs outside the app, the way is told
        doctor = card.locator("[data-step='doctor']")
        expect(doctor.locator(".command")).to_have_text("libre-panel doctor")
        expect(doctor.locator(".report-how li")).to_have_count(4)
        expect(doctor).to_contain_text("Open a terminal")  # (this is no Windows)
        form = card.get_by_role("link", name="Open the report form").get_attribute("href")
        assert "template=panel_support.yml" in form and "product=Turing+9.2%22" in form
        assert "devices=Libre+Panel" in form
        # plugged in meanwhile: looked at again on a click
        plugged_in(monkeypatch, usb=[{"vid": "1cbe", "pid": "0088"}])
        card.get_by_role("button", name="Look again").click()
        expect(listed).to_contain_text("usb  1cbe:0088  -> turing-8.8-usb")


def test_report_a_panel_tells_windows_how_to_open_a_terminal(app_url):  # noqa: F811
    told = {"text": "Libre Panel 0.6.0", "product": "", "form": "https://example.invalid/form",
            "platform": "win32"}  # fmt: skip
    with browser_page(app_url, "settings/about", routes={"**/api/report": answer(told)}) as page:
        doctor = page.locator("[data-step='doctor']")
        expect(doctor).to_contain_text("Press Windows+R, type cmd")
        link = page.get_by_role("link", name="Open the report form")
        expect(link).to_have_attribute("href", "https://example.invalid/form")


# -- Update to: the release's download, checked, then Install and restart ------------------------

SETUP_FILE = "libre-panel-9.1.0-windows-x64-setup.exe"
FILES_OF = "https://github.com/syntensa/libre-panel/releases/download/v9.1.0/"
NEWER = {
    "version": "9.1.0",
    "page": "https://github.com/syntensa/libre-panel/releases/tag/v9.1.0",
    "download": FILES_OF + SETUP_FILE,
    "notes": "Something new on every screen.",
    "published": "2026-11-01T10:00:00Z",
    "asset": {"name": SETUP_FILE, "url": FILES_OF + SETUP_FILE, "size": 100_000_000},
    "sums": FILES_OF + "SHA256SUMS",
    "wheel": "",
}


def newer_out(kind="setup", latest=NEWER):
    """/api/update: Libre Panel looks, and 9.1.0 is out."""
    from libre_panel import __version__

    return answer({"check": True, "current": __version__, "kind": kind, "latest": latest,
                   "newer": True, "asked": 1_790_000_000, "error": "", "later": ""})  # fmt: skip


class InstallRoute:
    """/api/update/install as the server answers it: ``state`` (which a test moves on, as the
    download would), and what a POST makes of it (``answers``: by its action)."""

    def __init__(self, **answers):
        # (the state before anything is fetched, as the app's install.rs says it)
        self.idle = {"state": "idle", "version": "", "how": "", "file": "", "where": "",
                     "done": 0, "total": 0, "checked": False, "error": ""}  # fmt: skip
        self.state, self.answers, self.posts = self.idle, answers, []

    def at(self, state, **more):
        return {**self.idle, "version": "9.1.0", "how": "setup", "file": SETUP_FILE,
                "total": 100_000_000, "state": state, **more}  # fmt: skip

    def __call__(self, route, request):
        if request.method == "POST":
            action = json.loads(request.post_data)["action"]
            self.posts.append(action)
            self.state = self.answers[action]
        route.fulfill(status=200, content_type="application/json", body=json.dumps(self.state))


def test_update_to_downloads_checks_and_installs_on_a_second_click(app_url):  # noqa: F811
    """Settings → About: what the button does is said first; the download's progress, its
    check, then Install and restart, which the app closes for."""
    install = InstallRoute()
    install.answers = {
        "download": install.at("downloading", done=40_000_000),
        "install": install.at("installing", checked=True),
    }
    routes = {"**/api/update*": newer_out(), "**/api/update/install": install}
    with browser_page(app_url, "settings/about", routes=routes) as page:
        row = page.locator("[data-about-update]")
        expect(row).to_contain_text("Libre Panel 9.1.0 is out")
        expect(row).to_contain_text("Something new on every screen.")
        expect(row).to_contain_text("installs the new version without questions (Windows may ask")
        expect(row.get_by_role("link", name="What is new")).to_have_attribute("href", NEWER["page"])
        row.get_by_role("button", name="Update to 9.1.0").click()
        expect(row.get_by_role("status")).to_have_text("Downloading: 40.0 MB of 100.0 MB")
        expect(row.locator("progress")).to_have_attribute("value", "40000000")
        install.state = install.at("downloading", done=70_000_000)
        expect(row.get_by_role("status")).to_have_text("Downloading: 70.0 MB of 100.0 MB")
        install.state = install.at("verifying", done=100_000_000)
        expect(row.get_by_role("status")).to_have_text("Checking the download …")
        expect(row.get_by_role("button", name="Install and restart")).to_have_count(0)
        install.state = install.at("ready", done=100_000_000, checked=True)
        expect(row.get_by_role("status")).to_contain_text("checked against the release's checksums")
        row.get_by_role("button", name="Install and restart").click()
        expect(row.get_by_role("status")).to_have_text(
            "Installing: Libre Panel closes and starts again in a moment."
        )
        assert install.posts == ["download", "install"]


def test_what_went_wrong_with_the_update_is_said_in_words(app_url):  # noqa: F811
    install = InstallRoute()
    words = "The download is not the file the release names: its SHA-256 differs. It is not …"
    install.answers = {"download": install.at("error", error=words)}
    install.state = install.at("error", error="The download did not work: no network")
    routes = {"**/api/update*": newer_out(), "**/api/update/install": install}
    with browser_page(app_url, "settings/about", routes=routes) as page:
        row = page.locator("[data-about-update]")
        expect(row.get_by_role("alert")).to_have_text("The download did not work: no network")
        row.get_by_role("button", name="Try again").click()
        expect(row.get_by_role("alert")).to_have_text(words)
        assert install.posts == ["download"]


def test_the_linux_tarball_is_downloaded_and_its_folder_shown(app_url):  # noqa: F811
    tarball = {**NEWER, "asset": {**NEWER["asset"], "name": "libre-panel-9.1.0-linux-x64.tar.gz"}}
    install = InstallRoute()
    ready = install.at("ready", how="open", checked=False, where="/home/kim/Downloads")
    install.state = install.answers["install"] = ready
    routes = {"**/api/update*": newer_out("linux", tarball), "**/api/update/install": install}
    with browser_page(app_url, "settings/about", routes=routes) as page:
        row = page.locator("[data-about-update]")
        expect(row).to_contain_text("unpack it in place of this folder yourself")
        expect(row.get_by_role("status")).to_contain_text("only its size was checked")
        expect(row.get_by_role("status")).to_contain_text("It is in /home/kim/Downloads.")
        row.get_by_role("button", name="Show the download").click()
        expect(row.get_by_role("button", name="Install and restart")).to_have_count(0)
        assert install.posts == ["install"]


def test_installed_with_pip_about_gives_the_command_and_no_button(app_url):  # noqa: F811
    wheel = FILES_OF + "libre_panel-9.1.0-py3-none-manylinux_2_35_x86_64.whl"
    pip = {**NEWER, "download": "", "asset": None, "sums": "", "wheel": wheel}
    routes = {"**/api/update*": newer_out("python", pip)}
    with browser_page(app_url, "settings/about", routes=routes) as page:
        row = page.locator("[data-about-update]")
        expect(row.locator("code")).to_have_text(f'pipx install --force "libre-panel @ {wheel}"')
        expect(row.get_by_role("button", name="Update to 9.1.0")).to_have_count(0)
        expect(row.get_by_role("link", name="What is new")).to_be_visible()
    # a release without a wheel for this platform: no command, the page
    routes = {"**/api/update*": newer_out("python", {**pip, "wheel": ""})}
    with browser_page(app_url, "settings/about", routes=routes) as page:
        row = page.locator("[data-about-update]")
        expect(row.get_by_role("link", name="What is new")).to_be_visible()
        expect(row.locator("code")).to_have_count(0)


def test_start_s_card_of_the_new_version_has_the_button_too(app_url, isolated_home):  # noqa: F811
    choose_theme(isolated_home, "lumen")
    install = InstallRoute()
    install.answers = {"download": install.at("downloading", done=1_000_000)}
    routes = {"**/api/update*": newer_out(), "**/api/update/install": install}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        card = page.locator("[data-update='new']")
        expect(card.get_by_role("link", name="Download")).not_to_have_class("btn btn-primary")
        card.get_by_role("button", name="Update to 9.1.0").click()
        expect(card.get_by_role("status")).to_have_text("Downloading: 1.0 MB of 100.0 MB")


# -- the sections in plain words, what few change under Advanced --------------------------------


def test_smooth_motion_asks_for_the_clip_and_takes_the_panels_own_name_on_a_click(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """Settings → Panel calls the video mode smooth motion; while it lacks the standby clip's
    name the row offers the one the panel's own app gives it (written only on the click), and
    once it is set the name is under Advanced, which an address opens."""
    from test_app_browser import panel_on_the_bus, radio

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    with browser_page(app_url, "settings/panel") as page:
        expect(page.locator(".settings-lead")).to_contain_text("smooth motion")
        card = page.locator("#panel-video")
        expect(card.locator(".settings-row-title").first).to_have_text("Smooth motion")
        expect(card).to_contain_text("Off for now. Missing: the name of the standby clip.")
        clip = card.locator(".clip-row")
        expect(clip).to_contain_text(f"Its own app calls it {CLIP}")
        assert not (isolated_home / "config.toml").exists()  # nothing written by asking
        clip.get_by_role("button", name="Use this name").click()
        waits_for(page, lambda: settings_config().device.video.local_clip == CLIP)
        assert settings_config().device.video.clip_asked is True  # Start need not ask
        expect(card).to_contain_text("On, 25 fps")
        expect(card.locator(".clip-row")).to_have_count(0)
        # the name is kept under Advanced, in plain words; the address opens it
        page.goto(f"{app_url}#/settings/panel/panel-advanced")
        advanced = page.locator("#panel-advanced")
        expect(advanced.locator(".settings-disclosure")).to_have_attribute("aria-expanded", "true")
        expect(page.get_by_label("Name of the standby clip")).to_have_value(CLIP)
        titles = advanced.locator(".settings-row-title").all_inner_texts()
        assert titles == [
            "Advanced",
            "Where the pictures go",
            "Picture file",
            "Stills",
            "Name of the standby clip",
            "Port of a serial panel",
            "Video program (ffmpeg)",
        ]
        # off: neither the rate nor the clip is asked for
        radio(page, "Smooth motion", "Off").click()
        waits_for(page, lambda: settings_config().device.video.mode == "off")
        expect(page.get_by_role("radiogroup", name="Frames per second")).to_have_count(0)
        expect(page.get_by_label("Name of the standby clip")).to_have_count(0)


def test_a_turzx_usb_panel_takes_its_stills_as_chosen_under_advanced(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """Settings → Panel → Advanced: how a TURZX USB panel takes its stills, automatic (JPEG on
    the 5.2", which shows no PNG), PNG or JPEG, written on the click; a serial panel has no
    such row."""
    from test_app_browser import panel_on_the_bus, radio

    panel_on_the_bus(monkeypatch, "turing-5.2-usb")
    with browser_page(app_url, "settings/panel/panel-advanced") as page:
        row = page.locator("#panel-advanced .stills-row")
        expect(row.locator(".settings-row-title")).to_have_text("Stills")
        expect(row.locator(".settings-row-hint")).to_contain_text("JPEG on the 5.2″")
        expect(radio(page, "Stills", "Automatic")).to_have_attribute("aria-checked", "true")
        assert not (isolated_home / "config.toml").exists()  # nothing written by looking
        radio(page, "Stills", "JPEG").click()
        waits_for(page, lambda: settings_config().device.still == "jpeg")
        expect(radio(page, "Stills", "JPEG")).to_have_attribute("aria-checked", "true")
        radio(page, "Stills", "PNG").click()
        waits_for(page, lambda: settings_config().device.still == "png")
    (isolated_home / "config.toml").write_text(
        'theme = "libre-default"\n\n[device]\nmodel = "turing-3.5"\n', encoding="utf-8"
    )
    panel_on_the_bus(monkeypatch)
    with browser_page(app_url, "settings/panel/panel-advanced") as page:
        expect(page.locator("#panel-found [data-serial-note]")).to_be_visible()  # it is known
        expect(page.locator("#panel-advanced .settings-row-title").nth(2)).to_have_text(
            "Picture file"
        )
        expect(page.locator("#panel-advanced .stills-row")).to_have_count(0)


def test_the_sensors_lead_with_what_is_in_use_and_fold_the_rest(app_url, isolated_home):  # noqa: F811
    """The sources in use are listed; the others wait under More sources, and how often they
    are read and how LibreHardwareMonitor is reached are under Advanced. What a source says when
    readings are missing shows on its row. A file that still asks for LibreHardwareMonitor
    inside Libre Panel (up to 0.9.4) is read as Automatic, and shows so: that is no choice."""
    from test_app_browser import radio

    from libre_panel.config import set_config_value

    set_config_value("sensors.providers", ["load", "librehardwaremonitor", "psutil"])
    set_config_value("sensors.librehardwaremonitor.mode", "inprocess")
    hint = "CPU temperature, power and fans need the sensor service."
    sources = {
        "background": True,
        "sources": [
            {"name": "librehardwaremonitor", "readings": 3, "problem": True, "hint": hint,
             "status": {}, "details": [["Mode", "sensor service"]]},
        ],
    }  # fmt: skip
    routes = {"**/api/plugins/control/sources": answer(sources)}
    with browser_page(app_url, "settings/sensors", routes=routes) as page:
        card = page.locator("#sensor-sources")
        expect(card.locator("h2")).to_have_text("Where the readings come from")
        expect(card.locator("[data-source='librehardwaremonitor']")).to_contain_text(hint)
        expect(card.locator(".source-row.unused")).to_have_count(0)
        card.locator(".sources-more").click()
        expect(card.locator(".source-row.unused[data-source='demo']")).to_have_count(1)
        # how often, and LibreHardwareMonitor: folded away until asked for
        expect(page.get_by_label("Reading interval")).to_have_count(0)
        page.locator("#sensor-advanced .settings-disclosure").click()
        expect(page.get_by_label("Reading interval")).to_be_visible()
        lhm = page.locator("#sensor-lhm")
        expect(lhm).to_contain_text("else asks the web server of a LibreHardwareMonitor")
        expect(lhm).not_to_contain_text("nside Libre Panel")
        modes = lhm.get_by_role("radiogroup", name="How it is read").get_by_role("radio")
        expect(modes).to_have_text(["Automatic", "Sensor service", "Web server"])
        expect(radio(page, "How it is read", "Automatic")).to_have_attribute("aria-checked", "true")
        expect(lhm.get_by_label("Address of the web server")).to_be_visible()


def test_game_mode_and_more_leads_with_game_mode_and_the_place_comes_first(app_url):  # noqa: F811
    with browser_page(app_url, "settings/services") as page:
        expect(page.locator("#settings-title")).to_have_text("Game mode and more")
        expect(page.locator(".settings-lead")).to_contain_text("Each is off until you switch it on")
        cards = page.locator(".settings-card.service")
        expect(cards.first).to_have_attribute("data-service", "game")
        notices = page.locator("[data-service='notices']")
        expect(notices.locator(".settings-row-title").first).to_have_text("Notices")
        expect(notices.locator(".settings-disclosure")).to_contain_text("Options · ")
        expect(page.locator(".note")).to_have_count(0)  # (what the note said is the lead now)
        # the weather needs a place: the place comes first, then the weather, then the look of
        # its symbols
        page.goto(f"{app_url}#/settings/weather")
        page.wait_for_selector("#weather")
        ids = page.locator(".settings-main .settings-card").evaluate_all(
            "cards => cards.map((c) => c.id)"
        )
        assert ids == ["place", "weather", "symbols"]
        # no command to type for a window of its own
        page.goto(f"{app_url}#/settings/system")
        page.wait_for_selector("#start")
        assert "--check" not in page.locator("#main").inner_text()


def test_the_sections_speak_german(app_url, monkeypatch):  # noqa: F811
    from test_app_browser import panel_on_the_bus

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    server_language(app_url, "de")
    with browser_page(app_url, "settings/panel") as page:
        card = page.locator("#panel-video")
        expect(card.locator(".settings-row-title").first).to_have_text("Flüssige Bewegung")
        expect(card.get_by_role("button", name="Diesen Namen nehmen")).to_be_visible()
        nav = page.locator(".settings-nav button")
        expect(nav.nth(4)).to_have_text("Spielmodus und mehr")  # (after Panel, Panels, Sensoren)
        page.goto(f"{app_url}#/settings/sensors")
        expect(page.locator("#sensor-sources h2")).to_have_text("Woher die Werte kommen")
        expect(page.locator(".sources-more")).to_contain_text("Weitere Quellen")


# -- Status: how it runs, in a calm sentence -------------------------------------------------------


RUN_STATE = """async ([background, status]) => {
  const { runState } = await import("/app/views/live/index.js");
  const { tone, title, text } = runState(background, status);
  return [tone, title, text];
}"""


def test_a_udisp_display_has_its_frames_a_second_in_the_app(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """Waveshare's USB display (#30) takes whole pictures at [video] fps: Settings → Panel
    offers them as for a TURZX panel in video mode, 60 the most, with a word of their own; and
    how much detail its JPEGs keep (#33)."""
    from test_app_browser import panel_on_the_bus, radio

    from libre_panel.config import edit_config

    panel_on_the_bus(monkeypatch)
    edit_config(("value", "device.model", "waveshare-2.8-udisp"))
    with browser_page(app_url, "settings/panel") as page:
        card = page.locator("#panel-video")
        expect(card).to_contain_text("takes each picture whole")
        radio(page, "Frames per second", "60").click()
        waits_for(page, lambda: settings_config().device.video.fps == 60)
        expect(card).to_contain_text("How much of each picture's detail its JPEG keeps")
        expect(radio(page, "Picture quality", "90")).to_be_checked()
        radio(page, "Picture quality", "100").click()
        waits_for(page, lambda: settings_config().device.jpeg_quality == 100)


def test_the_panel_s_fine_tuning_waits_folded_until_it_is_wanted(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """Settings → Panel: the video experiment and the colour check are for trying things out and
    finding faults, not for setting a panel up, so they wait under one row; it opens on a
    click, and by itself where one of the experiment's settings is not the default."""
    from test_app_browser import panel_on_the_bus

    from libre_panel.config import set_config_value

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    with browser_page(app_url, "settings/panel") as page:
        fold = page.locator("#panel-tinkering")
        expect(fold).to_contain_text("Fine-tuning for experiments")
        assert page.locator("#panel-video-experiment, #panel-colour-check").count() == 0
        fold.locator(".settings-disclosure").click()
        expect(page.locator("#panel-video-experiment")).to_be_visible()
        expect(page.locator("#panel-colour-check")).to_be_visible()
    set_config_value("video.crf", 18)  # tried: what was changed shows
    with browser_page(app_url, "settings/panel") as page:
        expect(page.locator("#panel-video-experiment")).to_be_visible()


def test_the_video_experiment_writes_each_choice_at_once_and_leads_back(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """Settings → Panel → Video experiment: the cap, the quality, the speed, the profile and
    the keyframes, each written on the click (no encoder to choose: the engine encodes);
    Status's tiles and the log's lines about the video under them; and a way back to what was
    measured, greyed while it holds."""
    from test_app_browser import panel_on_the_bus, radio

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    with browser_page(app_url, "settings/panel/panel-video-experiment") as page:
        card = page.locator("#panel-video-experiment")
        expect(card).to_contain_text("Video experiment")
        back = card.get_by_role("button", name="Back to the defaults")
        expect(back).to_be_disabled()  # nothing but the defaults yet
        radio(page, "Quality", "18").click()
        waits_for(page, lambda: settings_config().device.video.crf == 18)
        radio(page, "Cap on the bit rate", "16 Mbit/s").click()
        waits_for(page, lambda: settings_config().device.video.maxrate == "16M")
        radio(page, "Profile", "high").click()
        waits_for(page, lambda: settings_config().device.video.profile == "high")
        expect(page.get_by_label("Encoder", exact=True)).to_have_count(0)
        radio(page, "Frames per second", "60").click()  # the panel is told 70 with it
        waits_for(page, lambda: settings_config().device.video.device_fps == 70)
        assert settings_config().device.video.fps == 60
        expect(card.locator(".live-tile")).to_have_count(5)  # as Status shows them
        expect(card.locator(".experiment-log")).to_contain_text("Nothing about the video")
        expect(back).to_be_enabled()
        back.click()
        waits_for(page, lambda: settings_config().device.video.crf == 20)
        video = settings_config().device.video
        assert (video.maxrate, video.profile) == ("auto", "auto")
        assert (video.fps, video.device_fps) == (25, 60)
        expect(back).to_be_disabled()


def test_the_video_experiment_switches_whether_the_engine_composes_the_frames(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """Libre Panel's engine encodes and sends every TURZX panel's video: whether it composes
    the frames too is a switch, always there, written on the click; back to the defaults turns
    it on again. There is no switch for whether it sends, nor for videos straight to the
    panel: neither did anything since 0.9.0."""
    from test_app_browser import panel_on_the_bus

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    with browser_page(app_url, "settings/panel/panel-video-experiment") as page:
        card = page.locator("#panel-video-experiment")
        composes = card.get_by_role("switch", name="The engine composes the frames")
        expect(composes).to_be_checked()
        expect(card.get_by_role("switch", name="The engine sends the pictures")).to_have_count(0)
        expect(page.get_by_role("switch", name="Videos straight to the panel")).to_have_count(0)
        composes.click()
        waits_for(page, lambda: settings_config().device.video.engine_layers is False)
        expect(composes).not_to_be_checked()
        card.get_by_role("button", name="Back to the defaults").click()
        waits_for(page, lambda: settings_config().device.video.engine_layers is True)
        expect(composes).to_be_checked()


def test_the_video_experiment_chooses_the_engines_own_encoder(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """With Libre Panel's engine as the encoder: auto (the graphics card's where it is proven
    with the panels), x264 or the graphics card's encoder (Windows' Media Foundation), written
    on the click. Off Windows the choice shows only while the card's is set (from the file), to
    set x264 back; back to the defaults is auto again."""
    from test_app_browser import panel_on_the_bus

    from libre_panel.config import set_config_value

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    set_config_value("video.engine_encoder", "card")
    with browser_page(app_url, "settings/panel/panel-video-experiment") as page:
        group = page.locator("[role='radiogroup'][aria-label=\"The engine's encoder\"]")
        card = group.locator("[role='radio']", has_text="Graphics card (experiment)")
        x264 = group.locator("[role='radio']", has_text="x264 (processor)")
        expect(card).to_have_attribute("aria-checked", "true")
        x264.click()
        waits_for(page, lambda: settings_config().device.video.engine_encoder == "x264")
        expect(group).to_have_count(0)  # (not Windows: x264 is all there is here)
    set_config_value("video.engine_encoder", "card")
    with browser_page(app_url, "settings/panel/panel-video-experiment") as page:
        group = page.locator("[role='radiogroup'][aria-label=\"The engine's encoder\"]")
        expect(group.locator("[role='radio']")).to_have_text(
            ["auto", "x264 (processor)", "Graphics card (experiment)"])  # fmt: skip
        page.get_by_role("button", name="Back to the defaults").click()
        waits_for(page, lambda: settings_config().device.video.engine_encoder == "auto")


def test_the_video_experiment_runs_every_step_by_itself_on_the_running_app(
    background,  # noqa: F811
    monkeypatch,
):
    """With the background app: the run tries every step in turn (shortened here), a table
    says the outcome per step and panel (a PNG file takes no video), and the settings from
    before the run (quality 20) are back at the end."""
    from test_app_browser import panel_on_the_bus, radio

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")
    _app, url = background
    with browser_page(url, "settings/panel/panel-video-experiment") as page:
        card = page.locator("#panel-video-experiment")
        radio(page, "Quality", "20").click()
        waits_for(page, lambda: settings_config().device.video.crf == 20)
        card.get_by_role("button", name="Run every step by itself").click()
        expect(card.locator(".experiment-run-state")).to_contain_text("Done", timeout=30000)
        rows = card.locator(".experiment-results tbody tr")
        expect(rows.first).to_contain_text("auto cap, four minutes")
        expect(rows.first).to_have_attribute("data-verdict", "no video")
        assert settings_config().device.video.crf == 20  # the person's own, back
        expect(card.get_by_role("button", name="Copy the table")).to_be_visible()


def colour_check_on(monkeypatch):
    """Settings → Panel → Check the colours with a 9.2" on the bus."""
    from test_app_browser import panel_on_the_bus

    panel_on_the_bus(monkeypatch, "turing-9.2-usb")


@contextlib.contextmanager
def panel_showing_video(home, config, panel=1):
    """The Rust app in the background on ``config`` with the simulated 9.2" (test_rust_app.py's
    Rig, behind the engine's test link) as panel ``panel``, once that shows the engine's
    video: the address of the app and its API."""
    from test_app_browser import AppUrl, _rust_env
    from test_rust_app import Rig, _background, _until

    home.mkdir(parents=True, exist_ok=True)
    rig = Rig(home)
    try:
        rig.config(config)
        # (the browser tests' own environment; the panel is the rig's, not one on a test bus)
        env = {key: value for key, value in _rust_env().items()
               if key not in ("LIBRE_PANEL_HOME", "LP_TEST_BUS")}  # fmt: skip
        with _background(rig, **env) as (api, said):
            check = f"/api/colour-check?panel={panel}"
            assert _until(lambda: api("GET", check)[1]["video"]), said
            url = AppUrl(api.url)
            url.token = api.token
            yield url, api
            assert "panicked" not in "".join(said)
    finally:
        rig.close()


def test_the_colour_check_says_the_engine_converts_and_offers_no_choice_of_a_card(
    app_url,  # noqa: F811
    monkeypatch,
):
    """Libre Panel's engine converts every video's colours itself, on the processor
    (colours.rs): the card says so, and offers neither a check of a graphics card's conversion
    nor a way back to an automatic choice of who converts, also where config.toml still names
    one (video.pixels)."""
    from libre_panel.config import set_config_value

    colour_check_on(monkeypatch)
    set_config_value("video.pixels", "card")
    with browser_page(app_url, "settings/panel/panel-colour-check") as page:
        card = page.locator("#panel-colour-check")
        expect(card.locator("h2")).to_have_text("Check the colours")
        expect(card).to_contain_text("the panel's colours into video itself, on the processor")
        expect(card.locator(".colour-range")).to_be_visible()
        for gone in ("Check the colours", "Back to the automatic choice", "Show it on the panel"):
            expect(card.get_by_role("button", name=gone)).to_have_count(0)


def test_the_range_s_a_and_b_on_a_panel_showing_video_and_its_answer(isolated_home):
    """Panel 1, the simulated 9.2", shows the engine's video: no A/B of a card's conversion
    (the processor converts either way); *Is black too light on the panel? Compare* shows the
    test picture in limited (A) and full range (B) on it, one picture at a time, and *B looks
    right* writes the panel's video_range, the picture ends and the card says the range set."""
    from test_rust_app import VIDEO

    with panel_showing_video(isolated_home, VIDEO) as (url, api):
        with browser_page(url, "settings/panel/panel-colour-check") as page:
            card = page.locator("#panel-colour-check")
            expect(card.locator(".colour-now")).to_have_text(
                "Panel 1 now: Libre Panel's engine, its colours converted on the processor"
            )
            expect(card.get_by_role("button", name="Show it on the panel")).to_have_count(0)
            range_ = card.locator(".colour-range")
            expect(range_).to_have_attribute("data-range", "full")  # (as a 9.2" shows video)
            expect(range_.locator(".colour-range-now")).to_have_text(
                "Panel 1 gets its video in full range (0-255). Automatic: as its model is known "
                "to show video."
            )
            range_.get_by_role("button", name="Is black too light on the panel? Compare").click()
            expect(range_).to_contain_text("On panel 1: A: limited range (16-235)")
            show = api("GET", "/api/colour-check?panel=1")[1]["show"]
            assert (show["running"], show["panel"], show["value"]) == (True, 1, "limited")
            range_.get_by_role("button", name="B looks right").click()
            written = isolated_home / "config.toml"
            waits_for(page, lambda: 'video_range = "full"' in written.read_text(encoding="utf-8"))
            waits_for(
                page, lambda: not api("GET", "/api/colour-check?panel=1")[1]["show"]["running"]
            )
            expect(range_.locator(".colour-range-now")).to_have_text(
                "Panel 1 gets its video in full range (0-255). Set for this panel.", timeout=10000
            )
            expect(range_.get_by_role("button", name="B looks right")).to_have_count(0)


def test_the_range_s_answer_for_a_panel_beside_the_first_is_its_own(isolated_home):
    """Panel 2 chosen at the top, the simulated 9.2" in [[panels]] showing the engine's video
    beside a first panel without video: the range's comparison on panel 2 only, and *A looks
    right* writes its own video_range, in its [[panels]] table; the first panel's stays
    automatic."""
    config = ('[device]\ndriver = "virtual"\noutput = ""\n[video]\nfps = 25\n'
              '[[panels]]\ntheme = "lumen"\ndriver = "turzx"\nmodel = "turing-9.2-usb"\n'
              'video = { mode = "on", local_clip = "usr/data/clip.h264" }\n')  # fmt: skip
    with panel_showing_video(isolated_home, config, panel=2) as (url, api):
        with browser_page(url, "settings/panel/panel-colour-check") as page:
            page.wait_for_function(
                "(window.libre.store.get().settings?.config?.panels || []).length"
            )
            page.evaluate("() => { const s = window.libre.store;"
                          " s.set({ prefs: { ...s.get().prefs, target: 2 } }); }")  # fmt: skip
            card = page.locator("#panel-colour-check")
            expect(card.locator(".colour-now")).to_have_text(
                "Panel 2 now: Libre Panel's engine, its colours converted on the processor"
            )
            range_ = card.locator(".colour-range")
            range_.get_by_role("button", name="Is black too light on the panel? Compare").click()
            expect(range_).to_contain_text("On panel 2: A: limited range (16-235)")
            assert api("GET", "/api/colour-check?panel=2")[1]["show"]["panel"] == 2
            range_.get_by_role("button", name="A looks right").click()
            written = isolated_home / "config.toml"
            waits_for(
                page, lambda: 'video_range = "limited"' in written.read_text(encoding="utf-8")
            )
            device, panels = written.read_text(encoding="utf-8").split("[[panels]]")
            assert "video_range" not in device  # the first panel's: its own, automatic
            assert 'video_range = "limited"' in panels
            waits_for(
                page, lambda: not api("GET", "/api/colour-check?panel=2")[1]["show"]["running"]
            )
            expect(range_.locator(".colour-range-now")).to_contain_text(
                "Set for this panel.", timeout=10000
            )


def test_live_says_how_the_panel_runs_in_a_calm_sentence(app_url):  # noqa: F811
    """The numbers are the detail; the sentence above them says what they mean: smooth, slower
    than planned (and what helps), picture by picture, waiting (and why), paused, a fault."""

    def running(**numbers):
        return app_answer(**numbers)["panel"]

    with browser_page(app_url, "live", allow=PICTURE) as page:

        def of(background, status):
            return page.evaluate(RUN_STATE, [background, status])

        alone = of(False, None)
        assert alone[:2] == ["warn", "Libre Panel is not running in the background"]
        assert "Start menu" in alone[2] and "libre-panel" not in alone[2]  # no command
        assert of(True, running())[:2] == ["ok", "Runs smoothly at 50 fps"]
        slow = of(True, running(fps=30.2))
        assert slow[:2] == ["warn", "Runs slower than planned: 30 of 50 fps"]
        assert "Fewer frames per second" in slow[2]
        single = of(True, running(streaming=False, target_fps=5, fps=3.6))
        assert single == [
            "ok",
            "Runs, picture by picture",
            "A new picture whenever something changes, up to 5 a second.",
        ]
        hiccups = of(True, running(usb_errors=1, panel_restarts=1))
        assert hiccups[2] == "2 hiccups since it started; it recovered by itself each time."
        waiting = of(True, {"state": "waiting", "detail": "no panel", "stats": {}})
        assert waiting[:2] == ["warn", "Waiting for the panel"]
        assert waiting[2].startswith("Libre Panel says: no panel")
        assert of(True, {"state": "paused", "stats": {}})[:2] == ["off", "Paused"]
        broken = of(True, {"state": "error", "detail": "no USB library", "stats": {}})
        assert broken == ["error", "The panel needs attention", "no USB library"]


def test_live_names_things_as_settings_does(app_url, isolated_home):  # noqa: F811
    """A running panel in smooth motion: the calm line on top, the numbers under "In numbers";
    the services and the sensors by the names Settings gives them."""
    import json

    choose_theme(isolated_home)
    panel = {"background": True, "panel": app_answer()["panel"]}

    def handler(route, request):
        route.fulfill(status=200, content_type="application/json", body=json.dumps(panel))

    routes = {"**/api/plugins/control/panel": handler}
    with browser_page(app_url, "live", routes=routes, allow=PICTURE) as page:
        status = page.locator(".live-status")
        expect(status).to_have_text("Runs smoothly at 50 fps")
        expect(status).to_have_attribute("data-tone", "ok")
        expect(page.locator(".live-numbers .live-tile")).to_have_count(5)
        expect(page.locator(".live-side .section-title").first).to_have_text("Smooth motion")
        expect(page.locator("[data-service=notices] .live-row-name")).to_have_text("Notices")
        expect(page.locator("[data-service=memory] .live-row-name")).to_have_text(
            "Round report and history"
        )
        # each name and what it does whole, the one under the other (side by side, German's
        # were cut off: "Rundenbericht und Verlauf", "Bericht nach jede…")
        cut = page.locator(
            ".live-service .live-row-name, .live-service .live-row-note"
        ).evaluate_all(
            "(spans) => spans.filter((el) => el.scrollWidth > el.clientWidth + 1).length"
        )
        assert cut == 0
        name = page.locator("[data-service=memory] .live-row-name").bounding_box()
        note = page.locator("[data-service=memory] .live-row-note").bounding_box()
        assert note["y"] >= name["y"] + name["height"] - 1


def test_how_the_panel_is_mounted_is_asked_only_where_a_screen_has_a_version_for_it(
    app_url,  # noqa: F811
    isolated_home,
):
    """How the panel is mounted shows a screen in its version for a bar on end (Lumen Vertical).
    A 3.5″'s screens are each made one way (Column upright, Libre Default on its side), so there
    Settings → Panel offered a choice that did nothing; it leaves it out, as Start does."""
    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "libre-default")
    mounted = ".settings-row:has-text('How the panel is mounted')"
    for model, rows in (("turing-3.5", 0), ("turing-9.2-usb", 1)):
        set_config_value("device.model", model)
        with browser_page(app_url, "settings/panel") as page:
            expect(page.get_by_role("radiogroup", name="Picture turned")).to_have_count(1)
            expect(page.locator(mounted)).to_have_count(rows)


def test_a_late_read_of_the_settings_does_not_undo_a_click(app_url, isolated_home):  # noqa: F811
    """Settings → Panel reads config.toml as it opens. On a busy machine that answer came after a
    quick click's write and put the old value back: the choice jumped back, and a click on it
    then wrote nothing (it looked chosen already)."""
    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "lumen")
    set_config_value("device.orientation", "portrait")
    with browser_page(app_url, "home") as page:
        # from now on every read of the settings answers 1.5 s late; writes as ever
        page.evaluate(
            """() => {
              const fetch = window.fetch;
              window.fetch = async (url, options) => {
                const answer = await fetch(url, options);
                if (String(url).includes("/api/settings") && options?.method === "GET")
                  await new Promise((done) => setTimeout(done, 1500));
                return answer;
              };
            }"""
        )
        page.goto(f"{app_url}#/settings/panel")
        mounted = page.locator(".settings-row", has_text="How the panel is mounted")
        mounted.get_by_role("radio", name="Horizontal").click()
        waits_for(page, lambda: settings_config().device.orientation == "landscape")
        page.wait_for_timeout(2500)  # the read from opening the section has answered by now
        horizontal = mounted.get_by_role("radio", name="Horizontal")
        expect(horizontal).to_have_attribute("aria-checked", "true")
        mounted.get_by_role("radio", name="Vertical").click()
        waits_for(page, lambda: settings_config().device.orientation == "portrait")


def test_other_programs_get_a_key_and_an_address_once_it_is_switched_on(app_url, isolated_home):  # noqa: F811
    def read_key():  # (the notify key the app keeps beside config.toml, in notify.json)
        try:
            return json.loads((isolated_home / "notify.json").read_text(encoding="utf-8"))["key"]
        except OSError:
            return ""

    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "settings/services") as page:
        card = page.locator("#notify")
        expect(card).to_contain_text("Notices from other programs")
        expect(card.locator("[data-notify-address]")).to_have_count(0)
        card.get_by_role("switch", name="Let other programs show notices").click()
        waits_for(page, lambda: settings_config().allow_notify is True)
        address = card.locator("[data-notify-address]")
        expect(address).to_contain_text("/api/notify?key=")
        expect(address).to_contain_text(f"/api/notify?key={read_key()}&text=")
        expect(card.locator("[data-notify-command]")).to_contain_text('notify "Render finished"')
        card.get_by_role("button", name="Try it").click()  # no background app: it says so
        expect(page.locator(".toast").last).to_contain_text("Not shown")
        old = read_key()
        card.get_by_role("button", name="New key").click()
        page.locator(".dialog").get_by_role("button", name="New key").click()
        expect(address).not_to_contain_text(old)
        assert read_key() != old


def test_ai_activity_shows_what_it_adds_then_sets_up_and_takes_it_out(
    app_url,  # noqa: F811
    isolated_home,
    tmp_path,
    monkeypatch,
):
    from libre_panel.config import set_config_value

    home = tmp_path / "user"
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    monkeypatch.delenv("CODEX_HOME", raising=False)
    # (the Rust app looks for the program on PATH as it starts, with the page)
    programs = tmp_path / "bin"
    programs.mkdir()
    (programs / "claude").write_text("#!/bin/sh\nexit 1\n", encoding="utf-8")
    (programs / "claude").chmod(0o755)
    monkeypatch.setenv("PATH", f"{programs}{os.pathsep}{os.environ.get('PATH', '')}")
    choose_theme(isolated_home, "lumen")
    set_config_value("services.enabled", ["agents"])
    settings = home / ".claude" / "settings.json"

    def written():  # (Claude Code's settings, as the app wrote them)
        return json.loads(settings.read_text(encoding="utf-8")) if settings.is_file() else {}

    def port_of(text):  # (the port Libre Panel's hooks call, in a text of the settings)
        import re

        found = re.search(r"127\.0\.0\.1:(\d+)/api/ai/", text)
        return int(found.group(1)) if found else None

    def port():
        return port_of(json.dumps(written().get("hooks", {})))

    def told(what, data):
        """What Claude Code's hook (``what`` "hook") or status line ("status") tells the app:
        the Rust app's server is sent it as the command written into its settings sends it."""
        import re
        import urllib.request

        key = re.search(r"key=([A-Za-z0-9_-]+)", settings.read_text(encoding="utf-8")).group(1)
        address = f"{app_url}api/ai/{what}?agent=claude&key={key}"
        sent = urllib.request.Request(address, data=json.dumps(data).encode("utf-8"),
                                      headers={"Content-Type": "application/json"})  # fmt: skip
        with urllib.request.urlopen(sent, timeout=10) as answered:
            answered.read()

    with browser_page(app_url, "settings/services") as page:
        card = page.locator("[data-service='agents']")
        expect(card).to_contain_text("AI activity")
        claude = card.locator("[data-agent='claude']")
        expect(claude).to_contain_text("Not set up yet")
        expect(card.locator("[data-agent='codex']")).to_contain_text("Not found on this PC")
        claude.get_by_role("button", name="Set up").click()
        shown = page.locator(".dialog [data-agents-preview]")
        expect(shown).to_contain_text("/api/ai/hook?agent=claude")
        expect(shown).to_contain_text("statusLine")
        assert not settings.exists()  # not before it is confirmed
        page.locator(".dialog").get_by_role("button", name="Set up").click()
        expect(claude.get_by_role("button", name="Remove")).to_be_visible()
        assert "/api/ai/" in written()["statusLine"]["command"]  # the status line is ours
        plan = settings.read_text(encoding="utf-8")
        # set up, nothing heard yet: where it reports from
        expect(claude.locator(".settings-row-status")).to_have_text("Set up; no report from it yet")
        expect(claude.locator("[data-agents-waiting]")).to_contain_text("or the desktop app")
        expect(card.locator("[data-agent='cloud']")).to_have_count(0)  # (only the agents here)
        told("hook", {"hook_event_name": "SessionStart", "session_id": "s"})
        expect(claude.locator(".settings-row-status")).to_contain_text(
            "its last report came", timeout=10_000
        )  # (the card asks again every few seconds)
        expect(claude.locator("[data-agents-waiting]")).to_have_count(0)
        # the plan's usage: why none came yet, then where it came from
        usage, hint = (
            claude.locator("[data-agents-usage]"),
            claude.locator("[data-agents-line-hint]"),
        )
        expect(usage).to_contain_text("asked every few minutes while a theme shows")
        expect(hint).to_contain_text("only while Claude Code runs in a terminal")
        expect(card.locator("[data-agent='codex'] [data-agents-usage]")).to_have_count(0)
        told("status", {"rate_limits": {"five_hour": {"used_percentage": 12}}})
        expect(usage).to_contain_text("from its status line", timeout=10_000)
        expect(hint).to_have_count(0)
        claude.get_by_role("button", name="Remove").click()
        expect(claude).to_contain_text("Not set up yet")
        assert written() == {}
        # set up for the address Libre Panel had before its port was taken: set it up again
        settings.write_text(plan.replace(f"127.0.0.1:{port_of(plan)}/", "127.0.0.1:1/"),
                            encoding="utf-8")  # fmt: skip
        assert port() == 1
        page.reload()
        claude = page.locator("[data-service='agents'] [data-agent='claude']")
        expect(claude.locator(".settings-row-status")).to_have_text(
            "Set up for another address: set it up again"
        )
        claude.get_by_role("button", name="Set up again").click()
        page.locator(".dialog").get_by_role("button", name="Set up").click()
        expect(claude.get_by_role("button", name="Set up again")).to_have_count(0)
        assert port() not in (None, 1)


def test_a_shortcut_is_set_by_pressing_the_keys_and_taken_away_again(app_url, isolated_home):  # noqa: F811
    choose_theme(isolated_home, "lumen")
    # (the settings refuse two of the shortcuts: a 400 the browser logs)
    with browser_page(app_url, "settings/system", allow=("/api/settings",)) as page:
        card = page.locator("#hotkeys")
        expect(card).to_contain_text("Keyboard shortcuts")
        expect(card).to_contain_text("They work while Libre Panel runs in the background.")
        pause = card.locator("[data-hotkey='pause']")
        expect(pause).to_have_text("Not set")
        pause.click()
        expect(pause).to_have_text("Press the keys …")
        page.keyboard.down("Control")
        page.keyboard.down("Alt")  # a modifier alone: it waits for the key
        expect(pause).to_have_attribute("aria-pressed", "true")
        page.keyboard.press("KeyP")
        page.keyboard.up("Alt")
        page.keyboard.up("Control")
        waits_for(page, lambda: settings_config().hotkeys == {"pause": "Ctrl+Alt+P"})
        expect(pause).to_have_text("Ctrl+Alt+P")
        expect(page.locator(".palette")).to_have_count(0)  # Ctrl+K and the rest waited
        # Shift alone would take a letter from typing: refused, nothing written
        brighter = card.locator("[data-hotkey='brightness_up']")
        brighter.click()
        expect(brighter).to_have_text("Press the keys …")
        page.keyboard.press("Shift+KeyB")
        expect(page.locator(".toast").last).to_contain_text("needs Ctrl, Alt or Win")
        assert settings_config().hotkeys == {"pause": "Ctrl+Alt+P"}
        # the same keys for a second action: refused
        card.locator("[data-hotkey='open']").click()
        page.keyboard.press("Control+Alt+KeyP")
        expect(page.locator(".toast").last).to_contain_text("another action")
        brighter.click()
        page.keyboard.press("Escape")  # changed one's mind
        expect(brighter).to_have_text("Not set")
        # all of them off at once: the keys stay, greyed, and come back with the switch
        switch = card.get_by_role("switch", name="Use the shortcuts")
        expect(switch).to_have_attribute("aria-checked", "true")
        switch.click()
        waits_for(page, lambda: settings_config().hotkeys_enabled is False)
        expect(card).to_contain_text("Off: no key is taken")
        expect(pause).to_be_disabled()
        expect(pause).to_have_text("Ctrl+Alt+P")
        assert settings_config().hotkeys == {"pause": "Ctrl+Alt+P"}
        switch.click()
        waits_for(page, lambda: settings_config().hotkeys_enabled is True)
        expect(pause).to_be_enabled()
        card.get_by_role("button", name="Take Pause or resume the panel's shortcut away").click()
        waits_for(page, lambda: settings_config().hotkeys == {})


def test_the_running_app_says_which_shortcut_another_program_has(app_url, isolated_home):  # noqa: F811
    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "lumen")
    set_config_value("hotkeys.pause", "Ctrl+Alt+P")
    set_config_value("hotkeys.open", "Ctrl+Alt+L")
    answer = app_answer()
    answer["hotkeys"] = {
        "supported": True,
        "why": "",
        "keys": {
            "pause": {"combo": "Ctrl+Alt+P", "error": ""},
            "open": {"combo": "Ctrl+Alt+L", "error": "taken"},
        },
    }
    routes = {"**/api/app": answer_route(answer)}
    with browser_page(app_url, "settings/system", routes=routes) as page:
        card = page.locator("#hotkeys")
        expect(card.locator(".settings-row", has_text="Open Libre Panel")).to_contain_text(
            "Another program has this combination"
        )
        expect(card).not_to_contain_text("They work while Libre Panel runs")
        answer["hotkeys"] = {
            "supported": False,
            "why": "Wayland lets no program take keys for itself.",
            "keys": {},
        }
        page.reload()
        expect(card).to_contain_text("Wayland lets no program take keys for itself.")


def answer_route(data):
    """A route's handler that answers what ``data`` holds when it is asked (it may change)."""

    def handler(route, request):
        route.fulfill(status=200, content_type="application/json", body=json.dumps(data))

    return handler


def test_the_look_of_the_weather_symbols_is_chosen_on_a_tile_with_its_picture(
    app_url,  # noqa: F811
    isolated_home,
):
    """Settings → Weather and place: two tiles, each with a picture of its look; the second is the
    default, a click writes ``symbols`` to config.toml (the panel takes it at once: no note of a
    restart). The palette finds it under its own name."""
    choose_theme(isolated_home, "nimbus")
    with browser_page(app_url, "settings/weather") as page:
        tiles = page.locator(".symbol-pack-tile")
        expect(tiles).to_have_count(2)
        expect(page.locator('.symbol-pack-tile[data-pack="vivid"]')).to_have_attribute(
            "aria-checked", "true"
        )
        page.wait_for_function(
            "[...document.querySelectorAll('.symbol-pack-tile img')]"
            ".every((i) => i.naturalWidth > 0)"
        )  # each with its picture
        page.locator('.symbol-pack-tile[data-pack="classic"]').click()
        waits_for(page, lambda: settings_config().symbols == "classic")
        expect(page.locator('.symbol-pack-tile[data-pack="classic"]')).to_have_attribute(
            "aria-checked", "true"
        )
        expect(page.locator("#symbols .note.warn")).to_have_count(0)
        page.keyboard.press("Control+k")
        page.keyboard.type("weather symbols")
        expect(page.locator(".palette")).to_contain_text("Look of the weather symbols")


@pytest.mark.parametrize(("model", "said"), [("turing-3.5", True), ("turing-9.2-usb", False)])
def test_an_older_serial_panel_says_what_it_cannot_do(app_url, isolated_home, model, said):  # noqa: F811
    """Settings → Panel: a panel on a virtual COM port is slower and has no smooth motion, and
    the card says so under its name; a USB panel's card does not. Its motion is calm by itself,
    and full motion is a click away."""
    isolated_home.mkdir(parents=True, exist_ok=True)
    (isolated_home / "config.toml").write_text(
        f'theme = "libre-default"\n\n[device]\nmodel = "{model}"\n', encoding="utf-8"
    )
    with browser_page(app_url, "settings/panel") as page:
        page.wait_for_selector("#panel-found")
        note = page.locator("#panel-found [data-serial-note]")
        motion = page.locator(".motion-row")
        if said:
            expect(note).to_contain_text("no smooth motion")
            expect(motion.locator(".settings-row-status")).to_have_text(
                "Calm, as it is a USB serial panel"
            )
        else:
            expect(page.locator("#panel-found")).to_contain_text("USB")
            expect(note).to_have_count(0)
            expect(motion.locator(".settings-row-status")).to_have_count(0)
        motion.get_by_role("radio", name="Full motion").click()
        waits_for(page, lambda: settings_config().device.motion == "full")
        expect(motion.locator(".settings-row-status")).to_have_count(0)


def test_a_panel_written_from_notes_says_what_it_cannot_do(app_url, isolated_home):  # noqa: F811
    """Settings → Panel: what the panel cannot do under its name, in place of what an older
    serial panel says (the DS916 is on a serial port too, but takes whole pictures); seen on
    the hardware since an owner's report, it no longer says it was not."""
    isolated_home.mkdir(parents=True, exist_ok=True)
    (isolated_home / "config.toml").write_text(
        'theme = "libre-default"\n\n[device]\nmodel = "jonsbo-ds916"\n', encoding="utf-8"
    )
    with browser_page(app_url, "settings/panel") as page:
        page.wait_for_selector("#panel-found")
        note = page.locator("#panel-found [data-limits-note]")
        expect(note).to_contain_text("It takes whole JPEG pictures")
        expect(note).to_contain_text("no backlight control")
        expect(note).not_to_contain_text("Not yet seen on the hardware")
        expect(page.locator("#panel-found [data-serial-note]")).to_have_count(0)


def test_a_port_that_may_be_a_turing_panel_is_chosen_with_a_click(app_url, isolated_home):  # noqa: F811
    """Settings → Panel: a port with the USB ids other devices have too (an awake Turing rev. C
    panel whose serial number Windows does not tell) is offered with the panels it may be; a
    click on one is the panel."""
    models = [
        {"id": m, "label": label, "size": size, "shape": shape, "connection": "serial",
         "port": "COM12", "sure": False, "video": False}
        for m, label, size, shape in (
            ("turing-2.1", 'Turing 2.1" round', [480, 480], "round"),
            ("turing-5", 'Turing 5"', [800, 480], "rect"),
            ("turing-8.8", 'Turing 8.8"', [1920, 480], "rect"),
        )
    ]  # fmt: skip
    panel = {
        "configured": "auto", "found": None, "model": None, "running": None,
        "maybe": [{"port": "COM12", "models": models}],
        "video": {"mode": "auto", "fps": 50, "on": False, "usb": True, "gaps": []},
        "weather_theme": None,
    }  # fmt: skip
    with browser_page(app_url, "settings/panel", routes={"**/api/panel": answer(panel)}) as page:
        maybe = page.locator('[data-maybe-port="COM12"]')
        expect(maybe).to_contain_text("COM12 may be a Turing panel (rev. C)")
        expect(maybe.locator("button")).to_have_count(3)
        maybe.get_by_role("button", name="Turing 8.8″").click()
        waits_for(page, lambda: settings_config().device.model == "turing-8.8")


def test_the_transitions_card_sets_each_occasion_and_shows_one_on_the_panel(app_url):  # noqa: F811
    """Settings → Panel → Transitions: an occasion's own, the pace, what random picks from, and
    Show on the panel asks the app to play it there."""
    asked = []

    def app_action(route, request):
        if request.method != "POST":
            route.continue_()
            return
        asked.append(json.loads(request.post_data))
        route.fulfill(status=200, content_type="application/json", body="{}")

    with browser_page(app_url, "settings/panel", routes={"**/api/app": app_action}) as page:
        card = page.locator("#panel-transitions")
        expect(card).to_contain_text("Transitions")
        music = card.locator("[data-occasion='media']")
        expect(music.locator("select")).to_have_value("entrance")
        music.locator("select").select_option("glitch")
        waits_for(page, lambda: settings_config().transitions.occasions["media"] == "glitch")
        game = card.locator("[data-occasion='game']")
        expect(game.locator("select")).to_have_value("")  # its own: the entrance
        expect(game.locator("option").first).to_have_text("Its own (Entrance)")
        card.get_by_role("radio", name="Leisurely").click()
        waits_for(page, lambda: settings_config().transitions.speed == "slow")
        expect(card.get_by_text("Random picks from")).to_have_count(0)
        card.locator("[data-occasion='idle'] select").select_option("random")
        expect(card.get_by_text("Random picks from")).to_have_count(1)
        card.get_by_role("checkbox", name="Shatter").click()  # (checked once it is written)
        waits_for(page, lambda: "shatter" in settings_config().transitions.random)
        music.get_by_role("button", name="Show “Glitch” on the panel").click()
        waits_for(page, lambda: any(item.get("action") == "show_transition" for item in asked))
        shown = next(item for item in asked if item.get("action") == "show_transition")
        assert shown["value"] == {"name": "glitch", "label": "Glitch"}
