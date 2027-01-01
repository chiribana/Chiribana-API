//! Standalone integration runner: a copy of this executable is the fake provider.
// The production CLI and its Android root check are never modified for tests.
#[path = "../src/diagnostics.rs"]
mod diagnostics;
use chiribana_backup as backup;
use chiribana_config as config;
use chiribana_core::{
    events,
    registry::Registry,
    services,
    tasks::{self, Job},
};
use chiribana_core::{metrics, scheduler, state, storage};
use chiribana_logs as logs;
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

fn deep_result() -> Value {
    serde_json::from_str(&format!("{}0{}", "[".repeat(125), "]".repeat(125))).unwrap()
}

fn fake(args: &[String]) {
    let data = match (args[0].as_str(), args[1].as_str()) {
        ("events", "accept") => {
            let count = fs::read_to_string("attempts").unwrap_or_default();
            fs::write("attempts", format!("{count}x")).unwrap();
            if Path::new("fail").exists() {
                println!("{}", json!({"apiVersion":1,"ok":false,"error":{"code":"rejected"}}));
                return;
            }
            if env::var("CHIRIBANA_MODULE_ID").unwrap() == "demo" {
                println!(
                    "{}",
                    json!({"apiVersion":1,"ok":true,"data":{},"events":[{"event":"demo:received"}]})
                );
                return;
            }
            deep_result()
        }
        ("logs", "read") => {
            let text = if args.len() > 2 { args[2..].join("|") } else { "one\ntwo\n三\n".into() };
            json!({"value":text,"lines":text.split('\n').count(),"size":text.len(),"truncated":false})
        }
        ("backup", "export") => json!({"format":1,"module":"demo","payload":{"args":&args[2..]}}),
        ("verify", "bad" | "badResult") => {
            println!(
                "{}",
                json!({"apiVersion":1,"ok":true,"data":[],"events":[{"event":"demo:received"}]})
            );
            return;
        }
        ("status", "get") => json!({"healthy":false,"detail":"test"}),
        ("service", "reload") => json!({"reloaded":true}),
        ("work", "deep") => deep_result(),
        ("work", "slow") => {
            let id = env::var("CHIRIBANA_TASK_ID").unwrap().parse().unwrap();
            tasks::progress(id, 42).unwrap();
            thread::sleep(Duration::from_secs(8));
            json!({})
        }
        ("work", "timeout") => {
            thread::sleep(Duration::from_secs(4));
            json!({})
        }
        ("settings", "values") => serde_json::from_slice(&fs::read("config").unwrap()).unwrap(),
        ("settings", "set") => {
            let mut values: Value = serde_json::from_slice(&fs::read("config").unwrap()).unwrap();
            if args[2] == "size" && args[3] == "13" {
                println!("{}", json!({"apiVersion":1,"ok":false,"error":{"code":"rejected"}}));
                return;
            }
            values[&args[2]] = serde_json::from_str(&args[3]).unwrap();
            fs::write("config", values.to_string()).unwrap();
            json!({})
        }
        _ => panic!("unexpected provider request"),
    };
    println!("{}", json!({"apiVersion":1,"ok":true,"data":data}));
}

fn add(root: &Path, id: &str, mut manifest: Value) {
    let dir = root.join(id);
    fs::create_dir_all(&dir).unwrap();
    let exe = if cfg!(windows) { "sample.exe" } else { "sample" };
    fs::copy(env::current_exe().unwrap(), dir.join(exe)).unwrap();
    manifest["id"] = json!(id);
    manifest["api"] = json!(1);
    for (_, p) in manifest["provides"].as_object_mut().unwrap().iter_mut() {
        p["entry"] = json!(exe);
    }
    fs::write(dir.join("chiribana.json"), manifest.to_string()).unwrap();
}

fn wait(id: u64, done: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let record = tasks::inspect(Some(id)).unwrap();
        if done(&record) {
            return record;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "job did not complete: {record}");
        thread::sleep(Duration::from_millis(40));
    }
}

