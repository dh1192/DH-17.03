//! AI activity: what Claude Code and Codex do on this PC, and a model server of one's own
//! (llama.cpp's, Ollama: agents_local.rs), for a screen that shows it (services/agents.py).
//!
//! The readings come from the board (agents.rs): the agents' hooks and Claude Code's status
//! line, and in the background the plan's usage, asked of the programs themselves while a
//! theme shows `ai.*`:
//!
//! ```toml
//! [services.agents]
//! claude_usage = true   # ask Claude Code every three minutes (2.1.293 and later)
//! codex_usage = true    # ask Codex's app-server every minute
//! task = true           # what the session is called
//! notice = false        # a notice on the panel when a session begins to wait for you
//! local_server = ""     # a model server's address (http://192.168.1.20:8080): ai.local.*
//! ```

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use lp_py::datetime::DateTime;
use lp_py::Value;
use lp_render::overlays::Toast;

use crate::agents::{board, Board, AGENTS, LOCAL};
use crate::agents_local;
use crate::agents_usage::{self as usage, UsageError};
use crate::host::ServiceHost;
use crate::manager::{Part, Schema, Service};

const TICK_S: f64 = 1.0;
/// a program that did not answer is asked again after this long
const RETRY_S: f64 = 15.0 * 60.0;

fn ai_name(agent: &str) -> &'static str {
    match agent {
        "claude" => "Claude Code",
        _ => "Codex",
    }
}

/// What the service's options say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub claude_usage: bool,
    pub codex_usage: bool,
    pub task: bool,
    pub notice: bool,
}

/// The model server's address (`local_server`), "" for none.
type Server = String;

/// A notice that a session began to wait for you.
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    pub agent: &'static str,
    /// what the session is called, where it has a name and names are shown
    pub task: Option<String>,
}

/// The readings as the service publishes them (what a session is called stays off the panels
/// where `task` is off), and the agents that began to wait since the look before (`states`:
/// what each was then).
pub fn look(
    readings: Vec<(String, Value)>,
    options: &Options,
    states: &mut HashMap<&'static str, String>,
) -> (Vec<(String, Value)>, Vec<Waiting>) {
    let find = |key: String| readings.iter().find(|(name, _)| *name == key);
    let mut waiting = Vec::new();
    for agent in AGENTS {
        let state = match find(format!("ai.{agent}.state")) {
            Some((_, state)) if state.truthy() => state.str(),
            _ => "off".to_string(),
        };
        let before = states.insert(agent, state.clone());
        let began = before.is_some_and(|before| before != "waiting");
        if state == "waiting" && began && options.notice {
            let task = find(format!("ai.{agent}.task"))
                .filter(|(_, task)| options.task && task.truthy())
                .map(|(_, task)| task.str());
            waiting.push(Waiting { agent, task });
        }
    }
    let shown = readings
        .into_iter()
        .map(
            |(key, value)| match !options.task && key.ends_with(".task") {
                true => (key, Value::None),
                false => (key, value),
            },
        )
        .collect();
    (shown, waiting)
}

/// Today and the Monday of its week, as ISO dates.
fn days() -> Option<(String, String)> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs_f64();
    let today = lp_py::zones::fromtimestamp(lp_py::zones::local()?, now)?.0;
    let monday = DateTime::from_ordinal(today.toordinal() - i64::from(today.weekday()))?;
    let iso = |day: &DateTime| format!("{:04}-{:02}-{:02}", day.year, day.month, day.day);
    Some((iso(&today), iso(&monday)))
}

#[derive(Clone)]
struct PollTarget {
    provider: usize,
    profile: Option<usage::CodexProfile>,
    active: bool,
}

fn poll_targets(plans: &[Result<Vec<usage::CodexProfile>, String>; 2]) -> Vec<PollTarget> {
    let mut targets = Vec::new();
    for (provider, plan) in plans.iter().enumerate() {
        match plan {
            Ok(profiles) if !profiles.is_empty() => for (n, profile) in profiles.iter().enumerate() {
                targets.push(PollTarget { provider, profile: Some(profile.clone()), active: n == 0 });
            },
            _ => targets.push(PollTarget { provider, profile: None, active: true }),
        }
    }
    targets
}

