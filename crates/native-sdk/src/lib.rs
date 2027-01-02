//! Shared protocol helpers for native Chiribana API providers.
use serde_json::{json, Value};
use std::process::{Command, ExitCode};

pub mod requests;
pub mod typed;

#[derive(Debug, Clone)]
pub struct ProviderError {
    pub code: String,
    pub message: String,
}

impl ProviderError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into() }
    }
}

#[derive(Debug, Clone)]
pub struct ProviderResult {
    pub data: Value,
    pub events: Option<Value>,
}

impl ProviderResult {
    pub fn data(data: Value) -> Self {
        Self { data, events: None }
    }

    pub fn with_events(data: Value, events: Value) -> Self {
        Self { data, events: Some(events) }
    }
}

pub fn success(data: Value) -> Value {
    json!({"apiVersion": 1, "ok": true, "data": data})
}

pub fn success_with_events(data: Value, events: Value) -> Value {
    let mut value = success(data);
    value["events"] = events;
    value
}

pub fn error(code: impl Into<String>, message: impl Into<String>) -> Value {
    json!({
        "apiVersion": 1,
        "ok": false,
        "error": {"code": code.into(), "message": message.into()}
    })
}

pub fn event(event: &str, payload: Value, idempotency_key: Option<&str>) -> Value {
    let mut value = json!({"event": event, "payload": payload});
    if let Some(key) = idempotency_key {
        value["idempotencyKey"] = json!(key);
    }
    value
}

pub fn run<F>(args: &[String], handler: F) -> ExitCode
where
    F: FnOnce(&str, &str, &[String]) -> Result<ProviderResult, ProviderError>,
{
    if args.len() < 2 {
        println!("{}", error("invalid_arguments", "capability and method are required"));
        return ExitCode::SUCCESS;
    }
    let capability = &args[0];
    let method = &args[1];
    let params = &args[2..];
    let output = match handler(capability, method, params) {
        Ok(result) => {
            let mut value = success(result.data);
            if let Some(events) = result.events {
                value["events"] = events;
            }
            value
        }
        Err(err) => error(err.code, err.message),
    };
    println!("{output}");
    ExitCode::SUCCESS
}

pub fn module_id() -> Option<String> {
    std::env::var("CHIRIBANA_MODULE_ID").ok().filter(|value| !value.is_empty())
}

pub fn module_dir() -> Option<String> {
    std::env::var("CHIRIBANA_MODULE_DIR").ok().filter(|value| !value.is_empty())
}

pub fn capability() -> Option<String> {
    std::env::var("CHIRIBANA_CAPABILITY").ok().filter(|value| !value.is_empty())
}

pub fn method() -> Option<String> {
    std::env::var("CHIRIBANA_METHOD").ok().filter(|value| !value.is_empty())
}

pub fn api_binary() -> Option<String> {
    std::env::var("CHIRIBANA_API_BINARY").ok().filter(|value| !value.is_empty())
}

pub fn binder_service() -> Option<String> {
    std::env::var("CHIRIBANA_PROVIDER_SERVICE").ok().filter(|value| !value.is_empty())
}

const API_PATH: &str = "/data/adb/modules/chiribana_api/bin/chiribana-api";

fn api_command() -> Command {
    Command::new(api_binary().unwrap_or_else(|| API_PATH.into()))
}

/// Bound escaped output and keep complete Unicode scalars at the start of the tail.
pub fn text_log(value: &str) -> Value {
    let mut start = value.len().saturating_sub(32768);
    while !value.is_char_boundary(start) {
        start += 1;
    }
    json!({"value":&value[start..],"size":value.len(),"lines":value.split('\n').count(),"truncated":start!=0})
}

// BEGIN GENERATED COMMANDS
pub fn permissions_audit() -> Result<Value, ProviderError> {
    execute(api_command().arg("permissions.audit"))
}

