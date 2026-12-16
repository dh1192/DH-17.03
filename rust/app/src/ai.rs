//! AI activity's ways in (editor/server.py `_ai_in`, `_ai_setup`): a hook event of Claude
//! Code or Codex, or Claude Code's status line, with the AI key instead of the token; and
//! for Settings, whether the two are there and set up, and Libre Panel's part of their
//! settings shown, added or taken out again.

use std::path::PathBuf;

use lp_py::{Dict, Value};
use lp_services::agents_setup as setup;

/// What a route answers where it does not do what it was asked.
pub enum Refused {
    /// the message and the status
    Said(String, u16),
    /// what Python does not catch (its request left unanswered): answered with a 500 and why
    Failed(String),
}

fn said(message: impl Into<String>, status: u16) -> Refused {
    Refused::Said(message.into(), status)
}

fn agents_on(config: &lp_config::Config) -> bool {
    config.services.enabled.iter().any(|name| name == "agents")
}

fn profile_mode(config: &lp_config::Config, agent: &str) -> bool {
    let Some(options) = config.services.options.get("agents") else { return false; };
    let entries = options.get(&format!("{agent}_profiles"));
    let active = options.get(&format!("{agent}_active_profile"));
    // Fail closed even for malformed profile options.
    !matches!(entries, None) && !matches!(entries, Some(lp_py::toml::Toml::Array(items)) if items.is_empty())
        || !matches!(active, None) && !matches!(active, Some(lp_py::toml::Toml::Str(id)) if id.trim().is_empty())
}

fn switched_off() -> String {
    lp_i18n::t("AI activity is switched off (Settings → Game mode and more).")
}

/// `POST /api/ai/hook` and `/api/ai/status` before the body is read: AI activity on, the AI
/// key right, an agent named. The agent.
pub fn admitted(
    config: &lp_config::Config,
    given: Option<&str>,
    agent: &str,
) -> Result<String, Refused> {
    if !agents_on(config) {
        return Err(said(switched_off(), 403));
    }
    let expected = setup::read_key(&lp_config::dirs::config_dir());
    if !crate::access::matches(given, &expected) {
        return Err(said(lp_i18n::t("The AI key is missing or wrong."), 403));
    }
    if !lp_services::agents::AGENTS.contains(&agent) {
        return Err(said("agent: claude or codex", 400));
    }
    if profile_mode(config, agent) {
        return Err(said("AI profile mode does not accept provider-only hooks.", 409));
    }
    Ok(agent.to_string())
}

/// The event's body as a JSON object ("" is `{}`).
pub fn event(body: &[u8]) -> Result<Value, Refused> {
    let text = std::str::from_utf8(body).map_err(|_| said("invalid JSON", 400))?;
    let text = if text.is_empty() { "{}" } else { text };
    let data = lp_py::json::loads(text).map_err(|_| said("invalid JSON", 400))?;
    match data {
        Value::Dict(_) => Ok(data),
        _ => Err(said("expected a JSON object", 400)),
    }
}

