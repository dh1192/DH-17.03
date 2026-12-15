"""The website's live panel in a real browser (docs/WEBSITE.md): the site as it is published,
Libre Panel's renderer as WebAssembly drawing the app's themes in it, and the clip in its
place where a browser cannot run it. Skipped without Playwright or Chromium."""

import contextlib
import datetime
import functools
import http.server
import io
import re
import threading
from pathlib import Path

import pytest

playwright = pytest.importorskip("playwright.sync_api")

import numpy as np  # noqa: E402
from PIL import Image  # noqa: E402
from playwright.sync_api import expect  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
NO_PANEL = "delete window.DecompressionStream;"  # (a browser that cannot unpack the program)


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):  # (the test's output is the test's)
        pass


@pytest.fixture(scope="module")
def site(tmp_path_factory):
    """The website put together as the workflow does, served from this machine."""
    with pytest.MonkeyPatch.context() as patch:
        patch.syspath_prepend(str(ROOT / "tools"))
        import check_pages
    folder = tmp_path_factory.mktemp("site") / "site"
    try:
        check_pages.build(ROOT, folder)
    except FileNotFoundError as missing:  # (docs/media is made for a release)
        pytest.skip(str(missing))
    assert check_pages.check_site(folder) == []
    handler = functools.partial(Quiet, directory=str(folder))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_address[1]}/"
    server.shutdown()


@contextlib.contextmanager
def opened(url, before="", window=(1440, 900), **context):
    with playwright.sync_playwright() as p:
        try:
            browser = p.chromium.launch()
        except Exception as exc:  # browser not installed
            pytest.skip(f"chromium not available: {exc}")
        page = browser.new_context(
            viewport={"width": window[0], "height": window[1]}, **context
        ).new_page()
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        # the one thing the page asks of another site: the latest release's files, for its
        # download buttons. Not from a test.
        page.route("https://api.github.com/**", lambda route: route.fulfill(status=404, body="{}"))
        if before:
            page.add_init_script(before)
        page.goto(url)
        yield page
        assert errors == []
        browser.close()


def test_the_page_runs_the_apps_renderer_and_its_controls_steer_it(site):
    with opened(site) as page:
        stage = page.locator("#live")
        expect(stage).to_have_class(re.compile(r"\bis-live\b"), timeout=60_000)
        expect(stage.locator(".live-text")).to_have_text('Lumen v2 · 9.2" bar · 1920 × 480')
        # frames are drawn, and the page says how long each took
        expect(stage.locator(".live-stat")).to_have_text(
            re.compile(r"^[\d.]+ ms a frame · \d+ fps$"), timeout=20_000
        )
        picture = Image.open(io.BytesIO(stage.locator(".screen").screenshot())).convert("L")
        low, high = picture.getextrema()
        assert high - low > 100  # a picture, not a blank screen
        # the knob follows the demo until the visitor takes it
        expect(stage.locator("output")).to_have_text(re.compile(r"^Demo \d+ %$"), timeout=10_000)

        # another theme, with the transition the console names
        stage.get_by_role("radio", name="Arena v2", exact=True).click()
        expect(stage.locator(".live-text")).to_have_text('Arena v2 · 9.2" bar · 1920 × 480')
        expect(stage.get_by_role("radio", name="Arena v2", exact=True)).to_be_checked()
        # another panel: the theme laid out for it, the frame in its shape
        stage.get_by_role("radio", name='2.1" round', exact=True).click()
        expect(stage.locator(".live-text")).to_have_text('Arena v2 · 2.1" round · 480 × 480')
        expect(stage.locator(".device")).to_have_attribute("data-shape", "round")
        stage.get_by_role("radio", name="Bar on end", exact=True).click()
        expect(stage.locator(".live-text")).to_have_text("Arena v2 · Bar on end · 480 × 1920")
        # a theme the new panel does not offer gives way to one it does
        stage.get_by_role("radio", name='0.96"', exact=True).click()
        stage.get_by_role("radio", name="Pico", exact=True).click()
        stage.get_by_role("radio", name='9.2" bar', exact=True).click()
        expect(stage.locator(".live-text")).to_have_text('Lumen v2 · 9.2" bar · 1920 × 480')

        # the load is the visitor's, and the demo's again
        knob = stage.locator("#live-load")
        knob.fill("100")
        expect(stage.locator("output")).to_have_text("100 %")
        stage.locator('[data-act="demo"]').click()
        expect(stage.locator("output")).to_have_text(re.compile(r"^Demo"))

        # paused, nothing is drawn; out of sight it comes along, docked
        stage.locator('[data-act="pause"]').click()
        expect(stage).to_have_class(re.compile(r"\bis-paused\b"))
        expect(stage.locator(".live-stat")).to_have_text("")
        stage.locator('[data-act="pause"]').click()
        page.locator("#themes").scroll_into_view_if_needed()
        dock = page.locator("#dock")
        expect(dock).to_have_class(re.compile(r"\bis-up\b"))
        expect(dock.locator("canvas")).to_have_count(1)
        page.locator('.theme-live[data-theme="nimbus"]').click()
        expect(dock.locator("b")).to_have_text("Nimbus")
        dock.locator(".dock-close").click()
        expect(dock).not_to_have_class(re.compile(r"\bis-up\b"))


