//! Windows: whether only administrators may change a file or folder, as its owner and DACL and
//! those of every folder above it say ([`administrators_only`]). lib.rs's `judged` asks it with
//! the highest rights of a path in the machine's folders: where a folder lies says nothing of
//! who may write to it (every user may write to `C:\Windows\Temp`, `C:\Windows\Tasks`,
//! `C:\Windows\System32\spool\drivers\color` and `C:\Windows\tracing`, and an installer may
//! open a folder of its own in Program Files to them). The decision is a function of what was
//! read ([`others_may_change`], [`walked`]), so that every system tests it; rights.py's
//! `_others_may_change` and `_walked` are the same.
//!
//! The rights that count, and why (Microsoft's "File Access Rights Constants"; for a junction,
//! [MS-FSA] FSCTL_SET_REPARSE_POINT):
//! - on the file or folder itself ([`ITSELF`]):
//!   - FILE_WRITE_DATA and FILE_APPEND_DATA: its content rewritten or added to; for a folder the
//!     same bits are FILE_ADD_FILE and FILE_ADD_SUBDIRECTORY: something laid in a folder that is
//!     used whole (the plugins', the picture file's);
//!   - FILE_WRITE_ATTRIBUTES: with it (or FILE_WRITE_DATA) an empty folder is made a junction
//!     to anywhere;
//!   - FILE_DELETE_CHILD: what is in a folder deleted or renamed, whatever its own entries say;
//!   - DELETE: it deleted or renamed, and another put in its place;
//!   - WRITE_DAC and WRITE_OWNER: rights given to oneself, or it taken over, then any of these;
//! - on the folder that holds a file ([`HOLDER`]): as further up, and adding a file or a folder
//!   (FILE_ADD_FILE, FILE_ADD_SUBDIRECTORY): Windows looks for a program's libraries in its own
//!   folder first (and library.rs for a library's in its own), so a library, or a
//!   `<program>.local` folder that leads them elsewhere, laid beside it is loaded with the rights;
//! - on every folder further up ([`ABOVE`]): FILE_DELETE_CHILD (what is in it, the next part of
//!   the path among it, deleted or renamed away, and another made in its place), DELETE (the
//!   folder itself so), WRITE_DAC and WRITE_OWNER. Not adding a file or folder: every user may
//!   make a folder in `C:\`, which changes nothing about `C:\Program Files`. A volume's root can
//!   be neither deleted nor renamed: DELETE does not count there.
//! - Not: reading, running, FILE_WRITE_EA (extended attributes change nothing that is run or
//!   written). GENERIC_WRITE and GENERIC_ALL count as the file rights they stand for.
//!
//! Who counts as an administrator ([`administrator`]): SYSTEM, the Administrators group and
//! TrustedInstaller (which owns Windows' own files). Everyone else counts as anyone else: a
//! domain's administrators or another administrator's own account too, which can only hold
//! back more. The owner of each part counts as an entry that may change its DACL: one that is
//! none of the three makes it unsafe, whatever the entries say (an entry for OWNER RIGHTS,
//! which replaces what the owner may do, is the owner's).
//!
//! Entries passed over:
//! - CREATOR OWNER and CREATOR GROUP: no one holds them; an entry for them is a pattern for
//!   what is made in the folder later, which gets its maker in their place;
//! - an inherit-only entry: it gives nothing on the object it is on, only on what is made in it
//!   later. What is in a folder above now has entries of its own, read in turn: `C:\` gives
//!   Authenticated Users Modify inherit-only, which is why a folder made directly in `C:\` is its
//!   maker's, and that folder's own entries and owner say so. What lies in the folder judged is
//!   not judged with it, as root_only on Linux reads the bits of the path and not of what a
//!   folder holds;
//! - deny entries: Windows reads the entries in order, and a deny holds back only the rights it
//!   names from those it names, which an allow entry for another group a user is in may still
//!   grant. Only the allow entries are judged, as though there were no deny: that can only hold
//!   back more than Windows would.
//!
//! An allow entry with a condition (a callback entry) counts as granting; an entry of a kind
//! not read here counts as granting its rights to anyone; a DACL that is not there (null) grants
//! everything to everyone; an owner or DACL that cannot be read is not safe.

