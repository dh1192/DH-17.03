"""tools/community_theme.py: a "Share a theme" issue made into an entry of the community's list,
checked where nothing can be written, then added as data."""

import hashlib
import io
import json
import os
import re
import zipfile
from pathlib import Path

import pytest
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
URL = "https://github.com/user-attachments/files/12345/glow.zip"


def listed(tool, index: bytes) -> list[dict]:
    """The entries of a list the app reads (`libre-panel share entry` counts them), each with
    its id (its folder)."""
    entries = json.loads(index)["themes"]
    assert tool._readable(json.loads(index)) == len(entries)  # (as the app reads it)
    return [{**entry, "id": entry["zip"].split("/")[0]} for entry in entries]


@pytest.fixture(scope="module")
def tool():
    from rust_check import find

    check = find()
    program = check and check.with_name("libre-panel.exe" if os.name == "nt" else "libre-panel")
    if not os.environ.get("LIBRE_PANEL_PROGRAM") and not (program and program.is_file()):
        pytest.skip("needs the libre-panel program (rust/ built)")
    with pytest.MonkeyPatch.context() as patch:
        if not os.environ.get("LIBRE_PANEL_PROGRAM"):
            patch.setenv("LIBRE_PANEL_PROGRAM", str(program))
        # (the themes and fonts of this checkout, wherever the program was built)
        patch.setenv("LIBRE_PANEL_DATA", os.environ.get("LIBRE_PANEL_DATA") or str(ROOT / "data"))
        patch.syspath_prepend(str(ROOT / "tools"))
        import community_theme

        yield community_theme


WHEN = (2026, 1, 1, 12, 0, 0)


def theme_zip(name="Glow", width=480, height=320) -> bytes:
    buffer = io.BytesIO()
    picture = io.BytesIO()
    Image.new("RGB", (8, 8), "#22d3ee").save(picture, "PNG")
    theme = {"format": "libre-panel-theme/1", "name": name, "author": "In the theme",
             "display": {"model": "custom", "width": width, "height": height},
             "background": {"color": "#000000", "image": "assets/back.png"},
             "widgets": [{"type": "module", "id": "clock", "module": "clock",
                          "col": 0, "row": 0, "cols": 2, "rows": 1}]}  # fmt: skip
    with zipfile.ZipFile(buffer, "w") as archive:  # (at a fixed time: the same bytes each call)
        archive.writestr(zipfile.ZipInfo("glow/theme.json", WHEN), json.dumps(theme))
        archive.writestr(zipfile.ZipInfo("glow/assets/back.png", WHEN), picture.getvalue())
    return buffer.getvalue()


def issue(name="Glow", author="", description="Soft light around the time.", theme=None,
          consent=True, replaces="") -> str:  # fmt: skip
    """An issue as GitHub writes the form's answers."""
    theme = f"[glow.zip]({URL})" if theme is None else theme
    return "\n".join([
        "### Name", "", name or "_No response_", "",
        "### Replaces", "", replaces or "_No response_", "",
        "### Made by", "", author or "_No response_", "",
        "### What it shows", "", description or "_No response_", "",
        "### The theme", "", theme, "",
        "### Panels you tried it on", "", "Turing 3.5\"", "",
        "### Sharing", "", f"- [{'X' if consent else ' '}] Every picture and font may be shared",
    ])  # fmt: skip


def a_list(root: Path) -> Path:
    (root / "community/themes").mkdir(parents=True)
    (root / "community/themes/index.json").write_text(
        json.dumps({"format": "libre-panel-community/1", "themes": []}), encoding="utf-8"
    )
    return root


def test_the_form_s_answers_and_its_attachment_are_read(tool):
    answers = tool.fields(issue(author=""))
    assert answers["name"] == "Glow" and answers["author"] == ""
    assert answers["description"] == "Soft light around the time." and "[X]" in answers["consent"]
    assert tool.attachment(answers["theme"]) == URL
    with pytest.raises(tool.Refused, match="no .zip"):
        tool.attachment("a picture: https://example.com/glow.zip")
    with pytest.raises(tool.Refused, match="more than one"):
        tool.attachment(f"{URL} https://github.com/user-attachments/files/9/other.zip")
    # only GitHub's attachments and where they lead, over https
    assert tool._allowed(URL) and tool._allowed("https://objects.githubusercontent.com/x")
    assert tool._allowed("https://github-production-user-asset-6210df.s3.amazonaws.com/1")
    assert not tool._allowed("https://example.com/glow.zip")
    assert not tool._allowed("http://github.com/user-attachments/files/1/a.zip")
    assert not tool._allowed("https://evil.s3.amazonaws.com/glow.zip")


