use chiribana_core::contract::{write_data, write_error, ApiError};
use chiribana_core::events as core_events;
use chiribana_core::groups::{builtin_capabilities, CapabilityCatalog, Group};
use chiribana_core::hooks as core_hooks;
use chiribana_core::provider::{call_capability, call_module_capability};
use chiribana_core::registry::Registry;
use chiribana_core::system;
use serde_json::{json, Value};
use chiribana_apps as apps_component;
use chiribana_backup as backup_component;
use chiribana_config as config_component;
use chiribana_events as events_component;
use chiribana_logs as logs_component;
use chiribana_menu as menu_component;
use chiribana_update as update_component;
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn api_dir() -> PathBuf {
    if let Ok(value) = env::var("CHIRIBANA_API_DIR") {
        return PathBuf::from(value);
    }
    let executable = env::current_exe().unwrap_or_else(|_| PathBuf::from("chiribana-api"));
    executable
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("/data/adb/modules/chiribana_api"))
}

fn modules_dir() -> PathBuf {
    env::var("CHIRIBANA_MODULES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/data/adb/modules"))
}

fn require_root() -> Result<(), ApiError> {
    if unsafe { libc::geteuid() } != 0 {
        return Err(ApiError::new("permission_denied", "root is required"));
    }
    Ok(())
}

fn load_registry() -> Result<Registry, ApiError> {
    Registry::load(&modules_dir())
}

fn load_capability_catalog(domain: &str) -> Result<CapabilityCatalog, ApiError> {
    if domain == "tee" {
        return builtin_capabilities();
    }
    require_root()?;
    let registry = load_registry()?;
    for module in registry.modules() {
        let Some(relative) = module.manifest.capability_catalog.as_deref() else {
            continue;
        };
        let path = module.dir.join(relative);
        let text = fs::read_to_string(&path).map_err(|error| {
            ApiError::new(
                "capability_catalog_unavailable",
                format!("cannot read {}: {error}", path.display()),
            )
        })?;
        let catalog: CapabilityCatalog = serde_json::from_str(&text).map_err(|error| {
            ApiError::new("capability_invalid", error.to_string())
        })?;
        if catalog.domain == domain {
            return Ok(catalog);
        }
    }
    Err(ApiError::new(
        "capability_domain_unknown",
        format!("no module provides capability domain: {domain}"),
    ))
}

fn group_json(group: &Group) -> Value {
    serde_json::to_value(group).unwrap_or(Value::Null)
}

