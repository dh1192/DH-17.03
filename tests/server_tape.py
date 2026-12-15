"""Snapshots of what the app's server answered the tests of test_rust_server.py, as last
recorded: to each request of a test, in their order, its status line, its headers and its
body, and what it wrote into its settings folder on the way. They were first the Python app's
server's answers (editor/server.py, until the Python app was removed, docs/RUST.md, R12 the
switch), and since then a test's are recorded anew from the Rust app's server where a change
is meant to be seen; the recorded side is still called the Python server here and in the code.
A test plays them where it asked editor/server.py: the Rust app's server is asked as before,
and it passes while what it answers is what was recorded.

What depends on the run is taken out of what is kept, and put back as the run has it: the
server's settings folder and the test's own (each a word in angle brackets, by the way the
path is spelled), the app's data folder and the user's own (where the AI agents' settings
are), the version that is built and the kernel's release (which a report names),
the ports of the servers a test starts on this computer, the length of a body that holds
such. A body or a file larger than WHOLE is kept as its digest. Where what the
Rust app's server answers is the kept answer but for those, the answer played is that very
one with the Python server's folder in place of its own, so that a test goes on reading it; where
it is another, the kept one is played as far as it was kept (a digest stays a digest), and the
test says what differs.

What the Python server wrote into a folder both servers share (``shares``) is kept whole, and
put there before the Rust app's server is asked, as when both were asked in turn.

A test that waits for a server's work asks the same again and again, as often as the work
takes: more often or less often than when the answers were kept. So a request asked once more
than was kept gets the last answer again, and answers kept for a request that is not asked again
are passed over.

A change meant to be seen (a new setting, a new text) is accepted by recording anew:
``LP_GOLDEN=record`` (as golden.py's) keeps what the Rust app's server answers now in place of
what was kept, on Linux, where CI runs these tests (its "answers" run does not take the tape,
which lives in the repository): the answers of the tests that run and pass are written anew,
each test's in its own file of tests/golden/given/test_rust_server/ (a request and its answer
a line), the other tests' stay.
Of what the Python server wrote into its folder, a file the Rust app's server wrote as well is
kept as it wrote it (the update check's updates.json, which says what a candidate sees and a
release does not); the rest stays as it was kept."""

from __future__ import annotations

import base64
import hashlib
import json
import os
import re
import shutil
from pathlib import Path
from typing import Any
from urllib.parse import quote

Answer = tuple[str, dict[str, str], bytes]
WHOLE = 4096
RECORDING = os.environ.get("LP_GOLDEN") == "record"
# a port a server of this computer was given for the run (32768 and above: one a test names
# itself, as 8765, is told as it is), after the computer's name or as a number called "port"
PORT = re.compile(
    rb"((?:127\.0\.0\.1|localhost)(?::|%3A)|\\?\"port\\?\": )"
    rb"(3276[89]|327[7-9]\d|32[89]\d\d|3[3-9]\d{3}|[45]\d{4}|6[0-4]\d{3}|65[0-4]\d\d|655[0-2]\d|6553[0-5])"
    rb"(?!\d)"
)


class Places:
    """What depends on the run in what a server says and writes: its settings folder ``home``,
    the test's folder ``tmp``, the app's data folder and the user's, the version and the
    kernel's release."""

    def __init__(self, home: Path, tmp: Path) -> None:
        import platform

        from libre_panel import __version__  # (the version that is built: pyproject.toml's)
        from libre_panel.datadir import DATA  # (where the checkout is)

        # (what a report names of the program and of the computer; a release as short as
        # Windows' "11" is no word to look for)
        found = [(text.encode("utf-8"), f"<{word}>".encode())
                 for word, text in (("version", __version__), ("kernel", platform.release()))
                 if len(text) > 4 and "." in text]  # fmt: skip
        places = (("home", home), ("tmp", tmp), ("data", DATA), ("user", Path.home()))
        for word, path in places:
            text, seen = str(path), set()
            spellings = {"": text, "/": text.replace("\\", "/"), "j": json.dumps(text)[1:-1],
                         "q": quote(text), "Q": quote(text, safe="")}  # fmt: skip
            for kind, spelled in spellings.items():
                if spelled not in seen:
                    seen.add(spelled)
                    found.append((spelled.encode("utf-8"), f"<{word}{kind}>".encode()))
        self.spelled = sorted(found, key=lambda pair: -len(pair[0]))

    def plain(self, data: bytes, ports: bool = True) -> bytes:
        """``data`` without the places (and without the ports of this computer's servers)."""
        for spelled, word in self.spelled:
            data = data.replace(spelled, word)
        return PORT.sub(rb"\1<port>", data) if ports else data

    def filled(self, data: bytes, mine: bytes = b"") -> bytes:
        """Plain ``data`` with the places of this run. The ports it held are not kept: they
        become those of the Rust app's own answer ``mine``, one for one, where it holds as
        many (the port of a server of the test's is the same for both, and a server's own is
        told apart by no test), else a number as long as a port."""
        for spelled, word in self.spelled:
            data = data.replace(word, spelled)
        if b"<port>" in data:
            ports = [found.group(2) for found in PORT.finditer(mine)]
            if len(ports) != data.count(b"<port>"):
                ports = []
            for port in ports or [b"50000"] * data.count(b"<port>"):
                data = data.replace(b"<port>", port, 1)
        return data


