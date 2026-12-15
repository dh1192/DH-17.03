"""Running with administrator rights (Windows) or as root: what Libre Panel then holds back.

Started with the highest rights (the elevated start of rust/app/src/autostart.rs, or "Run as
administrator"), Libre Panel would hand them to whatever it loads, starts or writes in a place
that programs without those rights can change. On Windows every program the same user runs may
write to the user's profile, where config.toml and the plugin folders lie, and to the user's
environment, which an elevated start takes; one of them could name its own program as
``video.ffmpeg`` or put a plugin there, and get the rights at the next start. So, while it has
them, Libre Panel loads no plugin folders from such a place, starts a program (ffmpeg,
PresentMon, an AI agent's command line) and loads a library only from a folder that only
administrators may change, and writes the panel's picture file (``device.output``) only into
one. The plugins folder it reads and imports from (and each program the Rust app starts) is
the path that was judged, its links followed (:func:`judged`). The variables of the tests and
of developers that name a program, a library or a file are the Rust app's (rust/rights): it
believes them only where no program without the rights can have set them. Here nothing in the
environment lowers the rights (:func:`elevated`).

- Windows: in Program Files or Windows (as the registry of the machine names them) where neither
  it nor a folder above it lets anyone but an administrator change it, as its owner and DACL
  say (:func:`_administrators_only`; the rights that count, and why: rust/rights/src/acl.rs);
  and the folder of the download itself, whoever may write there: they may replace Libre Panel
  anyway (autostart.writable_by_user warns about that when the elevated start is set up);
- elsewhere, as root: a file or folder that, with every folder above it, belongs to root and
  that nobody else may write to (a folder anyone may write to with the sticky bit, as /tmp,
  keeps what is root's in it root's).

The plugin host writes into the user's settings folder (a service's ``plugins-data``, config.toml
for a plugin's page): with the rights on Windows it follows no junction that a program without
them made there (:func:`trust_links`), as the app does; as root that sudo, doas or pkexec
started, the settings folder is root's own, not the caller's (:func:`home_believed`).

Without those rights nothing is held back. The sensor service reads the sensors that need the
rights (sensorservice/), so Libre Panel itself seldom needs them.
"""

from __future__ import annotations

import logging
import os
import shutil
import stat
import sys
from collections.abc import Callable
from pathlib import Path

log = logging.getLogger(__name__)

# Where Windows keeps its own folders and the programs installed for every user. Read from the
# registry of the machine: the environment of the process is the user's, who may change it.
_WINDOWS_FOLDERS = (
    (r"SOFTWARE\Microsoft\Windows\CurrentVersion", "ProgramFilesDir"),
    (r"SOFTWARE\Microsoft\Windows\CurrentVersion", "ProgramFilesDir (x86)"),
    (r"SOFTWARE\Microsoft\Windows\CurrentVersion", "ProgramW6432Dir"),
    (r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "SystemRoot"),
)


def is_admin() -> bool:
    """Whether this process runs with administrator rights (Windows)."""
    try:
        import ctypes

        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except (AttributeError, OSError):
        return False


def elevated() -> bool:
    """Whether this program runs with administrator rights (Windows) or as root (elsewhere).
    LP_TEST_RIGHTS=admin is the tests' own, as the Rust app's (lp_devices::rights), whose
    plugin host this is: with the highest rights, whoever runs them. That only holds back
    more. Nothing in the environment says the opposite here: on Windows a start with the
    highest rights takes the user's environment, which every program of theirs may write."""
    if os.environ.get("LP_TEST_RIGHTS") == "admin":
        return True
    if sys.platform == "win32":
        return is_admin()
    geteuid = getattr(os, "geteuid", None)
    return geteuid is not None and geteuid() == 0


