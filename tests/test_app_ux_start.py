"""Start in a real browser: the order of the launcher, what is new for who updated, the first
steps for who began with this version, the mounting question where it matters, the actions of
the gallery (sharing a theme and the community's themes too) and the screens in turn; skipped
without Playwright or Chromium."""

import json
import re
import zipfile

import pytest

pytest.importorskip("playwright.sync_api")

from community_github import GitHub, github  # noqa: E402, F401
from playwright.sync_api import expect  # noqa: E402
from test_app_browser import (  # noqa: E402, F401
    PICTURE,
    a_panel_app,
    app_answer,
    app_url,
    browser_page,
    choose_theme,
    clip_ready,
    game_option,
    game_theme,
    running_app,
    server_language,
    settings_config,
    shown_themes,
    unlock_route,
    waits_for,
    windows_download,
)

from libre_panel import __version__  # noqa: E402

# the header's choice of the panel (with more panels set up)
PANEL_SWITCH = "Which panel Start and Status show and Design edits"


def updated(home, seen=""):
    """What news.json says where Libre Panel ran in a version from before this release."""
    home.mkdir(parents=True, exist_ok=True)
    (home / "news.json").write_text(json.dumps({"first": "older", "seen": seen}), "utf-8")


def news_file(home):
    return json.loads((home / "news.json").read_text(encoding="utf-8"))


def main_column(page):
    """The classes of the launcher's main column, from the top (the first one of each)."""
    return page.locator(".start-main > *").evaluate_all(
        "parts => parts.map((p) => p.className.split(' ')[0])"
    )


def an_app(state="showing", theme="lumen", **kwargs):
    """``app_answer`` with the panel in ``state`` (and on it ``theme``), as a route's handler."""
    answer = app_answer(**kwargs)
    answer["panel"].update(state=state, theme=theme)

    def handler(route, request):
        if request.method == "GET":
            route.fulfill(status=200, content_type="application/json", body=json.dumps(answer))
        else:
            route.continue_()

    return handler


def test_the_launcher_answers_what_is_on_the_panel_before_what_to_do_next(
    app_url,  # noqa: F811
    isolated_home,
    monkeypatch,
):
    """What is missing comes first, with its fix; then what the panel shows now; then the next
    steps (smooth motion, the first steps); then what it shows when. The tiles that repeated the
    tabs are gone."""
    clip_ready(monkeypatch)
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        page.wait_for_selector(".start.launcher .clip-card")
        page.wait_for_selector(".first-steps")
        assert main_column(page) == [
            "panel-card", "clip-card", "cards-card", "first-steps", "pages-card"
        ]  # fmt: skip
        assert page.locator(".start-tile").count() == 0
        expect(page.locator(".start-more h2")).to_have_text("More for your panel")
    routes = {
        "**/api/app": a_panel_app(hint="CPU temperature, power and fans need the service."),
        "**/api/unlock": unlock_route(windows_download(), []),
    }
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        page.wait_for_selector(".unlock-card")
        assert main_column(page)[:2] == ["hint-card", "panel-card"]


def test_the_cards_of_lumens_slot_are_chosen_on_start_for_every_version_of_it(
    app_url,  # noqa: F811
    isolated_home,
):
    """Lumen's card slot (in each of its versions) leaves its cards to the person: Start shows
    them right under the panel in the order they are asked; the arrows move one, a switch takes
    one out or puts it back at the end, and config.toml keeps them (``cards``). AI activity that
    is not set up yet says where it is set up."""
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        card = page.locator(".cards-card")
        expect(card.locator("h2")).to_have_text("Cards on the panel")
        assert main_column(page)[:2] == ["panel-card", "cards-card"]
        rows = card.locator(".pages-card-row")

        def order():
            return rows.evaluate_all("r => r.map((e) => e.dataset.card)")

        assert order() == [
            "playback", "ai", "forecast", "date",  # chosen, then under "More cards"
            "download", "analog", "clock", "world", "outlook", "moon", "sun", "earth", "agenda",
            "net",
        ]  # fmt: skip
        expect(card.locator("[data-card='download']")).to_have_class(re.compile(r"\boff\b"))
        expect(card.locator("[data-card='download']")).to_be_hidden()
        card.get_by_role("button", name="Earlier: Weather").click()
        waits_for(page, lambda: settings_config().cards == ["playback", "forecast", "ai", "date"])
        card.get_by_role("switch", name="Show the card Music").click()
        waits_for(page, lambda: settings_config().cards == ["forecast", "ai", "date"])
        card.locator(".cards-choice-more > summary").click()
        expect(card.locator(".cards-choice-more > summary")).to_have_text("More cards (11)")
        card.get_by_role("switch", name="Show the card Download").click()
        waits_for(page, lambda: settings_config().cards == ["forecast", "ai", "date", "download"])
        expect(rows.first).to_have_attribute("data-card", "forecast")
        setup = card.locator("[data-card='ai'] .cards-choice-setup")
        expect(setup).to_have_text("Set up AI activity first")
        setup.click()
        page.wait_for_function("location.hash === '#/settings/services'")
    choose_theme(isolated_home, "arena")  # no card slot that leaves its cards to the person
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        page.wait_for_selector(".pages-card")
        expect(page.locator(".cards-card")).to_have_count(0)


