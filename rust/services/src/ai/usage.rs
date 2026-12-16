//! In the background: the plan's usage, asked of the agents' own programs
//! (libre_panel/agents.py). Claude Code (2.1.293 and later) answers a headless usage request
//! without a message to the model; Codex's app-server reads its account's limits.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use lp_py::json::Dumps;
use lp_py::{Dict, Value};
use num_bigint::BigInt;

use crate::agents::{epoch, number, percent, FIVE_HOUR, WEEK};

pub const CLAUDE_MIN_VERSION: [u64; 3] = [2, 1, 293];
pub const CLAUDE_EVERY_S: f64 = 180.0;
pub const CODEX_EVERY_S: f64 = 60.0;
const RUN_TIMEOUT_S: f64 = 30.0;
const REQUEST_ID: &str = "libre-panel-usage";

/// `{five_hour|week: (percent used, resets at)}`.
pub type Quotas = IndexMap<&'static str, (f64, Option<f64>)>;

/// No usage from the program; `reason` says why, for Settings: `missing` (not on this PC),
/// `old` (too old to be asked; `version` the one found), `signed_out`, `no_limits` (the
/// account has no plan's limits), "" (anything else).
#[derive(Clone, Debug, PartialEq)]
pub struct UsageError {
    pub text: String,
    pub reason: String,
    pub version: String,
}

impl UsageError {
    fn plain(text: impl Into<String>) -> UsageError {
        UsageError::because(text, "")
    }

    fn because(text: impl Into<String>, reason: &str) -> UsageError {
        UsageError {
            text: text.into(),
            reason: reason.to_string(),
            version: String::new(),
        }
    }
}

fn table<'a>(data: &'a Dict, key: &str) -> Option<&'a Dict> {
    data.get(key).and_then(Value::as_dict)
}

fn entry<'a>(data: Option<&'a Dict>, key: &str) -> Option<&'a Value> {
    data.and_then(|data| data.get(key))
}

fn is_text(value: Option<&Value>, text: &str) -> bool {
    matches!(value, Some(Value::Str(found)) if found == text)
}

fn one_line(value: &Value) -> String {
    lp_py::json::dumps(value, &Dumps::default())
}

/// Claude Code's request for its usage, as one line of JSON.
pub fn claude_request() -> String {
    let mut request = Dict::default();
    request.insert("subtype".into(), Value::Str("get_usage".into()));
    request.insert("skip_behaviors".into(), Value::Bool(true));
    let mut message = Dict::default();
    message.insert("type".into(), Value::Str("control_request".into()));
    message.insert("request_id".into(), Value::Str(REQUEST_ID.into()));
    message.insert("request".into(), Value::Dict(request));
    one_line(&Value::Dict(message))
}

/// The usage in Claude Code's answer (its lines of JSON).
pub fn claude_usage_reply<'a>(
    lines: impl IntoIterator<Item = &'a str>,
) -> Result<Dict, UsageError> {
    for line in lines {
        let message =
            lp_py::json::loads(line).map_err(|_| UsageError::plain("an answer that is no JSON"))?;
        let Some(message) = message.as_dict() else {
            continue;
        };
        let kind = message.get("type");
        if is_text(kind, "system") {
            continue;
        }
        if !is_text(kind, "control_response") {
            let kind = kind.map_or("None".to_string(), Value::str);
            return Err(UsageError::plain(format!("an unexpected answer ({kind})")));
        }
        let response = table(message, "response");
        if !is_text(entry(response, "request_id"), REQUEST_ID) {
            continue;
        }
        return match (entry(response, "subtype"), entry(response, "response")) {
            (subtype, Some(Value::Dict(data))) if is_text(subtype, "success") => Ok(data.clone()),
            _ => Err(UsageError::because(
                "no usage: sign in to Claude Code again, or update it",
                "signed_out",
            )),
        };
    }
    Err(UsageError::plain("no answer"))
}

/// `{five_hour|week: (percent used, resets at)}` of Claude Code's usage answer.
pub fn claude_quotas(data: &Dict) -> Result<Quotas, UsageError> {
    let none = || UsageError::because("the plan reports no limits", "no_limits");
    let limits = table(data, "rate_limits").filter(|limits| !limits.is_empty());
    let available = data.get("rate_limits_available").is_some_and(Value::truthy);
    let (Some(limits), true) = (limits, available) else {
        return Err(none());
    };
    let mut out = Quotas::new();
    for (window, name) in [(FIVE_HOUR, "five_hour"), (WEEK, "seven_day")] {
        let value = table(limits, name);
        if let Some(used) = percent(entry(value, "utilization")) {
            out.insert(window, (used, epoch(entry(value, "resets_at"))));
        }
    }
    if out.is_empty() {
        return Err(none());
    }
    Ok(out)
}

/// `{five_hour|week: (percent, resets at)}` of Codex's `account/rateLimits/read`: its
/// windows by their length (up to 6 hours: the short one; a day and more: the week).
pub fn codex_quotas(data: &Dict) -> Quotas {
    let mut limits = table(data, "rateLimits").filter(|limits| !limits.is_empty());
    if limits.is_none() {
        limits = table(data, "rateLimitsByLimitId").and_then(|by_id| table(by_id, "codex"));
    }
    let mut out = Quotas::new();
    for name in ["primary", "secondary"] {
        let value = limits.and_then(|limits| table(limits, name));
        let used = percent(entry(value, "usedPercent"));
        let minutes = number(entry(value, "windowDurationMins"));
        let (Some(used), Some(minutes)) = (used, minutes) else {
            continue;
        };
        let window = if minutes <= 360.0 {
            FIVE_HOUR
        } else if minutes >= 1440.0 {
            WEEK
        } else {
            continue;
        };
        out.insert(window, (used, epoch(entry(value, "resetsAt"))));
    }
    out
}

/// Today's and this week's tokens of Codex's `account/usage/read` (days as "YYYY-MM-DD").
pub fn codex_tokens(data: &Dict, today: &str, week_start: &str) -> (f64, f64) {
    let (mut day, mut week) = (0.0, 0.0);
    let buckets = data.get("dailyUsageBuckets").and_then(Value::as_list);
    for bucket in buckets.unwrap_or(&[]) {
        let Some(bucket) = bucket.as_dict() else {
            continue;
        };
        let date = match bucket.get("startDate") {
            Some(date) if date.truthy() => date.str(),
            _ => String::new(),
        };
        let tokens = number(bucket.get("tokens"))
            .filter(|tokens| *tokens != 0.0)
            .unwrap_or(0.0);
        if date == today {
            day += tokens;
        }
        if week_start <= date.as_str() && date.as_str() <= today {
            week += tokens;
        }
    }
    (day, week)
}

/// The version a program names first in its `--version` (digits of any script).
pub fn version_of(text: &str) -> Option<Vec<u64>> {
    let mut rest = text.trim_start_matches(lp_py::isspace).chars().peekable();
    let mut parts = Vec::new();
    for n in 0..3 {
        if n > 0 && rest.next() != Some('.') {
            return None;
        }
        let mut part: Option<u64> = None;
        while let Some(digit) = rest.peek().and_then(|ch| lp_py::decimal(*ch)) {
            let so_far = part.unwrap_or(0);
            part = Some(so_far.saturating_mul(10).saturating_add(u64::from(digit)));
            rest.next();
        }
        parts.push(part?);
    }
    Some(parts)
}

pub fn hidden(command: &mut Command) {
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
}

/// On Windows, npm installs `codex.CMD` which goes through `cmd.exe` -> `node.exe` -> `codex.exe`.
/// Resolving directly to the vendor `codex.exe` avoids spawning `cmd.exe`/`node.exe` wrappers.
pub(crate) fn resolve_codex_binary(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let is_batch = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
        if is_batch {
            if let Some(dir) = path.parent() {
                let candidates = [
                    dir.join("node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                    dir.join("node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                    dir.join("node_modules/@openai/codex/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                ];
                for cand in candidates {
                    if cand.is_file() && local_absolute(&cand) {
                        return cand;
                    }
                }
            }
        }
    }
    path.to_path_buf()
}

#[cfg(windows)]
pub(crate) struct ChildJob {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
// SAFETY: Windows Job Object handles are kernel handles usable across threads and closed once on Drop.
unsafe impl Send for ChildJob {}

#[cfg(windows)]
impl Drop for ChildJob {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: handle was returned by CreateJobObjectW and is owned exclusively by this ChildJob.
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
    }
}

#[cfg(windows)]
pub(crate) fn attach_handle_kill_on_close(process_handle: *mut std::ffi::c_void) -> Option<ChildJob> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    if process_handle.is_null() {
        return None;
    }
    // SAFETY: null pointers create an unnamed job object; limit struct is zeroed and sized properly.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
        {
            CloseHandle(job);
            return None;
        }
        if AssignProcessToJobObject(job, process_handle) == 0 {
            CloseHandle(job);
            return None;
        }
        Some(ChildJob { handle: job })
    }
}