def test_the_german_page_draws_the_panel_in_german(site):
    with opened(site + "de/") as page:
        stage = page.locator("#live")
        expect(stage).to_have_class(re.compile(r"\bis-live\b"), timeout=60_000)
        expect(stage.locator(".live-text")).to_have_text('Lumen v2 · 9,2"-Leiste · 1920 × 480')
        expect(stage.get_by_role("radio", name="Hoher Kontrast", exact=True)).to_be_visible()


# What the worker tells the page, kept for a test to read (not the frames' numbers).
HEARD = """
(() => {
  const Real = window.Worker;
  window.heard = [];
  window.Worker = function (...given) {
    const worker = new Real(...given);
    worker.addEventListener("message", (event) => {
      if (!["stats", "level", "frame"].includes(event.data.type)) window.heard.push(event.data);
    });
    return worker;
  };
})();
"""

# Whether the worker has told the page so many times that it shows a theme (a version of it):
# a theme is on the panel then, which the page's words do not wait for (they name what was
# picked at once).
SHOWN = """([theme, times]) => window.heard.filter(
  (said) => said.type === "shown" && said.shown.theme.startsWith(theme)
).length >= times"""

# The program on the page's own thread, for a test that asks it itself: the worker's script
# read as the page's (its parts are then the page's), the program on the site's data with
# what the data leaves to be fetched later already there. `started(options)` starts one,
# `started(options, keep)` one with only the files whose path `keep` keeps.
PROGRAM = """
async (base) => {
  const [program, pack] = await Promise.all([
    fetched(base + "panel.wasm.gz"), fetched(base + "panel.pack.gz"),
  ]);
  const files = unpack(pack);
  const later = JSON.parse(new TextDecoder().decode(files.get("/later.json")));
  const brought = [];
  for (const kind of Object.values(later)) {
    for (const path of Object.keys(kind.files)) brought.push([path, await fetched(base + path)]);
  }
  window.started = async (options, keep = () => true) => {
    const kept = new Map([...files].filter(([path]) => keep(path)));
    const panel = await makePanel(program, kept, options);
    for (const [path, data] of brought) panel.add("/" + path, data);
    return panel;
  };
}
"""


def with_the_program(page, site):
    page.add_script_tag(url=site + "live/panel.js")
    page.evaluate(PROGRAM, site + "live/")


def picture_of(canvas):
    return Image.open(io.BytesIO(canvas.screenshot())).convert("RGB")


def where_it_is_noon():
    """A time zone in which it is noon now. The globe is seen from above the visitor's part
    of the earth and lit as the earth is now: at the visitor's night its sea is dark (by the
    rule below it is sea between about 3 and 19 o'clock there). The test's visitor lives
    where the sun is high, at whatever hour the test runs."""
    east = 12 - datetime.datetime.now(datetime.UTC).hour  # hours east of Greenwich
    return "UTC" if east == 0 else f"Etc/GMT{-east:+d}"  # (Etc/GMT-3 is three hours east)