fn run() -> Result<Value, ApiError> {
    let args: Vec<String> = env::args().skip(1).collect();
    let method = args.first().map(String::as_str).unwrap_or("");
    match method {
        "system.info" => {
            let info = system::info(&api_dir());
            serde_json::to_value(info).map_err(|error| ApiError::new("serialize_failed", error.to_string()))
        }
        "modules.list" => {
            require_root()?;
            let registry = load_registry()?;
            serde_json::to_value(json!({ "modules": registry.modules }))
                .map_err(|error| ApiError::new("serialize_failed", error.to_string()))
        }
        "modules.get" => {
            require_root()?;
            let id = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            let module = registry
                .module(id)
                .ok_or_else(|| ApiError::new("module_not_found", format!("module not found: {id}")))?;
            serde_json::to_value(module).map_err(|error| ApiError::new("serialize_failed", error.to_string()))
        }
        "groups.list" => {
            require_root()?;
            let registry = load_registry()?;
            serde_json::to_value(json!({ "groups": registry.group_infos() }))
                .map_err(|error| ApiError::new("serialize_failed", error.to_string()))
        }
        "groups.get" => {
            require_root()?;
            let id = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "group id is required"))?;
            let registry = load_registry()?;
            let group = registry
                .group(id)
                .ok_or_else(|| ApiError::new("group_not_found", format!("group not found: {id}")))?;
            serde_json::to_value(group).map_err(|error| ApiError::new("serialize_failed", error.to_string()))
        }
        "capabilities.list" => {
            let domain = args.get(1).map(String::as_str).unwrap_or("tee");
            let catalog = load_capability_catalog(domain)?;
            serde_json::to_value(catalog).map_err(|error| ApiError::new("serialize_failed", error.to_string()))
        }
        "config.schema" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::schema_value(&registry, module)
        }
        "config.values" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::values(&registry, module)
        }
        "config.set" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let key = args.get(2).ok_or_else(|| ApiError::new("invalid_arguments", "setting key is required"))?;
            let value = args.get(3).ok_or_else(|| ApiError::new("invalid_arguments", "setting value is required"))?;
            let registry = load_registry()?;
            config_component::set(&registry, module, key, value)
        }
        "config.apply" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::apply(&registry, module)
        }
        "config.applied" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::applied(&registry, module)
        }
        "config.restoreDefaults" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::restore_defaults(&registry, module)
        }
        "menu.get" => {
            require_root()?;
            let group = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "group id is required"))?;
            let page = args.get(2).map(String::as_str).unwrap_or("");
            let registry = load_registry()?;
            menu_component::get(&registry, group, page)
        }
        "apps.list" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            apps_component::list(&registry, module)
        }
        "apps.detail" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let package = args.get(2).ok_or_else(|| ApiError::new("invalid_arguments", "package is required"))?;
            let registry = load_registry()?;
            apps_component::detail(&registry, module, package)
        }
        "status.get" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            call_module_capability(&registry, module, "status", "get", &[])
        }
        "logs.read" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            logs_component::read(&registry, module, &args[2..])
        }
        "logs.clear" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            logs_component::clear(&registry, module)
        }
        "backup.export" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            backup_component::export(&registry, module, &args[2..])
        }
        "backup.restore" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            backup_component::restore(&registry, module, &args[2..])
        }
        "update.check" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            update_component::check(&registry, module)
        }
        "events.poll" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            events_component::poll(&registry, module, &args[2..])
        }
        "events.emit" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "source module is required"))?;
            let event = args.get(2).ok_or_else(|| ApiError::new("invalid_arguments", "event id is required"))?;
            let payload = match args.get(3) {
                Some(value) => serde_json::from_str::<Value>(value)
                    .map_err(|error| ApiError::new("invalid_payload", error.to_string()))?,
                None => json!({}),
            };
            let registry = load_registry()?;
            let key = args.get(4).map(String::as_str);
            core_events::emit_with_key(&registry, module, event, payload, key)
        }
        "events.queue" => {
            require_root()?;
            let since = args
                .get(1)
                .map(|value| value.parse::<u64>())
                .transpose()
                .map_err(|error| ApiError::new("invalid_arguments", error.to_string()))?
                .unwrap_or(0);
            core_events::queue(since)
        }
        "events.dispatch" => {
            require_root()?;
            let registry = load_registry()?;
            core_events::dispatch(&registry)
        }
        "events.ack" | "events.confirm" => {
            require_root()?;
            let seq = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "event sequence is required"))?
                .parse::<u64>()
                .map_err(|error| ApiError::new("invalid_arguments", error.to_string()))?;
            core_events::acknowledge(seq)
        }
        "events.retry" => {
            require_root()?;
            let seq = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "event sequence is required"))?
                .parse::<u64>()
                .map_err(|error| ApiError::new("invalid_arguments", error.to_string()))?;
            core_events::retry(seq)
        }
        "hooks.list" => {
            require_root()?;
            let registry = load_registry()?;
            Ok(core_hooks::list(&registry))
        }
        "hooks.invoke" => {
            require_root()?;
            let point = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "hook point is required"))?;
            let payload = match args.get(2) {
                Some(value) => serde_json::from_str::<Value>(value)
                    .map_err(|error| ApiError::new("invalid_payload", error.to_string()))?,
                None => json!({}),
            };
            let registry = load_registry()?;
            core_hooks::invoke(&registry, point, payload)
        }
        "providers.health" => {
            require_root()?;
            let registry = load_registry()?;
            let filter = args.get(1).map(String::as_str);
            let mut capabilities = BTreeSet::new();
            for module in registry.modules() {
                for capability in module.manifest.provides.keys() {
                    if filter.map(|value| value == capability).unwrap_or(true) {
                        capabilities.insert(capability.clone());
                    }
                }
            }
            let mut providers = Vec::new();
            for capability in capabilities {
                for candidate in registry.candidates(&capability) {
                    providers.push(json!({
                        "module": candidate.module,
                        "capability": candidate.capability,
                        "available": candidate.available,
                        "transport": candidate.transport,
                        "entry": candidate.entry,
                        "classpath": candidate.classpath,
                        "class": candidate.class,
                        "binderService": candidate.binder_service,
                        "priority": candidate.priority,
                        "version": candidate.version,
                        "methods": candidate.methods,
                    }));
                }
            }
            Ok(json!({"providers": providers, "count": providers.len()}))
        }
        "provider.call" => {
            require_root()?;
            let module = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let capability = args.get(2).ok_or_else(|| ApiError::new("invalid_arguments", "capability is required"))?;
            let method = args.get(3).ok_or_else(|| ApiError::new("invalid_arguments", "method is required"))?;
            let registry = load_registry()?;
            call_module_capability(&registry, module, capability, method, &args[4..])
        }
        "capability.resolve" => {
            require_root()?;
            let capability = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "capability is required"))?;
            let registry = load_registry()?;
            let providers = registry.candidates(capability);
            let selected = match registry.select_provider(capability) {
                Ok(Some(selection)) => Some(json!({
                    "module": selection.provider.module,
                    "methods": selection.provider.methods,
                    "priority": selection.provider.priority,
                    "entry": selection.provider.entry,
                    "version": selection.provider.version,
                    "description": selection.provider.description,
                    "transport": selection.provider.transport,
                    "classpath": selection.provider.classpath,
                    "class": selection.provider.class,
                    "binderService": selection.provider.binder_service,
                })),
                Ok(None) => None,
                Err(error) => return Err(error),
            };
            Ok(json!({
                "capability": capability,
                "providers": providers,
                "selected": selected,
            }))
        }
        "capability.call" => {
            require_root()?;
            let capability = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "capability is required"))?;
            let action = args
                .get(2)
                .ok_or_else(|| ApiError::new("invalid_arguments", "method is required"))?;
            let caller = env::var("CHIRIBANA_CALLER").ok().filter(|value| !value.is_empty());
            let registry = load_registry()?;
            call_capability(&registry, capability, action, &args[3..], caller.as_deref())
        }
        "debug.group" => {
            let registry = load_registry()?;
            let id = args.get(1).ok_or_else(|| ApiError::new("invalid_arguments", "group id is required"))?;
            let definition = registry
                .groups
                .iter()
                .find(|group| group.id == *id)
                .ok_or_else(|| ApiError::new("group_not_found", format!("group not found: {id}")))?;
            Ok(group_json(definition))
        }
        _ => Err(ApiError::new("method_not_found", format!("unknown method: {method}"))),
    }
}

fn main() {
    match run() {
        Ok(data) => write_data(&data),
        Err(error) => write_error(&error),
    }
}
