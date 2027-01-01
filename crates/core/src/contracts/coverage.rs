//! Static inventory. Catalog membership implies neither routing access nor ABI equivalence.
use super::{ApiError, Definition, Registry};
use crate::{governance, groups};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    full: usize,
    result_only: usize,
    missing: usize,
}

#[derive(Default, Serialize)]
struct Versions {
    canonical: usize,
    shorthand: usize,
    missing: usize,
    invalid: usize,
}

impl Versions {
    fn classify(&mut self, raw: &str) -> (&'static str, Option<String>) {
        let Some(parsed) = governance::version(raw) else {
            return if raw.is_empty() {
                self.missing += 1;
                ("missing", None)
            } else {
                self.invalid += 1;
                ("invalid", None)
            };
        };
        let normalized = parsed.to_string();
        let kind = if normalized == raw {
            self.canonical += 1;
            "canonical"
        } else {
            self.shorthand += 1;
            "shorthand"
        };
        (kind, Some(normalized))
    }
}

/// Count explicit methods against one built-in catalog without loading any provider code.
/// A wildcard has no enumerable method count and is reported separately.
pub fn coverage(registry: &Registry, domain: &str) -> Result<Value, ApiError> {
    let catalog = groups::builtin_catalogs()?
        .into_iter()
        .find(|catalog| catalog.domain == domain)
        .ok_or_else(|| ApiError::new("capability_domain_unknown", "unknown audit domain"))?;
    let mut keys = BTreeSet::new();
    for cap in &catalog.capabilities {
        for method in &cap.methods {
            if !keys.insert((&cap.id, method)) {
                return Err(ApiError::new("invalid_inventory", "duplicate catalog method"));
            }
        }
    }
    let mut providers = BTreeMap::new();
    let mut excluded = BTreeSet::new();
    for module in registry.modules() {
        if !module.valid {
            excluded.insert(&module.id);
            continue;
        }
        for (cap, provider) in &module.provides {
            providers.insert((&module.id, cap), provider);
        }
    }
    let mut versions = Versions::default();
    let mut catalog_versions = Versions::default();
    let mut inside = Counts::default();
    let mut outside = Counts::default();
    let mut wildcards = 0;
    let mut rows = Vec::new();
    for ((module, cap), provider) in providers {
        let (state, normalized) = versions.classify(&provider.version);
        let mut methods = BTreeMap::new();
        let mut in_catalog = false;
        for method in &provider.methods {
            let listed = keys.contains(&(cap, method));
            in_catalog |= listed;
            let counts = if listed { &mut inside } else { &mut outside };
            let definition = provider.contract(method);
            let contract = definition.map(Definition::resolve).transpose()?;
            let mode = match contract {
                None => {
                    counts.missing += 1;
                    "missing"
                }
                Some(c) if c.result_only => {
                    counts.result_only += 1;
                    "resultOnly"
                }
                Some(_) => {
                    counts.full += 1;
                    "full"
                }
            };
            let source = definition.map(|_| {
                if provider.contracts.contains_key(method) {
                    "contracts"
                } else {
                    "extendedContracts"
                }
            });
            let item = json!({"listed":listed, "mode":mode, "source":source,
                              "deprecated":contract.is_some_and(|c| c.deprecated)});
            if methods.insert(method, item).is_some() {
                return Err(ApiError::new(
                    "invalid_inventory",
                    format!("duplicate method in {module}/{cap}/{method}"),
                ));
            }
        }
        if in_catalog {
            catalog_versions.classify(&provider.version);
        }
        wildcards += usize::from(methods.is_empty());
        rows.push(json!({"module":module,"capability":cap,"moduleOnly":provider.module_only,
            "version":provider.version,"versionState":state,"normalizedVersion":normalized,
            "wildcard":methods.is_empty(),"methods":methods}));
    }
    Ok(json!({"format":1,"domain":domain,"catalogMethods":keys.len(),
        "listed":inside,"outside":outside,"versions":versions,"listedVersions":catalog_versions,
        "wildcards":wildcards,"excludedModules":excluded,"providers":rows}))
}
