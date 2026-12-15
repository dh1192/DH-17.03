// Libre Panel's website. The panel on top is Libre Panel itself: its renderer, as WebAssembly
// (live/panel.js, docs/WEBSITE.md), draws the app's themes with the demo's readings in a worker,
// only while it is in view. Here: that panel's controls, the clips that play while they are in
// view (and not at all for those who ask for less motion), what the page shows one at a time,
// the panel finder, and the download buttons pointed at the files of the latest release.
// Without this script the page works as it is: a clip in place of the panel, everything open.
"use strict";

(() => {
  const root = document.documentElement;
  const still = window.matchMedia("(prefers-reduced-motion: reduce)");
  const all = (selector, within) => Array.from((within || document).querySelectorAll(selector));
  const read = (id) => {
    const element = document.getElementById(id);
    try {
      return element ? JSON.parse(element.textContent) : null;
    } catch (error) {
      return null;
    }
  };
  const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => (key in values ? values[key] : whole));
  // What the address names on this page, if anything.
  const aimed = () => {
    try {
      return location.hash.length > 1 ? document.getElementById(decodeURIComponent(location.hash.slice(1))) : null;
    } catch (error) {
      return null;
    }
  };

  // -- clips ------------------------------------------------------------------------------------

  function clip(box) {
    const video = box.querySelector("video");
    const button = box.querySelector(".toggle");
    if (!video) return;
    let wanted = !still.matches; // what the visitor wants: moving unless they asked otherwise
    let seen = false;

    const show = (playing) => {
      if (!button) return;
      button.dataset.playing = String(playing);
      button.setAttribute("aria-label", playing ? button.dataset.pause : button.dataset.play);
    };
    const play = () => {
      const started = video.play();
      if (started && started.catch) started.catch(() => show(false));
    };
    const wake = () => {
      if (!seen && video.dataset.poster) video.poster = video.dataset.poster;
      seen = true;
      if (wanted) play();
    };

    video.addEventListener("play", () => show(true));
    video.addEventListener("pause", () => show(false));
    if (button) {
      button.addEventListener("click", () => {
        wanted = video.paused;
        if (wanted) {
          if (video.preload === "none") video.preload = "auto";
          play();
        } else {
          video.pause();
        }
      });
    }
    if (!wanted) {
      video.removeAttribute("autoplay");
      video.pause();
    }
    show(!video.paused);

    if (!("IntersectionObserver" in window)) {
      wake();
      return;
    }
    new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) wake();
          else if (!video.paused) video.pause();
        }
      },
      { rootMargin: "300px 0px" },
    ).observe(box);
  }

  all(".media").forEach(clip);

  // -- the live panel -----------------------------------------------------------------------------

  (() => {
    const stage = document.getElementById("live");
    const offer = read("live-offer");
    const words = read("live-words");
    if (!stage || !offer || !words) return;

    const device = stage.querySelector(".device");
    const screen = stage.querySelector(".screen");
    const text = stage.querySelector(".live-text");
    const stat = stage.querySelector(".live-stat");
    const pause = stage.querySelector('[data-act="pause"]');
    const slider = stage.querySelector('input[type="range"]');
    const output = stage.querySelector("output");
    const back = stage.querySelector('[data-act="demo"]');
    const select = stage.querySelector("select");
    const picks = { theme: stage.querySelector('[data-picks="theme"]'), panel: stage.querySelector('[data-picks="panel"]') };
    const dock = document.getElementById("dock");
    const dockScreen = dock && dock.querySelector(".screen");
    const dockName = dock && dock.querySelector("b");
    const canvas = screen.querySelector("canvas");
    const glow = stage.querySelector("canvas.glow");

    const able =
      "Worker" in window && "WebAssembly" in window && "DecompressionStream" in window &&
      "IntersectionObserver" in window && Boolean(canvas && canvas.getContext);

    // In place of the panel: the clip of it, as the page has it without this script.
    function recorded() {
      root.classList.add("no-live");
      stage.classList.remove("is-live", "is-loading");
      const from = document.getElementById("live-clip");
      if (from && !stage.querySelector(":scope > .media")) {
        stage.insertBefore(from.content.cloneNode(true), stage.querySelector(".console"));
        clip(stage.querySelector(":scope > .media"));
      }
      if (dock) dock.classList.remove("is-up");
    }
    if (!able) {
      recorded();
      return;
    }

    const panels = new Map(offer.panels.map((panel) => [panel.id, panel]));
    const fits = (panel, theme) => panel.themes.includes(theme) || (panel.more || []).includes(theme);
    const state = {
      panel: offer.panels[0],
      theme: offer.panels[0].themes[0],
      transition: offer.transitions[0].id,
      load: -1, // the demo's own course
      wanted: true, // what the visitor wants: running, until they pause it
      seen: true, // the stage is in view
      past: false, // the stage is above the window
      docked: false,
      undocked: false, // the visitor closed the dock
      called: false, // the visitor asked for the panel from further down
      awake: !document.hidden,
    };
    let worker = null, ready = false, running = null, asked = 0, shown = null, context = null;
    let last = null; // what the panel shows: the theme and panel of the last choice that opened

    // On a phone the panel starts as one that fills the width (the stylesheet gives the frame
    // its shape and its picture there). Until it has started, it follows the window.
    const narrow = window.matchMedia("(max-width: 600px)");
    function preset() {
      if (worker) return;
      const first = (narrow.matches && panels.get(offer.narrow)) || offer.panels[0];
      if (first === state.panel) return;
      state.panel = first;
      state.theme = first.themes[0];
      chips();
    }

    const tell = (message, transfer) => worker && worker.postMessage(message, transfer || []);
    const say = (line) => {
      if (text) text.textContent = line;
    };

    function start() {
      if (worker) return;
      stage.classList.add("is-loading");
      say(words.loading);
      try {
        worker = new Worker(stage.dataset.live + "panel.js");
      } catch (error) {
        recorded();
        return;
      }
      worker.onmessage = (event) => heard(event.data);
      worker.onerror = () => failed();
      const message = {
        type: "init",
        base: new URL(stage.dataset.live, location.href).href,
        language: stage.dataset.language || "en",
        fps: 25,
      };
      const transfer = [];
      if (canvas.transferControlToOffscreen) {
        message.canvas = canvas.transferControlToOffscreen();
        transfer.push(message.canvas);
        if (glow && glow.transferControlToOffscreen) {
          message.glow = glow.transferControlToOffscreen();
          transfer.push(message.glow);
        }
      } else {
        context = canvas.getContext("2d", { alpha: false });
      }
      tell(message, transfer);
      show();
    }

    function failed() {
      if (worker) worker.terminate();
      worker = null;
      canvas.remove();
      recorded();
    }

    function heard(message) {
      if (message.type === "ready") {
        ready = true;
      } else if (message.type === "shown") {
        if (message.id !== asked) return; // (an older choice: the newest is on its way)
        shown = message.shown;
        last = { theme: state.theme, panel: state.panel };
        shape(shown);
        stage.classList.remove("is-loading");
        stage.classList.add("is-live");
        named();
        docking();
      } else if (message.type === "fetching") {
        // (a theme whose pictures come first: the panel goes on with what it shows meanwhile)
        if (message.id !== asked || !words.fetching) return;
        const megabytes = (message.bytes / 1e6).toLocaleString(stage.dataset.language || "en", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
        say(filled(words.fetching, { theme: offer.themes[state.theme], megabytes }));
      } else if (message.type === "warned") {
        // (a part of a theme the panel could not draw here: said where a developer looks)
        console.warn(`live panel, ${message.theme}: ${message.warnings.join("; ")}`);
      } else if (message.type === "level") {
        // (the demo's own course: the knob goes along, until the visitor takes it)
        if (state.load < 0 && slider && message.value >= 0) {
          slider.value = String(Math.round(message.value * 100));
          if (output) output.textContent = `${words.demo} ${slider.value} %`;
        }
      } else if (message.type === "stats") {
        if (stat && running) {
          const ms = message.ms < 10 ? message.ms.toFixed(1) : String(Math.round(message.ms));
          stat.textContent = filled(words.stat, { ms, fps: message.frames });
        }
      } else if (message.type === "frame") {
        if (!context) return;
        if (canvas.width !== message.width || canvas.height !== message.height) {
          canvas.width = message.width;
          canvas.height = message.height;
        }
        context.putImageData(new ImageData(new Uint8ClampedArray(message.pixels), message.width, message.height), 0, 0);
      } else if (message.type === "error") {
        if (ready && shown && last) {
          // (a theme that did not open: the panel goes on with what it shows)
          state.theme = last.theme;
          state.panel = last.panel;
          chips();
          paced(true);
          say(words.failed);
        } else {
          failed();
        }
      }
    }

    // The panel's frame takes the shape of what it shows: a bar, a screen, a circle, a stick.
    function shape(what) {
      const ratio = what.width / what.height;
      const tiny = what.width < 300;
      const high = Math.min(520, Math.max(280, window.innerHeight * 0.62));
      const wide = Math.round(Math.min(1180, high * ratio, tiny ? what.width * 3 : what.width));
      const kind = what.round ? "round" : ratio < 0.6 ? "tall" : ratio < 2.2 ? "square" : "bar";
      for (const box of [device, dock]) {
        if (!box) continue;
        box.style.setProperty("--ar", `${what.width} / ${what.height}`);
        box.dataset.shape = kind;
      }
      device.style.setProperty("--device-w", `${wide + 2 * parseFloat(getComputedStyle(device).paddingLeft)}px`);
      canvas.style.imageRendering = tiny ? "pixelated" : "";
      canvas.setAttribute("aria-label", filled(words.picture, { theme: offer.themes[state.theme], panel: state.panel.label }));
    }

    function named() {
      if (!shown) return;
      const values = { theme: offer.themes[state.theme], panel: state.panel.label, width: shown.width, height: shown.height };
      say(filled(state.wanted ? words.showing : words.paused, values));
      if (dockName) dockName.textContent = values.theme;
    }

    function chips() {
      for (const [kind, box] of Object.entries(picks)) {
        if (!box) continue;
        const items = kind === "theme" ? state.panel.themes.map((id) => [id, offer.themes[id]]) : offer.panels.map((panel) => [panel.id, panel.label]);
        const now = kind === "theme" ? state.theme : state.panel.id;
        const ids = items.map(([id]) => id).join(" ");
        if (box.dataset.ids !== ids) {
          // (other chips: made anew; the same ones stay, and the visitor's place among them)
          box.dataset.ids = ids;
          box.textContent = "";
          for (const [id, label] of items) {
            const button = document.createElement("button");
            button.type = "button";
            button.className = "pick";
            button.setAttribute("role", "radio");
            button.dataset.id = id;
            button.textContent = label;
            box.appendChild(button);
          }
        }
        const held = items.some(([id]) => id === now);
        all(".pick", box).forEach((button, index) => {
          const on = button.dataset.id === now;
          button.setAttribute("aria-checked", String(on));
          button.tabIndex = on || (!held && index === 0) ? 0 : -1;
        });
        // (the choice in sight where the row is longer than its room: it may have been made
        // elsewhere, by a Live button further down or for a phone's window)
        const chosen = box.querySelector('.pick[aria-checked="true"]');
        if (chosen && box.scrollWidth > box.clientWidth + 1) {
          const row = box.getBoundingClientRect();
          const at = chosen.getBoundingClientRect();
          if (at.left < row.left || at.right > row.right) box.scrollLeft += at.left - row.left - (row.width - at.width) / 2;
        }
      }
      all("[data-live-show]").forEach((button) => {
        const same = button.dataset.theme === state.theme && (!button.dataset.panel || button.dataset.panel === state.panel.id);
        button.setAttribute("aria-pressed", String(same && Boolean(worker)));
      });
    }

    function show() {
      asked += 1;
      tell({
        type: "show",
        id: asked,
        what: { theme: state.theme, model: state.panel.model, orientation: state.panel.orientation, transition: state.transition },
      });
      chips();
    }

    // By itself the panel starts where it will be seen: in view, or docked on a wide window.
    const saving = navigator.connection && navigator.connection.saveData;
    const waits = still.matches || Boolean(saving);
    function begin() {
      if (worker || waits || !state.wanted) return;
      const box = device.getBoundingClientRect();
      const inView = box.bottom > 72 && box.top < window.innerHeight;
      if (inView || window.innerWidth >= 900) start();
    }

    // What the visitor picks: a theme, a panel, a transition; the rest stays as it is.
    function choose(what) {
      if (what.panel && panels.has(what.panel)) {
        state.panel = panels.get(what.panel);
        if (!what.theme && !fits(state.panel, state.theme)) state.theme = state.panel.themes[0];
      }
      if (what.theme && offer.themes[what.theme]) {
        state.theme = what.theme;
        if (!fits(state.panel, what.theme)) {
          state.panel = offer.panels.find((panel) => fits(panel, what.theme)) || state.panel;
        }
      }
      if (what.transition !== undefined) {
        state.transition = what.transition;
        if (select) select.value = what.transition;
      }
      state.wanted = true;
      if (!worker) start();
      else show();
      paced();
    }

    // Drawn only while it can be seen and the visitor wants it.
    function paced(again) {
      if (!worker) return;
      const on = state.wanted && state.awake && (state.seen || state.docked);
      stage.classList.toggle("is-paused", !state.wanted);
      if (pause) {
        pause.dataset.playing = String(state.wanted);
        pause.setAttribute("aria-label", state.wanted ? pause.dataset.pause : pause.dataset.play);
      }
      if (on !== running || again) {
        running = on;
        tell({ type: "run", on });
      }
      if (!on && stat) stat.textContent = "";
      named();
    }

    // Out of sight above, the panel comes along at the foot of the window, as a bar stands
    // under a monitor. Not on a narrow window, unless the visitor asked for it from below.
    function docking() {
      if (!dock || !dockScreen) return;
      const room = window.innerWidth >= 900 || state.called;
      const up = Boolean(worker) && shown !== null && state.past && !state.seen && !state.undocked && room;
      if (up === state.docked) return;
      state.docked = up;
      (up ? dockScreen : screen).appendChild(canvas);
      dock.classList.toggle("is-up", up);
      dock.setAttribute("aria-hidden", String(!up));
      dock.inert = !up;
      tell({ type: "glow", on: !up });
      paced();
    }

    new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          // (by how much of it shows: browsers differ in what they call intersecting)
          state.seen = entry.intersectionRatio >= 0.119;
          state.past = !state.seen && entry.boundingClientRect.top < 0;
        }
        if (state.seen) state.called = false;
        begin();
        docking();
        paced();
      },
      { rootMargin: "-72px 0px 0px 0px", threshold: [0, 0.12] },
    ).observe(device);
    document.addEventListener("visibilitychange", () => {
      state.awake = !document.hidden;
      paced();
    });
    window.addEventListener("resize", () => {
      if (shown) shape(shown);
      docking();
    });

    // the controls
    for (const [kind, box] of Object.entries(picks)) {
      if (!box) continue;
      box.addEventListener("click", (event) => {
        const button = event.target.closest(".pick");
        if (button) choose({ [kind]: button.dataset.id });
      });
      box.addEventListener("keydown", (event) => {
        const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
        if (!step) return;
        const buttons = all(".pick", box);
        const at = buttons.indexOf(document.activeElement);
        const next = buttons[(at + step + buttons.length) % buttons.length];
        if (!next) return;
        event.preventDefault();
        const id = next.dataset.id;
        choose({ [kind]: id });
        const again = all(".pick", box).find((button) => button.dataset.id === id);
        if (again) again.focus();
      });
    }
    function loaded() {
      const demo = state.load < 0;
      if (output) output.textContent = demo ? words.demo : `${Math.round(state.load * 100)} %`;
      if (back) back.hidden = demo;
      if (slider) slider.setAttribute("aria-valuetext", output ? output.textContent : "");
      tell({ type: "load", value: state.load });
    }
    if (slider) {
      slider.addEventListener("input", () => {
        state.load = Number(slider.value) / 100;
        if (!worker) choose({});
        loaded();
      });
    }
    if (back) {
      back.addEventListener("click", () => {
        state.load = -1;
        loaded();
      });
    }
    if (select) select.addEventListener("change", () => (state.transition = select.value));
    if (pause) {
      pause.addEventListener("click", () => {
        state.wanted = !state.wanted;
        if (state.wanted && !worker) start();
        paced();
      });
    }
    if (dock) {
      const close = dock.querySelector(".dock-close");
      if (close) {
        close.addEventListener("click", () => {
          state.undocked = true;
          docking();
        });
      }
      dockScreen.addEventListener("click", () => stage.scrollIntoView({ behavior: still.matches ? "auto" : "smooth", block: "center" }));
    }
    // "Show it live", anywhere on the page: the panel shows it, where the visitor is
    all("[data-live-show]").forEach((button) => {
      button.addEventListener("click", () => {
        state.undocked = false;
        state.called = true;
        // (shown already: the other one, so that there is a change to see)
        const again = state.theme === button.dataset.theme && state.panel.id === button.dataset.panel;
        const theme = again && button.dataset.else ? button.dataset.else : button.dataset.theme;
        choose({ theme, panel: button.dataset.panel, transition: button.dataset.transition });
        docking();
      });
    });

    preset();
    if (narrow.addEventListener) narrow.addEventListener("change", preset);
    chips();
    if (select) select.value = state.transition;
    if (output) output.textContent = words.demo;
    if (waits) {
      // less motion or less data asked for: the panel waits for the visitor's word
      state.wanted = false;
      say(words.waiting);
      if (pause) {
        pause.dataset.playing = "false";
        pause.setAttribute("aria-label", pause.dataset.play);
      }
    } else if ("requestIdleCallback" in window) {
      requestIdleCallback(begin, { timeout: 1200 });
    } else {
      setTimeout(begin, 200);
    }
  })();

  // -- one thing at a time ------------------------------------------------------------------------

  // A list of tabs and what each opens; a link from elsewhere to something inside opens it.
  all("[data-explorer]").forEach((explorer) => {
    const tabs = all('[role="tab"]', explorer);
    const panelOf = (tab) => document.getElementById(tab.getAttribute("aria-controls"));
    function open(tab, focus) {
      for (const other of tabs) {
        const on = other === tab;
        other.setAttribute("aria-selected", String(on));
        other.tabIndex = on ? 0 : -1;
        const panel = panelOf(other);
        if (panel) panel.classList.toggle("is-on", on);
      }
      if (focus) tab.focus();
      if (tab.scrollIntoView && tab.parentElement.scrollWidth > tab.parentElement.clientWidth) {
        tab.parentElement.scrollTo({ left: tab.offsetLeft - 24, behavior: still.matches ? "auto" : "smooth" });
      }
    }
    tabs.forEach((tab, index) => {
      tab.addEventListener("click", (event) => {
        event.preventDefault();
        open(tab);
        history.replaceState(null, "", tab.getAttribute("href"));
      });
      tab.addEventListener("keydown", (event) => {
        const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
        const to = event.key === "Home" ? 0 : event.key === "End" ? tabs.length - 1 : step ? (index + step + tabs.length) % tabs.length : -1;
        if (to < 0) return;
        event.preventDefault();
        open(tabs[to], true);
      });
    });
    function follow(scroll) {
      const target = aimed();
      if (!target || !explorer.contains(target)) return;
      const tab = tabs.find((item) => {
        const panel = panelOf(item);
        return item === target || (panel && panel.contains(target));
      });
      if (!tab) return;
      open(tab);
      if (scroll) (target.getAttribute("role") === "tabpanel" ? explorer : target).scrollIntoView({ block: "start" });
    }
    window.addEventListener("hashchange", () => follow(true));
    follow(true);
  });

  // A link to something folded away opens it.
  function unfolded() {
    const target = aimed();
    for (let fold = target && target.closest("details"); fold; fold = fold.parentElement && fold.parentElement.closest("details")) {
      fold.open = true;
    }
    if (target && target.tagName === "DETAILS") target.scrollIntoView({ block: "start" });
  }
  window.addEventListener("hashchange", unfolded);
  unfolded();

  // -- the panel finder ---------------------------------------------------------------------------

  (() => {
    const finder = document.getElementById("finder");
    const words = read("finder-words");
    if (!finder || !words || !window.fetch) return;
    const input = finder.querySelector("input");
    const list = finder.querySelector(".finder-list");
    const count = finder.querySelector(".finder-count");
    const none = finder.querySelector(".finder-none");
    const filters = all("[data-state]", finder);
    let models = null, state = "";

    const plain = (value) => String(value).toLowerCase().replace(/[″"”“]/g, "").replace(",", ".");
    function drawn() {
      const asked = plain(input.value).split(/\s+/).filter(Boolean);
      const found = models.filter((model) => (!state || model.driver === state) && asked.every((word) => model.hay.includes(word)));
      list.textContent = "";
      for (const model of found) {
        const item = document.createElement("li");
        const name = document.createElement("b");
        name.textContent = model.shown;
        const chip = document.createElement("span");
        chip.className = `state ${model.driver === "supported" ? "ok" : "wait"}`;
        chip.textContent = words[model.driver] || model.driver;
        const more = document.createElement("small");
        more.textContent = [model.vendor, `${model.width} × ${model.height}`, model.port, model.usb.join(" ")].filter(Boolean).join(" · ");
        item.append(name, chip, more);
        list.appendChild(item);
      }
      count.textContent = filled(found.length === models.length ? words.all : words.some, { found: found.length, all: models.length });
      none.hidden = found.length > 0;
    }
    function begin() {
      fetch(finder.dataset.panels)
        .then((response) => (response.ok ? response.json() : Promise.reject(response.status)))
        .then((data) => {
          // (the catalog's names are English: a round panel is found and shown by the page's
          // word for it too, and a panel by how it is plugged in)
          const round = words.round || "round";
          models = data.map((model) => {
            const shown = model.label.replace(/\bround\b/, round);
            const port = /^USB serial/.test(model.protocol) ? words.port : "USB";
            const said = [model.label, shown, model.vendor, model.inch, `${model.width}x${model.height}`, model.protocol, port, model.usb.join(" "), model.id];
            return { ...model, shown, port, hay: plain(said.join(" ")) };
          });
          models.sort((a, b) => (a.driver === b.driver ? 0 : a.driver === "supported" ? -1 : 1) || a.label.localeCompare(b.label, undefined, { numeric: true }));
          finder.hidden = false;
          const fold = document.getElementById("makers");
          if (fold) fold.open = false;
          drawn();
        })
        .catch(() => {}); // the makers' lists below say the same
    }
    input.addEventListener("input", () => models && drawn());
    filters.forEach((button) => {
      button.addEventListener("click", () => {
        state = button.dataset.state;
        filters.forEach((other) => other.setAttribute("aria-checked", String(other === button)));
        if (models) drawn();
      });
    });
    begin();
  })();

  // -- the page -----------------------------------------------------------------------------------

  // On a phone the panel stands right under the headline and the downloads follow it (the
  // stylesheet orders them so). The page takes the same order here, so that focus and a
  // screen reader go the way the eye does, and its own again on a wider window.
  (() => {
    const copy = document.querySelector(".hero-copy");
    const stage = document.getElementById("live");
    const title = copy ? copy.querySelector("h1") : null;
    if (!title || !stage || !window.matchMedia) return;
    const narrow = window.matchMedia("(max-width: 600px)");
    const after = all(".lead, .actions, .fineprint", copy);
    const rest = document.createElement("div");
    rest.className = copy.className;
    function placed() {
      if (narrow.matches) {
        copy.prepend(title);
        stage.after(rest);
        rest.append(...after);
      } else if (rest.isConnected) {
        copy.append(title, ...after);
        rest.remove();
      }
    }
    if (narrow.addEventListener) narrow.addEventListener("change", placed);
    placed();
  })();

  // Where the reader is: a line of light under the bar, and the section's tab.
  (() => {
    const bar = document.querySelector(".progress");
    const tabs = all('.tabs a[href^="#"]');
    let waiting = false;
    let marked = null;
    function measured() {
      waiting = false;
      const room = document.documentElement.scrollHeight - window.innerHeight;
      if (bar) bar.style.setProperty("--read", room > 0 ? Math.min(1, window.scrollY / room).toFixed(4) : "0");
      let current = null;
      for (const tab of tabs) {
        const section = document.getElementById(tab.getAttribute("href").slice(1));
        if (section && section.getBoundingClientRect().top <= window.innerHeight * 0.4) current = tab;
      }
      if (current === marked) return;
      marked = current;
      for (const tab of tabs) {
        if (tab === current) tab.setAttribute("aria-current", "true");
        else tab.removeAttribute("aria-current");
      }
      // On a narrow window the tabs are a row to be swept: the section's own comes to its middle.
      const row = tabs.length ? tabs[0].parentElement : null;
      if (row && row.scrollWidth > row.clientWidth + 1) {
        const at = current ? current.getBoundingClientRect() : null;
        const left = at ? at.left - row.getBoundingClientRect().left + row.scrollLeft - (row.clientWidth - at.width) / 2 : 0;
        row.scrollTo({ left: Math.max(0, left), behavior: still.matches ? "auto" : "smooth" });
      }
    }
    window.addEventListener(
      "scroll",
      () => {
        if (!waiting) {
          waiting = true;
          requestAnimationFrame(measured);
        }
      },
      { passive: true },
    );
    measured();
  })();

  // What comes into view rises into place, once (what is in view already stays as it is).
  if ("IntersectionObserver" in window && !still.matches) {
    const rising = all(".reveal");
    for (const element of rising) {
      if (element.getBoundingClientRect().top < window.innerHeight) element.classList.add("in");
    }
    root.classList.add("reveals");
    const seen = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          entry.target.classList.add("in");
          seen.unobserve(entry.target);
        }
      },
      { rootMargin: "0px 0px -8% 0px" },
    );
    rising.forEach((element) => seen.observe(element));
    // Focus that lands in something not risen yet (by keys, at the window's lower edge) shows
    // it at once: nobody steers what they cannot see.
    document.addEventListener("focusin", (event) => {
      let waiting = event.target instanceof Element ? event.target.closest(".reveal:not(.in)") : null;
      while (waiting) {
        waiting.classList.add("in");
        seen.unobserve(waiting);
        waiting = waiting.parentElement ? waiting.parentElement.closest(".reveal:not(.in)") : null;
      }
    });
  }

  // The visitor's system first: its download leads, its card is lit.
  (() => {
    const data = navigator.userAgentData;
    const platform = (data && data.platform) || navigator.platform || "";
    const linux = /linux|x11/i.test(platform) && !/android/i.test(navigator.userAgent);
    const mine = linux ? "linux" : /win/i.test(platform) ? "windows" : "";
    if (!mine) return;
    all("[data-os]").forEach((element) => {
      const yours = element.dataset.os === mine;
      if (element.classList.contains("os")) element.classList.toggle("is-yours", yours);
      else if (element.classList.contains("btn")) {
        element.classList.toggle("btn-primary", yours);
        element.style.order = yours ? "0" : "1";
      }
    });
  })();

  // The download buttons: straight to the file of the latest release, with its version.
  const patterns = {
    setup: /-windows-x64-setup\.exe$/,
    zip: /-windows-x64-portable\.zip$/,
    appimage: /-x86_64\.AppImage$/,
    tarball: /-linux-x64\.tar\.gz$/,
  };
  const links = all("[data-asset]");
  if (!links.length || !window.fetch) return;
  fetch("https://api.github.com/repos/syntensa/libre-panel/releases/latest", {
    headers: { Accept: "application/vnd.github+json" },
  })
    .then((response) => (response.ok ? response.json() : Promise.reject(response.status)))
    .then((release) => {
      const assets = Array.isArray(release.assets) ? release.assets : [];
      links.forEach((link) => {
        const pattern = patterns[link.dataset.asset];
        const asset = pattern && assets.find((item) => pattern.test(item.name));
        if (asset) link.href = asset.browser_download_url;
      });
      if (typeof release.tag_name === "string") {
        all("[data-version]").forEach((element) => {
          element.textContent = element.dataset.version.replace("{v}", release.tag_name);
        });
      }
    })
    .catch(() => {}); // the buttons keep leading to the release page
})();
