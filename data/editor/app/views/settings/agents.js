// Settings → Game mode and more → AI activity, below the service: whether Claude Code and Codex are there
// and set up (their hooks, and Claude Code's status line), with Set up and Remove. Setting up
// shows first what Libre Panel adds to their settings file (/api/ai/setup, agents.py), keeps a
// copy of the file, and takes out again only what it added. Only the agents on this PC count.

import { get, post } from "../../core/api.js";
import { saveSettings, useConfig } from "../../core/settings.js";
import { t } from "../../core/i18n.js";
import { html, useEffect, useRef, useState } from "../../lib/preact.js";
import { Select, Toggle } from "../../ui/controls.js";
import { confirmDialog, openDialog, promptDialog } from "../../ui/dialog.js";
import { toast, toastError } from "../../ui/toast.js";
import { SettingRow, Status, usePolling } from "./parts.js";

const NAMES = { claude: "Claude Code", codex: "Codex" };

/** "12 s", "5 min", "3 h": how long ago, short. */
const ago = (seconds) =>
  seconds < 60
    ? t("{n} s", { n: Math.round(seconds) })
    : seconds < 3600
      ? t("{n} min", { n: Math.round(seconds / 60) })
      : t("{n} h", { n: Math.round(seconds / 3600) });

/** What setting up adds, to be confirmed: only our own entries, with a placeholder key. */
function preview(agent, plan) {
  return openDialog(
    (close) => html`
      <h2 class="dialog-title">${t("Set up {name}?", { name: NAMES[agent] })}</h2>
      <p class="dialog-text">
        ${t("Libre Panel adds this to {file}. A copy of the file as it is now is kept beside it.", { file: plan.path })}
      </p>
      <pre class="command agents-preview" tabindex="0" data-agents-preview>${plan.after}</pre>
      ${agent === "codex"
        ? html`<p class="dialog-text">${t("Codex asks you once to trust the new hooks.")}</p>`
        : null}
      <div class="dialog-actions">
        <button type="button" class="btn" onClick=${() => close(false)}>${t("Cancel")}</button>
        <button type="button" class="btn btn-primary" autofocus onClick=${() => close(true)}>${t("Set up")}</button>
      </div>
    `,
    { label: t("Set up {name}?", { name: NAMES[agent] }), wide: true },
  ).then(Boolean);
}

/** Where the plan's usage last came from, or why none came: [tone, text]; null where the agent
 * is neither on this PC nor set up. */
function usageText(agent, state) {
  const usage = state.usage;
  if (!usage) return null;
  const name = NAMES[agent];
  if (usage.reason === "elevated")
    return ["warn", t("AI usage polling requires a standard-user process.")];
  if (usage.reason === "profile_invalid" || usage.reason === "profile_mismatch" || usage.reason === "profile_transport")
    return ["warn", usage.error || t("AI profile is not verified.")];
  if (!(state.program || state.hooks || state.profile_mode)) return null;
  if (usage.error && usage.source)
    return ["warn", t("Last usage reading may be stale: {name} could not refresh it ({error}).", { name, error: usage.error })];
  if (usage.source === "status")
    return ["ok", t("The plan's usage came {ago} ago, from its status line.", { ago: ago(usage.ago) })];
  if (usage.source === "background")
    return ["ok", t("The plan's usage came {ago} ago, asked of {name} in the background.", { ago: ago(usage.ago), name })];
  if (usage.reason === "missing")
    return ["warn", t("No plan's usage yet: Libre Panel finds no {name} program on this PC's PATH to ask in the background.", { name })];
  if (usage.reason === "old")
    return ["warn", t("No plan's usage yet: Claude Code {version} is too old to be asked in the background; 2.1.293 or later answers (claude update).", { version: usage.version || "?" })];
  if (usage.reason === "signed_out")
    return ["warn", agent === "codex"
      ? t("No plan's usage yet: Codex reports no limits. Sign in to Codex with ChatGPT.")
      : t("No plan's usage yet: Claude Code gave none in the background. Sign in to it again, or update it.")];
  if (usage.reason === "no_limits")
    return ["warn", t("No plan's usage: the account reports no limits (with an API key there are none).")];
  if (usage.error)
    return ["warn", t("No plan's usage yet: asking {name} in the background did not work ({error}).", { name, error: usage.error })];
  if (!usage.asked)
    return ["off", t("No plan's usage yet: asking {name} in the background is off (the service's settings above).", { name })];
  return ["off", t("No plan's usage yet: {name} is asked every few minutes while a theme shows the AI activity.", { name })];
}

const quotaText = (value) => typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 100
  ? `${Math.round(value * 10) / 10}%` : "—";
const resetText = (value) => typeof value === "number" && Number.isFinite(value) && value > 0
  ? t("Reset in {time}", { time: ago(value) }) : t("Reset unknown");

function ProfileRows({ state }) {
  if (state.profile_error) return html`<${Status} tone="warn">${state.profile_error}<//>`;
  if (!state.usage?.asked) return html`<span class="settings-row-hint">${t("Account polling is off.")}</span>`;
  const rows = Array.isArray(state.profiles) ? state.profiles : [];
  if (!rows.length) return html`<span class="settings-row-hint">${t("Waiting for the configured account service.")}</span>`;
  return html`<div class="agents-setup">
    ${rows.map((row, index) => html`<div key=${row.id} class="agents-row" data-ai-profile=${row.id}>
      <span class="settings-row-status">${row.id}${index === 0 ? ` (${t("Selected profile")})` : ""}</span>
      <${Status} tone=${row.status === "current" ? "ok" : row.status === "waiting" ? "off" : "warn"}>${t(row.status || "waiting")}<//>
      <span class="settings-row-hint">${t("5h used")}: ${quotaText(row.five_hour)} · ${resetText(row.five_hour_reset)}</span>
      <span class="settings-row-hint">${t("7d used")}: ${quotaText(row.week)} · ${resetText(row.week_reset)}</span>
    </div>`)}
  </div>`;
}

