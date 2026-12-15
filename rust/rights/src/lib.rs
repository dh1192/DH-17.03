//! lp-rights: running with administrator rights (Windows) or as root, and what Libre Panel then
//! holds back (rights.py).
//!
//! Started with the highest rights, Libre Panel would hand them to whatever it starts, loads
//! or writes where programs without those rights can change it, or names in the environment:
//! a program of the same user without the rights may write the user's profile (config.toml,
//! the plugin folders), the user's registry hive (and so the variables an elevated start is
//! given) and every folder the user may write. So, while it has them:
//! - it starts a program (the engine, ffmpeg, PresentMon) and writes the panel's picture file
//!   only in a folder that only administrators may change, and what it starts is the path that
//!   was judged, its links followed ([`checked`]):
//!   - Windows: in Program Files or Windows (as the registry of the machine names them) where
//!     neither it nor a folder above it lets anyone but an administrator change it, as its
//!     owner and DACL say (acl.rs); and the folder of the program itself with its `tools`,
//!     whoever may write there: they may replace Libre Panel anyway;
//!   - elsewhere, as root: a file or folder that, with every folder above it, belongs to root
//!     and that nobody else may write to (a folder anyone may write to with the sticky bit, as
//!     /tmp, keeps what is root's in it root's);
//! - it believes what only the tests and developers set in the environment (a plugin host, a
//!   library, a release to install, a folder to write to) only where no program without those
//!   rights may have written it ([`environment_believed`], [`believed_var_os`]);
//! - on Windows it loads a library only by its full path, from its own folder, Windows' system
//!   folder or a safe folder on PATH, and never looks for one on PATH or in the current folder
//!   (library.rs); and each of its programs follows no junction that a program without the
//!   rights made (in the user's settings folder, which it writes into: [`at_start`]);
//! - elsewhere, as root that sudo, doas or pkexec started, the user's own folder that the
//!   caller's environment names is not where it keeps its settings, root's own is
//!   ([`home_believed`]), and the log and config.toml are not written through a link
//!   ([`not_followed`]).
//!
//! Without those rights nothing is held back. A crate of its own so that every crate that
//! reads the environment or loads a library (lp-text and lp-decode too, below lp-devices,
//! which gives it on as `lp_devices::rights`) asks the one rule.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub mod acl;
pub mod library;

/// Whether this program runs with administrator rights (Windows) or as root (elsewhere).
/// LP_TEST_RIGHTS is the tests' own: "admin" with the highest rights whoever runs them, and
/// "user" as an ordinary user (a CI runner on Windows is an administrator, a container is
/// root) where [`lowered`] lets it count.
pub fn elevated() -> bool {
    let said = std::env::var("LP_TEST_RIGHTS").ok();
    lowered(said.as_deref(), environment_believed).unwrap_or_else(really_elevated)
}

/// What LP_TEST_RIGHTS makes of the rights: Some(true) for "admin" (that only holds back
/// more), Some(false) for "user" where the environment is `believed`; None: as the system
/// says.
///
/// "user" turns off everything this file holds back, so it must be of no use to a program
/// without the rights: it counts only where such a program cannot have set it ([`believes`]).
fn lowered(said: Option<&str>, believed: impl FnOnce() -> bool) -> Option<bool> {
    match said {
        Some("admin") => Some(true),
        Some("user") if believed() => Some(false),
        _ => None,
    }
}

/// Whether what this program's environment says is believed: [`believes`] with this
/// program's facts.
pub fn environment_believed() -> bool {
    believes(
        really_elevated(),
        cfg!(windows),
        installed_for_all,
        started_through,
    )
}

