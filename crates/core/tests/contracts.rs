use chiribana_core::{groups, provider, registry::Registry, zygisk};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "chiribana-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn add(&self, id: &str, mut value: Value) {
        let path = self.0.join(id);
        fs::create_dir_all(path.join("bin")).unwrap();
        fs::write(path.join("bin/chiribana-provider"), "").unwrap();
        value["api"] = json!(1);
        if value["id"].is_null() {
            value["id"] = json!(id);
        }
        fs::write(path.join("chiribana.json"), value.to_string()).unwrap();
    }
    fn load(&self) -> Registry {
        Registry::load(&self.0).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn routing_filters_methods_and_module_only_before_priority() {
    let f = Fixture::new();
    f.add("a", json!({"provides":{"tools":{"methods":["read"],"priority":50}}}));
    f.add("b", json!({"provides":{"tools":{"methods":["update"]}}}));
    f.add(
        "c",
        json!({"provides":{"tools":{"methods":["update"],"moduleOnly":true,"priority":99}}}),
    );
    let r = f.load();
    assert_eq!(r.select_provider("tools").unwrap().unwrap().provider.module, "a");
    assert_eq!(r.select_method("tools", Some("update")).unwrap().unwrap().provider.module, "b");
    assert_eq!(r.select_method("tools", Some("other")).unwrap_err().code, "method_not_allowed");
    f.add("d", json!({"provides":{"tools":{"methods":["update"]}}}));
    assert_eq!(
        f.load().select_method("tools", Some("update")).unwrap_err().code,
        "ambiguous_provider"
    );
}

#[test]
fn invalid_providers_do_not_satisfy_dependencies() {
    let f = Fixture::new();
    f.add("first", json!({"requires":["second"]}));
    f.add("second", json!({"requires":["third"],"provides":{"second":{}}}));
    f.add("third", json!({"provides":{"third":{}}}));
    fs::write(f.0.join("third/disable"), "").unwrap();
    f.add("alias", json!({"id":"duplicate"}));
    f.add("duplicate", json!({}));
    let r = f.load();
    assert!(r.modules().iter().all(|m| !m.valid));
    assert_eq!(
        provider::call_capability(&r, "second", "x", &[], Some("first")).unwrap_err().code,
        "capability_denied"
    );
}

#[test]
fn query_is_opt_in_and_checks_the_whole_request() {
    let f = Fixture::new();
    f.add("a", json!({"provides":{"stats":{"methods":["get","clear"],"queries":["get"]}}}));
    let r = f.load();
    let get = json!({"module":"a","capability":"stats","method":"get"});
    let clear = json!({"module":"a","capability":"stats","method":"clear"});
    assert_eq!(
        provider::query(&r, &json!([get, clear]).to_string()).unwrap_err().code,
        "query_not_allowed"
    );
    assert!(provider::query(&r, &json!(vec![get.clone(); 17]).to_string()).is_err());
    fs::remove_file(f.0.join("a/bin/chiribana-provider")).unwrap();
    let result = provider::query(&r, &json!([get]).to_string()).unwrap();
    assert_eq!(result["results"][0]["error"]["code"], "provider_not_found");
}

#[test]
fn registration_is_process_scoped_and_ordered() {
    let f = Fixture::new();
    for (id, process, priority) in
        [("a", "app", 2), ("b", "app", 2), ("c", "system_server", 3), ("d", "app", 4)]
    {
        f.add(id,json!({"zygisk":{"claims":[{"process":process,"target":"example","priority":priority,"exclusive":id=="a"}]}}));
    }
    let r = f.load();
    let result = zygisk::plan(&r, None);
    assert_eq!(result["targets"].as_array().unwrap().len(), 2);
    assert_eq!(result["conflictCount"], 1);
    let first = &result["targets"][0];
    assert_eq!(first["participants"][0]["module"], "d");
    assert_eq!(first["participants"][1]["module"], "a");
    assert_eq!(first["exclusiveConflict"], true);
    assert_eq!(first["priorityTie"], true);
    assert_eq!(zygisk::plan(&r, Some("absent"))["targets"], json!([]));
}

#[test]
fn invalid_claims_and_undeclared_queries_are_rejected() {
    let f = Fixture::new();
    let item = json!({"process":"app","target":"resource"});
    f.add("a", json!({"zygisk":{"claims":[item,item]}}));
    f.add("b", json!({"zygisk":{"claims":[{"process":"unknown","target":"resource"}]}}));
    f.add("c", json!({"provides":{"tools":{"methods":["get"],"queries":["write"]}}}));
    assert!(f.load().modules().iter().all(|m| !m.valid));
}

#[test]
fn embedded_specs_match_v1() {
    let catalogs = groups::builtin_catalogs().unwrap();
    assert!(catalogs.iter().all(|c| c.api == 1 && !c.capabilities.is_empty()));
    assert_eq!(groups::builtin_capabilities().unwrap().domain, groups::DEFAULT_DOMAIN.trim());
    assert!(groups::builtin_groups().unwrap().iter().all(|g| g.api == 1));
}

#[test]
fn rejects_external_entries_and_missing_app_classes() {
    let f = Fixture::new();
    f.add("a", json!({"provides":{"tools":{"entry":"../external"}}}));
    f.add("b", json!({"provides":{"tools":{"transport":"app_process","classpath":"a.apk"}}}));
    f.add("c", json!({"capabilityCatalog":"/external"}));
    assert!(f.load().modules().iter().all(|m| !m.valid));
}

#[test]
fn old_manifest_and_group_contract_still_work() {
    let f = Fixture::new();
    f.add("legacy", json!({"provides":{"tools":{}}}));
    let r = f.load();
    assert!(r.module("legacy").unwrap().valid);
    assert_eq!(
        r.select_method("tools", Some("newMethod")).unwrap().unwrap().provider.module,
        "legacy"
    );
    assert_eq!(zygisk::list(&r)["modules"], json!([]));
}

#[test]
fn service_hooks_and_zygisk_are_separate() {
    let f = Fixture::new();
    f.add(
        "module",
        json!({"zygisk":{"apiVersion":4,"claims":[{"process":"app","target":"sample"}]}}),
    );
    let r = f.load();
    assert_eq!(chiribana_core::hooks::list(&r)["hooks"], json!([]));
    let result = chiribana_core::hooks::invoke(&r, "sample", json!({"test":true})).unwrap();
    assert_eq!(result["payload"], json!({"test":true}));
    assert_eq!(result["results"], json!([]));
}

#[test]
fn rejects_inconsistent_extensions() {
    use chiribana_core::manifest::{validate, Manifest};
    for (body, code) in [
        (
            json!({"provides":{"work":{"methods":["read"],"tasks":["write"]}}}),
            "invalid_provider_method",
        ),
        (json!({"events":{"filters":{"demo:change":{"a":1}}}}), "invalid_event_filter"),
        (
            json!({"provides":{"settings":{"methods":["set","values"],"transactionKeys":["missing"],"schema":[]}}}),
            "invalid_transaction_keys",
        ),
        (
            json!({"provides":{"settings":{"methods":["set","values"],"transactionKeys":["fixed"],"schema":[{"id":"fixed","readonly":true}]}}}),
            "invalid_transaction_keys",
        ),
    ] {
        let mut m: Manifest = serde_json::from_value(json!({"api":1,"id":"demo"})).unwrap();
        if let Some(p) = body.get("provides") {
            m.provides = serde_json::from_value(p.clone()).unwrap();
        }
        if let Some(e) = body.get("events") {
            m.events = serde_json::from_value(e.clone()).unwrap();
        }
        assert_eq!(validate(&m).unwrap_err().code, code);
    }
}

#[test]
fn service_graph_is_scoped_and_transitive() {
    use chiribana_core::services;
    let f = Fixture::new();
    let service =
        |deps: &[&str]| json!({"provides":{"service":{"methods":["reload"],"dependsOn":deps}}});
    f.add("base", json!({"provides":{"status":{"methods":["get"],"queries":["get"]}}}));
    f.add("a", service(&["base"]));
    f.add("b", service(&["base"]));
    f.add("top", service(&["a", "b"]));
    f.add("left", service(&["right"]));
    f.add("right", service(&["left"]));
    f.add("broken", service(&["absent"]));
    f.add("consumer", service(&["broken"]));
    f.add("other", json!({}));
    let r = f.load();
    let plan = services::plan(&r, None);
    assert_eq!(plan["order"], json!(["base", "a", "b", "top"]));
    assert_eq!(plan["blocked"], json!(["absent", "broken", "consumer", "left", "right"]));
    assert_eq!(services::plan(&r, Some("top"))["valid"], true);
    assert_eq!(services::plan(&r, Some("other"))["issues"][0]["code"], "not_service");
    assert_eq!(
        services::plan(&r, Some("left"))["issues"][0]["path"],
        json!(["left", "right", "left"])
    );
    assert_eq!(
        services::call(&r, "consumer", "reload").unwrap_err().code,
        "service_dependency_failed"
    );
}

#[test]
fn caller_scope_and_provider_consent_are_both_required() {
    use chiribana_core::governance::*;
    let f = Fixture::new();
    f.add("server",json!({"provides":{"tools":{"version":"1.3","methods":["read","write"],"allowedCallers":["client"]}}}));
    f.add(
        "client",
        json!({"requires":["tools"],"imports":{"tools":{"methods":["read"],"version":"^1.2"}}}),
    );
    f.add("other", json!({"optionalRequires":["tools"]}));
    f.add("locked", json!({"groups":["chiribana:group.tee"],"imports":{}}));
    let r = f.load();
    assert_eq!(check(&r, "client", "tools", "read").unwrap()["normalized"], "1.3.0");
    assert_eq!(check(&r, "other", "tools", "read").unwrap()["code"], "capability_denied");
    assert_eq!(check(&r, "locked", "tee.keybox", "read").unwrap()["code"], "capability_denied");
    assert_eq!(r.select_provider("tools").unwrap_err().code, "capability_denied");
    assert_eq!(
        provider::call_capability(&r, "tools", "write", &[], Some("client")).unwrap_err().code,
        "capability_denied"
    );
    assert_eq!(
        resolve(&r, "tools", "read", ">=2", Some("client")).unwrap_err().code,
        "version_mismatch"
    );
}

#[test]
fn version_filter_before_priority_and_no_guessing() {
    use chiribana_core::governance::*;
    let f = Fixture::new();
    for (id, v, priority) in
        [("none", "", 100), ("old", "1", 70), ("latest", "2.1.0", 40), ("pre", "2.2.0-rc.1", 90)]
    {
        f.add(
            id,
            json!({"provides":{"tools":{"version":v,"methods":["read"],"priority":priority}}}),
        );
    }
    let r = f.load();
    assert_eq!(r.select_provider("tools").unwrap().unwrap().provider.module, "none");
    assert_eq!(resolve(&r, "tools", "read", "^1", None).unwrap()["normalized"], "1.0.0");
    assert_eq!(resolve(&r, "tools", "read", ">=2, <3", None).unwrap()["provider"], "latest");
    assert_eq!(
        resolve(&r, "tools", "read", "bad", None).unwrap_err().code,
        "invalid_version_range"
    );
    assert_eq!(resolve(&r, "tools", "read", "^3", None).unwrap_err().code, "version_mismatch");
    f.add("tie", json!({"provides":{"tools":{"version":"2.2.0","priority":40}}}));
    assert_eq!(
        resolve(&f.load(), "tools", "read", "^2", None).unwrap_err().code,
        "ambiguous_provider"
    );
}

#[test]
fn cycles_are_blocked_unless_a_real_alternative_exists() {
    use chiribana_core::dependencies;
    let f = Fixture::new();
    f.add("left", json!({"provides":{"l":{}},"requires":["r"]}));
    f.add("right", json!({"provides":{"r":{}},"requires":["l"]}));
    f.add("down", json!({"requires":["l"]}));
    f.add("self", json!({"requires":["self"],"provides":{"self":{}}}));
    f.add("soft", json!({"optionalRequires":["r"]}));
    let graph = dependencies::report(&f.load()).unwrap();
    assert_eq!(graph["order"], json!(["soft"]));
    assert_eq!(graph["cycles"].as_array().unwrap().len(), 2);
    f.add("alternative", json!({"provides":{"l":{}}}));
    let r = f.load();
    assert!(r.module("down").unwrap().valid && r.module("left").unwrap().valid);
    assert_eq!(dependencies::report(&r).unwrap()["cycles"], json!([["self", "self"]]));
}

#[test]
fn mismatched_imports_propagate_and_optional_stays_valid() {
    let f = Fixture::new();
    f.add("base", json!({"provides":{"tools":{"version":"1","methods":["read"]}}}));
    f.add("consumer",json!({"requires":["tools"],"imports":{"tools":{"methods":["read"],"version":"^2"}},"provides":{"other":{}}}));
    f.add("nested", json!({"requires":["other"]}));
    f.add(
        "opt",
        json!({"optionalRequires":["tools"],"imports":{"tools":{"methods":["read","write"]}}}),
    );
    let r = f.load();
    assert!(r.module("consumer").unwrap().errors[0].starts_with("dependency_version_mismatch"));
    assert!(!r.module("nested").unwrap().valid);
    assert!(r.module("opt").unwrap().valid);
    assert_eq!(
        chiribana_core::governance::check(&r, "opt", "tools", "read").unwrap()["code"],
        "method_not_allowed"
    );
}

#[test]
fn malformed_policy_cannot_fall_back_to_legacy() {
    let f = Fixture::new();
    for (i,m) in [
        json!({"imports":null}),
        json!({"imports":{},"requires":["tools"]}),
        json!({"optionalRequires":["tools"],"imports":{"tools":{"methods":["read"],"version":null}}}),
        json!({"optionalRequires":["tools"],"imports":{"tools":{"methods":["read"],"version":"no"}}}),
        json!({"provides":{"t":{"allowedCallers":null}}}),
        json!({"provides":{"t":{"allowedCallers":["a","a"]}}}),
        json!({"provides":{"t":{"methods":["q"],"contracts":{"q":"absent"}}}}),
        json!({"provides":{"t":{"methods":["q"],"queries":["q"],"contracts":{"q":{"args":["integer"],"result":"array"}}}}}),
        json!({"provides":{"t":{"methods":["q"],"contracts":{"q":{"args":[],"result":"string","required":{"a":"number"}}}}}}),
    ].into_iter().enumerate(){f.add(&format!("bad{i}"),m);}
    assert!(f.load().modules().iter().all(|m| !m.valid));
}

#[test]
fn method_contract_checks_types_without_running_code() {
    use chiribana_core::{contracts, governance};
    let f = Fixture::new();
    f.add("sample",json!({"provides":{"example":{"methods":["read"],"version":"1.0.0","contracts":{
        "read":{"args":["integer","boolean","array","object","string","null","number"],"result":"object","required":{"count":"integer","note":"null"},"deprecated":true}
    }}}}));
    let r = f.load();
    let check = |v: &Value| contracts::check(&r, "sample", "example", "read", &v.to_string());
    let mut v =
        json!({"args":["42","true","[]","{}","text","null","1.5"],"data":{"count":5,"note":null}});
    assert_eq!(check(&v).unwrap()["checkedResult"], true);
    assert_eq!(governance::resolve(&r, "example", "read", "^1", None).unwrap()["deprecated"], true);
    v["data"] = json!({"count":5});
    assert_eq!(check(&v).unwrap_err().code, "contract_result");
    v["args"][0] = json!("0.25");
    assert_eq!(check(&v).unwrap_err().code, "contract_arguments");
}

#[test]
fn shared_metrics_contract_requires_stats_and_query_is_zero_arity() {
    let f = Fixture::new();
    f.add("telemetry",json!({"provides":{"metrics":{"methods":["get"],"queries":["get"],"contracts":{"get":"metrics.get.v1"}}}}));
    let r = f.load();
    let check = |v: &str| chiribana_core::contracts::check(&r, "telemetry", "metrics", "get", v);
    assert_eq!(check(r#"{"args":[],"data":{"stats":{}}}"#).unwrap()["valid"], true);
    assert_eq!(check(r#"{"args":[],"data":{"stats":[]}}"#).unwrap_err().code, "contract_result");
    assert_eq!(check(r#"{"args":["extra"]}"#).unwrap_err().code, "contract_arguments");
}

#[test]
fn coverage_separates_catalog_membership_access_and_version() {
    use chiribana_core::contracts;
    let f = Fixture::new();
    f.add(
        "b",
        json!({"provides":{
            "logs":{"version":"1.2","moduleOnly":true,"methods":["read","custom"],
                "extendedContracts":{"read":"logs.read.text.v1"}},
            "custom":{"version":"bad","methods":["read"]},
            "apps":{}
        }}),
    );
    f.add(
        "a",
        json!({"provides":{
            "logs":{"version":"1.0.0-rc.2+test","methods":["read","clear"],
                "contracts":{"read":{"args":[],"result":"object","deprecated":true}}}
        }}),
    );
    f.add("bad", json!({"provides":{"status":{"methods":["get"],"contracts":{"get":"unknown"}}}}));
    let r = f.load();
    let report = contracts::coverage(&r, "common").unwrap();
    assert_eq!(report, contracts::coverage(&f.load(), "common").unwrap());
    assert_eq!(report["listed"], json!({"full":1,"resultOnly":1,"missing":1}));
    assert_eq!(report["outside"], json!({"full":0,"resultOnly":0,"missing":2}));
    assert_eq!(report["wildcards"], 1);
    assert_eq!(report["excludedModules"].as_array().unwrap().len(), 1);
    assert_eq!(report["versions"], json!({"canonical":1,"shorthand":1,"missing":1,"invalid":1}));
    assert_eq!(
        report["listedVersions"],
        json!({"canonical":1,"shorthand":1,"missing":0,"invalid":0})
    );
    let rows = &report["providers"];
    assert_eq!(rows[0]["module"], "a");
    assert_eq!(rows[0]["methods"]["read"]["deprecated"], true);
    assert_eq!(rows[0]["methods"]["read"]["source"], "contracts");
    assert_eq!(rows[1]["wildcard"], true);
    assert_eq!(rows[2]["versionState"], "invalid");
    assert!(rows[2]["normalizedVersion"].is_null());
    assert_eq!(rows[3]["normalizedVersion"], "1.2.0");
    assert_eq!(rows[3]["moduleOnly"], true);
    assert_eq!(rows[3]["methods"]["read"]["source"], "extendedContracts");
    assert_eq!(rows[3]["methods"]["custom"]["listed"], false);
    assert_eq!(contracts::coverage(&r, "unknown").unwrap_err().code, "capability_domain_unknown");
}

#[test]
fn coverage_rejects_duplicate_method_counts() {
    let f = Fixture::new();
    f.add("demo", json!({"provides":{"status":{"methods":["get","get"]}}}));
    let error = chiribana_core::contracts::coverage(&f.load(), "common").unwrap_err();
    assert_eq!(error.code, "invalid_inventory");
}

#[test]
fn result_only_receipt_preserves_legacy_arguments() {
    let f = Fixture::new();
    f.add(
        "demo",
        json!({"provides":{"logs":{"version":"1.0.0","methods":["clear"],
        "extendedContracts":{"clear":{"args":[],"resultOnly":true,"result":"object",
            "required":{"cleared":"boolean"}}}}}}),
    );
    let r = f.load();
    let check = |sample: Value| {
        chiribana_core::contracts::check(&r, "demo", "logs", "clear", &sample.to_string())
    };
    for data in [json!({}), json!({"cleared":"true"}), json!({"cleared":null})] {
        assert_eq!(check(json!({"data":data})).unwrap_err().code, "contract_result");
    }
    let sample = json!({"args":["legacy","42"],"data":{"cleared":false,"extra":1}});
    let result = check(sample).unwrap();
    assert_eq!(result["checkedArguments"], false);
    assert_eq!(result["checkedResult"], true);
}

#[test]
fn shared_management_contracts_and_per_module_counts() {
    use chiribana_core::contracts;
    let f = Fixture::new();
    f.add("b", json!({"provides":{"other":{"methods":["read"]}}}));
    f.add("a",json!({"provides":{
        "settings":{"methods":["values","applied"],"contracts":{"values":"settings.values.v1","applied":"settings.applied.v1"}},
        "runtime":{"methods":["status"],"version":"1","contracts":{"status":"runtime.status.v1"}},
        "update":{"methods":["check","preflight"],"version":"1.0.0","contracts":{"check":"update.check.v1","preflight":"update.preflight.v1"}}
    }}));
    f.add("bad", json!({"provides":{"other":{"methods":["read"],"contracts":{"read":"unknown"}}}}));
    let r = f.load();
    let report = contracts::list(&r).unwrap();
    assert_eq!(report["declaredMethods"], 6);
    assert_eq!(report["covered"], 5);
    assert_eq!(
        report["modules"],
        json!([
            {"module":"a","declaredMethods":5,"covered":5,"unversionedProviders":1},
            {"module":"b","declaredMethods":1,"covered":0,"unversionedProviders":1}
        ])
    );
    for (cap, method, data) in [
        ("settings", "values", json!({})),
        ("settings", "applied", json!({"example":false})),
        ("runtime", "status", json!({})),
        ("update", "check", json!({"version":"v1"})),
        ("update", "preflight", json!({"supported":true})),
    ] {
        let check = |v: Value| contracts::check(&r, "a", cap, method, &v.to_string());
        assert_eq!(check(json!({"args":[],"data":data})).unwrap()["checkedResult"], true);
        assert_eq!(check(json!({"args":["extra"]})).unwrap_err().code, "contract_arguments");
        assert_eq!(check(json!({"args":[],"data":[]})).unwrap_err().code, "contract_result");
        if cap == "update" {
            assert_eq!(check(json!({"args":[],"data":{}})).unwrap_err().code, "contract_result");
        }
    }
}

#[test]
fn contracts_optional_rest_nested_and_result_only() {
    use chiribana_core::contracts;
    let f = Fixture::new();
    f.add("sample", json!({"provides":{"demo":{"version":"1.0.0",
        "methods":["lookup","read","limited","export"],
        "contracts":{"limited":{"args":[],"optionalArgs":["boolean"],"result":"null"}},
        "extendedContracts":{
            "lookup":{"args":[{"filter":{"page":"integer"}}],"optionalArgs":["boolean"],"rest":"integer",
                      "result":"object","required":{"report":{"totals":{"count":"integer"},"empty":"null"}},"deprecated":true},
            "read":"logs.read.text.v1","export":"backup.export.envelope.v1"}
    }}}));
    let r = f.load();
    let check =
        |method: &str, v: Value| contracts::check(&r, "sample", "demo", method, &v.to_string());
    let arg = r#"{"filter":{"page":2,"extra":true}}"#;
    let data = json!({"report":{"totals":{"count":5},"empty":null,"more":true}});
    for args in [json!([arg]), json!([arg, "true"]), json!([arg, "false", "1", "2"])] {
        let v = check("lookup", json!({"args":args,"data":data})).unwrap();
        assert_eq!(v["checkedArguments"], true);
        assert_eq!(v["checkedResult"], true);
    }
    for args in [
        json!([]),
        json!(["{}"]),
        json!([r#"{"filter":{"page":"1"}}"#]),
        json!([arg, "1"]),
        json!([arg, "true", "false"]),
    ] {
        assert_eq!(check("lookup", json!({"args":args})).unwrap_err().code, "contract_arguments");
    }
    let mut args = vec![arg, "true"];
    args.resize(32, "1");
    assert!(check("lookup", json!({"args":args})).is_ok());
    args.push("1");
    assert_eq!(check("lookup", json!({"args":args})).unwrap_err().code, "contract_arguments");
    for invalid in [
        json!({}),
        json!({"report":[]}),
        json!({"report":{"totals":{"count":false},"empty":null}}),
        json!({"report":{"totals":{"count":0}}}),
    ] {
        assert_eq!(
            check("lookup", json!({"args":[arg],"data":invalid})).unwrap_err().code,
            "contract_result"
        );
    }
    assert!(check("limited", json!({"args":[],"data":null})).is_ok());
    assert!(check("limited", json!({"args":["false"]})).is_ok());
    assert!(check("limited", json!({"args":["true","false"]})).is_err());
    let log = json!({"value":"test","lines":1,"size":4,"truncated":false});
    for sample in [json!({"data":log}), json!({"args":vec!["legacy";40],"data":log})] {
        let checked = check("read", sample).unwrap();
        assert_eq!(checked["checkedArguments"], false);
        assert_eq!(checked["checkedResult"], true);
    }
    assert_eq!(check("read", json!({"args":[]})).unwrap_err().code, "invalid_arguments");
    assert_eq!(
        check("read", json!({"args":["a\u{0}"],"data":log})).unwrap_err().code,
        "contract_arguments"
    );
    assert_eq!(check("read", json!({"data":{"value":"x"}})).unwrap_err().code, "contract_result");
    assert_eq!(
        check("export", json!({"data":{"format":1,"module":"sample","payload":[]}}))
            .unwrap_err()
            .code,
        "contract_result"
    );
    let list = contracts::list(&r).unwrap();
    assert_eq!(list["resultOnly"], 2);
    assert_eq!(list["covered"], 4);
    assert_eq!(
        chiribana_core::governance::resolve(&r, "demo", "lookup", "^1", None).unwrap()
            ["deprecated"],
        true
    );
}

#[test]
fn reject_ambiguous_contracts_and_excessive_shapes() {
    let f = Fixture::new();
    let mut deep = json!("integer");
    for _ in 0..8 {
        deep = json!({"a":deep});
    }
    let good = json!({"args":[],"result":"object","required":deep});
    f.add(
        "boundary",
        json!({"provides":{"demo":{"methods":["read"],"extendedContracts":{"read":good}}}}),
    );
    let mut fields = json!({});
    for i in 0..64 {
        fields[format!("k{i}")] = json!("string");
    }
    for (i, spec) in [
        json!({"args":[],"result":"object","required":{"x":deep}}),
        json!({"args":[{"x":"string"}],"result":"object","required":fields}),
        json!({"args":[],"result":"object","required":{"x":{}}}),
        json!({"args":[],"result":"object","optionalArgs":[{"":"integer"}]}),
        json!({"args":[],"result":"object","rest":null}),
        json!({"args":[{"integer":null}],"result":"object"}),
        json!({"args":[],"result":{"string":null}}),
        json!({"args":[],"result":"object","required":{"a":{"integer":null}}}),
        json!({"args":["string"],"result":"object","resultOnly":true}),
        json!({"args":[],"result":"object","resultOnly":true,"rest":"integer"}),
        json!({"args":[],"result":"object","resultOnly":true,"optionalArgs":["boolean"]}),
        json!({"args":vec!["string";32],"result":"object","rest":"string"}),
        json!({"args":vec!["string";32],"result":"object","optionalArgs":["boolean"]}),
        json!("unknown.v1"),
    ]
    .into_iter()
    .enumerate()
    {
        f.add(
            &format!("bad{i}"),
            json!({"provides":{"demo":{"methods":["read"],"extendedContracts":{"read":spec}}}}),
        );
    }
    f.add(
        "duplicate",
        json!({"provides":{"demo":{"methods":["read"],"contracts":{"read":"status.get.v1"},
        "extendedContracts":{"read":"logs.read.text.v1"}}}}),
    );
    for (i, spec) in [
        json!({"args":[],"optionalArgs":["boolean"],"result":"object"}),
        json!({"args":[],"rest":"integer","result":"object"}),
        json!("logs.read.text.v1"),
    ]
    .into_iter()
    .enumerate()
    {
        for key in ["queries", "tasks"] {
            f.add(&format!("{key}{i}"),json!({"provides":{"demo":{"methods":["read"],(key):["read"],"extendedContracts":{"read":spec}}}}));
        }
    }
    let r = f.load();
    for m in r.modules() {
        assert_eq!(m.valid, m.id == "boundary", "{}", m.id);
    }
}

fn diff_fixture(old: Value, new: Value) -> Value {
    use chiribana_core::{contracts, governance};
    let f = Fixture::new();
    f.add("demo", json!({"provides":old}));
    let baseline = governance::report(&f.load()).unwrap().to_string();
    f.add("demo", json!({"provides":new}));
    contracts::diff(&f.load(), &baseline).unwrap()
}

#[test]
fn diff_checks_inputs_and_results_in_opposite_directions() {
    let providers = |spec: Value| json!({"demo":{"version":"1.0.0","methods":["get"],"contracts":{"get":spec}}});
    for (a, b, reason) in [
        (
            json!({"args":[],"optionalArgs":["boolean"],"result":"object"}),
            json!({"args":["boolean"],"result":"object"}),
            "required_argument_added",
        ),
        (
            json!({"args":[],"rest":"integer","result":"object"}),
            json!({"args":[],"optionalArgs":["integer"],"result":"object"}),
            "argument_limit_reduced",
        ),
        (
            json!({"args":[{"q":"number"}],"result":"object"}),
            json!({"args":[{"q":"integer"}],"result":"object"}),
            "argument_type_narrowed",
        ),
        (
            json!({"args":["string"],"result":"object"}),
            json!({"args":["null"],"result":"object"}),
            "argument_type_narrowed",
        ),
        (
            json!({"args":[],"result":"object","required":{"a":{"b":"integer"}}}),
            json!({"args":[],"result":"object","required":{"a":{"b":"number"}}}),
            "result_guarantee_lost",
        ),
        (
            json!({"args":[],"result":"object","required":{"a":"boolean"}}),
            json!({"args":[],"result":"object"}),
            "result_guarantee_lost",
        ),
        (
            json!({"args":[],"result":"integer"}),
            json!({"args":[],"result":"number"}),
            "result_guarantee_lost",
        ),
        (
            json!({"args":[],"resultOnly":true,"result":"object"}),
            json!({"args":[],"rest":"string","result":"object"}),
            "arguments_restricted",
        ),
    ] {
        let forward = diff_fixture(providers(a.clone()), providers(b.clone()));
        assert_eq!(forward["changes"][0]["code"], reason, "{forward}");
        assert_eq!(forward["withoutMajorIncrease"], 1);
        let back = diff_fixture(providers(b), providers(a));
        assert_eq!(back["breaking"], 0, "{back}");
        assert_eq!(back["changes"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn diff_distinguishes_uncovered_methods_wildcards_and_versions() {
    let changes = diff_fixture(
        json!({
            "tools":{"methods":["a","b","c","d"],"version":"1","contracts":{"a":"status.get.v1","c":"status.get.v1"}},
            "other":{"methods":["get"]},"star":{},"rollback":{"methods":["a"],"version":"1.2.0"},
            "gone":{"methods":["a"],"version":"1"}
        }),
        json!({
            "tools":{"methods":["a","c","d","e"],"version":"2.0.0","contracts":{
                "c":{"args":[],"result":"object","deprecated":true},"d":"status.get.v1"}},
            "added":{"methods":["get"]},"star":{"methods":["get"]},
            "rollback":{"methods":["a"],"version":"1.2.0-rc.1"},"gone":{"methods":["a"]}
        }),
    );
    let rows = changes["changes"].as_array().unwrap();
    let codes: Vec<_> = rows.iter().map(|row| row["code"].as_str().unwrap()).collect();
    for code in [
        "contract_removed",
        "method_removed",
        "method_added",
        "contract_added",
        "deprecated",
        "provider_added",
        "provider_removed",
        "wildcard_restricted",
        "version_rollback",
        "version_lost",
        "version_changed",
    ] {
        assert!(codes.contains(&code), "{changes}");
    }
    assert_eq!(changes["breaking"], 5);
    assert_eq!(changes["withoutMajorIncrease"], 0);
    assert_eq!(
        rows.iter().find(|r| r["code"] == "method_removed").unwrap()["majorIncreased"],
        true
    );
}

#[test]
fn diff_rejects_bad_baselines_and_reads_old_inventory() {
    use chiribana_core::{contracts, governance};
    let f = Fixture::new();
    f.add("demo",json!({"provides":{"tools":{"methods":["a","b"],"contracts":{"a":"status.get.v1"},"version":"1"},"other":{"methods":["get"]}}}));
    let r = f.load();
    let mut baseline = governance::report(&r).unwrap();
    let check = |v: &Value| contracts::diff(&r, &v.to_string());
    assert_eq!(check(&baseline).unwrap()["changes"], json!([]));
    for p in
        baseline["permissions"]["modules"][0]["providers"].as_object_mut().unwrap().values_mut()
    {
        p.as_object_mut().unwrap().remove("version");
    }
    let old = check(&baseline).unwrap();
    assert_eq!(old["changes"], json!([]));
    assert_eq!(old["unknownBaselineVersions"], 1);
    assert_eq!(check(&json!({})).unwrap_err().code, "invalid_baseline");
    assert_eq!(contracts::diff(&r, &"x".repeat(65537)).unwrap_err().code, "baseline_too_large");
    let mut wrong = baseline.clone();
    wrong["contracts"]["declaredMethods"] = json!(0);
    assert_eq!(check(&wrong).unwrap_err().code, "invalid_baseline");
    wrong = baseline.clone();
    wrong["contracts"]["contracts"][0]["contract"]["args"] = json!(vec!["string"; 33]);
    assert_eq!(check(&wrong).unwrap_err().code, "invalid_baseline");
    let row = baseline["contracts"]["contracts"][0].clone();
    baseline["contracts"]["contracts"].as_array_mut().unwrap().push(row);
    baseline["contracts"]["covered"] = json!(2);
    assert_eq!(check(&baseline).unwrap_err().code, "invalid_baseline");
}
