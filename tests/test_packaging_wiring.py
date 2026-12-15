"""The release build carries ffmpeg, PresentMon and PawnIO's installer, and proves it on each
system. CI is the only place that builds the downloads, so these keep the pieces joined: the
fetch comes before the build, the checks run on the built folder, on what the setup installed
and on the AppImage's files, and every place agrees on what the folder is called."""

import importlib.util
import os
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

from libre_panel import bundled

ROOT = Path(__file__).resolve().parent.parent
PACKAGING = ROOT / "packaging"


def read(*parts):
    return ROOT.joinpath(*parts).read_text(encoding="utf-8")


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def job(workflow, name):
    """The text of one job of a workflow; where it takes another job's steps (a YAML alias,
    `steps: *name`), with those steps as the job with the anchor holds them."""
    start = workflow.index(f"\n  {name}:\n") + 1
    found = re.search(r"\n  [a-z][a-z0-9-]*:\n", workflow[start + 1 :])
    text = workflow[start : start + 1 + found.start()] if found else workflow[start:]
    alias = re.search(r"^    steps: \*([\w-]+)$", text, re.M)
    if alias:
        anchor = workflow.index(f"\n    steps: &{alias[1]}\n")
        found = re.search(r"\n  [a-z][a-z0-9-]*:\n", workflow[anchor + 1 :])
        text += workflow[anchor : anchor + 1 + found.start()] if found else workflow[anchor:]
    return text


def test_the_release_fetches_before_it_builds_and_checks_the_built_folder():
    """The release's downloads are those CI builds and tries (its jobs `try` and `appimage`):
    release.yml calls ci.yml, and publishes only once all of it passed."""
    release = read(".github", "workflows", "release.yml")
    assert "uses: ./.github/workflows/ci.yml" in job(release, "app")
    assert "needs: [test, app]" in job(release, "github-release")
    ci = read(".github", "workflows", "ci.yml")
    assert "\n  workflow_call:\n" in ci[: ci.index("\njobs:")]
    rust = job(ci, "rust-windows")
    # (Windows: the tools fetched before the folder is made, which carries them)
    fetch = rust.index('python packaging/fetch_tools.py "$RUNNER_TEMP/tools"')
    folder = rust.index("- name: libre-panel to try on a PC (Windows)")
    assert fetch < folder and 'cp -r "$RUNNER_TEMP/tools/." libre-panel-rust/tools/' in rust
    tried = job(ci, "try")
    assert "test -f libre-panel-rust/tools/ffmpeg.exe" in tried
    assert tried.index("ISCC.exe") < tried.index("test_installer.py --rust")
    appimage = job(ci, "appimage")
    fetch = appimage.index('python packaging/fetch_tools.py "$RUNNER_TEMP/tools"')
    build = appimage.index("packaging/linux/build_appimage.sh")
    check = appimage.index("RUST=1 packaging/linux/test_appimage.sh")
    assert fetch < build < check
    # for both systems: neither step is held back by an ``if:``
    before = appimage[appimage.rindex("- name:", 0, fetch) : fetch]
    assert "if:" not in before
    assert "if:" not in appimage[appimage.rindex("- name:", 0, check) : check]


def test_a_tag_whose_release_is_published_with_its_files_leaves_them_as_they_are():
    """Publishing a draft this workflow made makes its tag, and the tag starts release.yml:
    where the tag's release is published with its files (SHA256SUMS among them), the run
    builds and uploads nothing, so the files and their sums stay as people downloaded them
    (0.9.7's were built anew and put in place of the published ones 50 minutes after)."""
    release = read(".github", "workflows", "release.yml")
    test = job(release, "test")
    assert "published: ${{ steps.published.outputs.published }}" in test
    step = test[test.index("- name: A release published with its files keeps them") :]
    assert "id: published" in step and "if: startsWith(github.ref, 'refs/tags/v')" in step
    assert "select(.isDraft == false) | .assets[].name" in step
    assert "grep -qx SHA256SUMS" in step and 'echo "published=true" >> "$GITHUB_OUTPUT"' in step
    assert "needs.test.outputs.published != 'true'" in job(release, "app")
    assert "needs.test.outputs.published != 'true'" in job(release, "github-release")


def test_a_release_builds_from_the_sources_alone_with_nothing_a_run_before_kept():
    """The DLLs and the compiled Rust dependencies go into the downloads, and nothing pins what
    a run before kept of them (where fetch_tools.py holds a kept file to its SHA-256): a
    release's run of ci.yml ("fresh", which release.yml passes) restores and saves neither
    cache, and builds both. Elsewhere inputs.fresh is not there, which reads as false."""
    release = read(".github", "workflows", "release.yml")
    assert "uses: ./.github/workflows/ci.yml\n" in job(release, "app")
    assert re.search(r"\n    with:\n      fresh: true\n", job(release, "app"))
    ci = read(".github", "workflows", "ci.yml")
    head = ci[: ci.index("\njobs:")]
    called = head[head.index("\n  workflow_call:\n") :]
    assert "\n    inputs:\n      fresh:\n" in called
    fresh = called[called.index("      fresh:\n") :]
    assert "        type: boolean\n        default: false\n" in fresh
    names = re.findall(r"^  ([a-z][a-z0-9-]*):\n", ci[ci.index("\njobs:") :], re.M)
    for name in names:
        for step in job(ci, name).split("\n      - "):
            cached = re.search(r"uses: actions/cache/(restore|save)@v5", step)
            if cached and ("rust/target/" in step or "/libs-built\n" in step):
                condition = re.search(r"^        if: (.+)$", step, re.M)
                assert condition and "!inputs.fresh" in condition[1], (name, step)
            if "  python tools/ci_deps.py" in step or "run: python packaging/windows/b" in step:
                condition = re.search(r"^        if: (.+)$", step, re.M)[1]
                assert "inputs.fresh" in condition, (name, step)
    # (the build runs where "fresh" is set, whatever a restore it skipped would have said)
    for step in job(ci, "rust-windows").split("\n      - "):
        if "run: python packaging/windows/build_libs.py" in step:
            assert "(inputs.fresh || steps.libs-built.outputs.cache-hit != 'true')" in step


def test_the_setup_and_the_appimage_are_proven_with_the_same_check():
    installer = read("packaging", "windows", "test_installer.py")
    assert "check_tools.py" in installer and '"--tools"' in installer
    assert "PawnIO_setup.exe" in installer
    appimage = read("packaging", "linux", "test_appimage.sh")
    assert "--appimage-extract" in appimage
    assert 'packaging/check_tools.py" "$unpacked/squashfs-root/usr/lib/libre-panel"' in appimage
    # (both starts, without and with a tray, with the tools' check)
    assert "smoke=(--tools)" in appimage and appimage.count("smoke_test.py") == 2
    assert '"${smoke[@]}"' in appimage and "${smoke[*]}" in appimage


