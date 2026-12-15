# Contributing to DH 17.03

Thank you for helping. This is a derivative project; use this repository's issues/branches, not the upstream issue templates or deployment workflow. See [README.md](README.md), [BUILD.md](BUILD.md) and [PROVENANCE.md](PROVENANCE.md).

## Workflow

1. Start from the current main commit/tag in your own clone. Keep one change per branch, with a clear scope. Open an issue for a major change first.
2. Run `python packaging/dh1703/VERIFY_SOURCE.py` (or `py -3`) on the unmodified release baseline. Record the snapshot/tag you started from.
3. Make the smallest correct change. Add tests for regressions; do not remove gates or fabricate measurements. Follow existing Rust/JS/C# style. For a code change to a pinned file, the old manifest should fail until a maintainer reviews and deliberately updates it for a new release.
4. Run relevant locked Rust tests/build from [BUILD.md](BUILD.md), native DLL and sensorhost build where affected, and UI syntax tests. For changes affecting hardware or AI, include real runtime tests on authorized accounts/devices; fixture tests do not replace them. Keep test secrets outside Git.
5. Update documentation and CHANGELOG. Review `git status`, `git diff`, and `git diff --cached` before commit. Preserve attribution and third-party licenses.
6. Submit a focused pull request with expected/actual results, test logs without sensitive content, and any limitations. No automated upstream CI/release jobs are active; do not claim CI pass without a run.

## Hardware and AI safety

Avoid firmware modifications, arbitrary USB reset/re-enumeration, broad driver removals or forced elevation. Preserve compatibility paths and backup/migration behavior. AI integrations must use authorized official interfaces; validate identity before displaying quota. No password/token collection, login bypass or quota circumvention. Keep poll frequency bounded. Mark missing and stale data honestly.

## Themes and media

Only submit assets with redistribution rights; declare authorship/source/license for images, videos, fonts and other bundled content. Do not include personal settings, real account identifiers or private theme assets. Include a 1920 × 462 preview or clear reproduction; label simulated examples. Review GPL and third-party terms with the maintainer before distributing a binary.

## Licensing and reporting

Contributions are intended for GPL-3.0-or-later, with compatible terms for included assets. See [LICENSE](LICENSE), [NOTICE.md](NOTICE.md), [SECURITY.md](SECURITY.md). The [upstream contributing guide](CONTRIBUTING.upstream.md) is kept for reference; its CI and contact instructions are not DH policy.
