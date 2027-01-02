//! Adapters for management commands whose signatures differ from the underlying component.
use super::{
    api_dir, caller_id, diagnostics, groups_snapshot, load_registry, modules_snapshot, require_root,
};
use chiribana_core::{
    contract::ApiError, events as core_events, governance, metrics, registry::Registry, scheduler,
    services, storage, system, tasks, zygisk,
};
use serde_json::{json, Value};

type Reply = Result<Value, ApiError>;

pub struct Command {
    pub min: usize,
    pub max: Option<usize>,
    pub arity_errors: &'static [&'static str],
    pub handler: fn(&[String]) -> Reply,
}

impl Command {
    pub fn execute(self, args: &[String]) -> Reply {
        require_root()?;
        self.validate_count(args.len().saturating_sub(1))?;
        (self.handler)(args)
    }

    fn validate_count(&self, n: usize) -> Result<(), ApiError> {
        if n < self.min || self.max.is_some_and(|max| n > max) {
            // A single message covers both too few and too many arguments.
            // Multiple messages are indexed by the first missing argument.
            if let Some(&message) = self.arity_errors.get(n).or_else(|| self.arity_errors.first()) {
                return Err(ApiError::new("invalid_arguments", message));
            }
            let expected = match self.max {
                None => format!("at least {}", self.min),
                Some(max) if max == self.min => max.to_string(),
                Some(max) => format!("{}..{}", self.min, max),
            };
            return Err(ApiError::new(
                "invalid_arguments",
                format!("expected {expected} arguments, got {n}"),
            ));
        }
        Ok(())
    }
}

pub fn catalog() -> Reply {
    let mut commands: Vec<Value> =
        serde_json::from_str(include_str!("../../../spec/commands.json"))
            .map_err(|_| ApiError::new("invalid_catalog", "invalid built-in commands"))?;
    for command in &mut commands {
        let row = command
            .as_object_mut()
            .ok_or_else(|| ApiError::new("invalid_catalog", "expected a command"))?;
        for key in ["handler", "registry", "governance", "sdkGuard", "legacyArityError"] {
            row.remove(key);
        }
    }
    Ok(json!({"scope":"management","requiresRoot":true,"count":commands.len(),"commands":commands}))
}

pub fn list_modules(r: &Registry) -> Reply {
    Ok(modules_snapshot(r))
}

pub fn get_module(r: &Registry, module: &str) -> Reply {
    let record = r
        .module(module)
        .ok_or_else(|| ApiError::new("module_not_found", format!("module not found: {module}")))?;
    serde_json::to_value(record).map_err(|e| ApiError::new("serialize_failed", e.to_string()))
}

pub fn list_groups(r: &Registry) -> Reply {
    Ok(groups_snapshot(r))
}

pub fn menu(r: &Registry, group: &str, page: Option<&str>) -> Reply {
    chiribana_menu::get(r, group, page.unwrap_or_default())
}

pub fn module_status(r: &Registry, module: &str) -> Reply {
    chiribana_core::provider::call_module_capability(r, module, "status", "get", &[])
}

pub fn list_hooks(r: &Registry) -> Reply {
    Ok(chiribana_core::hooks::list(r))
}

pub fn get_group(r: &Registry, group: &str) -> Reply {
    let record = r
        .group(group)
        .ok_or_else(|| ApiError::new("group_not_found", format!("group not found: {group}")))?;
    serde_json::to_value(record).map_err(|e| ApiError::new("serialize_failed", e.to_string()))
}

pub fn list_services(r: &Registry) -> Reply {
    Ok(services::list(r))
}

pub fn get_service(r: &Registry, module: &str) -> Reply {
    services::call(r, module, "get")
}

