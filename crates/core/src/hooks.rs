use crate::contract::ApiError;
use crate::provider::call_module_capability;
use crate::registry::Registry;
use serde_json::{json, Value};

pub fn list(registry: &Registry) -> Value {
    let mut hooks = Vec::new();
    for module in registry.modules().iter().filter(|module| module.valid) {
        for hook in &module.manifest.hooks {
            hooks.push(json!({
                "module": module.id,
                "point": hook.point,
                "capability": hook.capability,
                "method": hook.method,
                "priority": hook.priority,
            }));
        }
    }
    hooks.sort_by(|left, right| {
        let left_priority = left.get("priority").and_then(Value::as_i64).unwrap_or(0);
        let right_priority = right.get("priority").and_then(Value::as_i64).unwrap_or(0);
        right_priority
            .cmp(&left_priority)
            .then_with(|| left.get("module").and_then(Value::as_str).cmp(&right.get("module").and_then(Value::as_str)))
    });
    json!({"hooks": hooks})
}

pub fn invoke(registry: &Registry, point: &str, mut payload: Value) -> Result<Value, ApiError> {
    if point.is_empty() {
        return Err(ApiError::new("invalid_arguments", "hook point is required"));
    }
    let mut bindings = Vec::new();
    for module in registry.modules().iter().filter(|module| module.valid) {
        for hook in &module.manifest.hooks {
            if hook.point == point {
                bindings.push((
                    module.id.clone(),
                    hook.capability.clone(),
                    hook.method.clone(),
                    hook.priority,
                ));
            }
        }
    }
    bindings.sort_by(|left, right| {
        right
            .3
            .cmp(&left.3)
            .then_with(|| left.0.cmp(&right.0))
    });

    let mut results = Vec::new();
    let mut cancelled = false;
    for (module, capability, method, priority) in bindings {
        let call = call_module_capability(
            registry,
            &module,
            &capability,
            &method,
            &[payload.to_string()],
        );
        match call {
            Ok(data) => {
                let value = data.get("data").cloned().unwrap_or(Value::Null);
                let is_cancelled = value
                    .get("cancel")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let replacement = value.get("replace").cloned();
                if let Some(value) = replacement {
                    payload = value;
                }
                results.push(json!({
                    "module": module,
                    "capability": capability,
                    "method": method,
                    "priority": priority,
                    "ok": true,
                    "result": value,
                }));
                if is_cancelled {
                    cancelled = true;
                    break;
                }
            }
            Err(error) => {
                results.push(json!({
                    "module": module,
                    "capability": capability,
                    "method": method,
                    "priority": priority,
                    "ok": false,
                    "error": {"code": error.code, "message": error.message},
                }));
            }
        }
    }
    Ok(json!({
        "point": point,
        "payload": payload,
        "cancelled": cancelled,
        "results": results,
    }))
}
