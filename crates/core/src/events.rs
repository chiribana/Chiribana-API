use crate::contract::ApiError;
use crate::provider::controlled;
use crate::registry::Registry;
use crate::{pagination, state};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn sidecar(kind: &str) -> PathBuf {
    let mut name = event_path().into_os_string();
    name.push(".");
    name.push(kind);
    name.into()
}

// Lock a stable sidecar because atomic replacement changes the data file inode.
// Never hold the write lock across a provider call.
fn lock(kind: &str) -> Result<fs::File, ApiError> {
    state::lock(&sidecar(kind), (kind != "lock").then_some("event_dispatch_busy"))
}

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
    #[serde(default, rename = "deadLetter")]
    pub dead_letter: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct EventStore {
    next_seq: u64,
    events: Vec<EventRecord>,
}

fn event_path() -> PathBuf {
    if let Ok(path) = std::env::var("CHIRIBANA_EVENTS_FILE") {
        return PathBuf::from(path);
    }
    state::dir().join("events.json")
}

fn load_store() -> Result<EventStore, ApiError> {
    let store: EventStore = state::load(&event_path()).map_err(|e| {
        ApiError::new(
            if e.code == "state_invalid" { "event_store_invalid" } else { "event_store_error" },
            e.message,
        )
    })?;
    state::validate_sequence(store.events.iter().map(|e| e.seq), store.next_seq)
        .map_err(|e| ApiError::new("event_store_invalid", e.message))?;
    Ok(store)
}

fn save_store(store: &EventStore) -> Result<(), ApiError> {
    state::save(&event_path(), store).map_err(|e| ApiError::new("event_store_error", e.message))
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
    let _guard = lock("lock")?;
    let mut store = load_store()?;
    let result = append(&mut store, registry, source, event, payload, idempotency_key)?;
    save_store(&store)?;
    Ok(result)
}

fn append(
    store: &mut EventStore,
    registry: &Registry,
    source: &str,
    event: &str,
    payload: Value,
    idempotency_key: Option<&str>,
) -> Result<Value, ApiError> {
    let idempotency_key = idempotency_key.filter(|key| !key.is_empty());
    if idempotency_key.is_some_and(|key| key.len() > 128) {
        return Err(ApiError::new("invalid_provider_events", "idempotencyKey exceeds 128 bytes"));
    }
    let module = registry
        .module(source)
        .filter(|m| m.valid)
        .ok_or_else(|| ApiError::new("module_not_found", format!("module not found: {source}")))?;
    if !module.manifest.events.emits.iter().any(|value| value == event) {
        return Err(ApiError::new(
            "event_not_declared",
            format!("{source} does not declare event {event}"),
        ));
    }
    if let Some(key) = idempotency_key {
        if let Some(existing) = store.events.iter().find(|record| {
            record.source == source
                && record.event == event
                && record.idempotency_key.as_deref() == Some(key)
        }) {
            return Ok(json!(existing));
        }
    }
    state::check_history_depth(&payload)?;
    store.next_seq = store
        .next_seq
        .checked_add(1)
        .ok_or_else(|| ApiError::new("event_queue_full", "sequence exhausted"))?;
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
        dead_letter: false,
    };
    store.events.push(record.clone());
    while store.events.len() > 256 {
        let Some(idx) = store.events.iter().position(|event| event.confirmed) else {
            return Err(ApiError::new(
                "event_queue_full",
                "no confirmed events available for eviction",
            ));
        };
        store.events.remove(idx);
    }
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
    if list.is_empty() {
        return Ok(());
    }
    let _guard = lock("lock")?;
    let mut store = load_store()?;
    for item in list {
        let event = item.get("event").and_then(Value::as_str).ok_or_else(|| {
            ApiError::new("invalid_provider_events", "provider event is missing event name")
        })?;
        let payload = item.get("payload").cloned().unwrap_or_else(|| json!({}));
        let key = item
            .get("idempotencyKey")
            .map(|k| {
                k.as_str().ok_or_else(|| {
                    ApiError::new("invalid_provider_events", "idempotencyKey must be a string")
                })
            })
            .transpose()?;
        append(&mut store, registry, source, event, payload, key)?;
    }
    save_store(&store)
}

pub fn queue(since: u64) -> Result<Value, ApiError> {
    filtered(since, None, None)
}