function AgentRow({ agent, info, reload }) {
  const [line, setLine] = useState(true);
  const state = info[agent];
  if (state.profile_mode) {
    return html`<${SettingRow} stacked class="agents-row" data-agent=${agent} title=${NAMES[agent]}
      hint=${t("Local profile mode: quota only, with account identity checks. Provider-only hooks are ignored; existing hook files are unchanged.")}>
      <span class="settings-row-status"><${Status} tone="warn">${t("Separate account quotas; no legacy activity attribution")}<//></span>
      <${ProfileRows} state=${state} />
    <//>`;
  }
  const setUp = async () => {
    try {
      const plan = await post("/api/ai/setup", { agent, action: "preview", status_line: line });
      if (!(await preview(agent, plan))) return;
      await post("/api/ai/setup", { agent, action: "install", status_line: line });
      toast(t("{name} is set up. It reports from its next session on.", { name: NAMES[agent] }), { kind: "success" });
      reload();
    } catch (error) {
      toastError(error);
    }
  };
  const remove = async () => {
    try {
      await post("/api/ai/setup", { agent, action: "remove" });
      toast(t("Libre Panel's hooks are out of {name}'s settings.", { name: NAMES[agent] }), { kind: "success" });
      reload();
    } catch (error) {
      toastError(error);
    }
  };
  // set up for the address Libre Panel had then: it listens on another now (its port was taken)
  const moved = Boolean(state.hooks && state.port && info.port && state.port !== info.port);
  const status = state.problem
    ? html`<${Status} tone="error">${state.problem}<//>`
    : moved
      ? html`<${Status} tone="warn">${t("Set up for another address: set it up again")}<//>`
      : state.hooks
        ? state.heard != null
          ? html`<${Status} tone="ok">${t("Set up; its last report came {ago} ago", { ago: ago(state.heard) })}<//>`
          : html`<${Status} tone="warn">${t("Set up; no report from it yet")}<//>`
        : html`<${Status}>${state.program ? t("Not set up yet") : t("Not found on this PC")}<//>`;
  const usage = usageText(agent, state);
  // Claude Code's status line brings the usage only where it runs: in a terminal, as its own
  const lineHint = agent === "claude" && state.hooks && state.usage?.source !== "status"
    ? state.other_status_line
      ? t("Its status line is another program's: the plan's usage comes only by asking Claude Code in the background.")
      : state.status_line
        ? t("Its status line sends the plan's usage only while Claude Code runs in a terminal; the desktop app and editors show none.")
        : t("Set up without its status line: the plan's usage comes only by asking Claude Code in the background.")
    : null;
  return html`<${SettingRow} stacked class="agents-row" data-agent=${agent} title=${NAMES[agent]}
      hint=${agent === "claude"
        ? t("Its hooks say when it works and when it waits for you; its status line brings the plan's usage while a session runs.")
        : t("Its hooks say when it works and when it waits for you.")}>
    <span class="settings-row-status">${status}</span>
    ${usage
      ? html`<span class="agents-usage" data-agents-usage=${state.usage.source || state.usage.reason || "none"}>
          <${Status} tone=${usage[0]}>${usage[1]}<//>
        </span>`
      : null}
    ${lineHint ? html`<span class="settings-row-hint" data-agents-line-hint>${lineHint}</span>` : null}
    ${state.hooks && state.heard == null && !moved
      ? html`<span class="settings-row-hint" data-agents-waiting>${t("It reports from its next session on this PC: in a terminal, an editor or the desktop app.")}</span>`
      : null}
    ${agent === "claude" && !state.hooks
      ? state.other_status_line
        ? html`<span class="settings-row-hint">${t("Claude Code has a status line of its own: Libre Panel leaves it as it is.")}</span>`
        : html`<div class="agents-line">
            <${Toggle} id="agents-status-line" label=${t("Also its status line, with the plan's usage")} checked=${line} onChange=${setLine} />
            <label for="agents-status-line">${t("Also its status line, with the plan's usage")}</label>
          </div>`
      : null}
    <div class="command-row">
      ${moved ? html`<button type="button" class="btn btn-primary" onClick=${setUp}>${t("Set up again")}</button>` : null}
      ${state.hooks
        ? html`<button type="button" class="btn" onClick=${remove}>${t("Remove")}</button>`
        : html`<button type="button" class="btn btn-primary" disabled=${Boolean(state.problem)} onClick=${setUp}>${t("Set up")}</button>`}
    </div>
  <//>`;
}

function AntigravityRow({ state }) {
  if (!state) return null;
  const messages = {
    off: "Antigravity quota polling is off. Enable it in Options.",
    waiting: "Waiting for Antigravity CLI quota.",
    current: "Current local Antigravity CLI login (identity not verified).",
    stale: "Quota has expired or reached its reset time.",
    missing: "Antigravity CLI (agy) was not found on PATH.",
    old: "Antigravity CLI 1.5.28 or later is required.",
    signed_out: "Sign in to Antigravity CLI separately.",
    elevated: "AI usage polling requires a standard-user process.",
    auth_mode: "API-key/ADC mode is not supported for subscription quota.",
    invalid_path: "Antigravity requires a local native CLI and user directory.",
    schema: "Antigravity quota response format is not supported.",
    no_limits: "No supported Antigravity percentage quotas are available.",
    transport: "Antigravity CLI did not complete successfully.",
  };
  const status = state.asked ? state.status || "waiting" : "off";
  const groups = [["gemini", "Gemini models"], ["third_party", "Claude and GPT models (shared)"], ["claude", "Claude models (separate pool)"]];
  return html`<${SettingRow} stacked class="agents-row" data-agent="antigravity" title="Antigravity CLI"
    hint=${t("Google AI quota from agy usage --json. These model pools are not standalone Claude or Codex accounts. Only the current CLI login is monitored; turn polling off before switching accounts.")}>
    <${Status} tone=${status === "current" ? "ok" : ["waiting", "off"].includes(status) ? "off" : "warn"}>${t(messages[status] || "Antigravity quota unavailable.")}<//>
    ${state.asked ? html`<div class="agents-setup">
      ${groups.map(([id, label]) => html`<div key=${id} class="agents-row" data-agy-pool=${id}>
        <span class="settings-row-status">${t(label)}</span>
        <span class="settings-row-hint">${t("5h used")}: ${quotaText(state[`${id}.five_hour`])} · ${resetText(state[`${id}.five_hour_reset`])}</span>
        <span class="settings-row-hint">${t("7d used")}: ${quotaText(state[`${id}.week`])} · ${resetText(state[`${id}.week_reset`])}</span>
      </div>`)}
    </div>` : null}
  <//>`;
}