pub fn permissions_check(
    caller: &str,
    capability: &str,
    method: &str,
) -> Result<Value, ProviderError> {
    execute(api_command().arg("permissions.check").arg(caller).arg(capability).arg(method))
}

pub fn versions_resolve(
    capability: &str,
    method: &str,
    range: &str,
) -> Result<Value, ProviderError> {
    execute(api_command().arg("versions.resolve").arg(capability).arg(method).arg(range))
}

pub fn dependencies_graph() -> Result<Value, ProviderError> {
    execute(api_command().arg("dependencies.graph"))
}

pub fn contracts_list() -> Result<Value, ProviderError> {
    execute(api_command().arg("contracts.list"))
}

pub fn contracts_diff(baseline: &Value) -> Result<Value, ProviderError> {
    execute(api_command().arg("contracts.diff").arg(baseline.to_string()))
}

pub fn contracts_check(
    module: &str,
    capability: &str,
    method: &str,
    sample: &Value,
) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("contracts.check")
            .arg(module)
            .arg(capability)
            .arg(method)
            .arg(sample.to_string()),
    )
}

pub fn governance_report() -> Result<Value, ProviderError> {
    execute(api_command().arg("governance.report"))
}

pub fn commands_list() -> Result<Value, ProviderError> {
    execute(api_command().arg("commands.list"))
}

pub fn storage_info(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("storage.info").arg(module))
}

pub fn storage_get(module: &str, key: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("storage.get").arg(module).arg(key))
}

pub fn storage_put(
    module: &str,
    key: &str,
    value: &Value,
    revision: Option<u64>,
) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("storage.put")
            .arg(module)
            .arg(key)
            .arg(value.to_string())
            .args(revision.map(|v| v.to_string())),
    )
}

pub fn storage_remove(
    module: &str,
    key: &str,
    revision: Option<u64>,
) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("storage.remove")
            .arg(module)
            .arg(key)
            .args(revision.map(|v| v.to_string())),
    )
}

pub fn log_append(
    module: &str,
    level: &str,
    message: &str,
    fields: &Value,
) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("logs.append")
            .arg(module)
            .arg(level)
            .arg(message)
            .arg(fields.to_string()),
    )
}

pub fn log_query(
    module: &str,
    minimum: &str,
    since: u64,
    limit: usize,
) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("logs.query")
            .arg(module)
            .arg(minimum)
            .arg(since.to_string())
            .arg(limit.to_string()),
    )
}

pub fn log_export(
    module: &str,
    minimum: &str,
    since: u64,
    limit: usize,
) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("logs.export")
            .arg(module)
            .arg(minimum)
            .arg(since.to_string())
            .arg(limit.to_string()),
    )
}

pub fn log_search(filter: &Value) -> Result<Value, ProviderError> {
    execute(api_command().arg("logs.search").arg(filter.to_string()))
}

pub fn log_tail(module: &str, limit: usize) -> Result<Value, ProviderError> {
    execute(api_command().arg("logs.tail").arg(module).arg(limit.to_string()))
}

pub fn backup_create(module: &str, keys: &[String]) -> Result<Value, ProviderError> {
    execute(api_command().arg("backup.create").arg(module).args(keys))
}

pub fn backup_verify(module: &str, archive: &Value) -> Result<Value, ProviderError> {
    execute(api_command().arg("backup.verify").arg(module).arg(archive.to_string()))
}

pub fn backup_preview(
    module: &str,
    archive: &Value,
    keys: &[String],
) -> Result<Value, ProviderError> {
    execute(api_command().arg("backup.preview").arg(module).arg(archive.to_string()).args(keys))
}

pub fn backup_apply(
    module: &str,
    archive: &Value,
    snapshot: &Value,
    keys: &[String],
) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("backup.apply")
            .arg(module)
            .arg(archive.to_string())
            .arg(snapshot.to_string())
            .args(keys),
    )
}

pub fn dashboard_snapshot() -> Result<Value, ProviderError> {
    execute(api_command().arg("dashboard.snapshot"))
}

