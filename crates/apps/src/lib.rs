use chiribana_core::contract::ApiError;
use chiribana_core::provider::call_module_capability;
use chiribana_core::registry::Registry;
use serde_json::Value;

pub fn list(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    call_module_capability(registry, module_id, "apps", "list", &[])
}

pub fn detail(registry: &Registry, module_id: &str, package: &str) -> Result<Value, ApiError> {
    call_module_capability(
        registry,
        module_id,
        "apps",
        "detail",
        &[package.to_string()],
    )
}
