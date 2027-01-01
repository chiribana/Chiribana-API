//! Isolated state files only. No workers or providers are started.
use chiribana_core::{contract::ApiError, events, registry::Registry, tasks};
use chiribana_logs as logs;
use serde_json::{json, Value};
use std::{env, fs, path::Path};

fn rejected(path: &Path, original: &Value, result: Result<Value, ApiError>, code: &str) {
    assert_eq!(result.unwrap_err().code, code);
    assert_eq!(fs::read(path).unwrap(), original.to_string().as_bytes());
}

fn corrupt_history(root: &Path, registry: &Registry) {
    let events_path = root.join("events.json");
    let tasks_path = root.join("tasks.json");
    let logs_path = root.join("logs-sample.json");
    for ids in [[0, 1], [1, 1], [2, 1], [1, 4]] {
        let rows = ids.map(|seq| {
            json!({"seq":seq,"event":"sample:ping","source":"sample",
            "payload":{},"delivered":true})
        });
        let queue = json!({"next_seq":3,"events":rows});
        fs::write(&events_path, queue.to_string()).unwrap();
        for result in [
            events::page("{}"),
            events::queue(0),
            events::summary(),
            events::acknowledge(1),
            events::emit(registry, "sample", "sample:ping", json!({})),
        ] {
            rejected(&events_path, &queue, result, "event_store_invalid");
        }

        let rows = ids.map(|id| {
            json!({"id":id,"job":{"kind":"dispatch"},"state":"running",
            "progress":1,"createdMs":0,"updatedMs":0})
        });
        let tasks = json!({"next":3,"tasks":rows});
        fs::write(&tasks_path, tasks.to_string()).unwrap();
        for result in [
            tasks::page("{}"),
            tasks::summary(),
            tasks::inspect(None),
            tasks::progress(1, 5),
            tasks::cancel(1),
        ] {
            rejected(&tasks_path, &tasks, result, "state_invalid");
        }
        assert!(!root.join("worker-1.lock").exists());

        let rows =
            ids.map(|seq| json!({"seq":seq,"timeMs":1,"level":"info","message":"x","fields":{}}));
        let logs = json!({"next":3,"entries":rows});
        fs::write(&logs_path, logs.to_string()).unwrap();
        for result in [
            logs::query(registry, "sample", "debug", 0, 1, false),
            logs::query(registry, "sample", "debug", 0, 1, true),
            logs::search(registry, r#"{"modules":["sample"]}"#),
            logs::append(registry, "sample", "info", "new", json!({})),
        ] {
            rejected(&logs_path, &logs, result, "state_invalid");
        }
    }
    for partial in [json!({}), json!({"next_seq":5}), json!({"events":[]})] {
        fs::write(&events_path, partial.to_string()).unwrap();
        rejected(
            &events_path,
            &partial,
            events::emit(registry, "sample", "sample:ping", json!({})),
            "event_store_invalid",
        );
    }
    let bad_level =
        json!({"next":1,"entries":[{"seq":1,"timeMs":1,"level":"bad","message":"x","fields":{}}]});
    fs::write(&logs_path, bad_level.to_string()).unwrap();
    rejected(
        &logs_path,
        &bad_level,
        logs::query(registry, "sample", "debug", 1, 1, false),
        "state_invalid",
    );
    rejected(
        &logs_path,
        &bad_level,
        logs::append(registry, "sample", "debug", "new", json!({})),
        "state_invalid",
    );
    fs::remove_file(events_path).unwrap();
    fs::remove_file(logs_path).unwrap();
}

fn concurrent_writers(registry: &Registry) {
    let start = std::sync::Barrier::new(8);
    std::thread::scope(|scope| {
        let writers: Vec<_> = (0..8)
            .map(|i| {
                let start = &start;
                scope.spawn(move || {
                    start.wait();
                    let event = events::emit_with_key(
                        registry,
                        "sample",
                        "sample:ping",
                        json!(i),
                        Some("same"),
                    )
                    .unwrap();
                    assert_eq!(event["seq"], 1);
                    logs::append(registry, "sample", "info", "test", json!({"writer":i})).unwrap();
                    event
                })
            })
            .collect();
        let results: Vec<_> = writers.into_iter().map(|w| w.join().unwrap()).collect();
        assert!(results.iter().all(|v| v == &results[0]));
    });
    let logs = logs::query(registry, "sample", "debug", 0, 10, false).unwrap();
    let rows = logs["entries"].as_array().unwrap();
    assert_eq!(rows.len(), 8);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["seq"], i + 1);
    }
    assert_eq!(events::queue(0).unwrap()["events"].as_array().unwrap().len(), 1);
}

fn deep_payload(root: &Path, registry: &Registry) {
    let nested =
        |n| serde_json::from_str::<Value>(&format!("{}0{}", "[".repeat(n), "]".repeat(n))).unwrap();
    events::emit(registry, "sample", "sample:ping", nested(120)).unwrap();
    let path = root.join("events.json");
    let before = fs::read(&path).unwrap();
    let deep = nested(126);
    let response = events::emit(registry, "sample", "sample:ping", deep);
    assert_eq!(response.unwrap_err().code, "value_too_deep");
    assert_eq!(fs::read(&path).unwrap(), before);
    let batch = json!([{"event":"sample:ping"},{"event":"sample:ping","payload":nested(121)}]);
    assert_eq!(
        events::append_provider_events(registry, "sample", &batch).unwrap_err().code,
        "value_too_deep"
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(events::page("{}").unwrap()["cursor"], 2);
}

#[test]
fn history_integrity() {
    let root = env::temp_dir().join(format!(
        "chiribana-history-{}-{}",
        std::process::id(),
        chiribana_core::state::now_ms()
    ));
    fs::create_dir(&root).unwrap();
    env::set_var("CHIRIBANA_STATE_DIR", &root);
    env::set_var("CHIRIBANA_EVENTS_FILE", root.join("events.json"));
    let dir = root.join("modules/sample");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("chiribana.json"),
        r#"{"api":1,"id":"sample","events":{"emits":["sample:ping"]}}"#,
    )
    .unwrap();
    let registry = Registry::load(&root.join("modules")).unwrap();
    corrupt_history(&root, &registry);
    concurrent_writers(&registry);
    deep_payload(&root, &registry);
    fs::remove_dir_all(&root).unwrap();
}
