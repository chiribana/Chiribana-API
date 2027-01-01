mod command_table;
mod diagnostics;
mod management;
use chiribana_apps as apps_component;
use chiribana_backup as backup_component;
use chiribana_config as config_component;
use chiribana_core::contract::{write_data, write_error, ApiError};
use chiribana_core::events as core_events;
use chiribana_core::groups::{builtin_catalogs, CapabilityCatalog, Group, DEFAULT_DOMAIN};
use chiribana_core::hooks as core_hooks;
use chiribana_core::provider::{call_capability, call_module_capability};
use chiribana_core::registry::Registry;
use chiribana_core::{metrics, services, system, tasks};
use chiribana_events as events_component;
use chiribana_logs as logs_component;
use chiribana_menu as menu_component;
use chiribana_update as update_component;
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn caller_id() -> Option<String> {
    env::var_os("CHIRIBANA_CALLER")
        .filter(|v| !v.is_empty())
        .map(|v| v.to_string_lossy().into_owned())
}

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
    if !system::is_root() {
        return Err(ApiError::new("permission_denied", "root is required"));
    }
    Ok(())
}

fn load_registry() -> Result<Registry, ApiError> {
    Registry::load(&modules_dir())
}

fn load_capability_catalog(domain: &str) -> Result<CapabilityCatalog, ApiError> {
    if let Some(builtin) = builtin_catalogs()?.into_iter().find(|c| c.domain == domain) {
        return Ok(builtin);
    }
    require_root()?;
    let registry = load_registry()?;
    let mut found = None;
    for module in registry.modules().iter().filter(|m| m.valid) {
        let Some(relative) = module.manifest.capability_catalog.as_deref() else { continue };
        let Some(path) = chiribana_core::manifest::module_file(&module.dir, relative) else {
            continue;
        };
        let Some(catalog) = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<CapabilityCatalog>(&text).ok())
        else {
            continue;
        };
        if catalog.domain != domain {
            continue;
        }
        if catalog.api != 1
            || catalog.capabilities.iter().any(|c| {
                (!c.authority.is_empty() && c.authority != module.id)
                    || !module.provides.get(&c.id).is_some_and(|p| {
                        p.methods.is_empty() || c.methods.iter().all(|m| p.methods.contains(m))
                    })
            })
        {
            return Err(ApiError::new(
                "capability_invalid",
                format!("catalog does not match {}", module.id),
            ));
        }
        if found.replace(catalog).is_some() {
            return Err(ApiError::new(
                "ambiguous_catalog",
                format!("multiple catalogs for {domain}"),
            ));
        }
    }
    if let Some(catalog) = found {
        return Ok(catalog);
    }
    Err(ApiError::new(
        "capability_domain_unknown",
        format!("no module provides capability domain: {domain}"),
    ))
}

fn group_json(group: &Group) -> Value {
    serde_json::to_value(group).unwrap_or(Value::Null)
}

fn argument(args: &[String], index: usize) -> Result<&str, ApiError> {
    args.get(index)
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::new("invalid_arguments", format!("missing argument {index}")))
}
fn number<T: std::str::FromStr>(input: &str) -> Result<T, ApiError> {
    input.parse().map_err(|_| ApiError::new("invalid_arguments", "expected unsigned integer"))
}
fn parse_json(input: &str) -> Result<Value, ApiError> {
    serde_json::from_str(input).map_err(|e| ApiError::new("invalid_arguments", e.to_string()))
}

