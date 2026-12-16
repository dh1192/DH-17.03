//! In-app profile creation and Chrome-assisted login for Codex and Claude Code.
//! Uses isolated directories (`CODEX_HOME` / `CLAUDE_CONFIG_DIR`) and official CLIs only.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lp_py::{Dict, Value};

use crate::agents_agy_slots::{extract_auth_url, valid_slot_id};
use crate::agents_usage::{
    claude_profile_env, codex_profile_env, hidden, read_claude_profile_email,
    read_codex_profile_email,
};
use crate::chrome::{self, ChromeMode};

const FLOW_TIMEOUT_S: f64 = 180.0;
const FLOW_RETENTION_S: f64 = 600.0;
const MAX_PROFILES: usize = 64;
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn profiles_root() -> Option<PathBuf> {
    if let Some(overridden) = lp_devices::rights::believed_var_os("LP_TEST_AI_PROFILES_DIR") {
        return Some(PathBuf::from(overridden));
    }
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("DH1703").join("AI-Profiles"))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn profile_folder_for(provider: &str, id: &str) -> Result<PathBuf, String> {
    if !matches!(provider, "codex" | "claude") {
        return Err("Provider must be codex or claude.".into());
    }
    if !valid_slot_id(id) {
        return Err("ID must be 1-32 ASCII letters, digits, '-' or '_'.".into());
    }
    let root = profiles_root().ok_or_else(|| "AI-Profiles directory unavailable.".to_string())?;
    Ok(root.join(format!("{provider}-{id}")))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExistingProfile {
    pub id: String,
    pub folder: String,
    pub email: String,
}

pub fn parse_existing_profiles(entries: &[String]) -> Vec<ExistingProfile> {
    entries
        .iter()
        .filter_map(|raw| {
            let parts: Vec<_> = raw.split('|').map(str::trim).collect();
            if parts.len() != 3 {
                return None;
            }
            Some(ExistingProfile {
                id: parts[0].to_string(),
                folder: parts[1].to_string(),
                email: parts[2].to_string(),
            })
        })
        .collect()
}

fn folder_key(path: &str) -> String {
    let p = Path::new(path);
    let resolved = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let text = resolved.to_string_lossy();
    if cfg!(windows) {
        text.to_ascii_lowercase()
    } else {
        text.into_owned()
    }
}

pub fn validate_new_profile_target(
    provider: &str,
    id: &str,
    folder: &Path,
    existing: &[ExistingProfile],
) -> Result<(), String> {
    if !matches!(provider, "codex" | "claude") {
        return Err("Provider must be codex or claude.".into());
    }
    if !valid_slot_id(id) {
        return Err("ID must be 1-32 ASCII letters, digits, '-' or '_'.".into());
    }
    if existing.len() >= MAX_PROFILES {
        return Err(format!("Maximum {MAX_PROFILES} profiles allowed for {provider}."));
    }
    if existing.iter().any(|p| p.id.eq_ignore_ascii_case(id)) {
        return Err(format!("Profile ID '{id}' already exists."));
    }
    let target_key = folder_key(&folder.to_string_lossy());
    if existing.iter().any(|p| folder_key(&p.folder) == target_key) {
        return Err("This profile folder is already registered.".into());
    }
    Ok(())
}

#[derive(Clone)]
struct ProfileFlowSnapshot {
    flow_id: String,
    provider: String,
    id: String,
    folder: String,
    state: String,
    auth_url: Option<String>,
    chrome_error: Option<String>,
    email: Option<String>,
    error: Option<String>,
    created_at: f64,
}

impl ProfileFlowSnapshot {
    fn to_value(&self) -> Value {
        let mut d = Dict::default();
        d.insert("flow_id".into(), Value::Str(self.flow_id.clone()));
        d.insert("provider".into(), Value::Str(self.provider.clone()));
        d.insert("id".into(), Value::Str(self.id.clone()));
        d.insert("folder".into(), Value::Str(self.folder.clone()));
        d.insert("state".into(), Value::Str(self.state.clone()));
        d.insert(
            "auth_url".into(),
            self.auth_url
                .as_deref()
                .map_or(Value::None, |s| Value::Str(s.into())),
        );
        d.insert(
            "chrome_error".into(),
            self.chrome_error
                .as_deref()
                .map_or(Value::None, |s| Value::Str(s.into())),
        );
        d.insert(
            "email".into(),
            self.email
                .as_deref()
                .map_or(Value::None, |s| Value::Str(s.into())),
        );
        d.insert(
            "error".into(),
            self.error
                .as_deref()
                .map_or(Value::None, |s| Value::Str(s.into())),
        );
        Value::Dict(d)
    }
}

struct ProfileFlowHandle {
    snapshot: Arc<Mutex<ProfileFlowSnapshot>>,
    cancel_flag: Arc<AtomicBool>,
}

pub struct ProfileConnectManager {
    flows: Mutex<HashMap<String, Arc<ProfileFlowHandle>>>,
}

impl ProfileConnectManager {
    fn new() -> Self {
        Self {
            flows: Mutex::new(HashMap::new()),
        }
    }

    fn random_flow_id() -> Result<String, String> {
        let mut bytes = [0u8; 16];
        getrandom::getrandom(&mut bytes).map_err(|e| format!("RNG failure: {e}"))?;
        Ok(hex_encode(&bytes))
    }

    pub fn start(
        &self,
        provider: &str,
        id: &str,
        chrome_mode: ChromeMode,
        existing_entries: &[String],
    ) -> Result<Value, String> {
        if lp_devices::rights::elevated() {
            return Err("Run DH 17.03 as a standard user, not Administrator.".into());
        }
        let id = id.trim();
        let folder = profile_folder_for(provider, id)?;
        let existing = parse_existing_profiles(existing_entries);
        validate_new_profile_target(provider, id, &folder, &existing)?;

        let cli_path = lp_devices::rights::which(provider, &mut Vec::new())
            .ok_or_else(|| format!("{provider} CLI was not found on PATH."))?;
        std::fs::create_dir_all(&folder)
            .map_err(|e| format!("Could not create profile directory: {e}"))?;

        let flow_id = Self::random_flow_id()?;
        let snapshot = Arc::new(Mutex::new(ProfileFlowSnapshot {
            flow_id: flow_id.clone(),
            provider: provider.to_string(),
            id: id.to_string(),
            folder: folder.to_string_lossy().into_owned(),
            state: "starting".into(),
            auth_url: None,
            chrome_error: None,
            email: None,
            error: None,
            created_at: now_epoch(),
        }));
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let handle = Arc::new(ProfileFlowHandle {
            snapshot: Arc::clone(&snapshot),
            cancel_flag: Arc::clone(&cancel_flag),
        });

        {
            let mut map = self
                .flows
                .lock()
                .map_err(|_| "Profile connect lock poisoned.".to_string())?;
            let now = now_epoch();
            map.retain(|_, h| {
                h.snapshot
                    .lock()
                    .is_ok_and(|s| now - s.created_at < FLOW_RETENTION_S)
            });
            for other in map.values() {
                if other.snapshot.lock().is_ok_and(|s| {
                    s.provider == provider && matches!(s.state.as_str(), "starting" | "waiting_browser")
                }) {
                    other.cancel_flag.store(true, Ordering::Relaxed);
                }
            }
            map.insert(flow_id, Arc::clone(&handle));
        }

        let provider_owned = provider.to_string();
        let id_owned = id.to_string();
        std::thread::Builder::new()
            .name(format!("connect-{provider_owned}"))
            .spawn(move || {
                run_profile_connect(
                    provider_owned,
                    id_owned,
                    cli_path,
                    folder,
                    chrome_mode,
                    existing,
                    snapshot,
                    cancel_flag,
                );
            })
            .map_err(|e| format!("Failed starting login worker: {e}"))?;

        let val = handle
            .snapshot
            .lock()
            .map(|s| s.to_value())
            .map_err(|_| "Snapshot lock error.".to_string())?;
        Ok(val)
    }

    pub fn status(&self, flow_id: &str) -> Result<Value, String> {
        let map = self
            .flows
            .lock()
            .map_err(|_| "Profile connect lock poisoned.".to_string())?;
        let handle = map
            .get(flow_id)
            .ok_or_else(|| "Login session not found or expired.".to_string())?;
        let val = handle
            .snapshot
            .lock()
            .map(|s| s.to_value())
            .map_err(|_| "Snapshot lock error.".to_string())?;
        Ok(val)
    }

    pub fn cancel(&self, flow_id: &str) -> Result<Value, String> {
        let map = self
            .flows
            .lock()
            .map_err(|_| "Profile connect lock poisoned.".to_string())?;
        let handle = map
            .get(flow_id)
            .ok_or_else(|| "Login session not found or expired.".to_string())?;
        handle.cancel_flag.store(true, Ordering::Relaxed);
        if let Ok(mut s) = handle.snapshot.lock() {
            if matches!(s.state.as_str(), "starting" | "waiting_browser") {
                s.state = "cancelled".into();
            }
            return Ok(s.to_value());
        }
        Err("Snapshot lock error.".into())
    }
}

fn spawn_chunk_reader(mut reader: impl Read + Send + 'static, buf: Arc<Mutex<String>>) {
    let _ = std::thread::Builder::new()
        .name("profile-login-read".into())
        .spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&chunk[..n]);
                        if let Ok(mut guard) = buf.lock() {
                            if guard.len() + text.len() <= MAX_OUTPUT_BYTES {
                                guard.push_str(&text);
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
            }
        });
}

