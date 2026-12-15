# Verification status — 2026-12-15

This is an evidence register, not a certificate. Runtime evidence below is from user-reported Windows command output and screenshots during development; not a new execution in this documentation update.

## Observed historical evidence

| Stage | Evidence | Scope |
| --- | --- | --- |
| Stage 1 | `STAGE1_BUILD_GATE_PASS` | Targeted Rust checks/tests and debug build; not hardware validation |
| Stage 2A | 25 service tests passed, 0 failed, `STAGE2A_BUILD_GATE_PASS` | Updater/quota changes at that stage |
| Stage 2B1 | 30 passed, `STAGE2B1_BUILD_GATE_PASS` | Codex profiles |
| Stage 2B2A | 34 passed, `STAGE2B2A_BUILD_GATE_PASS` | Claude profiles |
| Stage 2B2B | 39 passed, `STAGE2B2B_BUILD_GATE_PASS` | Multi-profile state |
| Stage 3A | 45 passed, `STAGE3A_BUILD_GATE_PASS` | Antigravity integration |
| CLI | `AGY_LOGIN_EXIT=0`, `agy usage --json` success | One live session returned grouped quota/reset; no personal quota values reproduced here |
| Native runtime | `NATIVE_DLL_INSTALL_PASS`, 3 preview passes, `RUNTIME_RENDER_GATE_PASS` | Demo still frames 480×320, 1920×480, 1920×462 |
| Personal Edition | UI screenshot of running app after install recovery | User's machine, not a clean-machine setup test |
| Rotation/update | DH 17.03 UI screenshot with four rotation choices | UI available, full orientation matrix not tested |
| Sensors | Screenshot of `sensor service` and CPU sensors `reachable`, later readings | One PC; not certification of all values/models |
| Video Fix | Preview of MP4 background with overlays after prior format error | Still image decoded; user reported video did not move. Physical motion pending |
| Single installer | ISCC.exe not found in last supplied output | Packaging blocked at compiler detection; no verified single setup EXE yet |

## This documentation delivery

The input was `DH_17.03_Source_GitHub.zip`, a consolidated source archive. A local static audit checked its 71-file manifest and retained the exact runtime sources and lockfiles. Repository-level documentation, Git attributes/ignore rules, issue templates, and `VERIFY_SOURCE.py` were added/updated. No Windows binaries were compiled or installed here. The archive QA report `QA_REPORT.txt` records the actual checks performed for this documentation package.

## Pending

- Build and package the final consolidated source with Inno, test clean installation, upgrade/uninstall and autostart.
- Validate actual sensor values and missing states across hardware.
- Verify sustained physical video motion and loop, sleep/resume, USB stability and audible beep behavior.
- Verify multiple authorized live Codex and Claude profiles including incorrect identity, reset/expiry and error isolation. Google AI remains one current CLI session.
- Verify public redistribution rights/licenses, corresponding sources and code-signing/release practice.

Do not infer a PASS for later stages from older tests. Use [Release checklist](../../RELEASE_CHECKLIST.md) for evidence requirements and [Roadmap](../../ROADMAP.md) for next work.