/// May what the environment says have been written by a program without the rights this
/// program has? Where it may not, it is believed (true):
/// - without the highest rights (`really`: as the system says, not the tests' switch) no such
///   program exists;
/// - with them on Windows (`windows`), only where the program does not lie in the machine's
///   folders (`installed`, [`installed_for_all`]): a start with the highest rights takes the
///   user's environment (HKCU\Environment, which every program of theirs may write), and where
///   the program lies in a folder its user may write (a build's folder, as the tests run it, a
///   download unpacked into the profile) whoever sets a variable can replace the program
///   anyway;
/// - with them elsewhere (root), unless sudo, doas or pkexec started the program (`through`):
///   they may have kept their caller's variables (`sudo -E`). A root in a container or a
///   service has an environment of its own.
pub fn believes(
    really: bool,
    windows: bool,
    installed: impl FnOnce() -> bool,
    through: impl FnOnce() -> bool,
) -> bool {
    match (really, windows) {
        (false, _) => true,
        (true, true) => !installed(),
        (true, false) => !through(),
    }
}

/// Whether sudo, doas or pkexec started this program: each sets a variable of its own for the
/// program it starts (sudo SUDO_UID, doas DOAS_USER, pkexec PKEXEC_UID), which its caller
/// cannot take away.
fn started_through() -> bool {
    ["SUDO_UID", "DOAS_USER", "PKEXEC_UID"]
        .iter()
        .any(|name| std::env::var_os(name).is_some())
}

/// What only the tests and developers set: a program or its arguments, a library, a file read
/// as if it were the real thing or one written to, a place something is fetched from. The
/// variable `name` where the environment is believed ([`environment_believed`]), else none;
/// an empty one is none.
pub fn believed_var_os(name: &str) -> Option<OsString> {
    let value = std::env::var_os(name).filter(|value| !value.is_empty())?;
    environment_believed().then_some(value)
}

/// [`believed_var_os`] as text (none where it is not text).
pub fn believed_var(name: &str) -> Option<String> {
    believed_var_os(name)?.into_string().ok()
}

/// Whether the program lies in one of the machine's folders that only administrators may
/// change (Windows: Program Files and Windows; a program whose place is not known counts as
/// installed). Elsewhere never (there [`believes`] asks how root was started).
fn installed_for_all() -> bool {
    #[cfg(windows)]
    {
        let folder = std::env::current_exe()
            .ok()
            .and_then(|program| std::fs::canonicalize(program).ok())
            .and_then(|program| program.parent().map(Path::to_path_buf));
        folder.is_none_or(|folder| inside(&folder, &machine_folders()))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// What the system says of this program's rights.
pub(crate) fn really_elevated() -> bool {
    #[cfg(windows)]
    {
        // SAFETY: a call without arguments.
        unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
    }
    #[cfg(unix)]
    {
        // SAFETY: a call without arguments.
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(any(windows, unix)))]
    {
        false
    }
}

/// Windows' system folder (`C:\Windows\System32`) as the system names it, not as the
/// environment (SystemRoot, the user's) would; none elsewhere.
pub fn system_folder() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
        let mut buffer = [0u16; 512];
        // SAFETY: a buffer of the size given.
        let length =
            unsafe { GetSystemWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) };
        let length = length as usize;
        (length > 0 && length < buffer.len())
            .then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..length])).join("System32"))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// A text value of the machine's registry; none where it is not there.
#[cfg(windows)]
fn machine_text(key: &str, name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain(std::iter::once(0)).collect() };
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: the value is written into a buffer of the size given.
    let code = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if code != 0 {
        return None;
    }
    let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buffer[..end])).filter(|text| !text.is_empty())
}

/// protected_folders: Windows: the folders a file must lie in to be used with the highest
/// rights: the machine's (where only administrators may change it too: [`judged`]) and the
/// program's own.
pub fn protected_folders() -> Vec<PathBuf> {
    let mut folders = machine_folders();
    folders.extend(own_folders());
    folders
}

/// The folder of the program itself and its `tools`: what lies there may be used with the
/// highest rights, whoever may change it. Whoever may write there may replace Libre Panel's
/// own program, which is started with the rights anyway (autostart warns where that is a
/// folder of the user's).
fn own_folders() -> Vec<PathBuf> {
    program_folder().map_or_else(Vec::new, |own| vec![own.join("tools"), own])
}

