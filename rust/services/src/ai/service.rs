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

use std::collections::{HashMap, HashSet};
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

fn due_agy_slot_index(
    slots: &[crate::agents_agy_slots::AgySlotConfig],
    next: &HashMap<u16, f64>,
    enabled: bool,
    now: f64,
) -> Option<usize> {
    if !enabled || slots.is_empty() {
        return None;
    }
    slots
        .iter()
        .enumerate()
        .filter(|(_, cfg)| next.get(&cfg.slot).copied().unwrap_or(0.0) <= now)
        .min_by(|(_, a), (_, b)| {
            let na = next.get(&a.slot).copied().unwrap_or(0.0);
            let nb = next.get(&b.slot).copied().unwrap_or(0.0);
            na.total_cmp(&nb)
        })
        .map(|(i, _)| i)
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
    agy_multi: bool,
    agy_slots_gen: u64,
    next_agy: Mutex<f64>,
    next_agy_slots: Mutex<HashMap<u16, f64>>,
    last_agy_max_slot: Mutex<u16>,
    last_agy_active_count: Mutex<usize>,
    began: Instant,
    /// when each agent's program is asked next (the service's clock)
    next: Mutex<Vec<f64>>,
    states: Mutex<HashMap<&'static str, String>>,
    stop: AtomicBool,
}

/// Compute Antigravity display summary:
/// `(slot1_profile, active_count, multi_active, compacted_connected_rows)`.
/// Never attributes isolated Slot 2+ names to Slot 1's `ai.antigravity.profile`.
pub(crate) fn agy_display_summary(
    rows: &[lp_py::Dict],
    agy_multi: bool,
) -> (Value, usize, Value, Vec<lp_py::Dict>) {
    let connected: Vec<lp_py::Dict> = rows
        .iter()
        .filter(|row| {
            row.get("id")
                .is_some_and(|v| matches!(v, Value::Str(s) if !s.is_empty()))
        })
        .cloned()
        .collect();
    let profile = connected
        .iter()
        .find(|row| row.get("slot").and_then(Value::to_f64) == Some(1.0))
        .and_then(|row| row.get("id").cloned())
        .unwrap_or(Value::None);
    if !agy_multi {
        return (profile, 0, Value::None, Vec::new());
    }
    let count = connected.len();
    let first_is_slot1 = connected
        .first()
        .and_then(|row| row.get("slot"))
        .and_then(Value::to_f64)
        == Some(1.0);
    let use_multi = count >= 2 || (count == 1 && !first_is_slot1);
    let multi_active = if use_multi {
        Value::int(count as i64)
    } else {
        Value::None
    };
    (profile, count, multi_active, connected)
}

pub(crate) const PANEL_DEFAULT_SLOTS: usize = 5;
pub(crate) const OVERFLOW_ZONE_SLOTS: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OverflowSlot {
    pub id: String,
    pub status: String,
    pub five_hour: Option<f64>,
    pub five_hour_stale: bool,
    pub five_hour_reset: Option<f64>,
    pub week: Option<f64>,
    pub week_stale: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OverflowZone {
    pub host: &'static str,
    pub owner: &'static str,
    pub slots: Vec<OverflowSlot>,
}

fn finite_number(value: Option<&Value>) -> Option<f64> {
    value
        .filter(|v| v.is_number())
        .and_then(Value::to_f64)
        .filter(|v| v.is_finite())
}

fn normalize_overflow_window(
    row: &lp_py::Dict,
    key: &str,
    status: &str,
    max_age: f64,
) -> (Option<f64>, bool) {
    let val = finite_number(row.get(key));
    let age = finite_number(row.get(&format!("{key}_age")));
    if let (Some(v), Some(a)) = (val, age) {
        if (0.0..=100.0).contains(&v) && (0.0..=max_age).contains(&a) {
            return (Some(v), false);
        }
    }
    if val.is_some_and(|v| !(0.0..=100.0).contains(&v)) {
        return (None, false);
    }
    if age.is_some_and(|a| a > max_age) || status == "stale" {
        return (None, true);
    }
    (None, false)
}

fn normalize_overflow_slot(
    row: &lp_py::Dict,
    five_hour_key: &str,
    week_key: &str,
    max_age: f64,
) -> Option<OverflowSlot> {
    let id = row
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())?
        .to_string();
    let status = row
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let (five_hour, five_hour_stale) =
        normalize_overflow_window(row, five_hour_key, &status, max_age);
    let five_hour_reset = finite_number(row.get(&format!("{five_hour_key}_reset")));
    let (week, week_stale) = normalize_overflow_window(row, week_key, &status, max_age);
    Some(OverflowSlot {
        id,
        status,
        five_hour,
        five_hour_stale,
        five_hour_reset,
        week,
        week_stale,
    })
}

fn donor_order(owner: &str) -> [&'static str; 2] {
    match owner {
        "antigravity" => ["claude", "codex"],
        "codex" => ["claude", "antigravity"],
        _ => ["antigravity", "codex"],
    }
}

fn owner_rank(owner: &str) -> usize {
    match owner {
        "antigravity" => 0,
        "claude" => 1,
        _ => 2,
    }
}