fn due_target(targets: &[PollTarget], next: &[f64], enabled: [bool; 2], now: f64, theme: bool, multi: bool) -> Option<usize> {
    targets.iter().enumerate().filter(|(n, target)| {
        enabled[target.provider] && (theme || (multi && target.profile.is_some())) && next[*n] <= now
    }).min_by(|(a, _), (b, _)| next[*a].total_cmp(&next[*b])).map(|(n, _)| n)
}

struct Shared {
    host: ServiceHost,
    options: Options,
    server: Server,
    board: Arc<Board>,
    generation: u64,
    plans: [Result<Vec<usage::CodexProfile>, String>; 2],
    targets: Vec<PollTarget>,
    multi: bool,
    agy_enabled: bool,
    next_agy: Mutex<f64>,
    began: Instant,
    /// when each agent's program is asked next (the service's clock)
    next: Mutex<Vec<f64>>,
    states: Mutex<HashMap<&'static str, String>>,
    stop: AtomicBool,
}

impl Shared {
    fn clock(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    fn set_next(&self, agent: usize, after: f64) {
        if let Ok(mut next) = self.next.lock() {
            next[agent] = self.clock() + after;
        }
    }

    fn publish(&self) {
        for line in self.board.notes() {
            self.host.note(&line);
        }
        let Ok(mut states) = self.states.lock() else {
            return;
        };
        let (mut readings, waiting) = look(self.board.readings(), &self.options, &mut states);
        drop(states);
        if !self.server.is_empty() {
            readings.extend(self.board.local_readings());
        }
        for (n, agent) in AGENTS.iter().enumerate() {
            let profile = self.plans[n].as_ref().ok().and_then(|plan| plan.first());
            readings.push((format!("ai.{agent}.profile"), profile.map_or(Value::None, |p| Value::Str(p.id.clone()))));
        }
        for (key, value) in readings {
            self.host.publish(&key, value, "", "");
        }
        for (key, value) in self.board.profile_readings().into_iter().chain(self.board.profile_slot_readings()) {
            let unit = if key.ends_with(".five_hour") || key.ends_with(".week") { "%" }
                else if key.ends_with("_age") || key.ends_with("_reset") { "s" } else { "" };
            self.host.publish(&key, value, unit, "");
        }
        for (key, value) in self.board.agy_fields(self.agy_enabled) {
            let unit = if key.ends_with(".five_hour") || key.ends_with(".week") { "%" }
                else if key.ends_with("_age") || key.ends_with("_reset") { "s" } else { "" };
            self.host.publish(&format!("ai.antigravity.{key}"), value, unit, "");
        }
        for Waiting { agent, task } in waiting {
            let words = lp_i18n::t("Waiting for you");
            let mut toast = Toast {
                icon: Some("agent".into()),
                seconds: Some(6.0),
                kind: "agent".into(),
                rank: 2,
                key: format!("ai-{agent}"),
                ..Toast::new(task.unwrap_or_else(|| words.clone()))
            };
            let label = format!("{} · {words}", ai_name(agent));
            toast.payload.insert("label".into(), Value::Str(label));
            self.host.notify(toast);
        }
    }

    // -- the plan's usage ----------------------------------------------------------------------

    fn failed(&self, n: usize, why: &UsageError, after: f64) {
        self.board.if_current(self.generation, || {
            let target = &self.targets[n];
            let agent = AGENTS[target.provider];
            if let Some(profile) = &target.profile {
                self.board.profile_result(agent, profile, Err(&why.reason));
            }
            if target.active { self.board.usage_failed(agent, &why.text, &why.reason, &why.version); }
        });
        self.set_next(n, after);
    }

    fn ask(&self, n: usize) {
        let target = &self.targets[n];
        let agent = AGENTS[target.provider];
        let every = match agent {
            "claude" => usage::CLAUDE_EVERY_S,
            _ => usage::CODEX_EVERY_S,
        };
        // The CLI loads account/project configuration and may start child processes.
        // Even a trusted executable must not inherit the panel's elevated rights.
        if lp_devices::rights::elevated() {
            let why = UsageError {
                text: "AI usage polling requires a standard-user process".into(),
                reason: "elevated".into(),
                version: String::new(),
            };
            return self.failed(n, &why, RETRY_S);
        }
        if let Err(why) = &self.plans[target.provider] {
            let why = UsageError { text: why.clone(), reason: "profile_invalid".into(), version: String::new() };
            return self.failed(n, &why, RETRY_S);
        }
        let mut passed = Vec::new();
        let path = lp_devices::rights::which(agent, &mut passed);
        for other in passed {
            self.host.note(&format!(
                "{agent} in {} is not started: Libre Panel runs with the highest rights",
                other.parent().unwrap_or(&other).display()
            ));
        }
        let Some(path) = path else {
            let missing = UsageError {
                text: "not installed".into(),
                reason: "missing".into(),
                version: String::new(),
            };
            return self.failed(n, &missing, RETRY_S);
        };
        let mut tokens = (None, None);
        let quotas = match (agent, &target.profile) {
            ("claude", Some(profile)) => usage::ask_claude_profile(&path, profile, &self.stop),
            ("claude", None) => usage::ask_claude(&path),
            (_, Some(profile)) => usage::ask_codex_profile(&path, profile, &self.stop),
            (_, None) => usage::ask_codex(&path).map(|(quotas, used)| {
                if let (Some(used), Some((today, monday))) = (used, days()) {
                    let (day, week) = usage::codex_tokens(&used, &today, &monday);
                    tokens = (Some(day), Some(week));
                }
                quotas
            }),
        };
        match quotas {
            Ok(quotas) if quotas.is_empty() => {
                let why = UsageError {
                    text: "the plan reports no limits".into(),
                    reason: "no_limits".into(),
                    version: String::new(),
                };
                self.failed(n, &why, every.max(RETRY_S));
            }
            Ok(quotas) => {
                self.board.if_current(self.generation, || {
                    if let Some(profile) = &target.profile {
                        self.board.profile_result(agent, profile, Ok(quotas.clone()));
                    }
                    if target.active {
                        if agent == "codex" { self.board.tokens(agent, tokens.0, tokens.1); }
                        self.board.background_quotas(agent, quotas);
                    }
                });
                self.set_next(n, every);
            }
            Err(why) => {
                self.board.if_current(self.generation, || {
                    self.host.note(&format!("{agent}: no usage ({})", why.text));
                });
                self.failed(n, &why, every.max(RETRY_S));
            }
        }
    }

    fn ask_agy(&self) {
        let result = if lp_devices::rights::elevated() {
            Err(UsageError { text: "Antigravity polling requires a standard-user process".into(), reason: "elevated".into(), version: String::new() })
        } else if let Some(path) = lp_devices::rights::which("agy", &mut Vec::new()) {
            usage::ask_agy(&path, &self.stop)
        } else {
            Err(UsageError { text: "Antigravity CLI not found on PATH".into(), reason: "missing".into(), version: String::new() })
        };
        let after = if result.is_ok() { usage::AGY_EVERY_S } else { RETRY_S };
        self.board.if_current(self.generation, || {
            self.board.agy_result(match result { Ok(quotas) => Ok(quotas), Err(ref why) => Err(&why.reason) });
        });
        if let Ok(mut next) = self.next_agy.lock() { *next = self.clock() + after; }
    }

    /// The agent whose program is asked now, if one is due.
    fn due(&self) -> Option<usize> {
        let now = self.clock();
        let next = self.next.lock().ok()?;
        let enabled = [self.options.claude_usage, self.options.codex_usage];
        due_target(&self.targets, &next, enabled, now, self.host.hub().shows("ai."), self.multi)
    }
}

/// Asks the model server every few seconds while a theme shows `ai.local.*`; says in the log
/// when it stops answering and when it answers again.
fn ask_local(shared: &Arc<Shared>) {
    let mut failing: Option<String> = None;
    let mut model = String::new();
    while !shared.stop.load(Ordering::Relaxed) {
        if shared.host.hub().shows("ai.local.") {
            match agents_local::ask(&shared.server, &model) {
                Ok(seen) => {
                    if failing.take().is_some() {
                        shared
                            .host
                            .note("AI activity: the model server answers again");
                    }
                    model = seen
                        .as_ref()
                        .map(|seen| seen.model.clone())
                        .unwrap_or_default();
                    shared.board.local(seen.as_ref());
                }
                Err(why) => {
                    if failing.is_none() {
                        shared.host.note(&format!(
                            "AI activity: the model server at {} does not answer ({why})",
                            agents_local::base(&shared.server)
                        ));
                    }
                    failing = Some(why);
                    model.clear();
                    shared.board.local(None);
                }
            }
        }
        // (stop() wakes it at once)
        let until = Instant::now() + std::time::Duration::from_secs_f64(agents_local::EVERY_S);
        while !shared.stop.load(Ordering::Relaxed) {
            let Some(left) = until.checked_duration_since(Instant::now()) else {
                break;
            };
            std::thread::park_timeout(left);
        }
    }
    shared.board.local(None);
}

fn run(shared: &Arc<Shared>) {
    let mut asking: Option<JoinHandle<()>> = None;
    while !shared.stop.load(Ordering::Relaxed) {
        if !shared.board.if_current(shared.generation, || shared.publish()) { break; }
        // (one program at a time, beside the panel)
        let free = asking.as_ref().is_none_or(JoinHandle::is_finished);
        if free {
            // One CLI worker total, including Antigravity. Agy is opt-in even if no theme
            // is showing AI, and gets its turn when due rather than waiting for eight profiles.
            let agy_due = shared.agy_enabled && shared.next_agy.lock().is_ok_and(|next| *next <= shared.clock());
            if agy_due {
                if let Ok(mut next) = shared.next_agy.lock() { *next = shared.clock() + RETRY_S; }
                let asked = Arc::clone(shared);
                asking = std::thread::Builder::new().name("agents-antigravity".into()).spawn(move || asked.ask_agy()).ok();
            } else if let Some(agent) = shared.due() {
                let asked = Arc::clone(shared);
                asking = std::thread::Builder::new()
                    .name(format!("agents-{}", AGENTS[shared.targets[agent].provider]))
                    .spawn(move || asked.ask(agent))
                    .ok();
            }
        }
        shared.board.wait_changed(TICK_S); // (a hook comes at once)
    }
}

/// Publishes `ai.*` from the board; asks the agents' programs for the plan's usage.
pub struct Agents {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    local: Option<JoinHandle<()>>,
}

fn options() -> Schema {
    vec![
        ("claude_usage", "bool", Value::Bool(true)),
        ("codex_usage", "bool", Value::Bool(true)),
        ("multi_profile_usage", "bool", Value::Bool(false)),
        ("antigravity_usage", "bool", Value::Bool(false)),
        ("claude_profiles", "list", Value::List(Vec::new())),
        ("claude_active_profile", "string", Value::Str(String::new())),
        ("codex_profiles", "list", Value::List(Vec::new())),
        ("codex_active_profile", "string", Value::Str(String::new())),
        ("task", "bool", Value::Bool(true)),
        ("notice", "bool", Value::Bool(false)),
        ("local_server", "string", Value::Str(String::new())),
    ]
}

/// AI activity as a kind of service.
pub fn part() -> Part {
    Part {
        options,
        make: |host, options| {
            let on = |key: &str, default: bool| options.get(key).map_or(default, Value::truthy);
            let server = match options.get("local_server") {
                Some(Value::Str(server)) => server.trim().to_string(),
                _ => String::new(),
            };
            let plans = [usage::configured_profiles(&options, "claude"), usage::configured_profiles(&options, "codex")];
            let scoped = |n: usize| plans[n].as_ref().map_or(true, |plan| !plan.is_empty());
            let board = board();
            let generation = board.begin_polling(scoped(1), scoped(0));
            board.register_profiles(generation, &plans);
            let targets = poll_targets(&plans);
            let next = Mutex::new(vec![0.0; targets.len()]);
            let multi = matches!(options.get("multi_profile_usage"), Some(Value::Bool(true)));
            Ok(Box::new(Agents {
                shared: Arc::new(Shared {
                    host,
                    options: Options {
                        claude_usage: on("claude_usage", true),
                        codex_usage: on("codex_usage", true),
                        task: on("task", true),
                        notice: on("notice", false),
                    },
                    server,
                    board,
                    generation,
                    plans,
                    targets,
                    multi,
                    agy_enabled: matches!(options.get("antigravity_usage"), Some(Value::Bool(true))),
                    next_agy: Mutex::new(0.0),
                    began: Instant::now(),
                    next,
                    states: Mutex::default(),
                    stop: AtomicBool::new(false),
                }),
                thread: None,
                local: None,
            }))
        },
    }
}

impl Service for Agents {
    fn start(&mut self) -> Result<(), String> {
        self.shared.stop.store(false, Ordering::Relaxed);
        let shared = Arc::clone(&self.shared);
        let thread = std::thread::Builder::new()
            .name("service-agents".into())
            .spawn(move || run(&shared));
        self.thread = Some(thread.map_err(|why| why.to_string())?);
        if !self.shared.server.is_empty() {
            let shared = Arc::clone(&self.shared);
            let local = std::thread::Builder::new()
                .name(format!("agents-{LOCAL}"))
                .spawn(move || ask_local(&shared));
            self.local = Some(local.map_err(|why| why.to_string())?);
        }
        Ok(())
    }

    fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.board.end_polling(self.shared.generation);
        self.shared.board.wake();
        if let Some(local) = &self.local {
            local.thread().unpark();
        }
        for thread in [self.thread.take(), self.local.take()]
            .into_iter()
            .flatten()
        {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod multi_scheduler_tests {
    use super::*;
    #[test]
    fn multi_mode_polls_explicit_accounts_even_without_a_theme() {
        let mut options = lp_py::Dict::default();
        let entries = ["a", "b"].into_iter().map(|id| Value::Str(format!(
            "{id}|{}|{id}@example.invalid", std::env::temp_dir().join(format!("aim-scheduler-{id}")).display()
        ))).collect();
        options.insert("codex_profiles".into(), Value::List(entries));
        options.insert("codex_active_profile".into(), Value::Str("b".into()));
        options.insert("multi_profile_usage".into(), Value::Bool(true));
        let plans = [Ok(Vec::new()), usage::configured_profiles(&options, "codex")];
        let targets = poll_targets(&plans);
        assert_eq!(targets.len(), 3);
        assert_eq!(targets[1].profile.as_ref().unwrap().id, "b");
        assert!(targets[1].active && !targets[2].active);
        assert_eq!(due_target(&targets, &[0.0, 0.0, 0.0], [true, true], 5.0, false, true), Some(1));
        assert_eq!(due_target(&targets, &[0.0, 60.0, 0.0], [true, true], 5.0, false, true), Some(2));
        assert_eq!(due_target(&targets, &[0.0, 0.0, 0.0], [true, true], 5.0, false, false), None);
    }
    #[test]
    fn oldest_due_is_fair_and_disabled_is_skipped() {
        let targets = poll_targets(&[Ok(Vec::new()), Ok(Vec::new())]);
        assert_eq!(due_target(&targets, &[0.0, 1.0], [true, true], 5.0, true, false), Some(0));
        assert_eq!(due_target(&targets, &[10.0, 1.0], [true, true], 5.0, true, false), Some(1));
        assert_eq!(due_target(&targets, &[0.0, 1.0], [false, true], 5.0, true, false), Some(1));
        assert_eq!(due_target(&targets, &[0.0, 1.0], [true, true], 5.0, false, true), None);
        assert_eq!(due_target(&targets, &[10.0, 11.0], [true, true], 5.0, true, true), None);
    }
}