/// Windows: the machine's own folders that only administrators may change (Program Files and
/// Windows); none elsewhere.
fn machine_folders() -> Vec<PathBuf> {
    #[allow(unused_mut)]
    let mut folders: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        // (read from the registry of the machine: the environment of the process is the
        // user's, who may change it)
        const CURRENT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion";
        const NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        for (key, name) in [
            (CURRENT, "ProgramFilesDir"),
            (CURRENT, "ProgramFilesDir (x86)"),
            (CURRENT, "ProgramW6432Dir"),
            (NT, "SystemRoot"),
        ] {
            folders.extend(machine_text(key, name).map(PathBuf::from));
        }
    }
    folders
}

/// The folder Libre Panel's program is in, its links followed, written as a person writes it
/// (`plain`).
pub fn program_folder() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let program = std::fs::canonicalize(&program).map_or(program, plain);
    program.parent().map(Path::to_path_buf)
}

/// A resolved path as a person (and Python) writes it: Windows' long form `\\?\C:\x` as
/// `C:\x` (a network share's `\\?\UNC\...` stays as it is); others as they are.
pub fn plain(path: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return path;
    }
    match path.to_string_lossy().strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => path,
    }
}

/// Elsewhere: whether `path` and every folder above it belong to root (`owners`) and nobody
/// else may write to them (but where the sticky bit keeps what is root's root's).
#[cfg(unix)]
pub fn root_only(path: &Path, owners: &[u32]) -> bool {
    use std::os::unix::fs::MetadataExt;
    for part in path.ancestors() {
        if part.as_os_str().is_empty() {
            continue;
        }
        let Ok(info) = std::fs::metadata(part) else {
            return false;
        };
        if !owners.contains(&info.uid()) {
            return false;
        }
        if info.mode() & 0o022 != 0 && !(part != path && info.mode() & 0o1000 != 0) {
            return false;
        }
    }
    true
}

/// Whether `path` is inside one of `folders`.
pub fn inside(path: &Path, folders: &[PathBuf]) -> bool {
    folders
        .iter()
        .any(|folder| std::fs::canonicalize(folder).is_ok_and(|folder| path.starts_with(folder)))
}

/// _safe: safe_place with the highest rights: on Windows inside `folders` (the protected
/// ones), and, outside the program's own folder, where only administrators may change it and
/// every folder above it (acl.rs); elsewhere belonging to root all the way up.
pub fn safe(path: &Path, folders: &[PathBuf]) -> bool {
    judged(path, folders).is_some()
}

/// [`safe`], and the path that was judged: `path` resolved, its links followed, written as a
/// person writes it ([`plain`]); none where it is not safe. What is then started or read is
/// this path, so that a link switched after the check leads nowhere new.
pub fn judged(path: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
    let resolved = std::fs::canonicalize(path).ok()?;
    #[cfg(unix)]
    let safe = {
        let _ = folders;
        root_only(&resolved, &[0])
    };
    #[cfg(windows)]
    let safe = inside(&resolved, folders)
        && (inside(&resolved, &own_folders())
            || acl::administrators_only(&plain(resolved.clone())));
    #[cfg(not(any(unix, windows)))]
    let safe = inside(&resolved, folders);
    safe.then(|| plain(resolved))
}

/// safe_place: whether a program or a folder at `path` may be used with the rights Libre
/// Panel has: always without the highest rights; with them only where nobody without them
/// can change it.
pub fn safe_place(path: &Path) -> bool {
    !elevated() || safe(path, &protected_folders())
}

/// The path to start or read for `path` where it may be used ([`safe_place`]): without the
/// highest rights as it is written (people see it so in the log and in Settings); with them
/// the path that was judged ([`judged`]). None where it may not be used.
pub fn checked(path: &Path) -> Option<PathBuf> {
    if !elevated() {
        return Some(path.to_path_buf());
    }
    judged(path, &protected_folders())
}

