//! Passive report. Never contact providers or include task results, event bodies or setting values.
use chiribana_core::{contract::ApiError, events, registry::Registry, services, tasks, zygisk};
use serde_json::{json, Value};

pub fn summary(r: &Registry) -> Value {
    from_snapshot(r, &events::summary(), tasks::summary())
}

pub fn from_snapshot(
    r: &Registry,
    events: &Result<Value, ApiError>,
    tasks: Result<Value, ApiError>,
) -> Value {
    let mut issues = Vec::new();

    for m in r.modules() {
        if !m.valid {
            issues.push(json!({"code":"module_invalid","module":m.id}));
            continue;
        }

        if m.provides.contains_key("settings") {
            match chiribana_config::needs_recovery(r, &m.id) {
                Ok(false) => {}
                Ok(true) => issues.push(json!({"code":"recovery_required","module":m.id})),
                Err(e) => issues.push(json!({"code":e.code,"component":"config","module":m.id})),
            }
        }
    }
    let candidates = r.all_candidates();
    let provider_count = candidates.len();
    for candidate in candidates {
        if !candidate.available {
            issues.push(json!({"code":"entry_unavailable","module":candidate.module,"capability":candidate.capability}));
        }
    }
    let plan = services::plan(r, None);
    if plan["valid"] != true {
        issues.push(json!({"code":"service_dependency_failed"}));
    }
    let conflicts = zygisk::plan(r, None)["conflictCount"].as_u64().unwrap_or_default();
    if conflicts > 0 {
        issues.push(json!({"code":"zygisk_conflict","count":conflicts}));
    }
    let events = match events {
        Ok(v) => {
            if v["counts"]["dead"] != 0 {
                issues.push(json!({"code":"event_dead_letters"}));
            }
            v["counts"].clone()
        }
        Err(e) => {
            issues.push(json!({"code":e.code,"component":"events"}));
            Value::Null
        }
    };
    let tasks = tasks.unwrap_or_else(|e| {
        issues.push(json!({"code":e.code,"component":"tasks"}));
        Value::Null
    });
    json!({"modules":r.modules().len(),"providers":provider_count,"servicePlan":plan,
        "tasks":tasks,"events":events,"conflictCount":conflicts,"issues":issues})
}
