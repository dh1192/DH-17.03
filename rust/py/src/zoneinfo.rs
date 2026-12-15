//! What Python's zoneinfo finds by a key ("Asia/Tokyo"), as the app's timezones.zone asks it:
//! a key that is a normalized relative path below the search path (`_validate_tzfile_path`),
//! a file of that name in one of the search path's folders (`find_tzfile`), else in the tzdata
//! package (`load_tzdata`), a TZif file (its magic: what is not one, as zone.tab, is no zone).
//!
//! The search path is PYTHONTZPATH's where that is set, else the one Python is built with:
//! four folders on Linux and macOS, none on Windows, where Python finds its zones in the tzdata
//! package (the Python app's downloads carried it there). The tzdata package is where the
//! process is told it is (LP_TZDATA: the tests tell lp-check where Python's is), else the
//! app's own: `tzdata` of its files, where the Windows downloads bring the zones of the package
//! (packaging/zones.py), given when the app starts ([`set_own_tzdata`]).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Python's TZPATH as it is built (sysconfig's TZPATH; Windows has none).
pub const TZPATH: &[&str] = if cfg!(windows) {
    &[]
} else {
    &[
        "/usr/share/zoneinfo",
        "/usr/lib/zoneinfo",
        "/usr/share/lib/zoneinfo",
        "/etc/zoneinfo",
    ]
};

/// zoneinfo's TZPATH: PYTHONTZPATH's absolute paths where it is set (none where it is empty),
/// else the one Python is built with.
fn search_path() -> &'static [PathBuf] {
    static PATH: OnceLock<Vec<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| match std::env::var_os("PYTHONTZPATH") {
        Some(given) => std::env::split_paths(&given)
            .filter(|p| p.is_absolute())
            .collect(),
        None => TZPATH.iter().map(PathBuf::from).collect(),
    })
}

/// The app's own tzdata package's folder, given once when it starts.
static OWN: OnceLock<PathBuf> = OnceLock::new();

/// The folder of the tzdata package the app brings (`tzdata` of its files: its `zoneinfo`
/// holds the zones), where a key the search path has not is looked for unless the process is
/// told of another package (LP_TZDATA). The first folder given stays.
pub fn set_own_tzdata(folder: PathBuf) {
    let _ = OWN.set(folder);
}

/// The tzdata package's folder where the process is told it is (LP_TZDATA).
fn told() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| {
        std::env::var_os("LP_TZDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    })
    .as_deref()
}

/// The tzdata package's folder.
fn tzdata() -> Option<&'static Path> {
    package_of(told(), OWN.get().map(PathBuf::as_path))
}

/// The tzdata package's folder of these: the one the process is told of, else the app's own
/// (one package, as Python imports one: a key the told one has not is none).
fn package_of<'a>(told: Option<&'a Path>, own: Option<&'a Path>) -> Option<&'a Path> {
    told.or(own)
}

/// posixpath.normpath of a relative path.
fn normpath(path: &str) -> String {
    let mut comps: Vec<&str> = Vec::new();
    for comp in path.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp != ".." || comps.is_empty() || comps.last() == Some(&"..") {
            comps.push(comp);
        } else {
            comps.pop();
        }
    }
    if comps.is_empty() {
        ".".into()
    } else {
        comps.join("/")
    }
}

/// _validate_tzfile_path: whether `key` is a normalized relative path that stays below the
/// search path (Python raises ValueError for any other). On Windows by its own paths' rules
/// (ntpath): a backslash parts a path as a slash does, and a drive leads out of the folder.
pub fn valid_key(key: &str) -> bool {
    let key = if cfg!(windows) {
        if key.chars().nth(1) == Some(':') {
            return false; // (C:UTC: a drive's own folder, not below the search path)
        }
        key.replace('\\', "/")
    } else {
        key.to_string()
    };
    if key.starts_with('/') {
        return false; // an absolute path
    }
    let normal = normpath(&key);
    if normal.chars().count() != key.chars().count() {
        return false; // a/../b, a/b/, ./a
    }
    normpath(&format!("_/{normal}")).starts_with("_/")
}

/// find_tzfile: the file of the key in the search path, the first folder that has it.
pub fn find_tzfile(key: &str) -> Option<PathBuf> {
    find_in(search_path(), key)
}

/// find_tzfile in the folders of `search`.
fn find_in(search: &[PathBuf], key: &str) -> Option<PathBuf> {
    if !valid_key(key) {
        return None;
    }
    search
        .iter()
        .map(|dir| dir.join(key))
        .find(|path| std::fs::metadata(path).is_ok_and(|m| m.is_file()))
}

/// Whether `dir` holds an entry called exactly `name` that is a folder: a package (or a
/// namespace package) as the import system finds one, its name's case and all.
fn package(dir: &Path, name: &str) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name() == name && e.path().is_dir())
    })
}

/// load_tzdata: the key's file in the tzdata package, as importlib.resources opens it: the
/// key's folders packages below `tzdata.zoneinfo` (each a folder of exactly that name; a dot
/// in one parts it into two), its last part a file in the last of them (opened as the system
/// opens a file: on Windows a name's case does not matter there). (A module of a folder's
/// name, which tzdata has none of, is not looked for.)
pub fn tzdata_file(key: &str) -> Option<PathBuf> {
    package_file(tzdata()?, key)
}

