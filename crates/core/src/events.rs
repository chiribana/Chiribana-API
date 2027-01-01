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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub confirmed: bool,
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
    emit_with_key(registry, source, event, payload, None)
}

pub fn emit_with_key(
    registry: &Registry,
    source: &str,
    event: &str,
    payload: Value,
    idempotency_key: Option<&str>,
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
    if let Some(key) = idempotency_key {
        if let Some(existing) = store.events.iter().find(|record| {
            record.source == source
                && record.event == event
                && record.idempotency_key.as_deref() == Some(key)
        }) {
            return Ok(json!(existing));
        }
    }
    store.next_seq = store.next_seq.saturating_add(1);
    let record = EventRecord {
        seq: store.next_seq,
        event: event.to_string(),
        source: source.to_string(),
        payload,
        delivered: false,
        deliveries: Vec::new(),
        idempotency_key: idempotency_key.map(str::to_string),
        attempts: 0,
        confirmed: false,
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
        let key = item
            .get("idempotencyKey")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty());
        if let Some(value) = key {
            if value.len() > 128 {
                return Err(ApiError::new(
                    "invalid_provider_events",
                    "idempotencyKey must be at most 128 characters",
                ));
            }
        }
        emit_with_key(registry, source, event, payload, key)?;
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
        record.attempts = record.attempts.saturating_add(1);
        let mut deliveries = Vec::new();
        let mut success = true;
        let mut saw_listener = false;
        let mut listeners: Vec<_> = registry
            .modules()
            .iter()
            .filter(|module| module.manifest.events.listens.iter().any(|value| value == &record.event))
            .collect();
        listeners.sort_by(|left, right| {
            let left_priority = left.manifest.events.priorities.get(&record.event).copied().unwrap_or(0);
            let right_priority = right.manifest.events.priorities.get(&record.event).copied().unwrap_or(0);
            right_priority.cmp(&left_priority).then_with(|| left.id.cmp(&right.id))
        });
        for module in listeners {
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
        if !saw_listener {
            record.delivered = true;
            record.confirmed = true;
        } else if success {
            record.delivered = true;
        }
        results.push(json!({
            "seq": record.seq,
            "event": record.event,
            "delivered": record.delivered,
            "confirmed": record.confirmed,
            "attempts": record.attempts,
            "deliveries": deliveries,
        }));
    }
    save_store(&store)?;
    Ok(json!({"results": results}))
}
pub fn acknowledge(seq: u64) -> Result<Value, ApiError> {
    let mut store = load_store()?;
    let record = store
        .events
        .iter_mut()
        .find(|record| record.seq == seq)
        .ok_or_else(|| ApiError::new("event_not_found", format!("event not found: {seq}")))?;
    if !record.delivered {
        return Err(ApiError::new("event_not_delivered", "event has not been delivered"));
    }
    record.confirmed = true;
    let result = record.clone();
    save_store(&store)?;
    Ok(json!(result))
}

pub fn retry(seq: u64) -> Result<Value, ApiError> {
    let mut store = load_store()?;
    let record = store
        .events
        .iter_mut()
        .find(|record| record.seq == seq)
        .ok_or_else(|| ApiError::new("event_not_found", format!("event not found: {seq}")))?;
    if record.confirmed {
        return Err(ApiError::new("event_confirmed", "confirmed event cannot be retried"));
    }
    record.delivered = false;
    record.confirmed = false;
    record.attempts = 0;
    let result = record.clone();
    save_store(&store)?;
    Ok(json!(result))
}