def test_a_shared_theme_is_checked_drawn_and_described(tool, tmp_path):
    data = theme_zip()
    asked = []
    checked = tool.check(issue(), "someone", tmp_path / "checked",
                         get=lambda url, limit: asked.append(url) or data)  # fmt: skip
    assert asked == [URL]
    assert checked["name"] == "Glow" and checked["author"] == "In the theme"  # (the theme's)
    shared = (tmp_path / "checked/theme.zip").read_bytes()
    assert checked["sizes"] == ["480x320"]
    assert checked["sha256"] == hashlib.sha256(shared).hexdigest()
    picture = Image.open(tmp_path / "checked/preview.png")
    assert picture.size == (480, 320) and picture.format == "PNG"
    long = "word " * 120
    checked = tool.check(issue(author="Me", description=long), "someone", tmp_path / "again",
                         get=lambda url, limit: data)  # fmt: skip
    assert checked["author"] == "Me, after In the theme" and len(checked["description"]) <= 400
    assert checked["description"].endswith("…") and checked["cut"] == ["description"]
    # a picture pasted under a heading is no part of the answer (#27)
    shot = '<img width="1323" height="867" alt="Image" src="https://github.com/a.png" />'
    checked = tool.check(issue(author=f"Me\n\n{shot}", description="Glow ![x](https://a/b.png)"),
                         "someone", tmp_path / "pasted", get=lambda url, limit: data)  # fmt: skip
    assert checked["author"] == "Me, after In the theme" and checked["description"] == "Glow"


def test_a_shared_theme_is_installed_under_the_name_and_maker_its_entry_shows(tool, tmp_path):
    """A theme made from another one (here a copy of a built-in theme, renamed in the editor):
    the zip in the list carries the form's name, maker and description, its first maker kept
    as whom it is after; every other file as it was."""
    data = theme_zip("Libre Default (mine)")
    checked = tool.check(issue(name="All in", author="Varulf", description="All at a glance."),
                         "someone", tmp_path / "checked", get=lambda url, limit: data)  # fmt: skip
    assert checked["name"] == "All in" and checked["author"] == "Varulf, after In the theme"
    shared = (tmp_path / "checked/theme.zip").read_bytes()
    assert tool.inspect_shared(shared)["name"] == "All in"
    with zipfile.ZipFile(io.BytesIO(shared)) as archive, zipfile.ZipFile(io.BytesIO(data)) as was:
        assert archive.namelist() == was.namelist()
        theme = json.loads(archive.read("glow/theme.json"))
        assert theme["author"] == "Varulf, after In the theme"
        assert theme["description"] == "All at a glance." and theme["widgets"]
        assert archive.read("glow/assets/back.png") == was.read("glow/assets/back.png")
        assert archive.getinfo("glow/theme.json").date_time == WHEN
    # the maker the form names is the theme's already, or the form names none: as it is
    assert tool._maker("In the theme", "In the theme") == "In the theme"
    # the same maker, written otherwise (#34)
    assert tool._maker("Varulfen 3D Designs", "Varulfen-3D-Designs") == "Varulfen 3D Designs"
    assert tool._maker("", "In the theme") == "In the theme" and tool._maker("Me", "") == "Me"


def test_a_theme_s_picture_beside_the_list_is_not_kept_out_of_git():
    """The list's pictures (community/themes/<id>/preview.png) go into the pull request."""
    import subprocess

    found = subprocess.run(["git", "check-ignore", "-q", "community/themes/glow/preview.png"],
                           cwd=ROOT, check=False)  # fmt: skip
    assert found.returncode == 1  # (0: ignored)