def protected_folders() -> list[Path]:
    """Windows: the folders a file must lie in to be used with the highest rights: the
    machine's (where only administrators may change it too: :func:`_safe`), and Libre Panel's
    own when it is a download (see the module's text)."""
    folders: list[Path] = []
    try:
        import winreg
    except ImportError:
        winreg = None  # type: ignore[assignment]
    for key, name in _WINDOWS_FOLDERS if winreg is not None else ():
        try:
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key) as opened:
                value, _kind = winreg.QueryValueEx(opened, name)
        except OSError:
            continue
        if isinstance(value, str) and value:
            folders.append(Path(value))
    return folders + _own_folders()


def _own_folders() -> list[Path]:
    """The folder of the download itself and its ``tools``: what lies there may be used with the
    highest rights, whoever may change it (whoever may write there may replace Libre Panel's own
    program, which is started with the rights anyway); none for a pip install or a checkout."""
    if not getattr(sys, "frozen", False):
        return []
    from libre_panel import bundled

    return [Path(sys.executable).resolve().parent, *bundled.tools_folders()]


def _root_only(path: Path, owners: tuple[int, ...] = (0,)) -> bool:
    """Elsewhere: whether ``path`` and every folder above it belong to root (``owners``) and
    nobody else may write to them (but where the sticky bit keeps what is root's root's)."""
    try:
        for part in (path, *path.parents):
            info = part.stat()
            if info.st_uid not in owners:
                return False
            if info.st_mode & 0o022 and not (part != path and info.st_mode & stat.S_ISVTX):
                return False
    except OSError:
        return False
    return True


def _inside(path: Path, folders: list[Path]) -> bool:
    for folder in folders:
        try:
            if path.is_relative_to(folder.resolve()):
                return True
        except (OSError, ValueError):
            continue
    return False


def safe_place(path: str | Path) -> bool:
    """Whether a program or a folder at ``path`` may be used with the rights Libre Panel has:
    always without the highest rights; with them only where nobody without them can change it."""
    if not elevated():
        return True
    return _safe(path, sys.platform == "win32")


def judged(path: Path) -> Path:
    """The path that is judged and then used: with the highest rights ``path`` resolved, so that
    what is checked is what is read and imported, and a link switched after the check leads
    nowhere new; without them as it is written (people see it so in the log and in Settings)."""
    if not elevated():
        return path
    try:
        return path.resolve()
    except (OSError, RuntimeError):
        return path


def _safe(path: str | Path, windows: bool, folders: list[Path] | None = None,
          owners: tuple[int, ...] = (0,), read: Reader | None = None) -> bool:  # fmt: skip
    """:func:`safe_place` with the highest rights: on Windows inside ``folders`` (the protected
    ones), and, outside the download's own folder, where only administrators may change it and
    every folder above it, as ``read`` reads each (:func:`_administrators_only`); elsewhere
    belonging to ``owners`` (root) all the way up."""
    try:
        resolved = Path(path).expanduser().resolve()
    except (OSError, RuntimeError):
        return False
    if windows:
        if not _inside(resolved, protected_folders() if folders is None else folders):
            return False
        return _inside(resolved, _own_folders()) or _administrators_only(resolved, read)
    return _root_only(resolved, owners)


# -- Windows: who may change a file or folder (rust/rights/src/acl.rs, the same) ----------------
# The rights that count, and why, who counts as an administrator and which entries are passed
# over: as acl.rs says. A file or folder is safe where neither it nor a folder above it lets
# anyone else use the rights that count there: ITSELF on it, HOLDER on a file's folder (a library
# laid beside a program is loaded with it), ABOVE further up (not adding: every user may make a
# folder in C:\, which changes nothing about C:\Program Files).