fn paths() -> [(&'static str, PathBuf); 2] {
    let home = crate::autostart::user_home();
    // (Codex's own variable, but a folder written to: believed as the tests' are, lp_rights)
    let codex = lp_devices::rights::believed_var_os("CODEX_HOME");
    [
        ("claude", setup::claude_settings_path(&home)),
        ("codex", setup::codex_hooks_path(&home, codex.as_deref())),
    ]
}

fn installed(settings: &Dict) -> Dict {
    let found = setup::installed(settings);
    let port = found
        .port
        .and_then(|digits| lp_py::int_of_str(&digits))
        .map_or(Value::None, Value::Int);
    let mut told = Dict::default();
    told.insert("hooks".into(), Value::Bool(found.hooks));
    told.insert("status_line".into(), Value::Bool(found.status_line));
    told.insert(
        "other_status_line".into(),
        Value::Bool(found.other_status_line),
    );
    told.insert("port".into(), port);
    told
}

fn seconds(value: Option<f64>) -> Value {
    value.map_or(Value::None, Value::Float)
}

/// `GET /api/ai/setup`: whether AI activity is on, the server's port, and of each agent
/// whether its program is there, its settings file, Libre Panel's part in it, when it was last
/// heard and where the plan's usage came from.
pub fn setup_state(config: &lp_config::Config, port: u16) -> Value {
    let on = agents_on(config);
    let options = config.services.options.get("agents");
    let plans = crate::services::options_of(config);
    let empty = Dict::default();
    let profile_options = plans.get("agents").unwrap_or(&empty);
    let board = lp_services::agents::board();
    let mut told = Dict::default();
    told.insert("on".into(), Value::Bool(on));
    told.insert("port".into(), Value::int(i64::from(port)));
    for (agent, path) in paths() {
        let scoped = profile_mode(config, agent);
        let (state, problem) = if scoped {
            (Dict::default(), String::new())
        } else {
            match setup::read_settings(&path) {
                Ok(current) => (installed(&current), String::new()),
                Err(why) => (Dict::default(), why),
            }
        };
        let (ago, what) = board.last_heard(agent);
        let mut usage = Dict::default();
        if let Some(found) = board.usage(agent) {
            usage.insert("source".into(), Value::Str(found.source));
            usage.insert("ago".into(), seconds(found.ago));
            usage.insert("error".into(), Value::Str(found.error));
            usage.insert("reason".into(), Value::Str(found.reason));
            usage.insert("version".into(), Value::Str(found.version));
        }
        let asked = options.and_then(|o| o.get(&format!("{agent}_usage")));
        let asked = on && !matches!(asked, Some(lp_py::toml::Toml::Bool(false)));
        usage.insert("asked".into(), Value::Bool(asked));
        let program = lp_devices::rights::which(agent, &mut Vec::new()).is_some();
        let mut entry = Dict::default();
        entry.insert("program".into(), Value::Bool(program));
        entry.insert("profile_mode".into(), Value::Bool(profile_mode(config, agent)));
        entry.insert(
            "path".into(),
            Value::Str(path.to_string_lossy().into_owned()),
        );
        entry.extend(state);
        entry.insert("problem".into(), Value::Str(problem));
        entry.insert("heard".into(), seconds(ago));
        entry.insert("heard_what".into(), Value::Str(what));
        entry.insert("usage".into(), Value::Dict(usage));
        if scoped {
            match lp_services::agents_usage::configured_profiles(profile_options, agent) {
                Ok(plan) if on && asked => {
                    let rows = board.profile_rows(agent, &plan).into_iter().map(Value::Dict).collect();
                    entry.insert("profiles".into(), Value::List(rows));
                }
                Ok(_) => { entry.insert("profiles".into(), Value::List(Vec::new())); }
                Err(why) => { entry.insert("profile_error".into(), Value::Str(why)); }
            }
        }
        told.insert(agent.to_string(), Value::Dict(entry));
    }
    // Agy is a quota-only, opt-in CLI source, not a hook-enabled agent.
    let agy_asked = on && matches!(options.and_then(|o| o.get("antigravity_usage")), Some(lp_py::toml::Toml::Bool(true)));
    let mut agy = Dict::default();
    agy.insert("asked".into(), Value::Bool(agy_asked));
    agy.extend(board.agy_fields(agy_asked));
    let agy_multi = on && matches!(options.and_then(|o| o.get("antigravity_multi_usage")), Some(lp_py::toml::Toml::Bool(true)));
    agy.insert("multi_asked".into(), Value::Bool(agy_multi));
    agy.insert("slots".into(), Value::List(lp_services::agents_agy_multi::merged_rows(agy_multi, true).into_iter().map(Value::Dict).collect()));
    let iso = lp_services::agents_agy_slots::isolated_setup_status();
    agy.insert("isolated_ready".into(), iso.get("ready").cloned().unwrap_or(Value::Bool(false)));
    agy.insert("isolated_exe_ready".into(), iso.get("exe_ready").cloned().unwrap_or(Value::Bool(false)));
    agy.insert("isolated_creds_ready".into(), iso.get("creds_ready").cloned().unwrap_or(Value::Bool(false)));
    agy.insert(
        "provisioned_slots".into(),
        iso.get("provisioned_slots").cloned().unwrap_or_else(|| Value::List(Vec::new())),
    );
    agy.insert(
        "max_provisioned_slot".into(),
        iso.get("max_provisioned_slot").cloned().unwrap_or_else(|| Value::int(0)),
    );
    agy.insert("chrome_found".into(), Value::Bool(lp_services::chrome::find_chrome().is_some()));
    told.insert("antigravity".into(), Value::Dict(agy));
    Value::Dict(told)
}

/// `POST /api/ai/setup {"agent", "action": "preview" | "install" | "remove", "status_line"}`:
/// what Libre Panel adds to the agent's settings, or adds it (a copy of the file is kept), or
/// takes it out again.
pub fn set_up(config: &lp_config::Config, payload: &Value, port: u16) -> Result<Value, Refused> {
    let get = |key: &str| match payload {
        Value::Dict(d) => d.get(key),
        _ => None,
    };
    let agent = get("agent").and_then(Value::as_str).unwrap_or("");
    let action = get("action").and_then(Value::as_str).unwrap_or("");
    let path = paths().into_iter().find(|(name, _)| *name == agent);
    let wanted = ["preview", "install", "remove"].contains(&action)
        && matches!(get("action"), Some(Value::Str(_)))
        && matches!(get("agent"), Some(Value::Str(_)));
    let (Some((_, path)), true) = (path, wanted) else {
        return Err(said(
            "expected {\"agent\": \"claude\"|\"codex\", \"action\": ...}",
            400,
        ));
    };
    if profile_mode(config, agent) {
        return Err(said("AI profile mode: legacy hook setup is disabled. Existing hooks are not modified.", 409));
    }
    if !agents_on(config) && action != "remove" {
        return Err(said(switched_off(), 409));
    }
    if action != "preview" && lp_devices::rights::elevated() {
        return Err(said("Run AI hook setup as a standard user, not as Administrator or root.", 403));
    }
    let file = path.to_string_lossy().into_owned();
    let told = |message: &str, error: String| {
        lp_i18n::t_format(
            message,
            &[
                ("file", Value::Str(file.clone())),
                ("error", Value::Str(error)),
            ],
        )
        .unwrap_or_else(|why| why.msg)
    };
    let current = setup::read_settings(&path)
        .map_err(|why| said(told("{file} cannot be read: {error}", why), 400))?;
    if action == "preview" {
        // Do not generate/read the real hook key or send the user's settings to the UI.
        // Validate the merge using a placeholder, then show only the entries we add.
        let port = port.to_string();
        let placeholder = "AI_MONITOR_KEY_REDACTED";
        let blank = Dict::default();
        let additions = match agent {
            "claude" => {
                let line = matches!(get("status_line"), Some(Value::Bool(true)));
                let remaining = setup::without_ours(&current);
                let line = line && !remaining.get("statusLine").is_some_and(Value::truthy);
                setup::claude_plan(&current, &port, placeholder, line).map_err(Refused::Failed)?;
                setup::claude_plan(&blank, &port, placeholder, line)
            }
            _ => {
                setup::codex_plan(&current, &port, placeholder).map_err(Refused::Failed)?;
                setup::codex_plan(&blank, &port, placeholder)
            }
        }.map_err(Refused::Failed)?;
        let mut answer = Dict::default();
        answer.insert("path".into(), Value::Str(file));
        answer.insert("after".into(), Value::Str(lp_py::json::dumps(&Value::Dict(additions), &lp_py::json::Dumps::file(2))));
        answer.insert("before".into(), Value::Str("{}".into()));
        return Ok(Value::Dict(answer));
    }
    let after = if action == "remove" {
        setup::without_ours(&current)
    } else {
        let folder = lp_config::dirs::config_dir();
        let secret =
            setup::key(&folder, true).map_err(|why| Refused::Failed(format!("OSError: {why}")))?;
        let port = port.to_string();
        let planned = match agent {
            "claude" => {
                let line = matches!(get("status_line"), Some(Value::Bool(true)));
                setup::claude_plan(&current, &port, &secret, line)
            }
            _ => setup::codex_plan(&current, &port, &secret),
        };
        planned.map_err(Refused::Failed)?
    };
    let mut answer = Dict::default();
    let kept = setup::write_settings(&path, &after).map_err(|why| {
        let error = lp_theme::model::os_error_of(&why, &path).1;
        said(told("{file} cannot be written: {error}", error), 400)
    })?;
    answer.insert("done".into(), Value::Bool(true));
    answer.insert("path".into(), Value::Str(file));
    answer.insert(
        "backup".into(),
        kept.map_or(Value::None, |kept| {
            Value::Str(kept.to_string_lossy().into_owned())
        }),
    );
    answer.extend(installed(&after));
    Ok(Value::Dict(answer))
}

fn field<'a>(payload: &'a Value, key: &str) -> Option<&'a Value> {
    match payload {
        Value::Dict(d) => d.get(key),
        _ => None,
    }
}

