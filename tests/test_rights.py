"""With the highest rights Libre Panel loads and starts nothing that programs without them may
change (rights.py): which places are safe, which programs are found there, and who has those
rights."""

import os
import re
import sys
from pathlib import Path

import pytest

from libre_panel import rights


@pytest.fixture
def elevated(monkeypatch):
    """Libre Panel runs with the highest rights; a place is safe in a folder named "safe"."""
    monkeypatch.setattr(rights, "elevated", lambda: True)
    monkeypatch.setattr(rights, "safe_place", lambda path: "safe" in Path(path).parts)


def program(folder, name):
    """An executable file ``name`` in ``folder``, as PATH finds it."""
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / (f"{name}.exe" if sys.platform == "win32" else name)
    path.write_text("")
    path.chmod(0o755)
    return path


def found(path):
    """A path found, as the file system compares it (Windows' PATH finds "ffmpeg.EXE")."""
    return os.path.normcase(path) if path else path


def test_without_the_highest_rights_every_place_will_do(tmp_path, monkeypatch):
    monkeypatch.setattr(rights, "elevated", lambda: False)
    assert rights.safe_place(tmp_path / "anything")
    tool = program(tmp_path / "bin", "lp-tool")
    monkeypatch.setenv("PATH", str(tool.parent))
    assert found(rights.which("lp-tool")) == found(str(tool))


def test_on_windows_only_the_folders_of_administrators_are_safe(tmp_path):
    protected = [tmp_path / "Program Files", tmp_path / "Windows"]
    for folder in protected:
        folder.mkdir()

    def read(loose=()):
        """Each part an administrator's, with System32's entries; those in ``loose`` let every
        user add files to them."""

        def security(part):
            extra = [(USERS, rights.WRITE_DATA, "allowed")] if part.name in loose else []
            return INSTALLER, system32() + extra

        return security

    def safe(path, loose=()):
        return rights._safe(path, True, protected, read=read(loose))

    assert safe(tmp_path / "Program Files" / "ffmpeg" / "ffmpeg.exe")
    assert safe(tmp_path / "Windows" / "System32" / "x.exe")
    assert not safe(tmp_path / "Users" / "me" / "ffmpeg.exe")
    # a way out of a protected folder is followed to where it leads
    assert not safe(tmp_path / "Program Files" / ".." / "Users" / "x.exe")
    assert not safe(tmp_path / "Program Files Evil" / "x.exe")
    # in the machine's folders, a place every user may add to is not (C:\Windows\Temp)
    assert not safe(tmp_path / "Windows" / "Temp" / "x.exe", loose=("Temp",))
    assert safe(tmp_path / "Windows" / "Temp" / "x.exe", loose=("Windows",))  # (further up)
    nobody = rights._safe(tmp_path / "Windows" / "x.exe", True, protected, read=lambda part: None)
    assert not nobody  # (what cannot be read)


# -- Windows: who may change a file or folder (rust/rights/src/acl.rs's tests, the same) ----------

SYSTEM, ADMINS, USERS, AUTHENTICATED = "S-1-5-18", "S-1-5-32-544", "S-1-5-32-545", "S-1-5-11"
INSTALLER = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"
SOMEONE = "S-1-5-21-1-2-3-1001"
MODIFY, READ_EXECUTE, FULL = 0x1_301BF, 0x1_200A9, 0x1F_01FF  # (as Windows' dialogs give them)


def system32():
    """System32's entries as Windows sets them up: the effective ones, then the inherit-only."""
    return [
        (INSTALLER, FULL, "allowed"),
        (SYSTEM, MODIFY, "allowed"),
        (ADMINS, MODIFY, "allowed"),
        (USERS, READ_EXECUTE, "allowed"),
        (INSTALLER, rights.GENERIC_ALL, "inherit-only"),
        (SYSTEM, rights.GENERIC_ALL, "inherit-only"),
        (ADMINS, rights.GENERIC_ALL, "inherit-only"),
        (USERS, 0xA000_0000, "inherit-only"),  # (GENERIC_READ, GENERIC_EXECUTE)
        ("S-1-3-0", rights.GENERIC_ALL, "inherit-only"),
    ]


