# Release checklist — DH 17.03

Use for a public Windows binary release, not simply a private source backup. At the time of this snapshot, fresh combined source build and setup generation remain unverified. Do not mark unchecked items as passed without evidence.

## Source & compliance

- [ ] Assign version/tag; record base commit and change list. Keep `LICENSE`, `NOTICE.md` and corresponding source/build scripts.
- [ ] Review all media, fonts, icons, sample themes and third-party component rights. Resolve asset/source-distribution gaps before public sharing.
- [ ] Review dependency pins, signatures where applicable, notices and exact dependency source obligations. Include dependency license records and corresponding source as required.
- [ ] Run `VERIFY_SOURCE.py`; review intentional changes and update manifests only with approval; check Git line endings and clone result.
- [ ] Review staged paths, content and generated package for credentials, email/path information, private HUY BAO media and personal configs. No auth directories, token URLs, secrets, logs or private themes in public assets.

## Build & package

- [ ] Clean Windows x64 toolchain, official dependency downloads, locked Cargo/NuGet, targeted tests and full selected build.
- [ ] Build sensorhost, native render DLLs, bundled FFmpeg; verify checksums and test fixture renders for CLI/windowed binaries.
- [ ] Generate standard `DH_17.03_Setup.exe` without `-IncludePersonalTheme`; verify `DH1703_SINGLE_INSTALLER_PASS`, SHA-256, exact build/source provenance. Sign app/setup if supported; document unsigned status otherwise.
- [ ] Archive build log without private data. Compare installer content to manifest; hash alone does not prove reproducibility or signature.

## Runtime acceptance (record environment and pass/fail)

| Test | Acceptance evidence | Status at snapshot |
| --- | --- | --- |
| Clean install Windows x64 | Setup completed, launch, no missing DLL; expected UAC only for service/driver | Pending |
| Upgrade | Existing theme/settings kept; no duplicate tray/autostart | Pending for combined setup |
| Uninstall | App/shortcut/autostart removed; shared service not blindly removed | Pending |
| MAJESTY detection and orientations | Correct VID/PID, output at 0/90/180/270° as applicable | Pending full matrix |
| Sensor service | Actual CPU/GPU readings where supported; reachable; live data consistency; missing stays missing | One development PC observed; full matrix pending |
| Motion | Video changes across frames and loops; verify Start and physical display, sleep/resume and CPU/USB load | Pending |
| Beep/disconnect | USB diagnostics, no unexplained reconnect loop in controlled test | Pending |
| AI CLI | Valid, expired, logged out, wrong identity; each profile isolated; 5h/week/reset fields correct | agy live CLI observed; multi-profile matrix pending |
| Auth & privilege | Normal app/CLI user, secrets redacted, no inherited updater action | Static intent; runtime security review pending |

## Publish & archive

- [ ] Tag the exact source commit used for the binary. Keep the artifact's SHA-256 and release notes with limitations.
- [ ] Publish to this repo's Releases (initially draft/prerelease). Never upload private installer/theme into a public release. Do not activate old upstream workflow or website deployment.
- [ ] Test download and verify hash. Keep rollback artifacts and private backup separately; don't claim stable before all required gates pass.

See [BUILD.md](BUILD.md), [GITHUB_UPLOAD.md](GITHUB_UPLOAD.md), [PROVENANCE.md](PROVENANCE.md), [verification log](docs/dh1703/VERIFICATION.md).
