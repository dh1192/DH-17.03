# Provenance, licensing & asset review / Nguồn gốc và giấy phép

## Source identity

- Upstream: https://github.com/syntensa/libre-panel
- Pinned base: `426db4f00877979ea2b6d8e1006ac276e45f093e` (Libre Panel v0.9.9).
- Base archive SHA-256 recorded in source audit: `5ad4798a787e9cc97ef6c51adabee8233f74759c8f93f68d1a382d6049b37af7`.
- Consolidated overlays: DuyHai_AI_Monitor_v0.1_Build_v2, DH_17.03_Update, DH_17.03_Sensor_Update, DH_17.03_Video_Update, DH_17.03_Video_Fix. Earlier stages were incorporated in Build V2.
- [Source audit](packaging/dh1703/SOURCE_AUDIT.json) and [71-file overlay manifest](packaging/dh1703/source-overlay-final.json); [runtime manifest](packaging/dh1703/runtime-data-manifest.json).
- Documentation package adds DH docs, examples, Git safeguards, issue templates and verifier; preserves runtime sources and lockfiles byte-for-byte relative to the supplied consolidated source ZIP.

A source snapshot is not the original Git history. Its first commit in the new repo should describe the derivative and base commit, not pretend to have authored the upstream work. Existing upstream source and comments remain attributed.

## License

Project GPL-3.0-or-later, see [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md). Preserve existing copyright and license texts, source references and notices on modifications. Software names and trademarks belong to their respective owners. The DH project is independent and does not claim vendor/provider endorsement. The internal legacy names, service registration, protocol IDs and environment variables are retained for compatibility; they are not a claim that the program is the original product.

The installer also uses third-party components such as Rust crates, FFmpeg, FreeType, libjpeg-turbo, libwebp, LibreHardwareMonitorLib, optional PawnIO and Windows runtime components. Follow their respective licenses and distribution conditions. Before distributing binary builds, provide the exact corresponding source/build scripts as required, including applicable third-party source obligations. A URL to a dependency alone may not meet all obligations. The runtime packaging script copies available notices, and source build generates a Rust license report; a full license/source-compliance audit is still required. See [release checklist](RELEASE_CHECKLIST.md). Do not delete notices to hide upstream provenance.

## Media and assets

| Material | Handling in this snapshot |
| --- | --- |
| DH native Chánh Huy Bảo/Multi Accounts backgrounds and icons | Retained from the supplied source tree for compatibility. Do not infer that all images have verified public redistribution rights; maintainer must verify rights or replace them before public release. |
| Upstream docs/media, community themes, fonts and site files | Retained as upstream reference/runtime inputs. Preserve embedded notices; independently review applicable licenses, trademarks and redistribution rights. The old website is not a DH deployment. |
| Personal HUY BAO user-edited theme and uploaded MP4 | Not included in this source archive; export/store privately. Optional installer flag includes only the selected theme after local review. |
| Documentation overview | Newly authored schematic, no live readings; sample is not a hardware benchmark. |
| Sensor service screenshot | Cropped development UI showing service mode and driver status, no account identifiers or personalized background. Illustrative evidence for one development PC. |

If rights are unclear, keep the repository private until resolved. A private backup is not a grant of distribution rights. Do not upload artwork/video/font files from a personal library indiscriminately. Keep a manifest of verified source, license and permission for public assets; replace or exclude anything not cleared for distribution.

## Historical documentation

[README.upstream.md](README.upstream.md), [README.de.md](README.de.md), [CHANGELOG.upstream.md](CHANGELOG.upstream.md), [SECURITY.upstream.md](SECURITY.upstream.md), [CONTRIBUTING.upstream.md](CONTRIBUTING.upstream.md), and the existing `docs/` references remain as upstream records. Archived Actions and templates under `docs/upstream/` are not activated. Use DH-specific docs at the repository root and `docs/dh1703/` for DH setup, support and release procedures.