def test_what_windows_keeps_for_administrators_is_theirs_alone():
    for counted in (rights.ITSELF, rights.HOLDER, rights.ABOVE):
        for owner in (SYSTEM, ADMINS, INSTALLER):
            assert not rights._others_may_change(owner, system32(), counted)
    assert not rights._others_may_change(INSTALLER, [], rights.ITSELF)  # (only its owner)
    assert rights._others_may_change(INSTALLER, None, rights.ABOVE)  # (no DACL: everyone's)


def test_an_owner_that_is_no_administrator_may_change_it_whatever_the_entries_say():
    for owner in (SOMEONE, USERS, "S-1-3-0", ""):
        assert rights._others_may_change(owner, system32(), rights.ABOVE), owner
    owners = [("S-1-3-4", FULL, "allowed")]  # (OWNER RIGHTS: what the owner may do)
    assert not rights._others_may_change(ADMINS, owners, rights.ITSELF)
    assert rights._others_may_change(SOMEONE, owners, rights.ITSELF)


def test_each_right_that_counts_counts_where_it_counts():
    def may(given, counted):
        return rights._others_may_change(INSTALLER, [*system32(), (USERS, given, "allowed")],
                                         counted)  # fmt: skip

    itself = (rights.WRITE_DATA, rights.APPEND_DATA, rights.WRITE_ATTRIBUTES, rights.DELETE_CHILD,
              rights.DELETE, rights.WRITE_DAC, rights.WRITE_OWNER)  # fmt: skip
    assert all(may(right, rights.ITSELF) for right in itself)
    # on a file's folder adding counts too, further up not (every user may make a folder in C:\)
    for right in (rights.WRITE_DATA, rights.APPEND_DATA):
        assert may(right, rights.HOLDER) and not may(right, rights.ABOVE), hex(right)
    for right in (rights.DELETE_CHILD, rights.DELETE, rights.WRITE_DAC, rights.WRITE_OWNER):
        assert may(right, rights.HOLDER) and may(right, rights.ABOVE), hex(right)
    assert not may(rights.WRITE_ATTRIBUTES, rights.ABOVE)
    others = READ_EXECUTE | rights.WRITE_EA | rights.READ_CONTROL | rights.SYNCHRONIZE
    assert not any(may(others, counted) for counted in (rights.ITSELF, rights.HOLDER, rights.ABOVE))
    assert may(rights.GENERIC_WRITE, rights.ITSELF) and not may(rights.GENERIC_WRITE, rights.ABOVE)
    assert may(rights.GENERIC_ALL, rights.ABOVE) and may(MODIFY, rights.ABOVE)


def test_who_counts_as_an_administrator_and_whose_entries_are_passed_over():
    for who in (SYSTEM, ADMINS, INSTALLER, "S-1-3-0", "S-1-3-1"):
        assert not rights._others_may_change(ADMINS, [(who, FULL, "allowed")], rights.ITSELF)
    for who in (USERS, AUTHENTICATED, SOMEONE, "S-1-1-0", "S-1-15-2-1", ""):
        assert rights._others_may_change(ADMINS, [(who, FULL, "allowed")], rights.ITSELF), who


def test_a_deny_entry_makes_nothing_safe_and_an_inherit_only_one_gives_nothing_here():
    dacl = [(USERS, FULL, "denied"), (AUTHENTICATED, MODIFY, "allowed")]
    assert rights._others_may_change(ADMINS, dacl, rights.ABOVE)
    assert not rights._others_may_change(ADMINS, [(USERS, FULL, "denied")], rights.ITSELF)
    # C:\ as Windows sets it up: Authenticated Users may make folders in it, and own what they
    # make (Modify, inherit-only); nothing that is in it now is theirs
    root = [
        (ADMINS, FULL, "allowed"),
        (SYSTEM, FULL, "allowed"),
        (USERS, READ_EXECUTE, "allowed"),
        (AUTHENTICATED, MODIFY, "inherit-only"),
        (AUTHENTICATED, rights.APPEND_DATA, "allowed"),
    ]
    assert not rights._others_may_change(INSTALLER, root, rights.ABOVE & ~rights.DELETE)
    assert rights._others_may_change(INSTALLER, root, rights.HOLDER)  # (a file laid in C:\)
    assert rights._others_may_change(ADMINS, [("", rights.WRITE_DATA, "unknown")], rights.ITSELF)