def test_the_cards_take_turns_each_for_its_minutes_and_change_as_chosen(
    app_url,  # noqa: F811
    isolated_home,
):
    """The cards of Lumen's slot are the first with something to show, or take turns, each for
    its minutes (``cards = ["forecast for 10m", ...]``, ``card_order``), and go from one to the
    next as chosen (``card_transition``). In the first order a card after one that always has
    something is never on show, which its row says."""
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        card = page.locator(".cards-card")
        card.locator(".cards-choice-more > summary").click()
        card.get_by_role("switch", name="Show the card Analog clock").click()
        waits_for(page, lambda: settings_config().cards[-1] == "analog")
        never = card.locator("[data-card='analog'] .cards-choice-never")
        expect(never).to_contain_text("Never on show: Calendar before it always has something")
        expect(card.get_by_role("textbox", name="Minutes on show: Weather")).to_have_count(0)
        card.get_by_role("radio", name="in turn").click()
        waits_for(page, lambda: settings_config().card_order == "turns")
        expect(never).to_have_count(0)
        minutes = card.get_by_role("textbox", name="Minutes on show: Weather")
        expect(minutes).to_have_value("5")  # the slot's turn
        minutes.fill("10")
        minutes.press("Enter")
        waits_for(page, lambda: "forecast for 10m" in settings_config().cards)
        minutes = card.get_by_role("textbox", name="Minutes on show: Calendar")
        minutes.fill("1.5")
        minutes.press("Enter")
        waits_for(page, lambda: "date for 90s" in settings_config().cards)
        expect(card.get_by_role("textbox", name="Minutes on show: Calendar")).to_have_value("1.5")
        card.get_by_role("combobox", name="From one card to the next").select_option("fade")
        waits_for(page, lambda: settings_config().card_transition == "fade")
        card.get_by_role("button", name="Earlier: Weather").click()  # its time goes with it
        waits_for(page, lambda: settings_config().cards[:2] == ["playback", "forecast for 10m"])
    config = settings_config()
    assert (config.cards, config.card_order, config.card_transition) == (
        ["playback", "forecast for 10m", "ai", "date for 90s", "analog"],
        "turns",
        "fade",
    )


def test_who_updated_is_told_what_is_new_once_and_each_thing_is_done_right_there(
    app_url,  # noqa: F811
    isolated_home,
):
    choose_theme(isolated_home, "lumen")
    updated(isolated_home)
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        card = page.locator(".news-card")
        expect(card.locator("h2")).to_have_text("What's new in 0.9")
        expect(page.locator(".first-steps")).to_have_count(0)  # who updated knows the rest
        rows = card.locator(".first-step")
        # (no panel at hand whose start screen could be written: the news of it are left out)
        assert rows.evaluate_all("r => r.map((e) => e.dataset.step)") == ["lighter", "tray"]
        # lighter: what Libre Panel costs the PC, in Diagnose
        lighter = card.locator("[data-step='lighter']")
        expect(lighter).not_to_have_class(re.compile(r"\bdone\b"))
        lighter.get_by_role("button", name="Show me").click()
        page.wait_for_function("location.hash === '#/live/diagnose'")
        page.goto(f"{app_url}#/home")
        expect(card.locator("[data-step='lighter']")).to_have_class(re.compile(r"\bdone\b"))
        # the icon in the notification area: off at first, its switch in Settings
        tray = card.locator("[data-step='tray']")
        expect(tray).not_to_have_class(re.compile(r"\bdone\b"))
        tray.get_by_role("button", name="Show me").click()
        page.wait_for_function("location.hash === '#/settings/system'")
        page.get_by_role("switch", name=re.compile("^Icon in the (tray|notification area)")).click()
        waits_for(page, lambda: "tray_icon = true" in (isolated_home / "config.toml").read_text())
        page.goto(f"{app_url}#/home")
        expect(card.locator("[data-step='tray']")).to_have_class(re.compile(r"\bdone\b"))
        # closed: kept by the server, for the window and any browser alike
        card.get_by_role("button", name="Got it").click()
        expect(card).to_have_count(0)
        waits_for(page, lambda: news_file(isolated_home)["seen"] == "0.9")
        page.reload()
        page.wait_for_selector(".pages-card")
        page.wait_for_function("window.libre.store.get().news?.seen === '0.9'")
        expect(page.locator(".news-card")).to_have_count(0)
        expect(page.locator(".first-steps")).to_have_count(0)


def test_the_news_tell_of_the_start_screen_where_the_panel_is_mounted_upside_down(
    app_url,  # noqa: F811
    isolated_home,
):
    """A panel at hand whose start screen can be written, mounted upside down: its logo and
    clip can be written upright now, and the news say so; not where it is mounted upright, nor
    for a panel whose start screen is not written to it."""
    choose_theme(isolated_home, "lumen")
    updated(isolated_home)
    models = [{"id": "turing-8.8-usb", "writes": True}, {"id": "turing-5.2-usb", "writes": False}]
    told = {"model": "turing-8.8-usb", "panel": 0, "models": models}
    answered = []

    def start_screen(route, request):
        answered.append(told["model"])
        route.fulfill(status=200, content_type="application/json", body=json.dumps(told))

    routes = {"**/api/app": a_panel_app(), "**/api/start-screen?*": start_screen}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        rows = page.locator(".news-card .first-step")
        expect(rows).to_have_count(2)
        assert rows.evaluate_all("r => r.map((e) => e.dataset.step)") == ["lighter", "tray"]
    config = isolated_home / "config.toml"
    config.write_text(config.read_text("utf-8") + "\n[device]\nrotate = 180\n", "utf-8")
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        rows = page.locator(".news-card .first-step")
        expect(rows).to_have_count(3)
        assert rows.evaluate_all("r => r.map((e) => e.dataset.step)") == [
            "lighter",
            "tray",
            "start-screen",
        ]
        rows.nth(2).get_by_role("button", name="Show me").click()
        page.wait_for_function("location.hash === '#/settings/panel/start-screen'")
    told["model"] = "turing-5.2-usb"
    answered.clear()
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        waits_for(page, lambda: "turing-5.2-usb" in answered)
        page.wait_for_timeout(500)  # (what the answer shows has long been shown)
        expect(page.locator(".news-card .first-step")).to_have_count(2)


