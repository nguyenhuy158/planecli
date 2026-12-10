import json
import os
import subprocess
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from threading import Thread
from unittest.mock import patch
from urllib.parse import parse_qsl, urlsplit


BINARY = Path(__file__).resolve().parents[1] / "target/debug/planecli"
PAGE = dict(total_count=2, count=1, next_cursor="next", prev_cursor="", next_page_results=True,
            prev_page_results=False, total_pages=2, total_results=2)


class Handler(BaseHTTPRequestHandler):
    def handle_call(self):
        url = urlsplit(self.path)
        size = int(self.headers.get("Content-Length", 0))
        data = json.loads(self.rfile.read(size)) if size else None
        self.server.calls.append((self.command, url.path, dict(parse_qsl(url.query)), data, self.headers.get("X-Api-Key")))
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(self.server.response).encode())

    do_GET = do_POST = do_PATCH = do_DELETE = handle_call

    def log_message(self, *args):
        pass


class PortTests(unittest.TestCase):
    def check(self, name, action, args, response):
        tool = self.tools[name]
        self.server.response = response
        self.server.calls.clear()
        original = tool(**args) if name == "get_pql_reference" else tool(action=action, **args)
        expected = original.model_dump(mode="json") if hasattr(original, "model_dump") else original
        if isinstance(expected, list):
            expected = [row.model_dump(mode="json") for row in expected]
        calls = self.server.calls.copy()
        self.server.calls.clear()
        cmd = [BINARY, name.replace("_", "-"), action.replace("_", "-")]
        for field, value in args.items():
            cmd.extend(["--" + field.replace("_", "-"), str(value).lower() if isinstance(value,bool) else str(value)])
        result = subprocess.run(cmd, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.server.calls, calls)
        self.assertEqual(json.loads(result.stdout), expected)

    def setUp(self):
        from plane_mcp.tools import label, milestone, workspace, get_pql_reference, work_log, workitem_activity, workitem_link

        self.tools = {}

        class Register:
            def tool(_, name, **params):
                def save(fn):
                    self.tools[name] = fn
                    return fn
                return save

        self.server = HTTPServer(("127.0.0.1", 0), Handler)
        self.server.calls = []
        thread = Thread(target=self.server.serve_forever)
        thread.start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(self.server.shutdown)
        context = patch.dict(os.environ, dict(PLANE_INTERNAL_BASE_URL="", PLANE_API_KEY="test", PLANE_WORKSPACE_SLUG="demo", PLANE_BASE_URL=f"http://127.0.0.1:{self.server.server_port}"))
        context.start()
        self.addCleanup(context.stop)
        for module in (label, milestone, workspace, get_pql_reference, work_log, workitem_activity, workitem_link):
            module.register(Register())

    def test_item_children(self):
        parent = dict(project_id="p", workitem_id="i")
        specs = [
            ("workitem_activity", "activity_id", {"project":"p","workspace":"demo"}, {}, ("list","retrieve")),
            ("workitem_link", "link_id", {"url":"https://example.org"}, {"url":"https://example.org","title":"Help"}, ("list","retrieve","create","update","delete")),
            ("work_log", "work_log_id", {"duration":10}, {"duration":10,"description":"Help"}, ("list","create","update","delete")),
        ]
        for name, id_key, record, fields, actions in specs:
            for action in actions:
                args = dict(parent)
                response = record
                if action == "list":
                    args.update(cursor="c", per_page=1)
                    response = [record] if name == "work_log" else {**PAGE, "results":[record]}
                if action in ("retrieve","update","delete"):
                    args[id_key] = "id"
                if action in ("create","update"):
                    args.update(fields)
                with self.subTest(name=name, action=action):
                    self.check(name,action,args,response)

    def test_workspace_and_reference(self):
        self.check("workspace","retrieve",{}, {})
        self.check("workspace","get_features",{}, {"wiki":True})
        self.check("workspace","update_features",{"wiki":False},{"wiki":False})
        for args in ({},{"detail":"brief"}):
            self.check("get_pql_reference","read",args,{})

    def test_resources(self):
        project = {"project_id":"p"}
        for name, field in (("label","name"), ("milestone","title")):
            target = {**project, name + "_id":"id"}
            record = {"id":"id", field:"Test", "extra_value":"keep"}
            write = {field:"Test", "external_id":"sample"}
            if name == "label":
                write.update(sort_order=0.0, color="#00ff00", parent="parent", description="sample")
            else:
                write.update(target_date="2026-12-01", external_source="sample")
            for action, args, response in [
                ("list", {**project, "cursor":"a:b", "per_page":1}, {**PAGE, "results":[record]}),
                ("retrieve", target, record),
                ("create", {**project, **write}, record),
                ("update", {**target, **write}, record),
                ("delete", target, {}),
            ]:
                with self.subTest(name=name, action=action):
                    self.check(name, action, args, response)
        self.check("milestone", "list_workitems", target, {**PAGE, "results":[{"id":"i"}]})
        self.check("milestone", "manage_workitems", {**target, "add_ids":"x,y", "remove_ids":'["z"]'}, {})


if __name__ == "__main__":
    unittest.main()
