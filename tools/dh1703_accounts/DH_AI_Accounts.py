#!/usr/bin/env python3
"""DH 17.03 Account Manager - local companion, Python 3.10+, stdlib only."""
from __future__ import annotations

import argparse
import ctypes
import http.client
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import threading
import time
from datetime import datetime
from pathlib import Path
from urllib.parse import urlsplit

MAX_PROFILES = 4
LIMIT = 4 * 1024 * 1024
PROFILE_ID = re.compile(r"[A-Za-z0-9_-]{1,32}\Z")
EMAIL = re.compile(r"[^\s|@\x00-\x1f\x7f]+@[^\s|@\x00-\x1f\x7f]+\Z")
PROVIDERS = {"codex": "ChatGPT / Codex", "claude": "Claude Code"}
OS_ENV = frozenset("PATH PATHEXT SYSTEMROOT WINDIR SYSTEMDRIVE COMSPEC TEMP TMP TMPDIR USERPROFILE HOME HOMEDRIVE HOMEPATH APPDATA LOCALAPPDATA PROGRAMDATA PROGRAMFILES PROGRAMFILES(X86) PROGRAMW6432 USER USERNAME LOGNAME LANG LC_ALL".split())
PREFIX = "services.agents."

class ToolError(Exception):
    pass


def confirm(prompt: str, default: bool = False) -> bool:
    ans = input(prompt + (" [Y/n]: " if default else " [y/N]: ")).strip().lower()
    return (default if not ans else ans in {"y", "yes", "c", "co", "có"})


def valid_id(value: str) -> bool:
    return bool(PROFILE_ID.fullmatch(value))


def valid_email(value: str) -> bool:
    return len(value) <= 254 and bool(EMAIL.fullmatch(value))


def local_folder(value: str) -> bool:
    return (bool(re.match(r"^[A-Za-z]:[\\/]", value)) if os.name == "nt" else Path(value).is_absolute()) and len(value) <= 1024 and "|" not in value and not any(ord(c) < 32 or ord(c) == 127 for c in value)


def folder_key(value: str) -> str:
    return os.path.normcase(str(Path(value).resolve(strict=False)))


def parse_rows(options: dict, provider: str) -> tuple[list[str], str]:
    rows = options.get(provider + "_profiles", [])
    active = options.get(provider + "_active_profile", "")
    if not isinstance(rows, list) or not isinstance(active, str):
        raise ToolError(f"Cấu hình {provider} không hợp lệ. Sửa hồ sơ trong Settings trước.")
    ids, dirs, emails = set(), set(), set()
    for row in rows:
        if not isinstance(row, str):
            raise ToolError(f"Hồ sơ {provider} không hợp lệ.")
        parts = [p.strip() for p in row.split("|")]
        if len(parts) != 3 or not valid_id(parts[0]) or not local_folder(parts[1]) or not valid_email(parts[2]):
            raise ToolError(f"Hồ sơ {provider} có ID, thư mục hoặc email không hợp lệ.")
        a,b,c = parts[0].lower(), folder_key(parts[1]), parts[2].lower()
        if a in ids or b in dirs or c in emails:
            raise ToolError(f"Hồ sơ {provider} đang bị trùng ID, thư mục hoặc email.")
        ids.add(a); dirs.add(b); emails.add(c)
    if (rows and active.lower() not in ids) or (not rows and active):
        raise ToolError(f"Hồ sơ chính {provider} không hợp lệ. Chọn lại trong Settings.")
    return list(rows), active


