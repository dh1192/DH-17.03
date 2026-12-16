# Security / Bảo mật — DH 17.03

## Supported versions

This repository is a development snapshot (0.1.0), not a security-certified release. No security response SLA is promised. Update and verify official AI CLI/tool dependencies; do not enable the inherited upstream app updater for this derivative.

## Trust boundaries

- The main app, editor and AI CLI subprocesses should run as a normal Windows user. Elevation is reserved for explicitly authorized hardware service/driver operations. `LibrePanelSensors` is a separate privileged Windows service; keep its executable and dependencies in a protected system directory. Do not replace them from untrusted folders.
- Editor server is intended for local loopback, with per-run access credentials. Do not share its tokenized URL, expose it to LAN/Internet, or disable authentication. Do not install unknown themes, plugins or hooks. Review local scripts before executing them.
- Codex/Claude are polled via their official CLIs with separate profile directories (`CODEX_HOME`, `CLAUDE_CONFIG_DIR`) and identity checks. Antigravity monitors up to 5 slots via the official `agy` CLI (Slot 1 on the current user; Slots 2–5 optionally isolated under hidden standard local Windows worker accounts `dh_agy_slot2..5` with DPAPI-encrypted worker credentials in `%LOCALAPPDATA%\DH1703\AGYSlots\workers.dpapi`). DH does not read or store Google OAuth tokens, Chrome cookies, or user passwords. Do not use credentials or accounts without permission, scrape private tokens, or circumvent provider limits.
- `auth.json`, `credentials.json`, `workers.dpapi`, `workers.staging.json`, `slots.json`, CLI homes, account emails, local config, logs, private themes and installer copies containing personal assets must not be committed. `.gitignore` is not a security boundary; review staged files and diff before pushing. If a secret has already been shared, rotate/revoke it with the provider and remove it from Git history as appropriate. Deletion in a later commit alone is insufficient.
- Use official dependency sources with pinned hashes; for PawnIO check Authenticode and require consent. The application installer itself is not code-signed by this project. Hashes do not establish trust in the author.

## Report a vulnerability

Do not publish exploit details, access URLs, credentials, sensitive logs or personal configuration in a public issue. Use this repository's private vulnerability reporting under GitHub Security if the owner enables it, or contact the repository owner through a private channel. There is no verified security contact address in this snapshot. For a bug specific to upstream, contact that project separately after confirming it is not a DH change.

Include version/commit, affected feature, minimal sanitized reproduction, impact and mitigation if known. Share only redacted evidence. Do not test against others' accounts or devices without permission. The maintainer should acknowledge when possible, assess severity, fix/test and coordinate disclosure without promising a deadline.

See [PROVENANCE.md](PROVENANCE.md), [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md), and the retained [upstream security policy](SECURITY.upstream.md) for historical context only.

**Tiếng Việt:** báo lỗi bảo mật riêng cho chủ repo, không dán token/URL editor hoặc thông tin auth lên GitHub. Chỉ service/driver được yêu cầu UAC, không nâng quyền app/AI. Không tự tắt bảo mật Windows hoặc kiểm tra checksum để vượt lỗi.