export function AgentsSetup() {
  const [info, setInfo] = useState(null);
  const reload = () => get("/api/ai/setup").then(setInfo).catch(toastError);
  useEffect(() => {
    reload();
  }, []);
  usePolling(() => get("/api/ai/setup").then(setInfo).catch(() => {}), 5000); // its last report
  if (!info) return null;
  return html`<div class="agents-setup" data-agents-setup>
    ${["claude", "codex"].map((agent) => html`<${AgentRow} key=${agent} agent=${agent} info=${info} reload=${reload} />`)}
    <${AntigravityRow} state=${info.antigravity} />
  </div>`;
}

// Separate profiles, registered together with their active ID. No passwords or tokens.
const VALID_ID = /^[a-z0-9_-]{1,32}$/i;
const parseEntry = (entry) => typeof entry === "string" ? entry.split("|").map((v) => v.trim()) : [];
const fold = (v) => String(v ?? "").toLowerCase();
const validProfile = (id, folder, email) => VALID_ID.test(id)
  && /^[a-z]:[\\/]/i.test(folder) && folder.length <= 1024 && !/[|\x00-\x1f]/.test(folder)
  && email.length <= 254 && /^[^\s|@]+@[^\s|@]+$/.test(email);

function chromeSelectOptions(chromeInfo) {
  const list = Array.isArray(chromeInfo?.profiles) ? chromeInfo.profiles : [];
  const options = [
    { value: "default", label: "Chrome mặc định (chọn tài khoản Google)" },
    { value: "incognito", label: "Chrome Ẩn danh (Incognito)" },
  ];
  for (const p of list) {
    const label = p.hint ? `${p.name} (${p.hint}) · ${p.dir}` : `${p.name} · ${p.dir}`;
    options.push({ value: `profile:${p.dir}`, label });
  }
  return options;
}

function parseChromeChoice(choice) {
  if (typeof choice === "string" && choice.startsWith("profile:")) {
    return { mode: "profile", chrome_profile: choice.slice("profile:".length) };
  }
  return { mode: choice === "incognito" ? "incognito" : "default", chrome_profile: "" };
}

function CopyableAuthUrl({ url }) {
  if (!url) return null;
  const copy = async () => {
    try {
      await navigator.clipboard?.writeText(url);
      toast("Đã chép liên kết đăng nhập.", { kind: "success" });
    } catch {
      toast("Hãy chọn ô đường dẫn và nhấn Ctrl+C để chép.", { kind: "info" });
    }
  };
  return html`<div class="agents-row">
    <span class="settings-row-hint">Nếu Chrome chưa tự mở trang đăng nhập, hãy chép đường dẫn dưới đây và mở bằng Chrome:</span>
    <div class="command-row">
      <input class="input mono" type="text" readonly value=${url} onClick=${(e) => e.currentTarget.select()} />
      <button type="button" class="btn" onClick=${copy}>Chép link</button>
    </div>
  </div>`;
}