def append_profile(options: dict, provider: str, name: str, home: str, email: str) -> dict:
    rows, active = parse_rows(options, provider)
    other = "claude" if provider == "codex" else "codex"
    others, _ = parse_rows(options, other)
    if len(rows) >= MAX_PROFILES or len(others) > MAX_PROFILES:
        raise ToolError("DH 17.03 hỗ trợ tối đa 4 hồ sơ mỗi nhà cung cấp trong chế độ đồng thời.")
    if not valid_id(name) or not local_folder(home) or not valid_email(email):
        raise ToolError("ID, đường dẫn hoặc email không hợp lệ.")
    for row in rows:
        a,b,c = [p.strip() for p in row.split("|")]
        if a.lower() == name.lower() or folder_key(b) == folder_key(home) or c.lower() == email.lower():
            raise ToolError("ID, thư mục hoặc email đã được đăng ký. Không ghi đè hồ sơ cũ.")
    rows.append(f"{name} | {home} | {email}")
    return {PREFIX + provider + "_profiles": rows,
            PREFIX + provider + "_active_profile": active or name,
            PREFIX + provider + "_usage": True,
            PREFIX + "multi_profile_usage": True}


class LocalApp:
    def __init__(self, settings: Path):
        self.settings = settings

    def _endpoint(self) -> tuple[int, str]:
        # Same per-user private editor capability as DH's own window/tray.
        # Never use this secret as an AI credential or put it in a URL/log.
        try:
            private = json.loads((self.settings / "private" / "editor.json").read_text(encoding="utf-8-sig"))
            inst = json.loads((self.settings / "instance.json").read_text(encoding="utf-8-sig"))
            pid, port, token = private["pid"], private["port"], private["token"]
            url = urlsplit(inst["editor"])
            if type(pid) is not int or pid <= 0 or inst.get("pid") != pid:
                raise ValueError()
            if type(port) is not int or not 1 <= port <= 65535 or url.scheme != "http" or url.hostname != "127.0.0.1" or url.port != port or url.username or url.password or url.query or url.fragment or url.path not in ("", "/"):
                raise ValueError()
            if not isinstance(token, str) or not re.fullmatch(r"[A-Za-z0-9_-]{16,200}", token):
                raise ValueError()
        except (OSError, KeyError, ValueError, TypeError, AttributeError):
            raise ToolError("Không tìm thấy phiên DH 17.03 hợp lệ. Mở DH 17.03 bình thường rồi thử lại.") from None
        return port, token

    def call(self, method: str, path: str, body=None) -> dict:
        port, token = self._endpoint()
        if path not in {"/api/settings", "/api/plugins/control/services/enable"} and not (method == "GET" and path == "/api/ai/setup"):
            raise ToolError("Đường dẫn API không được phép.")
        # http.client connects directly to loopback; no proxy, redirect or token printing.
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=20)
        try:
            data = None if body is None else json.dumps(body, ensure_ascii=True).encode("utf-8")
            conn.request(method, path, body=data, headers={"X-Libre-Panel": token, "Content-Type":"application/json"})
            res = conn.getresponse()
            raw = res.read(LIMIT + 1)
            if res.status != 200 or len(raw) > LIMIT:
                raise ToolError(f"DH 17.03 từ chối yêu cầu (HTTP {res.status}). Mở lại app/Settings và kiểm tra cấu hình.")
            answer = json.loads(raw)
            if not isinstance(answer, dict):
                raise ValueError()
            return answer
        except (OSError, http.client.HTTPException, ValueError):
            raise ToolError("Không kết nối được API cục bộ DH 17.03. Không báo thành công khi chưa xác minh.") from None
        finally:
            conn.close()

    def read(self) -> tuple[dict, list[str]]:
        res = self.call("GET", "/api/settings")
        try:
            services = res["config"]["services"]
            opts = services["options"].get("agents", {})
            enabled = services["enabled"]
            if not isinstance(opts, dict) or not isinstance(enabled, list):
                raise TypeError()
            return opts, enabled
        except (KeyError, TypeError, AttributeError):
            raise ToolError("Cấu trúc Settings không tương thích với DH 17.03.") from None

    def backup(self) -> Path:
        source = self.settings / "config.toml"
        if not source.is_file():
            raise ToolError("Không thấy config.toml. Hãy lưu Settings ít nhất một lần rồi thử lại.")
        dest = self.settings / "account-tool-backups" / ("config-" + datetime.now().strftime("%Y%m%d-%H%M%S-%f") + ".toml")
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, dest)
        return dest

    def save(self, changes: dict, expected: dict) -> None:
        before, enabled = self.read()
        if before != expected:
            raise ToolError("Cấu hình AI đã thay đổi trong lúc thao tác. Chưa ghi đè; hãy làm lại.")
        self.backup()
        self.call("POST", "/api/settings", {"set": changes})
        after, enabled = self.read()
        if any(after.get(k[len(PREFIX):]) != v for k,v in changes.items()):
            raise ToolError("Chưa xác nhận được cấu hình đã lưu. Kiểm tra Settings trước khi làm lại.")
        if "agents" not in enabled:
            # Enable via the app's existing control endpoint, not a config-file rewrite.
            self.call("POST", "/api/plugins/control/services/enable", {"service":"agents", "enabled": True})
        verified, enabled = self.read()
        if "agents" not in enabled or any(verified.get(k[len(PREFIX):]) != v for k,v in changes.items()):
            raise ToolError("Hồ sơ có thể đã lưu, nhưng AI activity chưa được xác nhận bật. Kiểm tra Settings.")