use std::path::Path;

/// FILE_WRITE_DATA, for a folder FILE_ADD_FILE
pub const WRITE_DATA: u32 = 0x2;
/// FILE_APPEND_DATA, for a folder FILE_ADD_SUBDIRECTORY
pub const APPEND_DATA: u32 = 0x4;
pub const WRITE_EA: u32 = 0x10;
pub const DELETE_CHILD: u32 = 0x40;
pub const WRITE_ATTRIBUTES: u32 = 0x100;
pub const DELETE: u32 = 0x1_0000;
pub const READ_CONTROL: u32 = 0x2_0000;
pub const WRITE_DAC: u32 = 0x4_0000;
pub const WRITE_OWNER: u32 = 0x8_0000;
pub const SYNCHRONIZE: u32 = 0x10_0000;
pub const GENERIC_ALL: u32 = 0x1000_0000;
pub const GENERIC_WRITE: u32 = 0x4000_0000;
/// FILE_ALL_ACCESS: what GENERIC_ALL stands for on a file
const FILE_ALL_ACCESS: u32 = 0xF_0000 | SYNCHRONIZE | 0x1FF;
/// FILE_GENERIC_WRITE: what GENERIC_WRITE stands for on a file
const FILE_GENERIC_WRITE: u32 =
    READ_CONTROL | WRITE_DATA | WRITE_ATTRIBUTES | WRITE_EA | APPEND_DATA | SYNCHRONIZE;

/// The rights that count on the file or folder judged (see the module).
pub const ITSELF: u32 =
    WRITE_DATA | APPEND_DATA | WRITE_ATTRIBUTES | DELETE_CHILD | DELETE | WRITE_DAC | WRITE_OWNER;
/// The rights that count on the folder that holds a file judged (see the module).
pub const HOLDER: u32 = WRITE_DATA | APPEND_DATA | ABOVE;
/// The rights that count on every folder further up (see the module).
pub const ABOVE: u32 = DELETE_CHILD | DELETE | WRITE_DAC | WRITE_OWNER;

/// SYSTEM, the Administrators group, TrustedInstaller
const ADMINISTRATORS: [&str; 3] = [
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
];
/// CREATOR OWNER, CREATOR GROUP
const CREATORS: [&str; 2] = ["S-1-3-0", "S-1-3-1"];
const OWNER_RIGHTS: &str = "S-1-3-4";

/// An entry's kind, as the decision reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// it grants its rights (with a condition too)
    Allowed,
    /// it denies them: passed over (see the module)
    Denied,
    /// it gives nothing on the object it is on: passed over
    InheritOnly,
    /// a kind not read here: it counts as granting its rights to anyone
    Unknown,
}

impl Kind {
    /// The kind of an entry of the type `ace` (ACCESS_ALLOWED_ACE_TYPE ...) and the flags
    /// `flags` (INHERIT_ONLY_ACE ...).
    pub fn of(ace: u8, flags: u8) -> Kind {
        const INHERIT_ONLY: u8 = 0x8;
        if flags & INHERIT_ONLY != 0 {
            return Kind::InheritOnly;
        }
        match ace {
            // ACCESS_ALLOWED_ACE_TYPE, ACCESS_ALLOWED_CALLBACK_ACE_TYPE
            0 | 9 => Kind::Allowed,
            // ACCESS_DENIED_ACE_TYPE, _OBJECT_, _CALLBACK_, _CALLBACK_OBJECT_
            1 | 6 | 10 | 12 => Kind::Denied,
            _ => Kind::Unknown,
        }
    }
}

/// An entry of a DACL: whom it names (a SID as text, `S-1-5-18`; empty where it is not read),
/// its rights and its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub who: String,
    pub rights: u32,
    pub kind: Kind,
}

/// What is read of a file or folder: its owner (a SID as text) and its DACL (none where there
/// is none: a null DACL, which grants everything to everyone).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Security {
    pub owner: String,
    pub dacl: Option<Vec<Entry>>,
}