#[cfg(windows)]
pub(crate) fn attach_kill_on_close(process: &Child) -> Option<ChildJob> {
    use std::os::windows::io::AsRawHandle;
    attach_handle_kill_on_close(process.as_raw_handle())
}

#[cfg(not(windows))]
pub(crate) struct ChildJob;

#[cfg(not(windows))]
pub(crate) fn attach_kill_on_close(_process: &Child) -> Option<ChildJob> {
    None
}

fn end(mut process: Child, job: Option<ChildJob>) {
    drop(job);
    let _ = process.kill();
    let _ = process.wait();
}

pub fn claude_version(path: &Path) -> Option<Vec<u64>> {
    let mut command = Command::new(path);
    command
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hidden(&mut command);
    let mut process = command.spawn().ok()?;
    let job = attach_kill_on_close(&process);
    let Some(mut output) = process.stdout.take() else {
        end(process, job);
        return None;
    };
    let (done, wait) = channel();
    let reader = std::thread::Builder::new()
        .name("agents-read".into())
        .spawn(move || {
            let mut said = Vec::new();
            let _ = output.read_to_end(&mut said);
            let _ = done.send(said);
        });
    if reader.is_err() {
        end(process, job);
        return None;
    }
    let said = wait.recv_timeout(Duration::from_secs_f64(RUN_TIMEOUT_S));
    end(process, job);
    version_of(&String::from_utf8_lossy(&said.ok()?))
}

/// Claude Code's environment for the usage request: without the switches that would keep it
/// from asking (it counts the request as optional traffic), with its own reports off.
pub fn claude_environment(
    environment: impl IntoIterator<Item = (String, String)>,
) -> Vec<(String, String)> {
    const BLOCKED: [&str; 5] = [
        "DISABLE_TELEMETRY",
        "DISABLE_ERROR_REPORTING",
        "DISABLE_AUTOUPDATER",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
        "CLAUDE_CODE_ENABLE_TELEMETRY",
    ];
    let mut out: Vec<(String, String)> = environment
        .into_iter()
        .filter(|(name, _)| !BLOCKED.contains(&lp_py::upper(name).as_str()))
        .collect();
    for (name, value) in [
        ("DISABLE_TELEMETRY", "1"),
        ("DISABLE_ERROR_REPORTING", "1"),
        ("DISABLE_AUTOUPDATER", "1"),
        ("CLAUDE_CODE_ENABLE_TELEMETRY", "0"),
    ] {
        out.push((name.to_string(), value.to_string()));
    }
    out
}

/// An answer's `id` where it is a whole number.
fn id_of(message: &Dict) -> Option<BigInt> {
    match message.get("id")? {
        Value::Int(id) => Some(id.clone()),
        Value::Bool(id) => Some(BigInt::from(u8::from(*id))),
        _ => None,
    }
}

/// Whether a line is one of the `wanted` answers: with `ids` a reply with an `id`, else any
/// message that is not a system one.
fn answers(line: &str, ids: bool) -> bool {
    let Ok(Value::Dict(message)) = lp_py::json::loads(line) else {
        return false;
    };
    if ids {
        return id_of(&message).is_some();
    }
    match message.get("type") {
        None | Some(Value::None) => false,
        kind => !is_text(kind, "system"),
    }
}

/// Why a program could not be started, as Python words an OSError.
fn os_error(why: &std::io::Error, path: &Path) -> String {
    let text = why.to_string();
    let plain = text.split(" (os error ").next().unwrap_or(&text);
    let named = lp_py::repr(&path.to_string_lossy());
    match why.raw_os_error() {
        Some(code) if cfg!(windows) => format!("[WinError {code}] {plain}: {named}"),
        Some(code) => format!("[Errno {code}] {plain}: {named}"),
        None => text,
    }
}

/// Starts `command`, writes `requests` (a line each) and gathers the lines it answers until
/// `wanted` answers came (with `ids`: replies with an `id`; else any line that is not a
/// system message), or the time is up; then ends it.
pub fn exchange(
    command: &[String],
    requests: &[String],
    environment: Option<Vec<(String, String)>>,
    wanted: usize,
    ids: bool,
) -> Result<Vec<String>, UsageError> {
    let path = Path::new(&command[0]);
    let mut start = Command::new(path);
    start
        .args(&command[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(environment) = environment {
        start.env_clear().envs(environment);
    }
    hidden(&mut start);
    let mut process = start.spawn().map_err(|why| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        UsageError::plain(format!("cannot start {name}: {}", os_error(&why, path)))
    })?;
    let job = attach_kill_on_close(&process);
    let (Some(mut input), Some(output)) = (process.stdin.take(), process.stdout.take()) else {
        end(process, job);
        return Ok(Vec::new());
    };
    let (say, lines) = channel::<Option<String>>();
    let reader = std::thread::Builder::new()
        .name("agents-read".into())
        .spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                let mut line = Vec::new();
                match output.read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                if line.ends_with(b"\r\n") {
                    line.truncate(line.len() - 2);
                    line.push(b'\n');
                }
                let Ok(line) = String::from_utf8(line) else {
                    return;
                };
                if say.send(Some(line)).is_err() {
                    return;
                }
            }
            let _ = say.send(None);
        });
    let mut got = Vec::new();
    let written = requests
        .iter()
        .try_for_each(|request| input.write_all(format!("{request}\n").as_bytes()))
        .and_then(|()| input.flush());
    if reader.is_ok() && written.is_ok() {
        let deadline = Instant::now() + Duration::from_secs_f64(RUN_TIMEOUT_S);
        let mut count = 0;
        while count < wanted {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let line = match lines.recv_timeout(left) {
                Ok(Some(line)) => line,
                Ok(None) | Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            };
            count += usize::from(answers(&line, ids));
            got.push(line);
        }
    }
    drop(input);
    end(process, job);
    Ok(got)
}

/// The plan's usage from Claude Code itself: a headless usage request, no message to the
/// model, nothing kept of the session.
pub fn ask_claude(path: &Path) -> Result<Quotas, UsageError> {
    let version = claude_version(path);
    if !version
        .as_ref()
        .is_some_and(|v| v[..] >= CLAUDE_MIN_VERSION[..])
    {
        let found = version.map_or(String::new(), |version| {
            let parts: Vec<String> = version.iter().map(u64::to_string).collect();
            parts.join(".")
        });
        let here = if found.is_empty() {
            "no version"
        } else {
            &found
        };
        return Err(UsageError {
            text: format!("Claude Code 2.1.293 or later answers in the background (here: {here})"),
            reason: "old".into(),
            version: found,
        });
    }
    let mut command = vec![path.to_string_lossy().into_owned()];
    command.extend(
        [
            "--safe-mode",
            "--no-session-persistence",
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ]
        .map(String::from),
    );
    let environment = claude_environment(std::env::vars_os().map(|(name, value)| {
        (
            name.to_string_lossy().into_owned(),
            value.to_string_lossy().into_owned(),
        )
    }));
    let lines = exchange(&command, &[claude_request()], Some(environment), 1, false)?;
    claude_quotas(&claude_usage_reply(lines.iter().map(String::as_str))?)
}

/// What Libre Panel says to Codex's app-server, a line each.
pub fn codex_requests() -> Vec<String> {
    let dict = |items: Vec<(&str, Value)>| {
        Value::Dict(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    };
    let text = |value: &str| Value::Str(value.to_string());
    let info = dict(vec![
        ("name", text("libre_panel")),
        ("version", text("1.0")),
    ]);
    let asks = |id: i64, method: &str| {
        dict(vec![
            ("id", Value::int(id)),
            ("method", text(method)),
            ("params", dict(vec![])),
        ])
    };
    vec![
        one_line(&dict(vec![
            ("id", Value::int(1)),
            ("method", text("initialize")),
            ("params", dict(vec![("clientInfo", info)])),
        ])),
        one_line(&dict(vec![
            ("method", text("initialized")),
            ("params", dict(vec![])),
        ])),
        one_line(&asks(2, "account/rateLimits/read")),
        one_line(&asks(3, "account/usage/read")),
    ]
}

/// The account's limits (and its daily tokens where Codex has them) in the app-server's
/// answers.
pub fn codex_reply<'a>(
    lines: impl IntoIterator<Item = &'a str>,
) -> Result<(Quotas, Option<Dict>), UsageError> {
    let mut replies: IndexMap<BigInt, Dict> = IndexMap::new();
    for line in lines {
        if let Ok(Value::Dict(message)) = lp_py::json::loads(line) {
            if let Some(id) = id_of(&message) {
                replies.insert(id, message);
            }
        }
    }
    let result = |id: i64| {
        replies
            .get(&BigInt::from(id))
            .and_then(|r| table(r, "result"))
    };
    let Some(limits) = result(2) else {
        return Err(UsageError::because(
            "Codex reports no limits: sign in to Codex with ChatGPT",
            "signed_out",
        ));
    };
    Ok((codex_quotas(limits), result(3).cloned()))
}