def test_an_entry_is_read_by_its_type_and_flags():
    assert rights._kind(0, 0) == rights._kind(0, 0x10) == rights._kind(9, 0x3) == "allowed"
    assert rights._kind(0, 0x8 | 0x3) == rights._kind(1, 0x8) == "inherit-only"
    assert {rights._kind(denied, 0) for denied in (1, 6, 10, 12)} == {"denied"}
    assert {rights._kind(other, 0) for other in (5, 11, 0x11, 0x13)} == {"unknown"}


def test_every_part_of_the_path_is_read_with_the_rights_that_count_there():
    program = Path("/c/Windows/System32/cmd.exe")

    def read(loose=(), asked=None):
        def security(part):
            if asked is not None:
                asked.append(part)
            dacl = system32()
            if part.name in loose:
                dacl.append((USERS, rights.WRITE_DATA | rights.APPEND_DATA, "allowed"))
            if part.parent == part:
                dacl.append((AUTHENTICATED, rights.DELETE, "allowed"))  # (a root's: no matter)
            return INSTALLER, dacl

        return security

    assert rights._walked(program, False, read())
    assert not rights._walked(program, False, read(("System32",)))
    assert rights._walked(program, False, read(("Windows", "c")))
    assert not rights._walked(Path("/c/Windows/Temp"), True, read(("Temp",)))
    assert rights._walked(Path("/c/Windows/Temp/x"), True, read(("Temp",)))
    assert not rights._walked(Path("/c/Windows/Temp/x.exe"), False, read(("Temp",)))
    assert not rights._walked(program, False, lambda part: None if part.name == "Windows" else
                              read()(part))  # fmt: skip

    def theirs(part):
        return (SOMEONE if part.name == "System32" else ADMINS), system32()

    assert not rights._walked(program, False, theirs)
    asked = []
    rights._walked(program, False, read(asked=asked))
    parts = ["/c/Windows/System32/cmd.exe", "/c/Windows/System32", "/c/Windows", "/c", "/"]
    assert asked == [Path(part) for part in parts]


@pytest.mark.skipif(sys.platform != "win32", reason="Windows' own folders and who may change them")
def test_on_windows_its_temporary_folder_is_not_safe_and_its_command_line_is():
    import ctypes

    buffer = ctypes.create_unicode_buffer(512)
    length = ctypes.windll.kernel32.GetSystemWindowsDirectoryW(buffer, len(buffer))
    windows = Path(buffer.value[:length])  # (as the system names it, not SystemRoot)
    assert rights._administrators_only(windows / "System32" / "cmd.exe")
    assert rights._administrators_only(windows / "System32")
    assert not rights._administrators_only(windows / "Temp")
    assert rights._safe(windows / "System32" / "cmd.exe", True)
    assert not rights._safe(windows / "Temp", True)
    assert rights._security(windows / "no such folder of the tests") is None


# -- what the plugin host does at its start, and where it keeps its settings ----------------------


def test_redirection_trust_is_asked_for_only_with_the_rights_and_its_failure_stops_nothing():
    def never():
        raise AssertionError("not asked without the rights")

    assert rights._guarded(False, never) == "unasked"
    assert rights._guarded(True, lambda: None) == "refused"
    assert rights._guarded(True, lambda: 87) == 87  # (this Windows has none: said, and on)
    assert "error 87" in rights._note_of(87)
    assert rights._note_of("refused") is None and rights._note_of("unasked") is None
    if sys.platform != "win32":
        assert rights.trust_links() is None


@pytest.mark.skipif(sys.platform != "win32", reason="Windows' redirection trust")
def test_windows_turns_redirection_trust_on_where_it_has_it():
    import ctypes

    code = rights._trust_links()  # (the call itself, as at the host's start)
    kernel32 = ctypes.WinDLL("kernel32")
    kernel32.GetCurrentProcess.restype = ctypes.c_void_p
    policy = kernel32.GetProcessMitigationPolicy
    policy.argtypes = (ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t)
    flags = ctypes.c_uint32(0)
    # (ProcessRedirectionTrustPolicy; its flags, EnforceRedirectionTrust the first)
    read = policy(kernel32.GetCurrentProcess(), 16, ctypes.byref(flags), ctypes.sizeof(flags))
    if code is None:
        assert read and flags.value & 1, (read, flags.value)
    else:
        assert rights._note_of(code)


