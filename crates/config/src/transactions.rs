//! Recoverable single-module edits. Only transactionKeys are ever journalled.
use super::{module, settings_schema, values, write_value, Setting, SettingsSchema};
use chiribana_core::{contract::ApiError, registry::Registry, state};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

fn error(message: &str) -> ApiError {
    ApiError::new("invalid_config", message)
}

fn accepts(field: &Setting, v: &Value) -> bool {
    let allowed = |x: &Value| {
        field.options.is_empty() || field.options.iter().any(|o| o.get("value").unwrap_or(o) == x)
    };
    let list = |test: fn(&Value) -> bool| v.as_array().is_some_and(|a| a.iter().all(test));
    match field.kind.as_str() {
        "switch" | "boolean" => v.is_boolean(),
        "number" | "integer" => v.as_f64().is_some_and(|n| {
            (field.kind != "integer" || v.is_i64() || v.is_u64())
                && field.min.as_ref().is_none_or(|m| m.as_f64().is_some_and(|min| n >= min))
                && field.max.as_ref().is_none_or(|m| m.as_f64().is_some_and(|max| n <= max))
        }),
        "select" | "segmented" => allowed(v),
        "multi-select" => v.as_array().is_some_and(|a| a.iter().all(allowed)),
        "string-list" | "package-list" | "path-list" => list(Value::is_string),
        "object-list" => list(Value::is_object),
        "text" | "string" => v.is_string(),
        _ => false,
    }
}

pub(super) fn check(schema: &SettingsSchema, patch: &Value) -> Result<(), ApiError> {
    let obj = patch.as_object().ok_or_else(|| error("expected JSON object"))?;
    if !schema.writable || obj.is_empty() || obj.len() > 32 || patch.to_string().len() > 32768 {
        return Err(error("expected 1..32 writable settings, up to 32 KiB"));
    }
    for (key, value) in obj {
        let mut fields = schema.fields.iter().filter(|f| f.id == *key);
        let f = fields.next().ok_or_else(|| error(&format!("unknown key: {key}")))?;
        if fields.next().is_some() || f.disabled || f.readonly || !accepts(f, value) {
            return Err(error(&format!("invalid or read-only setting: {key}")));
        }
    }
    Ok(())
}

pub fn validate(r: &Registry, id: &str, patch: &Value) -> Result<Value, ApiError> {
    let schema = settings_schema(r, id)?;
    check(&schema, patch)?;
    Ok(json!({"valid":true,"schemaVersion":schema.schema_version}))
}

/// Migrations are pure previews. Never interpret expressions or overwrite a target key.
pub fn migrate(
    r: &Registry,
    id: &str,
    mut version: u32,
    mut patch: Value,
) -> Result<Value, ApiError> {
    let schema = settings_schema(r, id)?;
    if version == 0 || version > schema.schema_version || schema.schema_version - version > 64 {
        return Err(error("unsupported schema version"));
    }
    let obj = patch.as_object_mut().ok_or_else(|| error("expected JSON object"))?;
    while version < schema.schema_version {
        let mut steps = schema.migrations.iter().filter(|step| step.from == version);
        let step = steps.next().ok_or_else(|| error("missing migration"))?;
        if steps.next().is_some() {
            return Err(error("ambiguous migration"));
        }
        let old = std::mem::take(obj);
        for (key, value) in old {
            let target = step.rename.get(&key).cloned().unwrap_or(key);
            if obj.insert(target, value).is_some() {
                return Err(error("migration key collision"));
            }
        }
        version += 1;
    }
    check(&schema, &patch)?;
    Ok(json!({"schemaVersion":version,"values":patch}))
}

pub(super) fn guard(r: &Registry, id: &str) -> Result<std::fs::File, ApiError> {
    let m = module(r, id)?;
    if !m.valid {
        return Err(ApiError::new("module_invalid", id));
    }
    state::lock(&state::dir().join(format!("config-{id}.lock")), Some("config_busy"))
}
pub(super) fn write_guard(r: &Registry, id: &str) -> Result<std::fs::File, ApiError> {
    let lock = guard(r, id)?;
    if needs_recovery(r, id)? {
        return Err(ApiError::new("recovery_required", "rollback the interrupted change first"));
    }
    Ok(lock)
}
fn path(id: &str) -> PathBuf {
    state::dir().join(format!("config-{id}.json"))
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Pending,
    Committed,
    Reverted,
    RecoveryRequired,
}
#[derive(Serialize, Deserialize)]
struct Change {
    revision: u64,
    schema: u32,
    stage: Stage,
    before: Value,
    after: Value,
}
#[derive(Default, Serialize, Deserialize)]
struct Journal {
    revision: u64,
    changes: Vec<Change>,
}