def kept(data: bytes, whole: bool = False) -> Any:
    """Plain bytes as they are kept: text as it is, other bytes in base64, much of either as
    its digest (but ``whole``)."""
    if len(data) > WHOLE and not whole:
        return {"sha256": hashlib.sha256(data).hexdigest()[:16], "bytes": len(data)}
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError:
        return {"base64": base64.b64encode(data).decode("ascii")}


def _same(form: Any, data: bytes) -> bool:
    """Whether plain ``data`` is what was kept as ``form``."""
    return kept(data, whole=isinstance(form, str) or "base64" in form) == form


def kept_size(body: bytes) -> int:
    """How large a played body was: itself, or as its digest says where only that was kept."""
    found = re.fullmatch(rb"<kept: (\d+) bytes, sha256 [0-9a-f]+>", body)
    return int(found.group(1)) if found else len(body)


def _bytes(form: Any) -> bytes:
    if isinstance(form, str):
        return form.encode("utf-8")
    if "base64" in form:
        return base64.b64decode(form["base64"])
    return f"<kept: {form['bytes']} bytes, sha256 {form['sha256']}>".encode()


def asked(places: Places, request: str | bytes, done: bool, left: bool) -> str:
    """A request as an answer is kept under: its digest, without the places."""
    text = request if isinstance(request, bytes) else request.encode("utf-8")
    flags = b"" if done and not left else f" done={done} left={left}".encode()
    return hashlib.sha256(places.plain(text) + flags).hexdigest()[:12]


def entry(places: Places, request: str | bytes, done: bool, left: bool, answer: Answer,
          whole: bool = False) -> dict[str, Any]:  # fmt: skip
    """An answer of the Python app's server as it is kept; ``whole``: its body however large
    (one the Rust app's answer is not: a picture a level apart here and there, readings of the
    moment, which a test looks into)."""
    status, headers, body = answer
    plain = {}
    for name, value in headers.items():
        if name.lower() == "content-length" and value == str(len(body)):
            plain[name] = "<len>"
        else:
            plain[name] = places.plain(value.encode("latin-1")).decode("latin-1")
    return {"asked": asked(places, request, done, left), "status": status, "headers": plain,
            "body": kept(places.plain(body), whole)}  # fmt: skip


def tree(home: Path) -> dict[str, tuple[int, int] | None]:
    """The files of a settings folder, each with its size and when it was written, and its
    folders (their names end in "/")."""
    found: dict[str, tuple[int, int] | None] = {}
    for path in sorted(home.rglob("*")):
        name = path.relative_to(home).as_posix()
        try:
            if path.is_dir():
                found[name + "/"] = None
            else:
                stat = path.stat()
                found[name] = (stat.st_size, stat.st_mtime_ns)
        except OSError:  # (gone since it was listed)
            continue
    return found