def test_as_root_through_sudo_the_settings_are_roots_own(monkeypatch, tmp_path):
    """The variables that name the user's folders are not taken as root that sudo, doas or
    pkexec started (sudo -E keeps the caller's): root's own folder, as plain sudo gives it."""
    from libre_panel import config

    monkeypatch.setattr(rights.sys, "platform", "linux")
    for name in ("SUDO_UID", "DOAS_USER", "PKEXEC_UID"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("LIBRE_PANEL_HOME", str(tmp_path / "theirs"))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "config"))
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setattr(rights, "own_home", lambda: tmp_path / "root")
    for euid in (1000, 0):
        monkeypatch.setattr(rights.os, "geteuid", lambda euid=euid: euid, raising=False)
        assert rights.home_believed()  # (root's own, a container's or a service's: as it says)
        assert config.config_dir() == tmp_path / "theirs"
    monkeypatch.setenv("SUDO_UID", "1000")  # (as root)
    assert not rights.home_believed()
    roots = tmp_path / "root" / ".config" / "libre-panel"
    assert config.config_dir() == config.usual_dir() == roots
    assert rights.home() == tmp_path / "root"
    monkeypatch.setattr(rights.os, "geteuid", lambda: 1000, raising=False)
    assert rights.home_believed()  # (sudo's variable, but no root: nothing to hold back)
    monkeypatch.setattr(rights.sys, "platform", "win32")
    monkeypatch.setattr(rights.os, "geteuid", lambda: 0, raising=False)
    assert rights.home_believed()  # (Windows: the same user's own folder, links not followed)


@pytest.mark.skipif(sys.platform == "win32", reason="owners and modes are POSIX'")
def test_as_root_a_place_is_safe_where_nobody_else_may_write_above_it(tmp_path):
    owners = (0, os.getuid())  # (the tests' own user stands in for root)
    folder = tmp_path / "bin"
    folder.mkdir(mode=0o755)
    tool = program(folder, "ffmpeg")
    assert rights._safe(tool, False, owners=owners)
    tool.chmod(0o777)  # anyone may change the program
    assert not rights._safe(tool, False, owners=owners)
    tool.chmod(0o755)
    folder.chmod(0o777)  # anyone may replace it
    assert not rights._safe(tool, False, owners=owners)
    folder.chmod(0o1777)  # unless the sticky bit keeps what is not theirs (as /tmp)
    assert rights._safe(tool, False, owners=owners)
    folder.chmod(0o755)
    assert not rights._safe(tool, False, owners=(os.getuid() + 1,))  # someone else's


def test_with_the_highest_rights_only_a_program_from_a_safe_place_is_found(
    tmp_path, monkeypatch, elevated
):
    unsafe = program(tmp_path / "user" / "bin", "lp-tool")
    monkeypatch.setenv("PATH", str(unsafe.parent))
    assert rights.which("lp-tool") is None
    safe = program(tmp_path / "safe" / "bin", "lp-tool")
    monkeypatch.setenv("PATH", os.pathsep.join([str(unsafe.parent), str(safe.parent)]))
    assert found(rights.which("lp-tool")) == found(str(safe))  # the first one that may be started


# -- who has the highest rights -------------------------------------------------------------------


real_elevated = rights.elevated  # (conftest.py replaces it for the tests; this is the real one)


def test_root_and_an_administrator_are_elevated(monkeypatch):
    monkeypatch.delenv("LP_TEST_RIGHTS", raising=False)
    monkeypatch.setattr(rights.sys, "platform", "linux")
    monkeypatch.setattr(rights.os, "geteuid", lambda: 0, raising=False)
    assert real_elevated() is True
    monkeypatch.setattr(rights.os, "geteuid", lambda: 1000, raising=False)
    assert real_elevated() is False
    monkeypatch.delattr(rights.os, "geteuid", raising=False)  # no such thing there
    assert real_elevated() is False

    monkeypatch.setattr(rights.sys, "platform", "win32")
    for answer in (True, False):
        monkeypatch.setattr(rights, "is_admin", lambda answer=answer: answer)
        assert real_elevated() is answer