fn str_field<'a>(payload: &'a Value, key: &str) -> &'a str {
    field(payload, key).and_then(Value::as_str).unwrap_or("")
}

fn chrome_mode_from(payload: &Value) -> Result<lp_services::chrome::ChromeMode, Refused> {
    let mode = str_field(payload, "mode");
    let profile = field(payload, "chrome_profile").and_then(Value::as_str);
    lp_services::chrome::ChromeMode::parse(mode, profile).map_err(|why| said(why, 400))
}

fn valid_flow_id(flow_id: &str) -> bool {
    flow_id.len() == 32 && flow_id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `GET /api/ai/chrome-profiles`: installed Chrome check and profile display metadata.
pub fn chrome_profiles() -> Value {
    let mut out = Dict::default();
    out.insert(
        "chrome_found".into(),
        Value::Bool(lp_services::chrome::find_chrome().is_some()),
    );
    let list = lp_services::chrome::discover_profiles()
        .into_iter()
        .map(|p| p.to_value())
        .collect();
    out.insert("profiles".into(), Value::List(list));
    Value::Dict(out)
}

fn parse_slot_num(payload: &Value) -> Result<u16, Refused> {
    let max = lp_services::agents_agy_slots::MAX_SLOT_NUMBER;
    let Some(slot_num) = field(payload, "slot").and_then(Value::to_f64) else {
        return Err(said(format!("slot must be 1..{max}"), 400));
    };
    if !(1.0..=f64::from(max)).contains(&slot_num) || slot_num.fract() != 0.0 {
        return Err(said(format!("slot must be 1..{max}"), 400));
    }
    Ok(slot_num as u16)
}

/// `POST /api/ai/agy/connect/start`
pub fn agy_connect_start(payload: &Value) -> Result<Value, Refused> {
    let slot = parse_slot_num(payload)?;
    let id = str_field(payload, "id");
    let mode = chrome_mode_from(payload)?;
    let reuse_primary = matches!(field(payload, "reuse_primary"), Some(Value::Bool(true)));
    lp_services::agents_agy_slots::connect_manager()
        .start_connect(slot, id, mode, reuse_primary)
        .map_err(|why| said(why, 400))
}

/// `POST /api/ai/agy/connect/submit`
pub fn agy_connect_submit(payload: &Value) -> Result<Value, Refused> {
    let flow_id = str_field(payload, "flow_id").trim();
    if !valid_flow_id(flow_id) {
        return Err(said("Invalid flow_id.", 400));
    }
    let code = str_field(payload, "code");
    lp_services::agents_agy_slots::connect_manager()
        .submit_code(flow_id, code)
        .map_err(|why| said(why, 400))
}

/// `GET /api/ai/agy/connect/status?flow_id=...`
pub fn agy_connect_status(flow_id: &str) -> Result<Value, Refused> {
    let flow_id = flow_id.trim();
    if !valid_flow_id(flow_id) {
        return Err(said("Invalid flow_id.", 400));
    }
    lp_services::agents_agy_slots::connect_manager()
        .status(flow_id)
        .map_err(|why| said(why, 404))
}

/// `POST /api/ai/agy/connect/cancel`
pub fn agy_connect_cancel(payload: &Value) -> Result<Value, Refused> {
    let flow_id = str_field(payload, "flow_id").trim();
    if !valid_flow_id(flow_id) {
        return Err(said("Invalid flow_id.", 400));
    }
    lp_services::agents_agy_slots::connect_manager()
        .cancel(flow_id)
        .map_err(|why| said(why, 404))
}

/// `POST /api/ai/agy/slots/rename`
pub fn agy_slot_rename(payload: &Value) -> Result<Value, Refused> {
    let slot = parse_slot_num(payload)?;
    let id = str_field(payload, "id");
    lp_services::agents_agy_slots::rename_slot(slot, id).map_err(|why| said(why, 400))?;
    let mut out = Dict::default();
    out.insert("done".into(), Value::Bool(true));
    Ok(Value::Dict(out))
}

/// `POST /api/ai/agy/slots/disconnect`
pub fn agy_slot_disconnect(payload: &Value) -> Result<Value, Refused> {
    let slot = parse_slot_num(payload)?;
    let logout_primary = matches!(field(payload, "logout_primary"), Some(Value::Bool(true)));
    lp_services::agents_agy_slots::disconnect_slot(slot, logout_primary)
        .map_err(|why| said(why, 400))?;
    let mut out = Dict::default();
    out.insert("done".into(), Value::Bool(true));
    Ok(Value::Dict(out))
}

fn find_setup_script(name: &str, data_dir: &std::path::Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(app_dir) = lp_devices::rights::program_folder() {
        candidates.push(app_dir.join("packaging").join("dh1703").join(name));
        candidates.push(app_dir.join("scripts").join(name));
    }
    candidates.push(data_dir.join("scripts").join(name));
    if !lp_devices::rights::elevated() {
        if let Ok(exe) = std::env::current_exe() {
            let mut cur = exe.parent();
            for _ in 0..5 {
                let Some(dir) = cur else { break };
                candidates.push(dir.join("packaging").join("dh1703").join(name));
                cur = dir.parent();
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("packaging").join("dh1703").join(name));
        }
    }
    candidates
        .into_iter()
        .filter_map(|p| std::fs::canonicalize(p).ok().map(lp_services::agents_agy_slots::strip_verbatim))
        .find(|p| p.is_file() && lp_services::agents_usage::local_absolute(p))
}

#[cfg(windows)]
fn safe_ps_arg(text: &str) -> Result<(), Refused> {
    if text.is_empty()
        || text.len() > 1024
        || text
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\'' | '$' | '`' | ';' | '&' | '|' | '<' | '>'))
    {
        return Err(said("Unsafe path or argument for setup script.", 400));
    }
    Ok(())
}