WRITE_DATA, APPEND_DATA, WRITE_EA, DELETE_CHILD, WRITE_ATTRIBUTES = 0x2, 0x4, 0x10, 0x40, 0x100
DELETE, READ_CONTROL, WRITE_DAC, WRITE_OWNER = 0x1_0000, 0x2_0000, 0x4_0000, 0x8_0000
SYNCHRONIZE, GENERIC_ALL, GENERIC_WRITE = 0x10_0000, 0x1000_0000, 0x4000_0000
_FILE_ALL_ACCESS = 0xF_0000 | SYNCHRONIZE | 0x1FF
_FILE_GENERIC_WRITE = (READ_CONTROL | WRITE_DATA | WRITE_ATTRIBUTES | WRITE_EA | APPEND_DATA
                       | SYNCHRONIZE)  # fmt: skip
ABOVE = DELETE_CHILD | DELETE | WRITE_DAC | WRITE_OWNER
HOLDER = WRITE_DATA | APPEND_DATA | ABOVE
ITSELF = WRITE_DATA | APPEND_DATA | WRITE_ATTRIBUTES | DELETE_CHILD | ABOVE

# SYSTEM, the Administrators group, TrustedInstaller
_ADMINISTRATORS = frozenset((
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
))  # fmt: skip
_CREATORS = frozenset(("S-1-3-0", "S-1-3-1"))  # CREATOR OWNER, CREATOR GROUP
_OWNER_RIGHTS = "S-1-3-4"

# An entry of a DACL: whom it names (a SID as text; "" where it is not read), its rights, and its
# kind: "allowed", "denied", "inherit-only" or "unknown" (:func:`_kind`). What is read of a file
# or folder: its owner and its entries (None: a null DACL, everything for everyone).
Entry = tuple[str, int, str]
Security = tuple[str, list[Entry] | None]
Reader = Callable[[Path], Security | None]


def _kind(ace: int, flags: int) -> str:
    """The kind of an entry of the type ``ace`` and the flags ``flags`` (acl.rs's Kind::of)."""
    if flags & 0x8:  # INHERIT_ONLY_ACE
        return "inherit-only"
    if ace in (0, 9):  # ACCESS_ALLOWED_ACE_TYPE, ACCESS_ALLOWED_CALLBACK_ACE_TYPE
        return "allowed"
    if ace in (1, 6, 10, 12):  # the denied ones, with an object, a condition or both
        return "denied"
    return "unknown"


def _administrator(sid: str) -> bool:
    return sid in _ADMINISTRATORS


def _mapped(rights: int) -> int:
    """``rights`` with GENERIC_WRITE and GENERIC_ALL as the file rights they stand for."""
    if rights & GENERIC_ALL:
        rights |= _FILE_ALL_ACCESS
    if rights & GENERIC_WRITE:
        rights |= _FILE_GENERIC_WRITE
    return rights


def _others_may_change(owner: str, dacl: list[Entry] | None, counted: int) -> bool:
    """Whether anyone but an administrator may use one of the rights ``counted`` on a file or
    folder of the owner ``owner`` and the DACL ``dacl`` (acl.rs's others_may_change)."""
    if not _administrator(owner):
        return True  # (an owner may always change the DACL)
    if dacl is None:
        return True  # (no DACL: everything for everyone)
    for who, rights, kind in dacl:
        who = owner if who == _OWNER_RIGHTS else who
        if (kind in ("allowed", "unknown") and not _administrator(who)
                and who not in _CREATORS and _mapped(rights) & counted):  # fmt: skip
            return True
    return False


def _walked(path: Path, folder: bool, read: Reader) -> bool:
    """Whether only administrators may change ``path`` (``folder``: a folder, else a file), its
    folder and every folder above them, as ``read`` reads each (acl.rs's walked)."""
    for n, part in enumerate((path, *path.parents)):
        counted = ITSELF if n == 0 else HOLDER if n == 1 and not folder else ABOVE
        if part.parent == part:
            counted &= ~DELETE  # (a volume's root)
        security = read(part)
        if security is None or _others_may_change(security[0], security[1], counted):
            return False
    return True


def _administrators_only(path: Path, read: Reader | None = None) -> bool:
    """Windows: :func:`_walked` with what Windows says of each part (:func:`_security`)."""
    return _walked(path, path.is_dir(), read or _security)


