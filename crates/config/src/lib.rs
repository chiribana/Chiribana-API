use chiribana_core::contract::ApiError;
use chiribana_core::provider::call_module_capability;
use chiribana_core::registry::Registry;
use serde::{Deserialize, Serialize};
use serde_json::Value;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SettingsSchema {
    #[serde(default)]
    pub commit: String,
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

fn module<'a>(registry: &'a Registry, id: &str) -> Result<&'a chiribana_core::registry::ModuleRecord, ApiError> {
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
            applied_method: None,
            fields,
        });
    }
    if value.is_object() {
        return serde_json::from_value(value)
            .map_err(|error| ApiError::new("invalid_settings_schema", error.to_string()));
    }
    Err(ApiError::new(
        "invalid_settings_schema",
        "settings schema must be an array or object",
    ))
}

pub fn values(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    let result = call_module_capability(registry, module_id, "settings", "values", &[])?;
    Ok(result
        .get("data")
        .cloned()
        .unwrap_or(Value::Object(Default::default())))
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
    let result = call_module_capability(registry, module_id, "settings", "apply", &[])?;
    Ok(result.get("data").cloned().unwrap_or(Value::Null))
}

pub fn applied(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    let result = call_module_capability(registry, module_id, "settings", "applied", &[])?;
    Ok(result.get("data").cloned().unwrap_or(Value::Null))
}

pub fn restore_defaults(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    let result = call_module_capability(registry, module_id, "settings", "restoreDefaults", &[])?;
    Ok(result.get("data").cloned().unwrap_or(Value::Null))
}