def test_the_tests_rights_only_ever_hold_back_more(monkeypatch):
    """LP_TEST_RIGHTS, which the Rust app's tests give it and its plugin host inherits:
    "admin" is with the highest rights, whoever runs the tests. "user" does not take them
    away here: a variable of the user's environment must not turn off what is held back."""
    monkeypatch.setattr(rights.sys, "platform", "linux")
    for euid in (0, 1000):
        monkeypatch.setattr(rights.os, "geteuid", lambda euid=euid: euid, raising=False)
        monkeypatch.setenv("LP_TEST_RIGHTS", "admin")
        assert real_elevated() is True
        for told in ("user", "", "Admin"):
            monkeypatch.setenv("LP_TEST_RIGHTS", told)
            assert real_elevated() is (euid == 0), (told, euid)
    monkeypatch.setattr(rights.sys, "platform", "win32")
    monkeypatch.setattr(rights, "is_admin", lambda: True)
    monkeypatch.setenv("LP_TEST_RIGHTS", "user")
    assert real_elevated() is True


# -- the path judged is the path used -------------------------------------------------------------


def test_with_the_highest_rights_plugin_folders_are_read_where_the_folder_judged_lies(
    tmp_path, monkeypatch
):
    """The plugins folder is resolved before it is judged, and what is read and put on sys.path
    is that folder: a link switched after the check leads nowhere new. Without the rights the
    folder is read as it is written."""
    from libre_panel.plugins import loader

    real = tmp_path / "safe" / "plugins"
    plugin = real / "mine"
    plugin.mkdir(parents=True)
    (plugin / loader.PLUGIN_FILENAME).write_text(
        f'api = {loader.API_VERSION}\n[entry-points."libre_panel.sensors"]\nmine = "mine:Mine"\n',
        encoding="utf-8",
    )
    link = tmp_path / "plugins"
    try:
        link.symlink_to(real, target_is_directory=True)
    except OSError:
        pytest.skip("no symbolic links here")

    def folders(registry):
        return [found.folder for kind in registry.parts.values() for found in kind.values()
                if found.folder is not None]  # fmt: skip

    monkeypatch.setattr(rights, "safe_place", lambda path: "safe" in Path(path).resolve().parts)
    monkeypatch.setattr(rights, "elevated", lambda: True)
    assert folders(loader.discover(link)) == [plugin.resolve()]
    monkeypatch.setattr(rights, "elevated", lambda: False)
    assert folders(loader.discover(link)) == [link / "mine"]


# -- what only the tests and developers set -------------------------------------------------------

ROOT = Path(__file__).resolve().parent.parent

# The variables that name a program or its arguments, a library, a file or folder read as if it
# were the real thing or written to, or a place something is fetched from: read only through
# lp_rights' believed_var (rust/rights), which gives nothing where a program without the rights
# may have set them. ($S/work/sec2/variables.tsv sorts every variable the app reads.)
GATED = frozenset("""
    LIBRE_PANEL_PLUGIN_HOST LIBRE_PANEL_PLUGIN_HOST_ARGS CODEX_HOME LP_TEST_RIGHTS
    LP_LIBFREETYPE LP_LIBHARFBUZZ LP_LIBFRIBIDI LP_LIBWEBP LP_LIBWEBPDEMUX LP_LIBWEBPMUX LP_LIBJPEG
    LP_RELEASES_FILE LP_RELEASE_FILES_DIR LP_RUNNING_VERSION LP_INSTALL_KIND LP_INSTALL_SPAWN
    LP_TEST_AUTOSTART LP_TEST_BUS LP_ENGINE_LINK LP_ENGINE_PRESENT LP_ENGINE_OTHERS LP_ENGINE_ARGS
    LP_ENGINE_STAY_MS LP_ENGINE_MODEL LP_HOST_SCRIPT LP_DEMO_READINGS LP_HARDWARE LP_LINUX_ROOT
    LP_SETUP_ROOT LP_WEATHER_URL LP_OPENWEATHERMAP_URL LP_GEOCODING_URL LP_COMMUNITY_INDEX
""".split())  # fmt: skip