pub fn ask_codex(path: &Path) -> Result<(Quotas, Option<Dict>), UsageError> {
    let resolved = resolve_codex_binary(path);
    let command = [resolved.to_string_lossy().into_owned(), "app-server".into()];
    let lines = exchange(&command, &codex_requests(), None, 3, true)?;
    codex_reply(lines.iter().map(String::as_str))
}

// AI Monitor: explicit local Codex profiles. An ID is a label, not evidence of identity.
// No OAuth token, auth.json content, password or browser session is read by the monitor.
#[derive(Clone, PartialEq, Eq)]
pub struct CodexProfile {
    pub id: String,
    home: PathBuf,
    email: String,
}

pub fn local_absolute(path: &Path) -> bool {
    if !path.is_absolute() { return false; }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
    }
    #[cfg(not(windows))]
    { true }
}

pub fn selected_codex_profile(entries: &[Value], active: &str) -> Result<Option<CodexProfile>, String> {
    selected_profile(entries, active, "Codex")
}

pub fn selected_claude_profile(entries: &[Value], active: &str) -> Result<Option<CodexProfile>, String> {
    selected_profile(entries, active, "Claude")
}

fn selected_profile(entries: &[Value], active: &str, provider: &str) -> Result<Option<CodexProfile>, String> {
    profile_plan(entries, active, provider, false).map(|profiles| profiles.into_iter().next())
}

// The first profile is always the active one, including in multi-account mode.
// A malformed registry never falls back to the default CLI login.
fn profile_plan(entries: &[Value], active: &str, provider: &str, all: bool) -> Result<Vec<CodexProfile>, String> {
    let active = active.trim();
    if entries.is_empty() && active.is_empty() {
        return Ok(Vec::new()); // Legacy mode, explicitly no profile registry.
    }
    if entries.len() > 64 || active.is_empty() {
        return Err(format!("Choose a registered {provider} profile (maximum 64)."));
    }
    let mut ids = std::collections::HashSet::new();
    let mut homes = std::collections::HashSet::new();
    let mut emails = std::collections::HashSet::new();
    let mut found = None;
    let mut others = Vec::new();
    for entry in entries {
        let Some(entry) = entry.as_str() else {
            return Err(format!("Invalid {provider} profile entry."));
        };
        let parts: Vec<_> = entry.split('|').map(str::trim).collect();
        if parts.len() != 3 {
            return Err(format!("{provider} profile format: id | absolute folder | expected email"));
        }
        let (id, folder, email) = (parts[0], parts[1], parts[2]);
        let home = PathBuf::from(folder);
        let valid_id = !id.is_empty() && id.len() <= 32 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
        let valid_email = email.len() <= 254 && email.split_once('@').is_some_and(|(a,b)| !a.is_empty() && !b.is_empty() && !b.contains('@')) && !email.chars().any(|c| c.is_whitespace() || c.is_control());
        if !valid_id || !local_absolute(&home) || folder.len() > 1024 || folder.chars().any(char::is_control) || !valid_email {
            return Err(format!("Invalid {provider} profile ID, absolute folder or expected email."));
        }
        // IDs are unique case-insensitively. Resolve existing directories to detect aliases;
        // missing folders are permitted in the registry, never in a live poll.
        let key = std::fs::canonicalize(&home).unwrap_or_else(|_| home.clone());
        if !local_absolute(&key) { return Err(format!("{provider} profile folder must be local.")); }
        let key = key.to_string_lossy();
        let key = if cfg!(windows) { key.to_ascii_lowercase() } else { key.into_owned() };
        if !ids.insert(id.to_ascii_lowercase()) || !homes.insert(key) || !emails.insert(email.to_ascii_lowercase()) {
            return Err(format!("Duplicate {provider} profile ID, folder or account email."));
        }
        let profile = CodexProfile { id: id.into(), home, email: email.into() };
        if id.eq_ignore_ascii_case(active) {
            found = Some(profile);
        } else {
            others.push(profile);
        }
    }
    let mut plan = vec![found.ok_or_else(|| format!("Selected {provider} profile is not registered."))?];
    if all {
        plan.extend(others);
    }
    Ok(plan)
}

/// Shared by polling and Settings, so both validate the same configuration.
pub fn configured_profiles(options: &Dict, agent: &str) -> Result<Vec<CodexProfile>, String> {
    let provider = if agent == "claude" { "Claude" } else { "Codex" };
    let entries = match options.get(&format!("{agent}_profiles")) {
        None => &[][..],
        Some(Value::List(entries)) => entries.as_slice(),
        _ => return Err(format!("Invalid {provider} profile registry.")),
    };
    let active = match options.get(&format!("{agent}_active_profile")) {
        None => "",
        Some(Value::Str(id)) => id.as_str(),
        _ => return Err(format!("Invalid {provider} active profile ID.")),
    };
    let all = match options.get("multi_profile_usage") {
        None | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        _ => return Err("Invalid multi-profile setting.".into()),
    };
    profile_plan(entries, active, provider, all)
}

/// Deliberately inherit only OS/runtime variables. Never inherit API keys, external auth
/// tokens, provider endpoint overrides, CODEX_HOME or arbitrary CLI feature switches.
fn profile_environment(environment: impl IntoIterator<Item = (String, String)>, home: &Path) -> Vec<(String, String)> {
    const OS: &[&str] = &["PATH", "PATHEXT", "SYSTEMROOT", "WINDIR", "SYSTEMDRIVE", "COMSPEC", "TEMP", "TMP", "TMPDIR", "USERPROFILE", "HOME", "HOMEDRIVE", "HOMEPATH", "APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "PROGRAMFILES", "PROGRAMFILES(X86)", "PROGRAMW6432", "USER", "USERNAME", "LOGNAME", "LANG", "LC_ALL"];
    let mut env: Vec<_> = environment.into_iter().filter(|(name, _)| OS.contains(&name.to_ascii_uppercase().as_str())).collect();
    env.push(("CODEX_HOME".into(), home.to_string_lossy().into_owned()));
    env
}

fn claude_profile_environment(environment: impl IntoIterator<Item = (String, String)>, home: &Path) -> Vec<(String, String)> {
    let mut env = profile_environment(environment, home);
    env.retain(|(key, _)| key != "CODEX_HOME");
    env.push(("CLAUDE_CONFIG_DIR".into(), home.to_string_lossy().into_owned()));
    claude_environment(env)
}

fn profile_error(text: &str, reason: &str) -> UsageError {
    UsageError::because(text, reason)
}

fn profile_identity(result: &Dict, profile: &CodexProfile) -> Result<Dict, UsageError> {
    let Some(account) = table(result, "account") else {
        return Err(profile_error("Sign in to the selected Codex folder.", "signed_out"));
    };
    if !is_text(account.get("type"), "chatgpt") {
        return Err(profile_error("The selected Codex profile is not a ChatGPT login.", "profile_mismatch"));
    }
    if !matches!(account.get("email"), Some(Value::Str(email)) if email.eq_ignore_ascii_case(&profile.email)) {
        return Err(profile_error("Codex account does not match the selected profile.", "profile_mismatch"));
    }
    Ok(account.clone())
}

/// Sequential JSON-RPC, checking identity before and after the limits request. This
/// does not identify different workspaces of the same email; such use is not supported.
/// A transport error or account change fails closed instead of falling back to default.
fn profile_flow(
    profile: &CodexProfile,
    mut rpc: impl FnMut(&str, Option<i64>) -> Result<Dict, UsageError>,
) -> Result<Quotas, UsageError> {
    let req = codex_requests();
    rpc(&req[0], Some(1))?;
    rpc(&req[1], None)?;
    let first = rpc(r#"{"id":4,"method":"account/read","params":{"refreshToken":false}}"#, Some(4))?;
    let before = profile_identity(&first, profile)?;
    let limits = rpc(&req[2], Some(2))?;
    let last = rpc(r#"{"id":5,"method":"account/read","params":{"refreshToken":false}}"#, Some(5))?;
    let after = profile_identity(&last, profile)?;
    if before != after {
        return Err(profile_error("Codex account changed during polling.", "profile_mismatch"));
    }
    let quotas = codex_quotas(&limits);
    if quotas.is_empty() {
        return Err(profile_error("The selected account reports no limits.", "no_limits"));
    }
    Ok(quotas)
}

pub fn codex_profile_env(home: &Path) -> Vec<(String, String)> {
    profile_environment(
        std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))),
        home,
    )
}