function AgyConnectDialogBody({ close, slotRow, chromeInfo, onCompleted }) {
  const isPrimary = slotRow.slot === 1;
  const [step, setStep] = useState("form");
  const [id, setId] = useState(slotRow.id || `Google-${slotRow.slot}`);
  const [chromeChoice, setChromeChoice] = useState(() => {
    if (slotRow.chrome_profile && slotRow.chrome_profile !== "default" && slotRow.chrome_profile !== "incognito") {
      return `profile:${slotRow.chrome_profile}`;
    }
    return slotRow.chrome_profile || "default";
  });
  const [flow, setFlow] = useState(null);
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const activeFlowRef = useRef(null);

  useEffect(() => {
    if (flow?.flow_id && ["starting", "awaiting_code", "verifying"].includes(flow.state)) {
      activeFlowRef.current = flow.flow_id;
    } else {
      activeFlowRef.current = null;
    }
  }, [flow]);

  useEffect(() => () => {
    if (activeFlowRef.current) {
      post("/api/ai/agy/connect/cancel", { flow_id: activeFlowRef.current }).catch(() => {});
    }
  }, []);

  useEffect(() => {
    if (step !== "flow" || !flow?.flow_id) return undefined;
    if (!["starting", "awaiting_code", "verifying"].includes(flow.state)) return undefined;
    const timer = setInterval(async () => {
      try {
        const next = await get(`/api/ai/agy/connect/status?flow_id=${encodeURIComponent(flow.flow_id)}`);
        setFlow(next);
        if (next.state === "completed") {
          activeFlowRef.current = null;
          await onCompleted(next);
          close(true);
        } else if (next.state === "failed" || next.state === "cancelled") {
          activeFlowRef.current = null;
          setError(next.error || "Đăng nhập không thành công.");
        }
      } catch (err) {
        setError(err.message || "Không kiểm tra được trạng thái đăng nhập.");
      }
    }, 1000);
    return () => clearInterval(timer);
  }, [step, flow?.flow_id, flow?.state]);

  const start = async (event) => {
    event.preventDefault();
    if (busy) return;
    const cleanId = id.trim();
    if (!VALID_ID.test(cleanId)) {
      setError("ID chỉ gồm 1-32 ký tự chữ không dấu, số, _ hoặc -.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const picked = isPrimary ? { mode: "default", chrome_profile: "" } : parseChromeChoice(chromeChoice);
      const res = await post("/api/ai/agy/connect/start", {
        slot: slotRow.slot,
        id: cleanId,
        mode: picked.mode,
        chrome_profile: picked.chrome_profile,
        reuse_primary: isPrimary,
      });
      if (res.state === "completed") {
        await onCompleted(res);
        close(true);
        return;
      }
      setFlow(res);
      setStep("flow");
    } catch (err) {
      setError(err.message || "Không khởi tạo được phiên đăng nhập Chrome.");
    } finally {
      setBusy(false);
    }
  };

  const submitCode = async (event) => {
    event.preventDefault();
    if (busy || !flow?.flow_id) return;
    const cleanCode = code.trim();
    if (!cleanCode) {
      setError("Hãy dán mã xác nhận từ trang đăng nhập Google trên Chrome.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const res = await post("/api/ai/agy/connect/submit", { flow_id: flow.flow_id, code: cleanCode });
      setFlow(res);
    } catch (err) {
      setError(err.message || "Không gửi được mã xác nhận.");
    } finally {
      setBusy(false);
    }
  };

  const cancelFlow = async () => {
    if (activeFlowRef.current) {
      const fid = activeFlowRef.current;
      activeFlowRef.current = null;
      await post("/api/ai/agy/connect/cancel", { flow_id: fid }).catch(() => {});
    }
    close(false);
  };

  const options = chromeSelectOptions(chromeInfo);
  if (step === "form") {
    return html`<form onSubmit=${start}>
      <h2 class="dialog-title">${isPrimary ? "Kết nối Antigravity · Slot 1 (Chỉ đọc phiên chính)" : `Kết nối Antigravity · Slot ${slotRow.slot}`}</h2>
      <p class="dialog-text">
        ${isPrimary
          ? "Slot 1 bị khóa ở chế độ chỉ đọc để theo dõi phiên Antigravity đang đăng nhập trên máy (không chạy đăng nhập/đăng xuất và không làm đổi tài khoản app Antigravity). Hãy dùng Slot 2 trở lên để đăng nhập hoặc theo dõi đồng thời nhiều tài khoản Google khác."
          : "Slot cô lập chạy bằng tài khoản Windows ẩn riêng, không ảnh hưởng phiên chính đang code."}
      </p>
      <label class="field">
        <span class="field-label">Tên hiển thị (ID)</span>
        <input class="input" type="text" required maxLength="32" autofocus value=${id}
          placeholder=${`Google-${slotRow.slot}`} onInput=${(e) => setId(e.currentTarget.value)} />
        <small class="field-hint">1–32 ký tự chữ không dấu, số, - hoặc _. Chỉ hiển thị tên này trên màn hình USB.</small>
      </label>
      ${!isPrimary
        ? html`<label class="field">
            <span class="field-label">Hồ sơ Google Chrome</span>
            <${Select} label="Hồ sơ Google Chrome" value=${chromeChoice} options=${options} onChange=${setChromeChoice} />
            <small class="field-hint">${chromeInfo?.chrome_found ? "Chọn đúng Chrome Profile chứa Gmail bạn muốn theo dõi." : "Chưa thấy chrome.exe tự động; vẫn có thể lấy link để tự mở bằng Chrome."}</small>
          </label>`
        : null}
      ${error ? html`<p class="field-hint error" role="alert">${error}</p>` : null}
      <div class="dialog-actions">
        <button type="button" class="btn" disabled=${busy} onClick=${() => close(false)}>Hủy</button>
        <button type="submit" class="btn btn-primary" disabled=${busy}>${busy ? (isPrimary ? "Đang đọc..." : "Đang mở...") : isPrimary ? "Đọc phiên hiện tại" : "Mở Chrome đăng nhập"}</button>
      </div>
    </form>`;
  }

  return html`<form onSubmit=${submitCode}>
    <h2 class="dialog-title">Đăng nhập trên Chrome · Slot ${slotRow.slot} (${id.trim()})</h2>
    <p class="dialog-text">
      ${flow?.state === "starting"
        ? "Đang lấy liên kết đăng nhập chính thức từ Antigravity CLI..."
        : flow?.state === "verifying"
          ? "Đang xác minh tài khoản và đọc quota thực tế..."
          : flow?.state === "failed"
            ? "Phiên đăng nhập chưa hoàn tất."
            : "Hãy hoàn tất đăng nhập Google trong cửa sổ Chrome vừa mở, sau đó sao chép mã xác nhận (authorization code) dán vào ô bên dưới."}
    </p>
    ${flow?.chrome_error ? html`<p class="field-hint error">${flow.chrome_error}</p>` : null}
    <${CopyableAuthUrl} url=${flow?.auth_url} />
    ${flow?.state === "awaiting_code"
      ? html`<label class="field">
          <span class="field-label">Mã xác nhận từ Chrome</span>
          <input class="input mono" type="text" autofocus required value=${code}
            placeholder="Dán mã xác nhận tại đây..." onInput=${(e) => setCode(e.currentTarget.value)} />
        </label>`
      : null}
    ${error ? html`<p class="field-hint error" role="alert">${error}</p>` : null}
    <div class="dialog-actions">
      <button type="button" class="btn" onClick=${cancelFlow}>Hủy</button>
      ${flow?.state === "failed"
        ? html`<button type="button" class="btn btn-primary" onClick=${() => { setFlow(null); setCode(""); setError(""); setStep("form"); }}>Thử lại</button>`
        : null}
      ${flow?.state === "awaiting_code"
        ? html`<button type="submit" class="btn btn-primary" disabled=${busy}>${busy ? "Đang xác nhận..." : "Xác nhận mã"}</button>`
        : null}
    </div>
  </form>`;
}

function ProviderConnectDialogBody({ close, provider, chromeInfo, onCompleted }) {
  const [step, setStep] = useState("form");
  const [id, setId] = useState("");
  const [chromeChoice, setChromeChoice] = useState("default");
  const [flow, setFlow] = useState(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const activeFlowRef = useRef(null);

  useEffect(() => {
    if (flow?.flow_id && ["starting", "waiting_browser"].includes(flow.state)) {
      activeFlowRef.current = flow.flow_id;
    } else {
      activeFlowRef.current = null;
    }
  }, [flow]);

  useEffect(() => () => {
    if (activeFlowRef.current) {
      post("/api/ai/profile/connect/cancel", { flow_id: activeFlowRef.current }).catch(() => {});
    }
  }, []);

  useEffect(() => {
    if (step !== "flow" || !flow?.flow_id) return undefined;
    if (!["starting", "waiting_browser"].includes(flow.state)) return undefined;
    const timer = setInterval(async () => {
      try {
        const next = await get(`/api/ai/profile/connect/status?flow_id=${encodeURIComponent(flow.flow_id)}`);
        setFlow(next);
        if (next.state === "completed") {
          activeFlowRef.current = null;
          await onCompleted(next);
          close(true);
        } else if (next.state === "failed" || next.state === "cancelled") {
          activeFlowRef.current = null;
          setError(next.error || "Đăng nhập không thành công.");
        }
      } catch (err) {
        setError(err.message || "Không kiểm tra được trạng thái.");
      }
    }, 1000);
    return () => clearInterval(timer);
  }, [step, flow?.flow_id, flow?.state]);

  const start = async (event) => {
    event.preventDefault();
    if (busy) return;
    const cleanId = id.trim();
    if (!VALID_ID.test(cleanId)) {
      setError("ID chỉ gồm 1-32 ký tự chữ không dấu, số, _ hoặc -.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const picked = parseChromeChoice(chromeChoice);
      const res = await post("/api/ai/profile/connect/start", {
        provider,
        id: cleanId,
        mode: picked.mode,
        chrome_profile: picked.chrome_profile,
      });
      setFlow(res);
      setStep("flow");
    } catch (err) {
      setError(err.message || "Không bắt đầu được phiên đăng nhập.");
    } finally {
      setBusy(false);
    }
  };

  const cancelFlow = async () => {
    if (activeFlowRef.current) {
      const fid = activeFlowRef.current;
      activeFlowRef.current = null;
      await post("/api/ai/profile/connect/cancel", { flow_id: fid }).catch(() => {});
    }
    close(false);
  };

  const label = provider === "codex" ? "ChatGPT / Codex" : "Claude Code";
  if (step === "form") {
    return html`<form onSubmit=${start}>
      <h2 class="dialog-title">Kết nối ${label} bằng Chrome</h2>
      <p class="dialog-text">App sẽ tạo thư mục hồ sơ cách ly và mở trang đăng nhập chính thức qua Chrome Profile bạn chọn.</p>
      <label class="field">
        <span class="field-label">Tên hiển thị (ID)</span>
        <input class="input" type="text" required maxLength="32" autofocus value=${id}
          placeholder=${provider === "codex" ? "GPT-Pro-01" : "Claude-Max-01"} onInput=${(e) => setId(e.currentTarget.value)} />
      </label>
      <label class="field">
        <span class="field-label">Hồ sơ Google Chrome</span>
        <${Select} label="Hồ sơ Google Chrome" value=${chromeChoice} options=${chromeSelectOptions(chromeInfo)} onChange=${setChromeChoice} />
      </label>
      ${error ? html`<p class="field-hint error" role="alert">${error}</p>` : null}
      <div class="dialog-actions">
        <button type="button" class="btn" disabled=${busy} onClick=${() => close(false)}>Hủy</button>
        <button type="submit" class="btn btn-primary" disabled=${busy}>${busy ? "Đang mở..." : "Đăng nhập bằng Chrome"}</button>
      </div>
    </form>`;
  }

  return html`<div>
    <h2 class="dialog-title">Đang đăng nhập ${label} (${id.trim()})</h2>
    <p class="dialog-text">
      ${flow?.state === "failed"
        ? "Đăng nhập chưa hoàn tất."
        : "Hoàn tất đăng nhập trên trình duyệt vừa mở; app sẽ tự xác minh email và lưu hồ sơ khi xong."}
    </p>
    ${flow?.chrome_error ? html`<p class="field-hint error">${flow.chrome_error}</p>` : null}
    <${CopyableAuthUrl} url=${flow?.auth_url} />
    ${error ? html`<p class="field-hint error" role="alert">${error}</p>` : null}
    <div class="dialog-actions">
      <button type="button" class="btn" onClick=${cancelFlow}>Hủy</button>
      ${flow?.state === "failed"
        ? html`<button type="button" class="btn btn-primary" onClick=${() => { setFlow(null); setError(""); setStep("form"); }}>Thử lại</button>`
        : null}
    </div>
  </div>`;
}

function AntigravitySlotManager({ agyState, chromeInfo, reload, multiEnabled }) {
  const [busy, setBusy] = useState(false);
  const slots = Array.isArray(agyState?.slots) ? agyState.slots : [];
  const isolatedReady = Boolean(agyState?.isolated_ready);
  const isolatedExeReady = Boolean(agyState?.isolated_exe_ready);
  const provisionedSlots = Array.isArray(agyState?.provisioned_slots) ? agyState.provisioned_slots : [];
  const maxSlot = slots.reduce((m, r) => Math.max(m, Number(r.slot) || 0), 1);
  const nextSlot = maxSlot + 1;
  const pools = [["gemini", "Gemini"], ["third_party", "Claude/GPT"], ["claude", "Claude riêng"]];

  const setupIsolated = async (action, targetSlots = null) => {
    if (busy) return false;
    if (action === "remove") {
      const ok = await confirmDialog({
        title: "Dọn dẹp môi trường cô lập?",
        message: "Thao tác này sẽ xóa các tài khoản Windows ẩn (dh_agy_slot*) và ngắt kết nối các slot cô lập khỏi DH 17.03. Cần xác nhận UAC.",
        confirm: "Dọn dẹp",
        danger: true,
      });
      if (!ok) return false;
    }
    setBusy(true);
    try {
      const payload = action === "setup" && Array.isArray(targetSlots) && targetSlots.length
        ? { action, slots: targetSlots }
        : { action };
      await post("/api/ai/agy/isolated", payload);
      toast(action === "setup" ? "Đã khởi tạo môi trường cô lập." : "Đã dọn dẹp môi trường cô lập.", { kind: "success" });
      await reload();
      return true;
    } catch (err) {
      toastError(err);
      return false;
    } finally {
      setBusy(false);
    }
  };

  const openConnect = async (slotRow) => {
    const isProvisioned = slotRow.slot === 1
      || Boolean(slotRow.provisioned)
      || (isolatedExeReady && provisionedSlots.includes(slotRow.slot));
    if (slotRow.slot > 1 && !isProvisioned) {
      const batch = provisionedSlots.length === 0 && slotRow.slot <= 5 ? [2, 3, 4, 5] : [slotRow.slot];
      const desc = batch.length > 1
        ? `Slot ${slotRow.slot} chưa được khởi tạo môi trường cô lập. Bấm 'Khởi tạo (UAC)' để tạo nhanh các worker ẩn Slot 2–5 và tiếp tục đăng nhập Chrome cho Slot ${slotRow.slot}.`
        : `Slot ${slotRow.slot} chưa được khởi tạo worker Windows ẩn (dh_agy_slot${slotRow.slot}). Bấm 'Khởi tạo (UAC)' để cấp quyền 1 lần và tiếp tục đăng nhập Chrome.`;
      const ok = await confirmDialog({
        title: `Khởi tạo Slot ${slotRow.slot} (1 lần UAC)?`,
        message: desc,
        confirm: "Khởi tạo (UAC)",
      });
      if (!ok) return;
      const done = await setupIsolated("setup", batch);
      if (!done) return;
    }
    await openDialog(
      (close) => html`<${AgyConnectDialogBody}
        close=${close}
        slotRow=${slotRow}
        chromeInfo=${chromeInfo}
        onCompleted=${async (res) => {
          if (!multiEnabled) {
            await saveSettings({ "services.agents.antigravity_multi_usage": true });
          }
          toast(`Đã kết nối Slot ${res.slot} (${res.id}).`, { kind: "success" });
          reload();
        }}
      />`,
      { label: `Kết nối Antigravity Slot ${slotRow.slot}` },
    );
  };

  const rename = async (slotRow) => {
    const nextId = await promptDialog({
      title: `Đổi tên Slot ${slotRow.slot}`,
      label: "Tên hiển thị mới (ID)",
      value: slotRow.id || "",
      hint: "1–32 ký tự chữ không dấu, số, - hoặc _.",
      validate: (v) => VALID_ID.test(v) ? null : "ID không hợp lệ.",
    });
    if (!nextId || nextId === slotRow.id) return;
    try {
      await post("/api/ai/agy/slots/rename", { slot: slotRow.slot, id: nextId });
      toast(`Đã đổi tên Slot ${slotRow.slot} thành ${nextId}.`, { kind: "success" });
      reload();
    } catch (err) {
      toastError(err);
    }
  };

  const disconnect = async (slotRow) => {
    const ok = await confirmDialog({
      title: `Ngắt kết nối Slot ${slotRow.slot} (${slotRow.id})?`,
      message: slotRow.slot === 1
        ? "Gỡ Slot 1 khỏi bảng theo dõi các tài khoản (giữ nguyên phiên agy đang đăng nhập trên máy để không gián đoạn công việc)."
        : "Gỡ Slot này khỏi bảng theo dõi và đăng xuất phiên agy trong slot cô lập.",
      confirm: "Ngắt kết nối",
      danger: true,
    });
    if (!ok) return;
    try {
      await post("/api/ai/agy/slots/disconnect", { slot: slotRow.slot, logout_primary: false });
      toast(`Đã ngắt kết nối Slot ${slotRow.slot}.`, { kind: "success" });
      reload();
    } catch (err) {
      toastError(err);
    }
  };

  return html`<${SettingRow} stacked title="Google AI / Antigravity · Kết nối bằng Chrome (không giới hạn slot)"
    hint="Dùng agy CLI chính thức, không lưu OAuth token trong DH. Slot 1 chỉ đọc phiên chính đang chạy; Slot 2 trở lên chạy cô lập bằng tài khoản Windows ẩn để theo dõi song song nhiều tài khoản.">
    <div class="agents-setup">
      <div class="agents-row">
        <span class="settings-row-status">
          <${Status} tone=${isolatedReady ? "ok" : "warn"}>
            ${isolatedReady
              ? `Môi trường cô lập: Đã sẵn sàng (${provisionedSlots.length ? `Slot ${provisionedSlots.join(", ")}` : "đã cấu hình"})`
              : "Slot 2+ chưa khởi tạo (bấm Kết nối bằng Chrome ở bất kỳ Slot nào hoặc nút dưới để cấp quyền UAC 1 lần)"}
          <//>
        </span>
        <div class="command-row">
          <button type="button" class="btn btn-primary" disabled=${busy} onClick=${() => setupIsolated("setup")}>
            ${busy ? "Đang xử lý..." : isolatedReady ? "Đồng bộ lại môi trường cô lập" : "Khởi tạo môi trường cô lập (1 lần UAC)"}
          </button>
          ${isolatedReady
            ? html`<button type="button" class="btn" disabled=${busy} onClick=${() => setupIsolated("remove")}>Dọn dẹp</button>`
            : null}
        </div>
      </div>
      ${!multiEnabled
        ? html`<div class="agents-row">
            <span class="settings-row-hint">Công tắc 'Google AI: theo dõi nhiều hồ sơ' đang tắt (sẽ tự bật khi bạn kết nối slot).</span>
            <div class="command-row">
              <button type="button" class="btn" onClick=${() => saveSettings({ "services.agents.antigravity_multi_usage": true }).then(reload)}>Bật theo dõi nhiều hồ sơ ngay</button>
            </div>
          </div>`
        : null}
      ${slots.map((row) => {
        const connected = Boolean(row.id);
        const isRelay = row.source === "relay";
        const tone = row.status === "current" ? "ok" : ["waiting", "off", "empty"].includes(row.status) ? "off" : "warn";
        return html`<div class="agents-row" key=${row.slot} data-agy-slot=${row.slot}>
          <span class="settings-row-status">
            <strong>${row.slot}. ${row.id || "Chưa kết nối"}</strong>
            ${` · ${row.slot === 1 ? "Phiên chính (chỉ đọc)" : "Cô lập"}`}
            ${row.email_masked ? ` · ${row.email_masked}` : ""}
            ${isRelay ? " · Relay cũ" : ""}
          </span>
          <div><${Status} tone=${tone}>${row.status || "empty"}<//></div>
          ${row.slot === 1 && connected && row.status === "signed_out"
            ? html`<span class="settings-row-hint">Phiên Antigravity hiện tại trên máy đã đổi sang tài khoản khác hoặc đã đăng xuất. Bấm 'Đồng bộ lại phiên hiện tại' để cập nhật Slot 1, hoặc dùng Slot 2+ bên dưới để theo dõi song song nhiều tài khoản.</span>`
            : null}
          ${connected && multiEnabled
            ? html`<div style="display:flex;flex-direction:column;gap:2px;margin-top:4px">
                ${pools.map(([key, label]) => html`<span class="settings-row-hint" key=${key}>${label}: 5h ${quotaText(row[`${key}.five_hour`])} (${resetText(row[`${key}.five_hour_reset`])}) · 7d ${quotaText(row[`${key}.week`])} (${resetText(row[`${key}.week_reset`])})</span>`)}
              </div>`
            : null}
          <div class="command-row">
            <button type="button" class="btn btn-primary" disabled=${busy} onClick=${() => openConnect(row)}>
              ${row.slot === 1
                ? (connected && !isRelay ? "Đồng bộ lại phiên hiện tại" : "Đọc phiên hiện tại")
                : (connected && !isRelay ? "Đăng nhập lại (Chrome)" : "Kết nối bằng Chrome")}
            </button>
            ${connected && !isRelay ? html`<button type="button" class="btn" onClick=${() => rename(row)}>Đổi tên</button>` : null}
            ${connected && !isRelay ? html`<button type="button" class="btn" onClick=${() => disconnect(row)}>Ngắt kết nối</button>` : null}
          </div>
        </div>`;
      })}
      <div class="command-row">
        <button type="button" class="btn btn-primary" disabled=${busy} onClick=${() => openConnect({ slot: nextSlot, id: "", chrome_profile: "default", provisioned: isolatedExeReady && provisionedSlots.includes(nextSlot) })}>
          + Thêm tài khoản Google AI (Slot ${nextSlot})
        </button>
      </div>
    </div>
  <//>`;
}

function ProfileEditor({ provider, options, chromeInfo }) {
  const list = Array.isArray(options[`${provider}_profiles`]) ? options[`${provider}_profiles`] : [];
  const active = options[`${provider}_active_profile`] || "";
  const [draft, setDraft] = useState({ id: "", folder: "", email: "" });
  const [editing, setEditing] = useState(null);
  const [manualOpen, setManualOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const setField = (key, val) => setDraft((old) => ({ ...old, [key]: val }));
  const clear = () => { setDraft({ id: "", folder: "", email: "" }); setEditing(null); setError(""); };
  const write = async (next, selected, enableMulti = true) => {
    setBusy(true);
    try {
      const changes = { [`services.agents.${provider}_profiles`]: next, [`services.agents.${provider}_active_profile`]: selected };
      if (enableMulti) { changes["services.agents.multi_profile_usage"] = true; changes[`services.agents.${provider}_usage`] = true; }
      const ok = await saveSettings(changes);
      if (!ok) setError("Không lưu được cấu hình. Kiểm tra thông báo lỗi.");
      return ok;
    } finally { setBusy(false); }
  };
  const connectChrome = async () => {
    if (busy) return;
    await openDialog(
      (close) => html`<${ProviderConnectDialogBody}
        close=${close}
        provider=${provider}
        chromeInfo=${chromeInfo}
        onCompleted=${async (res) => {
          const next = [...list, `${res.id} | ${res.folder} | ${res.email}`];
          const selected = active || res.id;
          if (await write(next, selected, true)) {
            toast(`Đã kết nối ${res.id} (${res.email}).`, { kind: "success" });
          }
        }}
      />`,
      { label: `Kết nối ${provider} bằng Chrome` },
    );
  };
  const submit = async (event) => {
    event.preventDefault();
    if (busy) return;
    const id = draft.id.trim(), folder = draft.folder.trim(), email = draft.email.trim();
    if (!validProfile(id, folder, email)) { setError("ID chỉ gồm chữ không dấu, số, _ hoặc -; thư mục phải là đường dẫn tuyệt đối trên ổ đĩa; email phải hợp lệ."); return; }
    const others = list.filter((entry) => entry !== editing);
    const folderKey = (v) => fold(v).replaceAll("/", "\\").replace(/\\+$/, "");
    if (others.some((entry) => { const [a,b,c] = parseEntry(entry); return fold(a) === fold(id) || folderKey(b) === folderKey(folder) || fold(c) === fold(email); })) { setError("ID, thư mục và email phải riêng biệt."); return; }
    const next = list.slice();
    if (editing !== null) { const at = next.indexOf(editing); if (at < 0) { setError("Hồ sơ đã thay đổi; mở lại để sửa."); return; } next[at] = `${id} | ${folder} | ${email}`; }
    else next.push(`${id} | ${folder} | ${email}`);
    const selected = !next.some((entry) => fold(parseEntry(entry)[0]) === fold(active)) ? id : active;
    if (await write(next, selected)) clear();
  };
  const remove = async (entry) => {
    if (busy) return;
    const next = list.filter((v) => v !== entry);
    const selected = next.some((v) => fold(parseEntry(v)[0]) === fold(active)) ? active : parseEntry(next[0])[0] || "";
    if (await write(next, selected, false)) clear();
  };
  return html`<${SettingRow} stacked title=${provider === "codex" ? "Tài khoản ChatGPT / Codex" : "Tài khoản Claude Code"} hint="Mỗi tài khoản dùng thư mục đăng nhập riêng. Màn hình chỉ hiển thị ID, không hiển thị email.">
    <div class="agents-setup">
      ${list.map((entry) => { const [id, folder, email] = parseEntry(entry); return html`<div class="agents-row" key=${entry}>
        <strong>${id || "Hồ sơ không hợp lệ"}${fold(id) === fold(active) ? " · Đang chọn" : ""}</strong>
        <span class="settings-row-hint">${email || "—"} · ${folder || "—"}</span>
        <div class="command-row">
          <button class="btn" type="button" disabled=${busy || fold(id) === fold(active)} onClick=${() => write(list, id, false)}>Chọn</button>
          <button class="btn" type="button" disabled=${busy} onClick=${() => { setEditing(entry); setManualOpen(true); setDraft({id: id || "", folder: folder || "", email: email || ""}); setError(""); }}>Sửa</button>
          <button class="btn" type="button" disabled=${busy} onClick=${() => remove(entry)}>Xóa hồ sơ</button>
        </div>
      </div>`; })}
      <div class="command-row">
        <button class="btn btn-primary" type="button" disabled=${busy} onClick=${connectChrome}>
          Kết nối bằng Chrome (đang có ${list.length})
        </button>
        <button class="btn" type="button" onClick=${() => setManualOpen((v) => !v)}>
          ${manualOpen || editing !== null ? "Ẩn nhập thủ công" : "Nhập thư mục thủ công"}
        </button>
      </div>
      ${manualOpen || editing !== null
        ? html`<form class="agents-row" onSubmit=${submit}>
            <label>Tên hiển thị (ID)<input class="input" value=${draft.id} required maxLength="32" placeholder="codex-01" onInput=${(e) => setField("id", e.currentTarget.value)} /></label>
            <label>Thư mục cấu hình CLI<input class="input" value=${draft.folder} required placeholder=${"C:\\AI-Profiles\\account-01"} onInput=${(e) => setField("folder", e.currentTarget.value)} /></label>
            <label>Email đã đăng nhập<input class="input" type="email" value=${draft.email} required onInput=${(e) => setField("email", e.currentTarget.value)} /></label>
            ${error ? html`<span class="settings-row-hint" role="alert">${error}</span>` : null}
            <div class="command-row"><button class="btn btn-primary" disabled=${busy} type="submit">${editing === null ? "Thêm tài khoản" : "Lưu thay đổi"}</button>
            ${editing !== null ? html`<button type="button" class="btn" disabled=${busy} onClick=${clear}>Hủy</button>` : null}</div>
            <span class="settings-row-hint">${list.length} hồ sơ. Không nhập mật khẩu hoặc token vào đây. Xóa hồ sơ không xóa thư mục hay đăng xuất CLI.</span>
          </form>`
        : null}
    </div>
  <//>`;
}
export function AccountManager() {
  const config = useConfig();
  const options = config?.services?.options?.agents || {};
  const [setupInfo, setSetupInfo] = useState(null);
  const [chromeInfo, setChromeInfo] = useState({ chrome_found: false, profiles: [] });
  const reload = () => get("/api/ai/setup").then(setSetupInfo).catch(() => {});
  useEffect(() => {
    reload();
    get("/api/ai/chrome-profiles").then(setChromeInfo).catch(() => {});
  }, []);
  usePolling(reload, 5000);
  return html`<div class="agents-setup">
    <${SettingRow} title="Theo dõi đồng thời nhiều tài khoản" hint="Bật để cập nhật quota riêng cho từng hồ sơ (không giới hạn số tài khoản). Theme DH 17.03 - All Accounts 13 hiển thị 4 Codex, 4 Claude và 5 Google AI; bạn có thể tùy biến thêm slot trong Thiết kế.">
      <${Toggle} label="Theo dõi nhiều tài khoản" checked=${options.multi_profile_usage === true} onChange=${(on) => saveSettings({ "services.agents.multi_profile_usage": on })} />
    <//>
    <${ProfileEditor} provider="codex" options=${options} chromeInfo=${chromeInfo} />
    <${ProfileEditor} provider="claude" options=${options} chromeInfo=${chromeInfo} />
    <${AntigravitySlotManager} agyState=${setupInfo?.antigravity} chromeInfo=${chromeInfo} reload=${reload} multiEnabled=${options.antigravity_multi_usage === true} />
  </div>`;
}
