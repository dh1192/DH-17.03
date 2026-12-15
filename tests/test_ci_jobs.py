"""tools/ci_jobs.py chooses CI's jobs by what a commit differs in from main. These keep its map
honest (every path of the repository is placed, so that a new folder cannot slip through as
"runs nothing") and keep ci.yml following what it chooses: no job that a chosen job needs is
left out, and everything runs wherever the difference is not known."""

import importlib.util
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github" / "workflows" / "ci.yml"


def load():
    spec = importlib.util.spec_from_file_location("ci_jobs", ROOT / "tools" / "ci_jobs.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules["ci_jobs"] = module
    spec.loader.exec_module(module)
    return module


ci_jobs = load()
EVERYTHING = {"lint", "test", "site", "build"}
SYSTEMS = ("linux", "windows")
BRANCH = {
    "GITHUB_EVENT_NAME": "push",
    "GITHUB_REF": "refs/heads/feature/rust",
    "GITHUB_SHA": "c" * 40,
    "GITHUB_WORKFLOW_REF": "syntensa/libre-panel/.github/workflows/ci.yml@refs/heads/feature/rust",
}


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


def a_git(changed=(), shallow="false", parents=("base", "head"), fails=False):
    """A git that answers as a checkout with this difference would, and what it was asked."""
    asked = []

    def run(*args):
        asked.append(args)
        if fails:
            raise subprocess.CalledProcessError(128, ["git", *args])
        if args[0] == "rev-parse":
            return shallow
        if args[0] == "merge-base":
            return "b" * 40
        if args[0] == "rev-list":
            return " ".join(["m" * 40, *parents])
        if args[0] == "diff":
            return "\n".join(changed)
        raise AssertionError(args)

    return run, asked


@pytest.mark.skipif(shutil.which("git") is None, reason="needs git")
def test_every_path_of_the_repository_is_placed_by_a_rule():
    """A path no rule places runs everything; still, each folder and file at the top of the
    repository is placed on purpose (mapped to jobs, or to nothing), so a new one is too."""
    listed = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True)
    if listed.returncode != 0:
        pytest.skip("not a git checkout")
    paths = listed.stdout.splitlines()
    unplaced = sorted({path.split("/")[0] for path in paths if ci_jobs.rule_for(path) is None})
    assert unplaced == []
    for rule in ci_jobs.RULES:  # (and no rule is left over for something gone)
        assert any(path == rule or path.startswith(rule) for path in paths), rule


def test_a_change_to_the_workflows_or_to_a_path_no_rule_knows_runs_everything():
    for path in (".github/workflows/ci.yml", ".github/workflows/pages.yml", "newfolder/x.py",
                 "Makefile", "tools/ci_jobs.py", "rust/Cargo.lock", "src/x.py"):  # fmt: skip
        assert ci_jobs.jobs_for([path]) == EVERYTHING, path
    assert ci_jobs.jobs_for(["docs/RUST.md", "newfolder/x.py"]) == EVERYTHING


def test_the_website_s_live_panel_and_its_tests_run_the_website_s_jobs_without_the_build():
    for path in ("site/live/panel.js", "tests/test_site_live.py", "tests/test_pages.py"):
        assert ci_jobs.jobs_for([path]) == {"lint", "test", "site"}, path
    # the pages and their script and stylesheet: the README's pictures and the mark's tests
    # (in the Rust app's jobs) read them
    for path in ("site/site.js", "site/site.css", "site/index.html", "site/de/index.html"):
        assert ci_jobs.jobs_for([path]) == EVERYTHING, path


def test_writing_runs_the_python_tests_and_the_pictures_and_clips_run_everything():
    for path in ("docs/RUST.md", "docs/protocol/serial.md", "CHANGELOG.md", "CONTRIBUTING.md"):
        assert ci_jobs.jobs_for([path]) == {"lint", "test"}, path
    for path in ("docs/media/hero.gif", "docs/images/overview.png", "README.md", "NOTICE.md"):
        assert ci_jobs.jobs_for([path]) == EVERYTHING, path
    assert ci_jobs.jobs_for(["community/themes/glow/glow.zip"]) == set()
    assert ci_jobs.jobs_for([]) == set()


