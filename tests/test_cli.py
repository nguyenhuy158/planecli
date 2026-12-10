import json
import os
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import subprocess
from threading import Thread
import unittest
from tempfile import TemporaryDirectory


BINARY = Path(__file__).resolve().parents[1] / "target/debug/planecli"
PREFIX = "/api/v1/workspaces/demo/"


class Handler(BaseHTTPRequestHandler):
    def reply(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        self.server.calls.append((self.command, self.path, json.loads(body) if body else None, self.headers.get("X-Api-Key")))
        self.send_response(self.server.code)
        self.end_headers()
        payload = {"ok":True, "results":[]} if "projects-lite/" in self.path else {"ok":True}
        self.wfile.write(json.dumps(payload).encode())

    do_GET = do_POST = do_PATCH = reply

    def log_message(self, *args):
        pass


class CliTests(unittest.TestCase):
    def setUp(self):
        self.config_home = TemporaryDirectory()
        self.addCleanup(self.config_home.cleanup)
        self.server = HTTPServer(("127.0.0.1", 0), Handler)
        self.server.calls = []
        self.server.code = 200
        thread = Thread(target=self.server.serve_forever)
        thread.start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(self.server.shutdown)

    def cli(self, *args):
        env = dict(os.environ, XDG_CONFIG_HOME=self.config_home.name, PLANE_API_KEY="test", PLANE_WORKSPACE_SLUG="demo", PLANE_BASE_URL=f"http://127.0.0.1:{self.server.server_port}")
        return subprocess.run([BINARY, *args], env=env, text=True, capture_output=True)

    def test_commands(self):
        cases = [
            (["project", "list"], "GET", "projects-lite/?per_page=100&include_archived=false", None),
            (["work-item", "list"], "GET", "work-items/", None),
            (["work-item", "list", "--project", "p"], "GET", "projects/p/work-items/", None),
            (["work-item", "get", "--project", "p", "--id", "i"], "GET", "projects/p/work-items/i/", None),
            (["work-item", "create", "--project", "p", "--name", "Test"], "POST", "projects/p/work-items/", {"name":"Test"}),
            (["work-item", "update", "--project", "p", "--id", "i", "--fields", '{"parent":null}'], "PATCH", "projects/p/work-items/i/", {"parent":None}),
        ]
        for args, method, path, body in cases:
            with self.subTest(args=args):
                result = self.cli(*args)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue(json.loads(result.stdout)["ok"])
                self.assertEqual(self.server.calls[-1], (method, PREFIX + path, body, "test"))

    def test_diagnostics(self):
        who = self.cli("whoami")
        self.assertEqual(who.returncode, 0, who.stderr)
        self.assertEqual(self.server.calls[-1], ("GET", "/api/v1/users/me/", None, "test"))
        self.assertEqual(who.stdout, self.cli("member", "me").stdout)
        doctor = self.cli("doctor")
        self.assertEqual(doctor.returncode, 0, doctor.stderr)
        self.assertEqual(json.loads(doctor.stdout), {"ok": True})
        self.assertEqual(self.server.calls[-1], ("GET", PREFIX + "projects-lite/?per_page=1&include_archived=false", None, "test"))
        self.server.code = 403
        for command in ("doctor", "whoami"):
            result = self.cli(command)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("403", result.stderr)

    def test_login(self):
        with TemporaryDirectory() as root:
            env = dict(os.environ, XDG_CONFIG_HOME=root, PLANE_API_KEY="fixture-key")
            env.pop("PLANE_BASE_URL", None)
            env.pop("PLANE_WORKSPACE_SLUG", None)
            base = f"http://127.0.0.1:{self.server.server_port}"
            login = [BINARY, "login", "--base-url", base, "--workspace", "demo", "--use-env-key"]
            path = Path(root, "planecli", "config.json")
            result = subprocess.run(login, env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(json.loads(path.read_text()), {"workspace": "demo", "base_url": base})
            self.assertNotIn("fixture-key", result.stdout + result.stderr)
            subprocess.run([BINARY, "doctor"], env=env, capture_output=True, check=True)
            self.assertTrue(self.server.calls[-1][1].startswith(PREFIX))
            self.server.code = 401
            result = subprocess.run([*login[:5], "other", *login[6:]], env=env, capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(json.loads(path.read_text())["workspace"], "demo")

    def test_config(self):
        with TemporaryDirectory() as root:
            env = {k: v for k, v in os.environ.items() if not k.startswith("PLANE_")}
            env.update(XDG_CONFIG_HOME=root, PLANE_API_KEY="fixture-key")
            def run(action):
                return subprocess.run([BINARY, "config", action], env=env, capture_output=True, text=True)
            path = Path(root, "planecli", "config.json")
            self.assertEqual(run("path").stdout.strip(), str(path))
            self.assertEqual(json.loads(run("view").stdout), {"workspace": "", "base_url": "https://api.plane.so"})
            self.assertFalse(path.exists())
            path.parent.mkdir()
            path.write_text('{"workspace":"demo","base_url":"https://example.com","token":"private"}')
            env["PLANE_WORKSPACE_SLUG"] = "override"
            self.assertEqual(json.loads(run("show").stdout), {"workspace": "override", "base_url": "https://example.com"})
            env["PLANE_BASE_URL"] = "https://private@example.com"
            bad = run("view")
            self.assertNotEqual(bad.returncode, 0)
            self.assertNotIn("private", bad.stdout + bad.stderr)
            path.write_text("{")
            self.assertEqual(run("path").stdout.strip(), str(path))
            self.assertNotEqual(run("view").returncode, 0)

    def test_view_link(self):
        for flags, suffix in [([], "demo/workspace-views/"), (["--project-id", "p"], "demo/projects/p/views/")]:
            result = self.cli("view", "list", "--web-url", *flags)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(), f"http://127.0.0.1:{self.server.server_port}/{suffix}")
        self.assertEqual(self.server.calls, [])

    def test_error_log(self):
        path = Path(self.cli("config", "log-path").stdout.strip())
        self.assertEqual(path, Path(self.config_home.name, "planecli", "planecli.log"))
        self.server.code = 404
        for _ in range(2):
            result = self.cli("view", "list", "--project-id", "private-project")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("--web-url", result.stderr)
        entries = [json.loads(line) for line in path.read_text().splitlines()]
        self.assertEqual(len(entries), 2)
        for entry in entries:
            self.assertEqual(entry["command"], "view list")
            self.assertEqual(entry["http_status"], 404)
        self.assertNotIn("private-project", path.read_text())

    def test_error(self):
        self.server.code = 403
        result = self.cli("project", "list")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("403", result.stderr)
        self.assertEqual(result.stdout, "")


if __name__ == "__main__":
    unittest.main()