#[cfg(windows)]
fn current_user_sid() -> Result<String, Refused> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join("System32")
        .join("whoami.exe");
    let out = std::process::Command::new(exe)
        .args(["/user", "/fo", "csv", "/nh"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| said(format!("Cannot inspect Windows user SID: {e}"), 500))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let sid = text
        .lines()
        .next()
        .and_then(|line| line.rsplit(',').next())
        .map(|s| s.trim().trim_matches('"').to_ascii_uppercase())
        .unwrap_or_default();
    if !sid.starts_with("S-1-")
        || !sid
            .strip_prefix("S-1-")
            .is_some_and(|rest| rest.split('-').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
    {
        return Err(said("Cannot verify current Windows user SID.", 500));
    }
    Ok(sid)
}

fn requested_isolated_slots(
    payload: &Value,
    provisioned: &[u16],
    configured: &[lp_services::agents_agy_slots::AgySlotConfig],
) -> Result<Vec<u16>, Refused> {
    let max = lp_services::agents_agy_slots::MAX_SLOT_NUMBER;
    let parse_iso = |v: &Value| -> Result<u16, Refused> {
        let Some(n) = v.to_f64() else {
            return Err(said(format!("isolated slot must be 2..{max}"), 400));
        };
        if !(2.0..=f64::from(max)).contains(&n) || n.fract() != 0.0 {
            return Err(said(format!("isolated slot must be 2..{max}"), 400));
        }
        Ok(n as u16)
    };

    let mut targets: Vec<u16> = match field(payload, "slots") {
        Some(v) if !matches!(v, Value::None) => {
            let Some(items) = v.as_list() else {
                return Err(said("slots must be a list of integers", 400));
            };
            if items.is_empty() {
                return Err(said("slots list must not be empty", 400));
            }
            items.iter().map(parse_iso).collect::<Result<Vec<_>, _>>()?
        }
        _ => match field(payload, "slot") {
            Some(v) if !matches!(v, Value::None) => vec![parse_iso(v)?],
            _ => {
                let mut defaults = vec![2u16, 3, 4, 5];
                defaults.extend(configured.iter().filter(|c| c.slot > 1).map(|c| c.slot));
                defaults
            }
        },
    };
    targets.sort_unstable();
    targets.dedup();
    let reset = matches!(field(payload, "reset"), Some(Value::Bool(true)));
    if !reset {
        targets.retain(|s| !provisioned.contains(s));
    }
    Ok(targets)
}

fn consume_setup_error(out_dir: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let err_file = out_dir.join("setup.error.txt");
    let file = std::fs::File::open(&err_file).ok()?;
    let mut buf = Vec::new();
    let _ = file.take(512).read_to_end(&mut buf);
    let _ = std::fs::remove_file(&err_file);
    let text = String::from_utf8_lossy(&buf);
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!clean.is_empty()).then_some(clean)
}