fn phase(e: &EventRecord) -> &'static str {
    if e.dead_letter {
        "dead"
    } else if e.confirmed {
        "confirmed"
    } else if e.delivered {
        "delivered"
    } else {
        "pending"
    }
}

/// Summary intentionally excludes payloads and handler output.
pub fn summary() -> Result<Value, ApiError> {
    let mut counts = json!({"pending":0,"delivered":0,"confirmed":0,"dead":0});
    let mut dead = Vec::new();
    let mut delivered = Vec::new();
    for e in load_store()?.events.iter().rev() {
        let key = phase(e);
        counts[key] = json!(counts[key].as_u64().unwrap_or_default() + 1);
        if key == "delivered" {
            delivered.push(json!({"seq":e.seq,"event":e.event}));
        } else if e.dead_letter {
            dead.push(json!({"seq":e.seq,"event":e.event,"attempts":e.attempts}));
        }
    }
    Ok(json!({"counts":counts,"dead":dead,"delivered":delivered}))
}

fn validate_status(status: Option<&str>) -> Result<(), ApiError> {
    if !matches!(status, None | Some("pending" | "delivered" | "confirmed" | "dead")) {
        return Err(ApiError::new("invalid_arguments", "invalid event state"));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PageFilter {
    #[serde(default)]
    since: u64,
    #[serde(default, deserialize_with = "crate::manifest::present")]
    event: Option<String>,
    #[serde(default, deserialize_with = "crate::manifest::present")]
    status: Option<String>,
    #[serde(default = "pagination::default_limit")]
    limit: usize,
}

pub fn page(raw: &str) -> Result<Value, ApiError> {
    let filter: PageFilter = pagination::filter(raw)?;
    pagination::check_limit(filter.limit)?;
    validate_status(filter.status.as_deref())?;
    let event = filter.event.as_deref().filter(|name| *name != "*");
    if event.is_some_and(|s| s.is_empty() || s.len() > 256 || s.contains('\0')) {
        return Err(ApiError::new("invalid_arguments", "invalid event filter"));
    }
    let store = load_store()?;
    let p = pagination::scan(
        &store.events,
        store.next_seq,
        pagination::Window::After(filter.since),
        filter.limit,
        |r| r.seq,
        |r| {
            event.is_none_or(|v| v == r.event)
                && filter.status.as_deref().is_none_or(|v| v == phase(r))
        },
    )?;
    Ok(json!({"events":p.rows,"cursor":p.cursor,"more":p.more,"gap":p.gap}))
}

pub fn filtered(since: u64, event: Option<&str>, status: Option<&str>) -> Result<Value, ApiError> {
    validate_status(status)?;
    let events: Vec<_> = load_store()?
        .events
        .into_iter()
        .filter(|e| {
            e.seq > since
                && event.is_none_or(|v| v == e.event)
                && status.is_none_or(|v| v == phase(e))
        })
        .collect();
    Ok(json!({"events":events}))
}

pub fn subscriptions(registry: &Registry) -> Value {
    let mut subscriptions = Vec::new();
    for m in registry.modules().iter().filter(|m| m.valid) {
        let e = &m.manifest.events;
        for event in &e.listens {
            subscriptions.push(json!({"module":m.id,"event":event,"priority":e.priorities.get(event).copied().unwrap_or(0),
                "filter":e.filters.get(event)}));
        }
    }
    json!({"subscriptions":subscriptions})
}

pub fn dispatch(registry: &Registry) -> Result<Value, ApiError> {
    dispatch_event(registry, None)
}

pub fn dispatch_event(registry: &Registry, event: Option<&str>) -> Result<Value, ApiError> {
    dispatch_matching(registry, event, None, u64::MAX)
}

pub(crate) fn watermark() -> Result<u64, ApiError> {
    Ok(load_store()?.next_seq)
}

fn checkpoint(record: &EventRecord) -> Result<(), ApiError> {
    let _guard = lock("lock")?;
    let mut latest = load_store()?;
    let slot = latest
        .events
        .iter_mut()
        .find(|e| e.seq == record.seq)
        .ok_or_else(|| ApiError::new("event_not_found", "event was removed during dispatch"))?;
    *slot = record.clone();
    save_store(&latest)
}

pub(crate) fn dispatch_matching(
    registry: &Registry,
    event: Option<&str>,
    control: Option<&crate::tasks::Control>,
    until: u64,
) -> Result<Value, ApiError> {
    let _dispatch = lock("dispatch")?;
    let mut store = load_store()?;
    let mut results = Vec::new();
    for record in store.events.iter_mut().filter(|record| {
        record.seq <= until
            && !record.delivered
            && !record.dead_letter
            && event.is_none_or(|v| v == record.event)
    }) {
        if let Some(c) = control {
            c.check()?;
        }
        let mut deliveries = Vec::new();
        let mut success = true;
        let mut saw_listener = false;
        let mut listeners: Vec<_> = registry
            .modules()
            .iter()
            .filter(|module| {
                module.valid
                    && module.manifest.events.listens.contains(&record.event)
                    && module.manifest.events.filters.get(&record.event).is_none_or(|filter| {
                        filter.iter().all(|(key, value)| record.payload.get(key) == Some(value))
                    })
            })
            .collect();
        listeners.sort_by(|left, right| {
            let left_priority =
                left.manifest.events.priorities.get(&record.event).copied().unwrap_or(0);
            let right_priority =
                right.manifest.events.priorities.get(&record.event).copied().unwrap_or(0);
            right_priority.cmp(&left_priority).then_with(|| left.id.cmp(&right.id))
        });
        for module in listeners {
            if let Some(c) = control {
                c.check()?;
            }
            saw_listener = true;
            if let Some(done) =
                record.deliveries.iter().find(|d| d["module"] == module.id && d["ok"] == true)
            {
                deliveries.push(done.clone());
                continue;
            }
            let call = controlled(
                registry,
                &module.id,
                "events",
                "accept",
                &[record.event.clone(), record.payload.to_string()],
                control,
            );
            if call.is_err() {
                if let Some(c) = control {
                    c.check()?;
                }
            }
            match call {
                Ok(data) => {
                    let delivery =
                        json!({"module":module.id,"ok":true,"result":state::history_result(data)});
                    record.deliveries.retain(|d| d["module"] != module.id);
                    record.deliveries.push(delivery.clone());
                    // Preserve successful deliveries even if the next listener is interrupted.
                    checkpoint(record)?;
                    deliveries.push(delivery);
                }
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
        record.attempts = record.attempts.saturating_add(1);
        record.deliveries = deliveries.clone();
        if !saw_listener {
            record.delivered = true;
            record.confirmed = true;
        } else if success {
            record.delivered = true;
        } else if record.attempts >= 3 {
            record.dead_letter = true;
        }
        checkpoint(record)?;
        results.push(json!({
            "seq": record.seq,
            "event": record.event,
            "delivered": record.delivered,
            "confirmed": record.confirmed,
            "attempts": record.attempts,
            "deadLetter":record.dead_letter,
            "deliveries": deliveries,
        }));
    }
    Ok(json!({"results": results}))
}
pub fn acknowledge(seq: u64) -> Result<Value, ApiError> {
    let _dispatch = lock("dispatch")?;
    let _guard = lock("lock")?;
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
    requeue(seq, false)
}

pub fn retry_dead(seq: u64) -> Result<Value, ApiError> {
    requeue(seq, true)
}

fn requeue(seq: u64, dead_only: bool) -> Result<Value, ApiError> {
    let _dispatch = lock("dispatch")?;
    let _guard = lock("lock")?;
    let mut store = load_store()?;
    let record = store
        .events
        .iter_mut()
        .find(|record| record.seq == seq)
        .ok_or_else(|| ApiError::new("event_not_found", format!("event not found: {seq}")))?;
    if dead_only && !record.dead_letter {
        return Err(ApiError::new("event_not_dead", "event is no longer a dead letter"));
    }
    if record.confirmed {
        return Err(ApiError::new("event_confirmed", "confirmed event cannot be retried"));
    }
    // Explicit retry of an already delivered event means replay. For failed
    // events retain successful listeners so a poison message does not repeat work.
    if record.delivered {
        record.deliveries.clear();
    }
    record.dead_letter = false;
    record.delivered = false;
    record.confirmed = false;
    record.attempts = 0;
    let result = record.clone();
    save_store(&store)?;
    Ok(json!(result))
}
