// Settings → Panel → Check the colours (under the video experiment): who turns the panel's
// colours into video, and the range it gets them in. Libre Panel's engine makes every panel's
// video and converts its colours itself, on the processor (colours.rs): there is no graphics
// card's conversion to choose or compare, so the card says who converts and offers the check
// that tells something there: the test picture on the panel chosen in the header, in limited and in
// full range in turn, for the eye, where the answer ("A looks right") is written as that
// panel's video_range.

import { endpoints } from "../../core/api.js";
import { usePolled } from "../../core/console.js";
import { t } from "../../core/i18n.js";
import { loadPanelInfo, loadSettings, saveSettings } from "../../core/settings.js";
import { useTarget } from "../../core/target.js";
import { store } from "../../core/state.js";
import { html, useState } from "../../lib/preact.js";
import { toastError } from "../../ui/toast.js";
import { Card } from "./parts.js";

/** The range the panel gets its video in, and the A/B of limited against full range on it: the
 * person's answer is written as that panel's video_range. */
function Range({ data, act, writeRange, answered }) {
  const show = data.show;
  const ranges = { limited: t("A: limited range (16-235)"), full: t("B: full range (0-255)") };
  const now = data.full ? t("Panel {n} gets its video in full range (0-255).", { n: data.panel }) : t("Panel {n} gets its video in limited range (16-235).", { n: data.panel });
  const how = data.range === "auto" ? t("Automatic: as its model is known to show video.") : t("Set for this panel.");
  const ours = show.of === data.panel && !answered;
  const answer = ours && (show.running || show.ended)
    ? html`<span class="colour-range-answer">
        <button type="button" class="btn" onClick=${() => writeRange("limited")}>${t("A looks right")}</button>
        <button type="button" class="btn" onClick=${() => writeRange("full")}>${t("B looks right")}</button>
      </span>`
    : null;
  let control;
  if (show.running && show.panel) {
    control = html`<div class="colour-ab" data-showing=${show.letter}>
      <button type="button" class="btn" onClick=${() => act("stop")}>${t("Stop showing it")}</button>
      <span>${t("On panel {n}: {letter} — {s} s to go", { n: show.panel, letter: ranges[show.value] || show.letter, s: show.left_s })}</span>
      ${answer}
    </div>`;
  } else {
    const why = !data.app
      ? t("Showing it on the panel needs Libre Panel running in the background.")
      : !data.video
        ? t("Panel {n} shows no smooth motion now: the picture on the panel needs it.", { n: data.panel })
        : null;
    control = html`<div class="colour-ab">
      <button type="button" class="btn" disabled=${Boolean(why) || show.running} onClick=${() => act("range")}>${t("Is black too light on the panel? Compare")}</button>
      <span class="muted">${why || t("For {s} seconds panel {n} shows the test picture, every {every} seconds the other way: A in limited range, B in full range. Black should look black and the greys apart; say which looks right.", { s: show.seconds, n: data.panel, every: show.switch_s })}</span>
      ${answer}
    </div>`;
  }
  return html`<div class="colour-range" data-range=${data.full ? "full" : "limited"}>
    <p class="colour-range-now">${now} <span class="muted">${how}</span></p>
    ${control}
  </div>`;
}

function nowText(data) {
  const use = data.in_use;
  if (!use) return t("Panel {n} shows no video now.", { n: data.panel });
  const encoder = use.encoder === "native" ? t("Libre Panel's engine") : use.encoder;
  if (!use.running) return t("Panel {n} shows no video now; it would start {encoder}.", { n: data.panel, encoder });
  return t("Panel {n} now: {encoder}, its colours converted on the processor", { n: data.panel, encoder });
}

export function ColourCard() {
  const panel = useTarget();
  const run = usePolled(() => endpoints.colourCheck(panel), 1000, { deps: [panel] });
  const data = run.data;
  const [answered, setAnswered] = useState(false); // the range's A/B was answered
  const act = async (action) => {
    if (action === "range") setAnswered(false);
    try {
      await endpoints.colourCheckAction(action, panel);
      run.reload();
    } catch (error) {
      toastError(error);
    }
  };
  // the answer to the range's A/B, as that panel's video_range ([device] for the first, its
  // [[panels]] table for one beside it); the A/B ends, the panel shows its theme again
  const writeRange = async (range) => {
    if (panel > 1 && !store.get().settings?.config) await loadSettings();
    const changes =
      panel > 1
        ? (config) => ({ panels: (config?.panels || []).map((table, n) => (n === panel - 2 ? { ...table, video_range: range } : table)) })
        : { "device.video_range": range };
    if (await saveSettings(changes)) {
      setAnswered(true);
      if (data?.show.running) await act("stop");
      loadPanelInfo();
      run.reload();
    }
  };
  return html`<${Card}
    id="panel-colour-check"
    title=${t("Check the colours")}
    text=${t("Libre Panel's engine turns the panel's colours into video itself, on the processor, in limited range (16-235) or in full range (0-255). Where black looks too light on the panel, compare the two ranges on it and keep the one that looks right.")}
  >
    ${data
      ? html`<div class="colour-check">
          <p class="colour-now">${nowText(data)}</p>
          <${Range} data=${data} act=${act} writeRange=${writeRange} answered=${answered} />
        </div>`
      : null}
  <//>`;
}