#[cfg(unix)]
fn runs(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn runs(path: &Path) -> bool {
    path.is_file()
}

/// The program `name` in `folder`, with the endings Windows runs.
fn in_folder(folder: &Path, name: &str) -> Option<PathBuf> {
    let plain = folder.join(name);
    if runs(&plain) && (cfg!(not(windows)) || Path::new(name).extension().is_some()) {
        return Some(plain);
    }
    if cfg!(windows) {
        for ending in ["exe", "cmd", "bat", "com"] {
            let named = folder.join(format!("{name}.{ending}"));
            if runs(&named) {
                return Some(named);
            }
        }
    }
    None
}

/// which: `shutil.which`, but with the highest rights only a program from a safe place: the
/// first one on PATH that is, as it was judged ([`judged`]). What was passed over is put into
/// `passed`.
pub fn which(name: &str, passed: &mut Vec<PathBuf>) -> Option<PathBuf> {
    let high = elevated();
    let folders = if high {
        protected_folders()
    } else {
        Vec::new()
    };
    for folder in std::env::split_paths(&std::env::var_os("PATH")?) {
        if folder.as_os_str().is_empty() {
            continue;
        }
        let Some(found) = in_folder(&folder, name) else {
            continue;
        };
        if !high {
            return Some(found);
        }
        // (the path judged is the one started)
        match judged(&found, &folders) {
            Some(judged) => return Some(judged),
            None => passed.push(found),
        }
    }
    None
}

/// What became of Windows' redirection trust at this program's start ([`at_start`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Links {
    /// not asked for: without the highest rights, or not on Windows
    Unasked,
    /// on: this process follows no junction that a program without the rights made
    Refused,
    /// this Windows has none (SetProcessMitigationPolicy failed with this code): the start
    /// went on, junctions followed as before
    Followed(u32),
}

static LINKS: std::sync::OnceLock<Links> = std::sync::OnceLock::new();

/// At the start of each program of the suite that can run with the highest rights (the app,
/// its window and its tray icon, lp-panel; the engine does the same itself): no library looked
/// for by its bare name on PATH or in the current folder ([`library::search_safely`]), and, with
/// the rights on Windows, Windows' redirection trust enforced (RedirectionGuard): a junction
/// that a program without the rights made is not followed by this process, so that one laid in
/// the user's settings folder, which every program of the user's may write and Libre Panel
/// writes into (config.toml, themes, the log, the AI agents' settings), leads no write of
/// Libre Panel's elsewhere. Junctions an administrator made (Windows' own) and those made
/// before a Windows that has it are followed as before; symbolic links (which ask for a right
/// an ordinary user has only in Developer Mode) and hard links are not its question. Microsoft
/// names it for Windows 11 (the spooler's setting from 22H2); where Windows has it not, the
/// call fails, the start goes on, and the app's log says so once ([`links_note`]).
pub fn at_start() -> Links {
    library::search_safely();
    *LINKS.get_or_init(|| guarded(cfg!(windows) && elevated(), trust_links))
}

/// What to do of redirection trust at the start: asked for (`trust`, the code of a failure)
/// only with the highest rights on Windows (`high`), and what came of it; a failure is said,
/// it stops nothing.
fn guarded(high: bool, trust: impl FnOnce() -> Result<(), u32>) -> Links {
    if !high {
        return Links::Unasked;
    }
    match trust() {
        Ok(()) => Links::Refused,
        Err(code) => Links::Followed(code),
    }
}

/// SetProcessMitigationPolicy(ProcessRedirectionTrustPolicy, EnforceRedirectionTrust).
#[cfg(windows)]
fn trust_links() -> Result<(), u32> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Threading::{
        ProcessRedirectionTrustPolicy, SetProcessMitigationPolicy,
    };
    // PROCESS_MITIGATION_REDIRECTION_TRUST_POLICY's flags: EnforceRedirectionTrust, the first
    let enforce: u32 = 1;
    // SAFETY: the policy's structure (one DWORD of flags) and its size
    let done = unsafe {
        SetProcessMitigationPolicy(
            ProcessRedirectionTrustPolicy,
            std::ptr::from_ref(&enforce).cast(),
            size_of::<u32>(),
        )
    };
    match done {
        0 => Err(unsafe { GetLastError() }), // SAFETY: a call without arguments
        _ => Ok(()),
    }
}