def cli_path(name: str) -> Path:
    # Explicitly search absolute PATH entries; Python's Windows which() can
    # prepend the current working directory on older versions.
    search = os.environ.get("PATH", "").split(os.pathsep)
    for directory in search:
        if not directory:
            continue
        base = Path(os.path.expandvars(directory.strip('"')))
        if not base.is_absolute() or not local_folder(str(base)):
            continue
        for suffix in ([".exe", ".cmd", ".bat"] if os.name == "nt" else [""]):
            if name == "agy" and suffix in (".cmd", ".bat"):
                continue
            try:
                p = (base / (name + suffix)).resolve()
                if p.is_file() and local_folder(str(p.parent)):
                    return p
            except OSError:
                continue
    raise ToolError(f"Không tìm thấy {name} trên PATH. Cài CLI chính thức hoặc mở CMD mới rồi thử lại.")


def command(path: Path, args: list[str]):
    if os.name == "nt" and path.suffix.lower() in {".cmd", ".bat"}:
        # Only fixed literal CLI arguments go through cmd. Profile names/paths are
        # passed in environment, never interpolated as shell input.
        if any(c in str(path) for c in ('"','%','!','\r','\n')) or not all(re.fullmatch(r"[A-Za-z0-9_-]+", arg) for arg in args):
            raise ToolError("Đường dẫn CLI không phù hợp để chạy qua CMD.")
        cmd = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "cmd.exe"
        return f'"{cmd}" /d /s /c ""{path}" {" ".join(args)}"', str(cmd)
    return [str(path), *args], None


def scope_env(provider: str, home: Path | None = None) -> dict:
    if provider == "agy":
        # Match the application's restriction; do not silently override API auth.
        if any(os.environ.get(k) for k in ("GEMINI_API_KEY", "GOOGLE_API_KEY", "AGY_ADC_AUTH")):
            raise ToolError("Phiên môi trường đang dùng API key/ADC. DH chỉ theo dõi quota đăng nhập Google AI.")
        return {k:v for k,v in os.environ.items() if k.upper() in OS_ENV}
    env = {k:v for k,v in os.environ.items() if k.upper() in OS_ENV}
    env["CODEX_HOME" if provider == "codex" else "CLAUDE_CONFIG_DIR"] = str(home)
    return env


