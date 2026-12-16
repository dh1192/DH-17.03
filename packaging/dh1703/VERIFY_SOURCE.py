#!/usr/bin/env python3
"""Read-only integrity and filename checks for the DH 17.03 source snapshot.

Requires Python 3.10+; does not read credential contents, build, fetch, or modify files.
This is not a comprehensive security, licensing, or runtime audit.
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "packaging" / "dh1703" / "manifests" / "source-overlay-final.json"
PRIVATE_DIRS = {"ai-profiles", ".codex", ".claude", ".gemini", ".antigravity", ".agy", ".ssh", "secrets", "private-themes", "user-themes"}
PRIVATE_NAMES = {"auth.json", "credentials.json", "token.json", "tokens.json", "oauth_creds.json", "auth_tokens.json", "config.toml.local", "workers.dpapi", "workers.staging.json", "slots.json", "agy_slots.json"}
PRIVATE_SUFFIXES = {".pem", ".pfx", ".p12", ".key"}
OUTPUT_DIRS = {".git", "target", "__pycache__", ".venv", "venv", "node_modules", ".pytest_cache"}
MAX_GIT_BYTES = 100 * 1024 * 1024


def main() -> int:
    problems: list[str] = []
    print(f"DH 17.03 source root: {ROOT}")
    try:
        records = json.loads(MANIFEST.read_text(encoding="utf-8-sig"))
        if not isinstance(records, list) or len(records) != 92:
            raise ValueError("Expected 92 records for this snapshot")
        seen: set[str] = set()
        for record in records:
            name = record["path"]
            rel = PurePosixPath(name)
            if rel.is_absolute() or ".." in rel.parts or name in seen or "\\" in name or ":" in name:
                raise ValueError(f"Unsafe or repeated manifest path: {name}")
            seen.add(name)
            p = ROOT.joinpath(*rel.parts)
            if not p.is_file() or p.is_symlink() or not p.resolve().is_relative_to(ROOT):
                problems.append(f"Missing or unsafe pinned path: {name}")
                continue
            actual = hashlib.sha256(p.read_bytes()).hexdigest()
            if actual.lower() != record["sha256"].lower():
                problems.append(f"Pinned checksum mismatch: {name}")
        if not problems:
            print(f"PINNED_SOURCE_PASS {len(records)}/{len(records)}")
    except (OSError, ValueError, KeyError, TypeError) as exc:
        problems.append(f"Manifest check failed: {exc}")

    # Inspect names and sizes only. Never load possible private files.
    files = 0
    largest = (0, "")
    for p in ROOT.rglob("*"):
        rel = p.relative_to(ROOT)
        parts = [part.casefold() for part in rel.parts]
        if any(part in OUTPUT_DIRS for part in parts):
            continue
        if p.is_symlink():
            problems.append(f"Unexpected symlink: {rel.as_posix()}")
            continue
        if not p.is_file():
            continue
        files += 1
        name = p.name.casefold()
        if any(part in PRIVATE_DIRS for part in parts[:-1]) or name in PRIVATE_NAMES or name == ".env" or name.startswith(".env.") or p.suffix.casefold() in PRIVATE_SUFFIXES:
            problems.append(f"Possible private file (review; not read): {rel.as_posix()}")
        size = p.stat().st_size
        largest = max(largest, (size, rel.as_posix()))
        if size > MAX_GIT_BYTES:
            problems.append(f"File exceeds ordinary GitHub limit: {rel.as_posix()}")
    print(f"Scanned {files} file names; largest {largest[0] / (1024*1024):.2f} MiB: {largest[1]}")
    if problems:
        for problem in problems:
            print(f"FAIL: {problem}")
        print("DH1703_SOURCE_VERIFY_FAILED")
        return 1
    print("DH1703_SOURCE_VERIFY_PASS")
    print("Static checks only. Review staged content, asset licenses and runtime tests separately.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
