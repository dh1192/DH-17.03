//! The libraries of C that draw as Pillow draws (FreeType, HarfBuzz, FriBiDi, libjpeg,
//! libwebp), loaded where the app runs: the file a variable of the tests names, where the
//! environment is believed; else the one the program carries; else the system's by its names,
//! each system's own (Windows' names never on Linux, Linux's never on Windows).
//!
//! With the highest rights on Windows a library is loaded only by its full path: from the
//! program's folder, Windows' system folder or the first folder on PATH that holds it where
//! that folder is safe (as [`crate::which`] finds a program), and what it needs in turn only
//! from its own folder and the system's. [`search_safely`] says at a program's start that no
//! library is looked for on PATH or in the current folder by its bare name. Without those
//! rights the system looks for them as it always has (a FriBiDi or a HarfBuzz someone put on
//! PATH is found: docs/THEMES.md tells people so).

use std::path::{Path, PathBuf};

use libloading::Library;

/// A library: the variable that names its file and its names on each system.
pub struct Names {
    /// the variable that names its file (the tests', a developer's: [`crate::believed_var_os`])
    pub variable: &'static str,
    /// how its file's name begins in the folder `lib` that a download carries beside the
    /// program (Pillow's own, `libjpeg-9c8d.so.62`), or `lib/libre-panel` beside an install's
    /// `bin` (pip and pipx put it there); none where none is carried
    pub own: Option<&'static str>,
    pub windows: &'static [&'static str],
    pub mac: &'static [&'static str],
    /// Linux and the others (the website's panel asks for FreeType and libjpeg by these)
    pub others: &'static [&'static str],
}

/// The systems whose libraries are named apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Mac,
    Other,
}

impl System {
    /// The system this program runs on.
    pub fn this() -> System {
        if cfg!(windows) {
            System::Windows
        } else if cfg!(target_os = "macos") {
            System::Mac
        } else {
            System::Other
        }
    }
}

impl Names {
    /// The names `system` is asked for.
    pub fn on(&self, system: System) -> &'static [&'static str] {
        match system {
            System::Windows => self.windows,
            System::Mac => self.mac,
            System::Other => self.others,
        }
    }
}

/// The library `names` describes, found as the module says.
///
/// # Safety
/// Loading the library runs its initialisers: the caller names only libraries whose
/// initialisers run no code beyond their own.
pub unsafe fn load(names: &Names) -> Result<Library, String> {
    let strict = cfg!(windows) && crate::really_elevated();
    if let Some(named) = crate::believed_var_os(names.variable) {
        // SAFETY: as the caller promises
        return unsafe { open(Path::new(&named), strict) };
    }
    let mut last = String::from("no name");
    if let Some(start) = names.own.filter(|_| !cfg!(windows)) {
        let folders = crate::program_folder().map_or_else(Vec::new, |beside| own_folders(&beside));
        if let Some(file) = own_file(&folders, start) {
            // SAFETY: as the caller promises
            match unsafe { open(&file, strict) } {
                Ok(library) => return Ok(library),
                Err(why) => last = why,
            }
        }
    }
    for name in names.on(System::this()) {
        let path = match strict {
            true => match strict_place(name) {
                Some(path) => path,
                None => {
                    last =
                        format!("{name}: not in the program's folder, the system's or a safe one");
                    continue;
                }
            },
            false => PathBuf::from(name),
        };
        // SAFETY: as the caller promises
        match unsafe { open(&path, strict) } {
            Ok(library) => return Ok(library),
            Err(why) => last = why,
        }
    }
    Err(last)
}

/// The library at `path` (or of the name, for the system to look for); `strict`: by its full
/// path, what it needs from its own folder and the system's only (Windows).
///
/// # Safety
/// As [`load`].
unsafe fn open(path: &Path, strict: bool) -> Result<Library, String> {
    #[cfg(windows)]
    if strict {
        use libloading::os::windows::{
            Library as Loaded, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        };
        let path = std::path::absolute(path).map_err(|why| why.to_string())?;
        let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
        // SAFETY: as the caller promises
        return unsafe { Loaded::load_with_flags(&path, flags) }
            .map(Library::from)
            .map_err(|why| why.to_string());
    }
    let _ = strict;
    // SAFETY: as the caller promises
    unsafe { Library::new(path) }.map_err(|why| why.to_string())
}

/// Where a download or an install keeps the libraries it carries, seen from the program's
/// folder `beside`: `lib` beside it (the AppImage's and the Linux archive's folder), then
/// `lib/libre-panel` beside its `bin` (an install's). Nothing goes into LD_LIBRARY_PATH, so
/// that the window and the tray icon use the system's GTK with the system's libraries.
fn own_folders(beside: &Path) -> Vec<PathBuf> {
    let mut folders = vec![beside.join("lib")];
    if let Some(above) = beside.parent() {
        folders.push(above.join("lib").join("libre-panel"));
    }
    folders
}

/// The first file in `folders` whose name begins with `start` (in the order of the names).
fn own_file(folders: &[PathBuf], start: &str) -> Option<PathBuf> {
    folders.iter().find_map(|folder| {
        let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
            .ok()?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .collect();
        files.sort();
        files.into_iter().find(|file| {
            file.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(start))
        })
    })
}

/// With the highest rights on Windows: the file `name` as [`place`] finds it here.
fn strict_place(name: &str) -> Option<PathBuf> {
    let path: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    let folders = crate::protected_folders();
    place(
        name,
        crate::program_folder().as_deref(),
        crate::system_folder().as_deref(),
        &path,
        Path::is_file,
        |file| crate::judged(file, &folders),
    )
}