fn modules_snapshot(r: &Registry) -> Value {
    json!({ "modules": r.modules,"installedCount":r.installed_count })
}
fn groups_snapshot(r: &Registry) -> Value {
    json!({"groups":r.group_infos()})
}
fn run(args: Vec<String>) -> Result<Value, ApiError> {
    let method = args.first().map(String::as_str).unwrap_or("");
    if let Some(command) = command_table::find(method) {
        return command.execute(&args);
    }
    match method {
        "system.info" => {
            let info = system::info(&api_dir());
            serde_json::to_value(info)
                .map_err(|error| ApiError::new("serialize_failed", error.to_string()))
        }
        "capabilities.list" => {
            let domain = args.get(1).map(String::as_str).unwrap_or(DEFAULT_DOMAIN.trim());
            let catalog = load_capability_catalog(domain)?;
            serde_json::to_value(catalog)
                .map_err(|error| ApiError::new("serialize_failed", error.to_string()))
        }
        "services.health" | "services.start" | "services.stop" | "services.reload"
        | "services.restart" => {
            require_root()?;
            if args.len() != 2 {
                return Err(ApiError::new("invalid_arguments", "expected one module id"));
            }
            services::call(&load_registry()?, argument(&args, 1)?, &method["services.".len()..])
        }
        "tasks.worker" | "tasks.progress" => {
            require_root()?;
            let id = number(argument(&args, 1)?)?;
            if method == "tasks.progress" {
                tasks::progress(id, number(argument(&args, 2)?)?)
            } else {
                tasks::work(id, load_registry)
            }
        }
        "config.schema" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::schema_value(&registry, module)
        }
        "config.values" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::values(&registry, module)
        }
        "config.set" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let key = args
                .get(2)
                .ok_or_else(|| ApiError::new("invalid_arguments", "setting key is required"))?;
            let value = args
                .get(3)
                .ok_or_else(|| ApiError::new("invalid_arguments", "setting value is required"))?;
            let registry = load_registry()?;
            config_component::set(&registry, module, key, value)
        }
        "config.apply" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::apply(&registry, module)
        }
        "config.applied" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::applied(&registry, module)
        }
        "config.restoreDefaults" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            config_component::restore_defaults(&registry, module)
        }
        "menu.get" => {
            require_root()?;
            let group = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "group id is required"))?;
            let page = args.get(2).map(String::as_str).unwrap_or("");
            let registry = load_registry()?;
            menu_component::get(&registry, group, page)
        }
        "apps.list" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            apps_component::list(&registry, module)
        }
        "apps.detail" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let package = args
                .get(2)
                .ok_or_else(|| ApiError::new("invalid_arguments", "package is required"))?;
            let registry = load_registry()?;
            apps_component::detail(&registry, module, package)
        }
        "status.get" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            call_module_capability(&registry, module, "status", "get", &[])
        }
        "logs.read" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            logs_component::read(&registry, module, &args[2..])
        }
        "logs.clear" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            logs_component::clear(&registry, module)
        }
        "backup.export" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            backup_component::export(&registry, module, &args[2..])
        }
        "backup.restore" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            backup_component::restore(&registry, module, &args[2..])
        }
        "update.check" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            update_component::check(&registry, module)
        }
        "events.poll" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let registry = load_registry()?;
            events_component::poll(&registry, module, &args[2..])
        }
        "events.emit" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "source module is required"))?;
            let event = args
                .get(2)
                .ok_or_else(|| ApiError::new("invalid_arguments", "event id is required"))?;
            let payload = match args.get(3) {
                Some(value) => serde_json::from_str::<Value>(value)
                    .map_err(|error| ApiError::new("invalid_payload", error.to_string()))?,
                None => json!({}),
            };
            let registry = load_registry()?;
            let key = args.get(4).map(String::as_str);
            core_events::emit_with_key(&registry, module, event, payload, key)
        }
        "events.dispatchAsync" => {
            require_root()?;
            tasks::start(&load_registry()?, tasks::Job::Dispatch { event: args.get(1).cloned() })
        }
        "events.dispatch" => {
            require_root()?;
            let registry = load_registry()?;
            core_events::dispatch_event(&registry, args.get(1).map(String::as_str))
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
        "zygisk.status" => {
            require_root()?;
            Ok(chiribana_core::zygisk::status(&api_dir()))
        }
        "zygisk.list" | "zygisk.plan" => {
            require_root()?;
            let registry = load_registry()?;
            Ok(if method == "zygisk.list" {
                chiribana_core::zygisk::list(&registry)
            } else {
                chiribana_core::zygisk::plan(&registry, args.get(1).map(String::as_str))
            })
        }
        "providers.query" => {
            require_root()?;
            let input = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "JSON query array required"))?;
            chiribana_core::provider::query(&load_registry()?, input)
        }
        "provider.call" => {
            require_root()?;
            let module = args
                .get(1)
                .ok_or_else(|| ApiError::new("invalid_arguments", "module id is required"))?;
            let capability = args
                .get(2)
                .ok_or_else(|| ApiError::new("invalid_arguments", "capability is required"))?;
            let method = args
                .get(3)
                .ok_or_else(|| ApiError::new("invalid_arguments", "method is required"))?;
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
            let selected = match chiribana_core::governance::route(
                &registry,
                caller_id().as_deref(),
                capability,
                args.get(2).map(String::as_str),
                None,
            ) {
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
            let caller = caller_id();
            let registry = load_registry()?;
            call_capability(&registry, capability, action, &args[3..], caller.as_deref())
        }
        "debug.group" => {
            let id = argument(&args, 1)?;
            let definitions = chiribana_core::groups::builtin_groups()?;
            let definition = definitions.iter().find(|group| group.id == id).ok_or_else(|| {
                ApiError::new("group_not_found", format!("group not found: {id}"))
            })?;
            Ok(group_json(definition))
        }
        _ => Err(ApiError::new("method_not_found", format!("unknown method: {method}"))),
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let method = args.first().cloned().unwrap_or_default();
    let start = std::time::Instant::now();
    let result = run(args);
    if system::is_root()
        && !method.starts_with("metrics.")
        && !matches!(method.as_str(), "dashboard.runtime" | "tasks.worker")
        && !matches!(&result,Err(e) if e.code=="method_not_found")
    {
        metrics::record(&format!("cli:{method}"), start, &result);
    }
    match result {
        Ok(data) => write_data(&data),
        Err(error) => write_error(&error),
    }
}