/// `POST /api/ai/agy/isolated {"action": "setup" | "remove"}`:
/// runs `SETUP_AGY_SLOTS.ps1` or `REMOVE_AGY_SLOTS.ps1` elevated via UAC prompt.
pub fn agy_setup_isolated(payload: &Value, data_dir: &std::path::Path) -> Result<Value, Refused> {
    let action = str_field(payload, "action");
    if !matches!(action, "setup" | "remove") {
        return Err(said("expected {\"action\": \"setup\" | \"remove\"}", 400));
    }
    #[cfg(not(windows))]
    {
        let _ = data_dir;
        Err(said("Isolated Antigravity setup is only supported on Windows.", 400))
    }
    #[cfg(windows)]
    {
        let script_name = if action == "setup" {
            "SETUP_AGY_SLOTS.ps1"
        } else {
            "REMOVE_AGY_SLOTS.ps1"
        };
        let script = find_setup_script(script_name, data_dir)
            .ok_or_else(|| said(format!("Setup script {script_name} was not found."), 404))?;
        let out_dir = lp_services::agents_agy_slots::base_dir()
            .ok_or_else(|| said("AGYSlots directory unavailable.", 500))?;
        std::fs::create_dir_all(&out_dir)
            .map_err(|e| said(format!("Cannot prepare AGYSlots directory: {e}"), 500))?;
        let script_str = script.to_string_lossy().into_owned();
        let out_str = out_dir.to_string_lossy().into_owned();
        safe_ps_arg(&script_str)?;
        safe_ps_arg(&out_str)?;

        let params = if action == "setup" {
            let sid = current_user_sid()?;
            let agy_path = lp_devices::rights::which("agy", &mut Vec::new())
                .and_then(|p| std::fs::canonicalize(p).ok())
                .map(lp_services::agents_agy_slots::strip_verbatim)
                .filter(|p| {
                    p.is_file()
                        && lp_services::agents_usage::local_absolute(p)
                        && p.extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                })
                .ok_or_else(|| said("Antigravity CLI (agy.exe) must be installed before initializing isolated slots.", 400))?;
            let agy_str = agy_path.to_string_lossy().into_owned();
            safe_ps_arg(&agy_str)?;
            let provisioned = lp_services::agents_agy_slots::provisioned_slots();
            let configured = lp_services::agents_agy_slots::configured_slots();
            let target_slots = requested_isolated_slots(payload, &provisioned, &configured)?;
            let slots_csv: String = target_slots
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "-NoProfile -ExecutionPolicy Bypass -File \"{script_str}\" -TargetSid \"{sid}\" -OutDir \"{out_str}\" -AgySourcePath \"{agy_str}\" -Slots \"{slots_csv}\""
            )
        } else {
            format!(
                "-NoProfile -ExecutionPolicy Bypass -File \"{script_str}\" -OutDir \"{out_str}\""
            )
        };

        let _ = std::fs::remove_file(out_dir.join("setup.error.txt"));
        let ps = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        let ps_str = ps.to_string_lossy().into_owned();

        match crate::system_setup::win::run_elevated(&ps_str, &params, Some(120.0)) {
            Ok(0) => {
                let _ = std::fs::remove_file(out_dir.join("setup.error.txt"));
                if action == "remove" {
                    for cfg in lp_services::agents_agy_slots::configured_slots() {
                        if cfg.slot > 1 {
                            let _ = lp_services::agents_agy_slots::disconnect_slot(cfg.slot, false);
                        }
                    }
                }
                let mut status = lp_services::agents_agy_slots::isolated_setup_status();
                status.insert("done".into(), Value::Bool(true));
                Ok(Value::Dict(status))
            }
            Ok(code) => {
                let msg = match consume_setup_error(&out_dir) {
                    Some(detail) => format!("Isolated setup script exited with code {code}: {detail}"),
                    None => format!("Isolated setup script exited with code {code}."),
                };
                Err(said(msg, 400))
            }
            Err(crate::system_setup::win::Elevated::Cancelled) => {
                Err(said("UAC elevation was cancelled.", 409))
            }
            Err(crate::system_setup::win::Elevated::Failed(why)) => Err(said(why, 500)),
        }
    }
}

