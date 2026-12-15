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