def test_the_earths_maps_come_when_a_theme_with_the_globe_is_first_shown(site):
    """Terra's globe reads four maps, 1.2 MB: half as much again as all the rest of the data,
    for one theme. The page loads them for no one who does not look at it: the worker fetches
    them when the theme is first picked (the page says so, the panel goes on meanwhile), once.
    Then the globe is drawn, by libjpeg-turbo's decoder in the program, and the time in four
    other places, whose time zones are in the data; the program misses nothing."""
    with opened(site, before=HEARD, timezone_id=where_it_is_noon()) as page:
        asked = []
        page.on("request", lambda request: asked.append(request.url))
        stage = page.locator("#live")
        expect(stage).to_have_class(re.compile(r"\bis-live\b"), timeout=60_000)
        expect(stage.locator(".live-stat")).to_have_text(re.compile(r"fps$"), timeout=20_000)
        assert not [url for url in asked if "/assets/" in url]

        def earth():
            return sorted(url.rsplit("/", 1)[1] for url in asked if "/live/assets/earth/" in url)

        stage.get_by_role("radio", name="Terra", exact=True).click()
        page.wait_for_function(SHOWN, arg=["terra", 1], timeout=30_000)
        expect(stage.locator(".live-text")).to_have_text('Terra · 9.2" bar · 1920 × 480')
        for _ in range(50):  # (what the browser asked for is told here on its own way)
            if len(earth()) >= 4:
                break
            page.wait_for_timeout(100)
        maps = earth()
        assert maps == ["clouds.jpg", "day.jpg", "night.jpg", "water.png"]
        told = [said for said in page.evaluate("window.heard") if said["type"] == "fetching"]
        assert [said["bytes"] for said in told] == [
            sum((ROOT / "data" / "assets" / "earth" / name).stat().st_size for name in maps)
        ]

        page.wait_for_timeout(4000)  # (its parts have risen, and the worker has looked)
        shown = np.asarray(picture_of(stage.locator(".screen canvas").first)).astype(int)
        high, wide = shown.shape[:2]
        # the globe at the left: the sea's blue, where there was the screen's dark before
        globe = shown[int(high * 0.12) : int(high * 0.92), int(wide * 0.02) : int(wide * 0.24)]
        sea = (globe[..., 2] > globe[..., 0] + 30) & (globe[..., 2] > 70)
        assert sea.sum() > globe.shape[0] * globe.shape[1] * 0.05
        # the four clocks in the middle: their hands and the places' names
        clocks = shown[int(high * 0.25) : int(high * 0.70), int(wide * 0.40) : int(wide * 0.72)]
        assert (clocks.min(axis=-1) > 170).sum() > 100
        # (the worker tells what a theme could not draw once it has drawn a while: of this
        # one, nothing)
        warned = [said for said in page.evaluate("window.heard") if said["type"] == "warned"]
        assert not [said for said in warned if said["theme"].startswith("terra")]

        # away and back: the maps are here
        stage.get_by_role("radio", name="Nimbus", exact=True).click()
        page.wait_for_function(SHOWN, arg=["nimbus", 1], timeout=30_000)
        stage.get_by_role("radio", name="Terra", exact=True).click()
        page.wait_for_function(SHOWN, arg=["terra", 2], timeout=30_000)
        expect(stage.locator(".live-text")).to_have_text('Terra · 9.2" bar · 1920 × 480')
        page.wait_for_timeout(500)
        assert earth() == maps  # (not asked for again)
        told = [said for said in page.evaluate("window.heard") if said["type"] == "fetching"]
        assert len(told) == 1


