import http.client
import http.server
import json
import os
import tempfile
import threading
import time
import unittest
from pathlib import Path

import AGY_MULTI as a
from DH_AI_Accounts import (
    PREFIX,
    LocalApp,
    ToolError,
    append_profile,
    claude_email,
    codex_email,
    parse_rows,
    scope_env,
)


class Accounts(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.addCleanup(self.tmp.cleanup)
        self.a, self.b = str(self.root / "a"), str(self.root / "b")
        self.opts = {
            "codex_profiles": [f"First | {self.a} | one@example.invalid"],
            "codex_active_profile": "First",
        }

    def test_new_and_preserve_active(self):
        changes = append_profile(self.opts, "codex", "Second", self.b, "two@example.invalid")
        self.assertEqual(changes[PREFIX + "codex_active_profile"], "First")
        self.assertEqual(len(changes[PREFIX + "codex_profiles"]), 2)
        self.assertEqual(len(self.opts["codex_profiles"]), 1)
        self.assertTrue(changes[PREFIX + "multi_profile_usage"])
        first = append_profile({}, "claude", "Claude", self.a, "one@example.invalid")
        self.assertEqual(first[PREFIX + "claude_active_profile"], "Claude")

    def test_duplicates_and_invalid(self):
        cases = [
            ("first", self.b, "two@example.invalid"),
            ("B", self.a, "two@example.invalid"),
            ("B", self.b, "ONE@example.invalid"),
            ("a b", self.b, "two@example.invalid"),
            ("B", self.b, "a@b@c"),
        ]
        for name, folder, email in cases:
            with self.subTest(name=name, folder=folder, email=email), self.assertRaises(ToolError):
                append_profile(self.opts, "codex", name, folder, email)

    def test_invalid_active(self):
        with self.assertRaises(ToolError):
            parse_rows(dict(self.opts, codex_active_profile="Missing"), "codex")

    def test_limit(self):
        opts = {
            "codex_profiles": [f"a{i} | {self.root / str(i)} | a{i}@example.invalid" for i in range(4)],
            "codex_active_profile": "a0",
        }
        with self.assertRaises(ToolError):
            append_profile(opts, "codex", "Fifth", self.b, "b@example.invalid")

    def test_env(self):
        old = os.environ.get("OPENAI_API_KEY")
        os.environ["OPENAI_API_KEY"] = "synthetic-only"
        try:
            env = scope_env("codex", Path(self.a))
            self.assertNotIn("OPENAI_API_KEY", env)
            self.assertEqual(env["CODEX_HOME"], self.a)
            self.assertNotIn("CLAUDE_CONFIG_DIR", env)
        finally:
            if old is None:
                os.environ.pop("OPENAI_API_KEY", None)
            else:
                os.environ["OPENAI_API_KEY"] = old

    def test_local_api(self):
        state = {"options": dict(self.opts), "enabled": []}
        token = "mock-only-abcdefghijklmnop"
        calls = []

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_GET(self):
                self.answer(False)

            def do_POST(self):
                self.answer(True)

            def answer(self, post):
                if self.headers.get("X-Libre-Panel") != token:
                    self.send_error(403)
                    return
                calls.append((self.command, self.path))
                if post:
                    payload = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                    if self.path == "/api/settings":
                        for k, v in payload["set"].items():
                            state["options"][k[len(PREFIX) :]] = v
                    elif self.path == "/api/plugins/control/services/enable":
                        state["enabled"].append("agents")
                    else:
                        self.send_error(404)
                        return
                response = json.dumps(
                    {"config": {"services": {"options": {"agents": state["options"]}, "enabled": state["enabled"]}}}
                ).encode()
                self.send_response(200)
                self.send_header("Content-Length", str(len(response)))
                self.end_headers()
                self.wfile.write(response)

        server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            port = server.server_port
            (self.root / "private").mkdir()
            (self.root / "private" / "editor.json").write_text(
                json.dumps({"pid": 42, "port": port, "token": token})
            )
            (self.root / "instance.json").write_text(
                json.dumps({"pid": 42, "editor": f"http://127.0.0.1:{port}/"})
            )
            (self.root / "config.toml").write_text("test = true\n")
            app = LocalApp(self.root)
            changes = append_profile(self.opts, "codex", "Second", self.b, "two@example.invalid")
            app.save(changes, dict(self.opts))
            self.assertIn("agents", app.read()[1])
            self.assertEqual(len(state["options"]["codex_profiles"]), 2)
            self.assertEqual(len(list((self.root / "account-tool-backups").glob("*.toml"))), 1)
            with self.assertRaises(ToolError):
                app.save(changes, self.opts)
            (self.root / "instance.json").write_text(
                json.dumps({"pid": 42, "editor": f"http://example.invalid:{port}/"})
            )
            with self.assertRaises(ToolError):
                app.read()
        finally:
            server.shutdown()
            server.server_close()
            thread.join()

    @unittest.skipIf(os.name == "nt", "Mock executable uses POSIX shebang; Windows CLI runtime must be tested separately")
    def test_cli_identity(self):
        import sys

        mock = self.root / "fake-codex"
        mock.write_text(
            "#!"
            + sys.executable
            + '\nimport json,sys\nfor line in sys.stdin:\n r=json.loads(line)\n if r.get("method")=="initialize": print(json.dumps({"id":1,"result":{}}),flush=True)\n if r.get("method")=="account/read": print(json.dumps({"id":4,"result":{"account":{"type":"chatgpt","email":"one@example.invalid"}}}),flush=True)\n'
        )
        mock.chmod(0o700)
        self.assertEqual(codex_email(mock, dict(os.environ), self.root), "one@example.invalid")
        claude = self.root / "fake-claude"
        payload = {
            "loggedIn": True,
            "authMethod": "claude.ai",
            "apiProvider": "firstParty",
            "orgId": "mock",
            "email": "two@example.invalid",
            "configDirectory": str(self.root),
        }
        claude.write_text("#!" + sys.executable + "\nprint(" + repr(json.dumps(payload)) + ")\n")
        claude.chmod(0o700)
        self.assertEqual(claude_email(claude, dict(os.environ), self.root), "two@example.invalid")
        (self.root / "wrong").mkdir()
        with self.assertRaises(ToolError):
            claude_email(claude, dict(os.environ), self.root / "wrong")


class RelayTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.now = 1800000000.0
        self.key1 = "a" * 32
        self.key2 = "b" * 32
        a.atomic(
            self.root / "registry.json",
            {"1": {"id": "Google1", "key": self.key1}, "2": {"id": "Google2", "key": self.key2}},
        )

    def tearDown(self):
        self.temp.cleanup()

    def body(self, slot=1, sid="S-1-5-21-1", seen=None, status="current", quotas=None):
        return json.dumps(
            {
                "slot": slot,
                "sid": sid,
                "nonce": "1" * 32,
                "seen": self.now if seen is None else seen,
                "status": status,
                "quotas": {"gemini.five_hour": {"used": 37, "reset": self.now + 1000}}
                if quotas is None
                else quotas,
            }
        ).encode()

    def post(self, raw, key=None, now=None):
        return a.accept(
            self.root, raw, a.signature(key or self.key1, b"quota", raw), self.now if now is None else now
        )

    def test_two_independent_slots(self):
        raw = self.body()
        self.assertEqual(self.post(raw), a.signature(self.key1, b"ack", b"1" * 32))
        self.post(
            self.body(2, "S-1-5-21-2", quotas={"gemini.week": {"used": 91, "reset": None}}),
            self.key2,
        )
        p = a.public(self.root, self.now)
        self.assertEqual(p["rows"][0]["quotas"]["gemini.five_hour"]["used"], 37)
        self.assertEqual(p["rows"][1]["quotas"]["gemini.week"]["used"], 91)
        self.assertNotIn(self.key1, json.dumps(p))
        self.assertNotIn("S-1-5", json.dumps(p))

    def test_wrong_key(self):
        with self.assertRaises(a.Problem):
            self.post(self.body(), self.key2)

    def test_duplicate_windows_user(self):
        self.post(self.body())
        with self.assertRaises(a.Problem):
            self.post(self.body(2), self.key2)

    def test_slot_bound_to_user(self):
        self.post(self.body())
        with self.assertRaises(a.Problem):
            self.post(self.body(sid="S-1-5-21-3", seen=self.now + 1), now=self.now + 1)

    def test_replay(self):
        raw = self.body()
        self.post(raw)
        with self.assertRaises(a.Problem):
            self.post(raw)

    def test_reset_and_expiry(self):
        self.post(self.body(quotas={"gemini.five_hour": {"used": 37, "reset": self.now + 10}}))
        self.assertEqual(a.public(self.root, self.now + 11)["rows"][0]["quotas"], {})
        self.assertEqual(a.public(self.root, self.now + 301)["rows"][0]["status"], "stale")

    def test_error_clears(self):
        self.post(self.body())
        self.post(self.body(seen=self.now + 1, status="signed_out", quotas={}), now=self.now + 1)
        r = a.public(self.root, self.now + 1)["rows"][0]
        self.assertEqual(r["status"], "signed_out")
        self.assertEqual(r["quotas"], {})

    def test_rotation_hides_old_data(self):
        self.post(self.body())
        r = a.registry(self.root)
        r["1"]["key"] = "c" * 32
        a.atomic(self.root / "registry.json", r)
        self.assertEqual(a.public(self.root, self.now)["rows"][0]["status"], "waiting")

    def test_invalid_numeric(self):
        for v in (True, -1, 101, "0"):
            with self.assertRaises(a.Problem):
                self.post(self.body(quotas={"gemini.five_hour": {"used": v, "reset": None}}))

    def test_parse_official_response(self):
        doc = {
            "status": "SUCCESS",
            "command": {
                "name": "usage",
                "data": {
                    "groups": [
                        {
                            "buckets": [
                                {
                                    "id": "gemini-5h",
                                    "window": "5h",
                                    "remaining_fraction": 0.287598,
                                    "reset_time": "2030-01-01T00:00:00Z",
                                },
                                {"id": "3p-weekly", "window": "weekly", "remaining_fraction": 1},
                            ]
                        }
                    ]
                },
            },
        }
        now = 1893400000.0
        res = a.parse_usage(json.dumps(doc), now)
        self.assertAlmostEqual(res["gemini.five_hour"]["used"], 71.2402)
        self.assertEqual(res["third_party.week"]["used"], 0)
        self.assertNotIn("gemini.week", res)

    def test_reject_duplicate_bucket(self):
        b = {"id": "gemini-5h", "window": "5h", "remaining_fraction": 0.5}
        doc = {"status": "SUCCESS", "command": {"name": "usage", "data": {"groups": [{"buckets": [b, b]}]}}}
        with self.assertRaises(a.Problem):
            a.parse_usage(json.dumps(doc), self.now)

    def test_http_relay_on_loopback(self):
        now = time.time()
        raw = self.body(seen=now, quotas={"gemini.five_hour": {"used": 37, "reset": now + 1000}})
        with a.Relay(self.root, ("127.0.0.1", 0)) as server:
            thread = threading.Thread(target=server.handle_request, daemon=True)
            thread.start()
            conn = http.client.HTTPConnection("127.0.0.1", server.server_port, timeout=5)
            try:
                conn.request(
                    "POST",
                    "/v1/quota",
                    body=raw,
                    headers={"X-DH-Signature": a.signature(self.key1, b"quota", raw)},
                )
                res = conn.getresponse()
                self.assertEqual(res.status, 200)
                self.assertEqual(res.read().decode(), a.signature(self.key1, b"ack", b"1" * 32))
            finally:
                conn.close()
                thread.join(5)
        self.assertEqual(a.load(self.root / "public.json")["rows"][0]["status"], "current")

    def test_all_five_and_no_sixth(self):
        reg = {str(i): {"id": f"G{i}", "key": f"{i:032x}"} for i in range(1, 6)}
        a.atomic(self.root / "registry.json", reg)
        for i in range(1, 6):
            self.post(self.body(i, f"S-1-5-21-{i}"), reg[str(i)]["key"])
        self.assertEqual(len(a.public(self.root, self.now)["rows"]), 5)
        with self.assertRaises(a.Problem):
            self.post(self.body(6, "S-1-5-21-6"))


if __name__ == "__main__":
    unittest.main()
