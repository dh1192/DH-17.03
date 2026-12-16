//! Chrome discovery, profile metadata reading (`Local State`), and safe URL launching.
//! Reads only profile display metadata (`profile.info_cache`); never reads Cookies or Login Data.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use lp_py::{Dict, Value};

use crate::registry::{Hive, Registry, View};

const MAX_LOCAL_STATE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_URL_BYTES: usize = 4096;
const MAX_PROFILE_DIR_CHARS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChromeProfile {
    pub dir: String,
    pub name: String,
    pub hint: String,
}

impl ChromeProfile {
    pub fn to_value(&self) -> Value {
        let mut d = Dict::default();
        d.insert("dir".into(), Value::Str(self.dir.clone()));
        d.insert("name".into(), Value::Str(self.name.clone()));
        d.insert("hint".into(), Value::Str(self.hint.clone()));
        Value::Dict(d)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChromeMode {
    Profile(String),
    Incognito,
    Default,
}

impl ChromeMode {
    pub fn parse(mode: &str, profile_dir: Option<&str>) -> Result<Self, String> {
        match mode.trim() {
            "" | "default" => Ok(Self::Default),
            "incognito" => Ok(Self::Incognito),
            "profile" => {
                let dir = profile_dir.map(str::trim).unwrap_or("");
                if !is_safe_profile_dir(dir) {
                    return Err("Invalid Chrome profile directory.".into());
                }
                Ok(Self::Profile(dir.to_string()))
            }
            _ => Err("Unsupported Chrome launch mode.".into()),
        }
    }
}

/// Mask an email address for UI hints (e.g. `us***@example.com`).
pub fn mask_email(email: &str) -> String {
    let trimmed = email.trim();
    let Some((local, domain)) = trimmed.split_once('@') else {
        return String::new();
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return String::new();
    }
    let keep: String = local.chars().take(2).collect();
    format!("{keep}***@{domain}")
}

/// Validate a Chrome profile directory name (e.g. `Default`, `Profile 1`).
/// Rejects path traversal, slashes, leading dashes (flag injection), quotes, and control chars.
pub fn is_safe_profile_dir(dir: &str) -> bool {
    if dir.is_empty() || dir.len() > MAX_PROFILE_DIR_CHARS || dir != dir.trim() {
        return false;
    }
    if dir.starts_with('-') || dir.starts_with('.') || dir.contains("..") {
        return false;
    }
    dir.chars().all(|c| {
        !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '\'' | '<' | '>' | '|')
    })
}

/// Validate an HTTPS URL before handing it to Chrome without a shell.
pub fn validate_https_url(url: &str) -> Result<(), String> {
    if url.is_empty() || url.len() > MAX_URL_BYTES {
        return Err("URL length is invalid.".into());
    }
    if !url.starts_with("https://") {
        return Err("Only HTTPS URLs can be opened in Chrome.".into());
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '\\')) {
        return Err("URL contains unsafe characters.".into());
    }
    Ok(())
}

fn clean_text(value: Option<&Value>, max_chars: usize) -> String {
    let Some(Value::Str(raw)) = value else {
        return String::new();
    };
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect();
    cleaned.trim().to_string()
}

fn natural_dir_key(dir: &str) -> (u8, u64, String) {
    if dir.eq_ignore_ascii_case("Default") {
        return (0, 0, dir.to_ascii_lowercase());
    }
    if let Some(num) = dir
        .strip_prefix("Profile ")
        .and_then(|rest| rest.parse::<u64>().ok())
    {
        return (1, num, dir.to_ascii_lowercase());
    }
    (2, 0, dir.to_ascii_lowercase())
}

