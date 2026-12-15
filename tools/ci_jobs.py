"""Which of CI's jobs a commit needs (.github/workflows/ci.yml, its job `changes`).

    python tools/ci_jobs.py              # in CI: lint=, test=, site=, build= into $GITHUB_OUTPUT
    python tools/ci_jobs.py PATH...      # what a change of these files would run

The jobs are chosen by what the commit differs in from main, not by what the last push
changed: a newer push to a branch cancels the run of the one before, and everything on the
working branch that main does not have yet has not passed yet. RULES maps each path to the
jobs that read it; a path it does not know runs everything, and so does a commit whose
difference cannot be worked out (a shallow checkout, no main, any error), a run by hand and a
run for another workflow (release.yml). On main every commit runs everything, unless this
workflow already passed for the very same commit on another branch: main is only moved
forward to such commits (docs/RELEASING.md), and that run is its verdict.

Needs nothing but Python and git (and gh, on main), so that the job is done in seconds.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from collections.abc import Callable, Iterable
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAIN = "main"

# The switches ci.yml's jobs follow. "build" is the Rust app, the engine, the sensor service
# and the plugin host with every comparison and the downloads built of them and tried (jobs
# rust-*, rust-compare-*, engine, sensor-host, plugin-host, try, appimage); "site" the website's
# tests in a browser; "test" the Python tests on every Python and system; "lint" ruff.
GROUPS = ("lint", "test", "site", "build")
EVERYTHING = frozenset(GROUPS)
NOTHING: frozenset[str] = frozenset()
TESTS = frozenset({"lint", "test"})
WEBSITE = frozenset({"lint", "test", "site"})

# A path, or a folder ending in "/", and what a change there runs: the longest that holds for
# a path decides. Every path of the repository is under one of these (tests/test_ci_jobs.py),
# so that a new folder is placed here before its first change, and anything else runs
# everything. Only what no test of the Rust app reads may run less than everything: the
# crates' comparisons and the app's browser tests read the website's pages and stylesheet
# (test_branding.py, test_readme_media.py), the README, NOTICE.md, docs/images, docs/media,
# .gitignore and the issue forms.
RULES: dict[str, frozenset[str]] = {
    # a shared theme beside the list: no test reads it (ci.yml's paths-ignore)
    "community/themes/": NOTHING,
    # the website's live panel (made by tools/web_panel.py) and the tests of the website alone
    "site/live/": WEBSITE,
    "tests/test_pages.py": WEBSITE,
    "tests/test_site_live.py": WEBSITE,
    # writing that tests/test_pages.py checks the links of and nothing builds from
    "docs/": TESTS,
    "CHANGELOG.md": TESTS,
    "CODE_OF_CONDUCT.md": TESTS,
    "CONTRIBUTING.md": TESTS,
    "SECURITY.md": TESTS,
    # the pictures and clips: the README's tests draw them, the crates' read the clips
    "docs/images/": EVERYTHING,
    "docs/media/": EVERYTHING,
    "site/": EVERYTHING,
    ".github/": EVERYTHING,
    ".gitattributes": EVERYTHING,
    ".gitignore": EVERYTHING,
    "LICENSE": EVERYTHING,
    "NOTICE.md": EVERYTHING,
    "README.md": EVERYTHING,
    "README.de.md": EVERYTHING,
    "data/": EVERYTHING,
    "engine/": EVERYTHING,
    "packaging/": EVERYTHING,
    "pyproject.toml": EVERYTHING,
    "rust/": EVERYTHING,
    "sensorhost/": EVERYTHING,
    "setup.py": EVERYTHING,
    "src/": EVERYTHING,
    "tests/": EVERYTHING,
    "tools/": EVERYTHING,
}


def rule_for(path: str) -> str | None:
    """The rule that holds for a path (relative, with "/"), the longest; None: none does."""
    holding = [rule for rule in RULES if path == rule or rule[-1] == "/" and path.startswith(rule)]
    return max(holding, key=len, default=None)


def jobs_for(paths: Iterable[str]) -> frozenset[str]:
    """What a change of these paths runs: what their rules say, everything for one no rule
    knows."""
    chosen: set[str] = set()
    for path in paths:
        rule = rule_for(path)
        chosen |= EVERYTHING if rule is None else RULES[rule]
    return frozenset(chosen)


def git(*args: str) -> str:
    done = subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=True)
    return done.stdout.strip()


def passed_elsewhere(sha: str) -> str:
    """The address of a run of this workflow that passed for this commit pushed to another
    branch than main, or "" for none."""
    repository = os.environ["GITHUB_REPOSITORY"]
    asked = (f"repos/{repository}/actions/workflows/ci.yml/runs"
             f"?head_sha={sha}&status=success&event=push&per_page=100")  # fmt: skip
    done = subprocess.run(["gh", "api", asked], check=True, capture_output=True, text=True)
    for run in json.loads(done.stdout)["workflow_runs"]:
        if run["head_sha"] == sha and run["conclusion"] == "success" and run["head_branch"] != MAIN:
            return run["html_url"]
    return ""


def choose(
    env: dict[str, str],
    run_git: Callable[..., str] = git,
    elsewhere: Callable[[str], str] = passed_elsewhere,
) -> tuple[frozenset[str], str]:
    """The jobs this run needs and why, from the run's variables (GITHUB_*)."""
    event = env.get("GITHUB_EVENT_NAME", "")
    ref = env.get("GITHUB_REF", "")
    sha = env.get("GITHUB_SHA", "")
    workflow = env.get("GITHUB_WORKFLOW_REF", "")
    # (in a workflow another one calls, GitHub's variables are the caller's)
    if "/.github/workflows/ci.yml@" not in workflow:
        return EVERYTHING, f"run for another workflow ({workflow or 'none named'}): everything"
    if event not in ("push", "pull_request"):
        return EVERYTHING, f"{event or 'no event'}: everything"
    if event == "push" and not ref.startswith("refs/heads/"):
        return EVERYTHING, f"{ref or 'no ref'} is no branch: everything"
    if run_git("rev-parse", "--is-shallow-repository") != "false":
        return EVERYTHING, "the history is shallow: everything"
    if event == "push" and ref == f"refs/heads/{MAIN}":
        run = elsewhere(sha)
        if run:
            return NOTHING, f"{sha} passed already on another branch: {run}"
        return EVERYTHING, f"{MAIN}, and {sha} passed on no other branch: everything"
    if event == "push":
        base = run_git("merge-base", f"refs/remotes/origin/{MAIN}", "HEAD")
        against = f"{MAIN} (from {base[:12]})"
    else:
        # (a pull request's run is of its merge into its base: the base is its first parent)
        commit, *parents = run_git("rev-list", "--parents", "-n", "1", "HEAD").split()
        if len(parents) != 2:
            return EVERYTHING, f"{commit[:12]} is no merge of the pull request: everything"
        base = parents[0]
        against = f"the pull request's base ({base[:12]})"
    changed = run_git("diff", "--no-renames", "--name-only", base, "HEAD").splitlines()
    chosen = jobs_for(changed)
    unknown = sorted(path for path in changed if rule_for(path) is None)
    said = f"{len(changed)} files differ from {against}"
    if unknown:
        said += f"; not in tools/ci_jobs.py's rules, so everything: {', '.join(unknown[:10])}"
    return chosen, said


def main(argv: list[str]) -> int:
    if argv[1:]:
        chosen = jobs_for(argv[1:])
        print(" ".join(group for group in GROUPS if group in chosen) or "nothing")
        return 0
    try:
        chosen, said = choose(dict(os.environ))
    except Exception as error:  # (whatever it is: everything runs, and the log says why)
        chosen, said = EVERYTHING, f"the difference could not be worked out ({error!r}): everything"
    lines = [f"{group}={'true' if group in chosen else 'false'}" for group in GROUPS]
    print(said)
    print("\n".join(lines))
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write("\n".join(lines) + "\n")
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            ran = ", ".join(group for group in GROUPS if group in chosen) or "nothing"
            summary.write(f"**Jobs:** {ran}\n\n{said}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