def test_the_appimage_is_built_on_the_oldest_ubuntu_and_checked_for_the_glibc_it_needs(tmp_path):
    """An AppImage takes glibc from the system it runs on: built on a new runner, it asked for
    GLIBC_2.38 and did not start on the oldest Ubuntu LTS still supported (the AppImage
    catalog's test system)."""
    ci = read(".github", "workflows", "ci.yml")
    assert "runs-on: ubuntu-22.04" in job(ci, "appimage")
    assert re.search(r"- os: ubuntu-22\.04\n\s+name: linux", job(ci, "plugin-host"))
    appimage = read("packaging", "linux", "test_appimage.sh")
    assert 'check_glibc.py" "$unpacked/squashfs-root" "${GLIBC_LIMIT:-2.35}"' in appimage
    check = load("check_glibc_wiring", PACKAGING / "linux" / "check_glibc.py")
    assert check.shown((2, 38, 0)) == "2.38" and check.shown(()) == "none"
    (tmp_path / "notes.txt").write_text("not a program", encoding="utf-8")
    assert check.main(["check_glibc.py", str(tmp_path), "2.35"]) == 1  # nothing to check: said


def test_the_downloads_carry_the_notice_that_names_their_sources():
    ci = read(".github", "workflows", "ci.yml")
    assert "Copy-Item LICENSE, README.md, NOTICE.md libre-panel-rust/" in job(ci, "try")
    assert "cp NOTICE.md libre-panel-rust/licenses/" in job(ci, "rust-windows")  # Windows
    assert "cp LICENSE README.md NOTICE.md dist/libre-panel/" in job(ci, "appimage")  # Linux
    assert 'cp NOTICE.md "$app/licenses/"' in job(ci, "appimage")


def test_the_libraries_built_on_windows_are_kept_between_runs_and_put_in_place_either_way():
    """libjpeg-turbo, libwebp and FreeType come out the same every run: a run keeps the DLLs
    packaging/windows/build_libs.py built, under a key of the sources' archives, the script and
    the runner's image, and builds them only where that key was missed. What the later steps
    need (the DLLs where they look, the PATH, LP_LIBJPEG and the others, the licences from the
    unpacked sources) happens on a hit too."""
    steps = job(read(".github", "workflows", "ci.yml"), "rust-windows").split("\n      - ")

    def step(text):
        return next(i for i, step in enumerate(steps) if text in step)

    sources = step("name: The sources of libjpeg-turbo 3.2.0, libwebp 1.6.0 and FreeType")
    key, restore = step("id: libs-key"), step("id: libs-built")
    built = step("python packaging/windows/build_libs.py")
    save = next(i for i in range(restore + 1, len(steps)) if "libs-built\n" in steps[i]
                and "actions/cache/save@v5" in steps[i])  # fmt: skip
    placed = step('cp -r "$RUNNER_TEMP/libs-built/." "$RUNNER_TEMP/libs/"')
    folder = step("name: libre-panel to try on a PC (Windows)")
    assert sources < key < restore < built < save < placed < folder
    assert (
        "tar -xzf jpeg.tar.gz && tar -xzf webp.tar.gz && tar -xzf freetype.tar.gz"
        in (steps[sources])
    )
    assert "sha256sum jpeg.tar.gz webp.tar.gz freetype.tar.gz" in steps[key]
    assert 'echo "key=libs-built-$RUNNER_OS-$ImageOS-$sources"' in steps[key]
    cache_key = (
        "key: ${{ steps.libs-key.outputs.key }}-${{ hashFiles('packaging/windows/build_libs.py') }}"
    )
    assert "actions/cache/restore@v5" in steps[restore]
    for i in (restore, save):
        assert cache_key in steps[i] and "restore-keys" not in steps[i]
    assert "if: ${{ runner.os == 'Windows' && !inputs.fresh }}\n" in steps[restore]
    assert (
        "if: ${{ runner.os == 'Windows' && (inputs.fresh || "
        "steps.libs-built.outputs.cache-hit != 'true') }}\n"
    ) in steps[built]
    assert (
        "if: ${{ runner.os == 'Windows' && !inputs.fresh && "
        "steps.libs-built.outputs.cache-hit != 'true' }}\n"
    ) in steps[save]
    for i in (sources, key, restore, placed):
        assert "cache-hit" not in steps[i].split("\n", 2)[1]
    for line in ('>> "$GITHUB_PATH"', 'echo "LP_LIBJPEG=', 'echo "LP_LIBWEBPMUX=',
                 "ls -l jpeg/Release/*.dll webp/Release/*.dll freetype/Release/*.dll"):  # fmt: skip
        assert line in steps[placed], line
    # (the commands are the script's alone, so that its hash stands for them)
    assert not any("cmake" in step for step in steps)


def test_the_windows_libraries_are_built_each_in_its_folder_and_copied_where_ci_keeps_them(
    tmp_path,
):
    build_libs = load("build_libs_wiring", PACKAGING / "windows" / "build_libs.py")
    sources, out, ran = tmp_path / "libs", tmp_path / "libs-built", []

    def run(command, cwd=None, **kwargs):
        ran.append(command)
        if command[:2] == ["cmake", "--build"]:
            release = sources / command[2] / "Release"
            release.mkdir(parents=True)
            for name in {"jpeg": ["jpeg62"], "webp": ["libwebp", "libsharpyuv"],
                         "freetype": ["freetype"]}[command[2]]:  # fmt: skip
                (release / f"{name}.dll").write_bytes(b"MZ " + name.encode())
            (release / "unused.lib").write_bytes(b"")
        return subprocess.CompletedProcess(command, 0, stdout="-- SIMD extensions: AVX2\n")

    copied = build_libs.build(sources, out, run)
    assert ran[0][:3] == ["choco", "install", "nasm"]
    assert [command[2] for command in ran if command[:2] == ["cmake", "--build"]] == [
        "jpeg", "webp", "freetype"
    ]  # fmt: skip
    assert ["-S", "libjpeg-turbo-3.2.0", "-B", "jpeg"] == ran[1][1:5]
    assert sorted(path.relative_to(out).as_posix() for path in copied) == [
        "freetype/Release/freetype.dll", "jpeg/Release/jpeg62.dll",
        "webp/Release/libsharpyuv.dll", "webp/Release/libwebp.dll",
    ]  # fmt: skip
    assert (out / "jpeg" / "Release" / "jpeg62.dll").read_bytes() == b"MZ jpeg62"


def test_the_fetched_tools_go_next_to_the_program_under_the_name_the_app_looks_for():
    fetch_tools = load("fetch_tools_wiring", PACKAGING / "fetch_tools.py")
    assert fetch_tools.DEFAULT_FOLDER.name == "bundled-tools"
    check_tools = load("check_tools_wiring", PACKAGING / "check_tools.py")
    assert check_tools.TOOLS_FOLDER == bundled.TOOLS_FOLDER == "tools"
    # the setup clears the same folder on an update
    assert re.search(
        r'^Type: filesandordirs; Name: "\{app\}\\tools"$',
        read("packaging", "windows", "libre-panel.iss"),
        re.M,
    )