/// load_tzdata's file of the key in the tzdata package of the folder `root`.
fn package_file(root: &Path, key: &str) -> Option<PathBuf> {
    let mut dir = root.join("zoneinfo");
    let parts: Vec<&str> = key.split('/').collect();
    let (last, folders) = parts.split_last()?;
    for folder in folders {
        for name in folder.split('.') {
            if name.is_empty() || !package(&dir, name) {
                return None;
            }
            dir = dir.join(name);
        }
    }
    let file = dir.join(last);
    std::fs::metadata(&file)
        .is_ok_and(|m| m.is_file())
        .then_some(file)
}

/// timezones.zone(key) is not None: a zone of that name is there to load.
pub fn exists(key: &str) -> bool {
    exists_in(search_path(), tzdata(), key)
}

/// Whether a zone of the key is in the folders of `search`, else in the tzdata package of the
/// folder `tzdata`.
fn exists_in(search: &[PathBuf], tzdata: Option<&Path>, key: &str) -> bool {
    if key.is_empty() || !valid_key(key) {
        return false;
    }
    let file = find_in(search, key).or_else(|| tzdata.and_then(|root| package_file(root, key)));
    let Some(path) = file else {
        return false;
    };
    // (_TZifHeader.from_file: "Invalid TZif file: magic not found" for any other file)
    let mut magic = [0u8; 4];
    std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut magic))
        .is_ok_and(|()| &magic == b"TZif")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_as_python_checks_them() {
        assert!(valid_key("Asia/Tokyo"));
        assert!(valid_key("UTC"));
        assert!(!valid_key("/etc/localtime"));
        assert!(!valid_key("a/../b"));
        assert!(!valid_key("Europe/"));
        assert!(!valid_key("./UTC"));
        assert!(!valid_key(".."));
        assert!(!valid_key("."));
        assert!(!valid_key("a//b"));
        assert!(valid_key("..a"));
        // (ntpath's on Windows, posixpath's elsewhere)
        assert_eq!(valid_key("..\\zoneinfo\\UTC"), !cfg!(windows));
        assert_eq!(valid_key("C:UTC"), !cfg!(windows));
        assert!(valid_key("Europe\\Berlin"));
    }

    /// A folder of the test's own, empty, with `files` (a key's path below it, its bytes).
    fn folder(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("lp-zoneinfo-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, data) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, data).unwrap();
        }
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    const ZONE: &[u8] = b"TZif2\0\0\0";

    #[test]
    fn a_key_no_folder_of_the_system_has_is_found_in_the_app_s_own_package() {
        // (Windows: no search path, no LP_TZDATA; the zones the download brings)
        let own = folder("own", &[("zoneinfo/Europe/Istanbul", ZONE)]);
        let tzdata = package_of(None, Some(&own));
        assert!(exists_in(&[], tzdata, "Europe/Istanbul"));
        assert!(!exists_in(&[], None, "Europe/Istanbul"));
        // (by the package's rules: a folder is one of exactly its name)
        assert!(!exists_in(&[], tzdata, "europe/Istanbul"));
        let _ = std::fs::remove_dir_all(own);
    }

    #[test]
    fn the_package_the_process_is_told_of_wins_and_a_key_outside_it_is_none() {
        let own = folder("own-told", &[("zoneinfo/Europe/Istanbul", ZONE)]);
        let told = folder("told", &[("zoneinfo/Asia/Tokyo", ZONE)]);
        let tzdata = package_of(Some(&told), Some(&own));
        assert_eq!(tzdata, Some(told.as_path()));
        assert!(exists_in(&[], tzdata, "Asia/Tokyo"));
        assert!(!exists_in(&[], tzdata, "Europe/Istanbul"));
        let _ = (std::fs::remove_dir_all(own), std::fs::remove_dir_all(told));
    }

    #[test]
    fn the_search_path_comes_first_and_what_is_no_zone_stays_none() {
        let system = folder(
            "system",
            &[("Europe/Istanbul", ZONE), ("zone.tab", b"TR\t")],
        );
        let own = folder(
            "own-after",
            &[
                ("zoneinfo/Europe/Istanbul", b"not a zone"),
                ("zoneinfo/Asia/Tokyo", ZONE),
                ("zoneinfo/tzdata.zi", b"# version"),
            ],
        );
        let search = [system.clone()];
        let tzdata = package_of(None, Some(&own));
        // (the system's file, a zone, before the package's, which is none)
        assert_eq!(
            find_in(&search, "Europe/Istanbul"),
            Some(system.join("Europe/Istanbul"))
        );
        assert!(exists_in(&search, tzdata, "Europe/Istanbul"));
        assert!(exists_in(&search, tzdata, "Asia/Tokyo"));
        for key in [
            "zone.tab",
            "tzdata.zi",
            "Asia",
            "Nope/Zone",
            "../zoneinfo/Asia/Tokyo",
            "",
        ] {
            assert!(!exists_in(&search, tzdata, key), "{key}");
        }
        let _ = (
            std::fs::remove_dir_all(system),
            std::fs::remove_dir_all(own),
        );
    }
}