def test_a_branch_is_held_to_what_it_differs_in_from_main():
    run, asked = a_git(["docs/RUST.md"])
    chosen, said = ci_jobs.choose(BRANCH, run, lambda sha: pytest.fail("asked on a branch"))
    assert chosen == {"lint", "test"} and "1 files differ from main" in said
    assert ("merge-base", "refs/remotes/origin/main", "HEAD") in asked
    assert asked[-1] == ("diff", "--no-renames", "--name-only", "b" * 40, "HEAD")
    run, _ = a_git(["docs/RUST.md", "rust/app/src/lib.rs"])
    assert ci_jobs.choose(BRANCH, run)[0] == EVERYTHING


def test_a_pull_request_is_held_to_what_it_brings_to_its_base():
    request = {**BRANCH, "GITHUB_EVENT_NAME": "pull_request", "GITHUB_REF": "refs/pull/7/merge"}
    run, asked = a_git(["site/live/panels.json"])
    assert ci_jobs.choose(request, run)[0] == {"lint", "test", "site"}
    assert asked[-1] == ("diff", "--no-renames", "--name-only", "base", "HEAD")
    run, _ = a_git(["site/live/panels.json"], parents=("base",))  # (not the merge: unknown)
    assert ci_jobs.choose(request, run)[0] == EVERYTHING


def test_everything_runs_where_the_difference_is_not_known_or_not_asked_for():
    git, _ = a_git(["docs/RUST.md"])
    for changed in (
        {"GITHUB_EVENT_NAME": "workflow_dispatch"},
        {"GITHUB_REF": "refs/tags/v1.0.0"},
        # (release.yml calls this workflow: GitHub's variables are then the caller's)
        {"GITHUB_WORKFLOW_REF": "syntensa/libre-panel/.github/workflows/release.yml@refs/tags/v1"},
        {"GITHUB_WORKFLOW_REF": ""},
    ):
        assert ci_jobs.choose({**BRANCH, **changed}, git)[0] == EVERYTHING, changed
    shallow, _ = a_git(["docs/RUST.md"], shallow="true")
    assert ci_jobs.choose(BRANCH, shallow)[0] == EVERYTHING


def test_main_runs_everything_unless_the_same_commit_passed_on_another_branch():
    main = {**BRANCH, "GITHUB_REF": "refs/heads/main"}
    git, _ = a_git(["docs/RUST.md"])
    assert ci_jobs.choose(main, git, lambda sha: "")[0] == EVERYTHING
    chosen, said = ci_jobs.choose(main, git, lambda sha: f"https://example.invalid/runs/{sha}")
    assert chosen == set() and "passed already" in said


def test_an_error_while_choosing_runs_everything(tmp_path, monkeypatch):
    out = tmp_path / "output"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    monkeypatch.delenv("GITHUB_STEP_SUMMARY", raising=False)

    def fails(env):
        raise subprocess.CalledProcessError(128, ["git", "merge-base"])

    monkeypatch.setattr(ci_jobs, "choose", fails)
    assert ci_jobs.main(["ci_jobs.py"]) == 0
    assert out.read_text("utf-8").split() == [f"{g}=true" for g in ci_jobs.GROUPS]


def test_ci_yml_follows_the_choice_and_no_job_is_left_out_silently():
    """Each job runs on its switch from the job `changes`, compared as "!= 'false'" so that a
    switch that is not there runs the job; a job that needs a skipped one is skipped by
    GitHub, so whatever `try` and `appimage` need follows the switch "build" too."""
    ci = WORKFLOW.read_text(encoding="utf-8")
    changes = job(ci, "changes")
    assert "fetch-depth: 0" in changes and "run: python tools/ci_jobs.py" in changes
    for group in ci_jobs.GROUPS:
        assert f"{group}: ${{{{ steps.jobs.outputs.{group} }}}}" in changes, group
    names = re.findall(r"^  ([a-z][a-z0-9-]*):\n", ci[ci.index("\njobs:") :], re.M)
    switch = {
        "lint": "lint",
        "test": "test",
        "site": "site",
        "engine": "build",
        "rust-check": "build",
        "rust-linux": "build",
        "rust-windows": "build",
        "rust-compare-linux": "build",
        "rust-compare-windows": "build",
        "sensor-host": "build",
        "plugin-host": "build",
    }
    assert set(names) == {"changes", "try", "appimage", "golden", *switch}
    for name, group in switch.items():
        steps = job(ci, name)
        condition = re.search(r"^    if: (.+)$", steps, re.M)
        assert condition, name
        assert f"needs.changes.outputs.{group} != 'false'" in condition[1], name
        assert re.search(r"^    needs: (\[changes.*\]|changes)$", steps, re.M), name
    assert "needs: [engine, rust-windows, sensor-host, plugin-host]" in job(ci, "try")
    assert "needs: [plugin-host]" in job(ci, "appimage")
    for name in ("try", "appimage"):  # (their needs decide: no `if:` of their own)
        assert not re.search(r"^    if:", job(ci, name), re.M), name
    golden = job(ci, "golden")  # (the parts' answers joined, wherever one system's parts ran)
    assert "needs: [rust-compare-linux, rust-compare-windows]\n" in golden
    assert (
        "if: ${{ !cancelled() && (needs.rust-compare-linux.result != 'skipped' || "
        "needs.rust-compare-windows.result != 'skipped') }}"
    ) in golden
    assert "name: golden-Linux\n" in golden and "name: golden-Windows\n" in golden
    # what a run by hand asks for still holds: "quick" leaves out the test suites
    for name in ("test", "site", "rust-check", "rust-compare-linux", "rust-compare-windows"):
        assert "!inputs.quick" in job(ci, name), name