fn eligible(r: &Registry, id: &str, patch: &Value) -> Result<u32, ApiError> {
    let schema = settings_schema(r, id)?;
    check(&schema, patch)?;
    let provider =
        module(r, id)?.provides.get("settings").ok_or_else(|| error("missing settings"))?;
    if !["values", "set"].iter().all(|m| provider.methods.iter().any(|s| s == m))
        || patch.as_object().unwrap().keys().any(|k| !provider.transaction_keys.contains(k))
    {
        return Err(ApiError::new(
            "transaction_not_allowed",
            "requires declared reversible keys, values and set",
        ));
    }
    Ok(schema.schema_version)
}

fn project(values: &Value, patch: &Value) -> Result<Value, ApiError> {
    let mut result = json!({});
    for key in patch.as_object().ok_or_else(|| error("invalid journal"))?.keys() {
        result[key] =
            values.get(key).ok_or_else(|| error("provider omitted current value"))?.clone();
    }
    Ok(result)
}

fn check_restore(r: &Registry, id: &str, change: &Change) -> Result<Value, ApiError> {
    if eligible(r, id, &change.before)? != change.schema {
        return Err(error("schema changed"));
    }
    let current = project(&values(r, id)?, &change.before)?;
    let keys = change.before.as_object().ok_or_else(|| error("invalid snapshot"))?;
    if keys.keys().any(|k| {
        current[k] != change.after[k]
            && (change.stage == Stage::Committed || current[k] != change.before[k])
    }) {
        return Err(ApiError::new("config_conflict", "a value changed outside the transaction"));
    }
    Ok(current)
}

fn restore(r: &Registry, id: &str, change: &Change, current: Value) -> Result<(), ApiError> {
    let keys = change.before.as_object().ok_or_else(|| error("invalid snapshot"))?;
    for (key, value) in keys.iter().rev() {
        if &current[key] != value {
            write_value(r, id, key, &value.to_string())?;
        }
    }
    if project(&values(r, id)?, &change.before)? != change.before {
        return Err(error("rollback verification failed"));
    }
    Ok(())
}

pub fn history(r: &Registry, id: &str) -> Result<Value, ApiError> {
    let _guard = guard(r, id)?;
    let journal: Journal = state::load(&path(id))?;
    let entries: Vec<_> = journal
        .changes
        .iter()
        .rev()
        .map(|change| {
            json!({
                "revision":change.revision,"stage":change.stage,"schemaVersion":change.schema,
                "keys":change.before.as_object().map(|obj|obj.keys().collect::<Vec<_>>())
            })
        })
        .collect();
    Ok(json!({"revision":journal.revision,"history":entries}))
}

pub fn needs_recovery(r: &Registry, id: &str) -> Result<bool, ApiError> {
    let m = module(r, id)?;
    if !m.valid {
        return Err(ApiError::new("module_invalid", id));
    }
    let journal: Journal = state::load(&path(id))?;
    Ok(journal.changes.iter().any(|c| matches!(c.stage, Stage::RecoveryRequired | Stage::Pending)))
}

/// Capture only reversible settings under the module write lock.
pub fn snapshot(r: &Registry, id: &str) -> Result<Value, ApiError> {
    let _guard = write_guard(r, id)?;
    let settings =
        module(r, id)?.provides.get("settings").ok_or_else(|| error("missing settings"))?;
    let keys: serde_json::Map<_, _> =
        settings.transaction_keys.iter().map(|k| (k.clone(), Value::Null)).collect();
    if keys.is_empty() || keys.len() > 32 {
        return Err(error("expected 1..32 reversible keys"));
    }
    let current = project(&values(r, id)?, &Value::Object(keys))?;
    let schema = eligible(r, id, &current)?;
    let journal: Journal = state::load(&path(id))?;
    Ok(json!({"module":id,"schemaVersion":schema,"revision":journal.revision,"values":current}))
}

