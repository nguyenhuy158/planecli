import json
import os
import re
import sys
import subprocess
import unittest
from email.parser import BytesParser
from email.policy import default as email_policy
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
        body = self.rfile.read(size)
        if self.headers.get_content_type() == "multipart/form-data":
            header = f"Content-Type: {self.headers['Content-Type']}\r\n\r\n".encode()
            parts = BytesParser(policy=email_policy).parsebytes(header + body)
            data = [(part.get_param("name",header="content-disposition"),part.get_filename(),part.get_payload(decode=True)) for part in parts.iter_parts()]
        else:
            data = json.loads(body) if body else None
        self.server.calls.append((self.command, url.path, dict(parse_qsl(url.query)), data, self.headers.get("X-Api-Key")))
        response = self.server.response
        if callable(response):
            response = response(url)
        headers = {}
        if isinstance(response, tuple) and len(response)==3:
            status, response, headers = response
        else:
            status, response = response if isinstance(response, tuple) else (200, response)
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        for key,value in headers.items():
            self.send_header(key,value)
        self.end_headers()
        self.wfile.write(response if isinstance(response, bytes) else json.dumps(response).encode())

    do_GET = do_PUT = do_POST = do_PATCH = do_DELETE = handle_call

    def log_message(self, *args):
        pass


class PortTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.checked = set()

    @classmethod
    def tearDownClass(cls):
        from plane_mcp.tools.registry import RESOURCES

        specs = json.loads((BINARY.parents[2] / "src/resources.json").read_text())
        source = json.loads((BINARY.parents[2] / "tests/upstream-actions.json").read_text())
        upstream = {(mod.NAME, action.name) for mod in RESOURCES for action in mod.ACTIONS}
        listed = {(name, action) for name, actions in source.items() for action in actions}
        if listed != upstream:
            raise AssertionError(f"Upstream action list changed: {listed ^ upstream}")
        commands = {(name, action) for name, actions in specs.items() for action in actions}
        if commands != upstream:
            raise AssertionError(f"CLI action list differs from Plane MCP: {commands ^ upstream}")
        if cls.checked != upstream:
            raise AssertionError(f"Actions without a passing comparison: {upstream - cls.checked}")
        print(f"{len(cls.checked)} actions matched Plane MCP.")

    def check(self, name, action, args, response):
        tool = self.tools[name]
        self.server.response = response
        self.server.calls.clear()
        original = tool(**args) if name == "get_pql_reference" else tool(action=action, **args)
        expected = original.model_dump(mode="json") if hasattr(original, "model_dump") else original
        if hasattr(original, "to_image_content"):
            expected = original.to_image_content().model_dump(exclude_none=True)
        if isinstance(expected, list):
            expected = [row.model_dump(mode="json") if hasattr(row, "model_dump") else row for row in expected]
        calls = self.server.calls.copy()
        self.server.calls.clear()
        cmd = [BINARY, name.replace("_", "-"), action.replace("_", "-")]
        for field, value in args.items():
            cmd.extend(["--" + field.replace("_", "-"), json.dumps(value) if isinstance(value,(list,dict,bool)) else "null" if value is None else str(value)])
        result = subprocess.run(cmd, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        if name == "workitem_comment":
            for call in calls + self.server.calls:
                body = call[3]
                if body and "comment_html" in body:
                    body["comment_html"] = re.sub(r'(<mention-component id=")[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}"', r'\1UUID"', body["comment_html"])
        self.assertEqual(self.server.calls, calls)
        self.assertEqual(json.loads(result.stdout), expected)
        self.checked.add((name, action))

    def setUp(self):
        from plane_mcp.tools.registry import RESOURCES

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
        for module in RESOURCES:
            module.register(Register())

    def test_cycles_and_modules(self):
        for name in ("cycle","module"):
            project = dict(project_id="p")
            target = {**project, name+"_id":"group"}
            row = dict(name="Group",project="p",workspace="w",owned_by="u")
            change = dict(name="Group",owned_by="u") if name=="cycle" else dict(name="Group",members="a,b",status="planned")
            cases = [
                ("list", {**project,"cursor":"c","per_page":3},{**PAGE,"results":[row]}),
                ("list", {**project,"archived":True},{**PAGE,"results":[row]}),
                ("retrieve",target,row),
                ("create",{**project,**change},row),
                ("update",{**target,**change},row),
                ("delete",target,{}),
                ("list_workitems",{**target,"fields":"name,id","pql":"priority = high"}, {**PAGE,"results":[{"id":"i1","extra":True}]}),
                ("list_workitems",{**target,"pql":"bad"},(400,{"pql":["Unknown field"]})),
                ("manage_workitems",{**target,"add_ids":"i1,i2","remove_ids":"i3"},{}),
                ("archive",target,row),
                ("unarchive",target,{}),
            ]
            if name=="cycle":
                cases.extend([("complete",target,row),("transfer_workitems",{**target,"new_cycle_id":"next"},{}),
                              ("archive",target,{**row,"end_date":"2000-01-01T10:00:00Z"})])
            for action,args,response in cases:
                with self.subTest(resource=name,action=action):
                    self.check(name,action,args,response)

    def test_workitems(self):
        project = dict(project_id="p")
        target = dict(**project, workitem_id="i")
        row = {"id":"i","state":{"name":"Open"}}
        def image_response(url):
            if url.path.endswith("/work-items/i/"):
                return dict(description_html='<p><image-component src="a"></image-component></p>')
            if url.path.endswith("/assets/a/"):
                return dict(asset_id="a",asset_name="file.png",asset_url=f"http://127.0.0.1:{self.server.server_port}/blob")
            return b"image bytes"
        for action,args,response in [
            ("list",{"order_by":"-created_at"}, {**PAGE,"results":[row]}),
            ("list_archived",{**project,"fields":"state,id"},{**PAGE,"results":[row]}),
            ("list",{**project,"pql":"bad"},(400,{"message":"bad filter"})),
            ("retrieve",{**target,"expand":"assignees"},{**row,"assignees":[dict(id="one")]}),
            ("retrieve_by_identifier",{"workitem_identifier":"ENG-X-003"},row),
            ("search",dict(query="hello"),dict(issues=[])),
            ("count",{**project,"group_by":"priority","pql":"priority = high"},dict(total_count=3,grouped_counts={"high":{"count":3}})),
            ("create",{**project,"name":"Test","description_stripped":"<&","assignees":"a,b","is_draft":False},row),
            ("update",{**target,"start_date":None,"parent":"None","point":2,"sort_order":1.5},row),
            ("delete",target,{}),
            ("archive",target,{}),
            ("archive",{**target,"archive":False},{}),
            ("manage_assignee",{**target,"add_user_id":"b,c","remove_user_id":"a"},{"assignees":["a","b"]}),
            ("manage_label",{**target,"add_label_id":"b","remove_label_id":"a"},{"labels":[{"id":"a","name":"A"}]}),
            ("read_description_image",{**target,"asset_id":"a"},image_response),
        ]:
            with self.subTest(action=action):
                self.check("workitem",action,args,response)

    def test_catalog(self):
        project = dict(project_id="p")
        row = dict(name="Open",color="#aaaaaa")
        for scope in ({},project):
            fields = dict(name="Open",color="#aaaaaa",group="started")
            if scope:
                fields.update(sequence=0,default=False)
            for action,args,reply in [
                ("list",dict(cursor="c",per_page=2),{**PAGE,"results":[row]}),
                ("retrieve",dict(state_id="s"),row),("create",fields,row),
                ("update",dict(state_id="s",name="Closed"),row),("delete",dict(state_id="s"),{}),
            ]:
                with self.subTest(action=action,scope=scope):
                    self.check("state",action,{**scope,**args},reply)
            for action,args,reply in [
                ("list",dict(per_page=2),[row]),("retrieve",dict(workitem_type_id="t"),row),
                ("create",dict(name="Open",project_ids="p,q"),row),
                ("update",dict(workitem_type_id="t",is_active=False),row),("delete",dict(workitem_type_id="t"),{}),
            ]:
                self.check("workitem_type",action,{**scope,**args},reply)
        self.check("workitem_type","import_to_project",{**project,"workitem_type_ids":"t,u"},{})
        for mode in ("existing","workspace","project"):
            def resolve(url):
                method = self.server.calls[-1][0]
                if url.path.endswith("/features/"):
                    return {"work_item_types":mode=="workspace"}
                if method=="GET":
                    return [{"name":" Epic ","id":"t"}] if mode=="existing" else []
                return {"name":"Epic","id":"t"}
            self.check("workitem_type","resolve",{**project,"name":"Epic"},resolve)

    def test_initiatives(self):
        target = dict(initiative_id="i")
        row = dict(id="i",name="Plan",workspace="w",logo_props={})
        for action,args,data in [
            ("list",dict(cursor="x"),{**PAGE,"results":[row]}),("create",dict(name="Plan",state="PLANNED"),row),
            ("retrieve",target,row),("update",{**target,"name":"Next"},row),("delete",target,{}),
            ("list_projects",target,{**PAGE,"results":[dict(name="Project",identifier="DEMO")]}),
            ("list_workitems",target,{**PAGE,"results":[dict(id="item")]}),
            ("add_projects",{**target,"project_ids":"p,q"},[]),("remove_projects",{**target,"project_ids":"p"},{}),
            ("manage_workitems",{**target,"add_ids":"x,y","remove_ids":"z"},[]),
        ]:
            with self.subTest(action=action):
                self.check("initiative",action,args,lambda url: {"initiatives":True} if url.path.endswith("/features/") else data)

    def test_workitem_properties(self):
        name = "workitem_property"
        prop = dict(id="k",display_name="Text",property_type="TEXT",options=[{"name":"One"}])
        option = dict(name="One")
        target = dict(workitem_property_id="k")
        field = dict(property_id="k")
        item = dict(**field,project_id="p",workitem_id="i")
        value = dict(id="v",property_id="k",issue_id="i",value=False)
        for scope in ({},{"project_id":"p"},{"project_id":"p","workitem_type_id":"t"}):
            for action,args,reply in [
                ("list",{},[prop]),("retrieve",target,prop),
                ("create",dict(display_name="Text",property_type="TEXT",default_value="A, B",is_required=False),prop),
                ("update",{**target,"display_name":"Two"},prop),("delete",target,{})
            ]:
                with self.subTest(action=action,scope=scope):
                    self.check(name,action,{**scope,**args},reply)
        for scope in ({},{"project_id":"p"}):
            for action,args,reply in [
                ("list_options",{},[option]),("retrieve_option",dict(option_id="o"),option),
                ("create_option",dict(name="Two",color="red"),option),
                ("update_option",dict(option_id="o",is_default=False),option),("delete_option",dict(option_id="o"),{})
            ]:
                self.check(name,action,{**scope,**field,**args},reply)
            self.check(name,"manage_type_properties",{**scope,"workitem_type_id":"t","attach_ids":"a,b","detach_ids":"c"},{"properties":["a","b"]})
        self.check(name,"get_value",item,[value])
        for args in [dict(value=False),dict(value=0),dict(value=["a","b"]),dict(description_html="<p>Memo</p>")]:
            self.check(name,"set_value",{**item,**args},value)
        self.check(name,"delete_value",item,{})
        def lookup(url):
            if url.path.endswith("/properties/"):
                return ["k"]
            return [prop] if "/projects/" not in url.path else []
        self.check(name,"list",dict(project_id="p",workitem_type_id="t"),lookup)

    def test_attachments(self):
        name = "workitem_attachment"
        target = dict(project_id="p",workitem_id="i")
        base = f"http://127.0.0.1:{self.server.server_port}"
        row = dict(id="a",asset="asset",attributes=dict(type="text/plain",name="a.txt",size=4))
        def response(url):
            method = self.server.calls[-1][0]
            if url.path.endswith("/attachments/"):
                if method=="POST":
                    return {"attachment":row,"asset_id":"a","upload_data":{"url":base+"/store","fields":{"key":"files/a"}}}
                return [row]
            if url.path.endswith("/attachments/a/") and method=="GET":
                return 302,{},{"Location":base+"/blob"}
            if url.path in ("/blob","/file.txt"):
                return b"data"
            return {}
        for action in ("list","read","download_url","delete"):
            args = target if action=="list" else {**target,"attachment_id":"a"}
            self.check(name,action,args,response)
        with patch.dict(os.environ,dict(http_proxy=base,HTTP_PROXY=base,NO_PROXY="127.0.0.1",no_proxy="127.0.0.1")):
            self.check(name,"upload_from_url",{**target,"url":"http://files.example.test/file.txt"},response)
        self.assertIsNone(next(call for call in self.server.calls if call[1]=="/store")[-1])
        self.assertEqual(next(call for call in self.server.calls if call[1]=="/store")[3][-1],("file","file.txt",b"data"))
        self.server.calls.clear()
        result=subprocess.run([BINARY,"workitem-attachment","upload-from-url","--project-id","p","--workitem-id","i","--url",base+"/file.txt"],capture_output=True)
        self.assertNotEqual(result.returncode,0)
        self.assertEqual(self.server.calls,[])

    def test_pages(self):
        page = {"page_id":"pg"}
        link = {"id":"row","page":{"name":"Draft"}}
        item = {"project_id":"p","workitem_id":"i"}
        for scope in ({},{"project_id":"p"}):
            for action,args,response in [
                ("list",{"per_page":2},{**PAGE,"results":[{}]}),
                ("retrieve",page,{}),
                ("create",{"name":"Page","description_html":"<p>Text</p>","access":0,"is_locked":False},{}),
                ("update",{**page,"name":"New"},{}),
                ("archive",page,{}),
                ("archive",{**page,"archive":False},{}),
                ("delete",page,{})
            ]:
                with self.subTest(action=action,scope=scope):
                    self.check("page",action,{**scope,**args},response)
        self.check("page","list_workitem_pages",item,{**PAGE,"results":[link]})
        self.check("page","attach_to_workitem",{**item,**page},link)
        self.check("page","detach_from_workitem",{**item,"workitem_page_id":"row"},{})
        for old in (None,"next","old"):
            def response(url):
                if "/collections/" in url.path:
                    return {"id":"link"} if old else [{"id":"link"}]
                return {"collection_id":old,"page_collection_id":"row"}
            self.check("page","set_collection",{**page,"collection_id":"next"},response)

    def test_comments(self):
        target = dict(project_id="p",workitem_id="i")
        one = dict(**target,comment_id="c")
        uid = "12345678-abcd-4abc-8abc-123456789012"
        chip = f'<mention-component entity_identifier="{uid}" entity_name="user_mention"> </mention-component>'
        row = dict(id="c",comment_html=f"<p>Thanks {chip}!</p>")
        def roster(url):
            return [dict(id=uid,is_active=True)] if url.path.endswith("/project-members/") else row
        for action,args,response in [
            ("list",{**target,"per_page":2},{**PAGE,"results":[row]}),
            ("retrieve",one,row),
            ("create",{**target,"comment_html":f'<p title="@[ {uid} ]">Đúng &amp; @[ {uid} ]!</p>',"access":"INTERNAL"},roster),
            ("update",{**one,"comment_html":chip},roster),
            ("delete",one,{}),
        ]:
            with self.subTest(action=action):
                self.check("workitem_comment",action,args,response)

    def test_item_access_checks(self):
        uid = "12345678-abcd-4abc-8abc-123456789012"
        cases = [
            (["workitem","read-description-image","--asset-id","a"],
             {"description_html":'<!-- <image-component src="a"> -->'}, ["work-items/i/"]),
            (["workitem-comment","create","--comment-html",f"@[{uid}]"],
             [{"id":uid,"is_active":False}], ["project-members/"]),
            (["workitem-comment","create","--comment-html","<mention-component>"],
             {}, []),
        ]
        for command,response,paths in cases:
            with self.subTest(command=command):
                self.server.calls.clear()
                self.server.response = response
                result = subprocess.run([BINARY,*command,"--project-id","p","--workitem-id","i"],text=True,capture_output=True)
                self.assertNotEqual(result.returncode,0)
                calls = [(method,path) for method,path,*_ in self.server.calls]
                self.assertEqual(calls,[("GET",f"/api/v1/workspaces/demo/projects/p/{path}") for path in paths])

    def test_members(self):
        name = "member"
        user = dict(id="u")
        membership = dict(id="m", member_id="u", role="guest")
        project = dict(project_id="p", user_id="u")
        def lookup(url):
            if "member_id" in dict(parse_qsl(url.query)):
                return dict(data=[membership], pagination={"style":"offset"},next=None)
            return membership
        cases = [
            ("me", {}, user),
            ("list_workspace", dict(is_active=False, is_bot=True, display_name="sam"), {**PAGE,"results":[user]}),
            ("list_project", dict(project_id="p"), [user]),
            ("list_roles", dict(namespace="project",per_page=2), {**PAGE,"results":[dict(slug="guest")]}),
            ("retrieve_role", dict(role_id="r"), {"slug":"guest"}),
            ("add_to_project", project, membership),
            ("change_project_role", {**project,"role_slug":"guest"}, lookup),
            ("remove_from_project", project, lookup),
            ("change_workspace_role", dict(user_id="u",role_slug="member"), user),
        ]
        for action,args,response in cases:
            with self.subTest(action=action):
                self.check(name,action,args,response)

    def test_relations(self):
        name = "workitem_relation"
        item = dict(project_id="p", workitem_id="a")
        row = dict(id="b", relation_type="implements")
        def groups(url):
            return {"blocking": [row]} if url.path.endswith("/dependencies/") else {"implements": [row]}
        def pages(url):
            last = "cursor" in dict(parse_qsl(url.query))
            return {**PAGE, "results": [{"name": "last" if last else "first"}], "next_page_results": not last}
        self.check(name, "list", item, groups)
        for relation in (dict(relation_type="blocking"),dict(relation_definition_id="d",relation_definition_label="implements")):
            self.check(name,"create",{**item,**relation,"workitem_ids":["b","c"]},[row])
        for flag in (True, False):
            self.check(name,"delete",dict(**item,related_workitem_id="b",is_dependency=flag),{})
        self.check(name,"list_definitions",dict(is_default=False,is_active=True),pages)
        self.check(name,"create_definition",dict(name="Links",is_active=False),{})
        self.check(name,"update_definition",dict(definition_id="d",inward="in",outward="out",color="blue"),{})
        self.check(name,"delete_definition",dict(definition_id="d"),{})

    def test_releases(self):
        release = {"release_id":"r"}
        for name, key, fields in [
            ("release","release_id",{"name":"Alpha","status":"unreleased","tag_id":"tag","lead_id":"lead","is_prerelease":False}),
            ("release_tag","tag_id",{"version":"v1","commit_hash":"abc","git_tag":"v1"}),
            ("release_label","label_id",{"name":"Fix","color":"#ff00ff","sort_order":0}),
        ]:
            target = {key:"id"}
            cases = [("list",{"per_page":2,"cursor":"c"},{**PAGE,"results":[{}]}),
                     ("create",fields,{}),("update",{**target,**fields},{}),("delete",target,{})]
            if name != "release_label":
                cases.append(("retrieve",target,{}))
            for action,args,response in cases:
                with self.subTest(name=name,action=action):
                    self.check(name,action,args,response)
        for action, args, response in [
            ("get_changelog",release,{}),
            ("update_changelog",{**release,"description_stripped":"One & two\n\nThree"},{}),
            ("update_changelog",{**release,"description_html":"<p>Yes</p>"},{}),
            ("list_workitems",release,{**PAGE,"results":[{"id":"id"}]}),
            ("manage_workitems",{**release,"add_ids":"a,b","remove_ids":"c"},{}),
        ]:
            self.check("release",action,args,response)
        for action in ("attach","detach"):
            self.check("release_label",action,{**release,"label_ids":"a,b"},[])
        self.check("release_label","list",release,{**PAGE,"results":[{}]})

    def test_customer_properties(self):
        spec = {"display_name":"Memo","property_type":"TEXT"}
        row = {**spec, "options":[{"name":"One"}]}
        target = {"property_id":"p"}
        customer = {"customer_id":"c"}
        for action,args,response in [
            ("list",{"cursor":"c"},{**PAGE,"results":[row]}),
            ("create",{**spec,"default_value":"one, two","is_required":False},row),
            ("create",{"display_name":"Day","property_type":"DATETIME"},row),
            ("create",{"display_name":"Pick","property_type":"OPTION","options":'[{"name":"One"}]'},row),
            ("retrieve",target,row),
            ("update",{**target,"is_active":False,"description":"Changed"},row),
            ("delete",target,{}),
            ("get_values",customer,{"p":["Yes"]}),
            ("get_values",{**customer,**target},{}),
            ("set_values",{**customer,"values":'{"p":["Yes"]}'},{}),
        ]:
            with self.subTest(action=action):
                self.check("customer_property",action,args,response)

    def test_customers(self):
        for name,parent,target,write in [
            ("customer",{},{"customer_id":"c"},{"employees":3,"external_source":"CRM","external_id":"e"}),
            ("customer_request",{"customer_id":"c"},{"customer_id":"c","request_id":"r"},{"description_html":"<p>X</p>","link":"https://example.org"}),
        ]:
            record = {"name":"Test"}
            create = {**parent, **write, **record}
            if name == "customer_request":
                create["workitem_ids"] = "a,b"
            for action,args,response in [
                ("list",{**parent,"query":"term","per_page":1},{**PAGE,"results":[record]}),
                ("create",create,record),("update",{**target,**write},record),
                ("retrieve",target,record),("delete",target,{}),
            ]:
                with self.subTest(name=name,action=action):
                    self.check(name,action,args,response)
        self.check("customer","delete",{"external_source":"CRM","external_id":"e"},{})
        customer = {"customer_id":"c","customer_request_id":"r"}
        self.check("customer","list_workitems",{**customer,"search":"fix"},[{"id":"i","project__identifier":"T"}])
        self.check("customer","manage_workitems",{**customer,"link_ids":"a,b","unlink_ids":"c,d"},{})

    def test_planning(self):
        project = {"project_id":"p"}
        item = {**project,"workitem_id":"i"}
        estimate = {**project,"estimate_id":"e"}
        point = {**estimate,"estimate_point_id":"n"}
        row = {"name":"Size"}
        point_row = {"value":"S"}
        for action,args,response in [
            ("retrieve",project,row),("create",{**project,"name":"Size","type":"points"},row),
            ("update",{**project,"description":"New sizes"},row),("delete",project,{}),
            ("link",estimate,{"name":"Demo","identifier":"D"}),
            ("list_points",estimate,[point_row]),
            ("create_points",{**estimate,"points":'[{"value":"S","key":0}]'},[point_row]),
            ("update_point",{**point,"key":0},point_row),("delete_point",point,{}),
        ]:
            self.check("project_estimate",action,args,response)
        for action,args,response in [
            ("list",{**project,"cursor":"next","per_page":2},{**PAGE,"results":[{}]}),
            ("retrieve",item,{}),("delete",item,{}),
            ("create",{**project,"name":"Fix","priority":"high"},{}),
            ("update",{**item,"source":"web"},{}),
            ("update",{**item,"status":0,"snoozed_till":"2027-01-01"},{}),
            ("update",{**item,"status":2,"duplicate_to":"other"},{}),
        ]:
            self.check("intake",action,args,response)

    def test_collections_and_subscribers(self):
        target={"collection_id":"c"}
        for action,args,response in [
            ("list",{},[{}]),("retrieve",target,{}),("create",{"name":"Notes","access":"private"},{}),
            ("update",{**target,"sort_order":0},{}),("delete",{**target,"archive_pages":False},{}),
            ("list_pages",{**target,"per_page":2,"parent_id":"p","search":"notes"},{**PAGE,"results":[{}]}),
            ("search_pages",{**target,"search":"find"},[{}]),("add_pages",{**target,"page_ids":"p,q"},[{}]),
            ("remove_page",{**target,"page_collection_id":"join"},{}),
            ("list_members",target,[{}]),("add_member",{**target,"user_id":"u","member_access":"edit"},{}),
            ("update_member",{**target,"collection_member_id":"member","member_access":"comment"},{}),
            ("remove_member",{**target,"collection_member_id":"member"},{}),
        ]:
            with self.subTest(action=action):
                self.check("collection",action,args,response)
        for args in ({"workitem_identifier":"ENG-1"},{"project_id":"p","workitem_id":"i"}):
            self.check("workitem_subscriber","list",args,{"subscriber_ids":["u"]})
            self.check("workitem_subscriber","manage",{**args,"add_user_id":"u,v","remove_user_id":"x"},{"subscriber_ids":["u","v"]})

    def test_dashboards(self):
        board={"dashboard_id":"d"}
        widget={**board,"widget_id":"w"}
        row={"id":"d"}
        chart={"schema":{"priority":{}},"page":2}
        page={"pagination":{"style":"cursor"},"data":[row],"next_cursor":"c","has_more":True}
        for action,args,response in [
            ("list",{"per_page":2,"search":"Team"},page),("retrieve",board,row),
            ("create",{"name":"Stats","access":"private","pql":"priority = 'high'","project_ids":["p"]},row),
            ("update",{**board,"project_ids":[]},row),("copy",{**board,"name":"Copy"},row),("delete",board,{}),
            ("list_widget_types",{},{"data":[{"chart_type":"BAR_CHART"}]}),
            ("list_widgets",{**board,"cursor":"c"},page),("retrieve_widget",widget,row),
            ("create_widget",{**board,"name":"Bars","chart_type":"BAR_CHART","chart_model":"BASIC","config":"{}","width":1,"x_axis_coord":0},row),
            ("update_widget",{**widget,"clear":["group_by"],"pql":"state = 'done'"},row),
            ("delete_widget",widget,{}),("get_chart",{**widget,"row_ids":["x","none"],"column_page":2},chart),
            ("get_charts",{**board,"widget_ids":["w","other"]},{"data":[{"widget_id":"w","chart":chart}]}),
        ]:
            with self.subTest(action=action):
                self.check("dashboard",action,args,response)

    def test_saved(self):
        for kind,scope in [("project",{}),("workitem",{}),("page",{}),("workitem",{"project_id":"p"}),("page",{"project_id":"p"})]:
            template={**scope,"kind":kind}
            target={**template,"template_id":"tpl"}
            row={"name":"Plan"}
            for action,args,response in [
                ("list",template,{"results":[row]} if scope else [row]),
                ("create",{**template,"name":"Plan","description":"Help","template_data":"{}"},row),
                ("update",{**target,"template_data":'{"name":"New"}'},row),("delete",target,{}),
            ]:
                with self.subTest(kind=kind,scope=scope,action=action):
                    self.check("template",action,args,response)
        def items(url):
            page = dict(parse_qsl(url.query))
            return {"data":[{"id":"b" if "offset" in page else "a"}],"pagination":{"style":"offset"},"next":None if "offset" in page else 1}
        for scope in ({},{"project_id":"p"}):
            target={**scope,"view_id":"v"}
            row={"id":"v"}
            for action,args,response in [
                ("list",scope,items),("retrieve",target,row),
                ("create",{**scope,"name":"Due","access":"public","pql":"priority = 'high'"},row),
                ("update",{**target,"pql":None},row),("delete",target,{}),
            ]:
                with self.subTest(scope=scope,action=action):
                    self.check("view",action,args,response)

    def test_projects(self):
        target = {"project_id":"p"}
        record = {"id":"p","name":"Demo","identifier":"D"}
        write = {"description":"A & B\n<C>", "timezone":"UTC","archive_in":0,"close_in":2}
        page = {**PAGE,"results":[record]}
        for action, args, response in [
            ("list",{},page),
            ("list",{"cursor":"page:2","per_page":1,"order_by":"name"},page),
            ("create",{"name":"Demo","identifier":"D",**write},record),
            ("update",{**target,**write,"network":0,"is_time_tracking_enabled":False},record),
            ("retrieve",target,record),
            ("archive",target,{}),
            ("unarchive",target,{}),
            ("delete",target,{}),
            ("worklog_summary",target,[{"issue_id":"i","duration":5}]),
            ("get_features",target,{"cycles":True}),
            ("update_features",{**target,"workitem_types":False},{"work_item_types":False}),
        ]:
            with self.subTest(action=action):
                self.check("project",action,args,response)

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


def write_checklist(checked):
    root = BINARY.parents[2]
    source = json.loads((root / "tests/upstream-actions.json").read_text())
    total = sum(len(actions) for actions in source.values())
    remaining = total - len(checked)
    lines = [
        "# Feature checklist", "",
        f"**{len(checked)} of {total} actions passed ({100 * len(checked) / total:.1f}%). {remaining} to go.**", "",
        "A checked box means the Rust command passed a local test against Plane MCP. "
        "The test checks the API calls and the result. An empty box means the action still needs a passing test.", "",
        "[See releases](https://github.com/nguyenhuy158/planecli/releases) for the version you can install. "
        "[Run the tests](test.md) to update this list.", "",
    ]
    for group, actions in sorted(source.items(), key=lambda entry: (all((entry[0], action) in checked for action in entry[1]), entry[0])):
        count = sum((group, action) in checked for action in actions)
        command = group.replace("_", "-")
        lines.extend([f"## {command} ({count}/{len(actions)})", ""])
        for action in actions:
            box = "x" if (group, action) in checked else " "
            lines.append(f"- [{box}] `planecli {command} {action.replace('_', '-')}`")
        lines.append("")
    (root / "docs/features.md").write_text("\n".join(lines))


if __name__ == "__main__":
    refresh = "--write-checklist" in sys.argv
    if refresh:
        sys.argv.remove("--write-checklist")
    result = unittest.main(exit=False).result
    if refresh and result.wasSuccessful():
        write_checklist(PortTests.checked)
    sys.exit(0 if result.wasSuccessful() else 1)