fn stop_child(mut child: std::process::Child) {
    #[cfg(windows)]
    {
        let killer = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
            .join("System32")
            .join("taskkill.exe");
        let mut kill_cmd = Command::new(killer);
        kill_cmd
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hidden(&mut kill_cmd);
        let _ = kill_cmd.status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn fail_flow(snapshot: &Mutex<ProfileFlowSnapshot>, msg: String) {
    if let Ok(mut s) = snapshot.lock() {
        s.state = "failed".into();
        s.error = Some(msg);
    }
}

#[allow(clippy::too_many_arguments)]
fn run_profile_connect(
    provider: String,
    _id: String,
    cli_path: PathBuf,
    folder: PathBuf,
    chrome_mode: ChromeMode,
    existing: Vec<ExistingProfile>,
    snapshot: Arc<Mutex<ProfileFlowSnapshot>>,
    cancel_flag: Arc<AtomicBool>,
) {
    let check_email = |stop: &AtomicBool| {
        if provider == "codex" {
            read_codex_profile_email(&cli_path, &folder, stop)
        } else {
            read_claude_profile_email(&cli_path, &folder, stop)
        }
    };

    let already = match check_email(&cancel_flag) {
        Ok(email) => email,
        Err(why) => {
            fail_flow(&snapshot, why.text);
            return;
        }
    };

    if already.is_none() {
        let env = if provider == "codex" {
            codex_profile_env(&folder)
        } else {
            claude_profile_env(&folder)
        };
        let mut cmd = Command::new(&cli_path);
        if provider == "codex" {
            cmd.arg("login");
        } else {
            cmd.args(["auth", "login", "--claudeai"]);
        }
        cmd.current_dir(&folder)
            .env_clear()
            .envs(env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hidden(&mut cmd);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                fail_flow(&snapshot, format!("Cannot start {provider} login: {e}"));
                return;
            }
        };
        let out_buf = Arc::new(Mutex::new(String::new()));
        if let Some(out) = child.stdout.take() {
            spawn_chunk_reader(out, Arc::clone(&out_buf));
        }
        if let Some(err) = child.stderr.take() {
            spawn_chunk_reader(err, Arc::clone(&out_buf));
        }

        if let Ok(mut s) = snapshot.lock() {
            s.state = "waiting_browser".into();
        }

        let deadline = Instant::now() + Duration::from_secs_f64(FLOW_TIMEOUT_S);
        let mut opened_url = false;
        loop {
            if cancel_flag.load(Ordering::Relaxed) {
                stop_child(child);
                let _ = std::fs::remove_dir(&folder);
                if let Ok(mut s) = snapshot.lock() {
                    s.state = "cancelled".into();
                }
                return;
            }
            if !opened_url {
                if let Ok(text) = out_buf.lock() {
                    if let Some(url) = extract_auth_url(&text) {
                        opened_url = true;
                        let chrome_err = if matches!(chrome_mode, ChromeMode::Profile(_) | ChromeMode::Incognito) {
                            chrome::open_url(&url, &chrome_mode).err()
                        } else {
                            None
                        };
                        if let Ok(mut s) = snapshot.lock() {
                            s.auth_url = Some(url);
                            s.chrome_error = chrome_err;
                        }
                    }
                }
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        let _ = std::fs::remove_dir(&folder);
                        fail_flow(
                            &snapshot,
                            format!("{provider} login did not complete (exit {}).", status.code().unwrap_or(1)),
                        );
                        return;
                    }
                    break;
                }
                Ok(None) => {}
                Err(e) => {
                    stop_child(child);
                    let _ = std::fs::remove_dir(&folder);
                    fail_flow(&snapshot, format!("Login process error: {e}"));
                    return;
                }
            }
            if Instant::now() >= deadline {
                stop_child(child);
                let _ = std::fs::remove_dir(&folder);
                fail_flow(&snapshot, "Login timed out after 3 minutes.".into());
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    let email = match check_email(&cancel_flag) {
        Ok(Some(email)) => email,
        Ok(None) => {
            fail_flow(&snapshot, format!("{provider} CLI did not confirm a signed-in account."));
            return;
        }
        Err(why) => {
            fail_flow(&snapshot, why.text);
            return;
        }
    };

    if existing.iter().any(|p| p.email.eq_ignore_ascii_case(&email)) {
        fail_flow(
            &snapshot,
            format!("Account '{email}' is already registered in another {provider} profile."),
        );
        return;
    }

    if let Ok(mut s) = snapshot.lock() {
        s.state = "completed".into();
        s.email = Some(email);
        s.error = None;
    }
}

pub fn profile_connect_manager() -> &'static ProfileConnectManager {
    static MANAGER: OnceLock<ProfileConnectManager> = OnceLock::new();
    MANAGER.get_or_init(ProfileConnectManager::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_new_profile_target_enforces_limits_and_uniqueness() {
        let existing = vec![
            ExistingProfile {
                id: "Work".into(),
                folder: r"C:\AI-Profiles\codex-Work".into(),
                email: "work@example.com".into(),
            },
        ];
        assert!(validate_new_profile_target("codex", "work", Path::new(r"C:\AI-Profiles\codex-2"), &existing).is_err());
        assert!(validate_new_profile_target("codex", "Personal", Path::new(r"C:\AI-Profiles\codex-Work"), &existing).is_err());
        assert!(validate_new_profile_target("codex", "bad name", Path::new(r"C:\AI-Profiles\codex-2"), &existing).is_err());
        assert!(validate_new_profile_target("codex", "Personal", Path::new(r"C:\AI-Profiles\codex-Personal"), &existing).is_ok());

        let five: Vec<_> = (1..=5)
            .map(|i| ExistingProfile {
                id: format!("p{i}"),
                folder: format!(r"C:\AI-Profiles\claude-p{i}"),
                email: format!("p{i}@example.com"),
            })
            .collect();
        assert!(validate_new_profile_target("claude", "p6", Path::new(r"C:\AI-Profiles\claude-p6"), &five).is_ok());

        let max_list: Vec<_> = (1..=MAX_PROFILES)
            .map(|i| ExistingProfile {
                id: format!("m{i}"),
                folder: format!(r"C:\AI-Profiles\claude-m{i}"),
                email: format!("m{i}@example.com"),
            })
            .collect();
        assert!(validate_new_profile_target("claude", "overflow", Path::new(r"C:\AI-Profiles\claude-overflow"), &max_list).is_err());
    }

    #[test]
    fn test_regression_validate_rejects_case_insensitive_folder_and_bad_provider() {
        let existing = vec![ExistingProfile {
            id: "Alpha".into(),
            folder: r"C:\AI-Profiles\codex-Alpha".into(),
            email: "a@example.com".into(),
        }];
        if cfg!(windows) {
            assert!(validate_new_profile_target("codex", "Beta", Path::new(r"c:\ai-profiles\codex-alpha"), &existing).is_err());
        }
        assert!(validate_new_profile_target("agy", "Beta", Path::new(r"C:\AI-Profiles\agy-Beta"), &existing).is_err());
    }
}