def stop_child(p: subprocess.Popen) -> None:
    if p.poll() is not None:
        return
    if os.name == "nt":
        try:
            killer = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "taskkill.exe"
            subprocess.run([str(killer), "/PID", str(p.pid), "/T", "/F"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=5)
        except (OSError, subprocess.TimeoutExpired):
            pass
    if p.poll() is None:
        p.kill()
    try:
        p.wait(timeout=5)
    except subprocess.TimeoutExpired:
        pass


def capture(path: Path, args: list[str], env: dict, home: Path, timeout=25) -> tuple[int, str]:
    cmd, exe = command(path, args)
    p = subprocess.Popen(cmd, executable=exe, cwd=home, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    try:
        data, _ = p.communicate(timeout=timeout)
        if len(data) > LIMIT:
            raise ToolError("Phản hồi CLI vượt kích thước cho phép.")
        return p.returncode, data.decode("utf-8", errors="strict")
    except subprocess.TimeoutExpired:
        stop_child(p)
        raise ToolError("CLI hết thời gian phản hồi. Kiểm tra CLI rồi thử lại.") from None
    finally:
        stop_child(p)


def login(path: Path, args: list[str], env: dict, home: Path) -> None:
    print("\nĐăng nhập trên trang chính thức mà CLI mở. Tool không yêu cầu mật khẩu/token.")
    cmd, exe = command(path, args)
    p = subprocess.Popen(cmd, executable=exe, cwd=home, env=env)
    try:
        status = p.wait()
        if status != 0:
            raise ToolError(f"Đăng nhập chưa hoàn tất (exit {status}). Chưa đăng ký hồ sơ.")
    except KeyboardInterrupt:
        stop_child(p)
        raise ToolError("Đã hủy đăng nhập. Chưa đăng ký hồ sơ.") from None


def version(path: Path, env: dict, home: Path, minimum: tuple[int, int, int] | None = None) -> str:
    code, output = capture(path, ["--version"], env, home)
    match = re.search(r"\b(\d+)\.(\d+)\.(\d+)\b", output)
    if code or not match:
        raise ToolError("Không kiểm tra được phiên bản CLI.")
    found = tuple(map(int, match.groups()))
    if minimum is not None and found < minimum:
        raise ToolError("CLI cần cập nhật lên " + ".".join(map(str, minimum)) + " trở lên.")
    return match.group(0)


def codex_email(path: Path, env: dict, home: Path) -> str | None:
    cmd, exe = command(path, ["app-server"])
    p = subprocess.Popen(cmd, executable=exe, cwd=home, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    messages = queue.Queue(maxsize=64)
    def reader():
        try:
            while True:
                line = p.stdout.readline(1024 * 1024 + 1)
                if not line or len(line) > 1024 * 1024:
                    break
                try:
                    msg = json.loads(line)
                except (ValueError, UnicodeError):
                    continue
                if isinstance(msg, dict):
                    messages.put(msg, timeout=2)
        except (OSError, queue.Full):
            pass
        finally:
            try:
                messages.put(None, timeout=1)
            except queue.Full:
                pass
    reader_thread = threading.Thread(target=reader, daemon=True)
    reader_thread.start()
    deadline = time.monotonic() + 25
    def rpc(request, wanted=None):
        p.stdin.write(json.dumps(request).encode("utf-8") + b"\n")
        p.stdin.flush()
        if wanted is None:
            return None
        while time.monotonic() < deadline:
            try:
                msg = messages.get(timeout=max(0.01, deadline - time.monotonic()))
            except queue.Empty:
                break
            if msg is None:
                break
            if msg.get("id") == wanted:
                result = msg.get("result")
                if isinstance(result, dict) and "error" not in msg:
                    return result
                break
        raise ToolError("Codex app-server không trả kết quả xác minh danh tính hợp lệ.")
    try:
        rpc({"id":1,"method":"initialize","params":{"clientInfo":{"name":"dh1703_account_tool","version":"1.0"}}}, 1)
        rpc({"method":"initialized","params":{}})
        result = rpc({"id":4,"method":"account/read","params":{"refreshToken":False}}, 4)
        if "account" not in result:
            raise ToolError("Codex không cung cấp trạng thái tài khoản.")
        account = result["account"]
        if account is None:
            return None
        if not isinstance(account, dict) or account.get("type") != "chatgpt" or not isinstance(account.get("email"), str) or not valid_email(account["email"]):
            raise ToolError("Chỉ hỗ trợ phiên ChatGPT có email xác minh; không dùng API key.")
        return account["email"]
    except (OSError, BrokenPipeError):
        raise ToolError("Không trao đổi được với Codex app-server.") from None
    finally:
        try:
            p.stdin.close()
        except (OSError, BrokenPipeError):
            pass
        try:
            p.wait(timeout=3)
        except subprocess.TimeoutExpired:
            stop_child(p)
        reader_thread.join(timeout=3)
        if not reader_thread.is_alive() and p.stdout is not None:
            p.stdout.close()


def claude_email(path: Path, env: dict, home: Path) -> str | None:
    code, output = capture(path, ["auth", "status"], env, home)
    try:
        data = json.loads(output)
        if not isinstance(data, dict):
            raise ValueError()
    except ValueError:
        raise ToolError("Claude không trả trạng thái đăng nhập JSON hợp lệ.") from None
    if data.get("loggedIn") is False and code in (0, 1):
        return None
    email, folder = data.get("email"), data.get("configDirectory")
    if code or data.get("loggedIn") is not True or data.get("authMethod") != "claude.ai" or data.get("apiProvider") != "firstParty" or not isinstance(data.get("orgId"), str) or not data["orgId"] or not isinstance(email, str) or not valid_email(email) or not isinstance(folder, str) or not local_folder(folder) or folder_key(folder) != folder_key(str(home)):
        raise ToolError("Claude không xác minh được email, phương thức Claude.ai hoặc thư mục cấu hình riêng.")
    return email


def add_account(app: LocalApp, root: Path, provider: str) -> None:
    opts, _ = app.read()
    rows, active = parse_rows(opts, provider)
    other_rows, _ = parse_rows(opts, "claude" if provider == "codex" else "codex")
    if len(rows) >= MAX_PROFILES or len(other_rows) > MAX_PROFILES:
        raise ToolError("Đã đạt giới hạn 4 hồ sơ/nhà cung cấp. Quản lý hồ sơ cũ trong Settings.")
    print(f"\n{PROVIDERS[provider]} ({len(rows)}/{MAX_PROFILES})")
    if not rows:
        print("Lưu ý: khi thêm hồ sơ đầu tiên, DH chuyển từ phiên mặc định sang hồ sơ riêng.")
        print("Muốn giữ tài khoản CLI cũ trong danh sách, hãy chọn thư mục mặc định đã đăng nhập ở bước tiếp.")
    name = input("Tên hiển thị (ví dụ GPT-Pro, Claude-Max): ").strip()
    if not valid_id(name):
        raise ToolError("Tên phải gồm 1-32 chữ không dấu, số, dấu _ hoặc -.")
    if any(row.split("|")[0].strip().lower() == name.lower() for row in rows):
        raise ToolError("Tên này đã tồn tại. Không ghi đè hồ sơ cũ.")
    print("1. Tạo thư mục riêng tự động (mặc định)")
    print("2. Dùng thư mục CLI đã có (kể cả tài khoản mặc định)")
    choice = input("Chọn [1/2, Enter=1]: ").strip() or "1"
    if choice == "1":
        home = root / f"{provider}-{name}"
    elif choice == "2":
        default = Path.home() / (".codex" if provider == "codex" else ".claude")
        folder = input(f"Đường dẫn [Enter={default}]: ").strip().strip('"')
        if folder and not local_folder(os.path.expandvars(folder)):
            raise ToolError("Nhập đường dẫn tuyệt đối của thư mục CLI trên ổ đĩa cục bộ.")
        home = Path(os.path.expandvars(folder)) if folder else default
        if not home.is_dir():
            raise ToolError("Thư mục CLI đã có không tồn tại.")
    else:
        raise ToolError("Lựa chọn không hợp lệ.")
    home = home.resolve()
    if not local_folder(str(home)):
        raise ToolError("Thư mục phải nằm trên ổ đĩa cục bộ và có đường dẫn hợp lệ.")
    if any(folder_key(row.split("|")[1].strip()) == folder_key(str(home)) for row in rows):
        raise ToolError("Thư mục CLI đã được đăng ký. Không dùng chung thư mục cho hai hồ sơ.")
    path = cli_path(provider)
    home.mkdir(parents=True, exist_ok=True)
    env = scope_env(provider, home)
    ver = version(path, env, home, (2,1,293) if provider == "claude" else None)
    print(f"CLI {ver} | Thư mục: {home}")
    check = codex_email if provider == "codex" else claude_email
    email = check(path, env, home)
    if email is None:
        if not confirm("Chưa đăng nhập. Mở đăng nhập ngay?", True):
            return
        login(path, ["login"] if provider == "codex" else ["auth", "login"], env, home)
        email = check(path, env, home)
    if email is None:
        raise ToolError("CLI chưa xác nhận đăng nhập. Chưa thêm hồ sơ.")
    changes = append_profile(opts, provider, name, str(home), email)
    print(f"Đã xác minh tài khoản: {email}")
    if not confirm(f"Thêm '{name}' vào DH 17.03 và bật theo dõi đồng thời?", True):
        print("Đã giữ phiên CLI, chưa thay đổi hồ sơ trong app.")
        return
    app.save(changes, opts)
    print("DH_ACCOUNT_REGISTER_PASS - Hồ sơ đã được lưu và AI activity đã bật.")
    print("Quota thực tế: kiểm tra trong Settings; cần thời gian để app polling từng hồ sơ.")


def enable_agy(app: LocalApp) -> None:
    opts, _ = app.read()
    path = cli_path("agy")
    home = Path.home()
    env = scope_env("agy")
    print("\nAntigravity chỉ hỗ trợ một phiên CLI hiện hành. Không có chức năng tự đổi tài khoản.")
    print("CLI " + version(path, env, home, (1,5,28)))
    code, _ = capture(path, ["login", "--status"], env, home)
    if code == 1:
        if not confirm("Chưa đăng nhập. Mở trang đăng nhập Google?", True):
            return
        login(path, ["login"], env, home)
        code, _ = capture(path, ["login", "--status"], env, home)
    if code != 0:
        raise ToolError("Chưa xác minh được đăng nhập Antigravity. Không bật theo dõi.")
    code, output = capture(path, ["usage", "--json"], env, home)
    try:
        data = json.loads(output)
        groups = data["command"]["data"]["groups"]
        buckets = [b for g in groups for b in g["buckets"]]
        valid = any(isinstance(b.get("remaining_fraction"), (float,int)) and not isinstance(b.get("remaining_fraction"), bool) and 0 <= b["remaining_fraction"] <= 1 and b.get("window") in {"weekly","5h"} for b in buckets)
        if code or data.get("status") != "SUCCESS" or not valid:
            raise ValueError()
    except (ValueError, KeyError, TypeError, AttributeError):
        raise ToolError("Antigravity chưa trả quota phần trăm hợp lệ. Không bật theo dõi.") from None
    print("Đã xác nhận phiên Google AI đang đăng nhập và nhận được quota thật; CLI chưa xác minh email cho DH.")
    if confirm("Bật theo dõi phiên Antigravity này?", True):
        app.save({PREFIX + "antigravity_usage": True}, opts)
        print("DH_AGY_ENABLE_PASS - Đã bật theo dõi Antigravity.")


def list_accounts(app: LocalApp) -> None:
    opts, enabled = app.read()
    print("\nAI activity: " + ("BẬT" if "agents" in enabled else "TẮT"))
    print("Theo dõi đồng thời: " + ("BẬT" if opts.get("multi_profile_usage") is True else "TẮT"))
    for provider in PROVIDERS:
        rows, active = parse_rows(opts, provider)
        print(f"{PROVIDERS[provider]}: {len(rows)}/{MAX_PROFILES}")
        if not rows:
            print("  Chưa khai báo hồ sơ riêng (chế độ mặc định).")
        for row in rows:
            name = row.split("|")[0].strip()
            print("  " + name + (" [hồ sơ chính]" if name.lower() == active.lower() else ""))
    print("Antigravity: " + ("Đã bật theo dõi phiên hiện hành" if opts.get("antigravity_usage") is True else "Chưa bật"))
    print("Danh sách chỉ xác nhận cấu hình, không khẳng định quota đang hoạt động.")


def select_primary(app: LocalApp) -> None:
    opts, _ = app.read()
    key = input("1. Codex  2. Claude: ").strip()
    provider = {"1":"codex", "2":"claude"}.get(key)
    if not provider:
        raise ToolError("Lựa chọn không hợp lệ.")
    rows, active = parse_rows(opts, provider)
    if not rows:
        raise ToolError("Chưa có hồ sơ riêng.")
    names = [row.split("|")[0].strip() for row in rows]
    for i, name in enumerate(names, 1):
        print(f"{i}. {name}" + (" [đang chọn]" if name.lower() == active.lower() else ""))
    choice = input("Chọn số hồ sơ chính: ").strip()
    if not choice.isdigit() or not 1 <= int(choice) <= len(names):
        raise ToolError("Lựa chọn không hợp lệ.")
    name = names[int(choice)-1]
    if name.lower() == active.lower():
        print("Hồ sơ này đang được chọn.")
        return
    if confirm(f"Đặt {name} làm hồ sơ chính của theme cũ?", True):
        app.save({PREFIX + provider + "_active_profile": name}, opts)
        print("DH_PRIMARY_PROFILE_PASS")


def main() -> int:
    if os.name != "nt":
        print("Công cụ này dành cho Windows.")
        return 2
    if ctypes.windll.shell32.IsUserAnAdmin():
        print("Hãy chạy bằng CMD bình thường, KHÔNG dùng Administrator.")
        return 2
    parser = argparse.ArgumentParser(description="DH 17.03 Account Manager")
    parser.add_argument("--settings-dir", type=Path, default=Path(os.environ["APPDATA"]) / "DuyHaiAIMonitor", help="Chỉ dùng khi DH sử dụng thư mục cấu hình tùy chỉnh.")
    args = parser.parse_args()
    app = LocalApp(args.settings_dir.resolve())
    root = Path(os.environ["LOCALAPPDATA"]) / "DH1703" / "AI-Profiles"
    while True:
        print("\n" + "="*55)
        print("    DH 17.03 | AI ACCOUNT MANAGER")
        print("="*55)
        print("1. Thêm tài khoản ChatGPT / Codex")
        print("2. Thêm tài khoản Claude Code")
        print("3. Google AI / Antigravity (tối đa 5 hồ sơ Windows riêng)")
        print("4. Xem danh sách hồ sơ đã thêm")
        print("5. Chọn hồ sơ chính cho theme cũ")
        print("0. Thoát")
        try:
            selected = input("Chọn chức năng: ").strip()
            if selected == "0":
                return 0
            if selected in ("1", "2"):
                add_account(app, root, "codex" if selected == "1" else "claude")
            elif selected == "3":
                import AGY_MULTI
                AGY_MULTI.menu(app)
            elif selected == "4":
                list_accounts(app)
            elif selected == "5":
                select_primary(app)
            else:
                print("Lựa chọn không hợp lệ.")
        except (EOFError, KeyboardInterrupt):
            print("\nĐã dừng thao tác.")
            return 0
        except ToolError as e:
            print("CHƯA HOÀN TẤT: " + str(e))
        except (OSError, UnicodeError):
            print("CHƯA HOÀN TẤT: lỗi hệ thống hoặc mã hóa CLI. Kiểm tra CLI và Settings, không gửi token/log đăng nhập.")
        try:
            input("\nNhấn Enter để quay lại menu...")
        except (EOFError, KeyboardInterrupt):
            return 0

if __name__ == "__main__":
    raise SystemExit(main())
