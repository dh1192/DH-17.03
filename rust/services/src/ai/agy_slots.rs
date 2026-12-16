//! DH 17.03: In-app 5-slot Antigravity manager using official `agy.exe` + Chrome login.
//! Slot 1 uses the current Windows user's `agy.exe`; Slots 2..5 use isolated standard Windows
//! worker accounts (`dh_agy_slot2..5`) with DPAPI-protected local worker credentials.
//! Never stores Google OAuth tokens or raw Google emails on disk or in sensor readings.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lp_py::json::Dumps;
use lp_py::{Dict, Value};
use sha2::{Digest, Sha256};

use crate::agents_usage::{
    agy_quotas, agy_version, attach_kill_on_close, hidden, local_absolute, ChildJob, Quotas,
    UsageError, AGY_MIN_VERSION, AGY_WINDOWS,
};
use crate::chrome::{self, ChromeMode};

pub const MAX_SLOT_NUMBER: u16 = 255;
const MIN_SENSOR_SLOTS: u16 = 5;
const TTL_S: f64 = 300.0;
const FLOW_TIMEOUT_S: f64 = 180.0;
const FLOW_RETENTION_S: f64 = 600.0;
const MAX_STATE_BYTES: u64 = 256 * 1024;
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
const RUN_TIMEOUT_S: f64 = 30.0;
#[cfg_attr(not(windows), allow(dead_code))]
const DPAPI_ENTROPY: &[u8] = b"DH1703-AGY-WORKERS-V1";

static FILE_LOCK: Mutex<()> = Mutex::new(());
#[cfg(windows)]
static ISOLATED_EXEC_LOCK: Mutex<()> = Mutex::new(());

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