def test_the_crates_comparisons_are_split_into_parts_each_test_in_one():
    """The comparisons once one step, now three parts side by side: none left out, none twice.
    The drawing's file is two thirds of their time: its halves are one "-k" and its "not"."""
    ci = WORKFLOW.read_text(encoding="utf-8")
    compare = job(ci, "rust-compare-linux")
    parts = re.findall(
        r"- name: The crates compared \((\d) of 3\)\n"
        r"        if: matrix\.part == 'crates-(\d)'\n(?:.*\n)*?        run: (.+)",
        compare,
    )
    assert [(n, m) for n, m, _ in parts] == [("1", "1"), ("2", "2"), ("3", "3")]
    first, second, third = (run for _, _, run in parts)
    chosen = re.search(r'tests/test_rust_render\.py -k "(.+)"$', first)[1]
    assert second.endswith(f'tests/test_rust_render.py -k "not ({chosen})"')
    # (each word of the first half's names a test there: a renamed test moves no time unseen)
    render = (ROOT / "tests" / "test_rust_render.py").read_text(encoding="utf-8")
    names = re.findall(r"^def (test_\w+)", render, re.M)
    for word in set(re.findall(r"\w+", chosen)) - {"or", "and", "not"}:
        assert any(word in name for name in names), word
    files = re.findall(r"tests/(\w+\.py)", third)
    assert len(files) == len(set(files)) and "test_rust_render.py" not in files
    elsewhere = {"test_rust_render.py", "test_rust_app.py", "test_rust_plugins.py",
                 "test_rust_server.py", "test_rust_wayland.py"}  # fmt: skip
    comparisons = {path.name for path in (ROOT / "tests").glob("test_rust_*.py")} - elsewhere
    assert set(files) == comparisons | {"test_branding.py", "test_design_tool.py",
                                        "test_compare_reference.py"}  # fmt: skip
    # each part's answers apart, for the job golden to join
    assert "name: golden-part-${{ runner.os }}-${{ matrix.part }}" in compare


def test_each_system_s_comparisons_wait_for_that_system_s_build_alone():
    """A job that needs a matrix waits for all of its legs: Linux's comparisons waited for
    Windows' build. The build and the comparisons are a job for each system, each system's
    parts need its own build only (so that a failed build skips its own system's parts alone),
    and both systems run the very same steps (the second job a YAML alias of the first's)."""
    ci = WORKFLOW.read_text(encoding="utf-8")
    for kind, anchor in (("rust", "rust-build"), ("rust-compare", "rust-compare")):
        assert ci.count(f"    steps: &{anchor}\n") == 1
        assert f"    steps: &{anchor}\n" in job(ci, f"{kind}-linux"), kind
        assert f"    steps: *{anchor}\n" in job(ci, f"{kind}-windows"), kind
        for system, os in zip(SYSTEMS, ("ubuntu-latest", "windows-latest"), strict=True):
            head = job(ci, f"{kind}-{system}").split("\n    steps:", 1)[0] + "\n"
            assert f"    runs-on: {os}\n" in head, (kind, system)
            # (the checks keep the names they had as a matrix's legs)
            part = ", ${{ matrix.part }}" if kind == "rust-compare" else ""
            assert f"    name: {kind} ({os}{part})\n" in head, (kind, system)
            if kind == "rust-compare":
                assert f"    needs: [changes, rust-{system}]\n" in head, system
                condition = re.search(r"^    if: (.+)$", head, re.M)[1]
                assert "result" not in condition and "cancelled()" not in condition, system
    # the browser's parts on Linux alone; every other part on both systems
    parts = {
        system: re.search(r"^        part: \[(.+)\]$", job(ci, f"rust-compare-{system}"), re.M)[1]
        for system in SYSTEMS
    }
    linux, windows = (set(parts[system].split(", ")) for system in SYSTEMS)
    assert windows == {part for part in linux if not part.startswith("browser")}
    assert {"browser-1", "browser-2"} < linux