#[cfg(not(windows))]
fn trust_links() -> Result<(), u32> {
    Ok(()) // (never asked: Windows' own)
}

/// What the log says once where redirection trust was asked for and Windows has none; none
/// else.
pub fn links_note() -> Option<String> {
    note_of(*LINKS.get()?)
}

fn note_of(links: Links) -> Option<String> {
    match links {
        Links::Followed(code) => Some(format!(
            "this Windows does not hold back junctions that programs without administrator \
             rights made (redirection trust: error {code}); Libre Panel runs with the highest \
             rights and follows them where it writes"
        )),
        Links::Unasked | Links::Refused => None,
    }
}

/// Whether the variables that name the user's own folders, where Libre Panel keeps its
/// settings and writes (LIBRE_PANEL_HOME, XDG_CONFIG_HOME, HOME), are taken as they are: on
/// Windows always (with the rights it is the same user's own folder, whose links it does not
/// follow: [`at_start`]); elsewhere where the environment is believed. As root that sudo,
/// doas or pkexec started, they may name the caller's folder (`sudo -E`), where every program of
/// the caller's may lay a link that leads a write of root's anywhere: root's own folder is
/// used instead ([`own_home`]), as plain `sudo` gives it.
pub fn home_believed() -> bool {
    cfg!(windows) || environment_believed()
}

/// Elsewhere than on Windows: the home folder of the user this program runs as, as the
/// system's users are listed (getpwuid), not as the environment says; none on Windows.
pub fn own_home() -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        // SAFETY: a struct of pointers and numbers, all of which may be zero
        let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
        let mut buffer = vec![0 as libc::c_char; 16 << 10];
        let mut found: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: the entry and a buffer of the size given, which its texts point into
        let code = unsafe {
            libc::getpwuid_r(
                libc::geteuid(),
                &mut entry,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut found,
            )
        };
        if code != 0 || found.is_null() || entry.pw_dir.is_null() {
            return None;
        }
        // SAFETY: a text in `buffer`, ending in a nul
        let folder = unsafe { std::ffi::CStr::from_ptr(entry.pw_dir) };
        let folder = PathBuf::from(std::ffi::OsStr::from_bytes(folder.to_bytes()));
        Some(folder).filter(|folder| !folder.as_os_str().is_empty())
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// `open` for a file Libre Panel writes by a name of its own into a folder that may be the
/// user's (the log, config.toml's new text): with the highest rights elsewhere than on Windows
/// a link at the last part of the path is not followed (O_NOFOLLOW), and the open fails rather
/// than write with root's rights wherever the link leads. (A folder of the path that is a link
/// is not this question: [`home_believed`]. On Windows a junction is: [`at_start`].)
pub fn not_followed(open: &mut std::fs::OpenOptions) -> &mut std::fs::OpenOptions {
    #[cfg(unix)]
    if elevated() {
        use std::os::unix::fs::OpenOptionsExt;
        open.custom_flags(libc::O_NOFOLLOW);
    }
    open
}

#[cfg(test)]
mod switch_tests {
    use super::*;

    #[test]
    fn the_tests_switch_lowers_the_rights_only_where_the_environment_is_believed() {
        // "admin" holds back more: always; "user" holds back nothing: only where no program
        // without the rights can have set it
        for believed in [true, false] {
            assert_eq!(lowered(Some("admin"), || believed), Some(true));
            assert_eq!(lowered(None, || believed), None);
            assert_eq!(lowered(Some(""), || believed), None);
            assert_eq!(lowered(Some("User"), || believed), None);
        }
        assert_eq!(lowered(Some("user"), || true), Some(false));
        assert_eq!(lowered(Some("user"), || false), None);
    }