def test_what_keeps_a_theme_out_is_said(tool, tmp_path):
    with pytest.raises(tool.Refused, match="tick"):
        tool.check(issue(consent=False), "someone", tmp_path, get=lambda url, limit: b"")
    with pytest.raises(tool.Refused, match="cannot take this theme"):
        tool.check(issue(), "someone", tmp_path, get=lambda url, limit: b"no zip")
    # on the command line: the reason left for the next job, which says it on the issue
    (tmp_path / "issue.md").write_text(issue(theme="nothing attached"), encoding="utf-8")
    assert tool.main(["check", "--issue", str(tmp_path / "issue.md"), "--login", "someone",
                      "--out", str(tmp_path / "out")]) == 0  # fmt: skip
    assert "no .zip" in (tmp_path / "out/refused.md").read_text(encoding="utf-8")
    code = tool.main(["add", "--checked", str(tmp_path / "out"), "--number", "7",
                      "--root", str(a_list(tmp_path / "repo")), "--pull-request",
                      str(tmp_path / "pr.md"), "--refusal", str(tmp_path / "say.md")])  # fmt: skip
    assert code == 2 and "Edit the issue" in (tmp_path / "say.md").read_text(encoding="utf-8")


def test_a_checked_theme_goes_beside_the_list_under_a_name_of_its_own(tool, tmp_path):
    root = a_list(tmp_path / "repo")
    checked = tmp_path / "checked"
    tool.check(issue(), "someone", checked, get=lambda url, limit: theme_zip())
    entry = tool.add(checked, 12, root)
    assert entry["id"] == "glow" and entry["zip"] == "glow/glow.zip"
    index = (root / "community/themes/index.json").read_bytes()
    assert [e["id"] for e in listed(tool, index)] == ["glow"]  # as the app reads it
    assert (root / "community/themes/glow/glow.zip").read_bytes() == (
        checked / "theme.zip"
    ).read_bytes()
    assert (root / "community/themes/glow/preview.png").read_bytes()[:4] == b"\x89PNG"
    assert tool.add(checked, 13, root)["id"] == "glow-2"  # the name is taken: beside it
    tool.check(issue(name="Lumen"), "someone", tmp_path / "lumen",
               get=lambda url, limit: theme_zip("Lumen"))  # fmt: skip
    assert tool.add(tmp_path / "lumen", 14, root)["id"] == "lumen-2"  # not over a built-in one
    text = tool.pull_request_text(entry, 12)
    assert "Closes #12" in text and "480 × 320" in text and "community/theme-12" in text
    assert "Rebase and merge" in text  # (the commit stays the maker's)
    # what the first job left is data: a zip that is not the one its entry names stays out
    (checked / "theme.zip").write_bytes(theme_zip("Other"))
    with pytest.raises(tool.Refused, match="not the one"):
        tool.add(checked, 15, root)


def test_a_new_version_of_a_listed_theme_takes_its_place(tool, tmp_path):
    """*Replaces* names a listed theme (as the list shows its name, or by its id): the new
    version goes into that one's folder and its entry, where it was in the list, and the pull
    request says which one it replaces and to make sure it is theirs to replace. A name the list
    does not have keeps it out, said in words; without *Replaces* it is a theme of its own."""
    root = a_list(tmp_path / "repo")
    for n, name in enumerate(("Glow", "Dusk")):
        tool.check(issue(name=name), "maker", tmp_path / name,
                   get=lambda url, limit, name=name: theme_zip(name))  # fmt: skip
        tool.add(tmp_path / name, 20 + n, root)
    (root / "community/themes/glow/notes.txt").write_text("of the version before", "utf-8")
    newer = tmp_path / "newer"
    checked = tool.check(issue(name="Glow 2", replaces="  glow  "), "maker", newer,
                         get=lambda url, limit: theme_zip("Glow 2", 1920, 480))  # fmt: skip
    assert checked["replaces"] == "glow"
    entry = tool.add(newer, 22, root)
    assert entry["id"] == "glow" and entry["zip"] == "glow/glow.zip"
    assert entry["replaced"] == {"name": "Glow", "author": "In the theme", "sizes": ["480x320"]}
    entries = listed(tool, (root / "community/themes/index.json").read_bytes())
    assert [(e["id"], e["name"]) for e in entries] == [("glow", "Glow 2"), ("dusk", "Dusk")]
    assert entries[0]["sha256"] == hashlib.sha256((newer / "theme.zip").read_bytes()).hexdigest()
    folder = root / "community/themes/glow"
    assert sorted(p.name for p in folder.iterdir()) == ["glow.zip", "preview.png"]
    assert (folder / "glow.zip").read_bytes() == (newer / "theme.zip").read_bytes()
    text = tool.pull_request_text(entry, 22)
    assert text.startswith("A new version of the community theme **Glow** by In the theme")
    assert "1920 × 480" in text and "480 × 320" in text and "Closes #22" in text
    assert "make sure it is theirs to replace" in text
    assert "git log -- community/themes/glow" in text
    # by the name the list shows (any case and spaces), and the command line names it so
    tool.check(issue(name="Dusk", replaces="DUSK"), "maker", tmp_path / "dusk2",
               get=lambda url, limit: theme_zip("Dusk"))  # fmt: skip
    out = tmp_path / "out"
    out.mkdir()
    pr, refusal = out / "pr.md", out / "refusal.md"
    code = tool.main(["add", "--checked", str(tmp_path / "dusk2"), "--number", "23", "--root",
                      str(root), "--pull-request", str(pr), "--refusal", str(refusal)])  # fmt: skip
    assert code == 0 and not refusal.exists()
    assert pr.read_text("utf-8").startswith("A new version of the community theme **Dusk**")
    assert len(listed(tool, (root / "community/themes/index.json").read_bytes())) == 2
    # a name the list does not have: kept out, and nothing changed
    before = (root / "community/themes/index.json").read_bytes()
    tool.check(issue(name="Noon", replaces="Midday"), "maker", tmp_path / "noon",
               get=lambda url, limit: theme_zip("Noon"))  # fmt: skip
    with pytest.raises(tool.Refused, match="No theme called “Midday”"):
        tool.add(tmp_path / "noon", 24, root)
    assert (root / "community/themes/index.json").read_bytes() == before
    assert not (root / "community/themes/noon").exists()