def test_who_began_with_this_version_gets_the_first_steps_and_no_news(
    app_url,  # noqa: F811
    isolated_home,
):
    """A first start: the choice goes on the panel and Start goes on to the launcher, where the
    panel's card leads and the first steps follow."""
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        page.wait_for_selector(".start.first .theme-card")
        page.locator(".theme-card[data-theme='lumen'] .theme-card-main").click()
        page.wait_for_selector(".start.launcher .first-steps")
        expect(page.locator(".panel-card h2")).to_contain_text("Turing 9.2")
        expect(page.locator(".news-card")).to_have_count(0)
        assert main_column(page)[0] == "panel-card"
        assert news_file(isolated_home) == {"first": __version__, "seen": ""}


RELEASES = "https://github.com/syntensa/libre-panel/releases/latest"


def a_torn_download(lacks):
    """/api/panel as the server answers it, for an app that runs from a download which lacks
    the programs ``lacks``, as a route's handler."""

    def handler(route, request):
        answer = route.fetch().json()
        answer["download"] = {"lacks": lacks, "page": RELEASES}
        route.fulfill(status=200, content_type="application/json", body=json.dumps(answer))

    return handler


def test_a_first_start_says_what_is_wrong_and_nothing_while_all_is_well(
    app_url,  # noqa: F811
    isolated_home,
):
    """A first start shows the checks' card above "How should it look?" only for what is of
    the worst tone: a download that lacks a program it carries, with the way to it again. What
    is only a warning (no panel, which the panel strip says; no background app) waits for the
    launcher, and with nothing worse there is no card at all."""
    with browser_page(app_url, "home", allow=PICTURE) as page:
        page.wait_for_selector(".start.first .theme-card")
        page.wait_for_function("window.libre.store.get().panelInfo !== null")
        page.wait_for_timeout(300)
        expect(page.locator(".panel-strip")).to_contain_text("No panel found yet")
        expect(page.locator(".health")).to_have_count(0)
    routes = {"**/api/app": a_panel_app(), "**/api/panel": a_torn_download(["ffmpeg"])}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        card = page.locator(".start.first .health.compact")
        expect(card).to_be_visible()
        expect(card.locator(".health-item")).to_have_count(1)
        item = card.locator(".health-item[data-health='download']")
        # (whole, not squeezed by the gallery under it: the card hides what overflows it)
        assert card.bounding_box()["height"] >= item.bounding_box()["height"] > 40
        expect(item).to_contain_text("This download of Libre Panel is not complete")
        expect(item).to_contain_text("The video program ffmpeg came with the download")
        expect(item.get_by_role("link", name="Download again")).to_have_attribute("href", RELEASES)
        order = page.locator(".start.first > *").evaluate_all(
            "parts => parts.map((p) => p.className.split(' ')[0])"
        )
        assert order.index("health") < order.index("start-head"), order
        expect(page.locator(".start.first .theme-card").first).to_be_visible()


def test_the_mounting_question_is_asked_only_where_it_changes_something(
    app_url,  # noqa: F811
    isolated_home,
):
    """A bar has screens in a version for it on end; a 3.5″ has none, so it is not asked how it
    is mounted, neither on a first start nor in the first steps."""
    small = {"**/api/app": a_panel_app(target='Turing 3.5"')}
    with browser_page(app_url, "home", routes=small, allow=PICTURE) as page:
        page.wait_for_selector(".start.first .theme-card")
        expect(page.locator(".panel-strip")).to_contain_text("Turing 3.5")
        expect(page.locator(".start-mounted")).to_have_count(0)
        expect(page.locator(".start-step-number")).to_have_count(0)  # one step: no numbers
        page.locator(".theme-card-main").first.click()
        page.wait_for_selector(".first-steps")
        expect(page.locator(".first-steps [data-step='mounted']")).to_have_count(0)
    choose_theme(isolated_home, "lumen")  # (back to a first start's question below)
    (isolated_home / "config.toml").unlink()
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        page.wait_for_selector(".start.first .theme-card")
        expect(page.locator(".start-mounted")).to_have_count(1)
        expect(page.locator(".start-step-number")).to_have_text(["1", "2"])


def test_game_mode_switched_on_from_the_overview_gets_its_game_screen(
    app_url,  # noqa: F811
    isolated_home,
):
    """As in the first steps: the row names the screen game mode shows, Arena on a bar, and the
    switch puts it there; off and on again, it stays."""
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        row = page.locator(".pages-card [data-page='game']")
        expect(row.locator(".pages-card-theme")).to_have_text("Arena")
        row.get_by_role("switch").click()
        waits_for(page, lambda: "game" in settings_config().services.enabled)
        assert game_theme() == "arena"
        row.get_by_role("switch").click()
        waits_for(page, lambda: game_option("automatic") is False)
        expect(row.locator(".pages-card-theme")).to_have_text("Arena")
        assert game_theme() == "arena"


def test_the_panels_card_shows_the_theme_while_the_panel_shows_nothing(
    app_url,  # noqa: F811
    isolated_home,
):
    choose_theme(isolated_home, "lumen")
    routes = {"**/api/app": an_app("waiting", target="")}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        picture = page.locator(".panel-picture.still")
        expect(picture.locator("img")).to_have_attribute("src", re.compile(r"/api/themes/lumen/"))
        expect(picture.locator(".panel-picture-note")).to_have_text(
            "No panel yet: this is the theme it will show."
        )
        expect(page.locator(".panel-card h2")).to_have_text("Waiting for the panel")