    #[test]
    fn the_environment_is_believed_where_no_program_without_the_rights_can_have_written_it() {
        let never = || -> bool { panic!("not a question here") };
        // without the highest rights: on every system, whatever else is so
        for windows in [true, false] {
            assert!(believes(false, windows, never, never));
        }
        // with them on Windows: in a build's folder or a download in the profile, not in the
        // machine's folders (how it was started is no question there)
        assert!(believes(true, true, || false, never));
        assert!(!believes(true, true, || true, never));
        // with them elsewhere: as root's own, not through sudo, doas or pkexec (where it lies
        // is no question there)
        assert!(believes(true, false, never, || false));
        assert!(!believes(true, false, never, || true));
    }

    #[test]
    fn what_only_the_tests_set_is_read_where_the_environment_is_believed() {
        // (the tests run from a build's folder: believed, as root in a container too, unless
        // sudo started them)
        let believed = environment_believed();
        assert_eq!(
            believed,
            !really_elevated() || !started_through() || cfg!(windows)
        );
        let path = std::env::var_os("PATH").filter(|path| !path.is_empty());
        assert_eq!(believed_var_os("PATH"), path.filter(|_| believed));
        assert_eq!(believed_var_os("LP_NO_SUCH_VARIABLE_OF_THE_TESTS"), None);
    }