pub fn claude_profile_env(home: &Path) -> Vec<(String, String)> {
    claude_profile_environment(std::env::vars(), home)
}

/// Read the signed-in ChatGPT email of an isolated `CODEX_HOME` folder via `codex app-server`.
/// Returns `Ok(None)` if not signed in yet.
pub fn read_codex_profile_email(
    path: &Path,
    home: &Path,
    stop: &std::sync::atomic::AtomicBool,
) -> Result<Option<String>, UsageError> {
    use std::sync::atomic::Ordering;
    if stop.load(Ordering::Relaxed) {
        return Err(profile_error("Codex profile check stopped.", "profile_transport"));
    }
    let canon = std::fs::canonicalize(home)
        .map_err(|_| profile_error("Selected Codex folder is not available.", "profile_invalid"))?;
    if !canon.is_dir() || !local_absolute(&canon) {
        return Err(profile_error("Selected Codex folder is not a local directory.", "profile_invalid"));
    }
    let resolved = resolve_codex_binary(path);
    let mut start = Command::new(&resolved);
    start
        .arg("app-server")
        .current_dir(&canon)
        .env_clear()
        .envs(codex_profile_env(&canon))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hidden(&mut start);
    let mut process = start
        .spawn()
        .map_err(|_| profile_error("Cannot start Codex CLI.", "profile_transport"))?;
    let job = attach_kill_on_close(&process);
    let result = (|| {
        let mut input = process
            .stdin
            .take()
            .ok_or_else(|| profile_error("Codex input unavailable.", "profile_transport"))?;
        let output = process
            .stdout
            .take()
            .ok_or_else(|| profile_error("Codex output unavailable.", "profile_transport"))?;
        let (send, receive) = std::sync::mpsc::sync_channel::<String>(32);
        std::thread::Builder::new()
            .name("codex-email-read".into())
            .spawn(move || {
                let mut output = BufReader::new(output);
                loop {
                    let mut bytes = Vec::new();
                    match (&mut output).take(1024 * 1024 + 1).read_until(b'\n', &mut bytes) {
                        Ok(0) | Err(_) => break,
                        Ok(n) if n > 1024 * 1024 => break,
                        _ => {}
                    }
                    let Ok(line) = String::from_utf8(bytes) else { break; };
                    if send.send(line).is_err() { break; }
                }
            })
            .map_err(|_| profile_error("Codex reader unavailable.", "profile_transport"))?;
        let deadline = Instant::now() + Duration::from_secs_f64(RUN_TIMEOUT_S);
        let reqs = codex_requests();
        let mut rpc = |request: &str, id: Option<i64>| -> Result<Dict, UsageError> {
            if stop.load(Ordering::Relaxed) {
                return Err(profile_error("Codex profile check stopped.", "profile_transport"));
            }
            input
                .write_all(request.as_bytes())
                .and_then(|_| input.write_all(b"\n"))
                .and_then(|_| input.flush())
                .map_err(|_| profile_error("Codex request failed.", "profile_transport"))?;
            let Some(id) = id else { return Ok(Dict::default()); };
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(profile_error("Codex timed out.", "profile_transport"));
                }
                if stop.load(Ordering::Relaxed) {
                    return Err(profile_error("Codex profile check stopped.", "profile_transport"));
                }
                let line = match receive.recv_timeout(left.min(Duration::from_millis(250))) {
                    Ok(line) => line,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => {
                        return Err(profile_error("Codex did not answer.", "profile_transport"))
                    }
                };
                let Ok(Value::Dict(message)) = lp_py::json::loads(&line) else { continue; };
                if id_of(&message) != Some(BigInt::from(id)) {
                    continue;
                }
                return table(&message, "result")
                    .cloned()
                    .ok_or_else(|| profile_error("Codex rejected request.", "profile_transport"));
            }
        };
        rpc(&reqs[0], Some(1))?;
        rpc(&reqs[1], None)?;
        let res = rpc(
            r#"{"id":4,"method":"account/read","params":{"refreshToken":false}}"#,
            Some(4),
        )?;
        let Some(account) = table(&res, "account") else {
            return Ok(None);
        };
        if !is_text(account.get("type"), "chatgpt") {
            return Err(profile_error(
                "Only ChatGPT subscription accounts are supported (not API keys).",
                "profile_mismatch",
            ));
        }
        let email = account
            .get("email")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .ok_or_else(|| profile_error("Codex did not return account email.", "profile_mismatch"))?;
        Ok(Some(email.to_string()))
    })();
    end(process, job);
    result
}

/// Read the signed-in Claude.ai email of an isolated `CLAUDE_CONFIG_DIR` folder.
/// Returns `Ok(None)` if not signed in yet.
pub fn read_claude_profile_email(
    path: &Path,
    home: &Path,
    stop: &std::sync::atomic::AtomicBool,
) -> Result<Option<String>, UsageError> {
    let canon = std::fs::canonicalize(home)
        .map_err(|_| profile_error("Selected Claude folder is not available.", "profile_invalid"))?;
    if !canon.is_dir() || !local_absolute(&canon) {
        return Err(profile_error("Selected Claude folder is not a local directory.", "profile_invalid"));
    }
    let env = claude_profile_env(&canon);
    let deadline = Instant::now() + Duration::from_secs_f64(RUN_TIMEOUT_S * 2.0);
    let ver = scoped_claude_command(path, &canon, &env, &["--version"], None, stop, deadline)?.join("");
    if !version_of(&ver).is_some_and(|v| v[..] >= CLAUDE_MIN_VERSION[..]) {
        return Err(profile_error(
            "Claude Code 2.1.293 or later is required.",
            "old",
        ));
    }
    let lines = match scoped_claude_command(path, &canon, &env, &["auth", "status"], None, stop, deadline) {
        Ok(lines) => lines,
        Err(why) if why.reason == "signed_out" => return Ok(None),
        Err(why) => return Err(why),
    };
    let json = lines.join("");
    let Ok(Value::Dict(data)) = lp_py::json::loads(&json) else {
        return Err(profile_error("Claude authentication status was not valid JSON.", "profile_transport"));
    };
    if !matches!(data.get("loggedIn"), Some(Value::Bool(true))) {
        return Ok(None);
    }
    if !is_text(data.get("authMethod"), "claude.ai") || !is_text(data.get("apiProvider"), "firstParty") {
        return Err(profile_error(
            "Only Claude.ai subscription accounts are supported (not API keys/Console).",
            "profile_mismatch",
        ));
    }
    if !data.get("orgId").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
        return Err(profile_error("Claude account is missing an organization ID.", "profile_mismatch"));
    }
    let cfg_dir = data
        .get("configDirectory")
        .and_then(Value::as_str)
        .map(Path::new)
        .filter(|p| local_absolute(p))
        .and_then(|p| std::fs::canonicalize(p).ok());
    if cfg_dir.as_deref() != Some(canon.as_path()) {
        return Err(profile_error("Claude config directory mismatch.", "profile_mismatch"));
    }
    let email = data
        .get("email")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .ok_or_else(|| profile_error("Claude did not return account email.", "profile_mismatch"))?;
    Ok(Some(email.to_string()))
}