def test_every_card_of_the_gallery_names_its_actions(app_url, isolated_home):  # noqa: F811
    """A click on a card puts it on the panel (its name says so); "Edit" and "Export…" are always
    there, with their names, and cover nothing of the card's text in either language."""

    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home/themes", allow=PICTURE) as page:
        page.wait_for_selector(".theme-card")
        almanac = page.locator(".theme-card[data-theme='almanac']")
        expect(almanac.locator(".theme-card-main")).to_have_attribute(
            "aria-label", "Show “Almanac” on the panel"
        )
        edit = almanac.get_by_role("button", name="Edit “Almanac”")
        expect(edit).to_be_visible()  # without a pointer over it
        expect(edit).to_have_text("Edit")
        expect(almanac.get_by_role("button", name="Export “Almanac”…")).to_be_visible()
        assert page.locator(".theme-card-edit").count() == len(shown_themes(page))
        assert page.locator(".theme-card-export").count() == len(shown_themes(page))
    server_language(app_url, "de")
    with browser_page(app_url, "home/themes", allow=PICTURE) as page:
        page.wait_for_selector(".theme-card")
        for card in page.locator(".theme-card").all():
            edit = card.locator(".theme-card-actions").bounding_box()
            for part in (".theme-card-name", ".theme-card-note"):
                text = card.locator(part).bounding_box()
                apart = (
                    text["x"] + text["width"] <= edit["x"]
                    or text["y"] >= edit["y"] + edit["height"]
                )
                assert apart, (card.get_attribute("data-theme"), part)


def test_screens_in_turn_say_what_is_missing_and_what_is_not_saved(
    app_url,  # noqa: F811
    isolated_home,
):
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home/sequence", allow=PICTURE) as page:
        page.wait_for_selector(".sequence-add")
        foot = page.locator(".sequence-foot")
        expect(foot.locator(".sequence-unsaved")).to_have_count(0)
        page.get_by_role("button", name="Add a screen").click()
        expect(page.locator(".sequence-step select")).to_have_value("lumen")  # the one on the panel
        expect(foot).to_contain_text("Add another screen: with one, nothing changes.")
        expect(foot.locator(".sequence-unsaved")).to_have_text("Not saved yet")
        page.get_by_role("button", name="Add a screen").click()
        expect(foot).not_to_contain_text("Add another screen")
        page.get_by_role("button", name="Save and start").click()
        expect(page.get_by_role("button", name="Stop")).to_be_visible()
        expect(foot.locator(".sequence-unsaved")).to_have_count(0)
    assert settings_config().sequence.on


def test_start_switches_the_volume_on_for_every_screen_and_leads_to_its_look(
    app_url,  # noqa: F811
    isolated_home,
):
    """More for your panel: the volume over every screen, switched on right there, and its
    style a click away in Look."""
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home", routes={"**/api/app": a_panel_app()}, allow=PICTURE) as page:
        tile = page.locator("[data-volume-tile]")
        expect(tile).to_contain_text("When you turn it, on every screen")
        tile.get_by_role("switch", name="Show the volume").click()
        waits_for(page, lambda: "notices" in settings_config().services.enabled)
        expect(tile).to_contain_text("On every screen: As the notices")
        tile.get_by_role("button", name="Style").click()
        page.wait_for_url(re.compile(r"#/look$"))
        expect(page.locator("[data-look-volume]")).to_be_in_viewport()


def update_route(latest=None, kind="setup"):
    """/api/update as the server answers it, GitHub's part made up: whether to look comes from
    config.toml as the server reads it; a POST of "later" is kept for the next answer."""
    later = {"version": ""}

    def handler(route, request):
        if request.method == "POST":
            later["version"] = json.loads(request.post_data)["later"]
        check = settings_config().check_updates
        body = {
            "check": check,
            "current": __version__,
            "kind": kind,
            "latest": latest if check else None,
            "newer": bool(check and latest),
            "asked": 1_790_000_000 if check else None,
            "error": "",
            "later": later["version"],
        }
        route.fulfill(status=200, content_type="application/json", body=json.dumps(body))

    return handler


NEW = {
    "version": "9.1.0",
    "page": "https://github.com/syntensa/libre-panel/releases/tag/v9.1.0",
    "download": "https://github.com/syntensa/libre-panel/releases/download/v9.1.0/setup.exe",
    "notes": "Something new on every screen.",
    "published": "2026-11-01T10:00:00Z",
}


def test_start_asks_once_whether_to_look_for_new_versions(app_url, isolated_home):  # noqa: F811
    choose_theme(isolated_home, "lumen")
    routes = {"**/api/update*": update_route()}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        card = page.locator("[data-update='ask']")
        expect(card).to_contain_text("Hear of new versions?")
        expect(card).to_contain_text("nothing of you or your panel is sent")
        card.get_by_role("button", name="Yes, look").click()
        waits_for(page, lambda: settings_config().check_updates is True)
        expect(card).to_have_count(0)  # asked once: nothing newer, no card
        page.reload()
        page.wait_for_selector(".view > *")
        expect(page.locator("[data-update]")).to_have_count(0)


def test_no_thanks_is_kept_and_settings_switch_it_on_later(app_url, isolated_home):  # noqa: F811
    choose_theme(isolated_home, "lumen")
    routes = {"**/api/update*": update_route()}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        page.get_by_role("button", name="No, thanks").click()
        waits_for(page, lambda: settings_config().check_updates is False)
        expect(page.locator("[data-update]")).to_have_count(0)
        page.goto(f"{app_url}#/settings/system")
        row = page.locator("[data-updates]")
        switch = row.get_by_role("switch", name="Look for new versions")
        expect(switch).to_have_attribute("aria-checked", "false")
        switch.click()
        waits_for(page, lambda: settings_config().check_updates is True)
        expect(row).to_contain_text(f"Up to date ({__version__})")
        expect(row.get_by_role("button", name="Look now")).to_be_visible()