def test_the_form_and_the_workflow_fit_the_tool(tool):
    form = (ROOT / ".github/ISSUE_TEMPLATE/share_theme.yml").read_text(encoding="utf-8")
    labels = re.findall(r"^      label: (.+)$", form, flags=re.MULTILINE)
    assert labels == list(tool.FORM_FIELDS)  # the headings the tool reads
    flow = (ROOT / ".github/workflows/community-theme.yml").read_text(encoding="utf-8")
    check, add = flow.split("\n  add:\n")
    again, check = check.split("\n  check:\n")
    again, program = again.split("\n  program:\n")
    # Libre Panel is built from main in a job that sees nothing of the issue and may write
    # nothing; both jobs after it take that program, never one the issue's job made
    assert "permissions:\n      contents: read\n    outputs:" in program
    assert "issue" not in program.split("steps:")[1] and ": write" not in program
    assert "persist-credentials: false" in program
    assert "cargo build --release --locked -p libre-panel" in program
    assert "needs: program" in check and "needs: [program, check]" in add
    assert "upload-artifact" not in add and "name: program" in check and "name: program" in add
    # what comes from the issue is looked into without rights; the job that writes adds data
    assert "permissions:\n      contents: read\n      issues: read\n    steps:" in check
    assert ": write" not in check
    assert "community_theme.py check" in check and "community_theme.py check" not in add
    # a theme merged into the list leaves the others' pull requests in conflict: when the list
    # changes on main they are made anew, each by a run of this workflow for its issue, which
    # reads the issue as it is then (and says nothing on it again)
    assert 'paths: ["community/themes/index.json"]' in again
    assert (
        "permissions:\n      actions: write\n      issues: read\n      pull-requests: read\n"
        in again
    )
    assert 'gh workflow run community-theme.yml --ref main -f issue="$number"' in again
    assert "checkout" not in again.split("\njobs:\n")[1]  # (it reads no file of the repository)
    assert "NUMBER: ${{ inputs.issue }}" in check
    assert "NUMBER: ${{ github.event.issue.number || inputs.issue }}" in add
    assert "contents: write" in add
    # the issue's text reaches the steps only through the environment, never the script itself
    runs = re.findall(r"run: \|\n((?:          .*\n?)+)", flow)
    assert runs and not any("${{" in run for run in runs)
    # the one who opened the issue is the commit's author, by their noreply address
    assert "LOGIN: ${{ github.event.issue.user.login }}" in add
    assert "USER_ID: ${{ github.event.issue.user.id }}" in add
    assert '--author "$LOGIN <$USER_ID+$LOGIN@users.noreply.github.com>"' in add