fn job(r: &Registry, cap: &str, method: &str) -> u64 {
    tasks::start(
        r,
        Job::Provider { module: "demo".into(), capability: cap.into(), method: method.into() },
    )
    .unwrap()["id"]
        .as_u64()
        .unwrap()
}

fn run(root: &Path) {
    let listener = json!({"listens":["demo:change"],"filters":{"demo:change":{"region":"local"}}});
    add(
        root,
        "demo",
        json!({
            "provides":{
                "logs":{"methods":["read"],"extendedContracts":{"read":"logs.read.text.v1"}},
                "backup":{"methods":["export"],"extendedContracts":{"export":"backup.export.envelope.v1"}},
                "settings":{"transactionKeys":["flag","size"],"methods":["values","set"],
                    "schema":{"schemaVersion":2,"migrations":[{"from":1,"rename":{"old":"size"}}],"fields":[
                        {"id":"flag","type":"switch"},{"id":"size","type":"integer","min":0,"max":20},
                        {"id":"secret","type":"text"},{"id":"fixed","type":"text","readonly":true}
                    ]}},
                "events":{"methods":["accept"]},
                "verify":{"methods":["bad","badResult"],"contracts":{"bad":{"args":[],"result":"object"}},
                    "extendedContracts":{"badResult":"logs.read.text.v1"}},
                "status":{"methods":["get"],"queries":["get"],"contracts":{"get":"status.get.v1"}},
                "service":{"methods":["reload"]},
                "work":{"methods":["slow","timeout","deep"],"tasks":["slow","timeout","deep"],"timeoutMs":1000}
            },
            "events":{"listens":["demo:change"],"emits":["demo:change","demo:received"],
                "filters":listener["filters"]}
        }),
    );
    add(root, "other", json!({"provides":{"events":{"methods":["accept"]}},"events":listener}));
    let r = Registry::load(root).unwrap();
    assert!(r.modules().iter().all(|m| m.valid));
    let demo = root.join("demo");
    let other = root.join("other");
    assert_eq!(services::list(&r)["services"].as_array().unwrap().len(), 1);
    let wrong = chiribana_core::provider::call_module_capability(&r, "demo", "verify", "bad", &[])
        .unwrap_err();
    assert_eq!(wrong.code, "contract_result");
    let wrong = chiribana_core::provider::call_module_capability(
        &r,
        "demo",
        "verify",
        "badResult",
        &["legacy".into()],
    )
    .unwrap_err();
    assert_eq!(wrong.code, "contract_result");
    assert_eq!(events::summary().unwrap()["counts"]["pending"], 0);
    let extra = chiribana_core::provider::call_module_capability(
        &r,
        "demo",
        "status",
        "get",
        &["extra".into()],
    )
    .unwrap_err();
    assert_eq!(extra.code, "contract_arguments");
    println!("contracts: rejected surplus args and invalid data before event delivery");
    let status = services::call(&r, "demo", "health").unwrap();
    assert_eq!(status["reachable"], true);
    assert_eq!(status["healthy"], false);
    assert_eq!(services::call(&r, "demo", "reload").unwrap()["data"]["reloaded"], true);
    assert_eq!(services::call(&r, "demo", "stop").unwrap_err().code, "method_not_allowed");
    println!("services: discovery, live health and declared lifecycle passed");

    fs::write(demo.join("config"), r#"{"flag":false,"size":4,"secret":"keep"}"#).unwrap();
    for invalid in
        [json!({"size":21}), json!({"flag":1}), json!({"fixed":"x"}), json!({"unknown":1})]
    {
        assert!(config::validate(&r, "demo", &invalid).is_err());
    }
    assert_eq!(config::migrate(&r, "demo", 1, json!({"old":6})).unwrap()["values"]["size"], 6);
    assert!(config::migrate(&r, "demo", 1, json!({"old":6,"size":7})).is_err());
    assert!(config::transaction(&r, "demo", json!({"secret":"x"}), None).is_err());
    let patch = json!({"flag":true,"size":10});
    assert_eq!(config::transaction(&r, "demo", patch.clone(), Some(0)).unwrap()["revision"], 1);
    assert_eq!(
        config::transaction(&r, "demo", patch, Some(0)).unwrap_err().code,
        "config_conflict"
    );
    config::rollback(&r, "demo", 1).unwrap();
    assert_eq!(config::values(&r, "demo").unwrap()["size"], 4);
    let failed = config::transaction(&r, "demo", json!({"flag":true,"size":13}), None).unwrap_err();
    assert_eq!(failed.code, "transaction_reverted");
    assert_eq!(config::values(&r, "demo").unwrap()["flag"], false);
    assert!(!fs::read_to_string(root.join("state/config-demo.json")).unwrap().contains("secret"));
    let rev = config::transaction(&r, "demo", json!({"size":7}), None).unwrap()["revision"]
        .as_u64()
        .unwrap();
    let file = demo.join("chiribana.json");
    let mut upgraded: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    upgraded["provides"]["settings"]["schema"]["schemaVersion"] = json!(3);
    fs::write(&file, upgraded.to_string()).unwrap();
    let newer = Registry::load(root).unwrap();
    assert!(config::rollback(&newer, "demo", rev).is_err());
    assert_eq!(config::history(&newer, "demo").unwrap()["history"][0]["stage"], "committed");
    upgraded["provides"]["settings"]["schema"]["schemaVersion"] = json!(2);
    fs::write(&file, upgraded.to_string()).unwrap();
    config::set(&r, "demo", "size", "8").unwrap();
    assert_eq!(config::rollback(&r, "demo", rev).unwrap_err().code, "config_conflict");
    let journal = root.join("state/config-demo.json");
    let mut log: Value = serde_json::from_slice(&fs::read(&journal).unwrap()).unwrap();
    log["changes"].as_array_mut().unwrap().last_mut().unwrap()["stage"] = json!("pending");
    fs::write(&journal, log.to_string()).unwrap();
    assert_eq!(config::set(&r, "demo", "size", "10").unwrap_err().code, "recovery_required");
    assert_eq!(backup::restore(&r, "demo", &[]).unwrap_err().code, "recovery_required");
    assert_eq!(config::rollback(&r, "demo", rev).unwrap_err().code, "config_conflict");
    fs::write(demo.join("config"), r#"{"flag":false,"size":7,"secret":"keep"}"#).unwrap();
    config::rollback(&r, "demo", rev).unwrap();
    assert_eq!(config::values(&r, "demo").unwrap()["size"], 4);
    let snapshot = config::snapshot(&r, "demo").unwrap();
    assert_eq!(snapshot["values"], json!({"size":4,"flag":false}));
    config::set(&r, "demo", "size", "5").unwrap();
    let patch = json!({"size":9,"flag":true});
    assert_eq!(
        config::commit(&r, "demo", &snapshot, patch.clone()).unwrap_err().code,
        "config_conflict"
    );
    assert_eq!(config::values(&r, "demo").unwrap()["flag"], false);
    let now = config::snapshot(&r, "demo").unwrap();
    let committed = config::commit(&r, "demo", &now, patch.clone()).unwrap();
    assert_eq!(config::commit(&r, "demo", &now, patch).unwrap_err().code, "config_conflict");
    config::rollback(&r, "demo", committed["revision"].as_u64().unwrap()).unwrap();
    assert_eq!(config::snapshot(&r, "demo").unwrap()["values"], now["values"]);
    println!("config: schema, migration, no secret snapshots, rollback, stale writes and failed writes passed");

    assert!(tasks::start(
        &r,
        Job::Provider {
            module: "demo".into(),
            capability: "settings".into(),
            method: "set".into()
        }
    )
    .is_err());
    let id = job(&r, "status", "get");
    assert_eq!(wait(id, |t| t["state"] == "succeeded")["result"]["data"]["healthy"], false);
    let id = job(&r, "work", "slow");
    wait(id, |t| t["progress"] == 42);
    assert!(tasks::progress(id, 20).is_err());
    tasks::cancel(id).unwrap();
    wait(id, |t| t["state"] == "cancelled");
    let deep_task = wait(job(&r, "work", "deep"), |t| t["state"] == "succeeded");
    assert_eq!(deep_task["result"], json!({"omitted":true,"reason":"result_too_deep"}));
    assert_eq!(metrics::report(false).unwrap()["samples"], 0);
    metrics::configure(Some(true)).unwrap();
    wait(job(&r, "work", "timeout"), |t| t["state"] == "timed_out");
    assert_eq!(metrics::report(true).unwrap()["groups"][0]["timeouts"], 1);
    let guard = state::lock(&state::dir().join("metrics.lock"), None).unwrap();
    assert_eq!(services::call(&r, "demo", "health").unwrap()["reachable"], true);
    drop(guard);
    assert_eq!(metrics::report(false).unwrap()["samples"], 1);
    let samples = state::dir().join("metrics.ring");
    for _ in 0..256 {
        metrics::record("cli:modules.list", Instant::now(), &Ok(Value::Null));
    }
    let report = metrics::report(false).unwrap();
    assert_eq!(report["samples"], 256);
    assert_eq!(report["groups"][0]["calls"], 256);
    assert_eq!(fs::metadata(&samples).unwrap().len(), 49160);
    fs::write(&samples, "bad").unwrap();
    assert_eq!(services::call(&r, "demo", "health").unwrap()["reachable"], true);
    assert!(metrics::report(false).is_err());
    metrics::configure(None).unwrap();
    metrics::configure(Some(false)).unwrap();
    println!("metrics: provider timeout, busy recorder, damaged state and clear passed");
    let table = root.join("state/tasks.json");
    let mut saved: Value = serde_json::from_slice(&fs::read(&table).unwrap()).unwrap();
    saved["tasks"][0]["state"] = json!("running");
    saved["tasks"][1]["state"] = json!("queued");
    saved["tasks"][1]["createdMs"] = json!(0);
    fs::write(&table, saved.to_string()).unwrap();
    assert_eq!(tasks::inspect(Some(1)).unwrap()["state"], "interrupted");
    assert_eq!(tasks::inspect(Some(2)).unwrap()["state"], "interrupted");
    println!("tasks: opt-in, background execution, progress, cancellation and timeout passed");

    fs::write(other.join("fail"), "").unwrap();
    events::emit(&r, "demo", "demo:change", json!({"region":"remote"})).unwrap();
    events::emit(&r, "demo", "demo:change", json!({"region":"local"})).unwrap();
    let id = tasks::start(&r, Job::Dispatch { event: Some("demo:change".into()) }).unwrap()["id"]
        .as_u64()
        .unwrap();
    let result = wait(id, |t| t["state"] == "succeeded");
    assert_eq!(events::summary().unwrap()["counts"]["dead"], 1);
    assert_eq!(result["result"]["dead"], 1);
    assert_eq!(events::filtered(0, None, Some("dead")).unwrap()["events"][0]["seq"], 2);
    assert_eq!(
        events::filtered(0, Some("demo:received"), None).unwrap()["events"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(fs::read_to_string(demo.join("attempts")).unwrap(), "x");
    assert_eq!(fs::read_to_string(other.join("attempts")).unwrap(), "xxx");
    fs::remove_file(other.join("fail")).unwrap();
    events::retry_dead(2).unwrap();
    assert_eq!(events::retry_dead(2).unwrap_err().code, "event_not_dead");
    events::dispatch_event(&r, Some("demo:change")).unwrap();
    let delivered = events::filtered(0, None, Some("delivered")).unwrap();
    let delivery = delivered["events"][0]["deliveries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["module"] == "other")
        .unwrap();
    assert_eq!(delivery["ok"], true);
    assert_eq!(delivery["result"], json!({"omitted":true,"reason":"result_too_deep"}));
    assert_eq!(fs::read_to_string(demo.join("attempts")).unwrap(), "x");
    assert_eq!(events::summary().unwrap()["delivered"][0]["seq"], 2);
    assert_eq!(events::retry_dead(2).unwrap_err().code, "event_not_dead");
    events::acknowledge(2).unwrap();
    assert_eq!(events::filtered(0, None, Some("dead")).unwrap()["events"], json!([]));
    let mut queue: Value =
        serde_json::from_slice(&fs::read(root.join("state/events.json")).unwrap()).unwrap();
    let mut sample = queue["events"][2].clone();
    queue["events"] = json!((1..=256)
        .map(|i| {
            sample["seq"] = json!(i);
            sample.clone()
        })
        .collect::<Vec<_>>());
    queue["next_seq"] = json!(256);
    fs::write(root.join("state/events.json"), queue.to_string()).unwrap();
    assert_eq!(
        events::emit(&r, "demo", "demo:received", json!({})).unwrap_err().code,
        "event_queue_full"
    );
    assert_eq!(events::summary().unwrap()["counts"]["pending"], 256);
    queue["events"][7]["confirmed"] = json!(true);
    queue["events"][7]["delivered"] = json!(true);
    fs::write(root.join("state/events.json"), queue.to_string()).unwrap();
    assert_eq!(events::emit(&r, "demo", "demo:received", json!({})).unwrap()["seq"], 257);
    assert_eq!(events::queue(0).unwrap()["events"][0]["seq"], 1);
    assert_eq!(events::queue(0).unwrap()["events"][7]["seq"], 9);
    schedules(&r, root);
    utilities(&r, root);
    let summary = diagnostics::summary(&r);
    assert_eq!(summary["issues"], json!([]));
    assert_eq!(summary["events"]["pending"], 256);
    for secret in ["secret", "keep", "payload", "result", "detail", "region"] {
        assert!(!summary.to_string().contains(secret));
    }
    fs::write(root.join("state/tasks.json"), "{broken").unwrap();
    let partial = diagnostics::summary(&r);
    assert!(partial["tasks"].is_null());
    assert_eq!(partial["issues"][0]["component"], "tasks");
    assert_eq!(partial["events"]["pending"], 256);
    println!("diagnostics: metadata only and partial failure passed");
    println!("events: filters, retry, listener deduplication, nested emit, dead letter and recovery passed");
}

fn schedules(r: &Registry, root: &Path) {
    let spec = json!({"module":"demo","capability":"status","method":"get"});
    for (key, value) in [
        ("everySec", json!(9)),
        ("retries", json!(4)),
        ("command", json!("ignored")),
        ("method", json!("slow")),
    ] {
        let mut bad = spec.clone();
        bad[key] = value;
        assert!(scheduler::create(r, bad).is_err());
    }
    let mut paused = spec.clone();
    paused["afterTask"] = json!(1);
    let id = scheduler::create(r, paused).unwrap()["id"].as_u64().unwrap();
    scheduler::manage(id, "pause").unwrap();
    let tick = || scheduler::tick(|| Registry::load(root)).unwrap();
    assert_eq!(tick()["plans"][0]["last"], "dependency_failed");
    scheduler::manage(id, "remove").unwrap();
    let id = scheduler::create(r, spec.clone()).unwrap()["id"].as_u64().unwrap();
    scheduler::manage(id, "pause").unwrap();
    assert_eq!(tick()["started"], json!([]));
    scheduler::manage(id, "resume").unwrap();
    let lock = state::lock(&state::dir().join("scheduler.lock"), None).unwrap();
    assert_eq!(scheduler::tick(|| Registry::load(root)).unwrap_err().code, "scheduler_busy");
    drop(lock);
    let result = tick();
    let task = result["started"][0]["task"].as_u64().unwrap();
    assert_eq!(tick()["started"], json!([]));
    wait(task, |v| v["state"] == "succeeded");
    assert_eq!(tick()["plans"][0]["last"], "succeeded");
    assert_eq!(tick()["started"], json!([]));
    scheduler::manage(id, "remove").unwrap();
    let id = scheduler::create(r, spec).unwrap()["id"].as_u64().unwrap();
    fs::write(root.join("demo/disable"), "").unwrap();
    assert_eq!(tick()["plans"][0]["last"], "schedule_not_allowed");
    fs::remove_file(root.join("demo/disable")).unwrap();
    scheduler::manage(id, "remove").unwrap();
    println!("scheduler: bounds, failed dependency, lock, single dispatch and revocation passed");
}

fn utilities(r: &Registry, root: &Path) {
    assert!(storage::write(r, "demo", "../escape", Some(json!(1)), None).is_err());
    assert!(storage::write(r, "missing", "test", Some(json!(1)), None).is_err());
    assert_eq!(
        storage::write(r, "demo", "pref", Some(Value::Null), Some(0)).unwrap()["revision"],
        1
    );
    assert_eq!(storage::inspect(r, "demo", Some("pref")).unwrap()["value"], Value::Null);
    assert!(storage::inspect(r, "other", Some("pref")).is_err());
    let wins = thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|i| {
                scope.spawn(move || storage::write(r, "demo", "pref", Some(json!(i)), Some(1)))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).filter(Result::is_ok).count()
    });
    assert_eq!(wins, 1);
    assert_eq!(storage::write(r, "demo", "pref", None, Some(2)).unwrap()["changed"], true);
    assert_eq!(storage::write(r, "demo", "pref", None, Some(3)).unwrap()["changed"], false);
    assert!(storage::write(r, "demo", "big", Some(json!("a".repeat(32768))), None).is_err());
    for i in 0..8 {
        storage::write(r, "demo", &format!("k{i}"), Some(json!("a".repeat(32000))), None).unwrap();
    }
    assert_eq!(
        storage::write(r, "demo", "limit", Some(json!("a".repeat(32000))), None).unwrap_err().code,
        "storage_quota"
    );
    assert_eq!(storage::inspect(r, "demo", None).unwrap()["keys"].as_array().unwrap().len(), 8);
    fs::write(root.join("state/storage-other.json"), "{broken").unwrap();
    assert_eq!(
        storage::write(r, "other", "k", Some(json!(1)), None).unwrap_err().code,
        "state_invalid"
    );
    assert_eq!(fs::read_to_string(root.join("state/storage-other.json")).unwrap(), "{broken");
    let nested = (0..35).fold(Value::Null, |inner, _| json!([inner]));
    assert_eq!(
        storage::write(r, "demo", "deep", Some(nested), None).unwrap_err().code,
        "value_too_deep"
    );
    println!("storage: isolation, quotas, concurrent revisions and corrupt state passed");
    let legacy_args = vec!["legacy".to_string(), "42".to_string()];
    assert_eq!(logs::read(r, "demo", &legacy_args).unwrap()["data"]["value"], "legacy|42");
    assert_eq!(
        backup::export(r, "demo", &legacy_args).unwrap()["data"]["payload"]["args"],
        json!(legacy_args)
    );
    assert_eq!(logs::tail(r, "demo", 2).unwrap()["lines"], json!(["two", "三"]));
    assert!(logs::append(r, "demo", "trace", "event", json!({})).is_err());
    assert!(logs::append(r, "demo", "warn", "", json!({})).is_err());
    for i in 0..3 {
        logs::append(r, "demo", ["info", "error", "warn"][i], "line\nbreak", json!({"n":i}))
            .unwrap();
    }
    let first = logs::query(r, "demo", "warn", 0, 1, false).unwrap();
    assert_eq!(first["entries"][0]["seq"], 2);
    assert_eq!(first["more"], true);
    let page = logs::query(r, "demo", "warn", 2, 1, true).unwrap();
    let line = page["jsonl"].as_str().unwrap();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(serde_json::from_str::<Value>(line).unwrap()["fields"]["n"], 2);
    let entries: Vec<_> = (1..=256)
        .map(|seq| json!({"seq":seq,"timeMs":1,"level":"info","message":"entry","fields":{}}))
        .collect();
    fs::write(root.join("state/logs-demo.json"), json!({"next":256,"entries":entries}).to_string())
        .unwrap();
    assert_eq!(logs::append(r, "demo", "info", "next", json!({})).unwrap()["rotated"], 1);
    assert_eq!(logs::query(r, "demo", "info", 0, 5, false).unwrap()["gap"], true);
    let rows: Vec<_>=(1..=128).map(|seq|json!({"seq":seq,"timeMs":seq,"level":"warn","message":"a".repeat(2000),"fields":{}})).collect();
    fs::write(root.join("state/logs-demo.json"), json!({"next":128,"entries":rows}).to_string())
        .unwrap();
    assert!(
        logs::append(r, "demo", "warn", "next", json!({})).unwrap()["rotated"].as_u64().unwrap()
            > 0
    );
    assert!(
        logs::query(r, "demo", "info", 0, 256, false).unwrap()["entries"].to_string().len()
            <= 256 * 1024
    );
    let search = |filter: Value| logs::search(r, &filter.to_string());
    fs::copy(root.join("state/logs-demo.json"), root.join("state/logs-other.json")).unwrap();
    let mut large_filter = json!({"modules":["demo","other"],"limit":256});
    let big = search(large_filter.clone()).unwrap();
    assert_eq!(big["more"], true);
    large_filter["cursors"] = big["cursors"].clone();
    let next = search(large_filter).unwrap();
    for id in ["demo", "other"] {
        let start = big["cursors"][id].as_u64().unwrap();
        assert!(start > 0);
        let first =
            next["entries"].as_array().unwrap().iter().find(|row| row["module"] == id).unwrap();
        assert_eq!(first["seq"], start + 1);
    }
    assert_eq!(big["gaps"], json!(["demo", "other"]));
    assert!(big["entries"].to_string().len() <= 256 * 1024);
    for invalid in [
        json!({"modules":[]}),
        json!({"modules":["demo","demo"]}),
        json!({"modules":["demo"],"cursors":{"other":5}}),
        json!({"modules":["demo"],"limit":0}),
        json!({"modules":["demo"],"limit":257}),
        json!({"modules":["demo"],"contains":"x".repeat(257)}),
        json!({"modules":["demo"],"unknown":true}),
        json!({"modules":vec!["demo";17]}),
    ] {
        assert_eq!(search(invalid).unwrap_err().code, "invalid_arguments");
    }
    assert_eq!(
        search(json!({"modules":["demo"],"minimum":"trace"})).unwrap_err().code,
        "invalid_log_level"
    );
    assert_eq!(search(json!({"modules":["missing"]})).unwrap_err().code, "module_not_found");
    for (id, times) in [("demo", [10, 4, 20, 21]), ("other", [10, 11, 12, 13])] {
        let entries: Vec<_> = times
            .iter()
            .enumerate()
            .map(|(i, t)| {
                json!({
                    "seq":i+1, "timeMs":t, "level":if i==3 {"info"} else {"warn"},
                    "message":if i==2 {"ignored"} else {"事件 42"}, "fields":{"ignored":"42"}
                })
            })
            .collect();
        fs::write(
            root.join(format!("state/logs-{id}.json")),
            json!({"next":4,"entries":entries}).to_string(),
        )
        .unwrap();
    }
    let mut filter =
        json!({"modules":["other","demo"],"minimum":"warn","contains":"事件","limit":1});
    for (id, seq) in [("demo", 1), ("demo", 2), ("other", 1), ("other", 2)] {
        let result = search(filter.clone()).unwrap();
        assert_eq!(result["entries"].as_array().unwrap().len(), 1);
        assert_eq!(result["entries"][0]["module"], id);
        assert_eq!(result["entries"][0]["seq"], seq);
        assert_eq!(result["more"], !(id == "other" && seq == 2));
        filter["cursors"] = result["cursors"].clone();
    }
    assert_eq!(filter["cursors"], json!({"demo":4,"other":4}));
    assert_eq!(search(filter).unwrap()["entries"], json!([]));
    let none = search(json!({"modules":["demo"],"contains":"missing"})).unwrap();
    assert_eq!(none["cursors"]["demo"], 4);
    assert_eq!(none["entries"], json!([]));
    println!("logs: provider text, level, cursor, rotation, JSONL and multi-source search passed");
    let file = root.join("demo/chiribana.json");
    let original = fs::read(&file).unwrap();
    let mut old: Value = serde_json::from_slice(&original).unwrap();
    old["provides"]["settings"]["transactionKeys"] = json!(["old"]);
    old["provides"]["settings"]["schema"] = json!([{"id":"old","type":"integer"}]);
    let live = fs::read(root.join("demo/config")).unwrap();
    fs::write(root.join("demo/config"), json!({"old":17}).to_string()).unwrap();
    fs::write(&file, old.to_string()).unwrap();
    let previous = backup::create(&Registry::load(root).unwrap(), "demo", &[]).unwrap();
    fs::write(&file, original).unwrap();
    fs::write(root.join("demo/config"), live).unwrap();
    let migrated = backup::preview(r, "demo", &previous.to_string(), &["old".into()]).unwrap();
    assert_eq!(migrated["changes"][0]["key"], "size");
    assert_eq!(migrated["changes"][0]["after"], 17);
    let archive = backup::create(r, "demo", &[]).unwrap();
    let text = archive.to_string();
    assert!(!text.contains("secret"));
    assert!(backup::verify("other", &text).is_err());
    assert!(backup::create(r, "demo", &["secret".into()]).is_err());
    let mut damaged = archive.clone();
    damaged["body"] = json!("changed");
    assert_eq!(backup::verify("demo", &damaged.to_string()).unwrap_err().code, "backup_checksum");
    let selected = ["size".to_string()];
    config::set(r, "demo", "size", "11").unwrap();
    config::set(r, "demo", "flag", "true").unwrap();
    let preview = backup::preview(r, "demo", &text, &selected).unwrap();
    assert_eq!(preview["changes"].as_array().unwrap().len(), 1);
    let snap = &preview["snapshot"];
    assert_eq!(
        backup::apply(r, "demo", &text, snap, &[]).unwrap_err().code,
        "backup_preview_changed"
    );
    config::set(r, "demo", "size", "12").unwrap();
    assert_eq!(
        backup::apply(r, "demo", &text, snap, &selected).unwrap_err().code,
        "config_conflict"
    );
    let current = backup::preview(r, "demo", &text, &selected).unwrap();
    let result = backup::apply(r, "demo", &text, &current["snapshot"], &selected).unwrap();
    assert_eq!(config::values(r, "demo").unwrap()["flag"], true);
    assert_eq!(config::values(r, "demo").unwrap()["size"], 5);
    config::rollback(r, "demo", result["revision"].as_u64().unwrap()).unwrap();
    assert_eq!(config::values(r, "demo").unwrap()["size"], 12);
    println!(
        "backup: checksum, module binding, field selection, stale preview and rollback passed"
    );
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "tasks.worker") {
        let root = PathBuf::from(env::var_os("CHIRIBANA_MODULES_DIR").unwrap());
        tasks::work(args[1].parse().unwrap(), || Registry::load(&root)).unwrap();
        return;
    }
    if env::var_os("CHIRIBANA_CAPABILITY").is_some() {
        fake(&args);
        return;
    }
    let root = env::temp_dir().join(format!(
        "chiribana-centers-{}-{}",
        std::process::id(),
        chiribana_core::state::now_ms()
    ));
    fs::create_dir(&root).unwrap();
    env::set_var("CHIRIBANA_MODULES_DIR", &root);
    env::set_var("CHIRIBANA_STATE_DIR", root.join("state"));
    env::remove_var("CHIRIBANA_EVENTS_FILE");
    run(&root);
    fs::remove_dir_all(&root).unwrap();
}