def test_every_theme_on_every_panel_is_drawn_with_nothing_missing(site):
    """What the app has and the page does not would show as a part of a theme left out, the
    way the earth was and the turning fans were: the renderer warns of each. Asked after every
    theme the page offers on every panel it offers, it warns of nothing."""
    with opened(site) as page:
        with_the_program(page, site)
        warned = page.evaluate(
            """async () => {
              const panel = await started({ language: "en", offset: 0 });
              const offer = JSON.parse(document.getElementById("live-offer").textContent);
              const warned = {};
              let now = 100;
              for (const on of offer.panels) {
                for (const theme of [...on.themes, ...(on.more || [])]) {
                  const what = { theme, model: on.model, orientation: on.orientation };
                  panel.show({ ...what, transition: "" }, now);
                  for (const step of [0, 0.04, 1, 2.5]) {
                    panel.frame(now + step, Date.UTC(2026, 10, 29, 14, 0, step));
                  }
                  if (panel.warnings().length) warned[on.id + ": " + theme] = panel.warnings();
                  now += 10;
                }
              }
              return warned;
            }"""
        )
        assert warned == {}


def test_the_fans_turn_on_the_page(site):
    """The data brings the turning fan's pictures (at half their side: docs/WEBSITE.md). In
    Lumen v2 on the bar the middle of the first fan's ring is its rotor, which turns from one
    moment to the next; without those pictures the renderer leaves the fan out and the place
    is the plain background."""
    with opened(site) as page:
        with_the_program(page, site)
        seen = page.evaluate(
            """async () => {
              const out = {};
              for (const fans of [true, false]) {
                const keep = (path) => fans || !path.includes("/light3d/fan/");
                const panel = await started({ language: "en", offset: 0 }, keep);
                const what = { theme: "lumen-v2", model: "turing-9.2-usb" };
                panel.show({ ...what, orientation: "landscape", transition: "" }, 100);
                const middles = [];
                for (const step of [0, 0.04, 1, 1.04]) {
                  const frame = panel.frame(100 + step, Date.UTC(2026, 10, 29, 14, 0, step));
                  // (the fan is at 803, 409, 39 px square: the 15 px in its middle, as grey)
                  const middle = [];
                  for (let y = 421; y < 436; y++) {
                    for (let x = 815; x < 830; x++) {
                      const at = (y * frame.width + x) * 4;
                      middle.push(frame.pixels[at] + frame.pixels[at + 1] + frame.pixels[at + 2]);
                    }
                  }
                  middles.push(middle);
                }
                out[fans ? "with" : "without"] = { middles, warned: panel.warnings() };
              }
              return out;
            }"""
        )
    with_fans, without = seen["with"], seen["without"]
    assert with_fans["warned"] == []
    for middle in with_fans["middles"]:
        assert max(middle) - min(middle) > 100 * 3  # (blades in light and shade)
    assert with_fans["middles"][2] != with_fans["middles"][3]  # it turns
    assert any("light3d/fan/rotor_shape_00.png" in said for said in without["warned"])
    for middle in without["middles"]:
        assert max(middle) - min(middle) <= 3 * 3


