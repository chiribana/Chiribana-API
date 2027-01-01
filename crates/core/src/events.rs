use crate::contract::ApiError;
use crate::provider::call_module_capability;
use crate::registry::Registry;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventRecord {
    pub seq: u64,
    pub event: String,
    pub source: String,
    pub payload: Value,
    #[serde(default)]
    pub delivered: bool,
    #[serde(default)]
    pub deliveries: Vec<Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct EventStore {
    #[serde(default)]
    next_seq: u64,
    #[serde(default)]
    events: Vec<EventRecord>,
}

fn event_path() -> PathBuf {
    if let Ok(path) = std::env::var("CHIRIBANA_EVENTS_FILE") {
        return PathBuf::from(path);
    }
    PathBuf::from("/data/adb/chiribana/events.json")
}

fn load_store() -> Result<EventStore, ApiError> {
    let path = event_path();
    if !path.exists() {
        return Ok(EventStore::default());
    }
    let text = fs::read_to_string(&path)
        .map_err(|error| ApiError::new("event_store_error", error.to_string()))?;
    serde_json::from_str(&text)
        .map_err(|error| ApiError::new("event_store_invalid", error.to_string()))
}

fn save_store(store: &EventStore) -> Result<(), ApiError> {
    let path = event_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| ApiError::new("event_store_error", error.to_string()))?;
    }
    let text = serde_json::to_string_pretty(store)
        .map_err(|error| ApiError::new("event_store_error", error.to_string()))?;
    fs::write(&path, text).map_err(|error| ApiError::new("event_store_error", error.to_string()))
}

pub fn emit(
    registry: &Registry,
    source: &str,
    event: &str,
    payload: Value,
) -> Result<Value, ApiError> {
    let module = registry
        .module(source)
        .ok_or_else(|| ApiError::new("module_not_found", format!("module not found: {source}")))?;
    if !module.manifest.events.emits.iter().any(|value| value == event) {
        return Err(ApiError::new(
            "event_not_declared",
            format!("{source} does not declare event {event}"),
        ));
    }
    let mut store = load_store()?;
    store.next_seq = store.next_seq.saturating_add(1);
    let record = EventRecord {
        seq: store.next_seq,
        event: event.to_string(),
        source: source.to_string(),
        payload,
        delivered: false,
        deliveries: Vec::new(),
    };
    store.events.push(record.clone());
    if store.events.len() > 256 {
        let remove = store.events.len() - 256;
        store.events.drain(0..remove);
    }
    save_store(&store)?;
    Ok(json!(record))
}

pub fn append_provider_events(
    registry: &Registry,
    source: &str,
    events: &Value,
) -> Result<(), ApiError> {
    let list = events.as_array().ok_or_else(|| {
        ApiError::new("invalid_provider_events", "provider events must be an array")
    })?;
    if list.len() > 64 {
        return Err(ApiError::new(
            "invalid_provider_events",
            "provider returned more than 64 events",
        ));
    }
    for item in list {
        let event = item
            .get("event")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                ApiError::new("invalid_provider_events", "provider event is missing event name")
            })?;
        let payload = item
            .get("payload")
            .cloned()
            .unwrap_or_else(|| json!({}));
        emit(registry, source, event, payload)?;
    }
    Ok(())
}

pub fn queue(since: u64) -> Result<Value, ApiError> {
    let store = load_store()?;
    let events: Vec<EventRecord> = store
        .events
        .into_iter()
        .filter(|record| record.seq > since)
        .collect();
    Ok(json!({"events": events}))
}

pub fn dispatch(registry: &Registry) -> Result<Value, ApiError> {
    let mut store = load_store()?;
    let mut results = Vec::new();
    for record in store.events.iter_mut().filter(|record| !record.delivered) {
        let mut deliveries = Vec::new();
        let mut success = true;
        let mut saw_listener = false;
        for module in registry.modules() {
            if !module.manifest.events.listens.iter().any(|value| value == &record.event) {
                continue;
            }
            saw_listener = true;
            let call = call_module_capability(
                registry,
                &module.id,
                "events",
                "accept",
                &[record.event.clone(), record.payload.to_string()],
            );
            match call {
                Ok(data) => deliveries.push(json!({
                    "module": module.id,
                    "ok": true,
                    "result": data,
                })),
                Err(error) => {
                    success = false;
                    deliveries.push(json!({
                        "module": module.id,
                        "ok": false,
                        "error": {"code": error.code, "message": error.message},
                    }));
                }
            }
        }
        record.deliveries = deliveries.clone();
        if !saw_listener || success {
            record.delivered = true;
        }
        results.push(json!({
            "seq": record.seq,
            "event": record.event,
            "delivered": record.delivered,
            "deliveries": deliveries,
        }));
    }
    save_store(&store)?;
    Ok(json!({"results": results}))
}