pub fn dashboard_runtime() -> Result<Value, ProviderError> {
    execute(api_command().arg("dashboard.runtime"))
}

pub fn diagnostics() -> Result<Value, ProviderError> {
    execute(api_command().arg("diagnostics.summary"))
}

pub fn service_plan(module: Option<&str>) -> Result<Value, ProviderError> {
    execute(api_command().arg("services.plan").args(module))
}

pub fn metrics_summary() -> Result<Value, ProviderError> {
    execute(api_command().arg("metrics.summary"))
}

pub fn metrics_trend() -> Result<Value, ProviderError> {
    execute(api_command().arg("metrics.trend"))
}

pub fn metrics_enable() -> Result<Value, ProviderError> {
    execute(api_command().arg("metrics.enable"))
}

pub fn metrics_disable() -> Result<Value, ProviderError> {
    execute(api_command().arg("metrics.disable"))
}

pub fn clear_metrics() -> Result<Value, ProviderError> {
    execute(api_command().arg("metrics.clear"))
}

pub fn create_schedule(spec: &Value) -> Result<Value, ProviderError> {
    execute(api_command().arg("scheduler.create").arg(spec.to_string()))
}

pub fn schedules() -> Result<Value, ProviderError> {
    execute(api_command().arg("scheduler.list"))
}

pub fn pause_schedule(id: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("scheduler.pause").arg(id.to_string()))
}

pub fn resume_schedule(id: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("scheduler.resume").arg(id.to_string()))
}

pub fn remove_schedule(id: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("scheduler.remove").arg(id.to_string()))
}

pub fn tick_schedules() -> Result<Value, ProviderError> {
    execute(api_command().arg("scheduler.tick"))
}

pub fn run_schedules(seconds: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("scheduler.run").arg(seconds.to_string()))
}

pub fn config_snapshot(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("config.snapshot").arg(module))
}

pub fn commit_config(
    module: &str,
    snapshot: &Value,
    changes: &Value,
) -> Result<Value, ProviderError> {
    validate_snapshot(module, snapshot, changes)?;
    execute(
        api_command()
            .arg("config.commit")
            .arg(module)
            .arg(snapshot.to_string())
            .arg(changes.to_string()),
    )
}

pub fn validate_config(module: &str, changes: &Value) -> Result<Value, ProviderError> {
    execute(api_command().arg("config.validate").arg(module).arg(changes.to_string()))
}

pub fn config_transaction(
    module: &str,
    changes: &Value,
    revision: Option<u64>,
) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("config.transaction")
            .arg(module)
            .arg(changes.to_string())
            .args(revision.map(|v| v.to_string())),
    )
}

pub fn migrate_config(module: &str, version: u32, changes: &Value) -> Result<Value, ProviderError> {
    execute(
        api_command()
            .arg("config.migrate")
            .arg(module)
            .arg(version.to_string())
            .arg(changes.to_string()),
    )
}

pub fn config_history(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("config.history").arg(module))
}

pub fn rollback_config(module: &str, revision: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("config.rollback").arg(module).arg(revision.to_string()))
}

pub fn start_task(module: &str, capability: &str, method: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("tasks.start").arg(module).arg(capability).arg(method))
}

pub fn list_tasks() -> Result<Value, ProviderError> {
    execute(api_command().arg("tasks.list"))
}

pub fn task(id: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("tasks.get").arg(id.to_string()))
}

pub fn cancel_task(id: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("tasks.cancel").arg(id.to_string()))
}

pub fn event_queue(since: u64, event: &str, status: Option<&str>) -> Result<Value, ProviderError> {
    execute(api_command().arg("events.queue").arg(since.to_string()).arg(event).args(status))
}

pub fn event_summary() -> Result<Value, ProviderError> {
    execute(api_command().arg("events.summary"))
}

pub fn event_subscriptions() -> Result<Value, ProviderError> {
    execute(api_command().arg("events.subscriptions"))
}