def test_the_panel_keeps_the_visitors_time_zone(site):
    """The clock on the panel is the visitor's. What a theme works out of the moment itself
    goes by it too: the program is given a time zone that keeps the offset the visitor's clock
    has, where a computer has its own. So the time in other places is the same at the same
    moment wherever the visitor is (14:00 in London, 15:00 in Berlin, 9:00 in New York), and
    an hour later an hour on; the globe is seen from above the visitor's part of the earth."""
    with opened(site) as page:
        with_the_program(page, site)
        seen = page.evaluate(
            """async (cases) => {
              // (a part of a frame as a number: FNV-1a over its pixels)
              const part = (frame, [left, top, right, bottom]) => {
                let hash = 2166136261;
                for (let y = top; y < bottom; y++) {
                  for (let x = left * 4; x < right * 4; x++) {
                    hash = Math.imul(hash ^ frame.pixels[y * frame.width * 4 + x], 16777619);
                  }
                }
                return hash >>> 0;
              };
              const out = [];
              for (const [offset, hour] of cases) {
                const panel = await started({ language: "en", offset });
                const what = { theme: "terra", model: "turing-9.2-usb", orientation: "landscape" };
                panel.show({ ...what, transition: "" }, 10);
                let frame;
                for (const step of [0, 0.04, 3, 3.04]) {
                  frame = panel.frame(10 + step, Date.UTC(2026, 10, 29, hour, 0, 0));
                }
                out.push({
                  size: [frame.width, frame.height],
                  places: part(frame, [770, 40, 1390, 460]),
                  globe: part(frame, [40, 40, 420, 460]),
                  warned: panel.warnings(),
                });
              }
              return out;
            }""",
            [[0, 14], [3600, 15], [-18000, 9], [0, 15]],
        )
        london, berlin, new_york, later = seen
        assert all(each["size"] == [1920, 480] and not each["warned"] for each in seen)
        assert london["places"] == berlin["places"] == new_york["places"]
        assert later["places"] != london["places"]
        assert len({london["globe"], berlin["globe"], new_york["globe"]}) == 3
        # the file itself: TZif, one kind of time, its offset in seconds east of UTC
        zone = page.evaluate("Array.from(fixedZone(-12600))")
        assert bytes(zone[:4]) == b"TZif" and len(zone) == 54
        assert int.from_bytes(bytes(zone[36:40]), "big") == 1
        assert int.from_bytes(bytes(zone[44:48]), "big", signed=True) == -12600


def test_a_switch_plays_its_transition_from_its_beginning(site):
    """A theme's first frame takes many times a later one (up to half a second), and after a
    frame the worker rests for twice its time. With a clock that went on meanwhile the
    transition into a theme was a third over before its second frame, and a short one all
    over. The program's clock stands still for that frame: by it the theme's second frame
    follows its first on the beat (a 25th of a second), however long the first took. The
    worker tells both moments, so this does not hang on how fast a computer takes pictures of
    the page (it did: the first picture after a switch had to be near the old one, and on a
    slower computer the first one taken was not)."""
    with opened(site, before=HEARD) as page:
        stage = page.locator("#live")
        expect(stage).to_have_class(re.compile(r"\bis-live\b"), timeout=60_000)
        stage.locator("select").select_option("morph")
        page.wait_for_timeout(4000)  # (the first theme's parts have risen)
        canvas = stage.locator(".screen canvas").first

        def far(one, other):
            return float(np.abs(one - other).mean())

        def told(theme):
            said = [each for each in page.evaluate("window.heard") if each["type"] == "opened"]
            return [each for each in said if each["theme"].startswith(theme)]

        # away and back to the theme whose first frame takes longest (a third of a second
        # and more: its lights), with no picture taken meanwhile
        stage.get_by_role("radio", name="Arena v2", exact=True).click()
        page.wait_for_function(SHOWN, arg=["arena-v2", 1], timeout=30_000)
        page.wait_for_timeout(3000)
        before = len(told("lumen-v2"))
        stage.get_by_role("radio", name="Lumen v2", exact=True).click()
        for _ in range(200):  # (its second frame is drawn, and the worker has said so)
            if len(told("lumen-v2")) > before:
                break
            page.wait_for_timeout(50)
        opening = told("lumen-v2")[-1]
        assert len(told("lumen-v2")) == before + 1 and opening["ms"] > 0, opening
        beat = opening["second"] - opening["first"]
        # a clock that went on had the first frame's own time in it, and the beat: more than
        # the half of that time which is the bound (or 0.15 s, for a timer that comes late)
        assert 0 < beat < max(0.15, opening["ms"] / 2000), opening

        # and the transition is played: between two themes there are pictures that are neither
        page.wait_for_timeout(3000)
        old = np.asarray(picture_of(canvas)).astype(int)
        stage.get_by_role("radio", name="Arena v2", exact=True).click()
        between = []
        for _ in range(60):
            between.append(np.asarray(picture_of(canvas)).astype(int))
            if len(between) > 12 and far(between[-1], between[-4]) < 0.5:
                break  # (the new theme stands)
        new = between[-1]
        whole = far(old, new)
        assert whole > 10  # another theme
        assert [each for each in between if min(far(each, old), far(each, new)) / whole > 0.08]