def _security(path: Path) -> Security | None:
    """The owner and DACL of ``path`` as Windows says them (GetNamedSecurityInfoW); None where
    they cannot be read, as where reading them failed in a way not foreseen: a path judged so
    is not safe, which only holds back more."""
    try:
        return _read_security(path)
    except Exception as exc:  # (ctypes' own errors among them)
        log.warning("the rights of %s could not be read: %s", path, exc)
        return None


def _read_security(path: Path) -> Security | None:
    """:func:`_security` without its guard."""
    try:
        import ctypes
        from ctypes import wintypes

        advapi32 = ctypes.WinDLL("advapi32")  # type: ignore[attr-defined]
        kernel32 = ctypes.WinDLL("kernel32")  # type: ignore[attr-defined]
    except (AttributeError, OSError):
        return None
    pointer = ctypes.c_void_p
    named = advapi32.GetNamedSecurityInfoW
    out = ctypes.POINTER(pointer)
    # (the name, SE_OBJECT_TYPE, what is asked, the owner, the group, the DACL, the SACL, all)
    named.argtypes = (wintypes.LPCWSTR, ctypes.c_int, wintypes.DWORD, out, pointer, out, pointer,
                      out)  # fmt: skip
    named.restype = wintypes.DWORD
    ace_of = advapi32.GetAce
    ace_of.argtypes = (pointer, wintypes.DWORD, ctypes.POINTER(pointer))
    ace_of.restype = wintypes.BOOL
    text_of = advapi32.ConvertSidToStringSidW
    text_of.argtypes = (pointer, ctypes.POINTER(wintypes.LPWSTR))
    text_of.restype = wintypes.BOOL
    free = kernel32.LocalFree
    free.argtypes = (pointer,)
    free.restype = pointer

    def sid_text(sid: int | None) -> str | None:
        text = wintypes.LPWSTR()
        if not sid or not text_of(sid, ctypes.byref(text)):
            return None
        try:
            return text.value
        finally:
            free(ctypes.cast(text, pointer))

    owner, dacl, descriptor = pointer(), pointer(), pointer()
    # (SE_FILE_OBJECT; OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION)
    if named(str(path), 1, 1 | 4, ctypes.byref(owner), None, ctypes.byref(dacl), None,
             ctypes.byref(descriptor)) != 0:  # fmt: skip
        return None
    try:
        who = sid_text(owner.value)
        if who is None:
            return None
        if not dacl.value:
            return who, None
        entries: list[Entry] = []
        # (ACL: AclRevision, Sbz1, AclSize, then AceCount; an entry: its type, flags and size,
        # its rights, and for an allowed one the SID)
        for n in range(ctypes.c_uint16.from_address(dacl.value + 4).value):
            ace = pointer()
            if not ace_of(dacl, n, ctypes.byref(ace)) or not ace.value:
                return None
            kind = _kind(ctypes.c_uint8.from_address(ace.value).value,
                         ctypes.c_uint8.from_address(ace.value + 1).value)  # fmt: skip
            rights = ctypes.c_uint32.from_address(ace.value + 4).value
            sid = sid_text(ace.value + 8) if kind == "allowed" else ""
            if sid is None:
                return None
            entries.append((sid, rights, kind))
        return who, entries
    finally:
        free(descriptor)


# -- at the plugin host's start (rust/rights' at_start) -------------------------------------------


def trust_links() -> str | None:
    """At the plugin host's start: with the highest rights on Windows, Windows' redirection trust
    enforced (RedirectionGuard), so that the host follows no junction that a program without the
    rights made. It writes into the user's settings folder (a service's ``plugins-data``,
    config.toml for a plugin's page), where every program of the user's may lay one; the app's
    programs do the same (rust/rights' at_start). What the log says where this Windows has none
    (the start goes on); None else."""
    return _note_of(_guarded(sys.platform == "win32" and elevated(), _trust_links))


