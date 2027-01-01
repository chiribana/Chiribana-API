use chiribana_config as config;
use chiribana_core::contract::ApiError;
use chiribana_core::provider::call_module_capability;
use chiribana_core::registry::Registry;
use chiribana_core::state;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub fn export(registry: &Registry, module_id: &str, args: &[String]) -> Result<Value, ApiError> {
    call_module_capability(registry, module_id, "backup", "export", args)
}

pub fn restore(registry: &Registry, module_id: &str, args: &[String]) -> Result<Value, ApiError> {
    config::with_write_lock(registry, module_id, || {
        call_module_capability(registry, module_id, "backup", "restore", args)
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    body: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Body {
    format: String,
    module: String,
    schema_version: u32,
    created_ms: u64,
    values: Value,
}

fn invalid(message: &str) -> ApiError {
    ApiError::new("invalid_backup", message)
}

fn select(values: &Value, keys: &[String]) -> Result<Value, ApiError> {
    state::check_depth(values)?;
    let object = values.as_object().ok_or_else(|| invalid("missing settings object"))?;
    if object.is_empty() || object.len() > 32 {
        return Err(invalid("expected 1..32 settings"));
    }
    if keys.is_empty() {
        return Ok(values.clone());
    }
    let mut selected = serde_json::Map::new();
    for key in keys {
        let value = object.get(key).ok_or_else(|| invalid("unknown selected field"))?;
        if selected.insert(key.clone(), value.clone()).is_some() {
            return Err(invalid("duplicate field"));
        }
    }
    Ok(Value::Object(selected))
}

pub fn create(r: &Registry, id: &str, keys: &[String]) -> Result<Value, ApiError> {
    let snapshot = config::snapshot(r, id)?;
    let body = json!({"format":"chiribana.settings.v1","module":id,"createdMs":state::now_ms(),
        "schemaVersion":snapshot["schemaVersion"],"values":select(&snapshot["values"],keys)?})
    .to_string();
    Ok(json!({"sha256":format!("{:x}",Sha256::digest(body.as_bytes())),"body":body}))
}

// Hash the original UTF-8 bytes, not a reconstruction by the WebView's number parser.
fn decode(id: &str, input: &str) -> Result<Body, ApiError> {
    if input.len() > 96 * 1024 {
        return Err(invalid("archive exceeds 96 KiB"));
    }
    let archive: Archive =
        serde_json::from_str(input).map_err(|_| invalid("malformed envelope"))?;
    if archive.sha256 != format!("{:x}", Sha256::digest(archive.body.as_bytes())) {
        return Err(ApiError::new("backup_checksum", "SHA-256 mismatch"));
    }
    let body: Body = serde_json::from_str(&archive.body).map_err(|_| invalid("malformed body"))?;
    if body.format != "chiribana.settings.v1" || body.module != id || body.schema_version == 0 {
        return Err(invalid("wrong module, format or version"));
    }
    Ok(body)
}

pub fn verify(id: &str, input: &str) -> Result<Value, ApiError> {
    let body = decode(id, input)?;
    let values = select(&body.values, &[])?;
    Ok(json!({"module":body.module,"schemaVersion":body.schema_version,"createdMs":body.created_ms,
        "keys":values.as_object().map(|m|m.keys().collect::<Vec<_>>()),"valid":true}))
}

fn patch(r: &Registry, id: &str, input: &str, keys: &[String]) -> Result<Value, ApiError> {
    let body = decode(id, input)?;
    let values = select(&body.values, keys)?;
    let migrated = config::migrate(r, id, body.schema_version, values)?;
    let settings = r
        .module(id)
        .filter(|m| m.valid)
        .and_then(|m| m.provides.get("settings"))
        .ok_or_else(|| invalid("settings unavailable"))?;
    let patch = &migrated["values"];
    if patch
        .as_object()
        .is_none_or(|obj| obj.keys().any(|k| !settings.transaction_keys.contains(k)))
    {
        return Err(ApiError::new("transaction_not_allowed", "field is not reversible"));
    }
    Ok(patch.clone())
}

pub fn preview(r: &Registry, id: &str, input: &str, keys: &[String]) -> Result<Value, ApiError> {
    let patch = patch(r, id, input, keys)?;
    let mut snapshot = config::snapshot(r, id)?;
    let changes: Vec<_> = patch
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| {
            let old = &snapshot["values"][k];
            (old != v).then(|| json!({"key":k,"before":old,"after":v}))
        })
        .collect();
    if let Some(values) = snapshot["values"].as_object_mut() {
        values.retain(|k, _| patch.get(k).is_some());
    }
    snapshot["restoreDigest"] = json!(restore_digest(input, &patch));
    Ok(json!({"snapshot":snapshot,"changes":changes}))
}

fn restore_digest(input: &str, patch: &Value) -> String {
    let mut digest = Sha256::new();
    digest.update(input.as_bytes());
    digest.update([0]);
    digest.update(patch.to_string().as_bytes());
    format!("{:x}", digest.finalize())
}

pub fn apply(
    r: &Registry,
    id: &str,
    input: &str,
    snapshot: &Value,
    keys: &[String],
) -> Result<Value, ApiError> {
    let patch = patch(r, id, input, keys)?;
    if snapshot["restoreDigest"] != restore_digest(input, &patch) {
        return Err(ApiError::new(
            "backup_preview_changed",
            "preview the exact archive and fields again",
        ));
    }
    config::commit(r, id, snapshot, patch)
}