pub fn dead_events(event: Option<&str>) -> Result<Value, ProviderError> {
    execute(api_command().arg("events.dead").args(event))
}

pub fn acknowledge_event(seq: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("events.ack").arg(seq.to_string()))
}

pub fn retry_event(seq: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("events.retry").arg(seq.to_string()))
}

pub fn retry_dead_event(seq: u64) -> Result<Value, ProviderError> {
    execute(api_command().arg("events.retryDead").arg(seq.to_string()))
}

pub fn list_modules() -> Result<Value, ProviderError> {
    execute(api_command().arg("modules.list"))
}

pub fn get_module(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("modules.get").arg(module))
}

pub fn list_groups() -> Result<Value, ProviderError> {
    execute(api_command().arg("groups.list"))
}

pub fn get_group(group: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("groups.get").arg(group))
}

pub fn list_services() -> Result<Value, ProviderError> {
    execute(api_command().arg("services.list"))
}

pub fn get_service_info(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("services.get").arg(module))
}

pub fn provider_health(capability: Option<&str>) -> Result<Value, ProviderError> {
    execute(api_command().arg("providers.health").args(capability))
}

pub fn event_page(filter: &Value) -> Result<Value, ProviderError> {
    execute(api_command().arg("events.page").arg(filter.to_string()))
}

pub fn task_page(filter: &Value) -> Result<Value, ProviderError> {
    execute(api_command().arg("tasks.page").arg(filter.to_string()))
}

pub fn get_menu(group: &str, page: Option<&str>) -> Result<Value, ProviderError> {
    execute(api_command().arg("menu.get").arg(group).args(page))
}

pub fn list_apps(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("apps.list").arg(module))
}

pub fn app_detail(module: &str, package_name: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("apps.detail").arg(module).arg(package_name))
}

pub fn module_status(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("status.get").arg(module))
}

pub fn read_logs(module: &str, extra: &[String]) -> Result<Value, ProviderError> {
    execute(api_command().arg("logs.read").arg(module).args(extra))
}

pub fn export_backup(module: &str, extra: &[String]) -> Result<Value, ProviderError> {
    execute(api_command().arg("backup.export").arg(module).args(extra))
}

pub fn check_update(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().arg("update.check").arg(module))
}

pub fn list_hooks() -> Result<Value, ProviderError> {
    execute(api_command().arg("hooks.list"))
}
// END GENERATED COMMANDS

pub fn set_metrics_enabled(enabled: bool) -> Result<Value, ProviderError> {
    if enabled {
        metrics_enable()
    } else {
        metrics_disable()
    }
}

pub fn service_health(module: &str) -> Result<Value, ProviderError> {
    execute(api_command().args(["services.health", module]))
}

fn validate_snapshot(module: &str, snapshot: &Value, changes: &Value) -> Result<(), ProviderError> {
    if snapshot["module"] != module || !changes.is_object() {
        return Err(ProviderError::new(
            "invalid_arguments",
            "expected matching snapshot and patch",
        ));
    }
    Ok(())
}

pub fn emit_event(
    module_id: &str,
    event: &str,
    payload: Value,
    idempotency_key: Option<&str>,
) -> bool {
    let mut command = api_command();
    command.arg("events.emit").arg(module_id).arg(event).arg(payload.to_string());
    if let Some(key) = idempotency_key {
        command.arg(key);
    }
    execute(&mut command).is_ok()
}

pub fn dispatch_events() -> Option<Value> {
    execute(api_command().arg("events.dispatch")).ok().map(success)
}

fn decode_error(error: &Value) -> Option<ProviderError> {
    let code = error["code"].as_str().filter(|s| !s.trim().is_empty())?;
    Some(ProviderError::new(code, error["message"].as_str()?))
}