    #[test]
    fn redirection_trust_is_asked_for_only_with_the_rights_and_its_failure_stops_nothing() {
        let never = || -> Result<(), u32> { panic!("not asked without the rights") };
        assert_eq!(guarded(false, never), Links::Unasked);
        assert_eq!(guarded(true, || Ok(())), Links::Refused);
        // (where Windows has none: said once, and the start goes on)
        assert_eq!(guarded(true, || Err(87)), Links::Followed(87));
        assert!(note_of(Links::Followed(87)).is_some_and(|note| note.contains("error 87")));
        assert_eq!(note_of(Links::Refused), None);
        assert_eq!(note_of(Links::Unasked), None);
        // (this program's own: on Windows as its rights are, elsewhere never asked)
        let links = at_start();
        assert_eq!(at_start(), links); // (once a program)
        if !cfg!(windows) || !elevated() {
            assert_eq!(links, Links::Unasked);
            assert_eq!(links_note(), None);
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_turns_redirection_trust_on_where_it_has_it() {
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, GetProcessMitigationPolicy, ProcessRedirectionTrustPolicy,
        };
        // (the call itself, as at the start with the rights; a runner is an administrator)
        let done = trust_links();
        let mut flags: u32 = 0;
        // SAFETY: the policy's structure (one DWORD of flags) and its size
        let read = unsafe {
            GetProcessMitigationPolicy(
                GetCurrentProcess(),
                ProcessRedirectionTrustPolicy,
                std::ptr::from_mut(&mut flags).cast(),
                size_of::<u32>(),
            )
        };
        match done {
            Ok(()) => assert!(read != 0 && flags & 1 == 1, "{read} {flags:#x}"),
            Err(code) => assert!(note_of(Links::Followed(code)).is_some(), "{code}"),
        }
    }

    #[test]
    fn the_folders_the_settings_are_kept_in_are_the_environments_where_it_is_believed() {
        assert_eq!(home_believed(), cfg!(windows) || environment_believed());
        // (root's own folder, as the system lists its users)
        if cfg!(unix) {
            assert!(own_home().is_some_and(|home| home.is_absolute()));
        } else {
            assert_eq!(own_home(), None);
        }
    }

    #[test]
    fn a_build_is_not_installed_and_program_files_is() {
        // (the tests' own program lies in the build's folder)
        assert!(!installed_for_all());
        if cfg!(windows) {
            let machine = machine_folders();
            let first = std::fs::canonicalize(&machine[0]).expect("Program Files");
            assert!(inside(&first.join("Libre Panel"), &machine));
            assert!(!inside(&std::env::temp_dir(), &machine));
        } else {
            assert!(machine_folders().is_empty());
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_resolved_path_is_written_as_a_person_writes_it() {
        let plain_here = |text: &str| plain(PathBuf::from(text)).display().to_string();
        if cfg!(windows) {
            assert_eq!(plain_here(r"\\?\C:\Program Files\x"), r"C:\Program Files\x");
            assert_eq!(plain_here(r"\\?\UNC\server\share"), r"\\?\UNC\server\share");
        }
        assert_eq!(
            plain_here("/opt/libre-panel/tools"),
            "/opt/libre-panel/tools"
        );
        let folder = program_folder().expect("the test's own folder");
        assert!(
            !folder.display().to_string().starts_with(r"\\?\"),
            "{}",
            folder.display()
        );
    }

    #[test]
    fn the_path_judged_is_the_path_started() {
        // a link in a folder of this user's to a program of root's: what is judged and
        // started is root's program, wherever the link leads later
        let own = std::env::temp_dir().join(format!("lp-judged-{}", std::process::id()));
        std::fs::create_dir_all(&own).unwrap();
        let target = std::fs::canonicalize("/usr/bin/env").ok();
        if let Some(target) = target.filter(|target| root_only(target, &[0])) {
            let link = own.join("env");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            assert_eq!(judged(&link, &[]), Some(target.clone()));
            assert!(safe(&link, &[]));
        }
        let file = own.join("program");
        std::fs::write(&file, b"").unwrap();
        // SAFETY: a call without arguments.
        if unsafe { libc::geteuid() } != 0 {
            assert_eq!(judged(&file, &[]), None); // (this user's own: not root's)
        }
        assert_eq!(judged(&own.join("missing"), &[]), None);
        std::fs::remove_dir_all(&own).unwrap();
    }

    #[test]
    fn what_root_alone_may_change_is_safe() {
        // (as rights.py's _root_only judges: by the owner and the bits of every folder up)
        assert!(root_only(Path::new("/"), &[0]) || !Path::new("/").exists());
        let own = std::env::temp_dir().join(format!("lp-rights-{}", std::process::id()));
        std::fs::create_dir_all(&own).unwrap();
        let file = own.join("program");
        std::fs::write(&file, b"").unwrap();
        // SAFETY: a call without arguments.
        let me = unsafe { libc::geteuid() };
        if me != 0 {
            assert!(!root_only(&file, &[0])); // (this user's own: not root's)
        }
        assert!(!root_only(&own.join("missing"), &[0, me]));
        std::fs::remove_dir_all(&own).unwrap();
        assert!(
            inside(Path::new("/usr/bin/env"), &[PathBuf::from("/usr")])
                || !Path::new("/usr").exists()
        );
        assert!(!inside(Path::new("/usr/bin/env"), &[PathBuf::from("/var")]));
    }

    #[test]
    fn with_the_highest_rights_a_link_at_the_end_of_a_path_written_is_not_followed() {
        let own = std::env::temp_dir().join(format!("lp-not-followed-{}", std::process::id()));
        std::fs::create_dir_all(&own).unwrap();
        let (target, link) = (own.join("elsewhere"), own.join("libre-panel.log"));
        std::fs::write(&target, b"kept").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let mut open = std::fs::OpenOptions::new();
        let opened = not_followed(open.create(true).append(true)).open(&link);
        // (with them it fails, and what the link leads to is as it was; without them the
        // user's own link is followed, as always)
        assert_eq!(opened.is_err(), elevated(), "{opened:?}");
        drop(opened);
        if elevated() {
            assert_eq!(std::fs::read(&target).unwrap(), b"kept");
        }
        let plain = own.join("plain.log");
        let mut open = std::fs::OpenOptions::new();
        assert!(not_followed(open.create(true).append(true))
            .open(&plain)
            .is_ok());
        std::fs::remove_dir_all(&own).unwrap();
    }
}