def test_the_names_the_app_looks_for_are_the_ones_the_table_installs(monkeypatch):
    fetch_tools = load("fetch_tools_wiring", PACKAGING / "fetch_tools.py")
    for platform, system in (("windows", "win32"), ("linux", "linux")):
        monkeypatch.setattr(sys, "platform", system)
        files = {tool.file for tool in fetch_tools.TOOLS if tool.platform == platform}
        if platform == "windows":
            # (and nothing else that the app does not know of: rust/app's tools.rs, h264.rs,
            # presentmon.rs and system_setup.rs look for these)
            assert files == {"ffmpeg.exe", "PresentMon.exe", "PawnIO_setup.exe"}
        else:
            assert files == {"ffmpeg"}


def test_the_setup_script_is_read_as_utf8():
    """Inno Setup reads a script as UTF-8 when it starts with the byte order mark; without it
    the German texts of the setup ("Für alle Sensoren …") would come out garbled."""
    script = ROOT.joinpath("packaging", "windows", "libre-panel.iss").read_bytes()
    assert script.startswith(b"\xef\xbb\xbf")
    assert "de.PrivilegesRequiredOverrideCurrentUser=Nur für &mich installieren" in script.decode()


def test_the_setup_starts_the_app_as_the_user_who_ran_it():
    """The setup runs as administrator. An app it started as such made its private folder for
    the administrators alone (Python's owner-only folders on Windows), and every later start as
    the user hung there (discussion #22): what it runs after the install runs as the user."""
    script = read("packaging", "windows", "libre-panel.iss")
    run = script.split("\n[Run]\n", 1)[1].split("\n[", 1)[0]
    lines = [line for line in run.splitlines() if line.startswith("Filename:")]
    assert len(lines) == 3 and all("runasoriginaluser" in line for line in lines)


def test_the_language_chosen_in_the_setup_is_the_apps_on_a_new_install():
    """The setup's language becomes the app's (config.toml's `language`, as Settings → Language
    sets it) on a new install where it was chosen, not taken as the setup offered it (the one
    Windows speaks, else English: the app speaks Windows' anyway); the app keeps a language
    chosen in it (`config language --if-auto`), and an update leaves it as it is. The setup's
    languages are the app's codes, and whether Libre Panel was installed before is asked
    before the setup registers itself, under the AppId's key."""
    script = read("packaging", "windows", "libre-panel.iss")
    run = script.split("\n[Run]\n", 1)[1].split("\n[", 1)[0]
    (line,) = [line for line in run.splitlines() if "config language" in line]
    assert 'Parameters: "config language {language} --if-auto"' in line
    assert "Check: LanguageChosen" in line and "runasoriginaluser" in line
    languages = re.findall(r'^Name: "(\w+)"; MessagesFile:', script, re.M)
    assert languages == ["en", "de"]  # (the first is the one offered where Windows' is neither)
    app_id = re.search(r"^AppId=\{(\{[0-9A-F-]+\})$", script, re.M)
    assert app_id
    first = script.split("<event('InitializeSetup')>", 1)[1].split("\nend;", 1)[0]
    assert f"\\Uninstall\\{app_id[1]}_is1'" in first
    assert all(f"RegKeyExists({root}, Key)" in first for root in ("HKLM64", "HKLM32", "HKCU"))
    chosen = script.split("function LanguageChosen: Boolean;", 1)[1].split("\nend;", 1)[0]
    assert "(GetUILanguage and $3FF) = $07" in chosen and "Offered := 'de'" in chosen
    assert "Offered := 'en'" in chosen
    assert "Result := NewInstall and (ActiveLanguage <> Offered);" in chosen


