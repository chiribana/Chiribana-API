"""Regression checks for management bindings. Uses only Python's standard library."""
from pathlib import Path
import runpy
from copy import deepcopy
import unittest

gen = runpy.run_path(str(Path(__file__).with_name("generate-governance.py")))
inventory = gen["load"]("spec/commands.json")
sample = inventory[0]


class CommandTests(unittest.TestCase):
    def test_reject_duplicate_symbols_and_shadowing(self):
        for key in ("command", "rust", "kotlin"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                gen["validate"]([sample, inventory[1] | {key:sample[key]}])
        with self.assertRaises(ValueError):
            gen["check_collisions"]([sample | {"command":"tasks.worker"}])
        with self.assertRaises(ValueError):
            gen["unique_fields"]([("type","text"),("type","u64")])

    def test_reject_invalid_parameters(self):
        arg = {"name":"id","type":"u64"}
        other = {"name":"key","type":"text"}
        for args in [
            [arg,arg], [arg,other | {"kotlin":"id"}], [arg | {"type":"missing"}],
            [arg | {"optional":True},other], [arg | {"type":"rest"},other],
            [arg | {"default":False}], [arg | {"default":-1}],
            [arg | {"default":1,"optional":True}], [arg | {"optional":None}],
            [arg | {"default":1},other], [arg | {"name":"bad name"}],
            [arg | {"nonempty":True}], [arg | {"defaut":0}],
        ]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                gen["validate"]([sample | {"args":args}])

    def test_reject_invalid_binding_options(self):
        for change in [{"registry":1},{"handler":"bad()"},{"timeout":0},{"timeout":True},
                       {"unexpected":"value"},{"args":{}},{"description":""}]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                gen["validate"]([sample | change])

    def test_legacy_aliases_and_arity(self):
        rows = {r["command"]:r for r in inventory}
        entry = gen["cli_entry"](rows["events.ack"])
        self.assertIn('"events.ack"|"events.confirm"',entry)
        self.assertIn('min:1,max:None',entry)
        self.assertIn('max:Some(3)', gen["cli_entry"](rows["config.commit"]))
        for opts in [{"aliases":[sample["command"]]}, {"aliases":["a.b","a.b"]},
                     {"aliases":"bad"}, {"aliases":[inventory[1]["command"]]},
                     {"legacyExtra":1}, {"legacyExtra":True,"args":[{"name":"args","type":"rest"}]}]:
            with self.subTest(opts=opts), self.assertRaises(ValueError):
                gen["validate"]([sample | opts, inventory[1]])
        with self.assertRaises(ValueError):
            gen["check_collisions"]([sample | {"aliases":["services.restart"]}])

    def test_scopes_and_sdk_symbol_conflicts(self):
        scopes = gen["load"]("spec/cli-scopes.json")
        self.assertIn("tasks.progress", gen["scope_reference"](scopes))
        for internal in [[], ["tasks.worker"] * 2, ["tasks.worker", "modules.get"]]:
            with self.assertRaises(ValueError):
                gen["scope_reference"](scopes | {"internal":internal})
        for bad in [{"kotlin":"getService"}, {"rust":"module_id"}]:
            with self.assertRaisesRegex(ValueError, "Hand-written SDK"):
                gen["check_collisions"]([sample | bad])

    def test_discovery_compatibility(self):
        rows = {r["command"]:r for r in inventory}
        for name in ("modules.list","modules.get","groups.list","groups.get",
                     "services.list","providers.health"):
            self.assertTrue(rows[name]["legacyExtra"])
        self.assertIn("max:Some(1)",gen["cli_entry"](rows["services.get"]))
        self.assertIn("capability: String? = null",gen["kotlin_method"](rows["providers.health"]))
        self.assertIn("Option<&str>",gen["rust_method"](rows["providers.health"]))
        with self.assertRaises(ValueError):
            gen["validate"]([sample | {"legacyArityError":'bad"input'}])

    def test_component_queries_preserve_legacy_arguments(self):
        rows = {r["command"]:r for r in inventory}
        for name in ("menu.get", "apps.list", "apps.detail", "status.get", "update.check", "hooks.list"):
            self.assertTrue(rows[name]["legacyExtra"])
            self.assertIn("max:None", gen["cli_entry"](rows[name]))
        for name in ("logs.read", "backup.export"):
            row = rows[name]
            self.assertIn("&args[2..]", gen["cli_entry"](row))
            self.assertIn(".arg(module).args(extra)", gen["rust_method"](row))
            self.assertIn("module, *extra", gen["kotlin_method"](row))
        self.assertIn("page: String? = null", gen["kotlin_method"](rows["menu.get"]))
        self.assertIn("packageName: String", gen["kotlin_method"](rows["apps.detail"]))

    def test_legacy_errors_are_position_checked(self):
        row = next(r for r in inventory if r["command"] == "apps.detail")
        for invalid in [[], ["one"], ["a", "b", "c"], ["one", 0], ["a", 'bad"message']]:
            with self.subTest(messages=invalid), self.assertRaises(ValueError):
                gen["validate"]([row | {"legacyArityError":invalid}])
        with self.assertRaises(ValueError):
            gen["validate"]([{k:v for k,v in row.items() if k != "legacyExtra"}])

    def test_snapshot_guard_and_argument_types(self):
        rows = {r["command"]:r for r in inventory}
        commit = rows["config.commit"]
        for opts in [{"sdkGuard":"unknown"},{"args":commit["args"][:-1]}]:
            with self.assertRaises(ValueError):
                gen["validate"]([commit | opts])
        self.assertIn("validate_snapshot(module,snapshot,changes)?",gen["rust_method"](commit))
        self.assertIn("validateSnapshot(module, snapshot)",gen["kotlin_method"](commit))
        self.assertIn("timeoutSeconds = 180",gen["kotlin_method"](commit))
        self.assertIn("version:u32",gen["rust_method"](rows["config.migrate"]))
        self.assertIn("version: Long",gen["kotlin_method"](rows["config.migrate"]))
        self.assertIn('event: String = "*"',gen["kotlin_method"](rows["events.queue"]))
        self.assertIn('status: String? = null',gen["kotlin_method"](rows["events.queue"]))

    def test_response_models_reject_schema_drift(self):
        spec = gen["load"]("spec/responses.json")
        validate = gen["responses"]["validate"]
        validate(spec,inventory)
        models = spec["models"]
        for updates in [{"returns":{}}, {"errors":{"bad-code!":"x"}},
                        {"models":models | {"StorageInfo":{"module":"Missing"}}},
                        {"models":models | {"StorageInfo":{"module":"StorageInfo[]"}}},
                        {"models":models | {"StorageInfo":{"foo.bar":"bool","fooBar":"bool"}}},
                        {"models":models | {"StorageInfo":{"class":"string","className":"string"}}},
                        {"models":models | {"StorageInfo":{"revision":"uint??"}}}]:
            with self.subTest(field=next(iter(updates))), self.assertRaises(ValueError):
                validate(spec | updates,inventory)

    def test_typed_methods_reuse_the_json_sdk(self):
        spec = gen["load"]("spec/responses.json")
        rs,kt,doc = gen["responses"]["bindings"](spec, inventory, gen["parameters"])
        for row in inventory:
            name = spec["returns"][row["command"]]
            self.assertIn("super::"+row["rust"]+"(",rs)
            self.assertIn(name+".fromJson(ChiribanaNative."+row["kotlin"]+"(",kt)
            self.assertIn("### "+name+"\n",doc)
        self.assertIn("ChiribanaNative.applyBackup(module, archive, snapshot, *fields)",kt)

    def test_sdk_compatibility(self):
        checker = runpy.run_path(str(Path(__file__).with_name("check-sdk.py")))
        initial = checker["current"]()
        compare = checker["compare"]
        self.assertEqual(compare(initial,initial)["changes"],[])
        candidate = deepcopy(initial)
        candidate["commands"]["logs.query"]["args"][-1]["default"] = 20
        candidate["commands"]["events.ack"]["aliases"] = []
        candidate["commands"]["config.commit"]["guard"] = None
        candidate["commands"]["config.commit"]["timeout"] = 30
        candidate["models"]["CommandInfo"]["wire"].reverse()
        candidate["models"]["LogPage"]["rust"] = "changed"
        candidate["requests"].pop("rust.LogQuery.query")
        candidate["requests"].pop("kotlin.LogFilter.search")
        candidate["errors"].remove("invalid_arguments")
        candidate["errors"].append("future_error")
        changes = compare(initial,candidate)
        self.assertEqual(changes["breaking"],8)
        self.assertEqual(changes["review"],1)
        self.assertEqual(changes["added"],1)

    def test_sdk_signature_scanner(self):
        checker = runpy.run_path(str(Path(__file__).with_name("check-sdk.py")))
        compact = checker["compact"]
        self.assertEqual(compact("/// explanation\npub name: String"),compact("pub name:String"))
        self.assertNotEqual(compact('String = "a b"'),compact('String = "ab"'))
        sdk = checker["current"]()
        self.assertEqual(len(sdk["commands"]),len(inventory))
        self.assertIn("LogSearch",sdk["commands"]["logs.search"]["kotlinTyped"])
        self.assertIn("ScheduleSpec",sdk["requests"]["kotlin.createSchedule"])
        self.assertIn("more:bool",sdk["models"]["LogPage"]["rust"])
        self.assertIn("more:Boolean",sdk["models"]["LogPage"]["kotlin"])

    def test_wire_type_is_not_inferred_from_argument_name(self):
        row = sample | {"args":[{"name":"baseline","type":"text"},{"name":"message","type":"document"}]}
        gen["validate"]([row])
        self.assertIn("baseline:&str,message:&Value",gen["rust_method"](row))
        self.assertIn("baseline: String, message: JSONObject",gen["kotlin_method"](row))

    def test_paged_history_bindings(self):
        requests = runpy.run_path(str(Path(__file__).with_name("check-sdk.py")))["current"]()["requests"]
        rows = {r["command"]:r for r in inventory}
        for key, name, enum, constant in [
                ("events.page","EventQuery","EventStatus","DEAD"),
                ("tasks.page","TaskQuery","TaskState","TIMED_OUT")]:
            self.assertEqual(rows[key]["args"], [{"name":"filter","type":"document"}])
            self.assertFalse(rows[key]["registry"])
            self.assertIn("min:1,max:Some(1)",gen["cli_entry"](rows[key]))
            self.assertIn(constant, requests["kotlin."+enum])
            self.assertIn("limit:Int=32", requests["kotlin."+name])
            for lang in ("rust","kotlin"):
                self.assertIn("Page<",requests[f"{lang}.{name}.query"])

    def test_preserve_defaults_varargs_and_timeout(self):
        rows = {r["command"]:r for r in inventory}
        query = rows["logs.query"]
        self.assertIn("unwrap_or(100)",gen["cli_entry"](query))
        self.assertIn("limit: Int = 100",gen["kotlin_method"](query))
        apply = rows["backup.apply"]
        self.assertIn("timeoutSeconds = 180",gen["kotlin_method"](apply))
        self.assertIn("vararg fields: String",gen["kotlin_method"](apply))
        self.assertIn("keys:&[String]",gen["rust_method"](apply))
        self.assertIn("max:None",gen["cli_entry"](apply))
        self.assertIn("encodeJsonValue(value)",gen["kotlin_method"](rows["storage.put"]))


if __name__ == "__main__":
    unittest.main()