/// Parse Chrome's `Local State` JSON (`profile.info_cache`) into display-safe profile items.
pub fn parse_local_state_profiles(text: &str) -> Vec<ChromeProfile> {
    let Ok(Value::Dict(root)) = lp_py::json::loads(text) else {
        return Vec::new();
    };
    let Some(Value::Dict(profile)) = root.get("profile") else {
        return Vec::new();
    };
    let Some(Value::Dict(cache)) = profile.get("info_cache") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (dir, raw_entry) in cache {
        if !is_safe_profile_dir(dir) {
            continue;
        }
        let Some(entry) = raw_entry.as_dict() else {
            continue;
        };
        let name = clean_text(entry.get("name"), 64);
        let gaia_name = clean_text(entry.get("gaia_name"), 64);
        let user_name = clean_text(entry.get("user_name"), 254);
        let masked = mask_email(&user_name);
        let hint = if !masked.is_empty() {
            masked
        } else {
            gaia_name.clone()
        };
        let display_name = if !name.is_empty() {
            name
        } else if !gaia_name.is_empty() {
            gaia_name
        } else {
            dir.clone()
        };
        out.push(ChromeProfile {
            dir: dir.clone(),
            name: display_name,
            hint,
        });
    }
    out.sort_by(|a, b| natural_dir_key(&a.dir).cmp(&natural_dir_key(&b.dir)));
    out
}

/// Discover Chrome profiles from `%LOCALAPPDATA%\Google\Chrome\User Data\Local State`.
pub fn discover_profiles() -> Vec<ChromeProfile> {
    #[cfg(windows)]
    let path = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|base| base.join("Google").join("Chrome").join("User Data").join("Local State"));
    #[cfg(not(windows))]
    let path: Option<PathBuf> = None;

    let Some(path) = path else {
        return Vec::new();
    };
    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let mut bytes = Vec::new();
    if file
        .take(MAX_LOCAL_STATE_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > MAX_LOCAL_STATE_BYTES
    {
        return Vec::new();
    }
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return Vec::new();
    };
    parse_local_state_profiles(text)
}

fn valid_chrome_exe(path: &Path) -> Option<PathBuf> {
    let canonical = std::fs::canonicalize(path).ok()?;
    if !canonical.is_file() {
        return None;
    }
    #[cfg(windows)]
    {
        let ext_ok = canonical
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if !ext_ok {
            return None;
        }
    }
    Some(canonical)
}

fn find_chrome_with_registry(reg: Option<&dyn Registry>) -> Option<PathBuf> {
    if let Some(reg) = reg {
        for hive in [Hive::LocalMachine, Hive::CurrentUser] {
            for view in [View::Own, View::Wide, View::Narrow] {
                if let Some(entry) = reg.value(
                    hive,
                    view,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe",
                    "",
                ) {
                    let raw = entry.text();
                    let cleaned = raw.trim().trim_matches('"');
                    if !cleaned.is_empty() {
                        if let Some(found) = valid_chrome_exe(Path::new(cleaned)) {
                            return Some(found);
                        }
                    }
                }
            }
        }
    }
    for var in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            let candidate = PathBuf::from(base)
                .join("Google")
                .join("Chrome")
                .join("Application")
                .join("chrome.exe");
            if let Some(found) = valid_chrome_exe(&candidate) {
                return Some(found);
            }
        }
    }
    None
}

/// Locate `chrome.exe` on Windows via Registry App Paths and standard installation folders.
pub fn find_chrome() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let reg = crate::registry::system();
    find_chrome_with_registry(reg.as_deref())
}

/// Build discrete command-line arguments for `chrome.exe` without shell interpolation.
pub fn build_chrome_args(url: &str, mode: &ChromeMode) -> Result<Vec<String>, String> {
    validate_https_url(url)?;
    match mode {
        ChromeMode::Profile(dir) => {
            if !is_safe_profile_dir(dir) {
                return Err("Invalid Chrome profile directory.".into());
            }
            Ok(vec![
                format!("--profile-directory={dir}"),
                "--new-window".into(),
                url.to_string(),
            ])
        }
        ChromeMode::Incognito => Ok(vec![
            "--incognito".into(),
            "--new-window".into(),
            url.to_string(),
        ]),
        ChromeMode::Default => Ok(vec!["--new-window".into(), url.to_string()]),
    }
}

