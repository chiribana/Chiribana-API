//! Manifest-level capability dependencies. Resolve OR alternatives using a work queue.
//! A working entry and unambiguous method selection are checked separately at call time.
use crate::{
    contract::ApiError,
    governance,
    registry::{ModuleRecord, Registry},
};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone)]
struct Edge {
    from: usize,
    capability: String,
    optional: bool,
    candidates: Vec<usize>,
    witness: Option<usize>,
    reason: &'static str,
}
#[derive(Debug, Clone, Default)]
pub struct Graph {
    edges: Vec<Edge>,
    order: Vec<usize>,
    cycles: Vec<Vec<usize>>,
}

pub(crate) fn build(modules: &mut [ModuleRecord]) -> Result<Graph, ApiError> {
    let mut graph = Graph::default();
    let mut providers: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, m) in modules.iter().enumerate().filter(|(_, m)| m.valid) {
        for (cap, p) in &m.provides {
            if !p.module_only {
                providers.entry(cap).or_default().push(i);
            }
        }
    }
    let mut waiting = vec![0usize; modules.len()];
    let mut reverse = vec![vec![]; modules.len()];
    let mut queue = VecDeque::new();
    for (i, m) in modules.iter().enumerate().filter(|(_, m)| m.valid) {
        for (caps, optional) in [(&m.requires, false), (&m.optional_requires, true)] {
            for cap in caps {
                let rule = governance::import(m, cap);
                let req = rule
                    .and_then(|v| v.version.as_deref())
                    .map(governance::requirement)
                    .transpose()?;
                let mut candidates = Vec::new();
                let mut reason = "dependency_missing";
                if let Some(ids) = providers.get(cap.as_str()) {
                    reason = "dependency_denied";
                    for &id in ids {
                        let p = &modules[id].provides[cap];
                        if !governance::permits(p.allowed_callers.as_deref(), Some(&m.id)) {
                            continue;
                        }
                        if !governance::supports(&p.methods, rule) {
                            if reason == "dependency_denied" {
                                reason = "dependency_method_missing";
                            }
                            continue;
                        }
                        if !governance::matches_version(&p.version, req.as_ref()) {
                            reason = "dependency_version_mismatch";
                            continue;
                        }
                        candidates.push(id);
                        reverse[id].push(graph.edges.len());
                    }
                }
                if !candidates.is_empty() {
                    reason = "dependency_blocked";
                }
                graph.edges.push(Edge {
                    from: i,
                    capability: cap.clone(),
                    optional,
                    candidates,
                    witness: None,
                    reason,
                });
                if !optional {
                    waiting[i] += 1;
                }
            }
        }
        if waiting[i] == 0 {
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        graph.order.push(i);
        for &idx in &reverse[i] {
            let e = &mut graph.edges[idx];
            if e.witness.is_some() {
                continue;
            }
            e.witness = Some(i);
            if !e.optional {
                waiting[e.from] -= 1;
                if waiting[e.from] == 0 {
                    queue.push_back(e.from);
                }
            }
        }
    }
    let mut unresolved = vec![vec![]; modules.len()];
    for e in graph.edges.iter().filter(|e| e.witness.is_none()) {
        let m = &mut modules[e.from];
        if e.optional {
            m.warnings.push(format!("optional_{}: {}", e.reason, e.capability));
        } else {
            m.valid = false;
            m.errors.push(format!("{}: {}", e.reason, e.capability));
            unresolved[e.from].extend(&e.candidates);
        }
    }
    graph.cycles = cycles(&unresolved);
    for path in &graph.cycles {
        for &i in &path[1..] {
            if !modules[i].errors.iter().any(|e| e == "dependency_cycle") {
                modules[i].errors.push("dependency_cycle".into());
            }
        }
    }
    Ok(graph)
}

// Iterative DFS. Keep one closed example per back edge, with bounded output.
fn cycles(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut color = vec![0; edges.len()];
    let mut out = Vec::new();
    for root in 0..edges.len() {
        if color[root] != 0 || edges[root].is_empty() {
            continue;
        }
        let mut path = vec![];
        let mut stack = vec![(root, false)];
        while let Some((id, exit)) = stack.pop() {
            if exit {
                color[id] = 2;
                path.pop();
                continue;
            }
            if color[id] == 2 {
                continue;
            }
            if color[id] == 1 {
                let start = path.iter().position(|v| *v == id).unwrap_or_default();
                let mut cycle = path[start..].to_vec();
                cycle.push(id);
                out.push(cycle);
                if out.len() == 64 {
                    return out;
                }
                continue;
            }
            color[id] = 1;
            path.push(id);
            stack.push((id, true));
            stack.extend(edges[id].iter().rev().map(|&v| (v, false)));
        }
    }
    out
}
pub fn report(r: &Registry) -> Result<Value, ApiError> {
    let graph = &r.dependencies;
    let id = |i: usize| r.modules[i].id.as_str();
    let names = |items: &[usize]| items.iter().map(|&i| id(i)).collect::<Vec<_>>();
    let blocked: Vec<_> = r
        .modules
        .iter()
        .filter(|m| !m.valid)
        .map(|m| json!({"module":m.id,"errors":m.errors}))
        .collect();
    let edges: Vec<_> = graph
        .edges
        .iter()
        .map(|edge| {
            let m = &r.modules[edge.from];
            json!({"module":m.id,"capability":edge.capability,"optional":edge.optional,
            "requirement":governance::import(m,&edge.capability),
            "candidates":names(&edge.candidates),"satisfiedBy":edge.witness.map(id),
            "issue":edge.witness.is_none().then_some(edge.reason)})
        })
        .collect();
    let cycles: Vec<_> = graph.cycles.iter().map(|c| names(c)).collect();
    Ok(
        json!({"valid":blocked.is_empty(),"order":names(&graph.order),"blocked":blocked,"cycles":cycles,"edges":edges}),
    )
}