def test_a_newer_version_shows_with_its_download_until_later(app_url, isolated_home):  # noqa: F811
    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "lumen")
    set_config_value("check_updates", True)
    routes = {"**/api/update*": update_route(NEW)}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        card = page.locator("[data-update='new']")
        expect(card).to_contain_text("Libre Panel 9.1.0 is out")
        expect(card).to_contain_text("Something new on every screen.")
        expect(card).to_contain_text(f"You have {__version__}.")
        expect(card.get_by_role("link", name="Download")).to_have_attribute("href", NEW["download"])
        expect(card.get_by_role("link", name="What is new")).to_have_attribute("href", NEW["page"])
        with page.expect_request(lambda r: r.url.endswith("/api/update") and r.method == "POST"):
            card.get_by_role("button", name="Later").click()
        expect(card).to_have_count(0)
        page.goto(f"{app_url}#/settings/system")
        row = page.locator("[data-updates]")
        expect(row).to_contain_text("Libre Panel 9.1.0 is out.")
        expect(row.get_by_role("link", name="Get 9.1.0")).to_have_attribute("href", NEW["download"])


def test_installed_with_pip_the_card_gives_the_command(app_url, isolated_home):  # noqa: F811
    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "lumen")
    set_config_value("check_updates", True)
    wheel = ("https://github.com/syntensa/libre-panel/releases/download/v9.1.0/"
             "libre_panel-9.1.0-py3-none-manylinux_2_35_x86_64.whl")  # fmt: skip
    pip = {**NEW, "download": "", "wheel": wheel}
    routes = {"**/api/update*": update_route(pip, kind="python")}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        card = page.locator("[data-update='new']")
        expect(card.locator("code")).to_have_text(f'pipx install --force "libre-panel @ {wheel}"')
        expect(card.get_by_role("link", name="Download")).to_have_count(0)
        expect(card.get_by_role("link", name="What is new")).to_be_visible()
    # a release without a wheel for this platform: no command, the page and "Later"
    routes = {"**/api/update*": update_route({**pip, "wheel": ""}, kind="python")}
    with browser_page(app_url, "home", routes=routes, allow=PICTURE) as page:
        card = page.locator("[data-update='new']")
        expect(card.get_by_role("link", name="What is new")).to_be_visible()
        expect(card.locator("code")).to_have_count(0)


def test_start_shows_the_panel_the_header_chose_and_the_header_counts_every_panel(
    isolated_home, monkeypatch
):
    """With three panels (the first and two beside it, PNG files here) the header offers
    Panel 1, 2 and 3, and Start's card shows the chosen one: its state, its theme, its
    picture; the first panel's controls (brightness, upside down) stay the first's."""
    isolated_home.mkdir(parents=True, exist_ok=True)
    out = isolated_home.as_posix()
    (isolated_home / "config.toml").write_text(
        f'theme = "libre-default"\nfps = 5\n\n[device]\ndriver = "virtual"\n'
        f'output = "{out}/one.png"\n'
        f'\n[[panels]]\ndriver = "virtual"\ntheme = "pico"\noutput = "{out}/two.png"\n'
        f'\n[[panels]]\ndriver = "virtual"\ntheme = "slate"\noutput = "{out}/three.png"\n',
        encoding="utf-8",
    )
    with running_app() as (_app, url), browser_page(url, "home", allow=PICTURE) as page:
        switch = page.get_by_role("radiogroup", name=PANEL_SWITCH)
        expect(switch.get_by_role("radio")).to_have_count(3)
        page.wait_for_selector(".panel-card .state-dot.showing")
        expect(page.locator(".panel-card h2")).to_contain_text("Libre Default")
        expect(page.locator(".panel-card-brightness")).to_have_count(1)
        switch.get_by_role("radio", name="Panel 2").click()
        expect(page.locator(".panel-card h2")).to_contain_text("Pico", timeout=20000)
        expect(page.locator(".panel-card-brightness")).to_have_count(0)
        switch.get_by_role("radio", name="Panel 3").click()
        expect(page.locator(".panel-card h2")).to_contain_text("Slate", timeout=20000)
        switch.get_by_role("radio", name="Panel 1").click()
        expect(page.locator(".panel-card h2")).to_contain_text("Libre Default")
        # Status is about the panel the header chose: the first's numbers, the others' line
        page.goto(f"{url}#/live")
        page.wait_for_selector(".live-numbers")
        switch.get_by_role("radio", name="Panel 2").click()
        expect(page.locator(".live-state")).to_contain_text("Pico", timeout=20000)
        expect(page.locator(".live-numbers")).to_have_count(0)
        switch.get_by_role("radio", name="Panel 1").click()
        page.wait_for_selector(".live-numbers")


# -- sharing a theme ---------------------------------------------------------------------------


