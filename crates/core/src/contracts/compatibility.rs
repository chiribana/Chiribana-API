//! Compare a previous governance.report with live declarations. Never invoke providers.
use super::{ApiError, Kind, Method, Registry, Shape};
use crate::governance::{self, version};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Report {
    permissions: Permissions,
    contracts: Coverage,
}
#[derive(Deserialize)]
struct Permissions {
    modules: Vec<Module>,
}
#[derive(Deserialize)]
struct Module {
    module: String,
    valid: bool,
    providers: BTreeMap<String, Endpoint>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Endpoint {
    methods: Vec<String>,
    // Earlier reports recorded versions only in the resolved contract rows.
    version: Option<String>,
    #[serde(skip)]
    definitions: BTreeMap<String, Method>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Coverage {
    declared_methods: usize,
    covered: usize,
    contracts: Vec<Row>,
}
#[derive(Deserialize)]
struct Row {
    module: String,
    capability: String,
    method: String,
    version: String,
    contract: Method,
}

type Key = (String, String);
#[derive(Default)]
struct Index {
    providers: BTreeMap<Key, Endpoint>,
    invalid: BTreeSet<String>,
}

fn invalid() -> ApiError {
    ApiError::new("invalid_baseline", "expected a consistent governance.report data object")
}

impl Report {
    fn index(self) -> Result<Index, ApiError> {
        let mut index = Index::default();
        let mut modules = BTreeSet::new();
        let mut declared = 0;
        for m in self.permissions.modules {
            if m.module.is_empty() || !modules.insert(m.module.clone()) {
                return Err(invalid());
            }
            if !m.valid {
                index.invalid.insert(m.module);
                continue;
            }
            for (cap, p) in m.providers {
                if cap.is_empty()
                    || p.methods.iter().any(String::is_empty)
                    || p.methods.iter().collect::<BTreeSet<_>>().len() != p.methods.len()
                {
                    return Err(invalid());
                }
                declared += p.methods.len();
                index.providers.insert((m.module.clone(), cap), p);
            }
        }
        let c = self.contracts;
        if declared != c.declared_methods || c.covered != c.contracts.len() {
            return Err(invalid());
        }
        for row in c.contracts {
            let p = index.providers.get_mut(&(row.module, row.capability)).ok_or_else(invalid)?;
            if !p.methods.contains(&row.method)
                || !row.contract.valid(false)
                || p.version.as_ref().is_some_and(|v| v != &row.version)
                || p.definitions.insert(row.method, row.contract).is_some()
            {
                return Err(invalid());
            }
            p.version = Some(row.version);
        }
        Ok(index)
    }
}

// Input: all old calls must still be accepted. Output: every new result must
// meet the guarantees old clients relied on. Extra object fields are allowed.
fn includes(wide: &Shape, narrow: &Shape) -> bool {
    match (wide, narrow) {
        (Shape::Scalar(Kind::Number), Shape::Scalar(Kind::Integer))
        | (Shape::Scalar(Kind::Object), Shape::Fields(_)) => true,
        (Shape::Fields(a), Shape::Fields(b)) => {
            a.iter().all(|(k, s)| b.get(k).is_some_and(|v| includes(s, v)))
        }
        _ => wide == narrow,
    }
}

impl Method {
    fn parameter(&self, i: usize) -> Option<&Shape> {
        self.args.iter().chain(&self.optional_args).nth(i).or(self.rest.as_ref())
    }

    fn result_shape(&self) -> Shape {
        if self.required.is_empty() {
            Shape::Scalar(self.result)
        } else {
            Shape::Fields(self.required.clone())
        }
    }

    fn narrowing(&self, new: &Method) -> Option<&'static str> {
        if new.result_only {
            return None;
        }
        if self.result_only {
            return Some("arguments_restricted");
        }
        if new.args.len() > self.args.len() {
            return Some("required_argument_added");
        }
        if new.max_args() < self.max_args() {
            return Some("argument_limit_reduced");
        }
        for i in 0..self.max_args() {
            if let (Some(a), Some(b)) = (self.parameter(i), new.parameter(i)) {
                // A top-level string argument accepts the raw transport text.
                if !matches!(b, Shape::Scalar(Kind::String)) && !includes(b, a) {
                    return Some("argument_type_narrowed");
                }
            }
        }
        None
    }
}

type Finding = (&'static str, &'static str);
fn compare_method(old: Option<&Method>, new: Option<&Method>) -> Vec<Finding> {
    let mut issues = Vec::new();
    match (old, new) {
        (Some(_), None) => issues.push(("breaking", "contract_removed")),
        (None, Some(_)) => issues.push(("review", "contract_added")),
        (Some(a), Some(b)) if a != b => {
            if let Some(reason) = a.narrowing(b) {
                issues.push(("breaking", reason))
            }
            if !includes(&a.result_shape(), &b.result_shape()) {
                issues.push(("breaking", "result_guarantee_lost"));
            }
            if !a.deprecated && b.deprecated {
                issues.push(("review", "deprecated"))
            }
            if !a.result_only && b.result_only {
                issues.push(("review", "input_validation_removed"))
            }
            if issues.is_empty() {
                issues.push(("compatible", "signature_changed"))
            }
        }
        _ => (),
    }
    issues
}

fn compare(old: Index, current: Index) -> Value {
    let mut changes = Vec::new();
    let mut unknown_versions = 0;
    for id in old.invalid.union(&current.invalid) {
        changes.push(json!({"module":id,"capability":null,"method":null,"severity":"review","code":"invalid_module"}));
    }
    let keys: BTreeSet<_> = old.providers.keys().chain(current.providers.keys()).collect();
    for key in keys {
        if current.invalid.contains(&key.0) || old.invalid.contains(&key.0) {
            continue;
        }
        let a = old.providers.get(key);
        let b = current.providers.get(key);
        let before = a.and_then(|p| p.version.as_deref());
        let after = b.and_then(|p| p.version.as_deref());
        let previous = before.and_then(version);
        let next = after.and_then(version);
        let major = previous.as_ref().zip(next.as_ref()).map(|(x, y)| y.major > x.major);
        let mut emit = |method: Option<&str>, severity: &str, code: &str| {
            changes.push(json!({"module":key.0,"capability":key.1,"method":method,
                "severity":severity,"code":code,"beforeVersion":before,"afterVersion":after,
                "majorIncreased":major}));
        };
        let (Some(a), Some(b)) = (a, b) else {
            if a.is_some() {
                emit(None, "breaking", "provider_removed")
            } else {
                emit(None, "compatible", "provider_added")
            }
            continue;
        };
        if before.is_none() {
            unknown_versions += 1
        }
        match (previous, next) {
            (Some(x), Some(y)) if y.cmp_precedence(&x).is_lt() => {
                emit(None, "review", "version_rollback")
            }
            (Some(_), None) => emit(None, "breaking", "version_lost"),
            (Some(x), Some(y)) if x != y => emit(
                None,
                if x.major != y.major { "review" } else { "compatible" },
                "version_changed",
            ),
            (None, Some(_)) if before.is_some() => emit(None, "compatible", "version_declared"),
            _ => (),
        }
        if a.methods.is_empty() && !b.methods.is_empty() {
            emit(None, "breaking", "wildcard_restricted")
        }
        if !a.methods.is_empty() && b.methods.is_empty() {
            emit(None, "review", "wildcard_introduced")
        }
        let methods: BTreeSet<_> = a.methods.iter().chain(&b.methods).collect();
        for method in methods {
            if !b.methods.is_empty() && !b.methods.contains(method) {
                emit(Some(method), "breaking", "method_removed");
                continue;
            }
            if !a.methods.is_empty() && !a.methods.contains(method) {
                emit(Some(method), "compatible", "method_added");
                continue;
            }
            for (severity, code) in
                compare_method(a.definitions.get(method), b.definitions.get(method))
            {
                emit(Some(method), severity, code)
            }
        }
    }
    let count = |level: &str| changes.iter().filter(|v| v["severity"] == level).count();
    let breaking = count("breaking");
    let review = count("review");
    let compatible = count("compatible");
    let without_major = changes
        .iter()
        .filter(|v| v["severity"] == "breaking" && v["majorIncreased"] == false)
        .count();
    json!({"breaking":breaking,"review":review,"compatible":compatible,"withoutMajorIncrease":without_major,
        "unknownBaselineVersions":unknown_versions,"changes":changes})
}

pub fn diff(r: &Registry, baseline: &str) -> Result<Value, ApiError> {
    if baseline.len() > 65536 {
        return Err(ApiError::new("baseline_too_large", "baseline exceeds 64 KiB"));
    }
    let old = serde_json::from_str::<Report>(baseline).map_err(|_| invalid())?.index()?;
    let current = serde_json::from_value::<Report>(
        json!({"permissions":governance::audit(r)?,"contracts":super::list(r)?}),
    )
    .map_err(|_| ApiError::new("invalid_inventory", "could not read current declarations"))?
    .index()
    .map_err(|_| ApiError::new("invalid_inventory", "inconsistent current declarations"))?;
    Ok(compare(old, current))
}