def test_every_part_runs_its_tests_and_no_step_waits_for_a_part_that_is_gone():
    """A step whose `if:` names a part no matrix has never runs, and nothing says so: each part
    a step names is one of the matrix's, and each part runs at least one step of tests."""
    ci = WORKFLOW.read_text(encoding="utf-8")
    compare = job(ci, "rust-compare-linux")
    parts = set(re.search(r"^        part: \[(.+)\]$", compare, re.M)[1].split(", "))
    ran = set()
    for step in compare.split("\n      - ")[1:]:
        condition = re.search(r"^        if: (.+)$", step, re.M)
        named = re.findall(r"matrix\.part == '([\w-]+)'", condition[1]) if condition else []
        assert set(named) <= parts, step
        for prefix in re.findall(r"startsWith\(matrix\.part, '([\w-]+)'\)", step):
            assert any(part.startswith(prefix) for part in parts), step
        if re.search(r"-m pytest |frame_load\.py", step):
            ran.update(named)
    assert ran == parts


def test_the_rust_code_is_checked_beside_the_builds_and_no_check_is_dropped():
    """rustfmt, clippy and the crates' own tests are a job of their own on each system, so that
    the comparisons wait for the release build alone; every check that ran in the build still
    runs (the website's panel compiling for the browser on Linux too), the tests after a failed
    lint too, and nothing waits for the job: it fails the run, and holds back no comparison."""
    ci = WORKFLOW.read_text(encoding="utf-8")
    check, build = job(ci, "rust-check"), job(ci, "rust-linux")
    assert "os: [ubuntu-latest, windows-latest]" in check

    def step(name):
        text = check[check.index(f"- name: {name}") :]
        return text[: text.index("\n      - ")] if "\n      - " in text else text

    lints = step("The crates' form and lints")
    assert "working-directory: rust\n" in lints
    for command in ("cargo fmt --all --check",
                    "cargo clippy --release --all-targets -- -D warnings"):  # fmt: skip
        assert f"          {command}\n" in lints, command
        assert command not in build, command
    tests = step("The crates' own tests")
    assert "if: ${{ !cancelled() }}" in tests and "working-directory: rust\n" in tests
    assert "run: cargo test --release\n" in tests and "cargo test" not in build
    web = step("The website's panel compiles for the browser (Linux)")
    assert "if: ${{ !cancelled() && runner.os == 'Linux' }}" in web
    assert "working-directory: rust/web" in web
    assert "cargo clippy --release --locked -- -D warnings" in web
    assert "rust/web" not in build and "rustup component add" not in build
    assert "        run: cargo build --release\n" in build
    assert "rust-check" not in "".join(re.findall(r"^    needs: (.+)$", ci, re.M))


def test_the_compiled_dependencies_are_kept_whole_and_without_the_workspace_s_own_crates():
    """What is compiled of the dependencies is kept between runs (cargo's downloads and
    rust/target) in the builds, which the comparisons wait for (not in rust-check, which nothing
    waits for), under a key of the job, the system, its image, the compiler and rust/Cargo.lock,
    restored before cargo and saved after the folder's last use, only where the key was missed
    (so that it never grows), and without a crate of the workspace's: those are always built
    anew. A release's run ("fresh") neither restores nor saves it: see test_packaging_wiring."""
    ci = WORKFLOW.read_text(encoding="utf-8")
    paths = ("~/.cargo/registry/index/", "~/.cargo/registry/cache/", "~/.cargo/git/db/",
             "rust/target/")  # fmt: skip
    key = "key: ${{ steps.rust-key.outputs.key }}-${{ hashFiles('rust/Cargo.lock') }}"
    steps = job(ci, "rust-linux").split("\n      - ")
    restore = next(i for i, step in enumerate(steps) if "id: rust-cache" in step)
    prune, save = (i for i, step in enumerate(steps) if "steps.rust-cache.outputs" in step)
    built = next(i for i, step in enumerate(steps) if "cargo build --release\n" in step)
    assert restore - 1 == next(i for i, step in enumerate(steps) if "id: rust-key" in step)
    assert restore < built < prune == save - 1 == len(steps) - 2
    assert not any("rust/target" in step for step in steps[save + 1 :])
    assert "uses: actions/cache/restore@v5" in steps[restore]
    assert "uses: actions/cache/save@v5" in steps[save]
    for i in (restore, save):
        assert all(f"            {path}\n" in steps[i] for path in paths)
        assert key in steps[i] and "restore-keys" not in steps[i]
    for i in (prune, save):
        assert "steps.rust-cache.outputs.cache-hit != 'true'" in steps[i]
    assert "python tools/ci_deps.py rust\n" in steps[prune]
    assert 'echo "key=rust-deps-$GITHUB_JOB-$RUNNER_OS-$ImageOS-$compiler"' in steps[restore - 1]
    for name in ("rust-check", "rust-compare-linux", "engine"):
        assert "rust-cache" not in job(ci, name) and "ci_deps" not in job(ci, name), name