def _arguments(text: str, start: int) -> str:
    """The arguments of a call whose parenthesis opens before ``start``."""
    depth = 1
    for at in range(start, len(text)):
        depth += {"(": 1, ")": -1}.get(text[at], 0)
        if depth == 0:
            return text[start:at]
    return text[start:]


def read_directly(files: dict[str, str]) -> dict[str, set[str]]:
    """The variables each Rust file reads from the environment itself (std::env::var or
    var_os): named in the call, by a constant, or given to a closure or a function of the file
    that reads the one it is given."""
    constants = {name: value for text in files.values()
                 for name, value in re.findall(r'const (\w+): &str = "(\w+)";', text)}  # fmt: skip
    read: dict[str, set[str]] = {}
    for file, text in files.items():
        for call in re.finditer(r"env::var(?:_os)?\(\s*([\w:]+|\"\w+\")\s*\)", text):
            given = call.group(1)
            names: set[str] = set()
            if given.startswith('"'):
                names.add(given.strip('"'))
            elif given.split("::")[-1].isupper():
                names.add(constants.get(given.split("::")[-1], given))
            else:
                before = text[: call.start()]
                binding = rf"(?:let|fn) (\w+)\s*=?\s*[|(][^|)]*\b{given}\b"
                reader = list(re.finditer(binding, before))
                bound = list(re.finditer(rf"let {given} = ([^;]*);", before))
                if reader:
                    for use in re.finditer(rf"\b{reader[-1].group(1)}\(", text):
                        given_to = _arguments(text, use.end())
                        names |= set(re.findall(r'"([A-Z][A-Z0-9_]+)"', given_to))
                elif bound:
                    names |= set(re.findall(r'"(\w+)"', bound[-1].group(1)))
            read.setdefault(file, set()).update(names)
    return read


def test_what_only_the_tests_and_developers_set_is_read_through_the_gate():
    rust = [path for folder in ("rust", "engine") for path in (ROOT / folder).rglob("*.rs")
            if "target" not in path.parts and path.name not in ("build.rs", "winres.rs")
            and not path.is_relative_to(ROOT / "rust" / "rights")]  # fmt: skip
    files = {str(path.relative_to(ROOT)): path.read_text(encoding="utf-8") for path in rust}
    read = read_directly(files)
    # (the reading finds what is read past the gate: the user's own settings, and data)
    everything = set().union(*read.values())
    assert {"LIBRE_PANEL_HOME", "LIBRE_PANEL_ENGINE", "LP_TZDATA", "USERPROFILE"} <= everything
    past = {file: sorted(names & GATED) for file, names in read.items() if names & GATED}
    assert past == {}
    python = (ROOT / "src" / "libre_panel").rglob("*.py")
    asked = r"os\.environ(?:\.get)?[(\[]\s*\"(\w+)\""
    said = {name for path in python for name in re.findall(asked, path.read_text(encoding="utf-8"))}
    assert "LIBRE_PANEL_HOME" in said and not (said - {"LP_TEST_RIGHTS"}) & GATED


@pytest.mark.skipif(sys.platform == "win32", reason="Windows' junctions are at_start's question")
def test_with_the_highest_rights_config_toml_is_not_written_through_a_link_at_its_name(
    tmp_path, monkeypatch
):
    from libre_panel import config

    path, elsewhere = tmp_path / "config.toml", tmp_path / "elsewhere"
    elsewhere.write_text("kept", encoding="utf-8")
    (tmp_path / "config.toml.tmp").symlink_to(elsewhere)  # (laid by a program of the user's)
    monkeypatch.setattr(rights, "elevated", lambda: True)
    with pytest.raises(OSError):
        config._write(path, "[device]\n")
    assert elsewhere.read_text(encoding="utf-8") == "kept" and not path.exists()
    (tmp_path / "config.toml.tmp").unlink()
    config._write(path, "[device]\n")  # (where there is none, as always)
    assert path.read_text(encoding="utf-8") == "[device]\n"
    monkeypatch.setattr(rights, "elevated", lambda: False)  # (the user's own link: followed)
    (tmp_path / "config.toml.tmp").symlink_to(elsewhere)
    config._write(path, "[x]\n")
    assert path.read_text(encoding="utf-8") == "[x]\n"