/// Open a validated `https://` URL in Google Chrome using the requested profile/mode.
pub fn open_url(url: &str, mode: &ChromeMode) -> Result<(), String> {
    let args = build_chrome_args(url, mode)?;
    let chrome = find_chrome().ok_or_else(|| "Google Chrome was not found on this PC.".to_string())?;
    Command::new(chrome)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|why| format!("Could not launch Google Chrome: {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_email_variants() {
        assert_eq!(mask_email("example@example.com"), "ex***@example.com");
        assert_eq!(mask_email("a@b.com"), "a***@b.com");
        assert_eq!(mask_email("ab@b.com"), "a***@b.com".replace("a***", "ab***"));
        assert_eq!(mask_email("not-an-email"), "");
        assert_eq!(mask_email("@domain.com"), "");
        assert_eq!(mask_email("a@b@c.com"), "");
    }

    #[test]
    fn validate_profile_dir_rejects_traversal_and_flags() {
        assert!(is_safe_profile_dir("Default"));
        assert!(is_safe_profile_dir("Profile 1"));
        assert!(is_safe_profile_dir("Profile 19"));
        assert!(!is_safe_profile_dir(""));
        assert!(!is_safe_profile_dir("--incognito"));
        assert!(!is_safe_profile_dir("../Profile 1"));
        assert!(!is_safe_profile_dir("Profile\\1"));
        assert!(!is_safe_profile_dir("Profile/1"));
        assert!(!is_safe_profile_dir(".hidden"));
        assert!(!is_safe_profile_dir("Profile \"1\""));
        assert!(!is_safe_profile_dir("Profile\n1"));
    }

    #[test]
    fn validate_https_url_rejects_non_https_and_control_chars() {
        assert!(validate_https_url("https://accounts.google.com/o/oauth2/v2/auth?client_id=123").is_ok());
        assert!(validate_https_url("http://accounts.google.com/auth").is_err());
        assert!(validate_https_url("file:///C:/Windows/win.ini").is_err());
        assert!(validate_https_url("javascript:alert(1)").is_err());
        assert!(validate_https_url("https://accounts.google.com/auth foo").is_err());
        assert!(validate_https_url("https://accounts.google.com/auth\"bar").is_err());
        assert!(validate_https_url("https://accounts.google.com/auth\n").is_err());
    }

    #[test]
    fn parse_local_state_profiles_filters_unsafe_and_masks_email() {
        let doc = r#"{
            "profile": {
                "info_cache": {
                    "Profile 10": { "name": "Ten", "user_name": "ten@example.com", "gaia_name": "Ten User" },
                    "Default": { "name": "Main", "user_name": "main.user@gmail.com" },
                    "Profile 2": { "name": "", "gaia_name": "Second" },
                    "../evil": { "name": "Evil", "user_name": "evil@example.com" },
                    "--flag": { "name": "Flag" }
                }
            }
        }"#;
        let profiles = parse_local_state_profiles(doc);
        assert_eq!(profiles.len(), 3);
        assert_eq!(profiles[0].dir, "Default");
        assert_eq!(profiles[0].name, "Main");
        assert_eq!(profiles[0].hint, "ma***@gmail.com");
        assert_eq!(profiles[1].dir, "Profile 2");
        assert_eq!(profiles[1].name, "Second");
        assert_eq!(profiles[2].dir, "Profile 10");
        assert_eq!(profiles[2].hint, "te***@example.com");
    }

    #[test]
    fn parse_local_state_handles_invalid_json() {
        assert!(parse_local_state_profiles("not json").is_empty());
        assert!(parse_local_state_profiles("{}").is_empty());
    }

    #[test]
    fn build_chrome_args_separates_profile_and_url() {
        let args = build_chrome_args(
            "https://accounts.google.com/o/oauth2/auth",
            &ChromeMode::Profile("Profile 1".into()),
        ).unwrap();
        assert_eq!(
            args,
            vec![
                "--profile-directory=Profile 1",
                "--new-window",
                "https://accounts.google.com/o/oauth2/auth"
            ]
        );
        let incog = build_chrome_args(
            "https://accounts.google.com/o/oauth2/auth",
            &ChromeMode::Incognito,
        ).unwrap();
        assert_eq!(incog, vec!["--incognito", "--new-window", "https://accounts.google.com/o/oauth2/auth"]);
    }
}