def test_only_the_dependencies_are_left_in_the_target_folder_that_ci_keeps(tmp_path):
    spec = importlib.util.spec_from_file_location("ci_deps", ROOT / "tools" / "ci_deps.py")
    ci_deps = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ci_deps)
    metadata = {"packages": [
        {"name": "lp-render", "targets": [
            {"name": "lp_render", "kind": ["lib"]},
            {"name": "build-script-build", "kind": ["custom-build"]},
        ]},
        {"name": "lp-check", "targets": [{"name": "lp-check", "kind": ["bin"]},
                                         {"name": "frames", "kind": ["test"]}]},
    ]}  # fmt: skip
    own = ci_deps.own_names(metadata)
    assert {"lp-render", "lp_render", "lp-check", "lp_check", "frames"} <= own
    assert "build-script-build" not in own
    release = tmp_path / "release"
    for name in ("lp-check", "lp-check.d", "incremental/lp_render-0123456789abcdef/x",
                 "deps/liblp_render-0123456789abcdef.rlib", "deps/lp_check-0123456789abcdef.exe",
                 "deps/frames-0123456789abcdef", "build/lp-render-0123456789abcdef/out/x",
                 ".fingerprint/lp-check-0123456789abcdef/bin-lp-check",
                 "deps/libserde-0123456789abcdef.rlib", "deps/serde-0123456789abcdef.d",
                 "build/serde-0123456789abcdef/build-script-build",
                 ".fingerprint/serde-0123456789abcdef/lib-serde",
                 "deps/libreplace-0123456789abcdef.rlib"):  # fmt: skip
        (release / name).parent.mkdir(parents=True, exist_ok=True)
        (release / name).write_bytes(b"")
    gone = {path.relative_to(release).as_posix() for path in ci_deps.own_entries(release, own)}
    assert gone == {"lp-check", "lp-check.d", "incremental",
                    "deps/liblp_render-0123456789abcdef.rlib",
                    "deps/lp_check-0123456789abcdef.exe", "deps/frames-0123456789abcdef",
                    "build/lp-render-0123456789abcdef",
                    ".fingerprint/lp-check-0123456789abcdef"}  # fmt: skip


def test_a_release_ships_the_libraries_of_the_pillow_the_comparisons_are_made_with():
    """On Linux the app draws letters and reads pictures with FreeType, HarfBuzz, libjpeg and
    libwebp as Pillow's wheel carries them. The comparisons load them from the Pillow the
    workflow pins, and the job appimage copies them (pillow.libs) into the AppImage, the
    archive and the wheel a release ships. That job's Pillow was whichever pip found newest:
    the first release after a new Pillow would have shipped libraries no test had drawn with."""
    ci = WORKFLOW.read_text(encoding="utf-8")
    pinned = {
        name: re.findall(r"pip install [^\n]*\bpillow==([0-9.]+)", job(ci, name))
        for name in ("rust-linux", "rust-compare-linux", "appimage")
    }
    assert all(len(found) == 1 for found in pinned.values()), pinned
    assert len({found[0] for found in pinned.values()}) == 1, pinned
    # (no other job takes Pillow's libraries for what is shipped)
    names = re.findall(r"^  ([a-z][a-z0-9-]*):$", ci[ci.index("\njobs:\n") :], re.M)
    assert [name for name in names if "pillow.libs" in job(ci, name)] == ["appimage"]
