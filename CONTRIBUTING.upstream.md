# Contributing

Thanks for helping! The most valuable contributions right now:

1. **Testing hardware.** Own a panel? Run `libre-panel doctor` and attach the
   report to a "panel support" issue — every passing report turns a model
   from *unverified* into *supported*.
2. **Themes.** Build one in the editor and share it (with a license for any
   fonts/images you include): *Export…* on its card in *Start → Themes* gives the zip,
   and [community/themes/README.md](community/themes/README.md) says how to add it to the
   community themes the app lists. After changing a built-in theme,
   `python tools/readme_images.py` renders the pictures in `docs/images`
   again.
3. **Drivers** for the families marked *planned* in [docs/HARDWARE.md](docs/HARDWARE.md).

## Development

Libre Panel is written in Rust (`rust/`, [docs/RUST.md](docs/RUST.md)); Python is its plugin
host and the tests beside the crates' own.

```bash
git clone https://github.com/syntensa/libre-panel
cd libre-panel
# Linux: sudo apt-get install libgtk-3-dev libwebkit2gtk-4.1-dev (the window), as CI does
cargo build --release --manifest-path rust/Cargo.toml
cargo test --release --manifest-path rust/Cargo.toml
python -m venv .venv && . .venv/bin/activate     # Windows: .venv\Scripts\activate
pip install -e ".[dev]"
pytest                                           # (with lp-check from rust/target/release)
ruff check . && ruff format --check .
rust/target/release/libre-panel editor
```

Many comparisons (`tests/test_rust_*.py`) hold the app to its own answers as last recorded,
kept as digests in `tests/golden`: a change that is meant to be seen there is accepted by
recording them anew, with `LP_GOLDEN=record` (this system's) or CI's run by hand with
"answers" (both systems, `python tests/golden.py take <folder>`; see `tests/golden.py`).

CI (`.github/workflows/ci.yml`) runs what a commit needs, chosen by what it differs in from
`main` (a pull request: from its base), not by what the last push changed: a newer push
cancels the run before it, and what was in that push is still tested. `tools/ci_jobs.py`
maps each path to the jobs that read it (`python tools/ci_jobs.py docs/RUST.md` says which):
writing (`docs/`, `CHANGELOG.md`) runs ruff and the Python tests; the website's live panel
(`site/live/`) also the website's tests in a browser (the job `site`, a few minutes); a
change anywhere else, a path the map does not know, a change of the workflows, a run by hand
and a release's run build everything and run every comparison (the Rust programs are built
once for each system, in the jobs `rust-linux` and `rust-windows`, and compared in parts side
by side in `rust-compare-linux` and `rust-compare-windows`, each system's as soon as its own
programs are built; rustfmt, clippy and the crates' own tests run beside them in
`rust-check`). On `main` a commit that already passed on another branch is not run again. A
new top-level folder needs its line in the map (`tests/test_ci_jobs.py` says so).

CI keeps between runs what comes out the same every time, each under a key of everything that
could change it, and takes it only where that key is the same: the programs
`packaging/fetch_tools.py` downloads; on Windows the sources of libjpeg-turbo, libwebp and
FreeType and the DLLs `packaging/windows/build_libs.py` builds of them (a change of that script,
of the sources or of the runner's Windows image builds them anew); and the Rust dependencies as
the jobs `rust-linux` and `rust-windows` compiled them, without the workspace's own crates
(`tools/ci_deps.py`; a new `rust/Cargo.lock`, compiler or runner image compiles them anew). A
release's run takes neither the libraries nor the dependencies from a run before: it builds
them from their sources (`docs/RELEASING.md`).

Please keep pull requests focused, add tests for behaviour changes, and run the
checks above. By contributing you agree that your work is licensed under
GPL-3.0-or-later.

## Hardware safety

Drivers only use display commands (frames, brightness, sync). Never add
firmware, restart or storage commands without a documented, reversible reason
and a hardware test. When in doubt, ask in an issue first.

## Where things live

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