def test_a_theme_goes_out_as_a_file_and_comes_back_in_from_one(
    app_url,  # noqa: F811
    isolated_home,
    tmp_path,
):
    """Export… on a card saves the theme as a .zip; Import… (or the file dropped on the gallery)
    adds a shared one to yours, and the gallery shows it marked, in view and focused. A file
    that is no theme is said so in words."""
    choose_theme(isolated_home, "lumen")
    allow = (*PICTURE, "name=holiday.zip")  # (the server says no to that one, on purpose)
    with browser_page(app_url, "home/themes", allow=allow) as page:
        page.wait_for_selector(".theme-card")
        with page.expect_download() as download:
            page.get_by_role("button", name="Export “Almanac”…").click()
        assert download.value.suggested_filename == "almanac.zip"
        saved = tmp_path / "almanac.zip"
        download.value.save_as(saved)
        with zipfile.ZipFile(saved) as archive:
            assert archive.namelist() == ["almanac/theme.json", "almanac/assets/backdrop.png"]
        with page.expect_file_chooser() as chooser:
            page.get_by_role("button", name="Import…").click()
        chooser.value.set_files(str(saved))
        card = page.locator(".theme-card[data-theme='almanac-2']")
        expect(card).to_have_class(re.compile(r"\bselected\b"))
        expect(card.locator(".theme-card-main")).to_be_focused()
        expect(card).to_be_in_viewport()
        assert (isolated_home / "themes" / "almanac-2" / "assets" / "backdrop.png").is_file()
        # dropped on the gallery, the same file comes in once more
        page.evaluate(
            """(bytes) => {
              const data = new DataTransfer();
              const file = new File([new Uint8Array(bytes)], "almanac.zip");
              data.items.add(file);
              const gallery = document.querySelector(".start.gallery");
              for (const kind of ["dragover", "drop"]) {
                const options = { dataTransfer: data, bubbles: true, cancelable: true };
                gallery.dispatchEvent(new DragEvent(kind, options));
              }
            }""",
            list(saved.read_bytes()),
        )
        expect(page.locator(".theme-card[data-theme='almanac-3']")).to_have_class(
            re.compile(r"\bselected\b")
        )
        bad = tmp_path / "holiday.zip"
        bad.write_bytes(b"holiday photos, not a zip")
        with page.expect_file_chooser() as chooser:
            page.get_by_role("button", name="Import…").click()
        chooser.value.set_files(str(bad))
        expect(page.locator(".toast.error")).to_contain_text("This file is not a .zip")
        assert sorted(path.name for path in (isolated_home / "themes").iterdir()) == [
            "almanac-2",
            "almanac-3",
        ]


def test_the_list_names_the_panel_of_the_version_this_panel_shows(app_url, isolated_home):  # noqa: F811
    """On the 12.3″ the list said "Turing 9.2″ · 1920 × 720" of Almanac and Arena: the panel
    their first version is made for beside the size of the version this panel shows. It names
    the panel of that version."""
    from test_app_browser import app_answer

    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "lumen")
    set_config_value("device.model", "turing-12.3-usb")
    answer = app_answer()
    answer["panel"] = {**answer["panel"], "theme": "lumen", "model": "turing-12.3-usb",
                       "size": [1920, 720]}  # fmt: skip

    def app(route, request):
        if request.method != "GET":
            return route.continue_()
        route.fulfill(status=200, content_type="application/json", body=json.dumps(answer))

    with browser_page(app_url, "home", routes={"**/api/app": app}, allow=PICTURE) as page:
        note = page.locator(".quick-theme[data-theme='almanac'] .quick-theme-note")
        expect(note).to_have_text("Turing 12.3″ · 1920 × 720")
        # one with no version for this panel says what it is made for
        column = page.locator(".quick-theme[data-theme='column'] .quick-theme-note")
        if column.count():
            expect(column).to_have_text("Turing 3.5″ · 320 × 480")


def test_the_card_names_the_theme_as_the_list_beside_it_does(app_url, isolated_home):  # noqa: F811
    """The 12.3″ shows Lumen in its version for that panel, "Lumen 12.3″", and the card's title
    took that name: „Turing 12.3″ zeigt „Lumen 12.3″“", an inch mark against the quotation
    mark. It names the theme, as the list beside it does; the panel is in the title already."""
    from test_app_browser import app_answer

    from libre_panel.config import set_config_value

    choose_theme(isolated_home, "lumen")
    set_config_value("device.model", "turing-12.3-usb")
    answer = app_answer(target='Turing 12.3", video 25 fps')
    answer["panel"] = {**answer["panel"], "state": "showing", "theme": "lumen-1920x720",
                       "model": "turing-12.3-usb", "size": [1920, 720]}  # fmt: skip

    def app(route, request):
        if request.method != "GET":
            return route.continue_()
        route.fulfill(status=200, content_type="application/json", body=json.dumps(answer))

    with browser_page(app_url, "home", routes={"**/api/app": app}, allow=PICTURE) as page:
        expect(page.locator(".panel-card-title h2")).to_have_text("Turing 12.3″ shows “Lumen”")
        listed = page.locator(".quick-theme[data-theme='lumen'] .quick-theme-name")
        expect(listed).to_have_text("Lumen")


# The words of the last line of each shown text that stands in more than one line.
LAST_LINES = """(selector) => [...document.querySelectorAll(selector)].filter(
  (e) => e.offsetParent
).map((e) => {
  const tops = [];
  const walker = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    for (const found of node.textContent.matchAll(/\\S+/g)) {
      const range = document.createRange();
      range.setStart(node, found.index);
      range.setEnd(node, found.index + found[0].length);
      const boxes = range.getClientRects();
      if (boxes.length) tops.push([found[0], Math.round(boxes[boxes.length - 1].top)]);
    }
  }
  const lines = [...new Set(tops.map(([, top]) => top))].sort((a, b) => a - b);
  const last = tops.filter(([, top]) => top === lines[lines.length - 1]).map(([word]) => word);
  const wrap = getComputedStyle(e).textWrap;
  return { text: e.innerText.trim(), lines: lines.length, last, wrap };
}).filter((text) => text.lines > 1)"""


