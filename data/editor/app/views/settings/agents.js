// Settings → Game mode and more → AI activity, below the service: whether Claude Code and Codex are there
// and set up (their hooks, and Claude Code's status line), with Set up and Remove. Setting up
// shows first what Libre Panel adds to their settings file (/api/ai/setup, agents.py), keeps a
// copy of the file, and takes out again only what it added. Only the agents on this PC count.

import { get, post } from "../../core/api.js";
import { saveSettings, useConfig } from "../../core/settings.js";
import { t } from "../../core/i18n.js";
import { html, useEffect, useState } from "../../lib/preact.js";
import { Toggle } from "../../ui/controls.js";
import { openDialog } from "../../ui/dialog.js";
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
const MAX_PROFILES = 4;
const parseEntry = (entry) => typeof entry === "string" ? entry.split("|").map((v) => v.trim()) : [];
const fold = (v) => String(v ?? "").toLowerCase();
const validProfile = (id, folder, email) => /^[a-z0-9_-]{1,32}$/i.test(id)
  && /^[a-z]:[\\/]/i.test(folder) && folder.length <= 1024 && !/[|\x00-\x1f]/.test(folder)
  && email.length <= 254 && /^[^\s|@]+@[^\s|@]+$/.test(email);
function ProfileEditor({ provider, options }) {
  const list = Array.isArray(options[`${provider}_profiles`]) ? options[`${provider}_profiles`] : [];
  const active = options[`${provider}_active_profile`] || "";
  const [draft, setDraft] = useState({ id: "", folder: "", email: "" });
  const [editing, setEditing] = useState(null);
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
  const submit = async (event) => {
    event.preventDefault();
    if (busy) return;
    const id = draft.id.trim(), folder = draft.folder.trim(), email = draft.email.trim();
    if (!validProfile(id, folder, email)) { setError("ID chỉ gồm chữ không dấu, số, _ hoặc -; thư mục phải là đường dẫn tuyệt đối trên ổ đĩa; email phải hợp lệ."); return; }
    const others = list.filter((entry) => entry !== editing);
    if (others.length >= MAX_PROFILES) { setError("Tối đa 4 tài khoản mỗi nhà cung cấp trong chế độ đồng thời."); return; }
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
          <button class="btn" type="button" disabled=${busy} onClick=${() => { setEditing(entry); setDraft({id: id || "", folder: folder || "", email: email || ""}); setError(""); }}>Sửa</button>
          <button class="btn" type="button" disabled=${busy} onClick=${() => remove(entry)}>Xóa hồ sơ</button>
        </div>
      </div>`; })}
      <form class="agents-row" onSubmit=${submit}>
        <label>Tên hiển thị (ID)<input class="input" value=${draft.id} required maxLength="32" placeholder="codex-01" onInput=${(e) => setField("id", e.currentTarget.value)} /></label>
        <label>Thư mục cấu hình CLI<input class="input" value=${draft.folder} required placeholder=${"C:\\AI-Profiles\\account-01"} onInput=${(e) => setField("folder", e.currentTarget.value)} /></label>
        <label>Email đã đăng nhập<input class="input" type="email" value=${draft.email} required onInput=${(e) => setField("email", e.currentTarget.value)} /></label>
        ${error ? html`<span class="settings-row-hint" role="alert">${error}</span>` : null}
        <div class="command-row"><button class="btn btn-primary" disabled=${busy || (editing === null && list.length >= MAX_PROFILES)} type="submit">${editing === null ? "Thêm tài khoản" : "Lưu thay đổi"}</button>
        ${editing !== null ? html`<button type="button" class="btn" disabled=${busy} onClick=${clear}>Hủy</button>` : null}</div>
        <span class="settings-row-hint">${list.length}/${MAX_PROFILES} hồ sơ. Đăng nhập CLI riêng trước; không nhập mật khẩu hoặc token vào đây. Xóa hồ sơ không xóa thư mục hay đăng xuất CLI.</span>
      </form>
    </div>
  <//>`;
}
export function AccountManager() {
  const config = useConfig();
  const options = config?.services?.options?.agents || {};
  return html`<div class="agents-setup">
    <${SettingRow} title="Theo dõi đồng thời nhiều tài khoản" hint="Bật để cập nhật quota riêng cho từng hồ sơ. Theme DH 17.03 - Multi Accounts hiển thị 4 Codex và 4 Claude cùng lúc.">
      <${Toggle} label="Theo dõi nhiều tài khoản" checked=${options.multi_profile_usage === true} onChange=${(on) => saveSettings({ "services.agents.multi_profile_usage": on })} />
    <//>
    <${ProfileEditor} provider="codex" options=${options} />
    <${ProfileEditor} provider="claude" options=${options} />
    <${SettingRow} title="Google AI / Antigravity" hint="Hiện chỉ đọc phiên agy đang đăng nhập. Không tự chuyển tài khoản hoặc lưu token; quota Google không gán cho Codex/Claude độc lập." />
  </div>`;
}