class Played:
    """The kept answers of a test (``entries``), played to its requests in their order; the
    Python server's settings folder (``homes[0]``) becomes what it was after each."""

    def __init__(self, entries: list[dict[str, Any]], homes: list[Path], tmp: Path) -> None:
        self.entries, self.homes, self.tmp, self.at = entries, homes, tmp, 0
        self.theirs, self.ours = Places(homes[0], tmp), Places(homes[1], tmp)
        self.last: dict[str, Any] | None = None
        self.again = False
        self.request: tuple[str | bytes, bool, bool] | None = None

    def shares(self, folder: Path) -> None:
        """A folder both servers write into (the pictures a person keeps): what the Python
        server wrote there is put there before the Rust app's is asked, as it was then."""

    def _lay_shared(self, changes: dict[str, Any] | None) -> None:
        """What the Python server wrote into a folder it shares, by the files' places in the
        test's folder."""
        for name, form in (changes or {}).items():
            target = self.tmp / name
            if form is None:
                if target.is_dir():
                    shutil.rmtree(target, ignore_errors=True)
                else:
                    target.unlink(missing_ok=True)
            elif name.endswith("/"):
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(self.theirs.filled(_bytes(form)))

    def _as_theirs(self, form: Any, mine: bytes | None, now: bytes | None = None) -> bytes | None:
        """What was kept as ``form``, as the Python server had it in this run: made of what the
        Rust app's has (``mine``) where that is the same; None where it is there already
        (``now``). Of a file kept as its digest that neither is (a database another SQLite
        wrote, on another computer), the Rust app's stands in for it, else the one there."""
        if mine is not None and _same(form, self.ours.plain(mine)):
            return self.theirs.filled(self.ours.plain(mine, ports=False))
        if now is not None and _same(form, self.theirs.plain(now)):
            return None
        if isinstance(form, dict) and "sha256" in form and (mine is not None or now is not None):
            return None if mine is None else self.theirs.filled(self.ours.plain(mine, ports=False))
        return self.theirs.filled(_bytes(form), mine or b"")

    def _lay(self, changes: dict[str, Any] | None) -> None:
        """What the Python server's folder became, by its files: each as it was kept, or gone."""
        for name, form in (changes or {}).items():
            target, mine = self.homes[0] / name, self.homes[1] / name
            if form is None:
                if target.is_dir():
                    shutil.rmtree(target, ignore_errors=True)
                else:
                    target.unlink(missing_ok=True)
            elif name.endswith("/"):
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                made = self._as_theirs(
                    form,
                    mine.read_bytes() if mine.is_file() else None,
                    target.read_bytes() if target.is_file() else None,
                )
                if made is not None:
                    target.write_bytes(made)

    def before(self, request: str | bytes, done: bool, left: bool) -> None:
        """The request that is asked next: the kept answer it gets is found."""
        self.request = (request, done, left)
        digest, at, last = asked(self.theirs, request, done, left), self.at, self.last
        if at < len(self.entries) and self.entries[at]["asked"] == digest:
            pass
        elif last is not None and last["asked"] == digest:
            self.again = True  # (asked once more than when the answers were kept)
            return
        else:
            while (last is not None and at < len(self.entries)
                   and self.entries[at]["asked"] == last["asked"]):  # fmt: skip
                self._lay(self.entries[at].get("before"))
                self._lay_shared(self.entries[at].get("shared"))
                self._lay(self.entries[at].get("home"))
                at += 1
            assert at < len(self.entries), f"more is asked than was kept: {request[:300]!r}"
            assert self.entries[at]["asked"] == digest, (
                f"request {at} is another than when the answers were kept: {request[:300]!r}"
            )
        self.at, self.last, self.again = at + 1, self.entries[at], False
        self._lay(self.last.get("before"))
        self._lay_shared(self.last.get("shared"))

    def answer(self, ours: Answer) -> Answer:
        """The Python server's answer to the request, with the Rust app's at hand (recording:
        the Rust app's, kept in its place)."""
        assert self.last is not None and self.request is not None
        if RECORDING:
            body = self.last["body"]
            whole = isinstance(body, str) or "base64" in body
            now = entry(self.ours, *self.request, ours, whole=whole)
            self.last.update(status=now["status"], headers=now["headers"], body=now["body"])
            for name, form in (self.last.get("home") or {}).items():
                mine = self.homes[1] / name
                if form is not None and not name.endswith("/") and mine.is_file():
                    whole = isinstance(form, str) or "base64" in form
                    self.last["home"][name] = kept(self.ours.plain(mine.read_bytes()), whole)
        made = played(self.last, self.theirs, self.ours, ours)
        if not self.again:
            self._lay(self.last.get("home"))
        return made

    def left(self) -> int:
        """How many kept answers were not asked for (but those to a request asked again and
        again)."""
        rest = self.entries[self.at :]
        if self.last is not None:
            while rest and rest[0]["asked"] == self.last["asked"]:
                rest = rest[1:]
        return len(rest)


def played(made: dict[str, Any], theirs: Places, ours: Places, mine: Answer) -> Answer:
    """A kept answer as the Python server gave it in this run, with the Rust app's at hand."""

    def as_theirs(form: Any, own: bytes | None) -> bytes:
        if own is not None and _same(form, ours.plain(own)):
            return theirs.filled(ours.plain(own, ports=False))
        return theirs.filled(_bytes(form), own or b"")

    body = as_theirs(made["body"], mine[2])
    headers = {}
    for name, value in made["headers"].items():
        if value == "<len>":
            headers[name] = str(len(body))
        else:
            own = mine[1].get(name, "").encode("latin-1")
            if ours.plain(own).decode("latin-1") == value:
                said = theirs.filled(ours.plain(own, ports=False))
            else:
                said = theirs.filled(value.encode("latin-1"), own)
            headers[name] = said.decode("latin-1")
    return made["status"], headers, body


def kept_text(told: dict[str, Any]) -> str:
    """What was kept of a test (its answers, and what else the Python app told it) as its file
    has it: by name, each time it was told on a line of its own, and of a tape of answers (the
    "answers" of a server, a list of tables) an answer a line, so that an answer that changes
    is a line that changes, and the same told is the same text."""

    def lines(items: list[Any], each: Any) -> str:
        return "[\n" + ",\n".join(each(item) for item in items) + "\n]" if items else "[]"

    def one(item: Any) -> str:
        if isinstance(item, list) and item and all(isinstance(i, dict) for i in item):
            return lines(item, one)
        return json.dumps(item, ensure_ascii=False)

    parts = [f"{json.dumps(what, ensure_ascii=False)}: "
             + (lines(tape, one) if isinstance(tape, list) else one(tape))
             for what, tape in sorted(told.items())]  # fmt: skip
    return "{\n" + ",\n".join(parts) + "\n}\n"


def keep(told: dict[str, Any], path: Path) -> None:
    """What was kept of a test ``told`` (recorded anew: RECORDING) written back to ``path``, its
    own file in given/test_rust_server/; not written where it is the same."""
    text = kept_text(told)
    if not path.is_file() or path.read_text(encoding="utf-8") != text:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
