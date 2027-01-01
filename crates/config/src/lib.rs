use chiribana_core::contract::ApiError;
use chiribana_core::provider::call_module_capability;
use chiribana_core::registry::Registry;
use serde::{Deserialize, Serialize};
use serde_json::Value;
mod transactions;
pub use transactions::{
    commit, history, migrate, needs_recovery, rollback, snapshot, transaction, validate,
};

fn initial_version() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Migration {
    pub from: u32,
    pub rename: std::collections::BTreeMap<String, String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SettingsSchema {
    #[serde(default)]
    pub commit: String,
    #[serde(rename = "schemaVersion", default = "initial_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub migrations: Vec<Migration>,
    #[serde(default = "default_true")]
    pub writable: bool,
    #[serde(default)]
    pub applied_method: Option<String>,
    #[serde(default)]
    pub fields: Vec<Setting>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Setting {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub default: Value,
    #[serde(default)]
    pub options: Vec<Value>,
    #[serde(default)]
    pub min: Option<Value>,
    #[serde(default)]
    pub max: Option<Value>,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub readonly: bool,
    #[serde(default)]
    pub item: Option<Value>,
    #[serde(default)]
    pub depends_on: Option<String>,
    #[serde(default)]
    pub item_format: Option<String>,
    #[serde(default)]
    pub default_by_build_type: Option<Value>,
}

fn module<'a>(
    registry: &'a Registry,
    id: &str,
) -> Result<&'a chiribana_core::registry::ModuleRecord, ApiError> {
    registry
        .module(id)
        .ok_or_else(|| ApiError::new("module_not_found", format!("module not found: {id}")))
}

pub fn schema_value(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    let module = module(registry, module_id)?;
    Ok(module
        .manifest
        .provides
        .get("settings")
        .and_then(|provider| provider.schema.clone())
        .unwrap_or_else(|| Value::Array(Vec::new())))
}

pub fn settings_schema(registry: &Registry, module_id: &str) -> Result<SettingsSchema, ApiError> {
    let value = schema_value(registry, module_id)?;
    if value.is_array() {
        let fields: Vec<Setting> = serde_json::from_value(value)
            .map_err(|error| ApiError::new("invalid_settings_schema", error.to_string()))?;
        return Ok(SettingsSchema {
            commit: "immediate".to_string(),
            writable: true,
            schema_version: 1,
            migrations: Vec::new(),
            applied_method: None,
            fields,
        });
    }
    if value.is_object() {
        let schema: SettingsSchema = serde_json::from_value(value)
            .map_err(|error| ApiError::new("invalid_settings_schema", error.to_string()))?;
        if schema.schema_version == 0 {
            return Err(ApiError::new("invalid_settings_schema", "schemaVersion must be positive"));
        }
        return Ok(schema);
    }
    Err(ApiError::new("invalid_settings_schema", "settings schema must be an array or object"))
}

pub fn values(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    let result = call_module_capability(registry, module_id, "settings", "values", &[])?;
    Ok(result.get("data").cloned().unwrap_or(Value::Object(Default::default())))
}

pub fn values_or_defaults(registry: &Registry, module_id: &str) -> Value {
    values(registry, module_id).unwrap_or_else(|_| Value::Object(Default::default()))
}

pub fn set(
    registry: &Registry,
    module_id: &str,
    key: &str,
    value: &str,
) -> Result<Value, ApiError> {
    let _lock = transactions::write_guard(registry, module_id)?;
    let schema = settings_schema(registry, module_id)?;
    if !schema.writable {
        return Err(ApiError::new("invalid_config", "settings are read-only"));
    }
    if !schema.fields.is_empty() {
        let v = if schema
            .fields
            .iter()
            .any(|f| f.id == key && matches!(f.kind.as_str(), "text" | "string"))
        {
            Value::String(
                serde_json::from_str::<String>(value).unwrap_or_else(|_| value.to_owned()),
            )
        } else {
            serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.to_owned()))
        };
        transactions::check(&schema, &serde_json::json!({(key): v}))?;
    }
    write_value(registry, module_id, key, value)
}

fn write_value(
    registry: &Registry,
    module_id: &str,
    key: &str,
    value: &str,
) -> Result<Value, ApiError> {
    let result = call_module_capability(
        registry,
        module_id,
        "settings",
        "set",
        &[key.to_string(), value.to_string()],
    )?;
    Ok(result.get("data").cloned().unwrap_or(Value::Null))
}

pub fn apply(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    let _lock = transactions::write_guard(registry, module_id)?;
    let result = call_module_capability(registry, module_id, "settings", "apply", &[])?;
    Ok(result.get("data").cloned().unwrap_or(Value::Null))
}

pub fn applied(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    let result = call_module_capability(registry, module_id, "settings", "applied", &[])?;
    Ok(result.get("data").cloned().unwrap_or(Value::Null))
}

pub fn restore_defaults(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    let _lock = transactions::write_guard(registry, module_id)?;
    let result = call_module_capability(registry, module_id, "settings", "restoreDefaults", &[])?;
    Ok(result.get("data").cloned().unwrap_or(Value::Null))
}

/// Serialize a provider-owned restore against settings edits and unfinished recovery.
pub fn with_write_lock<T>(
    registry: &Registry,
    id: &str,
    write: impl FnOnce() -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let _guard = transactions::write_guard(registry, id)?;
    write()
}
