//! Android smoke runner for an isolated registry with a status-only provider.
use chiribana_native as sdk;
use std::time::Duration;

fn main() {
    let id = std::env::args().nth(1).expect("module ID");
    use sdk::requests::{ContractSample, LogFilter, LogQuery};
    use sdk::typed;
    let commands = typed::commands_list().unwrap();
    assert_eq!(commands.count as usize, commands.commands.len());
    assert!(typed::governance_report().unwrap().dependencies.valid);
    assert_eq!(typed::dashboard_snapshot().unwrap().system_info.api_version, 1);
    let runtime = typed::dashboard_runtime().unwrap();
    assert!(matches!(runtime.tasks_list, typed::Section::Data(_)));
    assert!(matches!(runtime.diagnostics_summary, typed::Section::Data(_)));
    assert_eq!(typed::event_summary().unwrap().counts.dead, 0);
    assert_eq!(typed::config_history(&id).unwrap().revision, 0);
    assert!(typed::event_queue(0, "*", None).unwrap().events.is_empty());
    assert!(typed::event_subscriptions().unwrap().subscriptions.is_empty());
    assert_eq!(
        typed::error_code(&typed::task(0).unwrap_err().code),
        Some(typed::ErrorCode::TaskNotFound)
    );
    let catalog = sdk::commands_list().unwrap();
    assert!(catalog["commands"].as_array().unwrap().iter().any(|c| c["rust"] == "log_export"));
    assert_eq!(sdk::run_schedules(0).unwrap_err().code, "invalid_arguments");
    let empty = serde_json::json!({});
    assert_eq!(sdk::commit_config(&id, &empty, &empty).unwrap_err().code, "invalid_arguments");
    assert_eq!(
        sdk::commit_config(&id, &serde_json::json!({"module":id}), &serde_json::Value::Null)
            .unwrap_err()
            .code,
        "invalid_arguments"
    );
    assert!(sdk::list_tasks().unwrap()["tasks"].is_array());
    assert!(sdk::config_history(&id).unwrap()["history"].is_array());
    assert!(sdk::event_subscriptions().unwrap()["subscriptions"].is_array());
    assert_eq!(sdk::event_queue(0, "*", Some("dead")).unwrap(), sdk::dead_events(None).unwrap());
    assert_eq!(sdk::retry_dead_event(0).unwrap_err().code, "event_not_found");
    let baseline = sdk::governance_report().unwrap();
    assert_eq!(baseline["contracts"]["covered"], 1);
    assert_eq!(sdk::contracts_diff(&baseline).unwrap()["changes"], serde_json::json!([]));
    assert_eq!(sdk::dependencies_graph().unwrap()["valid"], true);
    assert_eq!(sdk::permissions_check(&id, "status", "get").unwrap()["allowed"], false);
    assert_eq!(
        sdk::contracts_check(&id, "status", "get", &serde_json::json!({"args":[],"data":{}}))
            .unwrap()["valid"],
        true
    );
    assert_eq!(sdk::dashboard_snapshot().unwrap()["system.info"]["apiVersion"], 1);
    assert_eq!(sdk::metrics_summary().unwrap()["enabled"], false);
    let sample = ContractSample { args: Some(vec![]), data: Some(serde_json::json!({})) };
    assert!(sample.check(&id, "status", "get").unwrap().valid);
    let plan = typed::ScheduleSpec {
        module: id.clone(),
        capability: "status".into(),
        method: "get".into(),
        delay_sec: 60,
        every_sec: None,
        after_task: None,
        retries: 0,
    }
    .create()
    .unwrap()
    .id;
    assert_eq!(typed::pause_schedule(plan).unwrap().schedule, plan);
    assert_eq!(sdk::tick_schedules().unwrap()["started"], serde_json::json!([]));
    sdk::remove_schedule(plan).unwrap();
    assert_eq!(sdk::service_plan(Some(&id)).unwrap()["valid"], true);
    assert_eq!(sdk::service_health(&id).unwrap()["reachable"], true);
    assert_eq!(sdk::diagnostics().unwrap()["modules"], 1);
    assert_eq!(sdk::config_snapshot(&id).unwrap_err().code, "invalid_config");
    let rev = sdk::storage_info(&id).unwrap()["revision"].as_u64().unwrap();
    let value = serde_json::json!({"demo":true});
    assert!(typed::storage_put(&id, "rust.sample", &value, Some(rev)).unwrap().changed);
    assert_eq!(sdk::storage_get(&id, "rust.sample").unwrap()["value"], value);
    assert_eq!(typed::storage_remove(&id, "rust.sample", Some(rev + 1)).unwrap().revision, rev + 2);
    assert!(typed::log_append(&id, "info", "SDK smoke", &value).unwrap().seq > 0);
    assert!(!sdk::log_query(&id, "debug", 0, 10).unwrap()["entries"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(sdk::log_export(&id, "debug", 0, 100).unwrap()["jsonl"]
        .as_str()
        .unwrap()
        .contains("SDK smoke"));
    let filter = serde_json::json!({"modules":[id],"contains":"SDK smoke"});
    assert_eq!(sdk::log_search(&filter).unwrap()["entries"][0]["module"], id);
    let query = LogQuery { limit: 1, ..LogQuery::new(&id) };
    let first = query.query().unwrap();
    let second = first.next_request().unwrap().query().unwrap();
    assert!(second.data[0].seq > first.data[0].seq);
    let export = query.export().unwrap();
    assert_eq!(export.checkpoint.since, first.checkpoint.since);
    assert!(!export.next_request().unwrap().export().unwrap().data.is_empty());
    let filter =
        LogFilter { limit: 1, contains: "SDK smoke".into(), ..LogFilter::new(vec![id.clone()]) };
    let mut page = filter.search().unwrap();
    let mut seen = 0;
    loop {
        seen += page.data.len();
        assert!(seen <= 256);
        let Some(next) = page.next_request() else { break };
        page = next.search().unwrap();
    }
    assert!(seen > 0);
    assert!(page.checkpoint.search().unwrap().data.is_empty());
    println!("Rust request checks passed");
    let task = typed::start_task(&id, "status", "get").unwrap().id;
    for _ in 0..40 {
        if sdk::task(task).unwrap()["state"] == "succeeded" {
            assert_eq!(typed::task(task).unwrap().progress, 100);
            assert!(!typed::list_tasks().unwrap().tasks.is_empty());
            println!("Rust SDK passed");
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("task did not complete");
}
