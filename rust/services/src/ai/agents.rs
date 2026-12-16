//! What the AI coding agents on this PC do: Claude Code and Codex (libre_panel/agents.py), and
//! a model server of one's own beside them (llama.cpp's, Ollama: agents_local.rs).
//!
//! Three ways in, all on this computer; no account and none of their keys is read:
//!
//! - **Hooks**: each event of theirs (a prompt sent, a tool used, a question to you, the
//!   answer done) runs a command that posts it to `/api/ai/hook`.
//! - **Claude Code's status line**: what it would show below the prompt is posted to
//!   `/api/ai/status`, which answers with the line it then shows.
//! - **In the background**: the plan's usage asked of the programs themselves
//!   (agents_usage.rs).
//!
//! This is the board all of them write to and the readings `ai.<agent>.*` it gives.

use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use indexmap::IndexMap;
use lp_py::datetime::{DateTime, Iso};
use lp_py::{Dict, Value};
use sha2::{Digest, Sha256};

pub const AGENTS: [&str; 2] = ["claude", "codex"];
/// the model server (agents_local.rs): an agent of the board, asked rather than heard from
pub const LOCAL: &str = "local";
pub const STATES: [&str; 4] = ["working", "waiting", "idle", "off"];
/// of what a session is called, on the one line a theme has for it
pub const MAX_TASK: usize = 120;

/// Hook events and what they say of a session (Claude Code's names; Codex uses the same).
const WORKING: [&str; 10] = [
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PostToolBatch",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
    "TaskCreated",
];
const IDLE: [&str; 3] = ["SessionStart", "Stop", "StopFailure"];
const WAITING_NOTICES: [&str; 4] = [
    "permission_prompt",
    "elicitation_dialog",
    "elicitation_url_dialog",
    "agent_needs_input",
];
pub const HOOK_EVENTS: [&str; 10] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PermissionRequest",
    "Notification",
    "PreCompact",
    "Stop",
    "StopFailure",
    "SessionEnd",
];
pub const CODEX_HOOK_EVENTS: [&str; 7] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PermissionRequest",
    "PreCompact",
    "Stop",
];

/// working without a word for so long: taken as idle (a closed window)
const WORKING_STALE_S: f64 = 15.0 * 60.0;
const WAITING_STALE_S: f64 = 2.0 * 3600.0;
/// a session that said nothing for so long is over
const SESSION_GONE_S: f64 = 6.0 * 3600.0;
pub const FIVE_HOUR: &str = "five_hour";
pub const WEEK: &str = "week";
/// A plan reading is never current after five minutes, even without a reset time.
const QUOTA_MAX_AGE_S: f64 = 300.0;
/// sessions a theme can list one by one (ai.<agent>.s1 ... .s3)
const LISTED: usize = 3;

fn rank(state: &str) -> i64 {
    match state {
        "waiting" => 3,
        "working" => 2,
        _ => 1,
    }
}

/// The first `count` characters of a text.
fn head(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}

/// `str(value or "")`.
fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(value) if value.truthy() => value.str(),
        _ => String::new(),
    }
}

/// A table's entry where it is a table itself, else an empty one.
fn table<'a>(data: &'a Dict, key: &str) -> Option<&'a Dict> {
    data.get(key).and_then(Value::as_dict)
}

fn entry<'a>(data: Option<&'a Dict>, key: &str) -> Option<&'a Value> {
    data.and_then(|data| data.get(key))
}

/// A short name for a session id (the id itself is not kept).
pub fn session(value: Option<&Value>) -> String {
    let text = text_of(value);
    if text.is_empty() {
        return "-".into();
    }
    let digest = Sha256::digest(text.as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    hex[..12].to_string()
}

/// What a session is called, where it carries a name; never what was asked of it.
pub fn task(data: &Dict) -> String {
    let Some(Value::Str(value)) = data.get("session_title") else {
        return String::new();
    };
    let words: Vec<&str> = value
        .split(lp_py::isspace)
        .filter(|word| !word.is_empty())
        .collect();
    head(&words.join(" "), MAX_TASK) // one line: a theme has no more room
}

pub fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int(_) => value?.to_f64(),
        Value::Float(f) => Some(*f),
        Value::Str(text) => lp_py::float_of_str(text),
        _ => None,
    }
}

pub fn percent(value: Option<&Value>) -> Option<f64> {
    number(value).filter(|found| (0.0..=100.0).contains(found))
}

/// A moment as seconds since 1970: a number, or an ISO 8601 text.
pub fn epoch(value: Option<&Value>) -> Option<f64> {
    if let Some(found) = number(value) {
        return Some(if found > 1e11 { found / 1000.0 } else { found }); // (milliseconds)
    }
    let Some(Value::Str(text)) = value else {
        return None;
    };
    if text.is_empty() {
        return None;
    }
    match lp_py::datetime::fromisoformat(&text.replace('Z', "+00:00")) {
        Iso::Naive(moment) => lp_py::zones::timestamp(lp_py::zones::local()?, &moment, false),
        Iso::Aware(moment, seconds, micros) => {
            let since = moment.since(&DateTime::date(1970, 1, 1)) - seconds * 1_000_000 - micros;
            Some(lp_py::true_div(i128::from(since), 1_000_000))
        }
        Iso::Invalid => None,
    }
}

/// The day of a moment on this computer (ISO), "" where Python would not know it.
fn day_of(now: f64) -> String {
    lp_py::zones::local()
        .and_then(|zone| lp_py::zones::fromtimestamp(zone, now))
        .map(|(wall, _)| format!("{:04}-{:02}-{:02}", wall.year, wall.month, wall.day))
        .unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub state: String,
    pub changed: f64,
    pub seen: f64,
    pub tool: String,
    pub task: String,
    /// what its status line last said it cost so far ($)
    pub cost: Option<f64>,
}