def test_ci_runs_every_comparison_with_the_rust_crates_where_they_are_built():
    """Only CI's jobs rust-* build lp-check and the program, and only its jobs rust-compare-*
    run the comparisons with them (both systems the same steps): elsewhere a comparison skips.
    A file of comparisons left out of its lists would never run anywhere (the light field's
    and the morph's were, for a while)."""
    ci = (ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
    listed = set(re.findall(r"tests/(test_rust_\w+\.py)", job(ci, "rust-compare-linux")))
    comparisons = {path.name for path in (ROOT / "tests").glob("test_rust_*.py")}
    assert comparisons - listed == set()


def test_ci_runs_every_test_that_needs_a_browser_where_there_is_one():
    """Only the browser steps of CI's job rust-compare and the job site have Playwright and
    Chromium: elsewhere a test that needs them skips. A file of such tests left out of their
    lists would never run anywhere."""
    ci = (ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
    steps = ci.split("- name: The app in a browser, on the Rust app's server (Linux, ")[1:]
    assert len(steps) == 2
    listed = set(re.findall(r"tests/[\w*]+\.py", job(ci, "site")))
    for step in steps:
        listed |= set(re.findall(r"tests/[\w*]+\.py", step.split("\n      - ", 1)[0]))
    tests = ROOT / "tests"
    uses = re.compile(r"^(?:from|import) playwright|importorskip\(\s*\"playwright", re.M)
    needing = {
        path.name
        for path in tests.glob("test_*.py")
        if uses.search(path.read_text(encoding="utf-8")) and not path.name.startswith("test_zz")
    }
    assert "test_app_browser.py" in needing
    for name in sorted(needing):
        assert any(Path(name).match(Path(pattern).name) for pattern in listed), name


def test_a_release_candidate_is_never_for_everyone():
    """A pre-release is a draft that only those who may write to the repository see, by hand as
    by tag; a run keeps none of its files (on a public repository anyone signed in to GitHub
    could download them), after the release, whether it ran or not."""
    workflow = read(".github", "workflows", "release.yml")
    publish = workflow[workflow.index("- name: Publish the release with all files") :]
    assert 'if [ "$pre" = true ]; then flags+=(--draft); fi' in publish  # a pushed tag
    assert 'artifacts/* --repo "$GITHUB_REPOSITORY" --draft' in publish  # Run workflow
    assert 'echo "::error::$TAG is published already"' in publish  # never one made public
    forget = workflow[workflow.index("  forget-the-files:") :]
    assert "if: always()" in forget and "needs: [test, app, github-release]" in forget
    assert 'gh api -X DELETE "repos/$GITHUB_REPOSITORY/actions/artifacts/$id"' in forget


CHANGELOG = """# Changelog

## 1.2.0 — 2026-01-05

The release, see [the guide](docs/GUIDE.md).

## 1.2.0rc3 — 2026-01-04

The third candidate, see [the guide](docs/GUIDE.md).

## 1.2.0rc2 — 2026-01-03

The second candidate.

## 1.2.0rc1 — 2026-01-02

The first candidate.

## 1.1.2 — 2026-01-01

The second fix.

## 1.1.1 — 2025-12-31

The first fix.

## 1.1.0 — 2025-12-30

What it fixes.

## 1.0.0 — 2025-12-01

Long ago.
"""


def notes_of(version, folder):
    """What release.yml's step makes of CHANGELOG for a version's release notes."""
    workflow = read(".github", "workflows", "release.yml")
    step = workflow[workflow.index("- name: Release notes from CHANGELOG.md") :]
    script = step[step.index("run: |\n") + len("run: |\n") : step.index("\n      - name: ")]
    script = "\n".join(line[10:] for line in script.splitlines())
    (folder / "CHANGELOG.md").write_text(CHANGELOG, encoding="utf-8")
    env = {**os.environ, "TAG": f"v{version}", "GITHUB_REPOSITORY": "own/app", "GITHUB_SHA": "abc"}
    subprocess.run(["bash", "-e", "-c", script], cwd=folder, env=env, check=True)
    notes = (folder / "notes.md").read_text(encoding="utf-8")
    assert notes.rstrip().endswith("(https://github.com/own/app#install-and-first-start).")
    return notes[: notes.index("\n**Which file?**")]


@pytest.mark.skipif(
    sys.platform == "win32" or not (shutil.which("bash") and shutil.which("awk")),
    reason="the step is the release workflow's, which runs on Linux",
)
def test_the_notes_of_a_candidate_go_on_with_the_candidates_before_it(tmp_path):
    """A release's notes are its section of CHANGELOG. A hotfix's go on with the sections down
    to the release it fixes; a candidate's with those of the candidates before it, which were
    drafts no one else saw (0.9.5rc3 was the first of its three to be public, and its notes
    said nothing of what rc1 and rc2 brought); each under its heading, and never further."""
    third = notes_of("1.2.0rc3", tmp_path)
    assert "## 1.2.0rc3" not in third and third.lstrip().startswith("The third candidate")
    assert "(https://github.com/own/app/blob/abc/docs/GUIDE.md)" in third  # (links of the tag)
    assert third.index("## 1.2.0rc2 — 2026-01-03") < third.index("The second candidate.")
    assert third.index("The second candidate.") < third.index("## 1.2.0rc1 — 2026-01-02")
    assert third.rstrip().endswith("The first candidate.")  # (not the release before)
    second = notes_of("1.2.0rc2", tmp_path)
    assert "third" not in second and second.count("## ") == 1 and "The first candidate." in second
    first = notes_of("1.2.0rc1", tmp_path)
    assert first.strip() == "The first candidate."
    release = notes_of("1.2.0", tmp_path)  # (the release says it all itself)
    assert release.strip() == (
        "The release, see [the guide](https://github.com/own/app/blob/abc/docs/GUIDE.md)."
    )
    fix = notes_of("1.1.2", tmp_path)
    assert [line for line in fix.splitlines() if line.startswith("## ")] == [
        "## 1.1.1 — 2025-12-31",
        "## 1.1.0 — 2025-12-30",
    ]
    assert fix.rstrip().endswith("What it fixes.") and "candidate" not in fix
    assert notes_of("1.1.0", tmp_path).strip() == "What it fixes."


def test_presentmon_is_a_box_of_the_setup_that_says_first_what_will_not_work_without_it():
    """PresentMon (game frame rates) has a box of its own in the Windows setup, checked. Left
    unchecked, the setup says before anything is installed what will not work (the frame
    rates, but where RTSS gives them, and in any case who holds them down), and "No" goes back
    to the boxes; the file is left out, and the membership in Performance Log Users, which only
    PresentMon needs, is not given. A silent setup takes its boxes as given."""
    script = read("packaging", "windows", "libre-panel.iss")
    fetch_tools = load("fetch_tools_wiring", PACKAGING / "fetch_tools.py")
    assert "PresentMon.exe" in {tool.file for tool in fetch_tools.TOOLS}  # (the file left out)
    assert re.search(r'^Name: "presentmon"; Description: "\{cm:PresentMon\}"$', script, re.M)
    files = script.split("\n[Files]\n", 1)[1].split("\n[", 1)[0]
    (everything,) = [line for line in files.splitlines() if 'Source: "{#SourceDir}\\*"' in line]
    assert 'Excludes: "\\tools\\PresentMon.exe"' in everything
    assert (
        'Source: "{#SourceDir}\\tools\\PresentMon.exe"; DestDir: "{app}\\tools"; '
        "Flags: ignoreversion; Tasks: presentmon"
    ) in files
    code = script.split("<event('NextButtonClick')>", 1)[1].split("\nend;", 1)[0]
    assert "CurPageID = wpSelectTasks" in code and "not WizardSilent" in code
    assert "WizardIsTaskSelected('presentmon')" in code and "CustomMessage('PresentMonOff')" in code
    assert "= IDYES" in code  # ("No" stays on the page with the boxes)
    for language in ("en", "de"):
        said = re.search(rf"^{language}\.PresentMonOff=(.+)$", script, re.M).group(1)
        assert "RTSS" in said and "PresentMon" in said
        assert "%" not in said.replace("%n", "")  # (Inno Setup's placeholders begin with one)
    assert re.search(
        r'Parameters: "system-setup --perf-log-users".*Tasks: perflogusers and presentmon$',
        script,
        re.M,
    )
    tester = read("packaging", "windows", "test_installer.py")
    assert 'TASKS = "autostart,presentmon,' in tester
    assert 'install(setup, TASKS.replace("presentmon,", ""), chosen)' in tester


def test_the_windows_programs_say_who_made_them_and_start_with_a_loader_of_their_own():
    """Defender's machine learning took 0.7.10's setup for a trojan (Trojan:Win32/Bearfoos.A!ml).
    Every program of the Windows download says who made it (a version resource: the Rust
    programs', rust/winres.rs, checked in CI's job `rust`; the plugin host's and the sensor
    service's), the plugin host starts with a PyInstaller loader compiled on the runner, not the
    ready-made one that malware shares (own_loader.py fails the build where it is that one), and
    every download gets GitHub's signed attestation of where it was built, before the release
    is published."""
    ci = read(".github", "workflows", "ci.yml")
    rust = job(ci, "rust-windows")
    folder = rust.index("- name: libre-panel to try on a PC (Windows)")
    resource = rust.index('$info.CompanyName -ne "Libre Panel contributors"')
    assert folder < resource
    for name in (
        "libre-panel.exe",
        "LibrePanel.exe",
        "libre-panel-window.exe",
        "libre-panel-tray.exe",
    ):
        assert f'"{name}"' in rust[resource - 400 : resource]
    host = job(ci, "plugin-host")
    install = host.index(
        "PYINSTALLER_COMPILE_BOOTLOADER=1 pip install --no-binary pyinstaller pyinstaller"
    )
    check = host.index("python packaging/windows/own_loader.py shipped-pyinstaller/*.whl")
    build = host.index("pyinstaller --noconfirm --clean packaging/pyinstaller/libre-panel-plugins")
    assert install < check < build
    spec = read("packaging", "pyinstaller", "libre-panel-plugins.spec")
    assert "version=version_resource()," in spec
    assert '("CompanyName", "Libre Panel contributors")' in spec
    assert "<Company>Libre Panel contributors</Company>" in read(
        "sensorhost", "LibrePanel.Sensors.csproj"
    )
    workflow = read(".github", "workflows", "release.yml")
    release = workflow[workflow.index("  github-release:") : workflow.index("  forget-the-files:")]
    assert "id-token: write" in release and "attestations: write" in release
    attest = release.index("uses: actions/attest@v4")
    assert release.index("- name: SHA-256 sums") < attest < release.index("- name: Publish the")
    for kind in ("exe", "zip", "AppImage", "tar.gz", "whl"):
        assert f"artifacts/*.{kind}\n" in release


def test_own_loader_fails_where_the_loader_is_the_one_pyinstaller_ships(tmp_path, monkeypatch):
    import types
    import zipfile

    package = tmp_path / "PyInstaller"
    loaders = package / "bootloader" / "Windows-64bit-intel"
    loaders.mkdir(parents=True)
    fake = types.ModuleType("PyInstaller")
    fake.__file__ = str(package / "__init__.py")
    monkeypatch.setitem(sys.modules, "PyInstaller", fake)
    wheel = tmp_path / "pyinstaller-9.9-py3-none-win_amd64.whl"
    with zipfile.ZipFile(wheel, "w") as shipped:
        for name in ("run.exe", "runw.exe"):
            shipped.writestr(f"PyInstaller/bootloader/Windows-64bit-intel/{name}", b"MZ ready-made")
    own_loader = load("own_loader_wiring", PACKAGING / "windows" / "own_loader.py")
    (loaders / "run.exe").write_bytes(b"MZ compiled here")
    (loaders / "runw.exe").write_bytes(b"MZ compiled here, windowed")
    assert own_loader.main(str(wheel)) == 0
    (loaders / "runw.exe").write_bytes(b"MZ ready-made")  # (the shipped one)
    assert own_loader.main(str(wheel)) == 1
    (loaders / "run.exe").unlink()  # (none at all)
    assert own_loader.main(str(wheel)) == 1


def test_the_release_builds_the_dotnet_sensor_service_and_the_spec_takes_it():
    """The sensor service of the Windows downloads is the .NET program of sensorhost/, built after
    LibreHardwareMonitor's libraries are fetched, with the reference assemblies pinned and the
    release's version (CI's job sensor-host, which the release runs), and carried in "sensors"
    beside the app (its job `try`); the setup clears its libraries before an update."""
    ci = read(".github", "workflows", "ci.yml")
    host = job(ci, "sensor-host")
    fetch = host.index("python packaging/windows/fetch_lhm.py")
    build = host.index("dotnet build sensorhost -c Release -p:RestoreLockedMode=true")
    smoke = host.index("run: sensorhost/bin/Release/libre-panel-sensors.exe --check")
    assert fetch < build < smoke
    assert '-p:InformationalVersion="$version"' in host  # (its version: the release's)
    tried = job(ci, "try")
    assert "name: sensors-windows\n          path: libre-panel-rust/sensors" in tried
    assert "test -d libre-panel-rust/sensors/lhm" in tried
    assert 'Name: "{app}\\sensors\\lhm"' in read("packaging", "windows", "libre-panel.iss")
    project = read("sensorhost", "LibrePanel.Sensors.csproj")
    assert "<AssemblyName>libre-panel-sensors</AssemblyName>" in project
    assert "<Company>Libre Panel contributors</Company>" in project


def test_an_install_gets_every_file_of_the_data_folder_where_both_apps_look(monkeypatch):
    """Libre Panel's files (the data folder) go whole into an install's share/libre-panel
    (setup.py), where src/libre_panel/datadir.py and rust/app/src/home.rs look for them; the
    downloads copy the folder there too (ci.yml), and the version is pyproject.toml's alone."""
    from types import SimpleNamespace

    from libre_panel import __version__, datadir

    asked = {}
    monkeypatch.setitem(sys.modules, "setuptools", SimpleNamespace(setup=asked.update))
    monkeypatch.chdir(ROOT)
    load("libre_panel_setup", ROOT / "setup.py")
    installed = {Path(target, Path(source).name).as_posix()
                 for target, sources in asked["data_files"] for source in sources}  # fmt: skip
    data = ROOT / "data"
    files = {path.relative_to(data).as_posix() for path in data.rglob("*") if path.is_file()}
    assert installed == {f"share/libre-panel/{name}" for name in files}
    assert {"themes/lumen/theme.json", "fonts/Barlow-Medium.ttf", "locale/de.json",
            "editor/app/index.html", "pages/web/index.html"} <= files  # fmt: skip
    assert datadir.DATA == data and datadir.holds_data(data)
    assert datadir.SHARE.as_posix() == "share/libre-panel"
    assert '.join("share").join("libre-panel")' in read("rust", "app", "src", "home.rs")
    assert read(".github", "workflows", "ci.yml").count("cp -r data/. ") == 2
    package = ROOT / "src" / "libre_panel"
    kept = [path for path in package.rglob("*") if path.is_file() and path.suffix != ".py"
            and "__pycache__" not in path.parts]  # fmt: skip
    assert not kept  # (the package is its code alone)
    project = re.search(r'^version = "([^"]+)"', read("pyproject.toml"), re.M)[1]
    assert __version__ == project
    assert '__version__ = "' not in read("src", "libre_panel", "__init__.py")


def _pure_wheel(folder):
    """A wheel as ``python -m build --wheel`` makes the Python package's: its code, a file of
    Libre Panel's in share/libre-panel, the Python command and the plugin host's."""
    import zipfile

    wheel = folder / "libre_panel-1.2.3-py3-none-any.whl"
    info = "libre_panel-1.2.3.dist-info"
    with zipfile.ZipFile(wheel, "w") as made:
        made.writestr("libre_panel/__init__.py", "")
        made.writestr("libre_panel-1.2.3.data/data/share/libre-panel/themes/a.json", "{}")
        made.writestr(f"{info}/METADATA", "Metadata-Version: 2.4\nName: libre-panel\n"
                      "Version: 1.2.3\n")  # fmt: skip
        made.writestr(f"{info}/WHEEL", "Wheel-Version: 1.0\nGenerator: setuptools\n"
                      "Root-Is-Purelib: true\nTag: py3-none-any\n")  # fmt: skip
        points = "[console_scripts]\nlibre-panel-plugins = libre_panel.plugin_host:main\n"
        made.writestr(f"{info}/entry_points.txt", points)
        made.writestr(f"{info}/RECORD", "")
    return wheel


def _files(folder, names):
    for name, data in names.items():
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        if name.split("/")[-1] in ("libre-panel", "libre-panel-window", "libre-panel-engine"):
            path.chmod(0o755)
    return folder


def _checked(wheel):
    """The wheel's files, after checking its RECORD names each with its digest and size and
    the .dist-info comes last."""
    import base64
    import csv
    import hashlib
    import io
    import zipfile

    with zipfile.ZipFile(wheel) as made:
        infos = made.infolist()
        files = {info.filename: made.read(info) for info in infos}
    record = next(name for name in files if name.endswith(".dist-info/RECORD"))
    rows = {row[0]: row[1:] for row in csv.reader(io.StringIO(files[record].decode()))}
    assert set(rows) == set(files) and rows[record] == ["", ""]
    for name, data in files.items():
        if name != record:
            digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=")
            assert rows[name] == ["sha256=" + digest.decode(), str(len(data))], name
    names = [info.filename for info in infos]
    assert all(".dist-info/" in name for name in names[-4:]), names
    modes = {info.filename: info.external_attr >> 16 & 0o777 for info in infos}
    return files, modes


def test_the_wheels_pip_and_pipx_install_carry_the_rust_app(tmp_path):
    """packaging/platform_wheel.py: the Python package's wheel with the Rust app, for Linux
    with the programs as the commands and Pillow's libraries beside the environment's bin, for
    Windows with the app in a folder of its own and libre_panel/launch.py as its command; the
    names end as the app's updates look for them among a release's files."""
    platform_wheel = load("platform_wheel", PACKAGING / "platform_wheel.py")
    pure = _pure_wheel(tmp_path)
    linux = _files(tmp_path / "linux", {
        "libre-panel": b"\x7fELF app", "libre-panel-window": b"\x7fELF window",
        "tools/libre-panel-engine": b"\x7fELF engine", "tools/licenses/x264.txt": b"GPL",
        "tools/run.sh": b"#!/bin/sh\n",
    })  # fmt: skip
    lib = _files(tmp_path / "lib", {"libfreetype-1a2b.so.6": b"\x7fELF ft"})
    licenses = _files(tmp_path / "licenses", {"THIRD-PARTY-RUST.txt": b"MIT", "x/a.txt": b"BSD"})
    made = platform_wheel.build(pure, linux, sorted(lib.iterdir()), "manylinux_2_35_x86_64",
                                tmp_path / "out", licenses)  # fmt: skip
    assert made.name == "libre_panel-1.2.3-py3-none-manylinux_2_35_x86_64.whl"
    assert made.name.endswith("_x86_64.whl")  # (updates.py's WHEEL_ENDING off Windows)
    files, modes = _checked(made)
    data = "libre_panel-1.2.3.data"
    assert files[f"{data}/scripts/libre-panel"] == b"\x7fELF app"
    assert files[f"{data}/scripts/tools/libre-panel-engine"] == b"\x7fELF engine"
    assert files[f"{data}/data/lib/libre-panel/libfreetype-1a2b.so.6"] == b"\x7fELF ft"
    assert files[f"{data}/data/share/libre-panel/themes/a.json"] == b"{}"
    # (programs by what they start with, wherever the wheel is made: a licence is none)
    assert modes[f"{data}/scripts/libre-panel"] == modes[f"{data}/scripts/tools/run.sh"] == 0o755
    assert modes[f"{data}/scripts/tools/licenses/x264.txt"] == 0o644
    points = files["libre_panel-1.2.3.dist-info/entry_points.txt"].decode()
    assert points == "[console_scripts]\nlibre-panel-plugins = libre_panel.plugin_host:main\n"
    info = "libre_panel-1.2.3.dist-info"
    assert files[f"{info}/licenses/THIRD-PARTY-RUST.txt"] == b"MIT"
    assert files[f"{info}/licenses/x/a.txt"] == b"BSD"
    metadata = files[f"{info}/METADATA"].decode()
    assert metadata.endswith("1.2.3\nLicense-File: THIRD-PARTY-RUST.txt\nLicense-File: x/a.txt\n")
    wheel_meta = files["libre_panel-1.2.3.dist-info/WHEEL"].decode()
    assert "Root-Is-Purelib: false\n" in wheel_meta
    assert "Tag: py3-none-manylinux_2_35_x86_64\n" in wheel_meta
    assert "py3-none-any" not in wheel_meta

    windows = _files(tmp_path / "windows", {
        "libre-panel.exe": b"MZ app", "LibrePanel.exe": b"MZ windowed", "freetype.dll": b"MZ ft",
        "tools/libre-panel-engine.exe": b"MZ engine",
        "sensors/libre-panel-sensors.exe": b"MZ sensors",
    })  # fmt: skip
    zones = _files(tmp_path / "zones", {"zoneinfo/Europe/Istanbul": b"TZif2", "SOURCES.txt": b"tz"})
    made = platform_wheel.build(pure, windows, [], "win_amd64", tmp_path / "out", zones=zones)
    assert made.name.startswith("libre_panel-1.2.3-")  # (a licence's name is not the wheel's)
    assert made.name == "libre_panel-1.2.3-py3-none-win_amd64.whl"
    assert made.name.endswith("-win_amd64.whl")  # (WHEEL_ENDING on Windows)
    files, modes = _checked(made)
    assert files[f"{data}/data/libre-panel/libre-panel.exe"] == b"MZ app"
    assert files[f"{data}/data/libre-panel/sensors/libre-panel-sensors.exe"] == b"MZ sensors"
    assert files[f"{data}/data/libre-panel/tools/libre-panel-engine.exe"] == b"MZ engine"
    # (the zones where the app looks for them, beside its other files: share/libre-panel)
    share = f"{data}/data/share/libre-panel"
    assert files[f"{share}/tzdata/zoneinfo/Europe/Istanbul"] == b"TZif2"
    assert files[f"{share}/tzdata/SOURCES.txt"] == b"tz" and f"{share}/themes/a.json" in files
    assert not any(name.startswith(f"{data}/scripts/") for name in files)
    assert modes[f"{data}/data/libre-panel/libre-panel.exe"] == 0o755
    assert modes[f"{data}/data/libre-panel/freetype.dll"] == 0o644
    points = files["libre_panel-1.2.3.dist-info/entry_points.txt"].decode()
    assert points == ("[console_scripts]\n" + platform_wheel.LAUNCHER
                      + "\nlibre-panel-plugins = libre_panel.plugin_host:main\n")  # fmt: skip
    from libre_panel import launch

    assert (launch.FOLDER, "libre-panel.exe") == ("libre-panel", windows.joinpath(
        "libre-panel.exe").name)  # fmt: skip
    assert platform_wheel.LAUNCHER == "libre-panel = libre_panel.launch:main"


def test_pip_installs_the_linux_wheel_as_the_app_looks_for_its_files(tmp_path):
    """pip puts the programs in the environment's bin (folders kept: the engine in bin/tools),
    the libraries in lib/libre-panel beside it and Libre Panel's files in share/libre-panel,
    where rust/app looks for each: home.rs, rust/rights' library.rs, the engine's tools. (Into a
    folder of its own, and --ignore-installed: an install into a prefix would otherwise
    take a Libre Panel installed where the tests run out of it.)"""
    import subprocess

    pytest = __import__("pytest")
    if subprocess.run([sys.executable, "-m", "pip", "--version"], capture_output=True).returncode:
        pytest.skip("no pip here")
    platform_wheel = load("platform_wheel", PACKAGING / "platform_wheel.py")
    pure = _pure_wheel(tmp_path)
    programs = _files(tmp_path / "programs", {
        "libre-panel": b"\x7fELF app", "tools/libre-panel-engine": b"\x7fELF engine",
    })  # fmt: skip
    lib = _files(tmp_path / "lib", {"libjpeg-9c8d.so.62": b"\x7fELF jpeg"})
    made = platform_wheel.build(pure, programs, sorted(lib.iterdir()),
                                "manylinux_2_35_x86_64", tmp_path / "out")  # fmt: skip
    prefix = tmp_path / "prefix"
    done = subprocess.run(
        [sys.executable, "-m", "pip", "install", "--no-deps", "--no-index", "--no-compile",
         "--disable-pip-version-check", "--ignore-requires-python", "--ignore-installed",
         "--prefix", str(prefix), str(made)],  # fmt: skip
        capture_output=True, text=True,
    )  # fmt: skip
    if "is not a supported wheel on this platform" in done.stderr:
        pytest.skip("not a Linux x86-64 with glibc 2.35 or newer")
    assert done.returncode == 0, done.stderr
    bin_ = prefix / "bin"
    assert (bin_ / "libre-panel").read_bytes() == b"\x7fELF app"
    assert os.access(bin_ / "libre-panel", os.X_OK)
    assert (bin_ / "tools" / "libre-panel-engine").read_bytes() == b"\x7fELF engine"
    assert (prefix / "lib" / "libre-panel" / "libjpeg-9c8d.so.62").is_file()
    assert (prefix / "share" / "libre-panel" / "themes" / "a.json").is_file()
    assert (bin_ / "libre-panel-plugins").is_file()
    assert len(list(prefix.glob("lib/python*/site-packages/libre_panel/__init__.py"))) == 1


def test_the_windows_command_runs_the_app_of_its_environment(tmp_path, monkeypatch):
    """libre_panel/launch.py: the app in ``libre-panel`` of the environment, else where the
    package's list of files says (a user's install); run with the arguments given."""
    from types import SimpleNamespace

    from libre_panel import launch

    app = tmp_path / "env" / "libre-panel" / launch.PROGRAM
    app.parent.mkdir(parents=True)
    app.write_bytes(b"app")
    monkeypatch.setattr(launch.sys, "prefix", str(tmp_path / "env"))
    assert launch.program() == app
    # a user's install: not under the environment, found from the package's files
    monkeypatch.setattr(launch.sys, "prefix", str(tmp_path / "elsewhere"))
    listed = SimpleNamespace(name=launch.PROGRAM, parent=SimpleNamespace(name="libre-panel"),
                             locate=lambda: app)  # fmt: skip
    other = SimpleNamespace(name="x.py", parent=SimpleNamespace(name="libre_panel"),
                            locate=lambda: tmp_path)  # fmt: skip
    import importlib.metadata

    monkeypatch.setattr(importlib.metadata, "distribution",
                        lambda name: SimpleNamespace(files=[other, listed]))  # fmt: skip
    assert launch.program() == app
    monkeypatch.setattr(importlib.metadata, "distribution",
                        lambda name: SimpleNamespace(files=[other]))  # fmt: skip
    with __import__("pytest").raises(SystemExit, match="not here"):
        launch.program()
    monkeypatch.setattr(launch.sys, "prefix", str(tmp_path / "env"))
    monkeypatch.setattr(launch.sys, "argv", ["libre-panel", "render", "--demo"])
    ran = []
    monkeypatch.setattr(launch.os, "execv", lambda path, args: ran.append(("exec", path, args)))
    monkeypatch.setattr(launch.subprocess, "call", lambda args: ran.append(("call", args)) or 3)
    result = launch.main()
    if launch.os.name == "nt":
        assert result == 3 and ran == [("call", [str(app), "render", "--demo"])]
    else:
        assert ran[0] == ("exec", app, [str(app), "render", "--demo"])


def test_ci_builds_and_tries_both_wheels_and_the_release_carries_them():
    """Both wheels are built in the jobs that build the downloads, installed into an
    environment of their own and tried (a frame, the version, the engine, the plugin host);
    the release attaches them, not the Python package's own, and nothing goes to PyPI."""
    ci = read(".github", "workflows", "ci.yml")
    for name, platform in (("appimage", "-o dist"), ("try", "--platform win_amd64 -o dist")):
        steps = job(ci, name)
        made = steps.index("python packaging/platform_wheel.py")
        assert platform in steps[made : made + 200], name
        tries = ("render --demo --theme lumen", '"$app" version', 'grep "engine here"',
                 'python packaging/check_plugin_host.py --app "$app"')  # fmt: skip
        for tried in tries:
            assert made < steps.index(tried, made), (name, tried)
    assert "name: wheel-linux" in job(ci, "appimage") and "name: wheel-windows" in job(ci, "try")
    assert '! -iname "ffmpeg*"' in job(ci, "try") and '! -name "ffmpeg*"' in job(ci, "appimage")
    release = read(".github", "workflows", "release.yml")
    assert "python-package" not in release
    for name in ("libre-panel-rust-setup", "libre-panel-rust-appimage", "wheel-linux",
                 "wheel-windows"):  # fmt: skip
        assert f"name: {name}\n" in job(release, "github-release"), name
    assert "pypi" not in release.lower()
    assert "py3-none-win_amd64.whl" in job(release, "github-release")


# -- the time zones of the Windows downloads ------------------------------------------------------


def _tzdata(folder, listed=("Europe/Istanbul", "UTC")):
    """A tzdata package as pip installs it: its code, its zones (TZif files) in packages below
    zoneinfo, the files there that are none, and its list of zones."""
    return _files(folder / "tzdata", {
        "__init__.py": b'__version__ = "2026.6"\n\nIANA_VERSION = "2026f"\n',
        "zoneinfo/__init__.py": b"", "zoneinfo/Europe/__init__.py": b"",
        "zoneinfo/Europe/Istanbul": b"TZif2 istanbul", "zoneinfo/UTC": b"TZif2 utc",
        "zoneinfo/tzdata.zi": b"# version 2026f\n", "zoneinfo/zone.tab": b"TR\t+4101+02858\n",
        "zones": "\n".join(listed).encode() + b"\n",
    })  # fmt: skip


def test_the_windows_downloads_bring_the_zones_of_the_tzdata_package_and_none_of_its_code(
    tmp_path,
):
    """packaging/zones.py: every zone of the package (each of its list a TZif file), where the
    package has it below zoneinfo, and what it is in SOURCES.txt; not its Python code nor the
    files that are no zone. A folder that is there, or a zone listed without its file, fails
    and leaves no folder."""
    zones = load("zones_wiring", PACKAGING / "zones.py")
    package = _tzdata(tmp_path)
    folder = tmp_path / "share" / "tzdata"
    keys, size = zones.copy(package, folder)
    assert keys == ["Europe/Istanbul", "UTC"] and size == len(b"TZif2 istanbul" + b"TZif2 utc")
    files = sorted(path.relative_to(folder).as_posix() for path in folder.rglob("*")
                   if path.is_file())  # fmt: skip
    assert files == ["SOURCES.txt", "zoneinfo/Europe/Istanbul", "zoneinfo/UTC"]
    assert (folder / "zoneinfo" / "Europe" / "Istanbul").read_bytes() == b"TZif2 istanbul"
    said = " ".join((folder / "SOURCES.txt").read_text(encoding="utf-8").split())
    assert "release 2026f, as the tzdata package 2026.6" in said and "public domain" in said
    with pytest.raises(zones.ZonesError, match="there already"):
        zones.copy(package, folder)
    lacking = _tzdata(tmp_path / "lacking", listed=("Europe/Istanbul", "Asia/Tokyo"))
    with pytest.raises(zones.ZonesError, match="Asia/Tokyo"):
        zones.copy(lacking, tmp_path / "lacking-zones")
    assert not (tmp_path / "lacking-zones").exists()
    assert zones.main([str(tmp_path / "again"), "--tzdata", str(package)]) == 0


def test_the_windows_folder_carries_the_zones_where_the_app_looks_for_them():
    """The job that puts the Windows folder together (which the setup and the portable zip are
    made of) copies the zones into tzdata of the app's files and checks they are there; the
    Windows wheel takes them from it into its install's; the app gives lp-py that folder when
    it starts (lp-py takes the zones from its zoneinfo). Linux's downloads bring none: the
    system's are there, and the Python app brought none either."""
    ci = read(".github", "workflows", "ci.yml")
    windows = job(ci, "rust-windows")
    zones = "python packaging/zones.py libre-panel-rust/share/libre-panel/tzdata\n"
    assert windows.index("cp -r data/. libre-panel-rust/share/libre-panel/") < windows.index(zones)
    assert windows.index(zones) < windows.index("render --demo")
    assert "test -f libre-panel-rust/share/libre-panel/tzdata/zoneinfo/Europe/Istanbul" in windows
    step = windows[windows.rindex("- name:", 0, windows.index(zones)) : windows.index(zones)]
    assert "if: runner.os == 'Windows'" in step
    # (pip installs the tzdata package with Libre Panel's on Windows, before the step)
    assert windows.index('pip install -e ".[dev]"') < windows.index(zones)
    assert "tzdata; sys_platform == 'win32'" in read("pyproject.toml")
    wheel = job(ci, "try")
    assert "--zones libre-panel-rust/share/libre-panel/tzdata" in wheel
    assert 'test -f "$RUNNER_TEMP/installed/share/libre-panel/tzdata/zoneinfo/Europe/' in wheel
    assert "zones.py" not in job(ci, "appimage")
    assert 'set_own_tzdata(home.data.join("tzdata"))' in read("rust", "app", "src", "lib.rs")
    assert 'root.join("zoneinfo")' in read("rust", "py", "src", "zoneinfo.rs")
    # (the installed setup proves it: the smoke test's world clock, the app told of no package)
    smoke = read("packaging", "smoke_test.py")
    assert '"Europe/Istanbul = Istanbul"' in smoke and 'env.pop("LP_TZDATA", None)' in smoke
    assert "str(SMOKE)" in read("packaging", "windows", "test_installer.py")


# -- Waveshare's udev rule ------------------------------------------------------------------------


RULES = Path(__file__).parents[1] / "data/assets/60-libre-panel.rules"


def test_the_udev_rule_gives_the_display_s_interfaces_to_cdc_acm(tmp_path):
    """Units with the placeholder ids are taken by usbtouchscreen; once it has the display's
    data interface (class 0a, which no touchscreen has), both go to cdc_acm. The rule's command
    is run here as udev runs it (its %k, %% and $$ replaced), on a folder for /sys."""
    text = RULES.read_text(encoding="utf-8")
    line = next(line for line in text.splitlines() if "RUN+=" in line)
    for part in ('DRIVER=="usbtouchscreen"', 'ATTRS{idVendor}=="1234"', 'ATTRS{idProduct}=="5678"',
                 'ATTR{bInterfaceClass}=="0a"', 'ENV{DEVTYPE}=="usb_interface"'):  # fmt: skip
        assert part in line
    assert 'SUBSYSTEM=="tty", ATTRS{idVendor}=="1234", ATTRS{idProduct}=="5678"' in text
    if sys.platform == "win32":
        pytest.skip("runs a shell")
    command = re.search(r'RUN\+="(.*)"\s*$', line).group(1)
    replaced = re.sub(r"%k|%%|\$\$", lambda m: {"%k": "8-6.3:1.1", "%%": "%", "$$": "$"}[m[0]],
                      command)  # fmt: skip
    drivers = tmp_path / "drivers"
    for name in ("usbtouchscreen", "cdc_acm"):
        (drivers / name).mkdir(parents=True)
    (drivers / "usbtouchscreen" / "8-6.3:1.0").write_text("")  # it has the control interface too
    script = re.match(r"/bin/sh -c '(.*)'$", replaced).group(1)
    # (each write to a file of /sys is one of its own: here they are kept one after the other)
    script = script.replace("/sys/bus/usb/drivers", str(drivers)).replace("> ", ">> ")
    subprocess.run(["/bin/sh", "-c", script], check=True)
    assert (drivers / "usbtouchscreen" / "unbind").read_text() == "8-6.3:1.0" + "8-6.3:1.1"
    assert (drivers / "cdc_acm" / "bind").read_text() == "8-6.3:1.0"


# -- the mark of the internet ---------------------------------------------------------------------


def test_the_dotnet_sensor_service_lets_dotnet_load_marked_libraries_too():
    config = Path(__file__).resolve().parent.parent / "sensorhost" / "App.config"
    node = ET.parse(config).getroot().find("runtime/loadFromRemoteSources")
    assert node is not None and node.get("enabled") == "true"