fn parse_response(bytes: &[u8]) -> Result<Value, ProviderError> {
    let invalid = || ProviderError::new("invalid_api_response", "expected API v1 envelope");
    let mut value: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if value["apiVersion"] != 1 {
        return Err(invalid());
    }
    match value["ok"].as_bool() {
        Some(true) if value.get("error").is_none() => {
            value.get_mut("data").map(Value::take).ok_or_else(invalid)
        }
        Some(false) if value.get("data").is_none() => {
            Err(decode_error(&value["error"]).unwrap_or_else(invalid))
        }
        _ => Err(invalid()),
    }
}

fn execute(command: &mut Command) -> Result<Value, ProviderError> {
    let output =
        command.output().map_err(|e| ProviderError::new("api_unavailable", e.to_string()))?;
    if !output.status.success() {
        return Err(ProviderError::new(
            "api_call_failed",
            format!("API exited with {}", output.status),
        ));
    }
    parse_response(&output.stdout)
}

fn provider_data(mut response: Value, cap: &str, method: &str) -> Result<Value, ProviderError> {
    if response["capability"] != cap
        || response["method"] != method
        || !response["provider"].is_string()
    {
        return Err(ProviderError::new("invalid_api_response", "unexpected provider response"));
    }
    response
        .get_mut("data")
        .map(Value::take)
        .ok_or_else(|| ProviderError::new("invalid_api_response", "missing provider data"))
}

/// Supply the current module ID so the CLI can enforce declared dependencies.
pub fn call_api_data(
    caller: &str,
    cap: &str,
    method: &str,
    args: &[String],
) -> Result<Value, ProviderError> {
    if caller.trim().is_empty() {
        return Err(ProviderError::new("invalid_arguments", "caller is required"));
    }
    let response = execute(
        api_command()
            .env("CHIRIBANA_CALLER", caller)
            .args(["capability.call", cap, method])
            .args(args),
    )?;
    provider_data(response, cap, method)
}