pub fn valid_slot_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn base_dir() -> Option<PathBuf> {
    if let Some(overridden) = lp_devices::rights::believed_var_os("LP_TEST_AGY_SLOTS_DIR") {
        return Some(PathBuf::from(overridden));
    }
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("DH1703").join("AGYSlots"))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn shared_agy_exe() -> Option<PathBuf> {
    if let Some(overridden) = lp_devices::rights::believed_var_os("LP_TEST_SHARED_AGY_EXE") {
        return Some(PathBuf::from(overridden));
    }
    #[cfg(windows)]
    {
        std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .map(|p| p.join("DH1703").join("agy-bin").join("agy.exe"))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Strip Windows `\\?\` verbatim prefix when followed by a drive root (`\\?\C:\...`).
pub fn strip_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            let bytes = rest.as_bytes();
            if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/') {
                return PathBuf::from(rest);
            }
        }
    }
    path
}

fn primary_agy_exe() -> Result<PathBuf, UsageError> {
    let path = lp_devices::rights::which("agy", &mut Vec::new()).ok_or_else(|| {
        UsageError {
            text: "Antigravity CLI (agy) not found on PATH".into(),
            reason: "missing".into(),
            version: String::new(),
        }
    })?;
    let canonical = strip_verbatim(std::fs::canonicalize(&path).map_err(|_| UsageError {
        text: "Antigravity requires a local native CLI".into(),
        reason: "invalid_path".into(),
        version: String::new(),
    })?);
    if !canonical.is_file() || !local_absolute(&canonical) {
        return Err(UsageError {
            text: "Antigravity requires a local native CLI".into(),
            reason: "invalid_path".into(),
            version: String::new(),
        });
    }
    #[cfg(windows)]
    if !canonical
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(UsageError {
            text: "Antigravity requires a native .exe CLI".into(),
            reason: "invalid_path".into(),
            version: String::new(),
        });
    }
    Ok(canonical)
}

fn isolated_agy_exe() -> Result<PathBuf, UsageError> {
    let Some(path) = shared_agy_exe() else {
        return Err(UsageError {
            text: "Isolated Antigravity environment is not configured.".into(),
            reason: "isolated_missing".into(),
            version: String::new(),
        });
    };
    let Ok(canonical) = std::fs::canonicalize(&path).map(strip_verbatim) else {
        return Err(UsageError {
            text: "Isolated Antigravity CLI is not provisioned.".into(),
            reason: "isolated_missing".into(),
            version: String::new(),
        });
    };
    if !canonical.is_file() || !local_absolute(&canonical) {
        return Err(UsageError {
            text: "Isolated Antigravity CLI path is invalid.".into(),
            reason: "isolated_missing".into(),
            version: String::new(),
        });
    }
    #[cfg(windows)]
    if !canonical
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(UsageError {
            text: "Isolated Antigravity CLI must be an .exe.".into(),
            reason: "isolated_missing".into(),
            version: String::new(),
        });
    }
    Ok(canonical)
}

fn sha256_hex(input: &[u8]) -> String {
    let digest = Sha256::digest(input);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn email_hash_and_mask(email: &str) -> (String, String) {
    let normalized = email.trim().to_ascii_lowercase();
    (sha256_hex(normalized.as_bytes()), chrome::mask_email(&normalized))
}

fn valid_email(candidate: &str) -> bool {
    if candidate.is_empty() || candidate.len() > 254 {
        return false;
    }
    if candidate
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '|' | '<' | '>' | '"' | '\''))
    {
        return false;
    }
    let Some((local, domain)) = candidate.split_once('@') else {
        return false;
    };
    !local.is_empty() && !domain.is_empty() && !domain.contains('@') && domain.contains('.')
}

/// Extract verified email from `agy login --status` output (`Signed in as <email> ...`).
pub fn parse_agy_status_email(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        let Some(pos) = lower.find("signed in as ") else {
            continue;
        };
        let rest = trimmed[pos + "signed in as ".len()..].trim_start();
        let token = rest.split_whitespace().next().unwrap_or("");
        let cleaned = token.trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | ')' | ']'));
        if valid_email(cleaned) {
            return Some(cleaned.to_ascii_lowercase());
        }
    }
    None
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for inner in chars.by_ref() {
                    if ('@'..='~').contains(&inner) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Extract the Google OAuth sign-in URL printed by `agy login --no-browser`.
pub fn extract_auth_url(text: &str) -> Option<String> {
    let clean = strip_ansi(text);
    let mut candidates = Vec::new();
    let mut search_from = 0usize;
    while let Some(offset) = clean[search_from..].find("https://") {
        let start = search_from + offset;
        let rest = &clean[start..];
        let end = rest
            .find(|c: char| {
                c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ']')
            })
            .unwrap_or(rest.len());
        let candidate = rest[..end].trim_end_matches(|c: char| matches!(c, '.' | ',' | ';'));
        if chrome::validate_https_url(candidate).is_ok() {
            candidates.push(candidate.to_string());
        }
        search_from = start + "https://".len();
    }
    candidates
        .iter()
        .find(|u| u.starts_with("https://accounts.google.com/"))
        .or_else(|| {
            candidates
                .iter()
                .find(|u| u.contains("/oauth") || u.contains("auth."))
        })
        .cloned()
        .or_else(|| candidates.into_iter().next())
}

// -- Atomic JSON persistence --------------------------------------------------------------------

fn read_bounded(path: &Path) -> Result<Option<String>, String> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Cannot open {}: {e}", path.display())),
    };
    let mut bytes = Vec::new();
    file.take(MAX_STATE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    if bytes.len() as u64 > MAX_STATE_BYTES {
        return Err("State file exceeds size limit.".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "State file is not valid UTF-8.".to_string())?;
    Ok(Some(text))
}

fn write_atomic(path: &Path, content: &[u8]) -> Result<(), String> {
    let Some(parent) = path.parent() else {
        return Err("Invalid file path.".into());
    };
    std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create folder: {e}"))?;
    let mut rand_bytes = [0u8; 8];
    getrandom::getrandom(&mut rand_bytes).map_err(|e| format!("RNG error: {e}"))?;
    let suffix: String = rand_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("state");
    let tmp = parent.join(format!(".{name}.{suffix}.tmp"));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(content)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Cannot write temporary file: {e}"));
    }
    for attempt in 0..5 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(_) if attempt < 4 => std::thread::sleep(Duration::from_millis(40)),
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("Cannot replace {}: {e}", path.display()));
            }
        }
    }
    Ok(())
}

// -- Hex helpers --------------------------------------------------------------------------------

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(text: &str) -> Result<Vec<u8>, String> {
    let s = text.trim();
    if !s.len().is_multiple_of(2) {
        return Err("Invalid hex length.".into());
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for pair in bytes.chunks_exact(2) {
        let hi = char::from(pair[0]).to_digit(16);
        let lo = char::from(pair[1]).to_digit(16);
        match (hi, lo) {
            (Some(h), Some(l)) => out.push(((h << 4) | l) as u8),
            _ => return Err("Invalid hex character.".into()),
        }
    }
    Ok(out)
}

// -- Slot Config Registry -----------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct AgySlotConfig {
    pub slot: u16,
    pub id: String,
    pub backend: String,
    pub chrome_profile: String,
    pub email_hash: Option<String>,
    pub email_masked: Option<String>,
    pub connected_at: f64,
}

impl AgySlotConfig {
    fn to_value(&self) -> Value {
        let mut d = Dict::default();
        d.insert("slot".into(), Value::int(i64::from(self.slot)));
        d.insert("id".into(), Value::Str(self.id.clone()));
        d.insert("backend".into(), Value::Str(self.backend.clone()));
        d.insert("chrome_profile".into(), Value::Str(self.chrome_profile.clone()));
        d.insert(
            "email_hash".into(),
            self.email_hash.as_deref().map_or(Value::None, |s| Value::Str(s.into())),
        );
        d.insert(
            "email_masked".into(),
            self.email_masked.as_deref().map_or(Value::None, |s| Value::Str(s.into())),
        );
        d.insert("connected_at".into(), Value::Float(self.connected_at));
        Value::Dict(d)
    }

    fn from_value(v: &Value) -> Option<Self> {
        let d = v.as_dict()?;
        let slot = d.get("slot").and_then(Value::to_f64)?;
        if !(1.0..=f64::from(MAX_SLOT_NUMBER)).contains(&slot) || slot.fract() != 0.0 {
            return None;
        }
        let slot = slot as u16;
        let id = d.get("id")?.as_str()?.to_string();
        if !valid_slot_id(&id) {
            return None;
        }
        let expected_backend = if slot == 1 { "primary" } else { "isolated" };
        let backend = d
            .get("backend")
            .and_then(Value::as_str)
            .unwrap_or(expected_backend);
        if backend != expected_backend {
            return None;
        }
        let chrome_profile = d
            .get("chrome_profile")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let email_hash = match d.get("email_hash") {
            Some(Value::Str(s)) if s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) => {
                Some(s.to_ascii_lowercase())
            }
            None | Some(Value::None) => None,
            _ => return None,
        };
        let email_masked = match d.get("email_masked") {
            Some(Value::Str(s)) if !s.is_empty() && s.len() <= 254 => Some(s.clone()),
            None | Some(Value::None) => None,
            _ => return None,
        };
        let connected_at = d
            .get("connected_at")
            .and_then(Value::to_f64)
            .filter(|t| t.is_finite() && *t >= 0.0)
            .unwrap_or(0.0);
        Some(Self {
            slot,
            id,
            backend: backend.to_string(),
            chrome_profile,
            email_hash,
            email_masked,
            connected_at,
        })
    }
}

pub fn parse_slots_json(text: &str) -> Result<Vec<AgySlotConfig>, String> {
    let root = lp_py::json::loads(text).map_err(|_| "Invalid slots.json".to_string())?;
    let dict = root.as_dict().ok_or_else(|| "Invalid slots.json root".to_string())?;
    let ver = dict.get("version").and_then(Value::to_f64);
    if ver != Some(1.0) {
        return Err("Unsupported slots.json version.".into());
    }
    let list = dict
        .get("slots")
        .and_then(Value::as_list)
        .ok_or_else(|| "Missing slots list.".to_string())?;
    if list.len() > usize::from(MAX_SLOT_NUMBER) {
        return Err("Too many Antigravity slots.".into());
    }
    let mut seen_slots = HashSet::new();
    let mut seen_ids = HashSet::new();
    let mut seen_emails = HashSet::new();
    let mut out = Vec::new();
    for item in list {
        let cfg = AgySlotConfig::from_value(item).ok_or_else(|| "Invalid slot entry.".to_string())?;
        if !seen_slots.insert(cfg.slot) || !seen_ids.insert(cfg.id.to_ascii_lowercase()) {
            return Err("Duplicate Antigravity slot or ID.".into());
        }
        if let Some(hash) = &cfg.email_hash {
            if !seen_emails.insert(hash.clone()) {
                return Err("Duplicate Google account in Antigravity slots.".into());
            }
        }
        out.push(cfg);
    }
    out.sort_by_key(|s| s.slot);
    Ok(out)
}

fn serialize_slots_json(slots: &[AgySlotConfig]) -> String {
    let mut root = Dict::default();
    root.insert("version".into(), Value::int(1));
    root.insert(
        "slots".into(),
        Value::List(slots.iter().map(AgySlotConfig::to_value).collect()),
    );
    lp_py::json::dumps(&Value::Dict(root), &Dumps::file(2))
}

pub fn configured_slots() -> Vec<AgySlotConfig> {
    let Ok(_guard) = FILE_LOCK.lock() else {
        return Vec::new();
    };
    let Some(base) = base_dir() else {
        return Vec::new();
    };
    match read_bounded(&base.join("slots.json")) {
        Ok(Some(text)) => parse_slots_json(&text).unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn save_slots_locked(base: &Path, slots: &[AgySlotConfig]) -> Result<(), String> {
    let mut sorted = slots.to_vec();
    sorted.sort_by_key(|s| s.slot);
    let json = serialize_slots_json(&sorted);
    // Validate via parser before writing.
    parse_slots_json(&json)?;
    write_atomic(&base.join("slots.json"), json.as_bytes())
}

fn upsert_slot(new_cfg: AgySlotConfig) -> Result<Vec<AgySlotConfig>, String> {
    let _guard = FILE_LOCK
        .lock()
        .map_err(|_| "Slot storage lock poisoned.".to_string())?;
    let base = base_dir().ok_or_else(|| "AGYSlots directory unavailable.".to_string())?;
    let path = base.join("slots.json");
    let mut slots = match read_bounded(&path)? {
        Some(text) => parse_slots_json(&text)?,
        None => Vec::new(),
    };
    for existing in &slots {
        if existing.slot == new_cfg.slot {
            continue;
        }
        if existing.id.eq_ignore_ascii_case(&new_cfg.id) {
            return Err(format!("ID '{}' is already used on slot {}.", new_cfg.id, existing.slot));
        }
        if let (Some(a), Some(b)) = (&existing.email_hash, &new_cfg.email_hash) {
            if a == b {
                return Err(format!(
                    "This Google account is already connected on slot {} ({}).",
                    existing.slot, existing.id
                ));
            }
        }
    }
    slots.retain(|s| s.slot != new_cfg.slot);
    slots.push(new_cfg);
    save_slots_locked(&base, &slots)?;
    Ok(slots)
}

pub fn rename_slot(slot: u16, new_id: &str) -> Result<(), String> {
    if !(1..=MAX_SLOT_NUMBER).contains(&slot) {
        return Err(format!("Slot must be between 1 and {MAX_SLOT_NUMBER}."));
    }
    let new_id = new_id.trim();
    if !valid_slot_id(new_id) {
        return Err("ID must be 1-32 ASCII letters, digits, '-' or '_'.".into());
    }
    let _guard = FILE_LOCK
        .lock()
        .map_err(|_| "Slot storage lock poisoned.".to_string())?;
    let base = base_dir().ok_or_else(|| "AGYSlots directory unavailable.".to_string())?;
    let path = base.join("slots.json");
    let mut slots = match read_bounded(&path)? {
        Some(text) => parse_slots_json(&text)?,
        None => return Err("Slot is not configured.".into()),
    };
    if slots
        .iter()
        .any(|s| s.slot != slot && s.id.eq_ignore_ascii_case(new_id))
    {
        return Err(format!("ID '{new_id}' is already used on another slot."));
    }
    let Some(target) = slots.iter_mut().find(|s| s.slot == slot) else {
        return Err(format!("Slot {slot} is not configured."));
    };
    target.id = new_id.to_string();
    save_slots_locked(&base, &slots)?;
    agy_slots_board().rename_slot(slot, new_id);
    crate::agents::board().wake();
    Ok(())
}

// -- DPAPI Worker Credentials (Windows) ---------------------------------------------------------

struct WorkerCred {
    username: String,
    password: String,
}

impl std::fmt::Debug for WorkerCred {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerCred")
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .finish()
    }
}

impl Drop for WorkerCred {
    fn drop(&mut self) {
        // SAFETY: overwrite UTF-8 backing bytes before deallocation.
        unsafe {
            for b in self.password.as_bytes_mut() {
                std::ptr::write_volatile(b, 0);
            }
        }
        self.password.clear();
    }
}

#[cfg(windows)]
pub fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut entropy = DPAPI_ENTROPY.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(plain.len()).map_err(|_| "Data too large for DPAPI.".to_string())?,
        pbData: plain.as_ptr().cast_mut(),
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // SAFETY: valid input/entropy blobs; output freed with LocalFree.
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            std::ptr::null(),
            &entropy_blob,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err("Windows DPAPI CryptProtectData failed.".into());
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let copied = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData.cast());
    }
    Ok(copied)
}

#[cfg(windows)]
pub fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut entropy = DPAPI_ENTROPY.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(cipher.len()).map_err(|_| "DPAPI input too large.".to_string())?,
        pbData: cipher.as_ptr().cast_mut(),
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // SAFETY: valid cipher/entropy blobs; decrypted buffer wiped and freed with LocalFree.
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            &entropy_blob,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err("Windows DPAPI CryptUnprotectData failed.".into());
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize) };
    let copied = slice.to_vec();
    unsafe {
        for b in slice.iter_mut() {
            std::ptr::write_volatile(b, 0);
        }
        LocalFree(out_blob.pbData.cast());
    }
    Ok(copied)
}

#[cfg(not(windows))]
pub fn dpapi_protect(_plain: &[u8]) -> Result<Vec<u8>, String> {
    Err("DPAPI is only supported on Windows.".into())
}

#[cfg(not(windows))]
pub fn dpapi_unprotect(_cipher: &[u8]) -> Result<Vec<u8>, String> {
    Err("DPAPI is only supported on Windows.".into())
}

#[cfg(windows)]
fn wipe_string(s: &mut String) {
    // SAFETY: overwrite UTF-8 backing bytes before clearing/drop.
    unsafe {
        for b in s.as_bytes_mut() {
            std::ptr::write_volatile(b, 0);
        }
    }
    s.clear();
}

#[cfg(windows)]
fn parse_workers_payload(text: &str) -> Result<HashMap<u16, WorkerCred>, String> {
    let root = lp_py::json::loads(text).map_err(|_| "Invalid worker payload.".to_string())?;
    let dict = root
        .as_dict()
        .ok_or_else(|| "Invalid worker payload root.".to_string())?;
    let workers = dict
        .get("workers")
        .and_then(Value::as_dict)
        .unwrap_or(dict);
    let mut out = HashMap::new();
    for (key, value) in workers.iter() {
        let Ok(slot) = key.trim().parse::<u16>() else {
            continue;
        };
        if !(2..=MAX_SLOT_NUMBER).contains(&slot) {
            continue;
        }
        let Some(entry) = value.as_dict() else {
            continue;
        };
        let username = entry
            .get("username")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let password = entry
            .get("password")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if !username.is_empty() && !password.is_empty() {
            out.insert(slot, WorkerCred { username, password });
        }
    }
    if out.is_empty() {
        return Err("Incomplete isolated worker credentials.".into());
    }
    Ok(out)
}

#[cfg(windows)]
fn load_all_worker_creds_unlocked(base: &Path) -> Result<HashMap<u16, WorkerCred>, String> {
    let Some(text) = read_bounded(&base.join("workers.dpapi"))? else {
        return Err("Isolated worker accounts are not initialized yet.".into());
    };
    let root = lp_py::json::loads(&text).map_err(|_| "Invalid workers.dpapi format.".to_string())?;
    let hex = root
        .as_dict()
        .and_then(|d| d.get("dpapi_hex"))
        .and_then(Value::as_str)
        .ok_or_else(|| "Missing dpapi_hex in workers.dpapi.".to_string())?;
    let cipher = hex_decode(hex)?;
    let mut plain = dpapi_unprotect(&cipher)?;
    let res = (|| {
        let json = std::str::from_utf8(&plain).map_err(|_| "Invalid DPAPI UTF-8.".to_string())?;
        parse_workers_payload(json)
    })();
    for b in &mut plain {
        // SAFETY: wipe plaintext JSON buffer before drop.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    res
}

#[cfg(windows)]
fn save_all_worker_creds_unlocked(
    base: &Path,
    creds: &HashMap<u16, WorkerCred>,
) -> Result<PathBuf, String> {
    if creds.is_empty() {
        return Err("Incomplete isolated worker credentials.".into());
    }
    let mut keys: Vec<u16> = creds.keys().copied().collect();
    keys.sort_unstable();
    let mut workers_dict = Dict::default();
    for slot in keys {
        if let Some(cred) = creds.get(&slot) {
            let mut entry = Dict::default();
            entry.insert("username".into(), Value::Str(cred.username.clone()));
            entry.insert("password".into(), Value::Str(cred.password.clone()));
            workers_dict.insert(slot.to_string(), Value::Dict(entry));
        }
    }
    let mut root = Dict::default();
    root.insert("workers".into(), Value::Dict(workers_dict));
    let mut json = lp_py::json::dumps(&Value::Dict(root), &Dumps::default());
    let sealed_res = dpapi_protect(json.as_bytes());
    wipe_string(&mut json);
    let sealed = sealed_res?;
    let out = base.join("workers.dpapi");
    let mut doc = Dict::default();
    doc.insert("version".into(), Value::int(1));
    doc.insert("dpapi_hex".into(), Value::Str(hex_encode(&sealed)));
    let payload = lp_py::json::dumps(&Value::Dict(doc), &Dumps::default());
    write_atomic(&out, payload.as_bytes())?;
    Ok(out)
}

#[cfg(windows)]
fn absorb_staging_if_present(base: &Path) {
    let staging = base.join("workers.staging.json");
    let Ok(Some(mut text)) = read_bounded(&staging) else {
        return;
    };
    let parsed = parse_workers_payload(&text);
    wipe_string(&mut text);
    let Ok(new_map) = parsed else {
        return;
    };
    let mut merged = load_all_worker_creds_unlocked(base).unwrap_or_default();
    for (slot, cred) in new_map {
        merged.insert(slot, cred);
    }
    if save_all_worker_creds_unlocked(base, &merged).is_ok() {
        let _ = std::fs::remove_file(&staging);
    }
}

#[cfg(windows)]
fn load_worker_cred(slot: u16) -> Result<WorkerCred, UsageError> {
    let failed = |msg: &str| UsageError {
        text: msg.to_string(),
        reason: "isolated_missing".into(),
        version: String::new(),
    };
    let _guard = FILE_LOCK
        .lock()
        .map_err(|_| failed("Slot storage lock poisoned."))?;
    let base = base_dir().ok_or_else(|| failed("AGYSlots folder unavailable."))?;
    absorb_staging_if_present(&base);
    let mut map = load_all_worker_creds_unlocked(&base).map_err(|e| failed(&e))?;
    map.remove(&slot)
        .ok_or_else(|| failed(&format!("Missing worker credentials for slot {slot}.")))
}

#[cfg(not(windows))]
fn load_worker_cred(_slot: u16) -> Result<WorkerCred, UsageError> {
    Err(UsageError {
        text: "Isolated worker accounts require Windows.".into(),
        reason: "isolated_missing".into(),
        version: String::new(),
    })
}

pub fn provisioned_slots() -> Vec<u16> {
    #[cfg(windows)]
    {
        let Ok(_guard) = FILE_LOCK.lock() else {
            return Vec::new();
        };
        let Some(base) = base_dir() else {
            return Vec::new();
        };
        absorb_staging_if_present(&base);
        let Ok(map) = load_all_worker_creds_unlocked(&base) else {
            return Vec::new();
        };
        let mut slots: Vec<u16> = map.keys().copied().collect();
        slots.sort_unstable();
        slots
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn isolated_setup_status() -> Dict {
    let exe_ready = isolated_agy_exe().is_ok();
    let slots = provisioned_slots();
    let creds_ready = !slots.is_empty();
    let max_slot = slots.last().copied().unwrap_or(0);

    let mut d = Dict::default();
    d.insert("ready".into(), Value::Bool(exe_ready && creds_ready));
    d.insert("exe_ready".into(), Value::Bool(exe_ready));
    d.insert("creds_ready".into(), Value::Bool(creds_ready));
    d.insert(
        "provisioned_slots".into(),
        Value::List(slots.into_iter().map(|s| Value::int(i64::from(s))).collect()),
    );
    d.insert(
        "max_provisioned_slot".into(),
        Value::int(i64::from(max_slot)),
    );
    d
}

/// Seal a JSON string `{ "workers": { "2": { "username": ..., "password": ... }, ... } }`
/// into `%LOCALAPPDATA%\DH1703\AGYSlots\workers.dpapi` for the current user.
pub fn seal_workers_json(json: &str) -> Result<PathBuf, String> {
    #[cfg(not(windows))]
    {
        let _ = json;
        Err("DPAPI sealing requires Windows.".into())
    }
    #[cfg(windows)]
    {
        let new_map = parse_workers_payload(json)?;
        let _guard = FILE_LOCK
            .lock()
            .map_err(|_| "Slot storage lock poisoned.".to_string())?;
        let base = base_dir().ok_or_else(|| "AGYSlots folder unavailable.".to_string())?;
        let mut merged = load_all_worker_creds_unlocked(&base).unwrap_or_default();
        for (slot, cred) in new_map {
            merged.insert(slot, cred);
        }
        save_all_worker_creds_unlocked(&base, &merged)
    }
}

// -- Process Runners (Primary & Isolated Windows User) ------------------------------------------

enum ManagedChild {
    Std(Child, Option<ChildJob>),
    #[cfg(windows)]
    Win(windows_proc::WinChild),
}

impl ManagedChild {
    fn try_wait(&mut self) -> Result<Option<i32>, String> {
        match self {
            Self::Std(c, _) => c
                .try_wait()
                .map(|opt| opt.map(|s| s.code().unwrap_or(1)))
                .map_err(|e| e.to_string()),
            #[cfg(windows)]
            Self::Win(w) => w.try_wait(),
        }
    }

    fn kill_and_wait(&mut self) {
        match self {
            Self::Std(c, job) => {
                drop(job.take());
                let _ = c.kill();
                let _ = c.wait();
            }
            #[cfg(windows)]
            Self::Win(w) => w.kill_and_wait(),
        }
    }
}

struct InteractiveChild {
    child: ManagedChild,
    stdin: Option<std::fs::File>,
    /// Wait: StdChild uses `ChildStdin`, WinChild uses `std::fs::File`.
    std_stdin: Option<std::process::ChildStdin>,
    output_buf: Arc<(Mutex<String>, Condvar)>,
}

impl InteractiveChild {
    fn write_line(&mut self, line: &str) -> Result<(), String> {
        let data = format!("{line}\n");
        if let Some(mut s) = self.std_stdin.take() {
            s.write_all(data.as_bytes())
                .and_then(|()| s.flush())
                .map_err(|e| format!("Failed writing to agy stdin: {e}"))?;
            // Drop stdin after sending code so CLI sees EOF if needed.
            return Ok(());
        }
        if let Some(mut f) = self.stdin.take() {
            f.write_all(data.as_bytes())
                .and_then(|()| f.flush())
                .map_err(|e| format!("Failed writing to isolated agy stdin: {e}"))?;
            return Ok(());
        }
        Err("CLI stdin is already closed.".into())
    }

    fn current_output(&self) -> String {
        self.output_buf
            .0
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn wait_output_match<T>(
        &mut self,
        timeout: Duration,
        stop: &AtomicBool,
        mut check: impl FnMut(&str) -> Option<T>,
    ) -> Option<T> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Ok(guard) = self.output_buf.0.lock() {
                if let Some(found) = check(&guard) {
                    return Some(found);
                }
            }
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                std::thread::sleep(Duration::from_millis(30));
                if let Ok(guard) = self.output_buf.0.lock() {
                    return check(&guard);
                }
                return None;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            if let Ok(guard) = self.output_buf.0.lock() {
                let _ = self
                    .output_buf
                    .1
                    .wait_timeout(guard, left.min(Duration::from_millis(150)));
            }
        }
    }

    fn wait_exit(&mut self, timeout: Duration, stop: &AtomicBool) -> Result<i32, String> {
        let deadline = Instant::now() + timeout;
        loop {
            if stop.load(Ordering::Relaxed) {
                self.child.kill_and_wait();
                return Err("Cancelled.".into());
            }
            if let Some(code) = self.child.try_wait()? {
                return Ok(code);
            }
            if Instant::now() >= deadline {
                self.child.kill_and_wait();
                return Err("Antigravity CLI timed out.".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn kill(&mut self) {
        self.std_stdin.take();
        self.stdin.take();
        self.child.kill_and_wait();
    }
}

fn spawn_stream_reader(
    mut reader: impl Read + Send + 'static,
    buf: Arc<(Mutex<String>, Condvar)>,
) {
    let _ = std::thread::Builder::new()
        .name("agy-slot-read".into())
        .spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&chunk[..n]);
                        if let Ok(mut guard) = buf.0.lock() {
                            if guard.len() + text.len() <= MAX_OUTPUT_BYTES {
                                guard.push_str(&text);
                                buf.1.notify_all();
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

#[cfg(windows)]
mod windows_proc {
    use std::ffi::OsStr;
    use std::fs::File;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, RawHandle};
    use std::path::Path;
    use std::sync::{Arc, Condvar, Mutex};

    use windows_sys::Win32::Foundation::{
        CloseHandle, SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::System::Pipes::CreatePipe;
    use windows_sys::Win32::System::Threading::{
        CreateProcessWithLogonW, GetExitCodeProcess, TerminateProcess, WaitForSingleObject,
        CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, LOGON_WITH_PROFILE, PROCESS_INFORMATION,
        STARTF_USESHOWWINDOW, STARTF_USESTDHANDLES, STARTUPINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    pub(super) fn isolated_startup_flags() -> (u32, u16) {
        (STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW, SW_HIDE as u16)
    }

    use super::{spawn_stream_reader, InteractiveChild, ManagedChild, WorkerCred, ISOLATED_EXEC_LOCK};
    use crate::agents_usage::{attach_handle_kill_on_close, ChildJob};

    pub struct WinChild {
        process: HANDLE,
        thread: HANDLE,
        job: Option<ChildJob>,
    }

    // SAFETY: Windows process/thread handles are safely transferable across threads.
    unsafe impl Send for WinChild {}

    impl WinChild {
        pub fn try_wait(&mut self) -> Result<Option<i32>, String> {
            // SAFETY: valid process handle.
            let wait = unsafe { WaitForSingleObject(self.process, 0) };
            if wait != WAIT_OBJECT_0 {
                return Ok(None);
            }
            let mut code: u32 = 1;
            let ok = unsafe { GetExitCodeProcess(self.process, &mut code) };
            if ok == 0 {
                return Err("GetExitCodeProcess failed.".into());
            }
            Ok(Some(code as i32))
        }

        pub fn kill_and_wait(&mut self) {
            drop(self.job.take());
            if !self.process.is_null() {
                // SAFETY: terminates owned child process handle and closes handles once.
                unsafe {
                    TerminateProcess(self.process, 1);
                    WaitForSingleObject(self.process, 3000);
                    CloseHandle(self.process);
                }
                self.process = std::ptr::null_mut();
            }
            if !self.thread.is_null() {
                unsafe { CloseHandle(self.thread) };
                self.thread = std::ptr::null_mut();
            }
        }
    }

    impl Drop for WinChild {
        fn drop(&mut self) {
            drop(self.job.take());
            if !self.process.is_null() {
                unsafe {
                    if WaitForSingleObject(self.process, 0) != WAIT_OBJECT_0 {
                        TerminateProcess(self.process, 1);
                        WaitForSingleObject(self.process, 1000);
                    }
                    CloseHandle(self.process);
                }
                self.process = std::ptr::null_mut();
            }
            if !self.thread.is_null() {
                unsafe { CloseHandle(self.thread) };
                self.thread = std::ptr::null_mut();
            }
        }
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    pub fn spawn_isolated(
        exe: &Path,
        cwd: &Path,
        args: &[&str],
        cred: &WorkerCred,
        with_stdin: bool,
    ) -> Result<InteractiveChild, String> {
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: 1,
        };
        let (mut stdin_rd, mut stdin_wr): (HANDLE, HANDLE) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (mut stdout_rd, mut stdout_wr): (HANDLE, HANDLE) = (std::ptr::null_mut(), std::ptr::null_mut());
        unsafe {
            if CreatePipe(&mut stdin_rd, &mut stdin_wr, &sa, 0) == 0 {
                return Err("CreatePipe (stdin) failed.".into());
            }
            if SetHandleInformation(stdin_wr, HANDLE_FLAG_INHERIT, 0) == 0 {
                CloseHandle(stdin_rd);
                CloseHandle(stdin_wr);
                return Err("SetHandleInformation (stdin) failed.".into());
            }
            if CreatePipe(&mut stdout_rd, &mut stdout_wr, &sa, 0) == 0 {
                CloseHandle(stdin_rd);
                CloseHandle(stdin_wr);
                return Err("CreatePipe (stdout) failed.".into());
            }
            if SetHandleInformation(stdout_rd, HANDLE_FLAG_INHERIT, 0) == 0 {
                CloseHandle(stdin_rd);
                CloseHandle(stdin_wr);
                CloseHandle(stdout_rd);
                CloseHandle(stdout_wr);
                return Err("SetHandleInformation (stdout) failed.".into());
            }
        }

        let exe_str = exe.to_string_lossy();
        if exe_str.contains('"') || exe_str.chars().any(char::is_control) {
            return Err("Invalid isolated executable path.".into());
        }
        let cmd_str = format!("\"{exe_str}\" {}", args.join(" "));
        let user_w = wide(OsStr::new(&cred.username));
        let domain_w = wide(OsStr::new("."));
        let mut pass_w = wide(OsStr::new(&cred.password));
        let app_w = wide(exe.as_os_str());
        let mut cmd_w = wide(OsStr::new(&cmd_str));
        let cwd_w = wide(cwd.as_os_str());

        let (startup_flags, show_window) = isolated_startup_flags();
        let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
        si.cb = size_of::<STARTUPINFOW>() as u32;
        si.dwFlags = startup_flags;
        si.wShowWindow = show_window;
        si.hStdInput = stdin_rd;
        si.hStdOutput = stdout_wr;
        si.hStdError = stdout_wr;

        let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

        let spawn_ok = {
            let _lock = ISOLATED_EXEC_LOCK
                .lock()
                .map_err(|_| "Isolated execution lock poisoned.".to_string())?;
            unsafe {
                CreateProcessWithLogonW(
                    user_w.as_ptr(),
                    domain_w.as_ptr(),
                    pass_w.as_ptr(),
                    LOGON_WITH_PROFILE,
                    app_w.as_ptr(),
                    cmd_w.as_mut_ptr(),
                    CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT,
                    std::ptr::null(),
                    cwd_w.as_ptr(),
                    &si,
                    &mut pi,
                )
            }
        };
        let last_err = std::io::Error::last_os_error();

        // Wipe wide password buffer immediately after logon call.
        for w in &mut pass_w {
            unsafe { std::ptr::write_volatile(w, 0) };
        }

        // Always close child-side pipe handles in parent process.
        unsafe {
            CloseHandle(stdin_rd);
            CloseHandle(stdout_wr);
        }

        if spawn_ok == 0 {
            unsafe {
                CloseHandle(stdin_wr);
                CloseHandle(stdout_rd);
            }
            return Err(format!("Isolated worker launch failed: {last_err}"));
        }

        let job = attach_handle_kill_on_close(pi.hProcess);

        // SAFETY: parent owns stdin_wr and stdout_rd exclusively.
        let stdin_file = unsafe { File::from_raw_handle(stdin_wr as RawHandle) };
        let stdout_file = unsafe { File::from_raw_handle(stdout_rd as RawHandle) };
        let stdin_opt = if with_stdin {
            Some(stdin_file)
        } else {
            drop(stdin_file);
            None
        };

        let buf = Arc::new((Mutex::new(String::new()), Condvar::new()));
        spawn_stream_reader(stdout_file, Arc::clone(&buf));

        Ok(InteractiveChild {
            child: ManagedChild::Win(WinChild {
                process: pi.hProcess,
                thread: pi.hThread,
                job,
            }),
            stdin: stdin_opt,
            std_stdin: None,
            output_buf: buf,
        })
    }
}

fn spawn_primary(exe: &Path, cwd: &Path, args: &[&str], with_stdin: bool) -> Result<InteractiveChild, String> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(if with_stdin { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hidden(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start agy.exe: {e}"))?;
    let job = attach_kill_on_close(&child);
    let std_stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let buf = Arc::new((Mutex::new(String::new()), Condvar::new()));
    if let Some(out) = stdout {
        spawn_stream_reader(out, Arc::clone(&buf));
    }
    if let Some(err) = stderr {
        spawn_stream_reader(err, Arc::clone(&buf));
    }
    Ok(InteractiveChild {
        child: ManagedChild::Std(child, job),
        stdin: None,
        std_stdin,
        output_buf: buf,
    })
}

pub(crate) fn is_allowed_primary_command(args: &[&str]) -> bool {
    matches!(
        args,
        ["--version"] | ["login", "--status"] | ["usage", "--json"]
    )
}

fn spawn_slot(slot: u16, args: &[&str], with_stdin: bool) -> Result<InteractiveChild, UsageError> {
    if lp_devices::rights::elevated() {
        return Err(UsageError {
            text: "Antigravity requires a standard-user process.".into(),
            reason: "elevated".into(),
            version: String::new(),
        });
    }
    if slot == 1 {
        if !is_allowed_primary_command(args) {
            return Err(UsageError {
                text: "Slot 1 is read-only to protect your active Antigravity app account. Use isolated Slots 2+ to log in or switch accounts.".into(),
                reason: "primary_readonly".into(),
                version: String::new(),
            });
        }
        if ["GEMINI_API_KEY", "GOOGLE_API_KEY", "AGY_ADC_AUTH"]
            .iter()
            .any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()))
        {
            return Err(UsageError {
                text: "API-key/ADC environment is not supported for subscription quota.".into(),
                reason: "auth_mode".into(),
                version: String::new(),
            });
        }
        let exe = primary_agy_exe()?;
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(PathBuf::from)
            .and_then(|p| std::fs::canonicalize(p).ok())
            .filter(|p| p.is_dir() && local_absolute(p))
            .ok_or_else(|| UsageError {
                text: "User directory is unavailable.".into(),
                reason: "invalid_path".into(),
                version: String::new(),
            })?;
        spawn_primary(&exe, &home, args, with_stdin).map_err(|e| UsageError {
            text: e,
            reason: "transport".into(),
            version: String::new(),
        })
    } else {
        #[cfg(windows)]
        {
            let exe = isolated_agy_exe()?;
            let cwd = exe.parent().unwrap_or(exe.as_path());
            let cred = load_worker_cred(slot)?;
            windows_proc::spawn_isolated(&exe, cwd, args, &cred, with_stdin).map_err(|e| {
                UsageError {
                    text: e,
                    reason: "transport".into(),
                    version: String::new(),
                }
            })
        }
        #[cfg(not(windows))]
        {
            let _ = (slot, args, with_stdin);
            Err(UsageError {
                text: "Isolated Antigravity slots require Windows.".into(),
                reason: "isolated_missing".into(),
                version: String::new(),
            })
        }
    }
}

fn run_slot_command(
    slot: u16,
    args: &[&str],
    stop: &AtomicBool,
    timeout_s: f64,
) -> Result<(i32, String), UsageError> {
    let mut child = spawn_slot(slot, args, false)?;
    let code = child
        .wait_exit(Duration::from_secs_f64(timeout_s), stop)
        .map_err(|e| UsageError {
            text: e,
            reason: "transport".into(),
            version: String::new(),
        })?;
    // Give reader thread a short moment to drain trailing bytes.
    std::thread::sleep(Duration::from_millis(20));
    let output = child.current_output();
    Ok((code, output))
}

/// Poll one configured slot synchronously using its own official `agy.exe` context.
pub fn poll_slot(cfg: &AgySlotConfig, stop: &AtomicBool) -> Result<(Quotas, Option<String>), UsageError> {
    let (status_ver, ver_text) = run_slot_command(cfg.slot, &["--version"], stop, RUN_TIMEOUT_S)?;
    if status_ver != 0 || !agy_version(&ver_text).is_some_and(|v| v[..] >= AGY_MIN_VERSION[..]) {
        return Err(UsageError {
            text: "Antigravity CLI 1.5.28 or later is required.".into(),
            reason: "old".into(),
            version: String::new(),
        });
    }
    let (status_code, status_out) =
        run_slot_command(cfg.slot, &["login", "--status"], stop, RUN_TIMEOUT_S)?;
    if status_code == 1 {
        return Err(UsageError {
            text: "Sign in to Antigravity in this slot.".into(),
            reason: "signed_out".into(),
            version: String::new(),
        });
    }
    if status_code != 0 {
        return Err(UsageError {
            text: "Antigravity login status unavailable.".into(),
            reason: "transport".into(),
            version: String::new(),
        });
    }
    let live_email = parse_agy_status_email(&status_out);
    if let (Some(expected_hash), Some(actual_email)) = (&cfg.email_hash, &live_email) {
        let (actual_hash, _) = email_hash_and_mask(actual_email);
        if &actual_hash != expected_hash {
            return Err(UsageError {
                text: "Signed-in Google account no longer matches this slot.".into(),
                reason: "signed_out".into(),
                version: String::new(),
            });
        }
    }
    let (usage_code, usage_out) =
        run_slot_command(cfg.slot, &["usage", "--json"], stop, RUN_TIMEOUT_S)?;
    if usage_code != 0 {
        return Err(UsageError {
            text: "Antigravity usage command failed.".into(),
            reason: "transport".into(),
            version: String::new(),
        });
    }
    let quotas = agy_quotas(&usage_out)?;
    Ok((quotas, live_email))
}

// -- Live Board ---------------------------------------------------------------------------------

#[derive(Clone)]
struct LiveSlot {
    id: String,
    status: String,
    seen: f64,
    quotas: Quotas,
    email_masked: Option<String>,
}

struct BoardState {
    generation: u64,
    slots: HashMap<u16, LiveSlot>,
}

impl Default for BoardState {
    fn default() -> Self {
        Self {
            generation: 0,
            slots: HashMap::new(),
        }
    }
}

pub struct AgySlotsBoard {
    inner: Mutex<BoardState>,
    clock: Box<dyn Fn() -> f64 + Send + Sync>,
}

impl Default for AgySlotsBoard {
    fn default() -> Self {
        Self {
            inner: Mutex::new(BoardState::default()),
            clock: Box::new(now_epoch),
        }
    }
}

impl AgySlotsBoard {
    pub fn with_clock(clock: Box<dyn Fn() -> f64 + Send + Sync>) -> Self {
        Self {
            inner: Mutex::new(BoardState::default()),
            clock,
        }
    }

    pub fn begin_polling(&self) -> u64 {
        let Ok(mut state) = self.inner.lock() else {
            return 0;
        };
        state.generation += 1;
        state.generation
    }

    pub fn end_polling(&self, generation: u64) {
        if let Ok(mut state) = self.inner.lock() {
            if state.generation == generation {
                state.generation += 1;
                state.slots.clear();
            }
        }
    }

    pub fn record_if_current(
        &self,
        generation: u64,
        slot: u16,
        id: &str,
        email_masked: Option<String>,
        result: Result<Quotas, &str>,
    ) -> bool {
        if !(1..=MAX_SLOT_NUMBER).contains(&slot) {
            return false;
        }
        let Ok(mut state) = self.inner.lock() else {
            return false;
        };
        if state.generation != generation {
            return false;
        }
        let now = (self.clock)();
        let entry = match result {
            Ok(quotas) if !quotas.is_empty() => LiveSlot {
                id: id.to_string(),
                status: "current".into(),
                seen: now,
                quotas,
                email_masked,
            },
            Ok(_) => LiveSlot {
                id: id.to_string(),
                status: "no_limits".into(),
                seen: now,
                quotas: Quotas::new(),
                email_masked,
            },
            Err(reason) => LiveSlot {
                id: id.to_string(),
                status: if reason.is_empty() {
                    "transport".into()
                } else {
                    reason.to_string()
                },
                seen: now,
                quotas: Quotas::new(),
                email_masked,
            },
        };
        state.slots.insert(slot, entry);
        true
    }

    /// Record an immediate result from an in-app connect flow regardless of service generation.
    pub fn record_connect_snapshot(
        &self,
        slot: u16,
        id: &str,
        email_masked: Option<String>,
        quotas: Quotas,
    ) {
        if !(1..=MAX_SLOT_NUMBER).contains(&slot) {
            return;
        }
        if let Ok(mut state) = self.inner.lock() {
            let now = (self.clock)();
            state.slots.insert(
                slot,
                LiveSlot {
                    id: id.to_string(),
                    status: if quotas.is_empty() {
                        "no_limits".into()
                    } else {
                        "current".into()
                    },
                    seen: now,
                    quotas,
                    email_masked,
                },
            );
        }
    }

    pub fn rename_slot(&self, slot: u16, new_id: &str) {
        if !(1..=MAX_SLOT_NUMBER).contains(&slot) {
            return;
        }
        if let Ok(mut state) = self.inner.lock() {
            if let Some(entry) = state.slots.get_mut(&slot) {
                entry.id = new_id.to_string();
            }
        }
    }

    pub fn clear_slot(&self, slot: u16) {
        if !(1..=MAX_SLOT_NUMBER).contains(&slot) {
            return;
        }
        if let Ok(mut state) = self.inner.lock() {
            state.slots.remove(&slot);
        }
    }

    pub fn rows(
        &self,
        configs: &[AgySlotConfig],
        enabled: bool,
        include_settings_meta: bool,
    ) -> Vec<Dict> {
        self.rows_with_provisioned(configs, enabled, include_settings_meta, false, &[])
    }

    pub fn rows_with_provisioned(
        &self,
        configs: &[AgySlotConfig],
        enabled: bool,
        include_settings_meta: bool,
        exe_ready: bool,
        provisioned: &[u16],
    ) -> Vec<Dict> {
        let now = (self.clock)();
        let state = self.inner.lock().ok();
        let max_cfg = configs.iter().map(|c| c.slot).max().unwrap_or(1);
        let max_prov = if include_settings_meta {
            provisioned.iter().copied().max().unwrap_or(0)
        } else {
            0
        };
        let max_slot = if include_settings_meta {
            max_cfg.max(max_prov).max(2)
        } else {
            max_cfg.max(MIN_SENSOR_SLOTS)
        };
        (1u16..=max_slot)
            .map(|slot| {
                let mut d = Dict::default();
                d.insert("slot".into(), Value::int(i64::from(slot)));
                for (_, key, _) in AGY_WINDOWS {
                    for suffix in ["", "_reset", "_age"] {
                        d.insert(format!("{key}{suffix}"), Value::None);
                    }
                }
                let cfg = configs.iter().find(|c| c.slot == slot);
                let live = state.as_ref().and_then(|s| s.slots.get(&slot));

                if let Some(cfg) = cfg {
                    d.insert("id".into(), Value::Str(cfg.id.clone()));
                    if include_settings_meta {
                        d.insert("backend".into(), Value::Str(cfg.backend.clone()));
                        d.insert("source".into(), Value::Str("chrome".into()));
                        d.insert(
                            "chrome_profile".into(),
                            Value::Str(cfg.chrome_profile.clone()),
                        );
                        d.insert(
                            "email_masked".into(),
                            cfg.email_masked
                                .as_deref()
                                .or_else(|| live.and_then(|l| l.email_masked.as_deref()))
                                .map_or(Value::None, |s| Value::Str(s.into())),
                        );
                        d.insert(
                            "provisioned".into(),
                            Value::Bool(slot == 1 || (exe_ready && provisioned.contains(&slot))),
                        );
                    }
                    if !enabled {
                        d.insert("status".into(), Value::Str("off".into()));
                        return d;
                    }
                    let Some(live) = live else {
                        d.insert("status".into(), Value::Str("waiting".into()));
                        return d;
                    };
                    let age = now - live.seen;
                    let fresh = (-90.0..=TTL_S).contains(&age);
                    if !fresh && live.status != "waiting" {
                        d.insert("status".into(), Value::Str("stale".into()));
                        return d;
                    }
                    if live.status == "current" {
                        let mut valid = 0;
                        for (_, key, _) in AGY_WINDOWS {
                            let Some(&(used, reset)) = live.quotas.get(key) else {
                                continue;
                            };
                            if !(0.0..=100.0).contains(&used) || !used.is_finite() {
                                continue;
                            }
                            let reset_left = match reset {
                                None => None,
                                Some(r) if r.is_finite() && r > now && r <= now + 366.0 * 86400.0 => {
                                    Some(r - now)
                                }
                                Some(_) => continue,
                            };
                            d.insert(key.into(), Value::Float(used));
                            d.insert(
                                format!("{key}_reset"),
                                reset_left.map_or(Value::None, Value::Float),
                            );
                            d.insert(format!("{key}_age"), Value::Float(age.max(0.0)));
                            valid += 1;
                        }
                        d.insert(
                            "status".into(),
                            Value::Str(if valid > 0 { "current" } else { "stale" }.into()),
                        );
                    } else {
                        d.insert("status".into(), Value::Str(live.status.clone()));
                    }
                } else {
                    d.insert("id".into(), Value::None);
                    d.insert(
                        "status".into(),
                        Value::Str(if enabled { "empty" } else { "off" }.into()),
                    );
                    if include_settings_meta {
                        d.insert(
                            "backend".into(),
                            Value::Str(if slot == 1 { "primary" } else { "isolated" }.into()),
                        );
                        d.insert("source".into(), Value::Str("none".into()));
                        d.insert("email_masked".into(), Value::None);
                        d.insert(
                            "provisioned".into(),
                            Value::Bool(slot == 1 || (exe_ready && provisioned.contains(&slot))),
                        );
                    }
                }
                d
            })
            .collect()
    }
}

pub fn agy_slots_board() -> &'static AgySlotsBoard {
    static BOARD: OnceLock<AgySlotsBoard> = OnceLock::new();
    BOARD.get_or_init(AgySlotsBoard::default)
}

pub fn rows(enabled: bool, include_settings_meta: bool) -> Vec<Dict> {
    let configs = configured_slots();
    if include_settings_meta {
        let exe_ready = isolated_agy_exe().is_ok();
        let provisioned = provisioned_slots();
        agy_slots_board().rows_with_provisioned(&configs, enabled, true, exe_ready, &provisioned)
    } else {
        agy_slots_board().rows(&configs, enabled, false)
    }
}

// -- Interactive In-App Chrome Connect Flow Manager ---------------------------------------------

#[derive(Clone)]
struct ConnectFlowSnapshot {
    flow_id: String,
    slot: u16,
    id: String,
    state: String,
    auth_url: Option<String>,
    chrome_error: Option<String>,
    error: Option<String>,
    email_masked: Option<String>,
    created_at: f64,
}

impl ConnectFlowSnapshot {
    fn to_value(&self) -> Value {
        let mut d = Dict::default();
        d.insert("flow_id".into(), Value::Str(self.flow_id.clone()));
        d.insert("slot".into(), Value::int(i64::from(self.slot)));
        d.insert("id".into(), Value::Str(self.id.clone()));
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
            "error".into(),
            self.error
                .as_deref()
                .map_or(Value::None, |s| Value::Str(s.into())),
        );
        d.insert(
            "email_masked".into(),
            self.email_masked
                .as_deref()
                .map_or(Value::None, |s| Value::Str(s.into())),
        );
        Value::Dict(d)
    }
}

enum FlowCommand {
    SubmitCode(String),
    Cancel,
}

struct ConnectFlowHandle {
    snapshot: Arc<Mutex<ConnectFlowSnapshot>>,
    cancel_flag: Arc<AtomicBool>,
    sender: Mutex<Option<std::sync::mpsc::Sender<FlowCommand>>>,
}

pub struct AgyConnectManager {
    flows: Mutex<HashMap<String, Arc<ConnectFlowHandle>>>,
}

impl AgyConnectManager {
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

    fn prune_expired(map: &mut HashMap<String, Arc<ConnectFlowHandle>>) {
        let now = now_epoch();
        map.retain(|_, handle| {
            handle
                .snapshot
                .lock()
                .map(|s| now - s.created_at < FLOW_RETENTION_S)
                .unwrap_or(false)
        });
    }

    pub fn start_connect(
        &self,
        slot: u16,
        id: &str,
        chrome_mode: ChromeMode,
        reuse_primary: bool,
    ) -> Result<Value, String> {
        if lp_devices::rights::elevated() {
            return Err("Run DH 17.03 as a standard user, not Administrator.".into());
        }
        if !(1..=MAX_SLOT_NUMBER).contains(&slot) {
            return Err(format!("Slot must be between 1 and {MAX_SLOT_NUMBER}."));
        }
        let id = id.trim();
        if !valid_slot_id(id) {
            return Err("ID must be 1-32 ASCII letters, digits, '-' or '_'.".into());
        }
        let existing = configured_slots();
        if let Some(other) = existing
            .iter()
            .find(|s| s.slot != slot && s.id.eq_ignore_ascii_case(id))
        {
            return Err(format!("ID '{id}' is already used on slot {}.", other.slot));
        }

        let chrome_label = match &chrome_mode {
            ChromeMode::Profile(dir) => dir.clone(),
            ChromeMode::Incognito => "incognito".into(),
            ChromeMode::Default => "default".into(),
        };

        if slot == 1 {
            if !reuse_primary {
                return Err(
                    "Slot 1 is read-only to protect your active Antigravity app account. Connect with reuse_primary=true to monitor the current session, or use Slots 2+ for other Google accounts."
                        .into(),
                );
            }
            let stop = AtomicBool::new(false);
            let dummy = AgySlotConfig {
                slot: 1,
                id: id.to_string(),
                backend: "primary".into(),
                chrome_profile: chrome_label.clone(),
                email_hash: None,
                email_masked: None,
                connected_at: now_epoch(),
            };
            let (quotas, live_email) = poll_slot(&dummy, &stop).map_err(|e| e.text)?;
            let (email_hash, email_masked) = match live_email {
                Some(email) => {
                    let (h, m) = email_hash_and_mask(&email);
                    (Some(h), Some(m))
                }
                None => (None, None),
            };
            let final_cfg = AgySlotConfig {
                email_hash,
                email_masked: email_masked.clone(),
                ..dummy
            };
            upsert_slot(final_cfg)?;
            agy_slots_board().record_connect_snapshot(1, id, email_masked.clone(), quotas);
            let flow_id = Self::random_flow_id()?;
            let snap = ConnectFlowSnapshot {
                flow_id,
                slot: 1,
                id: id.to_string(),
                state: "completed".into(),
                auth_url: None,
                chrome_error: None,
                error: None,
                email_masked,
                created_at: now_epoch(),
            };
            return Ok(snap.to_value());
        }

        if slot > 1 {
            let exe_ready = isolated_agy_exe().is_ok();
            let provisioned = provisioned_slots();
            if !exe_ready || !provisioned.contains(&slot) {
                return Err(format!(
                    "ISOLATED_SETUP_REQUIRED: Initialize the isolated worker environment for Slot {slot} first."
                ));
            }
        }

        let flow_id = Self::random_flow_id()?;
        let snapshot = Arc::new(Mutex::new(ConnectFlowSnapshot {
            flow_id: flow_id.clone(),
            slot,
            id: id.to_string(),
            state: "starting".into(),
            auth_url: None,
            chrome_error: None,
            error: None,
            email_masked: None,
            created_at: now_epoch(),
        }));
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel::<FlowCommand>();
        let handle = Arc::new(ConnectFlowHandle {
            snapshot: Arc::clone(&snapshot),
            cancel_flag: Arc::clone(&cancel_flag),
            sender: Mutex::new(Some(tx)),
        });

        {
            let mut map = self
                .flows
                .lock()
                .map_err(|_| "Connect manager lock poisoned.".to_string())?;
            Self::prune_expired(&mut map);
            // Cancel any active flow targeting the same slot so two login sessions never race.
            for other in map.values() {
                if other
                    .snapshot
                    .lock()
                    .is_ok_and(|s| s.slot == slot && matches!(s.state.as_str(), "starting" | "awaiting_code" | "verifying"))
                {
                    other.cancel_flag.store(true, Ordering::Relaxed);
                    if let Ok(mut sender) = other.sender.lock() {
                        if let Some(ch) = sender.take() {
                            let _ = ch.send(FlowCommand::Cancel);
                        }
                    }
                }
            }
            map.insert(flow_id.clone(), Arc::clone(&handle));
        }

        let id_owned = id.to_string();
        std::thread::Builder::new()
            .name(format!("agy-connect-slot-{slot}"))
            .spawn(move || {
                run_connect_flow(
                    slot,
                    id_owned,
                    chrome_mode,
                    chrome_label,
                    snapshot,
                    cancel_flag,
                    rx,
                );
            })
            .map_err(|e| format!("Failed starting connect worker: {e}"))?;

        let val = handle
            .snapshot
            .lock()
            .map(|s| s.to_value())
            .map_err(|_| "Snapshot lock error.".to_string())?;
        Ok(val)
    }

    pub fn submit_code(&self, flow_id: &str, code: &str) -> Result<Value, String> {
        let code = code.trim();
        if code.is_empty() || code.len() > 2048 || code.chars().any(|c| c.is_control()) {
            return Err("Authorization code format is invalid.".into());
        }
        let handle = {
            let map = self
                .flows
                .lock()
                .map_err(|_| "Connect manager lock poisoned.".to_string())?;
            map.get(flow_id)
                .cloned()
                .ok_or_else(|| "Login session was not found or expired.".to_string())?
        };
        if let Ok(mut snap) = handle.snapshot.lock() {
            if snap.state != "awaiting_code" {
                return Err(format!("Login session is in state '{}', cannot submit code.", snap.state));
            }
            snap.state = "verifying".into();
        }
        let sent = handle
            .sender
            .lock()
            .ok()
            .and_then(|mut g| g.take())
            .is_some_and(|tx| tx.send(FlowCommand::SubmitCode(code.to_string())).is_ok());
        if !sent {
            return Err("Login session is no longer accepting a code.".into());
        }
        let val = handle
            .snapshot
            .lock()
            .map(|s| s.to_value())
            .map_err(|_| "Snapshot lock error.".to_string())?;
        Ok(val)
    }

    pub fn status(&self, flow_id: &str) -> Result<Value, String> {
        let handle = {
            let map = self
                .flows
                .lock()
                .map_err(|_| "Connect manager lock poisoned.".to_string())?;
            map.get(flow_id)
                .cloned()
                .ok_or_else(|| "Login session was not found or expired.".to_string())?
        };
        let val = handle
            .snapshot
            .lock()
            .map(|s| s.to_value())
            .map_err(|_| "Snapshot lock error.".to_string())?;
        Ok(val)
    }

    pub fn cancel(&self, flow_id: &str) -> Result<Value, String> {
        let handle = {
            let map = self
                .flows
                .lock()
                .map_err(|_| "Connect manager lock poisoned.".to_string())?;
            map.get(flow_id)
                .cloned()
                .ok_or_else(|| "Login session was not found or expired.".to_string())?
        };
        handle.cancel_flag.store(true, Ordering::Relaxed);
        if let Ok(mut g) = handle.sender.lock() {
            if let Some(tx) = g.take() {
                let _ = tx.send(FlowCommand::Cancel);
            }
        }
        if let Ok(mut snap) = handle.snapshot.lock() {
            if matches!(snap.state.as_str(), "starting" | "awaiting_code" | "verifying") {
                snap.state = "cancelled".into();
            }
            return Ok(snap.to_value());
        }
        Err("Snapshot lock error.".into())
    }
}

fn update_flow_err(snapshot: &Mutex<ConnectFlowSnapshot>, state: &str, msg: String) {
    if let Ok(mut s) = snapshot.lock() {
        s.state = state.to_string();
        s.error = Some(msg);
    }
}

fn run_connect_flow(
    slot: u16,
    id: String,
    chrome_mode: ChromeMode,
    chrome_label: String,
    snapshot: Arc<Mutex<ConnectFlowSnapshot>>,
    cancel_flag: Arc<AtomicBool>,
    rx: std::sync::mpsc::Receiver<FlowCommand>,
) {
    if slot == 1 {
        update_flow_err(
            &snapshot,
            "failed",
            "Slot 1 is read-only to protect your active Antigravity app account. Use Slots 2+ to sign in with other accounts."
                .into(),
        );
        return;
    }
    let mut child = match spawn_slot(slot, &["login", "--no-browser"], true) {
        Ok(c) => c,
        Err(why) => {
            update_flow_err(&snapshot, "failed", why.text);
            return;
        }
    };

    let url = child.wait_output_match(Duration::from_secs(25), &cancel_flag, extract_auth_url);
    if cancel_flag.load(Ordering::Relaxed) {
        child.kill();
        if let Ok(mut s) = snapshot.lock() {
            s.state = "cancelled".into();
        }
        return;
    }
    let Some(url) = url else {
        child.kill();
        update_flow_err(
            &snapshot,
            "failed",
            "Antigravity CLI did not output a sign-in URL.".into(),
        );
        return;
    };

    let chrome_err = chrome::open_url(&url, &chrome_mode).err();
    if let Ok(mut s) = snapshot.lock() {
        s.state = "awaiting_code".into();
        s.auth_url = Some(url);
        s.chrome_error = chrome_err;
    }

    let deadline = Instant::now() + Duration::from_secs_f64(FLOW_TIMEOUT_S);
    let code = loop {
        if cancel_flag.load(Ordering::Relaxed) {
            child.kill();
            if let Ok(mut s) = snapshot.lock() {
                s.state = "cancelled".into();
            }
            return;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            child.kill();
            update_flow_err(&snapshot, "failed", "Login timed out after 3 minutes.".into());
            return;
        }
        match rx.recv_timeout(left.min(Duration::from_millis(250))) {
            Ok(FlowCommand::SubmitCode(code)) => break code,
            Ok(FlowCommand::Cancel) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                child.kill();
                if let Ok(mut s) = snapshot.lock() {
                    s.state = "cancelled".into();
                }
                return;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(Some(exit_code)) = child.child.try_wait() {
                    if exit_code == 0 {
                        // Unlikely for --no-browser, but handle cleanly if CLI finished on its own.
                        break String::new();
                    }
                    update_flow_err(
                        &snapshot,
                        "failed",
                        "Antigravity login process exited before code submission.".into(),
                    );
                    return;
                }
            }
        }
    };

    if !code.is_empty() {
        if let Err(why) = child.write_line(&code) {
            child.kill();
            update_flow_err(&snapshot, "failed", why);
            return;
        }
    }
    match child.wait_exit(Duration::from_secs(30), &cancel_flag) {
        Ok(0) => {}
        Ok(code) => {
            update_flow_err(
                &snapshot,
                "failed",
                format!("Antigravity login failed (exit {code}). Check the authorization code and try again."),
            );
            return;
        }
        Err(why) => {
            update_flow_err(&snapshot, "failed", why);
            return;
        }
    }

    let candidate_cfg = AgySlotConfig {
        slot,
        id: id.clone(),
        backend: if slot == 1 { "primary" } else { "isolated" }.into(),
        chrome_profile: chrome_label,
        email_hash: None,
        email_masked: None,
        connected_at: now_epoch(),
    };
    let (quotas, live_email) = match poll_slot(&candidate_cfg, &cancel_flag) {
        Ok(res) => res,
        Err(why) => {
            update_flow_err(&snapshot, "failed", why.text);
            return;
        }
    };
    let (email_hash, email_masked) = match live_email {
        Some(email) => {
            let (h, m) = email_hash_and_mask(&email);
            (Some(h), Some(m))
        }
        None => (None, None),
    };
    let final_cfg = AgySlotConfig {
        email_hash,
        email_masked: email_masked.clone(),
        ..candidate_cfg
    };
    if let Err(why) = upsert_slot(final_cfg) {
        // If duplicate Google account on an isolated slot, log out that slot immediately so it stays clean.
        if slot > 1 {
            let _ = run_slot_command(slot, &["logout"], &AtomicBool::new(false), 15.0);
        }
        update_flow_err(&snapshot, "failed", why);
        return;
    }
    agy_slots_board().record_connect_snapshot(slot, &id, email_masked.clone(), quotas);
    if let Ok(mut s) = snapshot.lock() {
        s.state = "completed".into();
        s.email_masked = email_masked;
        s.error = None;
    }
}

pub fn connect_manager() -> &'static AgyConnectManager {
    static MANAGER: OnceLock<AgyConnectManager> = OnceLock::new();
    MANAGER.get_or_init(AgyConnectManager::new)
}

/// Disconnect a slot from `slots.json`, clear its live readings, and log out isolated worker CLI.
pub fn disconnect_slot(slot: u16, logout_primary: bool) -> Result<(), String> {
    if !(1..=MAX_SLOT_NUMBER).contains(&slot) {
        return Err(format!("Slot must be between 1 and {MAX_SLOT_NUMBER}."));
    }
    if slot == 1 && logout_primary {
        return Err(
            "Slot 1 is read-only and will not sign out your active Antigravity app account. Disconnect without logging out, or sign out directly in Antigravity."
                .into(),
        );
    }
    if lp_devices::rights::elevated() {
        return Err("Run DH 17.03 as a standard user, not Administrator.".into());
    }
    {
        let _guard = FILE_LOCK
            .lock()
            .map_err(|_| "Slot storage lock poisoned.".to_string())?;
        let base = base_dir().ok_or_else(|| "AGYSlots directory unavailable.".to_string())?;
        let path = base.join("slots.json");
        let mut slots = match read_bounded(&path)? {
            Some(text) => parse_slots_json(&text)?,
            None => Vec::new(),
        };
        slots.retain(|s| s.slot != slot);
        save_slots_locked(&base, &slots)?;
    }
    agy_slots_board().clear_slot(slot);
    crate::agents::board().wake();
    if slot > 1 {
        let stop = AtomicBool::new(false);
        let _ = run_slot_command(slot, &["logout"], &stop, 15.0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    #[test]
    fn parse_agy_status_email_extracts_valid_address() {
        assert_eq!(
            parse_agy_status_email("Signed in as ExampleUser@example.com (Google OAuth).\n"),
            Some("exampleuser@example.com".into())
        );
        assert_eq!(
            parse_agy_status_email("Signed in as user@company.co.uk."),
            Some("user@company.co.uk".into())
        );
        assert_eq!(parse_agy_status_email("Not signed in."), None);
        assert_eq!(parse_agy_status_email("Signed in as invalid-email"), None);
    }

    #[test]
    fn extract_auth_url_handles_ansi_and_punctuation() {
        let sample = "\x1b[32mOpen this URL in your browser:\x1b[0m\n  https://accounts.google.com/o/oauth2/v2/auth?client_id=abc&state=123.\nPaste code: ";
        assert_eq!(
            extract_auth_url(sample).as_deref(),
            Some("https://accounts.google.com/o/oauth2/v2/auth?client_id=abc&state=123")
        );
        assert_eq!(extract_auth_url("http://insecure.example.com/auth"), None);
    }

    #[test]
    fn slots_json_validation_rejects_duplicates_and_bad_backends() {
        let good = r#"{"version":1,"slots":[{"slot":1,"id":"Main","backend":"primary","chrome_profile":"Default","email_hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","email_masked":"ma***@gmail.com","connected_at":1000}]}"#;
        let parsed = parse_slots_json(good).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, "Main");

        // Duplicate email_hash across slots must fail
        let dup_email = r#"{"version":1,"slots":[{"slot":1,"id":"A","backend":"primary","email_hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},{"slot":2,"id":"B","backend":"isolated","email_hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}"#;
        assert!(parse_slots_json(dup_email).is_err());

        // Slot 2 cannot claim primary backend
        let bad_backend = r#"{"version":1,"slots":[{"slot":2,"id":"B","backend":"primary"}]}"#;
        assert!(parse_slots_json(bad_backend).is_err());

        // Invalid ID
        let bad_id = r#"{"version":1,"slots":[{"slot":1,"id":"bad name","backend":"primary"}]}"#;
        assert!(parse_slots_json(bad_id).is_err());
    }

    #[test]
    fn board_ttl_reset_and_error_clears_quota_without_leaking_email_in_sensor_rows() {
        let clock = Arc::new(AtomicU64::new(1000));
        let c = Arc::clone(&clock);
        let board = AgySlotsBoard::with_clock(Box::new(move || c.load(Ordering::Relaxed) as f64));
        let gen = board.begin_polling();
        let cfg = AgySlotConfig {
            slot: 2,
            id: "Google2".into(),
            backend: "isolated".into(),
            chrome_profile: "Profile 2".into(),
            email_hash: Some("b".repeat(64)),
            email_masked: Some("us***@example.com".into()),
            connected_at: 990.0,
        };
        let mut q = Quotas::new();
        q.insert("gemini.five_hour", (42.0, Some(1100.0)));
        assert!(board.record_if_current(gen, 2, "Google2", Some("us***@example.com".into()), Ok(q)));

        // Sensor rows (include_settings_meta = false) MUST NOT contain email_masked or chrome_profile
        let sensor_rows = board.rows(std::slice::from_ref(&cfg), true, false);
        assert_eq!(sensor_rows[1].get("gemini.five_hour"), Some(&Value::Float(42.0)));
        assert_eq!(sensor_rows[1].get("gemini.five_hour_reset"), Some(&Value::Float(100.0)));
        assert!(sensor_rows[1].get("email_masked").is_none());
        assert!(sensor_rows[1].get("chrome_profile").is_none());

        // Settings rows (include_settings_meta = true) include masked hint & chrome source
        let ui_rows = board.rows(std::slice::from_ref(&cfg), true, true);
        assert_eq!(
            ui_rows[1].get("email_masked"),
            Some(&Value::Str("us***@example.com".into()))
        );
        assert_eq!(ui_rows[1].get("source"), Some(&Value::Str("chrome".into())));

        // Passed reset_time drops quota and marks stale when no valid pools remain
        clock.store(1105, Ordering::Relaxed);
        let expired = board.rows(std::slice::from_ref(&cfg), true, false);
        assert_eq!(expired[1].get("status"), Some(&Value::Str("stale".into())));
        assert_eq!(expired[1].get("gemini.five_hour"), Some(&Value::None));

        // Error clears quota and sets status
        assert!(board.record_if_current(gen, 2, "Google2", None, Err("signed_out")));
        let signed_out = board.rows(std::slice::from_ref(&cfg), true, false);
        assert_eq!(
            signed_out[1].get("status"),
            Some(&Value::Str("signed_out".into()))
        );
        assert_eq!(signed_out[1].get("gemini.five_hour"), Some(&Value::None));

        // Stale generation is ignored
        board.end_polling(gen);
        assert!(!board.record_if_current(gen, 2, "Google2", None, Err("transport")));
    }

    #[test]
    fn test_regression_extract_auth_url_prefers_oauth_over_other_https() {
        let mixed = "Docs: https://example.com/help\nLogin: https://auth.openai.com/oauth/authorize?client_id=123\n";
        assert_eq!(
            extract_auth_url(mixed).as_deref(),
            Some("https://auth.openai.com/oauth/authorize?client_id=123")
        );
        let google_first = "Info: https://antigravity.google/docs\nAuth: https://accounts.google.com/o/oauth2/auth?x=1\n";
        assert_eq!(
            extract_auth_url(google_first).as_deref(),
            Some("https://accounts.google.com/o/oauth2/auth?x=1")
        );
    }

    #[test]
    fn strip_verbatim_removes_drive_prefix_only() {
        let p = strip_verbatim(PathBuf::from(r"\\?\C:\ProgramData\DH1703\agy.exe"));
        if cfg!(windows) {
            assert_eq!(p, PathBuf::from(r"C:\ProgramData\DH1703\agy.exe"));
        }
        assert_eq!(
            strip_verbatim(PathBuf::from(r"\\?\UNC\server\share\file")),
            PathBuf::from(r"\\?\UNC\server\share\file")
        );
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_roundtrip_and_tamper_rejected() {
        let secret = br#"{"workers":{"2":{"username":"dh_agy_slot2","password":"P@ssw0rd!Test123"}}}"#;
        let cipher = dpapi_protect(secret).unwrap();
        assert_ne!(cipher, secret);
        let plain = dpapi_unprotect(&cipher).unwrap();
        assert_eq!(plain, secret);

        let mut tampered = cipher.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x55;
        assert!(dpapi_unprotect(&tampered).is_err());
    }

    #[test]
    fn test_regression_slot1_blocks_login_and_logout_commands() {
        assert!(is_allowed_primary_command(&["--version"]));
        assert!(is_allowed_primary_command(&["login", "--status"]));
        assert!(is_allowed_primary_command(&["usage", "--json"]));
        assert!(!is_allowed_primary_command(&["login"]));
        assert!(!is_allowed_primary_command(&["login", "--no-browser"]));
        assert!(!is_allowed_primary_command(&["logout"]));
        assert!(!is_allowed_primary_command(&["login", "--status", "--extra"]));
        assert!(!is_allowed_primary_command(&[]));

        let login_err = match spawn_slot(1, &["login", "--no-browser"], true) {
            Ok(_) => panic!("slot 1 login must be blocked"),
            Err(err) => err,
        };
        assert_eq!(login_err.reason, "primary_readonly");

        let logout_err = match spawn_slot(1, &["logout"], false) {
            Ok(_) => panic!("slot 1 logout must be blocked"),
            Err(err) => err,
        };
        assert_eq!(logout_err.reason, "primary_readonly");

        assert!(AgyConnectManager::new()
            .start_connect(1, "Main", ChromeMode::Default, false)
            .is_err());
        assert!(disconnect_slot(1, true).is_err());
    }

    #[test]
    fn test_regression_agy_slots_support_beyond_five_and_incremental_workers() {
        let many = r#"{"version":1,"slots":[
            {"slot":1,"id":"Acc1","backend":"primary"},
            {"slot":2,"id":"Acc2","backend":"isolated"},
            {"slot":3,"id":"Acc3","backend":"isolated"},
            {"slot":4,"id":"Acc4","backend":"isolated"},
            {"slot":5,"id":"Acc5","backend":"isolated"},
            {"slot":6,"id":"Acc6","backend":"isolated"},
            {"slot":7,"id":"Acc7","backend":"isolated"},
            {"slot":8,"id":"Acc8","backend":"isolated"}
        ]}"#;
        let parsed = parse_slots_json(many).unwrap();
        assert_eq!(parsed.len(), 8);
        assert_eq!(parsed[7].slot, 8);
        assert_eq!(parsed[7].id, "Acc8");

        let board = AgySlotsBoard::with_clock(Box::new(|| 1000.0));
        let gen = board.begin_polling();
        let mut q = Quotas::new();
        q.insert("gemini.five_hour", (15.0, Some(1200.0)));
        assert!(board.record_if_current(gen, 8, "Acc8", Some("a8***@gmail.com".into()), Ok(q)));

        let sensor_rows = board.rows(&parsed, true, false);
        assert_eq!(sensor_rows.len(), 8);
        assert_eq!(sensor_rows[7].get("slot"), Some(&Value::int(8)));
        assert_eq!(sensor_rows[7].get("id"), Some(&Value::Str("Acc8".into())));
        assert_eq!(sensor_rows[7].get("gemini.five_hour"), Some(&Value::Float(15.0)));

        let ui_rows = board.rows_with_provisioned(&parsed, true, true, true, &[2, 6, 8]);
        assert_eq!(ui_rows.len(), 8);
        assert_eq!(ui_rows[7].get("provisioned"), Some(&Value::Bool(true)));
        assert_eq!(ui_rows[5].get("provisioned"), Some(&Value::Bool(true)));
        assert_eq!(ui_rows[4].get("provisioned"), Some(&Value::Bool(false)));

        #[cfg(windows)]
        {
            let single = r#"{"workers":{"2":{"username":"dh_agy_slot2","password":"P1!"}}}"#;
            let parsed_single = parse_workers_payload(single).unwrap();
            assert_eq!(parsed_single.len(), 1);
            assert_eq!(parsed_single[&2].username, "dh_agy_slot2");

            let dir = std::env::temp_dir().join(format!("dh-agy-merge-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let initial = r#"{"workers":{"2":{"username":"dh_agy_slot2","password":"P2!"},"3":{"username":"dh_agy_slot3","password":"P3!"}}}"#;
            let initial_map = parse_workers_payload(initial).unwrap();
            save_all_worker_creds_unlocked(&dir, &initial_map).unwrap();

            let staging = r#"{"workers":{"6":{"username":"dh_agy_slot6","password":"P6!"}}}"#;
            std::fs::write(dir.join("workers.staging.json"), staging).unwrap();
            absorb_staging_if_present(&dir);
            assert!(!dir.join("workers.staging.json").exists());

            let merged = load_all_worker_creds_unlocked(&dir).unwrap();
            assert_eq!(merged.len(), 3);
            assert_eq!(merged[&2].username, "dh_agy_slot2");
            assert_eq!(merged[&3].username, "dh_agy_slot3");
            assert_eq!(merged[&6].username, "dh_agy_slot6");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[cfg(windows)]
    #[test]
    fn test_regression_isolated_startup_flags_hide_window() {
        use windows_sys::Win32::System::Threading::{STARTF_USESHOWWINDOW, STARTF_USESTDHANDLES};
        let (flags, show) = windows_proc::isolated_startup_flags();
        assert_ne!(flags & STARTF_USESTDHANDLES, 0);
        assert_ne!(flags & STARTF_USESHOWWINDOW, 0);
        assert_eq!(show, 0);
    }
}
