//! Manifest-backed services. Probes report transport reachability separately from health.
use crate::{
    contract::ApiError,
    provider::call_module_capability,
    registry::{ModuleRecord, Registry},
    state,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

const ACTIONS: [&str; 4] = ["start", "stop", "restart", "reload"];

fn probe(module: &ModuleRecord) -> Option<(&'static str, &'static str)> {
    [("service", "health"), ("status", "get")].into_iter().find(|(cap, method)| {
        module.provides.get(*cap).is_some_and(|p| p.queries.iter().any(|s| s == method))
    })
}

fn describe(m: &ModuleRecord) -> Option<Value> {
    let service = m.provides.get("service");
    let query = probe(m);
    if service.is_none() && query.is_none() {
        return None;
    }
    let actions: Vec<_> = ACTIONS
        .into_iter()
        .filter(|a| service.is_some_and(|p| p.methods.iter().any(|v| v == a)))
        .collect();
    Some(json!({"module":m.id,"name":m.name,"valid":m.valid,
        "probe":query.map(|(cap,method)|json!({"capability":cap,"method":method})),
        "actions":actions,"version":m.version,"dependsOn":dependencies(m)}))
}

fn dependencies(m: &ModuleRecord) -> &[String] {
    m.provides.get("service").map_or(&[], |p| p.depends_on.as_slice())
}

fn registered(m: &ModuleRecord) -> bool {
    m.provides.contains_key("service") || probe(m).is_some()
}

/// An explicit stack avoids recursion on deep manifests. Order contains only
/// nodes whose entire dependency chain is valid. This never invokes providers.
pub fn plan(registry: &Registry, target: Option<&str>) -> Value {
    let modules: BTreeMap<_, _> = registry.modules().iter().map(|m| (m.id.as_str(), m)).collect();
    let roots: Vec<_> = match target {
        Some(id) => vec![id],
        None => modules.values().filter(|m| registered(m)).map(|m| m.id.as_str()).collect(),
    };
    let mut order = Vec::new();
    let mut issues = Vec::new();
    let mut blocked = BTreeSet::new();
    let mut done = BTreeSet::new();
    let mut visiting = BTreeSet::new();
    let mut path = Vec::new();
    for root in roots {
        let mut stack = vec![(root, false)];
        while let Some((id, exit)) = stack.pop() {
            if exit {
                visiting.remove(id);
                path.pop();
                done.insert(id);
                if dependencies(modules[id]).iter().any(|dep| blocked.contains(dep.as_str())) {
                    blocked.insert(id);
                } else {
                    order.push(id);
                }
                continue;
            }
            if done.contains(id) {
                continue;
            }
            if !visiting.insert(id) {
                let start = path.iter().position(|v| *v == id).unwrap_or_default();
                let mut cycle = path[start..].to_vec();
                cycle.push(id);
                issues.push(json!({"code":"cycle","module":id,"path":cycle}));
                blocked.insert(id);
                continue;
            }
            let failure = match modules.get(id) {
                None => Some("missing"),
                Some(m) if !m.valid => Some("invalid"),
                Some(m) if !registered(m) => Some("not_service"),
                _ => None,
            };
            if let Some(code) = failure {
                issues.push(json!({"code":code,"module":id,"requiredBy":path.last()}));
                blocked.insert(id);
                visiting.remove(id);
                done.insert(id);
                continue;
            }
            path.push(id);
            stack.push((id, true));
            for dep in dependencies(modules[id]).iter().rev() {
                stack.push((dep, false));
            }
        }
    }
    json!({"valid":issues.is_empty(),"target":target,"order":order,"blocked":blocked,"issues":issues})
}

pub fn list(registry: &Registry) -> Value {
    let services: Vec<_> = registry.modules().iter().filter_map(describe).collect();
    json!({"services":services})
}

pub fn call(registry: &Registry, id: &str, action: &str) -> Result<Value, ApiError> {
    let m = registry.module(id).ok_or_else(|| ApiError::new("module_not_found", id))?;
    let info = describe(m).ok_or_else(|| ApiError::new("service_not_found", id))?;
    if action == "get" {
        return Ok(info);
    }
    if !m.valid {
        return Err(ApiError::new("module_invalid", id));
    }
    if action == "health" {
        let (cap, method) = probe(m)
            .ok_or_else(|| ApiError::new("probe_unavailable", "no declared health query"))?;
        let start = Instant::now();
        let reply = call_module_capability(registry, id, cap, method, &[]);
        let elapsed = start.elapsed().as_millis();
        return Ok(match reply {
            Ok(body) => {
                json!({"module":id,"reachable":true,"healthy":body["data"]["healthy"].as_bool(),
                "elapsedMs":elapsed,"data":body["data"]})
            }
            Err(error) => {
                json!({"module":id,"reachable":false,"healthy":null,"elapsedMs":elapsed,"error":error})
            }
        });
    }
    if !ACTIONS.contains(&action)
        || !m.provides.get("service").is_some_and(|p| p.methods.iter().any(|v| v == action))
    {
        return Err(ApiError::new("method_not_allowed", "service action is not declared"));
    }
    if action != "stop" && !dependencies(m).is_empty() && plan(registry, Some(id))["valid"] != true
    {
        return Err(ApiError::new(
            "service_dependency_failed",
            "inspect services.plan before activation",
        ));
    }
    let _guard =
        state::lock(&state::dir().join(format!("service-{id}.lock")), Some("service_busy"))?;
    call_module_capability(registry, id, "service", action, &[])
}