pub(crate) fn compute_overflow_zones(
    codex_rows: &[lp_py::Dict],
    codex_multi_active: bool,
    claude_rows: &[lp_py::Dict],
    claude_multi_active: bool,
    agy_rows: &[lp_py::Dict],
    agy_multi_active: bool,
) -> Vec<OverflowZone> {
    let normalize_all = |rows: &[lp_py::Dict], k5: &str, k7: &str, ttl: f64| -> Vec<OverflowSlot> {
        rows.iter()
            .filter_map(|row| normalize_overflow_slot(row, k5, k7, ttl))
            .collect()
    };
    let codex_slots = normalize_all(codex_rows, "five_hour", "week", 900.0);
    let claude_slots = normalize_all(claude_rows, "five_hour", "week", 900.0);
    let agy_slots = normalize_all(agy_rows, "gemini.five_hour", "gemini.week", 300.0);

    let panels: [(&'static str, bool, Vec<OverflowSlot>); 3] = [
        ("antigravity", agy_multi_active, agy_slots),
        ("claude", claude_multi_active, claude_slots),
        ("codex", codex_multi_active, codex_slots),
    ];

    let available: HashSet<&'static str> = panels
        .iter()
        .filter(|(_, multi, slots)| !*multi && slots.len() <= 1)
        .map(|(name, _, _)| *name)
        .collect();

    let mut overflowing: Vec<(&'static str, &[OverflowSlot])> = panels
        .iter()
        .filter(|(_, _, slots)| slots.len() > PANEL_DEFAULT_SLOTS)
        .map(|(name, _, slots)| {
            let extra = &slots[PANEL_DEFAULT_SLOTS..];
            let capped = &extra[..extra.len().min(2 * OVERFLOW_ZONE_SLOTS)];
            (*name, capped)
        })
        .collect();
    overflowing.sort_by(|a, b| {
        b.1.len()
            .cmp(&a.1.len())
            .then_with(|| owner_rank(a.0).cmp(&owner_rank(b.0)))
    });

    let mut used_donors = HashSet::new();
    let mut zones = Vec::new();
    for (owner, extra) in overflowing {
        for chunk in extra.chunks(OVERFLOW_ZONE_SLOTS) {
            let Some(&host) = donor_order(owner)
                .iter()
                .find(|&&candidate| available.contains(candidate) && !used_donors.contains(candidate))
            else {
                break;
            };
            used_donors.insert(host);
            zones.push(OverflowZone {
                host,
                owner,
                slots: chunk.to_vec(),
            });
        }
    }
    zones
}

fn push_overflow_slot_fields(
    out: &mut Vec<(String, Value, &'static str, String)>,
    prefix: &str,
    slot: Option<&OverflowSlot>,
) {
    let id_val = slot.map_or(Value::None, |s| Value::Str(s.id.clone()));
    let id_label = slot.map_or_else(String::new, |s| s.id.clone());
    out.push((format!("{prefix}.id"), id_val, "", id_label));
    out.push((
        format!("{prefix}.status"),
        slot.filter(|s| !s.status.is_empty())
            .map_or(Value::None, |s| Value::Str(s.status.clone())),
        "",
        String::new(),
    ));
    out.push((
        format!("{prefix}.five_hour"),
        slot.and_then(|s| s.five_hour)
            .map_or(Value::None, Value::Float),
        "%",
        String::new(),
    ));
    out.push((
        format!("{prefix}.five_hour_stale"),
        if slot.is_some_and(|s| s.five_hour_stale) {
            Value::int(1)
        } else {
            Value::None
        },
        "",
        String::new(),
    ));
    out.push((
        format!("{prefix}.five_hour_reset"),
        slot.and_then(|s| s.five_hour_reset)
            .map_or(Value::None, Value::Float),
        "s",
        String::new(),
    ));
    out.push((
        format!("{prefix}.week"),
        slot.and_then(|s| s.week).map_or(Value::None, Value::Float),
        "%",
        String::new(),
    ));
    out.push((
        format!("{prefix}.week_stale"),
        if slot.is_some_and(|s| s.week_stale) {
            Value::int(1)
        } else {
            Value::None
        },
        "",
        String::new(),
    ));
}

pub(crate) fn overflow_readings(
    zones: &[OverflowZone],
) -> Vec<(String, Value, &'static str, String)> {
    let mut out = Vec::new();
    let zone_of = |host: &str| zones.iter().find(|z| z.host == host);
    let same_owner_at = |panel: &str, owner: &str| {
        panel == owner || zone_of(panel).is_some_and(|z| z.owner == owner)
    };
    for host in ["codex", "claude", "antigravity"] {
        let zone = zone_of(host);
        out.push((
            format!("ai.overflow.{host}.active"),
            zone.map_or(Value::None, |z| Value::int(z.slots.len() as i64)),
            "",
            String::new(),
        ));
        out.push((
            format!("ai.overflow.{host}.owner"),
            zone.map_or(Value::None, |z| Value::Str(z.owner.into())),
            "",
            String::new(),
        ));
        out.push((
            format!("ai.overflow.{host}.compact"),
            if zone.is_some_and(|z| z.slots.len() >= 2) {
                Value::int(1)
            } else {
                Value::None
            },
            "",
            String::new(),
        ));
        let wing_join = match zone {
            None => Value::None,
            Some(z) => {
                let join = match host {
                    "codex" => {
                        if same_owner_at("claude", z.owner) {
                            "right"
                        } else {
                            "isolated"
                        }
                    }
                    "antigravity" => {
                        if same_owner_at("claude", z.owner) {
                            "left"
                        } else {
                            "isolated"
                        }
                    }
                    "claude" => {
                        let jl = same_owner_at("codex", z.owner);
                        let jr = same_owner_at("antigravity", z.owner);
                        match (jl, jr) {
                            (true, true) => {
                                if z.owner == "antigravity" {
                                    if zone_of("codex").is_some_and(|cz| cz.slots.len() < z.slots.len()) {
                                        "both_from_right_step"
                                    } else {
                                        "both_from_right"
                                    }
                                } else if zone_of("antigravity")
                                    .is_some_and(|az| az.slots.len() < z.slots.len())
                                {
                                    "both_from_left_step"
                                } else {
                                    "both_from_left"
                                }
                            }
                            (_, true) => "right",
                            (true, _) => "left",
                            (false, false) => "isolated",
                        }
                    }
                    _ => "isolated",
                };
                Value::Str(join.into())
            }
        };
        out.push((
            format!("ai.overflow.{host}.wing_join"),
            wing_join,
            "",
            String::new(),
        ));
        for pos in 1..=OVERFLOW_ZONE_SLOTS {
            let slot = zone.and_then(|z| z.slots.get(pos - 1));
            push_overflow_slot_fields(
                &mut out,
                &format!("ai.overflow.{host}.slot.{pos}"),
                slot,
            );
        }
        let (top_slot, bottom_slot) = match zone.map(|z| z.slots.as_slice()) {
            Some([one]) => (None, Some(one)),
            Some([one, two, ..]) => (Some(one), Some(two)),
            _ => (None, None),
        };
        push_overflow_slot_fields(
            &mut out,
            &format!("ai.overflow.{host}.row.top"),
            top_slot,
        );
        push_overflow_slot_fields(
            &mut out,
            &format!("ai.overflow.{host}.row.bottom"),
            bottom_slot,
        );

        let shape = if let Some(z) = zone {
            Value::Str(if z.slots.len() == 1 {
                "donor_1".into()
            } else {
                "donor_2".into()
            })
        } else {
            let left_rows = match host {
                "claude" => zone_of("codex")
                    .filter(|z| z.owner == "claude")
                    .map(|z| z.slots.len()),
                "antigravity" => zone_of("claude")
                    .filter(|z| z.owner == "antigravity")
                    .map(|z| z.slots.len()),
                _ => None,
            };
            let right_rows = match host {
                "codex" => zone_of("claude")
                    .filter(|z| z.owner == "codex")
                    .map(|z| z.slots.len()),
                "claude" => zone_of("antigravity")
                    .filter(|z| z.owner == "claude")
                    .map(|z| z.slots.len()),
                _ => None,
            };
            match (left_rows, right_rows) {
                (Some(l), Some(r)) => Value::Str(format!("ext_lr_{l}_{r}")),
                (Some(l), None) => Value::Str(format!("ext_l{l}")),
                (None, Some(r)) => Value::Str(format!("ext_r{r}")),
                (None, None) => Value::None,
            }
        };
        out.push((format!("ai.panel.{host}.shape"), shape, "", String::new()));
    }
    out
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
        let mut claude_rows = Vec::new();
        let mut codex_rows = Vec::new();
        let mut claude_multi = false;
        let mut codex_multi = false;
        for (n, agent) in AGENTS.iter().enumerate() {
            let profile = self.plans[n].as_ref().ok().and_then(|plan| plan.first());
            readings.push((format!("ai.{agent}.profile"), profile.map_or(Value::None, |p| Value::Str(p.id.clone()))));
            let count = self.plans[n].as_ref().map_or(0, Vec::len);
            let multi = count >= 2;
            let rows = self.plans[n]
                .as_ref()
                .ok()
                .map(|expected| self.board.profile_rows(agent, expected))
                .unwrap_or_default();
            if *agent == "claude" {
                claude_rows = rows;
                claude_multi = multi;
            } else {
                codex_rows = rows;
                codex_multi = multi;
            }
            readings.push((format!("ai.{agent}.slot_count"), Value::int(count as i64)));
            readings.push((
                format!("ai.{agent}.multi_active"),
                if multi {
                    Value::int(count as i64)
                } else {
                    Value::None
                },
            ));
        }
        for (key, value) in readings {
            self.host.publish(&key, value, "", "");
        }
        for (key, value) in self.board.profile_readings().into_iter().chain(self.board.profile_slot_readings()) {
            let unit = if key.ends_with(".five_hour") || key.ends_with(".week") { "%" }
                else if key.ends_with("_age") || key.ends_with("_reset") { "s" } else { "" };
            let label = if key.ends_with(".id") {
                value.as_str().unwrap_or("").to_string()
            } else {
                String::new()
            };
            self.host.publish(&key, value, unit, &label);
        }
        for (key, value) in self.board.agy_fields(self.agy_enabled) {
            let unit = if key.ends_with(".five_hour") || key.ends_with(".week") { "%" }
                else if key.ends_with("_age") || key.ends_with("_reset") { "s" } else { "" };
            self.host.publish(&format!("ai.antigravity.{key}"), value, unit, "");
        }
        // Publish only quota snapshots, not credentials or account emails.
        let agy_rows = crate::agents_agy_multi::merged_rows(self.agy_multi, false);
        let (agy_profile, agy_slot_count, agy_multi_active, agy_active_rows) =
            agy_display_summary(&agy_rows, self.agy_multi);
        let agy_multi = agy_multi_active != Value::None;
        self.host.publish("ai.antigravity.profile", agy_profile, "", "");
        self.host.publish(
            "ai.antigravity.slot_count",
            Value::int(agy_slot_count as i64),
            "",
            "",
        );
        self.host
            .publish("ai.antigravity.multi_active", agy_multi_active, "", "");
        let mut max_slot = 0u16;
        for (n, row) in agy_rows.into_iter().enumerate() {
            let slot_num = row
                .get("slot")
                .and_then(Value::to_f64)
                .filter(|v| *v >= 1.0 && v.fract() == 0.0)
                .map_or((n + 1) as u16, |v| v as u16);
            max_slot = max_slot.max(slot_num);
            for (key, value) in row {
                if key == "slot" {
                    continue;
                }
                let unit = if key.ends_with(".five_hour") || key.ends_with(".week") {
                    "%"
                } else if key.ends_with("_age") || key.ends_with("_reset") {
                    "s"
                } else {
                    ""
                };
                let label = if key == "id" {
                    value.as_str().unwrap_or("").to_string()
                } else {
                    String::new()
                };
                self.host.publish(
                    &format!("ai.antigravity.slots.{slot_num}.{key}"),
                    value,
                    unit,
                    &label,
                );
            }
        }
        if let Ok(mut prev_max) = self.last_agy_max_slot.lock() {
            if max_slot < *prev_max {
                for cleared_slot in (max_slot + 1)..=*prev_max {
                    self.host.publish(&format!("ai.antigravity.slots.{cleared_slot}.id"), Value::None, "", "");
                    self.host.publish(&format!("ai.antigravity.slots.{cleared_slot}.status"), Value::None, "", "");
                    for (_, key, _) in usage::AGY_WINDOWS {
                        for (suffix, unit) in [("", "%"), ("_reset", "s"), ("_age", "s")] {
                            self.host.publish(
                                &format!("ai.antigravity.slots.{cleared_slot}.{key}{suffix}"),
                                Value::None,
                                unit,
                                "",
                            );
                        }
                    }
                }
            }
            *prev_max = max_slot.max(5);
        }
        let overflow_zones = compute_overflow_zones(
            &codex_rows,
            codex_multi,
            &claude_rows,
            claude_multi,
            &agy_active_rows,
            agy_multi,
        );
        for (key, value, unit, label) in overflow_readings(&overflow_zones) {
            self.host.publish(&key, value, unit, &label);
        }
        for (idx, row) in agy_active_rows.into_iter().enumerate() {
            let pos = idx + 1;
            for (key, value) in row {
                if key == "slot" {
                    continue;
                }
                let unit = if key.ends_with(".five_hour") || key.ends_with(".week") {
                    "%"
                } else if key.ends_with("_age") || key.ends_with("_reset") {
                    "s"
                } else {
                    ""
                };
                let label = if key == "id" {
                    value.as_str().unwrap_or("").to_string()
                } else {
                    String::new()
                };
                self.host.publish(
                    &format!("ai.antigravity.active.{pos}.{key}"),
                    value,
                    unit,
                    &label,
                );
            }
        }
        if let Ok(mut prev_active) = self.last_agy_active_count.lock() {
            if agy_slot_count < *prev_active {
                for cleared in (agy_slot_count + 1)..=*prev_active {
                    self.host.publish(
                        &format!("ai.antigravity.active.{cleared}.id"),
                        Value::None,
                        "",
                        "",
                    );
                    self.host.publish(
                        &format!("ai.antigravity.active.{cleared}.status"),
                        Value::None,
                        "",
                        "",
                    );
                    for (_, key, _) in usage::AGY_WINDOWS {
                        for (suffix, unit) in [("", "%"), ("_reset", "s"), ("_age", "s")] {
                            self.host.publish(
                                &format!("ai.antigravity.active.{cleared}.{key}{suffix}"),
                                Value::None,
                                unit,
                                "",
                            );
                        }
                    }
                }
            }
            *prev_active = agy_slot_count;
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

    fn ask_agy_slot(&self, cfg: &crate::agents_agy_slots::AgySlotConfig) {
        let board = crate::agents_agy_slots::agy_slots_board();
        let res = crate::agents_agy_slots::poll_slot(cfg, &self.stop);
        let after = if res.is_ok() { usage::AGY_EVERY_S } else { RETRY_S };
        match res {
            Ok((quotas, live_email)) => {
                let masked = live_email
                    .map(|e| crate::chrome::mask_email(&e))
                    .filter(|m| !m.is_empty())
                    .or_else(|| cfg.email_masked.clone());
                board.record_if_current(self.agy_slots_gen, cfg.slot, &cfg.id, masked, Ok(quotas));
            }
            Err(why) => {
                board.record_if_current(
                    self.agy_slots_gen,
                    cfg.slot,
                    &cfg.id,
                    cfg.email_masked.clone(),
                    Err(&why.reason),
                );
            }
        }
        if let Ok(mut next) = self.next_agy_slots.lock() {
            next.insert(cfg.slot, self.clock() + after);
        }
    }

    fn due_agy_slot(&self) -> Option<crate::agents_agy_slots::AgySlotConfig> {
        if !self.agy_multi {
            return None;
        }
        let slots = crate::agents_agy_slots::configured_slots();
        let now = self.clock();
        let next = self.next_agy_slots.lock().ok()?;
        let idx = due_agy_slot_index(&slots, &next, self.agy_multi, now)?;
        slots.into_iter().nth(idx)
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
            } else if let Some(slot_cfg) = shared.due_agy_slot() {
                if let Ok(mut next) = shared.next_agy_slots.lock() {
                    next.insert(slot_cfg.slot, shared.clock() + RETRY_S);
                }
                let asked = Arc::clone(shared);
                let name = format!("agents-agy-slot-{}", slot_cfg.slot);
                asking = std::thread::Builder::new().name(name).spawn(move || asked.ask_agy_slot(&slot_cfg)).ok();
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
        ("antigravity_multi_usage", "bool", Value::Bool(false)),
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
            let agy_slots_gen = crate::agents_agy_slots::agy_slots_board().begin_polling();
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
                    agy_multi: matches!(options.get("antigravity_multi_usage"), Some(Value::Bool(true))),
                    agy_slots_gen,
                    next_agy: Mutex::new(0.0),
                    next_agy_slots: Mutex::new(HashMap::new()),
                    last_agy_max_slot: Mutex::new(5),
                    last_agy_active_count: Mutex::new(0),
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
        crate::agents_agy_slots::agy_slots_board().end_polling(self.shared.agy_slots_gen);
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

    #[test]
    fn due_agy_slot_picks_oldest_due_slot_when_enabled() {
        let mk = |slot: u16| crate::agents_agy_slots::AgySlotConfig {
            slot,
            id: format!("G{slot}"),
            backend: if slot == 1 { "primary" } else { "isolated" }.into(),
            chrome_profile: "Default".into(),
            email_hash: None,
            email_masked: None,
            connected_at: 100.0,
        };
        let slots = vec![mk(1), mk(3), mk(5)];
        let next: HashMap<u16, f64> = [(1, 10.0), (3, 2.0), (5, 1.0)].into_iter().collect();
        assert_eq!(due_agy_slot_index(&slots, &next, false, 5.0), None);
        assert_eq!(due_agy_slot_index(&slots, &next, true, 5.0), Some(2));
        let next2: HashMap<u16, f64> = [(1, 10.0), (3, 2.0), (5, 200.0)].into_iter().collect();
        assert_eq!(due_agy_slot_index(&slots, &next2, true, 5.0), Some(1));
        let next3: HashMap<u16, f64> = [(1, 10.0), (3, 20.0), (5, 200.0)].into_iter().collect();
        assert_eq!(due_agy_slot_index(&slots, &next3, true, 5.0), None);
    }

    #[test]
    fn test_regression_due_agy_slot_schedules_slot_six_and_higher() {
        let mk = |slot: u16| crate::agents_agy_slots::AgySlotConfig {
            slot,
            id: format!("G{slot}"),
            backend: if slot == 1 { "primary" } else { "isolated" }.into(),
            chrome_profile: "Default".into(),
            email_hash: None,
            email_masked: None,
            connected_at: 100.0,
        };
        let slots = vec![mk(1), mk(6), mk(8)];
        let next: HashMap<u16, f64> = [(1, 200.0), (6, 20.0)].into_iter().collect();
        // Slot 8 has not been scheduled yet (defaults to 0.0 <= 5.0), so it is picked first.
        assert_eq!(due_agy_slot_index(&slots, &next, true, 5.0), Some(2));
        let next2: HashMap<u16, f64> = [(1, 200.0), (6, 2.0), (8, 200.0)].into_iter().collect();
        assert_eq!(due_agy_slot_index(&slots, &next2, true, 5.0), Some(1));
    }

    #[test]
    fn test_regression_agy_display_summary_names_slot1_and_compacts_multi_slots() {
        let mk_row = |slot: i64, id: Option<&str>| {
            let mut d = lp_py::Dict::default();
            d.insert("slot".into(), Value::int(slot));
            d.insert(
                "id".into(),
                id.map_or(Value::None, |s| Value::Str(s.into())),
            );
            d.insert(
                "status".into(),
                Value::Str(if id.is_some() { "current" } else { "empty" }.into()),
            );
            d
        };

        // 0 connected slots
        let empty = vec![mk_row(1, None), mk_row(2, None)];
        let (p, c, m, a) = agy_display_summary(&empty, true);
        assert_eq!(p, Value::None);
        assert_eq!(c, 0);
        assert_eq!(m, Value::None);
        assert!(a.is_empty());

        // Slot 1 only -> single mode, named
        let slot1_only = vec![mk_row(1, Some("Acc1")), mk_row(2, None)];
        let (p, c, m, a) = agy_display_summary(&slot1_only, true);
        assert_eq!(p, Value::Str("Acc1".into()));
        assert_eq!(c, 1);
        assert_eq!(m, Value::None);
        assert_eq!(a.len(), 1);

        // Slot 1 + Slot 2 -> multi mode
        let two = vec![mk_row(1, Some("Acc1")), mk_row(2, Some("Acc2"))];
        let (p, c, m, a) = agy_display_summary(&two, true);
        assert_eq!(p, Value::Str("Acc1".into()));
        assert_eq!(c, 2);
        assert_eq!(m, Value::int(2));
        assert_eq!(a.len(), 2);

        // Gap compaction: Slot 1 + Slot 3 with Slot 2 empty -> compacted to 2 active rows
        let gapped = vec![
            mk_row(1, Some("Acc1")),
            mk_row(2, None),
            mk_row(3, Some("Acc3")),
        ];
        let (p, c, m, a) = agy_display_summary(&gapped, true);
        assert_eq!(p, Value::Str("Acc1".into()));
        assert_eq!(c, 2);
        assert_eq!(m, Value::int(2));
        assert_eq!(a[0].get("id").and_then(Value::as_str), Some("Acc1"));
        assert_eq!(a[1].get("id").and_then(Value::as_str), Some("Acc3"));

        // Isolated-only anti-misattribution: Slot 1 empty + Slot 2 connected -> profile=None, multi_active=1
        let isolated_only = vec![mk_row(1, None), mk_row(2, Some("Acc2"))];
        let (p, c, m, a) = agy_display_summary(&isolated_only, true);
        assert_eq!(p, Value::None);
        assert_eq!(c, 1);
        assert_eq!(m, Value::int(1));
        assert_eq!(a[0].get("id").and_then(Value::as_str), Some("Acc2"));

        // agy_multi = false disables multi_active while preserving Slot 1 profile
        let (p, c, m, a) = agy_display_summary(&two, false);
        assert_eq!(p, Value::Str("Acc1".into()));
        assert_eq!(c, 0);
        assert_eq!(m, Value::None);
        assert!(a.is_empty());
    }

    fn mk_overflow_row(
        id: &str,
        status: &str,
        five_hour: Option<f64>,
        five_hour_age: Option<f64>,
        week: Option<f64>,
        week_age: Option<f64>,
        agy: bool,
    ) -> lp_py::Dict {
        let mut d = lp_py::Dict::default();
        d.insert("id".into(), Value::Str(id.into()));
        d.insert("status".into(), Value::Str(status.into()));
        let (k5, k7) = if agy {
            ("gemini.five_hour", "gemini.week")
        } else {
            ("five_hour", "week")
        };
        d.insert(k5.into(), five_hour.map_or(Value::None, Value::Float));
        d.insert(
            format!("{k5}_age"),
            five_hour_age.map_or(Value::None, Value::Float),
        );
        d.insert(k7.into(), week.map_or(Value::None, Value::Float));
        d.insert(
            format!("{k7}_age"),
            week_age.map_or(Value::None, Value::Float),
        );
        d
    }

    fn find_overflow(
        readings: &[(String, Value, &'static str, String)],
        key: &str,
    ) -> Value {
        readings
            .iter()
            .find(|(k, ..)| k == key)
            .map(|(_, v, ..)| v.clone())
            .unwrap_or_else(|| panic!("missing overflow reading {key}"))
    }

    #[test]
    fn test_bug_overflow_borrowing_and_revert() {
        let single_claude = vec![mk_overflow_row(
            "Claude1",
            "current",
            Some(5.0),
            Some(10.0),
            Some(12.0),
            Some(10.0),
            false,
        )];
        let single_codex = vec![mk_overflow_row(
            "Codex1",
            "current",
            Some(2.0),
            Some(10.0),
            Some(20.0),
            Some(10.0),
            false,
        )];
        let agy_rows = |n: usize| -> Vec<lp_py::Dict> {
            (1..=n)
                .map(|i| {
                    mk_overflow_row(
                        &format!("AGY{i}"),
                        "current",
                        Some(i as f64 * 5.0),
                        Some(10.0),
                        Some(i as f64 * 10.0),
                        Some(10.0),
                        true,
                    )
                })
                .collect()
        };

        // <= 5 AGY accounts: no overflow zones, all active sensors None
        let z5 = compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(5), true);
        assert!(z5.is_empty());
        let r5 = overflow_readings(&z5);
        assert_eq!(find_overflow(&r5, "ai.overflow.claude.active"), Value::None);
        assert_eq!(find_overflow(&r5, "ai.overflow.codex.active"), Value::None);
        assert_eq!(find_overflow(&r5, "ai.overflow.antigravity.active"), Value::None);

        // 6 AGY: borrows 1 slot on Claude
        let z6 = compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(6), true);
        assert_eq!(z6.len(), 1);
        assert_eq!(z6[0].host, "claude");
        assert_eq!(z6[0].owner, "antigravity");
        assert_eq!(z6[0].slots.len(), 1);
        assert_eq!(z6[0].slots[0].id, "AGY6");
        let r6 = overflow_readings(&z6);
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.active"), Value::int(1));
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.owner"), Value::Str("antigravity".into()));
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.slot.1.id"), Value::Str("AGY6".into()));
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.slot.2.id"), Value::None);
        assert_eq!(find_overflow(&r6, "ai.overflow.codex.active"), Value::None);

        // 7 AGY: borrows 2 slots on Claude, Codex untouched
        let z7 = compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(7), true);
        assert_eq!(z7.len(), 1);
        assert_eq!(z7[0].host, "claude");
        assert_eq!(z7[0].slots.len(), 2);
        assert_eq!(z7[0].slots[1].id, "AGY7");

        // 8 and 9 AGY: Claude gets 6..7, Codex gets 8..9 (capped at 9 total)
        let z9 = compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(11), true);
        assert_eq!(z9.len(), 2);
        assert_eq!(z9[0].host, "claude");
        assert_eq!(z9[0].slots.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["AGY6", "AGY7"]);
        assert_eq!(z9[1].host, "codex");
        assert_eq!(z9[1].slots.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["AGY8", "AGY9"]);

        // Revert back to 5 AGY: clears all overflow host readings
        let z_rev = compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(5), true);
        let r_rev = overflow_readings(&z_rev);
        for host in ["codex", "claude", "antigravity"] {
            assert_eq!(find_overflow(&r_rev, &format!("ai.overflow.{host}.active")), Value::None);
            assert_eq!(find_overflow(&r_rev, &format!("ai.overflow.{host}.owner")), Value::None);
            assert_eq!(find_overflow(&r_rev, &format!("ai.overflow.{host}.slot.1.id")), Value::None);
            assert_eq!(find_overflow(&r_rev, &format!("ai.overflow.{host}.slot.2.id")), Value::None);
        }
    }

    #[test]
    fn test_regression_overflow_borrowing_cross_platform_and_stale() {
        let single_codex = vec![mk_overflow_row("Cdx1", "current", Some(1.0), Some(5.0), Some(2.0), Some(5.0), false)];
        let single_claude = vec![mk_overflow_row("Cld1", "current", Some(1.0), Some(5.0), Some(2.0), Some(5.0), false)];
        let single_agy = vec![mk_overflow_row("Agy1", "current", Some(1.0), Some(5.0), Some(2.0), Some(5.0), true)];
        let two_claude = vec![
            mk_overflow_row("Cld1", "current", Some(1.0), Some(5.0), Some(2.0), Some(5.0), false),
            mk_overflow_row("Cld2", "current", Some(3.0), Some(5.0), Some(4.0), Some(5.0), false),
        ];
        let eight_agy: Vec<lp_py::Dict> = (1..=8)
            .map(|i| mk_overflow_row(&format!("AGY{i}"), "current", Some(10.0), Some(10.0), Some(20.0), Some(10.0), true))
            .collect();

        // Busy donor skipped: Claude has 2 accounts -> AGY skips Claude and borrows Codex for #6..#7
        let z_skip = compute_overflow_zones(&single_codex, false, &two_claude, true, &eight_agy, true);
        assert_eq!(z_skip.len(), 1);
        assert_eq!(z_skip[0].host, "codex");
        assert_eq!(z_skip[0].slots.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["AGY6", "AGY7"]);

        // No donor available (all 3 multi_active) -> zero zones
        let z_none = compute_overflow_zones(&two_claude, true, &two_claude, true, &eight_agy, true);
        assert!(z_none.is_empty());

        // Cross-platform: 8 Codex -> borrows Claude (#6..#7) then AGY (#8)
        let eight_codex: Vec<lp_py::Dict> = (1..=8)
            .map(|i| mk_overflow_row(&format!("Cdx{i}"), "current", Some(10.0), Some(10.0), Some(20.0), Some(10.0), false))
            .collect();
        let z_codex = compute_overflow_zones(&eight_codex, true, &single_claude, false, &single_agy, false);
        assert_eq!(z_codex.len(), 2);
        assert_eq!(z_codex[0].host, "claude");
        assert_eq!(z_codex[0].owner, "codex");
        assert_eq!(z_codex[0].slots.len(), 2);
        assert_eq!(z_codex[1].host, "antigravity");
        assert_eq!(z_codex[1].owner, "codex");
        assert_eq!(z_codex[1].slots.len(), 1);

        // Cross-platform: 7 Claude -> borrows AGY (#6..#7)
        let seven_claude: Vec<lp_py::Dict> = (1..=7)
            .map(|i| mk_overflow_row(&format!("Cld{i}"), "current", Some(10.0), Some(10.0), Some(20.0), Some(10.0), false))
            .collect();
        let z_claude = compute_overflow_zones(&single_codex, false, &seven_claude, true, &single_agy, false);
        assert_eq!(z_claude.len(), 1);
        assert_eq!(z_claude[0].host, "antigravity");
        assert_eq!(z_claude[0].owner, "claude");
        assert_eq!(z_claude[0].slots.len(), 2);

        // Stale / missing / out-of-range normalization
        let agy_stale = normalize_overflow_slot(
            &mk_overflow_row("AGY_STALE", "current", Some(25.0), Some(301.0), None, None, true),
            "gemini.five_hour",
            "gemini.week",
            300.0,
        )
        .unwrap();
        assert_eq!(agy_stale.five_hour, None);
        assert!(agy_stale.five_hour_stale);
        assert_eq!(agy_stale.week, None);
        assert!(!agy_stale.week_stale);

        let codex_edge = normalize_overflow_slot(
            &mk_overflow_row("CDX_EDGE", "current", Some(50.0), Some(900.0), Some(60.0), Some(901.0), false),
            "five_hour",
            "week",
            900.0,
        )
        .unwrap();
        assert_eq!(codex_edge.five_hour, Some(50.0));
        assert!(!codex_edge.five_hour_stale);
        assert_eq!(codex_edge.week, None);
        assert!(codex_edge.week_stale);

        let invalid_bounds = normalize_overflow_slot(
            &mk_overflow_row("BAD", "current", Some(-1.0), Some(10.0), Some(101.0), Some(10.0), false),
            "five_hour",
            "week",
            900.0,
        )
        .unwrap();
        assert_eq!(invalid_bounds.five_hour, None);
        assert!(!invalid_bounds.five_hour_stale);
        assert_eq!(invalid_bounds.week, None);
        assert!(!invalid_bounds.week_stale);
    }

    #[test]
    fn test_regression_overflow_row_mapping_and_seamless_panel_shapes() {
        let single_codex = vec![mk_overflow_row("Cdx1", "current", Some(1.0), Some(5.0), Some(2.0), Some(5.0), false)];
        let single_claude = vec![mk_overflow_row("Cld1", "current", Some(1.0), Some(5.0), Some(2.0), Some(5.0), false)];
        let two_claude = vec![
            mk_overflow_row("Cld1", "current", Some(1.0), Some(5.0), Some(2.0), Some(5.0), false),
            mk_overflow_row("Cld2", "current", Some(3.0), Some(5.0), Some(4.0), Some(5.0), false),
        ];
        let agy_rows = |n: usize| -> Vec<lp_py::Dict> {
            (1..=n)
                .map(|i| {
                    let mut row = mk_overflow_row(
                        &format!("AGY{i}"),
                        "current",
                        Some((i * 7) as f64),
                        Some(10.0),
                        Some((i * 9) as f64),
                        Some(10.0),
                        true,
                    );
                    row.insert("gemini.five_hour_reset".into(), Value::Float(1200.0 + i as f64));
                    row
                })
                .collect()
        };

        // 6 AGY -> bottom row on Claude, donor_1 + ext_l1
        let r6 = overflow_readings(&compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(6), true));
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.row.top.id"), Value::None);
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.row.bottom.id"), Value::Str("AGY6".into()));
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.row.bottom.five_hour_reset"), Value::Float(1206.0));
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.compact"), Value::None);
        assert_eq!(find_overflow(&r6, "ai.overflow.claude.wing_join"), Value::Str("right".into()));
        assert_eq!(find_overflow(&r6, "ai.panel.claude.shape"), Value::Str("donor_1".into()));
        assert_eq!(find_overflow(&r6, "ai.panel.antigravity.shape"), Value::Str("ext_l1".into()));
        assert_eq!(find_overflow(&r6, "ai.panel.codex.shape"), Value::None);

        // 7 AGY -> top + bottom on Claude, compact=1, donor_2 + ext_l2
        let r7 = overflow_readings(&compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(7), true));
        assert_eq!(find_overflow(&r7, "ai.overflow.claude.row.top.id"), Value::Str("AGY6".into()));
        assert_eq!(find_overflow(&r7, "ai.overflow.claude.row.bottom.id"), Value::Str("AGY7".into()));
        assert_eq!(find_overflow(&r7, "ai.overflow.claude.compact"), Value::int(1));
        assert_eq!(find_overflow(&r7, "ai.panel.claude.shape"), Value::Str("donor_2".into()));
        assert_eq!(find_overflow(&r7, "ai.panel.antigravity.shape"), Value::Str("ext_l2".into()));

        // 8 AGY -> stepped bridge on Claude (both_from_right_step) and right join on Codex
        let r8 = overflow_readings(&compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(8), true));
        assert_eq!(find_overflow(&r8, "ai.overflow.claude.wing_join"), Value::Str("both_from_right_step".into()));
        assert_eq!(find_overflow(&r8, "ai.overflow.codex.wing_join"), Value::Str("right".into()));
        assert_eq!(find_overflow(&r8, "ai.overflow.codex.row.bottom.id"), Value::Str("AGY8".into()));
        assert_eq!(find_overflow(&r8, "ai.overflow.codex.row.top.id"), Value::None);
        assert_eq!(find_overflow(&r8, "ai.panel.codex.shape"), Value::Str("donor_1".into()));

        // 9 AGY -> full level bridge across all 3 panels
        let r9 = overflow_readings(&compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(9), true));
        assert_eq!(find_overflow(&r9, "ai.overflow.claude.wing_join"), Value::Str("both_from_right".into()));
        assert_eq!(find_overflow(&r9, "ai.overflow.codex.wing_join"), Value::Str("right".into()));
        assert_eq!(find_overflow(&r9, "ai.panel.codex.shape"), Value::Str("donor_2".into()));
        assert_eq!(find_overflow(&r9, "ai.panel.claude.shape"), Value::Str("donor_2".into()));
        assert_eq!(find_overflow(&r9, "ai.panel.antigravity.shape"), Value::Str("ext_l2".into()));

        // AGY borrowing Codex while Claude is busy -> isolated wing on Codex
        let r_iso = overflow_readings(&compute_overflow_zones(&single_codex, false, &two_claude, true, &agy_rows(7), true));
        assert_eq!(find_overflow(&r_iso, "ai.overflow.codex.wing_join"), Value::Str("isolated".into()));
        assert_eq!(find_overflow(&r_iso, "ai.panel.codex.shape"), Value::Str("donor_2".into()));
        assert_eq!(find_overflow(&r_iso, "ai.panel.antigravity.shape"), Value::None);

        // Revert to 5 AGY -> all row/join/compact/shape sensors clear
        let r5 = overflow_readings(&compute_overflow_zones(&single_codex, false, &single_claude, false, &agy_rows(5), true));
        for host in ["codex", "claude", "antigravity"] {
            assert_eq!(find_overflow(&r5, &format!("ai.overflow.{host}.compact")), Value::None);
            assert_eq!(find_overflow(&r5, &format!("ai.overflow.{host}.wing_join")), Value::None);
            assert_eq!(find_overflow(&r5, &format!("ai.overflow.{host}.row.top.id")), Value::None);
            assert_eq!(find_overflow(&r5, &format!("ai.overflow.{host}.row.bottom.id")), Value::None);
            assert_eq!(find_overflow(&r5, &format!("ai.panel.{host}.shape")), Value::None);
        }
    }
}
