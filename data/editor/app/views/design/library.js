// The library: modules (they lay themselves out for the cells they get),
// building blocks (groups of widgets) and single widgets, with pictures in the
// theme's own look. A click adds one where there is room (its "+" says so), a drag puts it
// where it is let go.

import { endpoints } from "../../core/api.js";
import { t, widgetLabel } from "../../core/i18n.js";
import { store, useStore } from "../../core/state.js";
import { html, useEffect, useMemo, useState } from "../../lib/preact.js";
import { Chips } from "../../ui/controls.js";
import { Icon } from "../../ui/icons.js";
import { dropItem, startLibraryDrag } from "./canvas.js";
import { FirstSteps, useFirstSteps } from "./guide.js";
import { MODULE_ICONS, TYPE_ICONS } from "./inspector.js";
import { addSensor, moduleKinds } from "./ops.js";
import { formatValue, sensorGroups, useReadings } from "./sensors.js";

const MODULE_GROUPS = {
  system: ["ring", "stat", "graph", "bars", "network", "system", "temps", "cores", "drives", "processes", "netinfo", "ping", "power", "battery", "ups", "values", "ai"],
  time: ["clock", "date", "analog", "world", "countdown", "timer", "sun", "moon", "earth", "weather", "outlook", "agenda"],
  media: ["music", "volume", "mic", "image", "text"],
  game: ["game"],
};

const groupOf = (kind) => Object.entries(MODULE_GROUPS).find(([, kinds]) => kinds.includes(kind))?.[0] || "system";

// pictures of the modules and building blocks, in the look they would get
let pictures = { key: null, modules: {}, presets: {} };
const listeners = new Set();

async function refreshPictures(palette, style, lang) {
  const key = JSON.stringify([palette, style, lang]);
  if (key === pictures.key) return;
  pictures = { ...pictures, key };
  try {
    const [modules, presets] = await Promise.all([endpoints.modulePreviews(palette, style), endpoints.presetPreviews(palette)]);
    if (pictures.key !== key) return;
    pictures = { key, modules: modules.previews, presets: presets.previews };
    listeners.forEach((listener) => listener());
  } catch {
    pictures = { ...pictures, key: null }; // try again with the next change
  }
}

function usePictures() {
  const [, rerender] = useState(0);
  // (the pictures hold dates and weather: a new language draws them again)
  const { look, drawn } = useStore((s) => ({
    look: JSON.stringify([s.doc?.theme?.palette || {}, s.doc?.theme?.style || null, s.lang]),
    drawn: Boolean(s.render.png),
  }));
  useEffect(() => {
    const listener = () => rerender((n) => n + 1);
    listeners.add(listener);
    return () => listeners.delete(listener);
  }, []);
  useEffect(() => {
    if (!drawn) return undefined; // the panel's own picture comes first: it is what is waited for
    const timer = setTimeout(() => {
      const [palette, style, lang] = JSON.parse(look);
      refreshPictures(palette, style, lang);
    }, 250);
    return () => clearTimeout(timer);
  }, [look, drawn]);
  return pictures;
}

function Tile({ item, picture, icon, name, small = false }) {
  const src = picture ? `data:image/png;base64,${picture}` : null;
  return html`<button
    type="button"
    class=${`tile${small ? " small" : ""}`}
    data-item=${item.key}
    title=${t("Click to add it, or drag it onto the panel")}
    onPointerDown=${(event) => startLibraryDrag(event, { ...item, label: name }, src)}
    onClick=${(event) => event.detail === 0 && dropItem(item, null)}
    onKeyDown=${(event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        dropItem(item, null);
      }
    }}
  >
    <span class="tile-picture">
      ${src ? html`<img src=${src} alt="" draggable="false" />` : html`<${Icon} name=${icon} size=${small ? 22 : 26} />`}
    </span>
    <span class="tile-add" aria-hidden="true"><${Icon} name="plus" size=${small ? 12 : 14} strokeWidth=${2.6} /></span>
    <span class="tile-name">${name}</span>
  </button>`;
}