/// Whether `sid` is SYSTEM, the Administrators group or TrustedInstaller.
pub fn administrator(sid: &str) -> bool {
    ADMINISTRATORS.contains(&sid)
}

/// `rights` with GENERIC_WRITE and GENERIC_ALL as the file rights they stand for.
fn mapped(rights: u32) -> u32 {
    let mut mapped = rights;
    if rights & GENERIC_ALL != 0 {
        mapped |= FILE_ALL_ACCESS;
    }
    if rights & GENERIC_WRITE != 0 {
        mapped |= FILE_GENERIC_WRITE;
    }
    mapped
}

/// Whether anyone but an administrator may use one of the rights `counted` on a file or folder
/// of the owner `owner` and the DACL `dacl` (see the module).
pub fn others_may_change(owner: &str, dacl: Option<&[Entry]>, counted: u32) -> bool {
    if !administrator(owner) {
        return true; // (an owner may always change the DACL)
    }
    let Some(entries) = dacl else {
        return true; // (no DACL: everything for everyone)
    };
    entries.iter().any(|entry| {
        let who = match entry.who.as_str() {
            OWNER_RIGHTS => owner,
            who => who,
        };
        let grants = matches!(entry.kind, Kind::Allowed | Kind::Unknown);
        grants
            && !administrator(who)
            && !CREATORS.contains(&who)
            && mapped(entry.rights) & counted != 0
    })
}

/// Whether only administrators may change `path` (`folder`: a folder, else a file), its folder
/// and every folder above them, as `read` reads each (none: unreadable): each part with the
/// rights that count there ([`ITSELF`], [`HOLDER`], [`ABOVE`]).
pub fn walked(path: &Path, folder: bool, read: impl Fn(&Path) -> Option<Security>) -> bool {
    let parts = path.ancestors().filter(|part| !part.as_os_str().is_empty());
    parts.enumerate().all(|(n, part)| {
        let mut counted = match n {
            0 => ITSELF,
            1 if !folder => HOLDER,
            _ => ABOVE,
        };
        if part.parent().is_none() {
            counted &= !DELETE; // (a volume's root)
        }
        read(part)
            .is_some_and(|read| !others_may_change(&read.owner, read.dacl.as_deref(), counted))
    })
}

/// Windows: [`walked`] with what Windows says of each part (GetNamedSecurityInfoW). `path` is
/// resolved, its links followed, and written as a person writes it (lib.rs's `plain`).
#[cfg(windows)]
pub fn administrators_only(path: &Path) -> bool {
    walked(path, path.is_dir(), security)
}

/// The owner and DACL of `path`, as Windows says them; none where they cannot be read.
#[cfg(windows)]
fn security(path: &Path) -> Option<Security> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{LocalFree, ERROR_SUCCESS};
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        ACL, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut owner: PSID = std::ptr::null_mut();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: a name ending in a nul; what is given back points into `descriptor`, which is
    // freed below, after the last use of `owner` and `dacl`.
    let code = unsafe {
        GetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            &mut dacl,
            std::ptr::null_mut(),
            &mut descriptor,
        )
    };
    if code != ERROR_SUCCESS {
        return None;
    }
    // SAFETY: `owner` and `dacl` are Windows' own, in `descriptor`, while it is there
    let read = unsafe { sid_text(owner) }.and_then(|owner| {
        let dacl = match dacl.is_null() {
            true => None,
            // SAFETY: as above
            false => Some(unsafe { entries(dacl) }?),
        };
        Some(Security { owner, dacl })
    });
    // SAFETY: the descriptor GetNamedSecurityInfoW gave, freed once
    unsafe { LocalFree(descriptor) };
    read
}

/// A SID as text (`S-1-5-18`).
///
/// # Safety
/// `sid` points to a SID.
#[cfg(windows)]
unsafe fn sid_text(sid: windows_sys::Win32::Security::PSID) -> Option<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: as the caller promises; the text is Windows', freed below
    if sid.is_null() || unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return None;
    }
    // SAFETY: a text that ends in a nul
    let length = (0..).take_while(|&n| unsafe { *text.add(n) } != 0).count();
    // SAFETY: `length` units, read before the text is freed
    let said = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) });
    // SAFETY: freed once
    unsafe { LocalFree(text.cast()) };
    Some(said)
}