/// The file `name` in the program's folder `program`, else in the system's `system`, else
/// in the first folder of `path` that holds it (`there`) where it is safe, as it was judged
/// (`judged`): one where it is not is passed over for the next.
fn place(
    name: &str,
    program: Option<&Path>,
    system: Option<&Path>,
    path: &[PathBuf],
    there: impl Fn(&Path) -> bool,
    judged: impl Fn(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let mut own = program
        .into_iter()
        .chain(system)
        .map(|folder| folder.join(name));
    if let Some(found) = own.find(|file| there(file)) {
        return Some(found);
    }
    path.iter()
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(|folder| folder.join(name))
        .filter(|file| there(file))
        .find_map(|file| judged(&file))
}

/// At a program's start: with the highest rights on Windows, a library asked for by its bare
/// name is looked for only in the program's folder and Windows' system folder, never on PATH
/// or in the current folder (SetDefaultDllDirectories). Without them, and elsewhere, the
/// system looks as it always has.
pub fn search_safely() {
    #[cfg(windows)]
    if crate::really_elevated() {
        use windows_sys::Win32::System::LibraryLoader::{
            SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
        };
        // SAFETY: a call with flags only.
        unsafe {
            SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Names = Names {
        variable: "LP_NO_SUCH_LIBRARY_OF_THE_TESTS",
        own: None,
        windows: &["a.dll", "b-0.dll"],
        mac: &["liba.1.dylib"],
        others: &["liba.so.1"],
    };

    #[test]
    fn each_system_is_asked_for_its_own_names_only() {
        assert_eq!(ALL.on(System::Windows), ["a.dll", "b-0.dll"]);
        assert_eq!(ALL.on(System::Mac), ["liba.1.dylib"]);
        assert_eq!(ALL.on(System::Other), ["liba.so.1"]);
        assert_eq!(System::this() == System::Windows, cfg!(windows));
    }

    #[test]
    fn with_the_highest_rights_a_library_is_taken_from_the_program_the_system_or_a_safe_path() {
        let (program, system) = (Path::new("/program"), Path::new("/system"));
        let path = [
            PathBuf::new(),
            PathBuf::from("/users"),
            PathBuf::from("/admins"),
            PathBuf::from("/later"),
        ];
        let safe = |file: &Path| file.starts_with("/admins").then(|| file.join("judged"));
        let find = |there: &dyn Fn(&Path) -> bool| {
            place("x.dll", Some(program), Some(system), &path, there, safe)
        };
        let everywhere = |_: &Path| true;
        assert_eq!(find(&everywhere), Some(PathBuf::from("/program/x.dll")));
        let not_beside = |file: &Path| !file.starts_with("/program");
        assert_eq!(find(&not_beside), Some(PathBuf::from("/system/x.dll")));
        // (the first on PATH that holds it is a user's: passed over for an administrators'
        // folder, as it was judged)
        let on_path = |file: &Path| file.starts_with("/users") || file.starts_with("/admins");
        assert_eq!(find(&on_path), Some(PathBuf::from("/admins/x.dll/judged")));
        let users_only = |file: &Path| file.starts_with("/users") || file.starts_with("/later");
        assert_eq!(find(&users_only), None);
        assert_eq!(place("x.dll", None, None, &[], everywhere, safe), None);
    }

    #[test]
    fn a_download_carries_its_libraries_in_lib_and_an_install_beside_its_bin() {
        let beside = Path::new("/opt/env/bin");
        assert_eq!(
            own_folders(beside),
            [
                PathBuf::from("/opt/env/bin/lib"),
                PathBuf::from("/opt/env/lib/libre-panel")
            ]
        );
        let own = std::env::temp_dir().join(format!("lp-own-libraries-{}", std::process::id()));
        let (lib, install) = (own.join("lib"), own.join("install"));
        for folder in [&lib, &install] {
            std::fs::create_dir_all(folder).unwrap();
        }
        for file in ["libwebpdemux-1.so.2", "libwebp-2.so.7", "libwebp-1.so.7"] {
            std::fs::write(install.join(file), b"").unwrap();
        }
        std::fs::write(lib.join("libjpeg-9.so.62"), b"").unwrap();
        let folders = [lib.clone(), install.clone()];
        assert_eq!(
            own_file(&folders, "libwebp-"),
            Some(install.join("libwebp-1.so.7"))
        );
        assert_eq!(
            own_file(&folders, "libjpeg"),
            Some(lib.join("libjpeg-9.so.62"))
        );
        assert_eq!(own_file(&folders, "libfreetype"), None);
        std::fs::remove_dir_all(&own).unwrap();
    }

    #[test]
    fn a_library_named_nowhere_is_not_found() {
        // SAFETY: names of no library
        let missing = unsafe { load(&ALL) };
        assert!(missing.is_err());
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_library_is_loaded_by_its_full_path_from_the_system_folder() {
        let system = crate::system_folder().expect("System32");
        assert!(
            system.join("kernel32.dll").is_file(),
            "{}",
            system.display()
        );
        let found = place(
            "kernel32.dll",
            None,
            Some(&system),
            &[],
            Path::is_file,
            |_| None,
        );
        assert_eq!(found, Some(system.join("kernel32.dll")));
        // SAFETY: Windows' own library, loaded in every process already
        let loaded = unsafe { open(&system.join("kernel32.dll"), true) };
        assert!(loaded.is_ok());
    }
}