/// Only a locally installed trusted CLI runs; policy and credential store stay under its
/// own control. We do not log its stdout, email, tokens or RPC messages.
pub fn ask_codex_profile(path: &Path, profile: &CodexProfile, stop: &std::sync::atomic::AtomicBool) -> Result<Quotas, UsageError> {
    use std::sync::atomic::Ordering;
    if stop.load(Ordering::Relaxed) { return Err(profile_error("Codex profile polling stopped.", "profile_transport")); }
    let home = std::fs::canonicalize(&profile.home).map_err(|_| profile_error("Selected Codex folder is not available.", "profile_invalid"))?;
    if !home.is_dir() || !local_absolute(&home) {
        return Err(profile_error("Selected Codex folder is not a local directory.", "profile_invalid"));
    }
    let resolved = resolve_codex_binary(path);
    let mut start = Command::new(&resolved);
    start.arg("app-server").current_dir(&profile.home).env_clear().envs(profile_environment(std::env::vars_os().filter_map(|(k,v)| Some((k.into_string().ok()?, v.into_string().ok()?))), &profile.home))
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    hidden(&mut start);
    let mut process = start.spawn().map_err(|_| profile_error("Cannot start selected Codex profile.", "profile_transport"))?;
    let job = attach_kill_on_close(&process);
    let result = (|| {
        let mut input = process.stdin.take().ok_or_else(|| profile_error("Codex input unavailable.", "profile_transport"))?;
        let output = process.stdout.take().ok_or_else(|| profile_error("Codex output unavailable.", "profile_transport"))?;
        let (send, receive) = std::sync::mpsc::sync_channel::<String>(32);
        std::thread::Builder::new().name("codex-profile-read".into()).spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                let mut bytes = Vec::new();
                match (&mut output).take(1024 * 1024 + 1).read_until(b'\n', &mut bytes) {
                    Ok(0) | Err(_) => break,
                    Ok(n) if n > 1024 * 1024 => break,
                    _ => {}
                }
                let Ok(line) = String::from_utf8(bytes) else { break; };
                if send.send(line).is_err() { break; }
            }
        }).map_err(|_| profile_error("Codex reader unavailable.", "profile_transport"))?;
        let deadline = Instant::now() + Duration::from_secs_f64(RUN_TIMEOUT_S);
        let mut verified = false;
        profile_flow(profile, |request, id| {
            if stop.load(Ordering::Relaxed) { return Err(profile_error("Codex profile polling stopped.", "profile_transport")); }
            input.write_all(request.as_bytes()).and_then(|_| input.write_all(b"\n")).and_then(|_| input.flush())
                .map_err(|_| profile_error("Codex request failed.", "profile_transport"))?;
            let Some(id) = id else { return Ok(Dict::default()); };
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() { return Err(profile_error("Codex profile timed out.", "profile_transport")); }
                if stop.load(Ordering::Relaxed) { return Err(profile_error("Codex profile polling stopped.", "profile_transport")); }
                let line = match receive.recv_timeout(left.min(Duration::from_millis(250))) {
                    Ok(line) => line,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return Err(profile_error("Codex profile did not answer.", "profile_transport")),
                };
                let Ok(Value::Dict(message)) = lp_py::json::loads(&line) else { continue; };
                if verified && is_text(message.get("method"), "account/updated") {
                    return Err(profile_error("Codex account changed during polling.", "profile_mismatch"));
                }
                if id_of(&message) != Some(BigInt::from(id)) { continue; }
                let result = table(&message, "result").cloned().ok_or_else(|| profile_error("Codex rejected a profile request.", "profile_transport"))?;
                if id == 4 { verified = true; }
                return Ok(result);
            }
        })
    })();
    end(process, job);
    result
}