/// The entries of a DACL.
///
/// # Safety
/// `dacl` points to an ACL.
#[cfg(windows)]
unsafe fn entries(dacl: *const windows_sys::Win32::Security::ACL) -> Option<Vec<Entry>> {
    use windows_sys::Win32::Security::{GetAce, ACCESS_ALLOWED_ACE, ACE_HEADER};
    // SAFETY: as the caller promises
    let count = unsafe { (*dacl).AceCount };
    (0..u32::from(count))
        .map(|n| {
            let mut ace: *mut core::ffi::c_void = std::ptr::null_mut();
            // SAFETY: an index below the count
            if unsafe { GetAce(dacl, n, &mut ace) } == 0 || ace.is_null() {
                return None;
            }
            // SAFETY: every entry begins with its header and its rights; an allowed entry
            // (callback ones too) has its SID after them (ACCESS_ALLOWED_ACE)
            let header = unsafe { *ace.cast::<ACE_HEADER>() };
            let rights = unsafe { (*ace.cast::<ACCESS_ALLOWED_ACE>()).Mask };
            let kind = Kind::of(header.AceType, header.AceFlags);
            let who = match kind {
                Kind::Allowed => {
                    // SAFETY: as above
                    let sid = unsafe {
                        std::ptr::addr_of_mut!((*ace.cast::<ACCESS_ALLOWED_ACE>()).SidStart)
                    };
                    // SAFETY: the SID of an allowed entry
                    unsafe { sid_text(sid.cast()) }?
                }
                _ => String::new(),
            };
            Some(Entry { who, rights, kind })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const SYSTEM: &str = "S-1-5-18";
    const ADMINS: &str = "S-1-5-32-544";
    const INSTALLER: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
    const USERS: &str = "S-1-5-32-545";
    const AUTHENTICATED: &str = "S-1-5-11";
    const SOMEONE: &str = "S-1-5-21-1-2-3-1001";
    /// Modify, Read & execute, Read, Full control as Windows' dialogs give them
    const MODIFY: u32 = 0x1_301BF;
    const READ_EXECUTE: u32 = 0x1_200A9;
    const FULL: u32 = 0x1F_01FF;

    fn entry(who: &str, rights: u32, kind: Kind) -> Entry {
        Entry {
            who: who.to_string(),
            rights,
            kind,
        }
    }

    fn allowed(who: &str, rights: u32) -> Entry {
        entry(who, rights, Kind::Allowed)
    }

    /// System32 as Windows sets it up (icacls: the effective entries, then the inherit-only)
    fn system32() -> Vec<Entry> {
        vec![
            allowed(INSTALLER, FULL),
            allowed(SYSTEM, MODIFY),
            allowed(ADMINS, MODIFY),
            allowed(USERS, READ_EXECUTE),
            entry(INSTALLER, GENERIC_ALL, Kind::InheritOnly),
            entry(SYSTEM, GENERIC_ALL, Kind::InheritOnly),
            entry(ADMINS, GENERIC_ALL, Kind::InheritOnly),
            entry(USERS, 0xA000_0000, Kind::InheritOnly), // (GENERIC_READ, GENERIC_EXECUTE)
            entry("S-1-3-0", GENERIC_ALL, Kind::InheritOnly),
        ]
    }

    #[test]
    fn what_windows_keeps_for_administrators_is_theirs_alone() {
        for counted in [ITSELF, HOLDER, ABOVE] {
            for owner in [SYSTEM, ADMINS, INSTALLER] {
                assert!(!others_may_change(owner, Some(&system32()), counted));
            }
        }
        // (an empty DACL: only its owner, who may change it)
        assert!(!others_may_change(INSTALLER, Some(&[]), ITSELF));
    }

    #[test]
    fn an_owner_that_is_no_administrator_may_change_it_whatever_the_entries_say() {
        for owner in [SOMEONE, USERS, "S-1-3-0", ""] {
            assert!(
                others_may_change(owner, Some(&system32()), ABOVE),
                "{owner}"
            );
        }
        // (and what OWNER RIGHTS grants is the owner's)
        let owners = [allowed(OWNER_RIGHTS, FULL)];
        assert!(!others_may_change(ADMINS, Some(&owners), ITSELF));
        assert!(others_may_change(SOMEONE, Some(&owners), ITSELF));
    }

    #[test]
    fn a_folder_without_a_dacl_is_everyones() {
        assert!(others_may_change(INSTALLER, None, ABOVE));
    }

    #[test]
    fn each_right_that_counts_counts_where_it_counts() {
        let may = |rights: u32, counted: u32| {
            let mut dacl = system32();
            dacl.push(allowed(USERS, rights));
            others_may_change(INSTALLER, Some(&dacl), counted)
        };
        // on the object itself: every one of them
        for right in [
            WRITE_DATA,
            APPEND_DATA,
            WRITE_ATTRIBUTES,
            DELETE_CHILD,
            DELETE,
            WRITE_DAC,
            WRITE_OWNER,
        ] {
            assert!(may(right, ITSELF), "{right:#x}");
        }
        // on a file's folder adding counts too (a library laid beside a program), further up
        // not (every user may make a folder in C:\)
        for right in [WRITE_DATA, APPEND_DATA] {
            assert!(may(right, HOLDER) && !may(right, ABOVE), "{right:#x}");
        }
        for right in [DELETE_CHILD, DELETE, WRITE_DAC, WRITE_OWNER] {
            assert!(may(right, HOLDER) && may(right, ABOVE), "{right:#x}");
        }
        assert!(!may(WRITE_ATTRIBUTES, ABOVE)); // (a folder with something in it is no junction)
                                                // reading, running and extended attributes nowhere
        for counted in [ITSELF, HOLDER, ABOVE] {
            assert!(!may(
                READ_EXECUTE | WRITE_EA | READ_CONTROL | SYNCHRONIZE,
                counted
            ));
        }
        // the generic rights as what they stand for on a file
        assert!(may(GENERIC_WRITE, ITSELF) && !may(GENERIC_WRITE, ABOVE));
        assert!(may(GENERIC_ALL, ABOVE));
        assert!(may(MODIFY, ABOVE)); // (Modify has DELETE)
    }

    #[test]
    fn who_counts_as_an_administrator_and_whose_entries_are_passed_over() {
        for who in [SYSTEM, ADMINS, INSTALLER, "S-1-3-0", "S-1-3-1"] {
            let dacl = [allowed(who, FULL)];
            assert!(!others_may_change(ADMINS, Some(&dacl), ITSELF), "{who}");
        }
        for who in [USERS, AUTHENTICATED, SOMEONE, "S-1-1-0", "S-1-15-2-1", ""] {
            let dacl = [allowed(who, FULL)];
            assert!(others_may_change(ADMINS, Some(&dacl), ITSELF), "{who}");
        }
    }

    #[test]
    fn a_deny_entry_makes_nothing_safe_and_an_inherit_only_one_gives_nothing_here() {
        let dacl = [
            entry(USERS, FULL, Kind::Denied),
            allowed(AUTHENTICATED, MODIFY),
        ];
        assert!(others_may_change(ADMINS, Some(&dacl), ABOVE));
        let dacl = [entry(USERS, FULL, Kind::Denied)];
        assert!(!others_may_change(ADMINS, Some(&dacl), ITSELF));
        // C:\ as Windows sets it up: Authenticated Users may make folders in it, and own what
        // they make (Modify, inherit-only); nothing that is in it now is theirs
        let root = [
            allowed(ADMINS, FULL),
            allowed(SYSTEM, FULL),
            allowed(USERS, READ_EXECUTE),
            entry(AUTHENTICATED, MODIFY, Kind::InheritOnly),
            allowed(AUTHENTICATED, APPEND_DATA),
        ];
        assert!(!others_may_change(INSTALLER, Some(&root), ABOVE & !DELETE));
        assert!(others_may_change(INSTALLER, Some(&root), HOLDER)); // (a file laid in C:\)
                                                                    // an entry of a kind not read here grants to anyone
        let unknown = [entry("", WRITE_DATA, Kind::Unknown)];
        assert!(others_may_change(ADMINS, Some(&unknown), ITSELF));
    }

    #[test]
    fn an_entry_is_read_by_its_type_and_flags() {
        assert_eq!(Kind::of(0, 0), Kind::Allowed);
        assert_eq!(Kind::of(0, 0x10), Kind::Allowed); // (inherited, effective)
        assert_eq!(Kind::of(9, 0x3), Kind::Allowed); // (a condition; inherited by what is made)
        assert_eq!(Kind::of(0, 0x8 | 0x3), Kind::InheritOnly);
        assert_eq!(Kind::of(1, 0x8), Kind::InheritOnly);
        for denied in [1, 6, 10, 12] {
            assert_eq!(Kind::of(denied, 0), Kind::Denied);
        }
        for other in [5, 11, 0x11, 0x13] {
            assert_eq!(Kind::of(other, 0), Kind::Unknown);
        }
    }

    #[test]
    fn every_part_of_the_path_is_read_with_the_rights_that_count_there() {
        // C:\Windows\Temp, where every user may add files, and what an administrator put in
        // it; System32 and what is in it
        let program = Path::new("/c/Windows/System32/cmd.exe");
        let read = |loose: &'static [&'static str]| {
            move |part: &Path| -> Option<Security> {
                let name = part.file_name().map_or("", |name| name.to_str().unwrap());
                let mut dacl = system32();
                if loose.contains(&name) {
                    dacl.push(allowed(USERS, WRITE_DATA | APPEND_DATA));
                }
                if part.parent().is_none() {
                    dacl.push(allowed(AUTHENTICATED, DELETE)); // (a root's: no matter)
                }
                Some(Security {
                    owner: INSTALLER.into(),
                    dacl: Some(dacl),
                })
            }
        };
        assert!(walked(program, false, read(&[])));
        // adding beside a program counts, further up not
        assert!(!walked(program, false, read(&["System32"])));
        assert!(walked(program, false, read(&["Windows", "c"])));
        assert!(!walked(Path::new("/c/Windows/Temp"), true, read(&["Temp"])));
        assert!(walked(
            Path::new("/c/Windows/Temp/x"),
            true,
            read(&["Temp"])
        ));
        assert!(!walked(
            Path::new("/c/Windows/Temp/x.exe"),
            false,
            read(&["Temp"])
        ));
        // a part that cannot be read, or that someone else owns
        let unread = |part: &Path| {
            (!part.ends_with("Windows"))
                .then(|| read(&[])(part))
                .flatten()
        };
        assert!(!walked(program, false, unread));
        let theirs = |part: &Path| {
            let owner = if part.ends_with("System32") {
                SOMEONE
            } else {
                ADMINS
            };
            Some(Security {
                owner: owner.into(),
                dacl: Some(system32()),
            })
        };
        assert!(!walked(program, false, theirs));
        // (every part is read, the object first)
        let asked = std::cell::RefCell::new(Vec::new());
        walked(program, false, |part| {
            asked.borrow_mut().push(part.to_path_buf());
            read(&[])(part)
        });
        let parts = [
            "/c/Windows/System32/cmd.exe",
            "/c/Windows/System32",
            "/c/Windows",
            "/c",
            "/",
        ];
        assert_eq!(*asked.borrow(), parts.map(PathBuf::from));
    }

    #[cfg(windows)]
    #[test]
    fn windows_temp_is_not_safe_and_cmd_is() {
        let system = crate::system_folder().expect("System32");
        let windows = system.parent().expect("Windows").to_path_buf();
        assert!(administrators_only(&system.join("cmd.exe")));
        assert!(administrators_only(&system));
        assert!(!administrators_only(&windows.join("Temp")));
        // (and as lib.rs judges them: in the machine's folders, and theirs alone)
        let machine = crate::machine_folders();
        assert!(crate::safe(&system.join("cmd.exe"), &machine));
        assert!(!crate::safe(&windows.join("Temp"), &machine));
        // (this test's own folder lies in the build's: not in the machine's folders)
        let own = std::env::current_exe().unwrap();
        assert!(!crate::safe(&own, &machine));
        assert!(security(&windows.join("no such folder of the tests")).is_none());
    }
}