/// A task provider may report monotonic progress while it owns the job.
pub fn report_progress(percent: u8) -> Result<(), ProviderError> {
    let id = std::env::var("CHIRIBANA_TASK_ID")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or_else(|| ProviderError::new("not_a_task", "task id unavailable"))?;
    let api = api_binary()
        .ok_or_else(|| ProviderError::new("api_unavailable", "API binary unavailable"))?;
    execute(Command::new(api).arg("tasks.progress").arg(id.to_string()).arg(percent.to_string()))
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_log_preserves_unicode_and_bounds_output() {
        let text = "三".repeat(15000);
        let log = text_log(&text);
        assert_eq!(log["truncated"], true);
        assert_eq!(log["size"], 45000);
        assert!(text.ends_with(log["value"].as_str().unwrap()));
        assert!(log["value"].as_str().unwrap().len() <= 32768);
    }
    #[test]
    fn rejects_cross_module_snapshot_before_invocation() {
        assert_eq!(
            commit_config("a", &json!({"module":"b"}), &json!({"k":1})).unwrap_err().code,
            "invalid_arguments"
        );
    }

    #[test]
    fn unwraps_only_the_protocol_layers() {
        let data = json!({"data":42});
        let payload = success(json!({"provider":"a","capability":"c","method":"m","data":data}));
        let body = parse_response(payload.to_string().as_bytes()).unwrap();
        assert_eq!(provider_data(body, "c", "m").unwrap(), data);
        assert!(provider_data(json!({}), "c", "m").is_err());
    }
    #[test]
    fn rejects_ambiguous_envelopes_and_preserves_unknown_codes() {
        for bad in [
            json!({"apiVersion":1,"ok":true}),
            json!({"apiVersion":1,"ok":"true","data":{}}),
            json!({"apiVersion":1,"ok":true,"data":{},"error":null}),
            json!({"apiVersion":1,"ok":false,"data":null,"error":{"code":"x","message":"m"}}),
            json!({"apiVersion":1,"ok":false,"error":{"code":" " ,"message":"m"}}),
            json!({"apiVersion":1,"ok":false,"error":{"code":"x","message":42}}),
            json!({"apiVersion":1,"ok":false,"error":{}}),
        ] {
            let err = parse_response(bad.to_string().as_bytes()).unwrap_err();
            assert_eq!(typed::error_code(&err.code), Some(typed::ErrorCode::InvalidApiResponse));
        }
        let failure = error("future_code", "message");
        let err = parse_response(failure.to_string().as_bytes()).unwrap_err();
        assert_eq!(err.code, "future_code");
        assert_eq!(typed::error_code(&err.code), None);
    }

    #[test]
    fn typed_models_do_not_coerce_fields_or_lose_explicit_null() {
        let row = json!({"module":"sample","revision":0,"key":"k","value":null,"extra":42});
        assert!(typed::StorageValue::try_from(row.clone()).unwrap().value.is_null());
        for v in [json!(-1), json!(false), json!("1"), json!(1.5), Value::Null] {
            let mut item = row.clone();
            item["revision"] = v;
            assert_eq!(
                typed::StorageValue::try_from(item).unwrap_err().code,
                "invalid_api_response"
            );
        }
        let mut missing = row;
        missing.as_object_mut().unwrap().remove("value");
        assert!(typed::StorageValue::try_from(missing).is_err());
        assert!(typed::TaskList::try_from(json!({"tasks":[null]})).is_err());
        let reply = typed::ConfigChange::try_from(json!({"revision":1,"changed":false})).unwrap();
        assert_eq!(reply.commit, None);
        assert!(typed::ConfigChange::try_from(json!({"revision":1,"changed":false,"commit":1}))
            .is_err());
    }

    #[test]
    fn component_models_preserve_dynamic_values_and_check_the_wrapper() {
        let mut row = json!({"capability":"status","method":"get","provider":"demo","data":null});
        for data in [Value::Null, json!(false), json!(7), json!("text"), json!([1]), json!({"x":1})]
        {
            row["data"] = data.clone();
            let reply = typed::ProviderReply::try_from(row.clone()).unwrap();
            assert_eq!(reply.provider, "demo");
            assert_eq!(reply.data, data);
        }
        for key in ["capability", "method", "provider", "data"] {
            let mut missing = row.clone();
            missing.as_object_mut().unwrap().remove(key);
            assert_eq!(
                typed::ProviderReply::try_from(missing).unwrap_err().code,
                "invalid_api_response"
            );
        }
        let menu = json!({"group":"sample","page":"","sections":[{"kind":"page-header"}]});
        assert_eq!(typed::MenuPage::try_from(menu).unwrap().sections[0]["kind"], "page-header");
        let hooks = json!({"hooks":[{"module":"demo","point":"example","capability":"sample",
            "method":"get","priority":-2}]});
        assert_eq!(typed::HookList::try_from(hooks).unwrap().hooks[0].priority, -2);
        assert!(typed::HookList::try_from(json!({"hooks":[{}]})).is_err());
    }

    #[test]
    fn typed_dashboard_preserves_partial_failure() {
        let failure = json!({"error":{"code":"state_invalid","message":"invalid"}});
        let mut runtime = json!({"diagnostics.summary":failure, "services.list":failure,
             "tasks.list":{"data":{"tasks":[]}},"events.summary":failure,
             "metrics.summary":failure,"scheduler.list":failure});
        let report = typed::DashboardRuntime::try_from(runtime.clone()).unwrap();
        assert!(matches!(report.tasks_list,typed::Section::Data(list) if list.tasks.is_empty()));
        assert!(
            matches!(report.events_summary,typed::Section::Error(err) if err.code=="state_invalid")
        );
        runtime["tasks.list"]["error"] = failure["error"].clone();
        assert!(typed::DashboardRuntime::try_from(runtime).is_err());
    }

    #[test]
    fn exit_success_does_not_hide_protocol_errors() {
        assert_eq!(
            parse_response(error("denied", "stop").to_string().as_bytes()).unwrap_err().code,
            "denied"
        );
        assert!(parse_response(br#"{"apiVersion":2,"ok":true,"data":null}"#).is_err());
    }
}