export function Library() {
  const specs = useStore((s) => s.specs);
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState("all");
  const shots = usePictures();
  const q = query.trim().toLowerCase();
  // (a name may hold soft hyphens, where a small tile breaks it: a typed "wettersymbol" finds it)
  const matches = (...words) => !q || words.some((word) => String(word || "").replace(/\u00ad/g, "").toLowerCase().includes(q));

  const modules = useMemo(
    () => Object.entries(moduleKinds()).map(([kind, info]) => ({ kind, name: info.name, group: groupOf(kind) })),
    [specs],
  );
  const shownModules = modules.filter((m) => (group === "all" || group === m.group) && matches(m.name, m.kind));
  const showFree = group === "all";
  const presets = showFree ? (specs?.presets || []).filter((p) => matches(p.name, p.id)) : [];
  const types = showFree ? Object.keys(specs?.widgets || {}).filter((type) => type !== "module" && matches(widgetLabel(type), type)) : [];
  const groups = [
    ["all", t("All")],
    ["system", t("System")],
    ["time", t("Time and date")],
    ["media", t("Media")],
    ["game", t("Game")],
  ];
  const nothing = !shownModules.length && !presets.length && !types.length;
  const firstVisit = useFirstSteps(); // its steps say what the hint at the foot says
  return html`<div class="library">
    ${firstVisit ? html`<${FirstSteps} />` : null}
    <label class="search-field">
      <${Icon} name="search" size=${15} />
      <input type="text" value=${query} placeholder=${t("Find a building block")} aria-label=${t("Find a building block")}
        onInput=${(event) => setQuery(event.currentTarget.value)} />
      ${query ? html`<button type="button" class="icon-btn" aria-label=${t("Clear")} onClick=${() => setQuery("")}><${Icon} name="close" size=${13} /></button>` : null}
    </label>
    <${Chips} label=${t("Categories")} value=${group} onChange=${setGroup} options=${groups.map(([value, label]) => ({ value, label }))} />
    <div class="library-scroll">
      ${shownModules.length
        ? html`<div class="tile-grid" role="list" aria-label=${t("Modules")}>
            ${shownModules.map((m) => html`<${Tile} key=${m.kind} item=${{ kind: "module", module: m.kind, key: `module:${m.kind}` }}
              picture=${shots.modules[m.kind]} icon=${MODULE_ICONS[m.kind] || "module"} name=${m.name} />`)}
          </div>`
        : null}
      ${presets.length
        ? html`<h3 class="library-heading">${t("Building blocks")}</h3>
            <div class="tile-grid">
              ${presets.map((p) => html`<${Tile} key=${p.id} item=${{ kind: "preset", preset: p, key: `preset:${p.id}` }}
                picture=${shots.presets[p.id]} icon="blocks" name=${p.name} />`)}
            </div>`
        : null}
      ${types.length
        ? html`<h3 class="library-heading">${t("Single widgets")}</h3>
            <div class="tile-grid three">
              ${types.map((type) => html`<${Tile} key=${type} small item=${{ kind: "widget", type, key: `widget:${type}` }}
                icon=${TYPE_ICONS[type] || "plugin"} name=${widgetLabel(type)} />`)}
            </div>`
        : null}
      ${q ? html`<${SensorHits} query=${q} />` : null}
      ${nothing && !(q && sensorGroups(store.get().sensors || [], q).length) ? html`<p class="side-hint">${t("Nothing of that name.")}</p>` : null}
    </div>
    ${firstVisit ? null : html`<p class="library-hint">${t("Click a block to add it, or drag it to where it should go. A module fits itself to the room it gets.")}</p>`}
  </div>`;
}

/** The sensors the search finds, by device or kind, with their values now: a click puts one on
 * the panel as a number (a WireView's pins, a drive's temperature, wherever the source has it). */
function SensorHits({ query }) {
  const sensors = useStore((s) => s.sensors);
  const live = useReadings([], [], true);
  const groups = sensorGroups(sensors || [], query).slice(0, 8);
  if (!groups.length) return null;
  return html`<h3 class="library-heading">${t("Sensors")}</h3>
    <div class="sensor-hits" data-sensor-hits>
      ${groups.map(
        (group) => html`<div class="sensor-group" key=${group.name}>
          <div class="sensor-group-title">${group.name}</div>
          ${group.items.slice(0, 12).map((sensor) => {
            const reading = live.values[sensor.key];
            return html`<button type="button" class="sensor-row" key=${sensor.key} data-key=${sensor.key}
              title=${t("Put it on the panel")} onClick=${() => addSensor(sensor, reading?.value)}>
              <span class="sensor-name">${sensor.name}</span>
              <span class="sensor-value mono">${reading ? formatValue(reading.value, reading.unit) : ""}</span>
              <${Icon} name="plus" size=${13} />
            </button>`;
          })}
        </div>`,
      )}
    </div>`;
}

export { store };