/// `POST /api/ai/profile/connect/start` (Codex & Claude 1-click Chrome connect)
pub fn profile_connect_start(config: &lp_config::Config, payload: &Value) -> Result<Value, Refused> {
    let provider = str_field(payload, "provider");
    if !matches!(provider, "codex" | "claude") {
        return Err(said("provider must be codex or claude", 400));
    }
    let id = str_field(payload, "id");
    let mode = chrome_mode_from(payload)?;
    let plans = crate::services::options_of(config);
    let empty = Dict::default();
    let opts = plans.get("agents").unwrap_or(&empty);
    let existing: Vec<String> = match opts.get(&format!("{provider}_profiles")) {
        Some(Value::List(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    };
    lp_services::agents_connect::profile_connect_manager()
        .start(provider, id, mode, &existing)
        .map_err(|why| said(why, 400))
}

/// `GET /api/ai/profile/connect/status?flow_id=...`
pub fn profile_connect_status(flow_id: &str) -> Result<Value, Refused> {
    let flow_id = flow_id.trim();
    if !valid_flow_id(flow_id) {
        return Err(said("Invalid flow_id.", 400));
    }
    lp_services::agents_connect::profile_connect_manager()
        .status(flow_id)
        .map_err(|why| said(why, 404))
}

/// `POST /api/ai/profile/connect/cancel`
pub fn profile_connect_cancel(payload: &Value) -> Result<Value, Refused> {
    let flow_id = str_field(payload, "flow_id").trim();
    if !valid_flow_id(flow_id) {
        return Err(said("Invalid flow_id.", 400));
    }
    lp_services::agents_connect::profile_connect_manager()
        .cancel(flow_id)
        .map_err(|why| said(why, 404))
}

#[cfg(test)]
mod tests {
    use super::*;

    static AGY_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct AgyTestEnvGuard {
        _lock: std::sync::MutexGuard<'static, ()>,
        dir: PathBuf,
        prev_slots_dir: Option<std::ffi::OsString>,
        prev_shared_exe: Option<std::ffi::OsString>,
    }

    impl AgyTestEnvGuard {
        fn new(tag: &str) -> Self {
            let lock = AGY_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let dir = std::env::temp_dir()
                .join(format!("dh-ai-test-isolated-{}-{tag}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let prev_slots_dir = std::env::var_os("LP_TEST_AGY_SLOTS_DIR");
            let prev_shared_exe = std::env::var_os("LP_TEST_SHARED_AGY_EXE");
            let missing_exe = dir.join("missing-agy.exe");
            // SAFETY: serialized under AGY_ENV_LOCK within unit tests.
            unsafe {
                std::env::set_var("LP_TEST_AGY_SLOTS_DIR", &dir);
                std::env::set_var("LP_TEST_SHARED_AGY_EXE", &missing_exe);
            }
            Self {
                _lock: lock,
                dir,
                prev_slots_dir,
                prev_shared_exe,
            }
        }
    }

    impl Drop for AgyTestEnvGuard {
        fn drop(&mut self) {
            // SAFETY: serialized under AGY_ENV_LOCK within unit tests.
            unsafe {
                match &self.prev_slots_dir {
                    Some(v) => std::env::set_var("LP_TEST_AGY_SLOTS_DIR", v),
                    None => std::env::remove_var("LP_TEST_AGY_SLOTS_DIR"),
                }
                match &self.prev_shared_exe {
                    Some(v) => std::env::set_var("LP_TEST_SHARED_AGY_EXE", v),
                    None => std::env::remove_var("LP_TEST_SHARED_AGY_EXE"),
                }
            }
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn dict(pairs: &[(&str, Value)]) -> Value {
        Value::Dict(pairs.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect())
    }

    #[test]
    fn agy_routes_validate_slot_id_flow_and_actions() {
        assert!(agy_connect_start(&dict(&[("slot", Value::int(0)), ("id", Value::Str("A".into()))])).is_err());
        assert!(agy_connect_start(&dict(&[("slot", Value::int(256)), ("id", Value::Str("A".into()))])).is_err());
        assert!(agy_connect_start(&dict(&[("slot", Value::int(1)), ("id", Value::Str("bad id".into()))])).is_err());
        assert!(agy_connect_start(&dict(&[
            ("slot", Value::int(1)),
            ("id", Value::Str("Good1".into())),
            ("mode", Value::Str("profile".into())),
            ("chrome_profile", Value::Str("../evil".into())),
        ])).is_err());

        assert!(agy_connect_submit(&dict(&[("flow_id", Value::Str("short".into())), ("code", Value::Str("abc".into()))])).is_err());
        assert!(agy_connect_submit(&dict(&[("flow_id", Value::Str("a".repeat(32))), ("code", Value::Str("bad\ncode".into()))])).is_err());
        assert!(agy_connect_status("not-hex-32").is_err());
        assert!(agy_connect_cancel(&dict(&[("flow_id", Value::Str("xyz".into()))])).is_err());

        assert!(agy_slot_rename(&dict(&[("slot", Value::int(256)), ("id", Value::Str("A".into()))])).is_err());
        assert!(agy_slot_rename(&dict(&[("slot", Value::int(1)), ("id", Value::Str("invalid name".into()))])).is_err());
        assert!(agy_slot_disconnect(&dict(&[("slot", Value::int(0))])).is_err());

        let tmp = std::env::temp_dir();
        assert!(agy_setup_isolated(&dict(&[("action", Value::Str("wipe".into()))]), &tmp).is_err());
        assert!(profile_connect_start(&lp_config::Config::new(None, lp_config::platform()), &dict(&[("provider", Value::Str("other".into()))])).is_err());
        assert!(profile_connect_status("bad").is_err());
        assert!(profile_connect_cancel(&dict(&[("flow_id", Value::Str("bad".into()))])).is_err());

        #[cfg(windows)]
        {
            assert!(safe_ps_arg(r#"C:\bad"quote"#).is_err());
            assert!(safe_ps_arg(r"C:\bad$var").is_err());
            assert!(safe_ps_arg(r"C:\DH1703\SETUP_AGY_SLOTS.ps1").is_ok());
        }
    }

    fn assert_isolated_setup_required(res: Result<Value, Refused>) {
        match res {
            Err(Refused::Said(msg, 400)) => {
                assert!(
                    msg.contains("ISOLATED_SETUP_REQUIRED"),
                    "expected ISOLATED_SETUP_REQUIRED, got: {msg}"
                );
                assert!(
                    !msg.contains("1..5") && !msg.contains("between 1 and 5"),
                    "unexpected cap error: {msg}"
                );
            }
            Err(Refused::Said(msg, code)) => {
                panic!("expected ISOLATED_SETUP_REQUIRED 400 error, got Said({code}, {msg})");
            }
            Err(Refused::Failed(msg)) => {
                panic!("expected ISOLATED_SETUP_REQUIRED 400 error, got Failed({msg})");
            }
            Ok(_) => panic!("expected ISOLATED_SETUP_REQUIRED 400 error, got Ok"),
        }
    }

    #[test]
    fn test_regression_agy_routes_accept_slot_six_plus_and_filter_provisioned() {
        let _guard = AgyTestEnvGuard::new("slot6");
        // Slot 6 must pass route-level slot range validation (fails only on unprovisioned worker, not 1..5 cap).
        assert_isolated_setup_required(agy_connect_start(&dict(&[
            ("slot", Value::int(6)),
            ("id", Value::Str("Acc6".into())),
        ])));
        let provisioned = [2u16, 3, 4, 5];
        let filtered = requested_isolated_slots(
            &dict(&[("slots", Value::List(vec![Value::int(2), Value::int(6), Value::int(7)]))]),
            &provisioned,
            &[],
        )
        .ok()
        .unwrap();
        assert_eq!(filtered, vec![6, 7]);

        let reset = requested_isolated_slots(
            &dict(&[("slot", Value::int(3)), ("reset", Value::Bool(true))]),
            &provisioned,
            &[],
        )
        .ok()
        .unwrap();
        assert_eq!(reset, vec![3]);

        assert!(requested_isolated_slots(&dict(&[("slot", Value::int(1))]), &[], &[]).is_err());
        assert!(requested_isolated_slots(&dict(&[("slot", Value::int(256))]), &[], &[]).is_err());
    }

    #[test]
    fn test_regression_setup_script_description_within_48_chars() {
        let script_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packaging/dh1703/scripts/SETUP_AGY_SLOTS.ps1");
        let content = std::fs::read_to_string(&script_path).unwrap();
        let marker = "-Description \"";
        let start = content.find(marker).expect("New-LocalUser -Description not found") + marker.len();
        let rest = &content[start..];
        let end = rest.find('"').expect("closing quote for -Description not found");
        let template = &rest[..end];
        let expanded = template.replace("$slot", "255");
        assert!(
            expanded.chars().count() <= 48,
            "New-LocalUser -Description exceeds Windows 48-char limit ({}): {expanded}",
            expanded.chars().count()
        );

        let dir = std::env::temp_dir().join(format!("dh-setup-err-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("setup.error.txt"), "Line 1\nLine 2\tOK").unwrap();
        let got = consume_setup_error(&dir);
        assert_eq!(got.as_deref(), Some("Line 1 Line 2 OK"));
        assert!(!dir.join("setup.error.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_regression_agy_slot1_rejects_chrome_login_and_primary_logout() {
        assert!(matches!(
            agy_connect_start(&dict(&[
                ("slot", Value::int(1)),
                ("id", Value::Str("Main".into())),
                ("reuse_primary", Value::Bool(false)),
            ])),
            Err(Refused::Said(_, 400))
        ));
        assert!(matches!(
            agy_connect_start(&dict(&[
                ("slot", Value::int(1)),
                ("id", Value::Str("Main".into())),
            ])),
            Err(Refused::Said(_, 400))
        ));
        assert!(matches!(
            agy_slot_disconnect(&dict(&[
                ("slot", Value::int(1)),
                ("logout_primary", Value::Bool(true)),
            ])),
            Err(Refused::Said(_, 400))
        ));
    }

    #[test]
    fn test_regression_agy_slot6_isolated_test_env_blocks_live_login() {
        let _guard = AgyTestEnvGuard::new("no-live-login");
        assert!(
            lp_services::agents_agy_slots::provisioned_slots().is_empty(),
            "expected no provisioned slots under isolated test env"
        );
        assert_isolated_setup_required(agy_connect_start(&dict(&[
            ("slot", Value::int(6)),
            ("id", Value::Str("LiveGuard6".into())),
        ])));
    }
}