pub fn commit(r: &Registry, id: &str, snapshot: &Value, patch: Value) -> Result<Value, ApiError> {
    let revision = snapshot["revision"].as_u64().ok_or_else(|| error("missing revision"))?;
    if snapshot["module"] != id || !snapshot["values"].is_object() {
        return Err(error("expected matching snapshot"));
    }
    apply_patch(r, id, patch, Some(revision), Some(snapshot))
}

pub fn transaction(
    r: &Registry,
    id: &str,
    patch: Value,
    expected: Option<u64>,
) -> Result<Value, ApiError> {
    apply_patch(r, id, patch, expected, None)
}

fn apply_patch(
    r: &Registry,
    id: &str,
    patch: Value,
    expected: Option<u64>,
    baseline: Option<&Value>,
) -> Result<Value, ApiError> {
    let _guard = write_guard(r, id)?;
    let schema = eligible(r, id, &patch)?;
    let mut journal: Journal = state::load(&path(id))?;
    if expected.is_some_and(|e| e != journal.revision) {
        return Err(ApiError::new("config_conflict", "revision mismatch"));
    }
    let before = project(&values(r, id)?, &patch)?;
    if let Some(snapshot) = baseline {
        if snapshot["schemaVersion"] != schema || project(&snapshot["values"], &patch)? != before {
            return Err(ApiError::new("config_conflict", "schema or selected values changed"));
        }
    }
    eligible(r, id, &before)?;
    if before == patch {
        return Ok(json!({"revision":journal.revision,"changed":false}));
    }
    journal.revision =
        journal.revision.checked_add(1).ok_or_else(|| error("revision exhausted"))?;
    let revision = journal.revision;
    if journal.changes.len() >= 8 {
        journal.changes.remove(0);
    }
    journal.changes.push(Change { revision, schema, stage: Stage::Pending, before, after: patch });
    state::save(&path(id), &journal)?;
    let change = journal.changes.last_mut().unwrap();
    let result = (|| {
        for (key, value) in change.after.as_object().unwrap() {
            if &change.before[key] != value {
                write_value(r, id, key, &value.to_string())?;
            }
        }
        if project(&values(r, id)?, &change.after)? != change.after {
            return Err(error("write verification failed"));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let reverted = check_restore(r, id, change)
            .and_then(|current| restore(r, id, change, current))
            .is_ok();
        change.stage = if reverted { Stage::Reverted } else { Stage::RecoveryRequired };
        state::save(&path(id), &journal)?;
        return Err(ApiError::new(
            if reverted { "transaction_reverted" } else { "recovery_required" },
            format!("revision {revision}: {}", e.code),
        ));
    }
    change.stage = Stage::Committed;
    state::save(&path(id), &journal)?;
    Ok(json!({"revision":revision,"changed":true,"commit":settings_schema(r,id)?.commit}))
}

pub fn rollback(r: &Registry, id: &str, revision: u64) -> Result<Value, ApiError> {
    let _guard = guard(r, id)?;
    let mut journal: Journal = state::load(&path(id))?;
    let idx = journal
        .changes
        .iter()
        .rposition(|c| c.stage != Stage::Reverted)
        .filter(|&i| journal.changes[i].revision == revision)
        .ok_or_else(|| ApiError::new("config_conflict", "expected latest unreverted revision"))?;
    // A changed schema or external edit must not turn a clean commit into a
    // pending recovery that blocks future unrelated writes.
    let current = check_restore(r, id, &journal.changes[idx])?;
    journal.changes[idx].stage = Stage::RecoveryRequired;
    state::save(&path(id), &journal)?;
    restore(r, id, &journal.changes[idx], current)?;
    journal.changes[idx].stage = Stage::Reverted;
    journal.revision =
        journal.revision.checked_add(1).ok_or_else(|| error("revision exhausted"))?;
    state::save(&path(id), &journal)?;
    Ok(json!({"revision":journal.revision,"reverted":revision}))
}