def test_a_text_does_not_end_in_a_word_alone(app_url, isolated_home):  # noqa: F811
    """Beside Start's themes the cards said "Ein Theme für jedes Panel auf einmal, mit einem /
    Klick" and "Wenn du sie änderst, auf jedem / Screen": a last line of one word, in one text
    of six across the app's views and languages. The lines break so that it has company, where
    the browser knows how; what is typed into a field stays where it was typed."""

    choose_theme(isolated_home, "lumen")
    server_language(app_url, "de")
    with browser_page(app_url, "home", allow=PICTURE) as page:
        if not page.evaluate("CSS.supports('text-wrap', 'pretty')"):
            pytest.skip("this browser does not know text-wrap: pretty")
        page.wait_for_selector(".more-row-text .muted")
        texts = page.evaluate(LAST_LINES, ".more-row-text .muted")
        assert texts, "no text in lines to look at"
        assert all("pretty" in text["wrap"] for text in texts), texts
        alone = [text["text"] for text in texts if len(text["last"]) < 2]
        assert alone == []
        # a field keeps its lines as they were typed, and a line that must not break does not
        typed = page.evaluate("""(() => {
            const field = document.body.appendChild(document.createElement('textarea'));
            const wrap = getComputedStyle(field).textWrapStyle;
            field.remove();
            return wrap;
        })()""")
        assert typed in ("auto", None)
        tab = "getComputedStyle(document.querySelector('.topbar .tab')).whiteSpace"
        assert page.evaluate(tab) == "nowrap"


def test_the_community_themes_are_asked_for_once_opened_and_one_installs(
    app_url,  # noqa: F811
    isolated_home,
    github,  # noqa: F811
):
    """Nothing is asked of GitHub until "Community themes" is opened; then each theme shows with
    its picture, its author and its panels, and Install adds it to yours, marked in the gallery."""
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home/themes", allow=PICTURE) as page:
        toggle = page.get_by_role("button", name=re.compile("^Community themes"))
        expect(toggle).to_have_attribute("aria-expanded", "false")
        assert GitHub.asked == []
        toggle.click()
        card = page.locator(".community-card[data-community='aurora']")
        expect(card).to_contain_text("Aurora")
        expect(card).to_contain_text("by Someone")
        expect(card).to_contain_text("480 × 320 · 1920 × 480")
        expect(card).to_contain_text("Northern lights.")
        page.wait_for_function(
            'document.querySelector(".community-card img")?.naturalWidth === 48'
        )  # the picture, through Libre Panel's server
        card.get_by_role("button", name="Install “Aurora”").click()
        mine = page.locator(".theme-card[data-theme='aurora']")
        expect(mine).to_have_class(re.compile(r"\bselected\b"))
        assert (isolated_home / "themes" / "aurora" / "theme.json").is_file()


def test_an_older_copy_of_a_community_theme_is_updated_after_asking(
    app_url,  # noqa: F811
    isolated_home,
    github,  # noqa: F811
):
    """A community theme installed among yours in an older version than the one listed shows
    Update instead of Install; Update asks first, as what was changed in the copy is lost, and
    then puts the listed version in the copy's folder, which the card then shows on the panel."""
    from community_github import png, theme_json

    choose_theme(isolated_home, "lumen")
    copy = isolated_home / "themes" / "aurora"
    (copy / "assets").mkdir(parents=True)
    (copy / "theme.json").write_text(
        theme_json(name="Aurora", background={"color": "#000000", "image": "assets/old.png"}),
        encoding="utf-8",
    )
    (copy / "assets" / "old.png").write_bytes(png())
    # (installed from the list as it was then: another SHA-256 than the one listed now)
    record = {"aurora": {"sha256": "0" * 64}}
    (isolated_home / "themes" / ".community.json").write_text(json.dumps(record), "utf-8")
    with browser_page(app_url, "home/themes", allow=PICTURE) as page:
        page.get_by_role("button", name=re.compile("^Community themes")).click()
        card = page.locator(".community-card[data-community='aurora']")
        update = card.get_by_role("button", name="Update “Aurora”")
        expect(update).to_have_text("Update…")
        expect(card.get_by_role("button", name="Install “Aurora”")).to_have_count(0)
        update.click()
        dialog = page.locator(".dialog")
        expect(dialog).to_contain_text("Update “Aurora”?")
        expect(dialog).to_contain_text(
            "Your copy of “Aurora” is replaced by the version in the community. Changes you "
            "made to your copy are lost."
        )
        dialog.get_by_role("button", name="Cancel").click()
        assert (copy / "assets" / "old.png").is_file()
        assert not any("/aurora.zip" in asked for asked in GitHub.asked)
        update.click()
        page.locator(".dialog").get_by_role("button", name="Replace").click()
        expect(card.get_by_role("button", name="Show on the panel")).to_be_visible()
        expect(page.locator(".toast", has_text="“Aurora” is updated")).to_have_count(1)
        assert (copy / "assets" / "back.png").is_file()
        assert not (copy / "assets" / "old.png").exists()
        assert not (isolated_home / "themes" / "aurora-2").exists()