impl Session {
    fn new(changed: f64) -> Session {
        Session {
            state: "idle".into(),
            changed,
            seen: 0.0,
            tool: String::new(),
            task: String::new(),
            cost: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Quota {
    /// percent
    pub used: f64,
    /// when, seconds since 1970
    pub resets: Option<f64>,
    /// when it was read
    pub seen: f64,
    pub source: String,
}

impl Quota {
    fn current(&self, now: f64) -> bool {
        let age = now - self.seen;
        (0.0..QUOTA_MAX_AGE_S).contains(&age)
            && (0.0..=100.0).contains(&self.used)
            && self.resets.is_none_or(|reset| reset.is_finite() && reset > now)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Agent {
    pub sessions: IndexMap<String, Session>,
    pub model: String,
    pub context: Option<f64>,
    pub cost: Option<f64>,
    pub quotas: IndexMap<String, Quota>,
    pub tokens_today: Option<f64>,
    pub tokens_week: Option<f64>,
    pub usage_error: String,
    /// why, for Settings: UsageError's (missing, old, signed_out ...)
    pub usage_reason: String,
    /// the program's version where it is too old ("old")
    pub usage_version: String,
    /// when it last said something (a hook, its status line); 0: never
    pub heard: f64,
    /// what that was (the hook's event, "statusLine")
    pub heard_what: String,
    /// $ of all its sessions today, by their status lines
    pub cost_today: Option<f64>,
    /// the day cost_today is of (ISO date)
    pub cost_day: String,
    /// the model server's slots: the task each worked on when it was asked last, and how many
    /// of its tokens are counted already (LOCAL)
    pub counted: IndexMap<String, (i64, f64)>,
    /// the day tokens_today is of (LOCAL; ISO date)
    pub tokens_day: String,
    /// which server it is ("llama.cpp", "Ollama"; LOCAL)
    pub server: String,
}

/// Where the plan's usage last came from, for Settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Usage {
    /// "status": its status line; "background": asked in the background; "": none yet
    pub source: String,
    /// how many seconds ago (None: never)
    pub ago: Option<f64>,
    pub error: String,
    pub reason: String,
    pub version: String,
}

// Scoped account readings never share an Agent's quota cache with another profile.
struct ProfileUsage {
    provider: &'static str,
    profile: crate::agents_usage::CodexProfile,
    quotas: IndexMap<String, Quota>,
    error: String,
}

impl ProfileUsage {
    fn new(provider: &'static str, profile: crate::agents_usage::CodexProfile) -> Self {
        Self { provider, profile, quotas: IndexMap::new(), error: String::new() }
    }
    fn fields(&self, now: f64) -> Dict {
        let mut fields = Dict::default();
        fields.insert("id".into(), Value::Str(self.profile.id.clone()));
        let current = self.quotas.values().any(|q| q.current(now));
        let status = if !self.error.is_empty() { self.error.as_str() }
            else if current { "current" } else if self.quotas.is_empty() { "waiting" } else { "stale" };
        fields.insert("status".into(), Value::Str(status.into()));
        for window in [FIVE_HOUR, WEEK] {
            let q = self.quotas.get(window).filter(|q| q.current(now));
            fields.insert(window.into(), q.map_or(Value::None, |q| Value::Float(q.used)));
            fields.insert(format!("{window}_reset"), q.and_then(|q| q.resets).map_or(Value::None, |r| Value::Float(r - now)));
            fields.insert(format!("{window}_age"), q.map_or(Value::None, |q| Value::Float(now - q.seen)));
        }
        fields
    }
}

#[derive(Default)]
struct Known {
    agents: IndexMap<&'static str, Agent>,
    // Provider-only legacy hooks are never attributed to an explicit Codex profile.
    scoped_codex: bool,
    scoped_claude: bool,
    profiles: Vec<ProfileUsage>,
    max_profile_slots: [usize; 2],
    agy_quotas: IndexMap<String, Quota>,
    agy_seen: bool,
    agy_error: String,
    /// lines for the log: the first word of an agent
    notes: Vec<String>,
}

type Clock = Box<dyn Fn() -> f64 + Send + Sync>;

/// What is known of each agent, from every way in; thread-safe.
pub struct Board {
    clock: Clock,
    known: Mutex<Known>,
    // A restart invalidates old worker replies even if the manager timed out stopping it.
    generation: Mutex<u64>,
    changed: (Mutex<bool>, Condvar),
}

fn system_time() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64())
}

impl Default for Board {
    fn default() -> Board {
        Board::new(Box::new(system_time))
    }
}

/// The agent's sessions, each with its state as it stands (one that went stale taken as
/// idle): waiting for you before working before idle, and of the same state the one that
/// came to it last first. Sessions long gone are dropped on the way.
fn ranked(agent: &mut Agent, now: f64) -> Vec<Session> {
    agent
        .sessions
        .retain(|_, session| now - session.seen <= SESSION_GONE_S || (now - session.seen).is_nan());
    let mut found: Vec<Session> = agent
        .sessions
        .values()
        .map(|session| {
            let quiet = now - session.seen;
            let stale = (session.state == "working" && quiet > WORKING_STALE_S)
                || (session.state == "waiting" && quiet > WAITING_STALE_S);
            Session {
                state: if stale {
                    "idle".into()
                } else {
                    session.state.clone()
                },
                ..session.clone()
            }
        })
        .collect();
    found.sort_by(|a, b| {
        (rank(&b.state).cmp(&rank(&a.state))).then(
            (-a.changed)
                .partial_cmp(&-b.changed)
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    found
}

/// What a session cost since its last status line, added to the day's: all of it the first
/// time, and from midnight on what it costs after it.
fn spent(known: &mut Agent, key: &str, cost: f64, now: f64) {
    let day = day_of(now);
    if known.cost_day != day {
        known.cost_day = day;
        known.cost_today = Some(0.0);
    }
    let session = known
        .sessions
        .entry(key.to_string())
        .or_insert_with(|| Session::new(now));
    let grew = match session.cost {
        Some(before) if cost >= before => cost - before,
        _ => cost,
    };
    session.cost = Some(cost);
    known.cost_today = Some(known.cost_today.unwrap_or(0.0) + grew);
}

fn fixed(value: f64) -> String {
    lp_py::format::format(&Value::Float(value), ".0f").unwrap_or_default()
}

/// The line Claude Code shows: the model, the context, the plan's usage.
fn line(known: &Agent, now: f64) -> String {
    let mut parts = Vec::new();
    if !known.model.is_empty() {
        parts.push(known.model.clone());
    }
    if let Some(context) = known.context {
        parts.push(format!("ctx {}%", fixed(context)));
    }
    for (window, label) in [(FIVE_HOUR, "5h"), (WEEK, "7d")] {
        if let Some(quota) = known.quotas.get(window) {
            if quota.current(now) {
                parts.push(format!("{label} {}%", fixed(quota.used)));
            }
        }
    }
    parts.join(" · ")
}

impl Board {
    pub fn new(clock: Clock) -> Board {
        let mut known = Known::default();
        for name in AGENTS.into_iter().chain([LOCAL]) {
            known.agents.insert(name, Agent::default());
        }
        Board {
            clock,
            known: Mutex::new(known),
            generation: Mutex::new(0),
            changed: (Mutex::new(false), Condvar::new()),
        }
    }

    fn with<T>(
        &self,
        agent: &str,
        act: impl FnOnce(&mut Agent, &mut Vec<String>) -> T,
    ) -> Option<T> {
        let mut known = self.known.lock().ok()?;
        let Known { agents, notes, .. } = &mut *known;
        Some(act(agents.get_mut(agent)?, notes))
    }

    fn with_hook<T>(&self, agent: &str, act: impl FnOnce(&mut Agent, &mut Vec<String>) -> T) -> Option<T> {
        let mut known = self.known.lock().ok()?;
        if (agent == "codex" && known.scoped_codex) || (agent == "claude" && known.scoped_claude) { return None; }
        let Known { agents, notes, .. } = &mut *known;
        Some(act(agents.get_mut(agent)?, notes))
    }

    pub fn begin_polling(&self, scoped_codex: bool, scoped_claude: bool) -> u64 {
        let mut generation = self.generation.lock().expect("AI polling generation lock");
        *generation = generation.wrapping_add(1);
        if let Ok(mut known) = self.known.lock() {
            known.scoped_codex = scoped_codex;
            known.scoped_claude = scoped_claude;
            // Reset both providers on restart, including tokens, sessions and errors.
            for agent in AGENTS { known.agents.insert(agent, Agent::default()); }
            known.notes.clear();
            known.profiles.clear();
            known.agy_quotas.clear();
            known.agy_seen = false;
            known.agy_error.clear();
        }
        self.set_changed();
        *generation
    }

    pub fn if_current(&self, expected: u64, action: impl FnOnce()) -> bool {
        let Ok(generation) = self.generation.lock() else { return false; };
        if *generation != expected { return false; }
        action();
        true
    }

    pub fn end_polling(&self, expected: u64) {
        let Ok(mut generation) = self.generation.lock() else { return; };
        if *generation != expected { return; }
        *generation = generation.wrapping_add(1);
        if let Ok(mut known) = self.known.lock() {
            for agent in AGENTS { known.agents.insert(agent, Agent::default()); }
            known.notes.clear();
            known.profiles.clear();
            known.agy_quotas.clear();
            known.agy_seen = false;
            known.agy_error.clear();
        }
        self.set_changed();
    }

    /// Initialize empty account caches for the new service generation.
    pub fn register_profiles(&self, generation: u64, plans: &[Result<Vec<crate::agents_usage::CodexProfile>, String>; 2]) {
        self.if_current(generation, || {
            if let Ok(mut known) = self.known.lock() {
                known.profiles = AGENTS.into_iter().zip(plans).flat_map(|(provider, plan)| {
                    plan.as_ref().ok().into_iter().flatten().cloned().map(move |profile| ProfileUsage::new(provider, profile))
                }).collect();
            }
        });
    }

    /// Called only under the current generation guard. An error invalidates just this account.
    pub fn profile_result(&self, provider: &str, profile: &crate::agents_usage::CodexProfile, result: Result<crate::agents_usage::Quotas, &str>) {
        let now = (self.clock)();
        if let Ok(mut known) = self.known.lock() {
            if let Some(row) = known.profiles.iter_mut().find(|row| row.provider == provider && &row.profile == profile) {
                row.quotas.clear();
                row.error.clear();
                match result {
                    Ok(quotas) => for (window, (used, resets)) in quotas {
                        let quota = Quota { used, resets, seen: now, source: "background".into() };
                        if quota.current(now) { row.quotas.insert(window.into(), quota); }
                    },
                    Err(reason) => row.error = if reason.is_empty() { "error".into() } else { reason.into() },
                }
            }
        }
        self.set_changed();
    }

    /// Settings must match the full configured plan, not just an ID reused after a reconfiguration.
    pub fn profile_rows(&self, provider: &str, expected: &[crate::agents_usage::CodexProfile]) -> Vec<Dict> {
        let now = (self.clock)();
        let Ok(known) = self.known.lock() else { return Vec::new(); };
        let rows: Vec<_> = known.profiles.iter().filter(|row| row.provider == provider).collect();
        if rows.len() != expected.len() || !rows.iter().zip(expected).all(|(row, profile)| &row.profile == profile) {
            return Vec::new();
        }
        rows.into_iter().map(|row| row.fields(now)).collect()
    }

    /// Stable named sensor keys, never paths, account emails, or credentials.
    pub fn profile_readings(&self) -> Vec<(String, Value)> {
        let now = (self.clock)();
        let Ok(known) = self.known.lock() else { return Vec::new(); };
        known.profiles.iter().flat_map(|row| {
            let prefix = format!("ai.{}.profiles.{}", row.provider, row.profile.id);
            row.fields(now).into_iter().map(move |(field, value)| (format!("{prefix}.{field}"), value))
        }).collect()
    }

    /// Ordered display slots for a multi-account theme. The selected profile is first.
    /// Empty slots are explicitly cleared on each publish, including after account removal.
    /// The actual identity and quota remain in the original account-scoped caches.
    pub fn profile_slot_readings(&self) -> Vec<(String, Value)> {
        let now = (self.clock)();
        let Ok(mut known) = self.known.lock() else { return Vec::new(); };
        let mut out = Vec::new();
        for (idx, provider) in AGENTS.into_iter().enumerate() {
            let matching: Vec<Dict> = known
                .profiles
                .iter()
                .filter(|row| row.provider == provider)
                .map(|row| row.fields(now))
                .collect();
            let current_len = matching.len();
            let slot_count = current_len.max(known.max_profile_slots[idx]).max(4);
            known.max_profile_slots[idx] = current_len.max(4);
            let mut rows = matching.into_iter();
            for slot in 1..=slot_count {
                let fields = rows.next().unwrap_or_default();
                for field in [
                    "id",
                    "status",
                    FIVE_HOUR,
                    WEEK,
                    "five_hour_reset",
                    "week_reset",
                    "five_hour_age",
                    "week_age",
                ] {
                    let value = fields.get(field).cloned().unwrap_or(Value::None);
                    out.push((format!("ai.{provider}.slots.{slot}.{field}"), value));
                }
            }
        }
        out
    }

    /// Replace the current local Antigravity CLI snapshot. Only called under the
    /// generation guard. Never attribute these pools to a standalone agent/profile.
    pub fn agy_result(&self, result: Result<crate::agents_usage::Quotas, &str>) {
        let now = (self.clock)();
        if let Ok(mut known) = self.known.lock() {
            known.agy_quotas.clear();
            known.agy_error.clear();
            known.agy_seen = true;
            match result {
                Ok(quotas) => for (key, (used, resets)) in quotas {
                    let quota = Quota { used, resets, seen: now, source: "background".into() };
                    if quota.current(now) { known.agy_quotas.insert(key.into(), quota); }
                },
                Err(reason) => known.agy_error = if reason.is_empty() { "error".into() } else { reason.into() },
            }
        }
        self.set_changed();
    }

    /// Fixed named sensor fields and Settings data, with no account or raw CLI payload.
    pub fn agy_fields(&self, enabled: bool) -> Dict {
        let now = (self.clock)();
        let Ok(known) = self.known.lock() else { return Dict::default(); };
        let current = enabled && known.agy_quotas.values().any(|q| q.current(now));
        let status = if !enabled { "off" } else if !known.agy_error.is_empty() { known.agy_error.as_str() }
            else if current { "current" } else if known.agy_seen { "stale" } else { "waiting" };
        let mut fields = Dict::default();
        fields.insert("status".into(), Value::Str(status.into()));
        for (_, key, _) in crate::agents_usage::AGY_WINDOWS {
            let q = if enabled { known.agy_quotas.get(key).filter(|q| q.current(now)) } else { None };
            fields.insert(key.into(), q.map_or(Value::None, |q| Value::Float(q.used)));
            fields.insert(format!("{key}_reset"), q.and_then(|q| q.resets).map_or(Value::None, |r| Value::Float(r - now)));
            fields.insert(format!("{key}_age"), q.map_or(Value::None, |q| Value::Float(now - q.seen)));
        }
        fields
    }

    /// Ends a wait at once (the service stops).
    pub fn wake(&self) {
        self.set_changed();
    }

    fn set_changed(&self) {
        if let Ok(mut changed) = self.changed.0.lock() {
            *changed = true;
            self.changed.1.notify_all();
        }
    }

    /// Forgets that something changed, then waits until something does, `seconds` at most.
    pub fn wait_changed(&self, seconds: f64) {
        let Ok(mut changed) = self.changed.0.lock() else {
            return;
        };
        *changed = false;
        let wait = Duration::from_secs_f64(seconds.max(0.0));
        let _ = self
            .changed
            .1
            .wait_timeout_while(changed, wait, |changed| !*changed);
    }

    /// Lines for the log since the last call.
    pub fn notes(&self) -> Vec<String> {
        self.known
            .lock()
            .map(|mut known| std::mem::take(&mut known.notes))
            .unwrap_or_default()
    }

    // -- in ----------------------------------------------------------------------------------

    /// One hook event (its JSON as the agent sends it).
    pub fn hook(&self, agent: &str, data: &Value) {
        let Some(data) = data.as_dict() else {
            return;
        };
        let event = text_of(data.get("hook_event_name"));
        let (key, now) = (session(data.get("session_id")), (self.clock)());
        let done = self.with_hook(agent, |known, notes| {
            let what = head(&event, 40);
            heard(
                agent,
                known,
                notes,
                now,
                if what.is_empty() { "?" } else { &what },
            );
            if event == "SessionEnd" {
                known.sessions.shift_remove(&key);
                return;
            }
            let session = known
                .sessions
                .entry(key)
                .or_insert_with(|| Session::new(now));
            session.seen = now;
            let mut state = None;
            if WORKING.contains(&event.as_str()) {
                state = Some("working");
                if event == "PreToolUse" {
                    session.tool = head(&text_of(data.get("tool_name")), 40);
                } else if event == "UserPromptSubmit" {
                    session.tool.clear();
                    session.task = task(data);
                }
            } else if event == "PermissionRequest" {
                state = Some("waiting");
            } else if event == "Notification" {
                let kind = text_of(data.get("notification_type"));
                if WAITING_NOTICES.contains(&kind.as_str()) {
                    state = Some("waiting");
                } else if kind == "idle_prompt" {
                    state = Some("idle");
                }
            } else if IDLE.contains(&event.as_str()) {
                state = Some("idle");
                session.tool.clear();
                if event == "SessionStart" {
                    session.task.clear(); // a session taken up again begins without one
                }
            }
            if let Some(state) = state.filter(|state| *state != session.state) {
                session.state = state.to_string();
                session.changed = now;
            }
        });
        if done.is_some() {
            self.set_changed();
        }
    }

    /// Claude Code's status line data; the line it shows (the model, the context, the plan's
    /// usage), "" where nothing is known.
    pub fn status(&self, agent: &str, data: &Value) -> String {
        let Some(data) = data.as_dict() else {
            return String::new();
        };
        let now = (self.clock)();
        let (model, context) = (table(data, "model"), table(data, "context_window"));
        let (cost, limits) = (table(data, "cost"), table(data, "rate_limits"));
        let shown = self.with_hook(agent, |known, notes| {
            heard(agent, known, notes, now, "statusLine");
            if let Some(name) = entry(model, "display_name").filter(|name| name.truthy()) {
                known.model = head(&name.str(), 40);
            }
            known.context = percent(entry(context, "used_percentage"));
            known.cost = number(entry(cost, "total_cost_usd")).filter(|spent| *spent >= 0.0);
            let key = session(data.get("session_id"));
            if let (Some(cost), true) = (known.cost, key != "-") {
                spent(known, &key, cost, now);
            }
            for (window, name) in [(FIVE_HOUR, "five_hour"), (WEEK, "seven_day")] {
                let value = limits.and_then(|limits| table(limits, name));
                if let Some(used) = percent(entry(value, "used_percentage")) {
                    let quota = Quota {
                        used,
                        resets: epoch(entry(value, "resets_at")),
                        seen: now,
                        source: "status".into(),
                    };
                    known.quotas.insert(window.to_string(), quota);
                }
            }
            if key != "-" {
                let session = known
                    .sessions
                    .entry(key)
                    .or_insert_with(|| Session::new(now));
                session.seen = now;
            }
            line(known, now)
        });
        if shown.is_some() {
            self.set_changed();
        }
        shown.unwrap_or_default()
    }

    /// How many seconds ago the agent last said something, and what (None: never).
    pub fn last_heard(&self, agent: &str) -> (Option<f64>, String) {
        let now = (self.clock)();
        self.with(agent, |known, _| {
            let ago = (known.heard != 0.0).then(|| (now - known.heard).max(0.0));
            (ago, known.heard_what.clone())
        })
        .unwrap_or_default()
    }

    pub fn quota(&self, agent: &str, window: &str, used: f64, resets: Option<f64>, source: &str) {
        let seen = (self.clock)();
        self.with(agent, |known, _| {
            let quota = Quota {
                used,
                resets,
                seen,
                source: source.to_string(),
            };
            known.quotas.insert(window.to_string(), quota);
            known.usage_error.clear();
            known.usage_reason.clear();
            known.usage_version.clear();
        });
        self.set_changed();
    }

    /// Replace the CLI snapshot in one lock. A missing window is unknown, not old usage.
    pub fn background_quotas(&self, agent: &str, quotas: crate::agents_usage::Quotas) {
        let seen = (self.clock)();
        self.with(agent, |known, _| {
            known.quotas.clear();
            for (window, (used, resets)) in quotas {
                let quota = Quota { used, resets, seen, source: "background".into() };
                if quota.current(seen) {
                    known.quotas.insert(window.into(), quota);
                }
            }
            known.usage_error.clear();
            known.usage_reason.clear();
            known.usage_version.clear();
        });
        self.set_changed();
    }

    pub fn tokens(&self, agent: &str, today: Option<f64>, week: Option<f64>) {
        self.with(agent, |known, _| {
            known.tokens_today = today;
            known.tokens_week = week;
        });
        self.set_changed();
    }

    pub fn usage_failed(&self, agent: &str, why: &str, reason: &str, version: &str) {
        self.with(agent, |known, _| {
            // Fail closed for CLI readings. A fresh status-line reading may still be valid,
            // except where the CLI explicitly reports that the account has no valid limits.
            if matches!(reason, "signed_out" | "no_limits") {
                known.quotas.clear();
            } else {
                known.quotas.retain(|_, quota| quota.source == "status");
            }
            known.tokens_today = None;
            known.tokens_week = None;
            known.usage_error = why.to_string();
            known.usage_reason = reason.to_string();
            known.usage_version = version.to_string();
        });
        self.set_changed();
    }

    /// Where the plan's usage last came from, and why the last request in the background
    /// brought none.
    pub fn usage(&self, agent: &str) -> Option<Usage> {
        let now = (self.clock)();
        self.with(agent, |known, _| {
            let mut newest: Option<&Quota> = None;
            for quota in known.quotas.values() {
                if quota.current(now) && newest.is_none_or(|newest| quota.seen > newest.seen) {
                    newest = Some(quota);
                }
            }
            Usage {
                source: newest.map(|quota| quota.source.clone()).unwrap_or_default(),
                ago: newest.map(|quota| (now - quota.seen).max(0.0)),
                error: known.usage_error.clone(),
                reason: known.usage_reason.clone(),
                version: known.usage_version.clone(),
            }
        })
    }

    // -- out ---------------------------------------------------------------------------------

    /// The agent's state (`STATES`), the tool it uses and since when it is so: waiting for
    /// you before working before idle, over its sessions; "off" without any.
    pub fn state(&self, agent: &str) -> (String, String, f64) {
        let now = (self.clock)();
        let best = self
            .with(agent, |known, _| ranked(known, now).into_iter().next())
            .flatten();
        match best {
            Some(best) => (best.state, best.tool, best.changed),
            None => ("off".into(), String::new(), now),
        }
    }

    /// `ai.<agent>.*` as numbers and texts (None: not known), in their order.
    pub fn readings(&self) -> Vec<(String, Value)> {
        let now = (self.clock)();
        let mut out = Vec::new();
        for agent in AGENTS {
            let values = self.with(agent, |known, _| values_of(known, now));
            for (name, value) in values.unwrap_or_default() {
                out.push((format!("ai.{agent}.{name}"), value));
            }
        }
        out
    }

    /// `ai.local.*`, the model server's: as an agent's, and which server it is (`server`).
    pub fn local_readings(&self) -> Vec<(String, Value)> {
        let now = (self.clock)();
        let values = self.with(LOCAL, |known, _| {
            let mut values = values_of(known, now);
            let server = match known.server.as_str() {
                "" => Value::None,
                server => Value::Str(server.to_string()),
            };
            values.push(("server".into(), server));
            values
        });
        (values.unwrap_or_default().into_iter())
            .map(|(name, value)| (format!("ai.{LOCAL}.{name}"), value))
            .collect()
    }

    /// What the model server said when it was asked (agents_local.rs): its slots as sessions,
    /// working or idle, its model, and the tokens of its tasks counted for the day; None: it
    /// did not answer, or holds no model (off).
    pub fn local(&self, seen: Option<&crate::agents_local::Seen>) {
        let now = (self.clock)();
        let today = day_of(now);
        self.with(LOCAL, |known, notes| {
            let Some(seen) = seen else {
                known.sessions.clear();
                known.counted.clear();
                known.model.clear();
                known.server.clear();
                return;
            };
            heard(LOCAL, known, notes, now, seen.server);
            known.server = seen.server.to_string();
            known.model = head(&seen.model, 60);
            let slots: Vec<(String, bool, i64, f64)> = match seen.tells_work {
                true => (seen.slots.iter())
                    .map(|slot| {
                        (
                            format!("slot {}", slot.id),
                            slot.working,
                            slot.task,
                            slot.tokens,
                        )
                    })
                    .collect(),
                // (a server that does not tell: idle while it holds a model)
                false => vec![("server".into(), false, -1, 0.0)],
            };
            known
                .sessions
                .retain(|key, _| slots.iter().any(|(slot, ..)| slot == key));
            if known.tokens_day != today {
                known.tokens_day = today;
                known.tokens_today = Some(0.0);
            }
            let mut grew = 0.0;
            for (key, working, task, tokens) in &slots {
                let session = known
                    .sessions
                    .entry(key.clone())
                    .or_insert_with(|| Session::new(now));
                session.seen = now;
                session.task = key.clone(); // (beside the others: which slot)
                let state = if *working { "working" } else { "idle" };
                if session.state != state {
                    session.state = state.to_string();
                    session.changed = now;
                }
                // (what the server works with, on the line of the tool at work)
                session.tool = match working {
                    true => known.model.clone(),
                    false => String::new(),
                };
                // a task's tokens counted once: what it did since it was asked last (a slot
                // without a task, where the last one's stay, counts none)
                let before = match known.counted.get(key) {
                    _ if *task < 0 => *tokens,
                    Some((was, counted)) if was == task && *tokens >= *counted => *counted,
                    _ => 0.0,
                };
                grew += tokens - before;
                known.counted.insert(key.clone(), (*task, *tokens));
            }
            known
                .counted
                .retain(|key, _| slots.iter().any(|(slot, ..)| slot == key));
            known.tokens_today = Some(known.tokens_today.unwrap_or(0.0) + grew);
        });
        self.set_changed();
    }
}

/// An agent's `ai.<agent>.*` (without the agent's name), in their order.
fn values_of(known: &mut Agent, now: f64) -> Vec<(String, Value)> {
    let float = |value: Option<f64>| value.map_or(Value::None, Value::Float);
    let text = |value: &str| match value {
        "" => Value::None,
        value => Value::Str(value.to_string()),
    };
    let ranked = ranked(known, now);
    let best = ranked.first();
    let state = best.map_or("off", |best| best.state.as_str());
    let today = day_of(now);
    let since = best.map_or(now, |best| best.changed);
    let active = known
        .sessions
        .values()
        .filter(|session| now - session.seen <= SESSION_GONE_S)
        .count();
    let busy = match state {
        "waiting" => 2,
        "working" => 1,
        "idle" => 0,
        _ => -1,
    };
    let cost_today = known.cost_today.map(|cost| match known.cost_day == today {
        true => cost,
        false => 0.0,
    });
    let mut values: Vec<(String, Value)> = vec![
        ("state".into(), Value::Str(state.to_string())),
        ("busy".into(), Value::int(busy)),
        (
            "tool".into(),
            Value::Str(best.map(|best| best.tool.clone()).unwrap_or_default()),
        ),
        ("task".into(), text(best.map_or("", |best| &best.task))),
        ("since".into(), Value::Float((now - since).max(0.0))),
        ("sessions".into(), Value::int(active as i64)),
        ("model".into(), text(&known.model)),
        ("context".into(), float(known.context)),
        ("cost".into(), float(known.cost)),
        ("tokens_today".into(), float(known.tokens_today)),
        ("tokens_week".into(), float(known.tokens_week)),
        // what its sessions cost today, by their status lines (an estimate)
        ("cost_today".into(), float(cost_today)),
    ];
    // the sessions one by one, as ranked (s1 is the one the state above is of)
    for n in 0..LISTED {
        let session = ranked.get(n);
        let name = format!("s{}", n + 1);
        values.push((
            format!("{name}.state"),
            session.map_or(Value::None, |s| Value::Str(s.state.clone())),
        ));
        values.push((
            format!("{name}.task"),
            session.map_or(Value::None, |s| text(&s.task)),
        ));
        values.push((
            format!("{name}.since"),
            float(session.map(|s| (now - s.changed).max(0.0))),
        ));
    }
    for (window, name) in [(FIVE_HOUR, "five_hour"), (WEEK, "week")] {
        // (a window that began anew: what it said is over)
        let quota = known
            .quotas
            .get(window)
            .filter(|quota| quota.current(now));
        let left = quota
            .and_then(|quota| quota.resets)
            .filter(|resets| *resets != 0.0)
            .map(|resets| resets - now);
        values.push((name.to_string(), float(quota.map(|quota| quota.used))));
        values.push((format!("{name}_reset"), float(left))); // seconds
        values.push((
            format!("{name}_age"),
            float(quota.map(|quota| now - quota.seen)),
        ));
    }
    values
}

fn heard(agent: &str, known: &mut Agent, notes: &mut Vec<String>, now: f64, what: &str) {
    if known.heard == 0.0 {
        notes.push(format!("AI activity: the first word from {agent} ({what})"));
    }
    known.heard = now;
    known.heard_what = what.to_string();
}

/// The board every way in writes to (the hooks' address, the service).
pub fn board() -> Arc<Board> {
    static BOARD: OnceLock<Arc<Board>> = OnceLock::new();
    Arc::clone(BOARD.get_or_init(|| Arc::new(Board::default())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents_local::{Seen, Slot};
    use std::sync::atomic::{AtomicU64, Ordering};

    fn quota_value(board: &Board, agent: &str, window: &str) -> Value {
        let key = format!("ai.{agent}.{window}");
        board.readings().into_iter().find(|(name, _)| name == &key).unwrap().1
    }

    #[test]
    fn ai_monitor_quota_expires_at_age_and_reset_boundary() {
        let clock = Arc::new(AtomicU64::new(1000));
        let read = Arc::clone(&clock);
        let board = Board::new(Box::new(move || read.load(Ordering::SeqCst) as f64));
        board.quota("claude", FIVE_HOUR, 10.0, Some(1100.0), "background");
        board.quota("claude", WEEK, 22.0, None, "background");
        assert_eq!(quota_value(&board, "claude", FIVE_HOUR), Value::Float(10.0));
        clock.store(1100, Ordering::SeqCst);
        assert_eq!(quota_value(&board, "claude", FIVE_HOUR), Value::None);
        assert_eq!(quota_value(&board, "claude", WEEK), Value::Float(22.0));
        clock.store(1300, Ordering::SeqCst);
        assert_eq!(quota_value(&board, "claude", WEEK), Value::None);
        assert_eq!(board.usage("claude").unwrap().ago, None);
        assert!(board.usage("claude").unwrap().source.is_empty());
        clock.store(999, Ordering::SeqCst);
        assert_eq!(quota_value(&board, "claude", WEEK), Value::None);
    }

    #[test]
    fn ai_monitor_quota_snapshot_replaces_missing_windows() {
        let board = Board::new(Box::new(|| 1000.0));
        board.quota("codex", WEEK, 30.0, None, "background");
        board.quota("claude", WEEK, 70.0, None, "status");
        let mut snapshot = crate::agents_usage::Quotas::new();
        snapshot.insert(FIVE_HOUR, (12.0, None));
        board.background_quotas("codex", snapshot);
        assert_eq!(quota_value(&board, "codex", WEEK), Value::None);
        assert_eq!(quota_value(&board, "codex", FIVE_HOUR), Value::Float(12.0));
        assert_eq!(quota_value(&board, "claude", WEEK), Value::Float(70.0));
    }

    #[test]
    fn ai_monitor_quota_poll_failure_invalidates_background_not_live_status() {
        let board = Board::new(Box::new(|| 1000.0));
        board.quota("claude", FIVE_HOUR, 10.0, None, "background");
        board.quota("claude", WEEK, 25.0, None, "status");
        board.usage_failed("claude", "timeout", "", "");
        assert_eq!(quota_value(&board, "claude", FIVE_HOUR), Value::None);
        assert_eq!(quota_value(&board, "claude", WEEK), Value::Float(25.0));
        assert_eq!(board.usage("claude").unwrap().source, "status");
        board.usage_failed("claude", "signed out", "signed_out", "");
        assert_eq!(quota_value(&board, "claude", WEEK), Value::None);
        assert_eq!(board.usage("claude").unwrap().source, "");
    }

    #[test]
    fn ai_monitor_profile_switch_rejects_late_workers_and_clears_old_data() {
        let board = Board::new(Box::new(|| 1000.0));
        let a = board.begin_polling(true, false);
        assert!(board.if_current(a, || board.quota("codex", FIVE_HOUR, 17.0, None, "background")));
        let b = board.begin_polling(true, false);
        assert_eq!(quota_value(&board, "codex", FIVE_HOUR), Value::None);
        assert!(!board.if_current(a, || board.quota("codex", FIVE_HOUR, 99.0, None, "background")));
        board.end_polling(a); // stale service stop must not clear B
        assert!(board.if_current(b, || board.quota("codex", FIVE_HOUR, 31.0, None, "background")));
        assert_eq!(quota_value(&board, "codex", FIVE_HOUR), Value::Float(31.0));
        board.end_polling(b);
        assert_eq!(quota_value(&board, "codex", FIVE_HOUR), Value::None);
        assert!(!board.if_current(b, || panic!("old worker accepted")));
    }

    #[test]
    fn ai_monitor_explicit_codex_profile_rejects_unattributed_legacy_hooks() {
        let board = Board::new(Box::new(|| 1000.0));
        let hook = lp_py::json::loads(r#"{"hook_event_name":"UserPromptSubmit","session_id":"x"}"#).unwrap();
        board.begin_polling(true, false);
        board.hook("codex", &hook);
        board.hook("claude", &hook);
        assert_eq!(board.state("codex").0, "off");
        assert_eq!(board.state("claude").0, "working");
        let status = lp_py::json::loads(r#"{"rate_limits":{"five_hour":{"used_percentage":99}}}"#).unwrap();
        assert!(board.status("codex", &status).is_empty());
        assert_eq!(quota_value(&board, "codex", FIVE_HOUR), Value::None);
        board.begin_polling(false, false);
        board.hook("codex", &hook);
        assert_eq!(board.state("codex").0, "working");
    }

    #[test]
    fn ai_monitor_claude_profile_rejects_unattributed_hooks_and_status() {
        let board = Board::new(Box::new(|| 1000.0));
        let hook = lp_py::json::loads(r#"{"hook_event_name":"UserPromptSubmit","session_id":"x"}"#).unwrap();
        let status = lp_py::json::loads(r#"{"rate_limits":{"five_hour":{"used_percentage":99}}}"#).unwrap();
        board.begin_polling(false, true);
        board.hook("claude", &hook);
        board.hook("codex", &hook);
        assert_eq!(board.state("claude").0, "off");
        assert_eq!(board.state("codex").0, "working");
        assert!(board.status("claude", &status).is_empty());
        assert_eq!(quota_value(&board, "claude", FIVE_HOUR), Value::None);
        board.begin_polling(false, false);
        board.hook("claude", &hook);
        assert_eq!(board.state("claude").0, "working");
    }

    fn at(board: &Board, name: &str) -> Value {
        let readings = board.local_readings();
        let key = format!("ai.local.{name}");
        (readings.into_iter())
            .find(|(found, _)| *found == key)
            .map_or(Value::None, |(_, value)| value)
    }

    fn seen(slots: &[(bool, i64, f64)]) -> Seen {
        Seen {
            server: "llama.cpp",
            model: "Qwen3-8B-Q4_K_M.gguf".into(),
            slots: (slots.iter().enumerate())
                .map(|(id, &(working, task, tokens))| Slot {
                    id: id as i64,
                    working,
                    task,
                    tokens,
                })
                .collect(),
            tells_work: true,
        }
    }

    #[test]
    fn a_model_server_s_slots_are_its_sessions_and_its_tasks_tokens_counted_once() {
        static NOW: AtomicU64 = AtomicU64::new(0);
        let set = |now: f64| NOW.store(now.to_bits(), Ordering::SeqCst);
        set(1_800_000_000.0);
        let board = Board::new(Box::new(|| f64::from_bits(NOW.load(Ordering::SeqCst))));
        assert_eq!(at(&board, "state"), Value::Str("off".into()));
        board.local(Some(&seen(&[(false, -1, 0.0), (false, -1, 0.0)])));
        assert_eq!(at(&board, "state"), Value::Str("idle".into()));
        assert_eq!(at(&board, "server"), Value::Str("llama.cpp".into()));
        assert_eq!(
            at(&board, "model"),
            Value::Str("Qwen3-8B-Q4_K_M.gguf".into())
        );
        assert_eq!(at(&board, "tokens_today"), Value::Float(0.0));
        // a task: counted as it grows, the model on the line of the tool at work
        set(1_800_000_002.0);
        board.local(Some(&seen(&[(true, 7, 512.0), (false, -1, 0.0)])));
        assert_eq!(at(&board, "state"), Value::Str("working".into()));
        assert_eq!(
            at(&board, "tool"),
            Value::Str("Qwen3-8B-Q4_K_M.gguf".into())
        );
        assert_eq!(at(&board, "task"), Value::Str("slot 0".into()));
        assert_eq!(at(&board, "s2.task"), Value::Str("slot 1".into()));
        set(1_800_000_004.0);
        board.local(Some(&seen(&[(true, 7, 600.0), (true, 8, 100.0)])));
        assert_eq!(at(&board, "tokens_today"), Value::Float(700.0));
        // done: what stays on the slot is not counted again, with its task or without
        set(1_800_000_006.0);
        board.local(Some(&seen(&[(false, 7, 640.0), (false, -1, 120.0)])));
        assert_eq!(at(&board, "state"), Value::Str("idle".into()));
        assert_eq!(at(&board, "tokens_today"), Value::Float(740.0));
        board.local(Some(&seen(&[(false, 7, 640.0), (false, -1, 120.0)])));
        assert_eq!(at(&board, "tokens_today"), Value::Float(740.0));
        // a server started anew: its first task again, smaller
        board.local(Some(&seen(&[(true, 7, 30.0), (false, -1, 0.0)])));
        assert_eq!(at(&board, "tokens_today"), Value::Float(770.0));
        // gone: off, its sessions and model with it
        board.local(None);
        assert_eq!(at(&board, "state"), Value::Str("off".into()));
        assert_eq!(at(&board, "model"), Value::None);
        assert_eq!(at(&board, "server"), Value::None);
    }

    #[test]
    fn an_ollama_that_does_not_tell_when_it_works_is_idle_while_it_holds_a_model() {
        let board = Board::new(Box::new(|| 1_800_000_000.0));
        board.local(Some(&Seen {
            server: "Ollama",
            model: "qwen3:8b".into(),
            slots: Vec::new(),
            tells_work: false,
        }));
        assert_eq!(at(&board, "state"), Value::Str("idle".into()));
        assert_eq!(at(&board, "model"), Value::Str("qwen3:8b".into()));
        assert_eq!(at(&board, "sessions"), Value::int(1));
    }
}

#[cfg(test)]
mod multi_profile_board_tests {
    use super::*;
    use crate::agents_usage::{configured_profiles, Quotas};
    use std::sync::atomic::{AtomicU64, Ordering};
    fn plan(active: &str) -> Vec<crate::agents_usage::CodexProfile> {
        let mut options = Dict::default();
        let entries = ["a", "b"].into_iter().map(|id| {
            Value::Str(format!("{id}|{}|{id}@example.invalid", std::env::temp_dir().join(format!("aim-board-{id}")).display()))
        }).collect();
        options.insert("codex_profiles".into(), Value::List(entries));
        options.insert("codex_active_profile".into(), Value::Str(active.into()));
        options.insert("multi_profile_usage".into(), Value::Bool(true));
        configured_profiles(&options, "codex").unwrap()
    }
    fn quota(used: f64, reset: Option<f64>) -> Quotas {
        [(FIVE_HOUR, (used, reset))].into_iter().collect()
    }
    #[test]
    fn display_slots_follow_profiles_and_clear_missing_accounts() {
        let time = Arc::new(AtomicU64::new(1000));
        let clock = Arc::clone(&time);
        let board = Board::new(Box::new(move || clock.load(Ordering::Relaxed) as f64));
        let profiles = plan("a");
        let generation = board.begin_polling(true, false);
        board.register_profiles(generation, &[Ok(Vec::new()), Ok(profiles.clone())]);
        board.if_current(generation, || {
            board.profile_result("codex", &profiles[0], Ok(quota(25.0, Some(1100.0))));
            board.profile_result("codex", &profiles[1], Ok(quota(75.0, None)));
        });
        let get = |key: &str| board.profile_slot_readings().into_iter().find(|(k, _)| k == key).unwrap().1;
        assert_eq!(get("ai.codex.slots.1.id"), Value::Str("a".into()));
        assert_eq!(get("ai.codex.slots.2.five_hour"), Value::Float(75.0));
        assert_eq!(get("ai.claude.slots.1.five_hour"), Value::None);
        assert_eq!(get("ai.codex.slots.3.id"), Value::None);
        time.store(1100, Ordering::Relaxed);
        assert_eq!(get("ai.codex.slots.1.five_hour"), Value::None);
        assert!(board.profile_slot_readings().iter().all(|(k,v)| !k.contains("email") && !v.str().contains("example.invalid")));
        let next = board.begin_polling(true, false);
        board.register_profiles(next, &[Ok(Vec::new()), Ok(vec![profiles[1].clone()])]);
        assert_eq!(get("ai.codex.slots.1.id"), Value::Str("b".into()));
        assert_eq!(get("ai.codex.slots.1.five_hour"), Value::None);
        assert_eq!(get("ai.codex.slots.2.id"), Value::None);
        assert_eq!(get("ai.codex.slots.2.five_hour"), Value::None);
    }

    #[test]
    fn test_regression_profile_slots_publish_beyond_four_and_clear_removed() {
        let time = Arc::new(AtomicU64::new(1000));
        let clock = Arc::clone(&time);
        let board = Board::new(Box::new(move || clock.load(Ordering::Relaxed) as f64));
        let mut options = Dict::default();
        let entries: Vec<Value> = ["a", "b", "c", "d", "e"]
            .into_iter()
            .map(|id| {
                Value::Str(format!(
                    "{id}|{}|{id}@example.invalid",
                    std::env::temp_dir().join(format!("aim-board5-{id}")).display()
                ))
            })
            .collect();
        options.insert("codex_profiles".into(), Value::List(entries));
        options.insert("codex_active_profile".into(), Value::Str("a".into()));
        options.insert("multi_profile_usage".into(), Value::Bool(true));
        let profiles = configured_profiles(&options, "codex").unwrap();
        assert_eq!(profiles.len(), 5);

        let generation = board.begin_polling(true, false);
        board.register_profiles(generation, &[Ok(Vec::new()), Ok(profiles.clone())]);
        board.if_current(generation, || {
            board.profile_result("codex", &profiles[4], Ok(quota(55.0, None)));
        });
        let readings = board.profile_slot_readings();
        let find = |list: &[(String, Value)], key: &str| list.iter().find(|(k, _)| k == key).unwrap().1.clone();
        assert_eq!(find(&readings, "ai.codex.slots.5.id"), Value::Str("e".into()));
        assert_eq!(find(&readings, "ai.codex.slots.5.five_hour"), Value::Float(55.0));

        // Removing the 5th profile clears ai.codex.slots.5.* on the next publish.
        let next = board.begin_polling(true, false);
        board.register_profiles(next, &[Ok(Vec::new()), Ok(profiles[..4].to_vec())]);
        let cleared = board.profile_slot_readings();
        assert_eq!(find(&cleared, "ai.codex.slots.5.id"), Value::None);
        assert_eq!(find(&cleared, "ai.codex.slots.5.five_hour"), Value::None);
    }

    #[test]
    fn test_regression_profile_slot_readings_include_age_fields() {
        let time = Arc::new(AtomicU64::new(1000));
        let clock = Arc::clone(&time);
        let board = Board::new(Box::new(move || clock.load(Ordering::Relaxed) as f64));
        let profiles = plan("a");
        let generation = board.begin_polling(true, false);
        board.register_profiles(generation, &[Ok(Vec::new()), Ok(profiles.clone())]);
        let mut q = quota(40.0, Some(1600.0));
        q.insert(WEEK, (15.0, Some(5000.0)));
        board.if_current(generation, || {
            board.profile_result("codex", &profiles[0], Ok(q));
        });
        time.store(1012, Ordering::Relaxed);
        let readings = board.profile_slot_readings();
        let find = |list: &[(String, Value)], key: &str| {
            list.iter().find(|(k, _)| k == key).unwrap().1.clone()
        };
        assert_eq!(find(&readings, "ai.codex.slots.1.five_hour_age"), Value::Float(12.0));
        assert_eq!(find(&readings, "ai.codex.slots.1.week_age"), Value::Float(12.0));

        let next = board.begin_polling(true, false);
        board.register_profiles(next, &[Ok(Vec::new()), Ok(Vec::new())]);
        let cleared = board.profile_slot_readings();
        assert_eq!(find(&cleared, "ai.codex.slots.1.five_hour_age"), Value::None);
        assert_eq!(find(&cleared, "ai.codex.slots.1.week_age"), Value::None);
    }

    #[test]
    fn profile_rows_are_isolated_expire_and_do_not_leak_identity() {
        let time = Arc::new(AtomicU64::new(1000));
        let clock = Arc::clone(&time);
        let board = Board::new(Box::new(move || clock.load(Ordering::Relaxed) as f64));
        let profiles = plan("a");
        let generation = board.begin_polling(true, false);
        board.register_profiles(generation, &[Ok(Vec::new()), Ok(profiles.clone())]);
        board.if_current(generation, || {
            board.profile_result("codex", &profiles[0], Ok(quota(20.0, Some(1100.0))));
            board.profile_result("codex", &profiles[1], Ok(quota(70.0, None)));
        });
        let rows = board.profile_rows("codex", &profiles);
        assert_eq!(rows[0].get(FIVE_HOUR), Some(&Value::Float(20.0)));
        assert_eq!(rows[1].get(FIVE_HOUR), Some(&Value::Float(70.0)));
        assert_eq!(rows[0].get(WEEK), Some(&Value::None));
        assert!(rows[0].get("email").is_none());
        assert!(rows[0].get("home").is_none());
        assert!(board.profile_rows("codex", &plan("b")).is_empty());
        time.store(1100, Ordering::Relaxed);
        assert_eq!(board.profile_rows("codex", &profiles)[0].get(FIVE_HOUR), Some(&Value::None));
        assert_eq!(board.profile_rows("codex", &profiles)[1].get(FIVE_HOUR), Some(&Value::Float(70.0)));
        board.if_current(generation, || board.profile_result("codex", &profiles[0], Err("profile_mismatch")));
        assert_eq!(board.profile_rows("codex", &profiles)[1].get(FIVE_HOUR), Some(&Value::Float(70.0)));
        time.store(1300, Ordering::Relaxed);
        assert_eq!(board.profile_rows("codex", &profiles)[1].get(FIVE_HOUR), Some(&Value::None));
        assert!(board.profile_readings().iter().any(|(key, _)| key == "ai.codex.profiles.a.five_hour"));
        let next = board.begin_polling(true, false);
        board.register_profiles(next, &[Ok(Vec::new()), Ok(profiles.clone())]);
        assert!(!board.if_current(generation, || board.profile_result("codex", &profiles[0], Ok(quota(99.0, None)))));
        assert_eq!(board.profile_rows("codex", &profiles)[0].get(FIVE_HOUR), Some(&Value::None));
        board.end_polling(next);
        assert!(board.profile_rows("codex", &profiles).is_empty());
    }
}

#[cfg(test)]
mod ai_monitor_agy_board_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    #[test]
    fn agy_snapshot_expires_clears_and_stays_separate() {
        let clock = Arc::new(AtomicU64::new(1000));
        let time = Arc::clone(&clock);
        let b = Board::new(Box::new(move || time.load(Ordering::Relaxed) as f64));
        let generation = b.begin_polling(false, false);
        b.background_quotas("claude", [(WEEK, (11.0, None))].into_iter().collect());
        assert!(b.if_current(generation, || b.agy_result(Ok([("gemini.five_hour", (25.0, Some(1100.0))), ("claude.week", (75.0, None))].into_iter().collect()))));
        assert_eq!(b.agy_fields(true).get("gemini.five_hour"), Some(&Value::Float(25.0)));
        assert_eq!(b.agy_fields(false).get("gemini.five_hour"), Some(&Value::None));
        assert_eq!(b.agy_fields(true).get("claude.week"), Some(&Value::Float(75.0)));
        assert_eq!(b.readings().into_iter().find(|(k, _)| k == "ai.claude.week").map(|(_, v)| v), Some(Value::Float(11.0)));
        clock.store(1100, Ordering::Relaxed);
        assert_eq!(b.agy_fields(true).get("gemini.five_hour"), Some(&Value::None));
        assert_eq!(b.agy_fields(true).get("claude.week"), Some(&Value::Float(75.0)));
        clock.store(1300, Ordering::Relaxed);
        assert_eq!(b.agy_fields(true).get("claude.week"), Some(&Value::None));
        b.agy_result(Err("signed_out"));
        assert_eq!(b.agy_fields(true).get("status"), Some(&Value::Str("signed_out".into())));
        b.end_polling(generation);
        assert!(!b.if_current(generation, || panic!("old result accepted")));
        assert_eq!(b.agy_fields(true).get("status"), Some(&Value::Str("waiting".into())));
    }
}