def test_the_finder_finds_a_panel_by_its_name_size_shape_port_and_usb_id(site):
    with opened(site + "de/") as page:
        finder = page.locator("#finder")
        expect(finder.locator(".finder-list li").first).to_be_visible(timeout=20_000)
        expect(page.locator("#makers")).not_to_have_attribute("open", "")  # (its lists fold away)
        # (as the page has it, not as its capitals show it)
        counted = finder.locator(".finder-count").text_content()
        every = int(re.match(r"(\d+) Modelle", counted)[1])
        names = finder.locator(".finder-list li b")

        def found(asked: str) -> list[str]:
            finder.locator("input").fill(asked)
            expect(finder.locator(".finder-count")).to_have_text(
                re.compile(rf"^\d+ von {every} Modellen$")
            )
            return names.all_text_contents()

        # the catalog's names are English: a round panel is found by the page's word for it
        round_ones = found("rund")
        assert round_ones and all("rund" in name for name in round_ones)
        assert found("9,2") == ['Turing 9.2"', 'Lian Li Universal Screen 9.2"']
        assert found("1cbe:0092") == ['Turing 9.2"']
        assert 'Turing 3.5"' in found("com-port")
        assert found("gibt es nicht") == []
        expect(finder.locator(".finder-none")).to_be_visible()
        # the verified ones alone
        finder.locator("input").fill("")
        finder.get_by_role("radio", name="Verifiziert", exact=True).click()
        expect(finder.locator(".finder-list .state.wait")).to_have_count(0)
        assert 0 < names.count() < every


def test_on_a_narrow_window_the_sections_are_a_row_under_the_bar(site):
    with opened(site + "de/", window=(390, 760)) as page:
        row = page.locator("nav.tabs")
        expect(row).to_be_visible()
        # it is wider than the window, to be swept, and does not widen the page
        assert row.evaluate("row => row.scrollWidth > row.clientWidth")
        assert page.evaluate("document.documentElement.scrollWidth") == 390
        # further down, the section being read is marked and has come into sight
        page.evaluate("document.getElementById('faq').scrollIntoView()")
        current = row.locator('[aria-current="true"]')
        expect(current).to_have_text("FAQ")
        expect(current).to_be_in_viewport(ratio=1)
        # and a tab of the row leads to its section
        row.get_by_role("link", name="Themes").click()
        expect(current).to_have_text("Themes")
        expect(page.locator("#themes h2")).to_be_in_viewport()


# The hero's parts in the order they are seen (from the top) and in the page's own.
ORDER = """() => {
    const parts = {title: '.hero h1', panel: '#live', lead: '.hero .lead',
                   downloads: '.hero .actions', numbers: '.hero .numbers'};
    const found = Object.entries(parts).map(([name, part]) => [name, document.querySelector(part)]);
    const top = (one) => one[1].getBoundingClientRect().top;
    const seen = [...found].sort((a, b) => top(a) - top(b));
    const after = (a, b) => a[1].compareDocumentPosition(b[1]) & Node.DOCUMENT_POSITION_FOLLOWING;
    const page = [...found].sort((a, b) => (after(a, b) ? -1 : 1));
    return seen.map((one) => one[0]).join(' ') + ' | ' + page.map((one) => one[0]).join(' ');
}"""


def test_on_a_phone_the_panel_stands_under_the_headline_and_the_page_follows(site):
    with opened(site, window=(390, 760)) as page:
        # nobody installs from a phone: the panel first, then what it is and the downloads; and
        # the page's own order is the one seen, for focus and a screen reader
        phone = "title panel lead downloads numbers"
        page.wait_for_function(f"({ORDER})() === '{phone} | {phone}'")
        stage = page.locator("#live")
        expect(stage.locator(".device")).to_be_in_viewport(ratio=1)
        expect(stage).to_have_class(re.compile(r"\bis-live\b"), timeout=60_000)
        # a bar would be a strip here: the panel started as the 5", which fills the width
        expect(stage.locator(".live-text")).to_have_text('Lumen v2 · 5" · 800 × 480')
        expect(stage.get_by_role("radio", name='5"', exact=True)).to_be_checked()
        # on a wide window the downloads lead again, and the panel went on drawing
        page.set_viewport_size({"width": 1280, "height": 800})
        wide = "title lead downloads panel numbers"
        page.wait_for_function(f"({ORDER})() === '{wide} | {wide}'")
        expect(stage).to_have_class(re.compile(r"\bis-live\b"))
        expect(stage.locator(".live-stat")).to_have_text(re.compile(r"\d+ fps$"), timeout=20_000)