// Only expose the original diagnostic fields. Availability never runs a probe.
pub fn provider_health(registry: &Registry, capability: Option<&str>) -> Reply {
    let candidates = match capability {
        Some(cap) => registry.candidates(cap),
        None => registry.all_candidates(),
    };
    let mut providers = Vec::new();
    for candidate in candidates {
        providers.push(json!({
            "module": candidate.module,
            "capability": candidate.capability,
            "available": candidate.available,
            "moduleOnly":candidate.module_only,
            "queries":candidate.queries,
            "tasks":candidate.tasks,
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
    Ok(json!({"providers": providers, "count": providers.len()}))
}

pub fn config_commit(r: &Registry, module: &str, snapshot: Value, changes: Value) -> Reply {
    chiribana_config::commit(r, module, &snapshot, changes)
}
pub fn config_validate(r: &Registry, module: &str, changes: Value) -> Reply {
    chiribana_config::validate(r, module, &changes)
}
pub fn task_start(r: &Registry, module: &str, capability: &str, method: &str) -> Reply {
    tasks::start(
        r,
        tasks::Job::Provider {
            module: module.into(),
            capability: capability.into(),
            method: method.into(),
        },
    )
}
pub fn tasks_list() -> Reply {
    tasks::inspect(None)
}
pub fn task_get(id: u64) -> Reply {
    tasks::inspect(Some(id))
}
pub fn event_queue(since: u64, event: &str, status: Option<&str>) -> Reply {
    core_events::filtered(since, (event != "*").then_some(event), status)
}
pub fn event_subscriptions(r: &Registry) -> Reply {
    Ok(core_events::subscriptions(r))
}
pub fn dead_events(event: Option<&str>) -> Reply {
    core_events::filtered(0, event, Some("dead"))
}

pub fn versions_resolve(r: &Registry, capability: &str, method: &str, range: &str) -> Reply {
    governance::resolve(r, capability, method, range, caller_id().as_deref())
}
pub fn storage_info(r: &Registry, module: &str) -> Reply {
    storage::inspect(r, module, None)
}
pub fn storage_get(r: &Registry, module: &str, key: &str) -> Reply {
    storage::inspect(r, module, Some(key))
}
pub fn storage_put(
    r: &Registry,
    module: &str,
    key: &str,
    value: Value,
    revision: Option<u64>,
) -> Reply {
    storage::write(r, module, key, Some(value), revision)
}
pub fn storage_remove(r: &Registry, module: &str, key: &str, revision: Option<u64>) -> Reply {
    storage::write(r, module, key, None, revision)
}
pub fn log_query(r: &Registry, module: &str, minimum: &str, since: u64, limit: usize) -> Reply {
    chiribana_logs::query(r, module, minimum, since, limit, false)
}
pub fn log_export(r: &Registry, module: &str, minimum: &str, since: u64, limit: usize) -> Reply {
    chiribana_logs::query(r, module, minimum, since, limit, true)
}
pub fn apply_backup(
    r: &Registry,
    module: &str,
    archive: &str,
    snapshot: Value,
    keys: &[String],
) -> Reply {
    chiribana_backup::apply(r, module, archive, &snapshot, keys)
}
pub fn dashboard_snapshot(r: &Registry) -> Reply {
    let dir = api_dir();
    Ok(json!({"modules.list":modules_snapshot(r),"groups.list":groups_snapshot(r),
        "system.info":system::info(&dir),"zygisk.status":zygisk::status(&dir),"zygisk.plan":zygisk::plan(r,None)}))
}

pub fn dashboard_runtime() -> Reply {
    let mut out = json!({});
    let registry = load_registry();
    let (tasks, counts) = match tasks::list_with_summary() {
        Ok((list, counts)) => (Ok(list), Ok(counts)),
        Err(e) => (Err(e.clone()), Err(e)),
    };
    let events = core_events::summary();
    for (name, result) in [
        (
            "diagnostics.summary",
            registry
                .as_ref()
                .map(|r| diagnostics::from_snapshot(r, &events, counts))
                .map_err(Clone::clone),
        ),
        ("services.list", registry.as_ref().map(services::list).map_err(Clone::clone)),
        ("tasks.list", tasks),
        ("events.summary", events),
        ("metrics.summary", metrics::report(false)),
        ("scheduler.list", scheduler::list()),
    ] {
        out[name] = match result {
            Ok(data) => json!({"data":data}),
            Err(e) => json!({"error":e}),
        };
    }
    Ok(out)
}

pub fn diagnostics(r: &Registry) -> Reply {
    Ok(diagnostics::summary(r))
}
pub fn service_plan(r: &Registry, module: Option<&str>) -> Reply {
    Ok(services::plan(r, module))
}
pub fn metrics_summary() -> Reply {
    metrics::report(false)
}
pub fn metrics_trend() -> Reply {
    metrics::report(true)
}
pub fn metrics_enable() -> Reply {
    metrics::configure(Some(true))
}
pub fn metrics_disable() -> Reply {
    metrics::configure(Some(false))
}
pub fn metrics_clear() -> Reply {
    metrics::configure(None)
}
pub fn scheduler_pause(id: u64) -> Reply {
    scheduler::manage(id, "pause")
}
pub fn scheduler_resume(id: u64) -> Reply {
    scheduler::manage(id, "resume")
}
pub fn scheduler_remove(id: u64) -> Reply {
    scheduler::manage(id, "remove")
}
pub fn scheduler_tick() -> Reply {
    scheduler::tick(load_registry)
}

pub fn scheduler_run(seconds: u64) -> Reply {
    use std::time::{Duration, Instant};
    if !(1..=300).contains(&seconds) {
        return Err(ApiError::new("invalid_arguments", "expected 1..300 seconds"));
    }
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut started = Vec::new();
    loop {
        let mut result = scheduler::tick(load_registry)?;
        if let Some(items) = result["started"].as_array_mut() {
            started.append(items);
        }
        if Instant::now() >= until {
            result["started"] = json!(started);
            return Ok(result);
        }
        std::thread::sleep(
            until.saturating_duration_since(Instant::now()).min(Duration::from_secs(1)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_table::find;
    use std::collections::BTreeSet;

    #[test]
    fn catalog_and_generated_dispatch_agree() {
        let catalog = catalog().unwrap();
        let rows = catalog["commands"].as_array().unwrap();
        assert_eq!(catalog["count"], rows.len());
        assert_eq!(catalog["requiresRoot"], true);
        let mut names = BTreeSet::new();
        for row in rows {
            let key = row["command"].as_str().unwrap();
            assert!(names.insert(key));
            assert!(row.get("registry").is_none() && row.get("handler").is_none());
            let command = find(key).unwrap();
            let args = row["args"].as_array().unwrap();
            let required = args
                .iter()
                .filter(|a| {
                    a["type"] != "rest" && a["optional"] != true && a.get("default").is_none()
                })
                .count();
            assert!(row.get("sdkGuard").is_none() && row.get("legacyArityError").is_none());
            if let Some(aliases) = row["aliases"].as_array() {
                for alias in aliases {
                    let name = alias.as_str().unwrap();
                    assert!(names.insert(name));
                    let other = find(name).unwrap();
                    assert_eq!((command.min, command.max), (other.min, other.max));
                }
            }
            let tail =
                row["legacyExtra"] == true || args.last().is_some_and(|a| a["type"] == "rest");
            for len in 0..=args.len() + 2 {
                let check = command.validate_count(len);
                assert_eq!(
                    check.is_ok(),
                    len >= required && (tail || len <= args.len()),
                    "{key} arity {len}"
                );
                if let Err(e) = check {
                    assert_eq!(e.code, "invalid_arguments");
                }
            }
        }
        assert!(find("commands.unknown").is_none());
        assert!(find("provider.call").is_none());
    }

    #[test]
    fn discovery_preserves_error_messages_and_access_checks() {
        for (key, n, expected) in [
            ("modules.get", 0, "module id is required"),
            ("groups.get", 0, "group id is required"),
            ("services.get", 0, "expected one module id"),
            ("services.get", 2, "expected one module id"),
            ("menu.get", 0, "group id is required"),
            ("apps.list", 0, "module id is required"),
            ("apps.detail", 0, "module id is required"),
            ("apps.detail", 1, "package is required"),
            ("status.get", 0, "module id is required"),
            ("logs.read", 0, "module id is required"),
            ("backup.export", 0, "module id is required"),
            ("update.check", 0, "module id is required"),
        ] {
            let cmd = find(key).unwrap();
            let err = cmd.validate_count(n).unwrap_err();
            assert_eq!(err.code, "invalid_arguments");
            assert_eq!(err.message, expected);
            let mut args = vec![key.to_string()];
            args.resize(n + 1, "test".into());
            let err = cmd.execute(&args).unwrap_err();
            if system::is_root() {
                assert_eq!(err.message, expected);
            } else {
                assert_eq!(err.code, "permission_denied");
            }
        }
        for name in ["tasks.worker", "tasks.progress", "system.info", "services.health"] {
            assert!(find(name).is_none());
        }
    }

    #[test]
    fn invalid_numbers_and_json_are_not_forwarded() {
        for value in ["-1", "1.5", "", "18446744073709551616"] {
            assert_eq!(crate::number::<u64>(value).unwrap_err().code, "invalid_arguments");
        }
        assert_eq!(crate::parse_json("null").unwrap(), Value::Null);
        assert_eq!(crate::parse_json("{").unwrap_err().code, "invalid_arguments");
    }

    #[test]
    fn management_gate_precedes_parsing() {
        let result = crate::run(vec!["commands.list".into(), "unexpected".into()]);
        let expected = if system::is_root() { "invalid_arguments" } else { "permission_denied" };
        assert_eq!(result.unwrap_err().code, expected);
    }
}