#[cfg(test)]
mod ai_monitor_profile_tests {
    use super::*;
    fn folder(name: &str) -> PathBuf { std::env::temp_dir().join(name) }
    fn profile(email: &str) -> CodexProfile { CodexProfile { id: "a".into(), home: folder("aim-profile-a"), email: email.into() } }
    fn entry(id: &str, path: &Path, email: &str) -> Value { Value::Str(format!("{id}|{}|{email}", path.display())) }
    fn data(s: &str) -> Dict { lp_py::json::loads(s).unwrap().as_dict().unwrap().clone() }
    fn account(email: &str) -> Dict { data(&format!(r#"{{"account":{{"type":"chatgpt","email":"{email}","planType":"pro"}}}}"#)) }
    fn limits() -> Dict { data(r#"{"rateLimits":{"primary":{"usedPercent":23,"windowDurationMins":300}}}"#) }

    #[test]
    fn profile_registry_selects_exact_id_and_rejects_ambiguous_or_missing_selection() {
        let a = entry("a", &folder("aim-profile-a"), "a@example.invalid");
        let b = entry("b", &folder("aim-profile-b"), "b@example.invalid");
        assert!(selected_codex_profile(&[], "").unwrap().is_none());
        assert_eq!(selected_codex_profile(&[a.clone(), b.clone()], "b").unwrap().unwrap().id, "b");
        assert!(selected_codex_profile(&[a.clone(), b], "").is_err());
        assert!(selected_codex_profile(&[a.clone()], "missing").is_err());
        assert!(selected_codex_profile(&[a.clone(), entry("A", &folder("aim-profile-b"), "b@example.invalid")], "a").is_err());
        assert!(selected_codex_profile(&[a.clone(), entry("b", &folder("aim-profile-a"), "b@example.invalid")], "a").is_err());
        assert!(selected_codex_profile(&[a, entry("b", &folder("aim-profile-b"), "A@example.invalid")], "a").is_err());
        assert!(selected_codex_profile(&[Value::Str("x|relative|x@example.invalid".into())], "x").is_err());
    }
    #[test]
    fn profile_environment_replaces_home_and_discards_credentials_and_overrides() {
        let env = profile_environment([("PATH".into(), "ok".into()), ("codex_home".into(), "wrong".into()), ("OPENAI_API_KEY".into(), "secret".into()), ("CHATGPT_BASE_URL".into(), "wrong".into()), ("ANY_TOKEN".into(), "secret".into())], &folder("aim-profile-a"));
        assert_eq!(env.len(), 2);
        assert_eq!(env[0], ("PATH".into(), "ok".into()));
        assert_eq!(env[1].0, "CODEX_HOME");
        assert_eq!(env[1].1, folder("aim-profile-a").to_string_lossy().into_owned());
    }
    #[test]
    fn profile_flow_verifies_both_sides_and_never_requests_limits_for_wrong_account() {
        let a = profile("a@example.invalid");
        let mut ids = Vec::new();
        let result = profile_flow(&a, |_, id| {
            ids.push(id);
            Ok(match id { Some(4 | 5) => account("a@example.invalid"), Some(2) => limits(), _ => Dict::default() })
        }).unwrap();
        assert_eq!(ids, [Some(1), None, Some(4), Some(2), Some(5)]);
        assert_eq!(result.get(FIVE_HOUR), Some(&(23.0, None)));
        let mut called = false;
        let why = profile_flow(&a, |_, id| {
            if id == Some(2) { called = true; }
            Ok(if id == Some(4) { account("b@example.invalid") } else { Dict::default() })
        }).unwrap_err();
        assert!(!called);
        assert_eq!(why.reason, "profile_mismatch");
        assert!(profile_flow(&a, |_, id| Ok(match id { Some(4) => account("a@example.invalid"), Some(2) => limits(), Some(5) => account("b@example.invalid"), _ => Dict::default() })).is_err());
        assert!(profile_flow(&a, |_, id| Ok(if id == Some(4) { data(r#"{"account":null}"#) } else { Dict::default() })).is_err());
        let b = profile("b@example.invalid");
        let quota_b = profile_flow(&b, |_, id| Ok(match id {
            Some(4 | 5) => account("b@example.invalid"),
            Some(2) => data(r#"{"rateLimits":{"primary":{"usedPercent":71,"windowDurationMins":300}}}"#),
            _ => Dict::default(),
        })).unwrap();
        assert_eq!(quota_b.get(FIVE_HOUR), Some(&(71.0, None)));
        assert_eq!(result.get(FIVE_HOUR), Some(&(23.0, None)));
    }
}

// AI Monitor: only Claude.ai subscription profiles. Never parse credential files.
// The CLI's reported identity is a local sanity check, not cryptographic proof.
#[derive(PartialEq, Eq, Debug)]
struct ClaudeIdentity {
    email: String,
    organization: String,
    subscription: Option<String>,
}

fn claude_identity(data: &Dict, profile: &CodexProfile, home: &Path) -> Result<ClaudeIdentity, UsageError> {
    let mismatch = || profile_error("Claude identity or configuration folder does not match the selected profile.", "profile_mismatch");
    if !matches!(data.get("loggedIn"), Some(Value::Bool(true))) {
        return Err(profile_error("Sign in to the selected Claude folder.", "signed_out"));
    }
    if !is_text(data.get("authMethod"), "claude.ai") || !is_text(data.get("apiProvider"), "firstParty") {
        return Err(mismatch());
    }
    let email = data.get("email").and_then(Value::as_str).filter(|email| email.eq_ignore_ascii_case(&profile.email)).ok_or_else(mismatch)?;
    let organization = data.get("orgId").and_then(Value::as_str).filter(|org| !org.is_empty()).ok_or_else(mismatch)?;
    let folder = data.get("configDirectory").and_then(Value::as_str).map(Path::new).filter(|path| local_absolute(path)).ok_or_else(mismatch)?;
    let folder = std::fs::canonicalize(folder).map_err(|_| mismatch())?;
    if folder != home { return Err(mismatch()); }
    let subscription = data.get("subscriptionType").and_then(Value::as_str).map(str::to_owned);
    Ok(ClaudeIdentity { email: email.to_ascii_lowercase(), organization: organization.into(), subscription })
}

// Bounded stdout and an overall deadline. In status/version mode wait for successful
// exit; in usage mode return only after the matching control response, never send a prompt.
fn scoped_claude_command(
    path: &Path, home: &Path, environment: &[(String, String)], args: &[&str],
    request: Option<&str>, stop: &std::sync::atomic::AtomicBool, deadline: Instant,
) -> Result<Vec<String>, UsageError> {
    use std::sync::atomic::Ordering;
    let failed = || profile_error("Selected Claude profile did not return a valid response.", "profile_transport");
    if stop.load(Ordering::Relaxed) || Instant::now() >= deadline { return Err(failed()); }
    let mut command = Command::new(path);
    command.args(args).current_dir(home).env_clear().envs(environment.iter().cloned())
        .stdin(if request.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped()).stderr(Stdio::null());
    hidden(&mut command);
    let mut process = command.spawn().map_err(|_| failed())?;
    let job = attach_kill_on_close(&process);
    let result = (|| {
        let output = process.stdout.take().ok_or_else(failed)?;
        let (send, receive) = std::sync::mpsc::sync_channel::<Result<String, ()>>(8);
        std::thread::Builder::new().name("claude-profile-read".into()).spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                let mut bytes = Vec::new();
                match (&mut output).take(1024 * 1024 + 1).read_until(b'\n', &mut bytes) {
                    Ok(0) => break,
                    Ok(n) if n <= 1024 * 1024 => {},
                    _ => { let _ = send.send(Err(())); break; }
                }
                let Ok(line) = String::from_utf8(bytes) else { let _ = send.send(Err(())); break; };
                if send.send(Ok(line)).is_err() { break; }
            }
        }).map_err(|_| failed())?;
        let mut input = process.stdin.take();
        if let Some(request) = request {
            let input = input.as_mut().ok_or_else(failed)?;
            input.write_all(request.as_bytes()).and_then(|_| input.write_all(b"\n")).and_then(|_| input.flush()).map_err(|_| failed())?;
        }
        let mut lines = Vec::new();
        let mut size = 0usize;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if stop.load(Ordering::Relaxed) || left.is_zero() { return Err(failed()); }
            match receive.recv_timeout(left.min(Duration::from_millis(200))) {
                Ok(Ok(line)) => {
                    size += line.len();
                    if size > 1024 * 1024 || lines.len() >= 256 { return Err(failed()); }
                    let matched = if request.is_some() {
                        let Ok(Value::Dict(message)) = lp_py::json::loads(&line) else { return Err(failed()); };
                        is_text(message.get("type"), "control_response") && is_text(entry(table(&message, "response"), "request_id"), REQUEST_ID)
                    } else { false };
                    lines.push(line);
                    if matched { return Ok(lines); }
                }
                Ok(Err(())) => return Err(failed()),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        if request.is_some() { return Err(failed()); }
        loop {
            if stop.load(Ordering::Relaxed) || Instant::now() >= deadline { return Err(failed()); }
            match process.try_wait().map_err(|_| failed())? {
                Some(status) if status.success() => return Ok(lines),
                Some(status) if args == ["auth", "status"] && status.code() == Some(1) => {
                    return Err(profile_error("Sign in to the selected Claude folder.", "signed_out"));
                }
                Some(_) => return Err(failed()),
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    })();
    end(process, job);
    result
}

fn claude_profile_flow(
    profile: &CodexProfile, home: &Path,
    mut auth: impl FnMut() -> Result<Dict, UsageError>,
    usage: impl FnOnce() -> Result<Quotas, UsageError>,
) -> Result<Quotas, UsageError> {
    let before = claude_identity(&auth()?, profile, home)?;
    let quotas = usage()?;
    let after = claude_identity(&auth()?, profile, home)?;
    if before != after { return Err(profile_error("Claude account changed during polling.", "profile_mismatch")); }
    Ok(quotas)
}

pub fn ask_claude_profile(path: &Path, profile: &CodexProfile, stop: &std::sync::atomic::AtomicBool) -> Result<Quotas, UsageError> {
    let home = std::fs::canonicalize(&profile.home).map_err(|_| profile_error("Selected Claude folder is not available.", "profile_invalid"))?;
    if !home.is_dir() || !local_absolute(&home) { return Err(profile_error("Selected Claude folder is not a local directory.", "profile_invalid")); }
    let env = claude_profile_environment(std::env::vars(), &home);
    let deadline = Instant::now() + Duration::from_secs_f64(RUN_TIMEOUT_S * 2.0);
    let command = |args: &[&str], request: Option<&str>| scoped_claude_command(path, &home, &env, args, request, stop, deadline);
    let version = command(&["--version"], None)?.join("");
    if !version_of(&version).is_some_and(|v| v[..] >= CLAUDE_MIN_VERSION[..]) {
        return Err(profile_error("Claude Code 2.1.293 or later is required for profile usage.", "old"));
    }
    claude_profile_flow(profile, &home, || {
        let json = command(&["auth", "status"], None)?.join("");
        match lp_py::json::loads(&json) {
            Ok(Value::Dict(data)) => Ok(data),
            _ => Err(profile_error("Claude authentication status was not valid JSON.", "profile_transport")),
        }
    }, || {
        let lines = command(&["--safe-mode", "--no-session-persistence", "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"], Some(&claude_request()))?;
        // Do not log unexpected CLI output, which could include private data.
        let data = claude_usage_reply(lines.iter().map(String::as_str)).map_err(|why| profile_error("Claude profile did not return usage.", if why.reason == "signed_out" { "signed_out" } else { "profile_transport" }))?;
        claude_quotas(&data)
    })
}

#[cfg(test)]
mod ai_monitor_claude_profile_tests {
    use super::*;
    fn home() -> PathBuf { std::fs::canonicalize(std::env::temp_dir()).unwrap() }
    fn profile() -> CodexProfile { CodexProfile { id: "work".into(), home: home(), email: "work@example.invalid".into() } }
    fn status(home: &Path, email: &str, org: &str) -> Dict {
        [("loggedIn".into(), Value::Bool(true)), ("authMethod".into(), Value::Str("claude.ai".into())),
         ("apiProvider".into(), Value::Str("firstParty".into())), ("email".into(), Value::Str(email.into())),
         ("orgId".into(), Value::Str(org.into())), ("configDirectory".into(), Value::Str(home.to_string_lossy().into_owned()))].into_iter().collect()
    }
    #[test]
    fn claude_registry_and_env_are_provider_scoped() {
        let p = profile();
        let entry = Value::Str(format!("work|{}|work@example.invalid", p.home.display()));
        assert_eq!(selected_claude_profile(&[entry], "work").unwrap().unwrap().id, "work");
        let env = claude_profile_environment([("PATH".into(), "ok".into()), ("CLAUDE_CONFIG_DIR".into(), "wrong".into()), ("ANTHROPIC_API_KEY".into(), "secret".into()), ("CLAUDE_CODE_OAUTH_TOKEN".into(), "secret".into()), ("CODEX_HOME".into(), "wrong".into())], &p.home);
        assert!(env.contains(&("CLAUDE_CONFIG_DIR".into(), p.home.to_string_lossy().into_owned())));
        assert!(!env.iter().any(|(k,v)| k == "CODEX_HOME" || v == "secret" || v == "wrong"));
    }
    #[test]
    fn claude_identity_requires_email_org_folder_and_subscription_login() {
        let p = profile();
        let mut data = status(&p.home, "WORK@example.invalid", "org-a");
        assert!(claude_identity(&data, &p, &p.home).is_ok());
        data.insert("email".into(), Value::Str("other@example.invalid".into()));
        assert!(claude_identity(&data, &p, &p.home).is_err());
        let mut data = status(&p.home, &p.email, "org-a");
        data.insert("authMethod".into(), Value::Str("api_key".into()));
        assert!(claude_identity(&data, &p, &p.home).is_err());
        let mut data = status(&p.home, &p.email, "org-a");
        data.remove("configDirectory");
        assert!(claude_identity(&data, &p, &p.home).is_err());
        let data = status(&p.home, &p.email, "");
        assert!(claude_identity(&data, &p, &p.home).is_err());
    }
    #[test]
    fn claude_flow_discards_quota_when_identity_changes_and_never_polls_wrong_account() {
        let p = profile();
        let mut count = 0;
        let result = claude_profile_flow(&p, &p.home, || {
            count += 1;
            Ok(status(&p.home, &p.email, if count == 1 { "org-a" } else { "org-b" }))
        }, || Ok([(FIVE_HOUR, (32.0, None))].into_iter().collect()));
        assert!(result.is_err());
        assert_eq!(count, 2);
        assert!(claude_profile_flow(&p, &p.home, || Ok(status(&p.home, "wrong@example.invalid", "org-a")), || panic!("wrong account was polled")).is_err());
        let good = claude_profile_flow(&p, &p.home, || Ok(status(&p.home, &p.email, "org-a")), || Ok([(FIVE_HOUR, (32.0, None))].into_iter().collect())).unwrap();
        assert_eq!(good.get(FIVE_HOUR), Some(&(32.0, None)));
    }
}

#[cfg(test)]
mod multi_profile_plan_tests {
    use super::*;
    fn entry(id: &str) -> Value {
        let path = std::env::temp_dir().join(format!("aim-multi-{id}"));
        Value::Str(format!("{id} | {} | {id}@example.invalid", path.display()))
    }
    #[test]
    fn active_first_and_legacy_unchanged() {
        let entries = [entry("one"), entry("two"), entry("three")];
        let single = profile_plan(&entries, "two", "Codex", false).unwrap();
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].id, "two");
        let all = profile_plan(&entries, "two", "Codex", true).unwrap();
        assert_eq!(all.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["two", "one", "three"]);
        assert!(profile_plan(&[], "", "Claude", true).unwrap().is_empty());
    }
    #[test]
    fn multi_mode_is_bounded_and_fails_closed() {
        let entries = [entry("one"), entry("two"), entry("three"), entry("four"), entry("five")];
        assert_eq!(profile_plan(&entries, "one", "Claude", true).unwrap().len(), 5);
        assert_eq!(profile_plan(&entries, "one", "Claude", false).unwrap().len(), 1);
        assert!(profile_plan(&entries, "missing", "Claude", true).is_err());
        let too_many: Vec<Value> = (1..=65).map(|i| entry(&format!("p{i}"))).collect();
        assert!(profile_plan(&too_many, "p1", "Claude", true).is_err());
        let mut options = Dict::default();
        options.insert("codex_profiles".into(), Value::Bool(true));
        assert!(configured_profiles(&options, "codex").is_err());
        options.clear();
        options.insert("multi_profile_usage".into(), Value::Str("yes".into()));
        assert!(configured_profiles(&options, "codex").is_err());
    }
}


// AI Monitor: official Antigravity CLI, current local login only. Agy model pools
// are independent of the standalone Claude and Codex subscriptions.
pub const AGY_EVERY_S: f64 = 180.0;
pub const AGY_MIN_VERSION: [u64; 3] = [1, 5, 28];
pub const AGY_WINDOWS: [(&str, &str, &str); 6] = [
    ("gemini-5h", "gemini.five_hour", "5h"),
    ("gemini-weekly", "gemini.week", "weekly"),
    ("3p-5h", "third_party.five_hour", "5h"),
    ("3p-weekly", "third_party.week", "weekly"),
    ("claude-5h", "claude.five_hour", "5h"),
    ("claude-weekly", "claude.week", "weekly"),
];

// Publicly observed usage JSON envelope, not a private Google service API.
// Unknown buckets, disabled buckets, counts without fractions and missing values
// are never substituted with a made-up percentage. A duplicate known ID invalidates
// the response. Reset 1970 is a sentinel for a not-yet-started full window only.
pub fn agy_quotas(text: &str) -> Result<Quotas, UsageError> {
    let malformed = || UsageError::because("Antigravity usage response is not supported", "schema");
    let root = lp_py::json::loads(text).map_err(|_| malformed())?;
    let data = root.as_dict().ok_or_else(malformed)?;
    if !is_text(data.get("status"), "SUCCESS") {
        return Err(UsageError::because("Antigravity did not return quota", "no_limits"));
    }
    let command = table(data, "command").ok_or_else(malformed)?;
    if !is_text(command.get("name"), "usage") { return Err(malformed()); }
    let groups = entry(table(command, "data"), "groups").and_then(Value::as_list).ok_or_else(malformed)?;
    if groups.len() > 64 { return Err(malformed()); }
    let mut seen = std::collections::HashSet::new();
    let mut out = Quotas::new();
    for group in groups {
        let group = group.as_dict().ok_or_else(malformed)?;
        let buckets = match group.get("buckets") {
            None | Some(Value::None) => continue, // informational group
            Some(value) => value.as_list().ok_or_else(malformed)?,
        };
        if buckets.len() > 128 { return Err(malformed()); }
        for bucket in buckets {
            let bucket = bucket.as_dict().ok_or_else(malformed)?;
            let Some(id) = bucket.get("id").and_then(Value::as_str) else { continue; };
            let Some((_, key, window)) = AGY_WINDOWS.iter().copied().find(|(known, _, _)| *known == id) else { continue; };
            if !seen.insert(key) { return Err(malformed()); }
            if !is_text(bucket.get("window"), window) { continue; }
            if !matches!(bucket.get("disabled"), None | Some(Value::Bool(false))) { continue; }
            let Some(fraction) = bucket.get("remaining_fraction").filter(|v| v.is_number()).and_then(Value::to_f64).filter(|f| (0.0..=1.0).contains(f)) else { continue; };
            let reset = match bucket.get("reset_time") {
                None | Some(Value::None) => None,
                Some(Value::Str(value)) if value.is_empty() => None,
                Some(Value::Str(value)) if value.ends_with('Z') || value.ends_with("+00:00") => {
                    match epoch(bucket.get("reset_time")) {
                        Some(0.0) if fraction == 1.0 => None,
                        Some(r) if r.is_finite() && r > 0.0 => Some(r),
                        _ => continue,
                    }
                }
                _ => continue,
            };
            out.insert(key, ((1.0 - fraction) * 100.0, reset));
        }
    }
    if out.is_empty() { return Err(UsageError::because("No supported Antigravity percentage quotas", "no_limits")); }
    Ok(out)
}

pub fn agy_version(text: &str) -> Option<Vec<u64>> {
    let mut text = text.trim();
    for prefix in ["Antigravity CLI ", "antigravity-cli ", "agy "] {
        if let Some(rest) = text.strip_prefix(prefix) { text = rest; break; }
    }
    text = text.strip_prefix("version ").unwrap_or(text);
    text = text.strip_prefix('v').unwrap_or(text);
    version_of(text)
}

// Run only a fixed standalone command, no prompt, no shell, no credential reads.
// Bounded stdout, no raw stdout/stderr in logs, one deadline across all commands.
fn agy_command(path: &Path, home: &Path, args: &[&str], stop: &std::sync::atomic::AtomicBool, deadline: Instant) -> Result<(std::process::ExitStatus, String), UsageError> {
    use std::sync::atomic::Ordering;
    let failed = || UsageError::because("Antigravity CLI did not complete safely", "transport");
    if stop.load(Ordering::Relaxed) || Instant::now() >= deadline { return Err(failed()); }
    let mut command = Command::new(path);
    command.args(args).current_dir(home).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    hidden(&mut command);
    let mut process = command.spawn().map_err(|_| failed())?;
    let job = attach_kill_on_close(&process);
    let result = (|| {
        let output = process.stdout.take().ok_or_else(failed)?;
        let (send, receive) = channel();
        std::thread::Builder::new().name("agy-usage-read".into()).spawn(move || {
            let mut bytes = Vec::new();
            let result = output.take(1024 * 1024 + 1).read_to_end(&mut bytes)
                .map_err(|_| ()).and_then(|_| if bytes.len() <= 1024 * 1024 { String::from_utf8(bytes).map_err(|_| ()) } else { Err(()) });
            let _ = send.send(result);
        }).map_err(|_| failed())?;
        let text = loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if stop.load(Ordering::Relaxed) || left.is_zero() { return Err(failed()); }
            match receive.recv_timeout(left.min(Duration::from_millis(200))) {
                Ok(Ok(text)) => break text,
                Err(RecvTimeoutError::Timeout) => continue,
                _ => return Err(failed()),
            }
        };
        loop {
            if stop.load(Ordering::Relaxed) || Instant::now() >= deadline { return Err(failed()); }
            if let Some(status) = process.try_wait().map_err(|_| failed())? { return Ok((status, text)); }
            std::thread::sleep(Duration::from_millis(20));
        }
    })();
    end(process, job);
    result
}

pub fn ask_agy(path: &Path, stop: &std::sync::atomic::AtomicBool) -> Result<Quotas, UsageError> {
    if lp_devices::rights::elevated() {
        return Err(UsageError::because("Antigravity polling requires a standard-user process", "elevated"));
    }
    let invalid = || UsageError::because("Antigravity requires a local native CLI and user directory", "invalid_path");
    let path = std::fs::canonicalize(path).map_err(|_| invalid())?;
    if !path.is_file() || !local_absolute(&path) { return Err(invalid()); }
    #[cfg(windows)]
    if !path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) { return Err(invalid()); }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or_else(invalid)?;
    let home = std::fs::canonicalize(home).map_err(|_| invalid())?;
    if !home.is_dir() || !local_absolute(&home) { return Err(invalid()); }
    // Do not override a configured API-key or ADC environment to force another account.
    if ["GEMINI_API_KEY", "GOOGLE_API_KEY", "AGY_ADC_AUTH"].iter().any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty())) {
        return Err(UsageError::because("Antigravity API-key/ADC environment is not supported for subscription quota", "auth_mode"));
    }
    let deadline = Instant::now() + Duration::from_secs_f64(RUN_TIMEOUT_S);
    let run = |args: &[&str]| agy_command(&path, &home, args, stop, deadline);
    let (status, version) = run(&["--version"])?;
    if !status.success() || !agy_version(&version).is_some_and(|v| v[..] >= AGY_MIN_VERSION[..]) {
        return Err(UsageError::because("Antigravity CLI 1.5.28 or later is required", "old"));
    }
    let (status, _) = run(&["login", "--status"])?;
    if status.code() == Some(1) { return Err(UsageError::because("Sign in to Antigravity CLI separately", "signed_out")); }
    if !status.success() { return Err(UsageError::because("Antigravity login status unavailable", "transport")); }
    let (status, text) = run(&["usage", "--json"])?;
    if !status.success() { return Err(UsageError::because("Antigravity quota command failed", "transport")); }
    agy_quotas(&text)
}

#[cfg(test)]
mod ai_monitor_agy_tests {
    use super::*;
    fn envelope(buckets: &str) -> String {
        format!(r#"{{"status":"SUCCESS","command":{{"name":"usage","data":{{"groups":[{{"buckets":[{buckets}]}}]}}}}}}"#)
    }
    #[test]
    fn pools_are_separate_and_fraction_is_inverted() {
        let q = agy_quotas(&envelope(r#"{"id":"gemini-5h","window":"5h","remaining_fraction":0.75},{"id":"3p-weekly","window":"weekly","remaining_fraction":0.5},{"id":"claude-weekly","window":"weekly","remaining_fraction":0.25}"#)).unwrap();
        assert_eq!(q.get("gemini.five_hour"), Some(&(25.0, None)));
        assert_eq!(q.get("third_party.week"), Some(&(50.0, None)));
        assert_eq!(q.get("claude.week"), Some(&(75.0, None)));
        assert!(!q.contains_key("gemini.week"));
    }
    #[test]
    fn missing_disabled_unknown_and_invalid_are_never_zero() {
        let q = agy_quotas(&envelope(r#"{"id":"gemini-5h","window":"5h","remaining_amount":0},{"id":"gemini-weekly","window":"weekly","remaining_fraction":1,"disabled":true},{"id":"3p-5h","window":"5h","remaining_fraction":1.2},{"id":"unknown","window":"weekly","remaining_fraction":0},{"id":"claude-5h","window":"weekly","remaining_fraction":1},{"id":"claude-weekly","window":"weekly","remaining_fraction":0}"#)).unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q.get("claude.week"), Some(&(100.0, None)));
        assert!(agy_quotas(&envelope(r#"{"id":"gemini-5h","window":"5h","remaining_fraction":"0.5"}"#)).is_err());
    }
    #[test]
    fn duplicate_or_wrong_envelope_fails_closed() {
        assert!(agy_quotas(&envelope(r#"{"id":"gemini-5h","window":"5h","remaining_fraction":0.7},{"id":"gemini-5h","window":"5h","remaining_fraction":0.2}"#)).is_err());
        assert!(agy_quotas(r#"{"status":"ERROR","command":{"name":"usage","data":{"groups":[]}}}"#).is_err());
        assert!(agy_quotas(r#"{"status":"SUCCESS","command":{"name":"other","data":{"groups":[]}}}"#).is_err());
    }
    #[test]
    fn reset_sentinel_only_applies_to_full_quota() {
        let q = agy_quotas(&envelope(r#"{"id":"gemini-5h","window":"5h","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"},{"id":"gemini-weekly","window":"weekly","remaining_fraction":0.2,"reset_time":"1970-01-01T00:00:00Z"},{"id":"3p-5h","window":"5h","remaining_fraction":0.5,"reset_time":"2030-01-01T00:00:00Z"}"#)).unwrap();
        assert_eq!(q.get("gemini.five_hour"), Some(&(0.0, None)));
        assert!(!q.contains_key("gemini.week"));
        assert_eq!(q.get("third_party.five_hour"), Some(&(50.0, Some(1893456000.0))));
    }
    #[test]
    fn recognizes_common_version_formats_and_minimum() {
        assert_eq!(agy_version("1.5.30\n"), Some(vec![1,5,30]));
        assert_eq!(agy_version("agy version v1.5.28"), Some(vec![1,5,28]));
        assert!(agy_version("Antigravity CLI 1.5.27").unwrap()[..] < AGY_MIN_VERSION[..]);
        assert!(agy_version("unavailable").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn test_regression_resolve_codex_cmd_prefers_native_exe() {
        let dir = std::env::temp_dir().join(format!("dh-codex-resolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bin = dir.join("node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let cmd = dir.join("codex.CMD");
        let exe = bin.join("codex.exe");
        std::fs::write(&cmd, "@echo off\n").unwrap();
        std::fs::write(&exe, b"MZ").unwrap();
        assert_eq!(resolve_codex_binary(&cmd), exe);
        std::fs::remove_file(&exe).unwrap();
        assert_eq!(resolve_codex_binary(&cmd), cmd);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn test_regression_child_job_terminates_descendant_tree() {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
        };

        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let cmd_exe = PathBuf::from(root).join(r"System32\cmd.exe");
        let mut cmd = Command::new(cmd_exe);
        cmd.args(["/d", "/c", "ping -n 30 127.0.0.1 >nul"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hidden(&mut cmd);
        let child = cmd.spawn().unwrap();
        let parent_pid = child.id();
        let job = attach_kill_on_close(&child);
        assert!(job.is_some(), "expected Job Object attachment to succeed");

        let find_descendant = || -> Option<u32> {
            unsafe {
                let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
                if snap == INVALID_HANDLE_VALUE {
                    return None;
                }
                let mut entry: PROCESSENTRY32W = std::mem::zeroed();
                entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
                let mut found = None;
                if Process32FirstW(snap, &mut entry) != 0 {
                    loop {
                        if entry.th32ParentProcessID == parent_pid {
                            let len = entry
                                .szExeFile
                                .iter()
                                .position(|&c| c == 0)
                                .unwrap_or(entry.szExeFile.len());
                            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                            if name.eq_ignore_ascii_case("PING.EXE") {
                                found = Some(entry.th32ProcessID);
                                break;
                            }
                        }
                        if Process32NextW(snap, &mut entry) == 0 {
                            break;
                        }
                    }
                }
                CloseHandle(snap);
                found
            }
        };

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut descendant_pid = None;
        while Instant::now() < deadline {
            descendant_pid = find_descendant();
            if descendant_pid.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let descendant_handle = descendant_pid.and_then(|pid| {
            let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
            if h.is_null() { None } else { Some(h) }
        });

        end(child, job);

        assert!(
            descendant_pid.is_some(),
            "expected cmd.exe to spawn PING.EXE descendant"
        );
        let handle = descendant_handle.expect("expected SYNCHRONIZE handle to PING.EXE");
        let wait = unsafe { WaitForSingleObject(handle, 2000) };
        unsafe { CloseHandle(handle) };
        assert_eq!(
            wait, WAIT_OBJECT_0,
            "closing ChildJob should terminate descendant PING.EXE immediately"
        );
    }
}
