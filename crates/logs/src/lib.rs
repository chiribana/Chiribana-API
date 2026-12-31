use chiribana_core::contract::ApiError;
use chiribana_core::provider::call_module_capability;
use chiribana_core::registry::Registry;
use serde_json::Value;

pub fn read(registry: &Registry, module_id: &str, args: &[String]) -> Result<Value, ApiError> {
    call_module_capability(registry, module_id, "logs", "read", args)
}

pub fn clear(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    call_module_capability(registry, module_id, "logs", "clear", &[])
}