def _guarded(high: bool, trust: Callable[[], int | None]) -> str | int:
    """Redirection trust asked for (``trust``: None where it was done, else Windows' error) only
    with the highest rights on Windows (``high``): "unasked", "refused" (junctions of programs
    without the rights refused), or the error where Windows has none. It stops nothing."""
    if not high:
        return "unasked"
    code = trust()
    return "refused" if code is None else code


def _note_of(links: str | int) -> str | None:
    if isinstance(links, str):
        return None
    return (f"this Windows does not hold back junctions that programs without administrator "
            f"rights made (redirection trust: error {links}); Libre Panel runs with the highest "
            f"rights and follows them where it writes")  # fmt: skip


def _trust_links() -> int | None:
    """SetProcessMitigationPolicy(ProcessRedirectionTrustPolicy, EnforceRedirectionTrust)."""
    try:
        import ctypes

        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)  # type: ignore[attr-defined]
        policy = kernel32.SetProcessMitigationPolicy
    except (AttributeError, OSError):
        return 127  # (ERROR_PROC_NOT_FOUND: a Windows without such a call)
    policy.argtypes = (ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t)
    policy.restype = ctypes.c_int
    enforce = ctypes.c_uint32(1)  # (the policy's flags: EnforceRedirectionTrust, the first)
    if policy(16, ctypes.byref(enforce), ctypes.sizeof(enforce)):  # ProcessRedirectionTrustPolicy
        return None
    return ctypes.get_last_error()  # type: ignore[attr-defined]


# -- elsewhere, as root: the settings folder (rust/rights' home_believed, own_home) ----------------


def home_believed() -> bool:
    """Whether the variables that name the user's own folders, where Libre Panel keeps its
    settings and writes (LIBRE_PANEL_HOME, XDG_CONFIG_HOME, HOME), are taken as they are: on
    Windows always; elsewhere unless this is root that sudo, doas or pkexec started (each sets a
    variable of its own its caller cannot take away). There they may name the caller's folder
    (``sudo -E``), where every program of the caller's may lay a link that leads root's write
    anywhere: root's own folder is used instead (:func:`own_home`), as plain sudo gives it."""
    if sys.platform == "win32":
        return True
    geteuid = getattr(os, "geteuid", None)
    if geteuid is None or geteuid() != 0:
        return True
    return not any(name in os.environ for name in ("SUDO_UID", "DOAS_USER", "PKEXEC_UID"))


def own_home() -> Path:
    """The home folder of the user this program runs as, as the system lists its users (not as
    the environment says); the environment's elsewhere (Windows)."""
    try:
        import pwd

        return Path(pwd.getpwuid(os.geteuid()).pw_dir)
    except (ImportError, KeyError, AttributeError):
        return Path.home()


def home() -> Path:
    """Path.home(), but root's own where :func:`home_believed` says not to take HOME."""
    return Path.home() if home_believed() else own_home()


def not_followed(path: str, flags: int) -> int:
    """An opener (``open(..., opener=not_followed)``) for a file Libre Panel writes by a name of
    its own into a folder that may be the user's: with the highest rights elsewhere than on
    Windows a link at the last part of the path is not followed (O_NOFOLLOW), and the open fails
    rather than write with root's rights wherever it leads (rust/rights' not_followed)."""
    if elevated():
        flags |= getattr(os, "O_NOFOLLOW", 0)
    return os.open(path, flags, 0o666)


def which(name: str) -> str | None:
    """``shutil.which``, but with the highest rights only a program from a safe place: the
    first one on PATH that is."""
    if not elevated():
        return shutil.which(name)
    for folder in os.environ.get("PATH", "").split(os.pathsep):
        if not folder:
            continue
        found = shutil.which(name, path=folder)
        if found and safe_place(found):
            return found
        if found:
            log.warning("%s in %s is not started: Libre Panel runs with the highest rights",
                        name, folder)  # fmt: skip
    return None