def test_focus_shows_what_has_not_risen_into_view_yet(site):
    with opened(site) as page:
        # what is further down rises into place when it comes into view; focus that gets there
        # first (by keys, without the page having scrolled that far) must not land on nothing
        risen = page.evaluate(
            """() => {
                const waiting = '.reveals .reveal:not(.in) :is(a[href], button, summary)';
                const control = [...document.querySelectorAll(waiting)]
                    .filter((one) => one.getClientRects().length).pop();
                const part = control.closest('.reveal');
                control.focus({ preventScroll: true });
                return document.activeElement === control && part.classList.contains('in');
            }"""
        )
        assert risen


def test_where_the_panel_cannot_run_the_page_shows_its_clip_and_says_so(site):
    with opened(site, before=NO_PANEL) as page:
        expect(page.locator("html")).to_have_class(re.compile(r"\bno-live\b"))
        expect(page.locator("#live > .media video")).to_be_visible()
        expect(page.locator("#live .console")).to_be_hidden()
        # the page claims a live panel only where there is one
        expect(page.locator(".news.live-only")).to_be_hidden()
        expect(page.locator(".news.recorded-only")).to_be_visible()
        expect(page.locator("#how")).to_be_hidden()
        expect(page.locator(".theme-live").first).to_be_hidden()


def test_on_a_phone_the_waiting_panel_shows_the_picture_of_the_one_it_starts_as(site):
    with opened(site, window=(390, 760), reduced_motion="reduce") as page:
        stage = page.locator("#live")
        expect(stage.locator(".live-text")).to_contain_text("waits for you")
        still = stage.locator(".still")
        expect(still).to_be_visible()
        # the 5"'s own picture, whole, in a frame of the 5"'s shape, and the 5" is the choice
        page.wait_for_function("document.querySelector('#live .still').naturalWidth > 0")
        shown = still.evaluate(
            "still => [still.currentSrc, still.naturalWidth, still.naturalHeight]"
        )
        assert shown[0].endswith("/images/lumen-v2-five.png") and shown[1:] == [800, 480]
        frame, picture = stage.locator(".screen").bounding_box(), still.bounding_box()
        assert abs(frame["width"] / frame["height"] - 800 / 480) < 0.01
        assert all(abs(frame[side] - picture[side]) < 1 for side in ("x", "y", "width", "height"))
        expect(stage.get_by_role("radio", name='5"', exact=True)).to_be_checked()
        expect(stage).not_to_have_class(re.compile(r"\bis-live\b"))  # nothing was loaded
        # on a wide window it is the bar's again, as long as nothing has started
        page.set_viewport_size({"width": 1280, "height": 800})
        expect(stage.get_by_role("radio", name='9.2" bar', exact=True)).to_be_checked()
        page.wait_for_function(
            "document.querySelector('#live .still').currentSrc.endsWith('/media/light.png')"
        )


def test_asked_for_less_motion_the_panel_waits_for_the_visitor(site):
    with opened(site, reduced_motion="reduce") as page:
        stage = page.locator("#live")
        expect(stage.locator(".live-text")).to_contain_text("waits for you")
        page.wait_for_timeout(1500)
        expect(stage).not_to_have_class(re.compile(r"\bis-live\b"))  # nothing was loaded
        stage.locator('[data-act="pause"]').click()
        expect(stage).to_have_class(re.compile(r"\bis-live\b"), timeout=60_000)