def test_the_community_themes_follow_the_chosen_panel_and_one_of_yours_is_shared(
    app_url,  # noqa: F811
    isolated_home,
    github,  # noqa: F811
    tmp_path,
):
    """What fits the panel comes first, marked; one made for another shows how it looks on the
    panel, adapted, and asks before it installs it adapted; an installed one goes on the panel
    with one click; and one of yours is shared through GitHub's form, filled in, with the theme
    saved for it."""
    import hashlib
    from urllib.parse import parse_qs, urlsplit

    from community_github import an_entry, png, theme_json, zipped

    other = zipped({"wide/theme.json": theme_json(name="Wide", display={"model": "custom",
                    "width": 800, "height": 480}), "wide/assets/back.png": png()})  # fmt: skip
    index = json.loads(github["/main/community/themes/index.json"])
    index["themes"].append(an_entry(name="Wide", zip_path="wide/wide.zip", sizes=["800x480"],
                                    preview="wide/preview.png",
                                    sha256=hashlib.sha256(other).hexdigest()))  # fmt: skip
    github["/main/community/themes/index.json"] = json.dumps(index).encode()
    github["/main/community/themes/wide/wide.zip"] = other
    github["/main/community/themes/wide/preview.png"] = png()
    choose_theme(isolated_home, "lumen")
    routes = {"**/api/app": a_panel_app()}  # a 9.2" bar: 1920 × 480
    with browser_page(app_url, "home/themes", routes=routes, allow=PICTURE) as page:
        page.get_by_role("button", name=re.compile("^Community themes")).click()
        aurora = page.locator(".community-card[data-community='aurora']")
        wide = page.locator(".community-card[data-community='wide']")
        expect(aurora).to_contain_text("Fits Turing 9.2″")
        expect(wide).to_have_count(0)  # made for 800 × 480: under All sizes
        page.locator(".community-scope").get_by_role("radio", name="All sizes").click()
        expect(wide).not_to_contain_text("Fits")
        expect(aurora.locator(".community-card-look")).to_have_count(0)  # (it fits)
        wide.get_by_role("button", name="How it looks on Turing 9.2″").click()
        dialog = page.locator(".dialog")
        expect(dialog).to_contain_text("Wide on Turing 9.2″")
        page.wait_for_function(
            'document.querySelector(".dialog .community-look")?.naturalWidth === 1920'
        )  # (drawn adapted to the panel's 1920 × 480)
        dialog.get_by_role("button", name="Close").click()
        assert not (isolated_home / "themes" / "wide").exists()
        wide.get_by_role("button", name="Install “Wide”").click()
        expect(dialog).to_contain_text("Made for another panel")
        expect(dialog).to_contain_text(
            "“Wide” is made for 800 × 480; Libre Panel adapts it to Turing 9.2″ (1920 × 480)"
        )
        dialog.get_by_role("button", name="Cancel").click()
        assert not (isolated_home / "themes" / "wide").exists()
        wide.get_by_role("button", name="Install “Wide”").click()
        page.locator(".dialog").get_by_role("button", name="Adapt and install").click()
        waits_for(page, lambda: (isolated_home / "themes" / "wide" / "theme.json").is_file())
        adapted = json.loads((isolated_home / "themes" / "wide" / "theme.json").read_text())
        assert (adapted["display"]["width"], adapted["display"]["height"]) == (1920, 480)
        aurora.get_by_role("button", name="Install “Aurora”").click()
        aurora.get_by_role("button", name="Show on the panel").click()
        waits_for(page, lambda: settings_config().theme == "aurora")
        # one of yours, shared: its name, who made it and what it shows, then the file and the form
        mine = page.locator(".theme-card[data-theme='aurora']")
        # The dialog gives its first field the focus on its first frame. A click into another one
        # before that frame keeps the focus there: what is typed goes where it was clicked (that
        # frame came late on a busy machine, and the maker was typed into the name: CI, twice).
        # Held back here, deterministically.
        page.evaluate("""() => { const frame = window.requestAnimationFrame;
            window.requestAnimationFrame = (done) => frame(() => setTimeout(done, 400));
            setTimeout(() => { window.requestAnimationFrame = frame; }, 1000); }""")
        mine.get_by_role("button", name="Share “Aurora” with everyone…").click()
        dialog = page.locator(".dialog")
        dialog.get_by_label("Made by").click()
        page.wait_for_timeout(700)  # (the dialog's first frame has come)
        page.keyboard.type("Northern")
        save = dialog.get_by_role("button", name="Save the theme")
        expect(save).to_be_disabled()  # what it shows, and that it may be shared, first
        dialog.get_by_label("What it shows").fill("Lights over the time.")
        dialog.get_by_role("checkbox").check()
        # (each field holds what was written in it)
        expect(dialog.get_by_label("Name")).to_have_value("Aurora")
        expect(dialog.get_by_label("Made by")).to_have_value("Northern")
        expect(dialog.get_by_label("What it shows")).to_have_value("Lights over the time.")
        with page.expect_download() as saved:
            save.click()
        assert saved.value.suggested_filename == "aurora.zip"
        expect(dialog).to_contain_text("aurora.zip is saved in your downloads.")
        form = urlsplit(dialog.locator("[data-share-form]").get_attribute("href"))
        fields = {key: values[0] for key, values in parse_qs(form.query).items()}
        assert form.netloc == "github.com" and fields["template"] == "share_theme.yml", fields
        assert (fields.get("title"), fields.get("name"), fields.get("author"),
                fields.get("description")) == (
            "Theme: Aurora", "Aurora", "Northern", "Lights over the time.")  # fmt: skip
        dialog.get_by_role("button", name="Close").click()
        mine.get_by_role("button", name="Share “Aurora” with everyone…").click()
        expect(page.locator(".dialog").get_by_label("Made by")).to_have_value("Northern")  # kept


def test_offline_the_community_themes_say_so_quietly(app_url, isolated_home):  # noqa: F811
    choose_theme(isolated_home, "lumen")
    with browser_page(app_url, "home/themes", allow=PICTURE) as page:
        page.get_by_role("button", name=re.compile("^Community themes")).click()
        note = page.locator(".community-themes .community-note")
        expect(note).to_have_text("The community themes cannot be reached right now.")
        expect(page.locator(".toast.error")).to_have_count(0)
