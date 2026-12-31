use chiribana_core::contract::ApiError;
use chiribana_core::provider::call_module_capability;
use chiribana_core::registry::Registry;
use serde_json::Value;

pub fn export(registry: &Registry, module_id: &str, args: &[String]) -> Result<Value, ApiError> {
    call_module_capability(registry, module_id, "backup", "export", args)
}

pub fn restore(registry: &Registry, module_id: &str, args: &[String]) -> Result<Value, ApiError> {
    call_module_capability(registry, module_id, "backup", "restore", args)
}
