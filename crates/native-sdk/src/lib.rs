//! Shared protocol helpers for native Chiribana API providers.
use serde_json::{json, Value};
use std::process::{Command, ExitCode};

#[derive(Debug, Clone)]
pub struct ProviderError {
    pub code: String,
    pub message: String,
}

impl ProviderError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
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
        Self {
            data,
            events: Some(events),
        }
    }
}

pub fn success(data: Value) -> Value {
    json!({"apiVersion": 1, "ok": true, "data": data})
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
        println!(
            "{}",
            error("invalid_arguments", "capability and method are required")
        );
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
    std::env::var("CHIRIBANA_MODULE_ID")
        .ok()
        .filter(|value| !value.is_empty())
}

pub fn module_dir() -> Option<String> {
    std::env::var("CHIRIBANA_MODULE_DIR")
        .ok()
        .filter(|value| !value.is_empty())
}

pub fn capability() -> Option<String> {
    std::env::var("CHIRIBANA_CAPABILITY")
        .ok()
        .filter(|value| !value.is_empty())
}

pub fn method() -> Option<String> {
    std::env::var("CHIRIBANA_METHOD")
        .ok()
        .filter(|value| !value.is_empty())
}

pub fn api_binary() -> Option<String> {
    std::env::var("CHIRIBANA_API_BINARY")
        .ok()
        .filter(|value| !value.is_empty())
}

pub fn binder_service() -> Option<String> {
    std::env::var("CHIRIBANA_PROVIDER_SERVICE")
        .ok()
        .filter(|value| !value.is_empty())
}

pub fn emit_event(
    module_id: &str,
    event: &str,
    payload: Value,
    idempotency_key: Option<&str>,
) -> bool {
    let api = api_binary()
        .unwrap_or_else(|| "/data/adb/modules/chiribana_api/bin/chiribana-api".to_string());
    let mut command = Command::new(api);
    command
        .arg("events.emit")
        .arg(module_id)
        .arg(event)
        .arg(payload.to_string());
    if let Some(key) = idempotency_key {
        command.arg(key);
    }
    command
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

pub fn dispatch_events() -> Option<Value> {
    let api = api_binary()
        .unwrap_or_else(|| "/data/adb/modules/chiribana_api/bin/chiribana-api".to_string());
    let output = Command::new(api).arg("events.dispatch").output().ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}
