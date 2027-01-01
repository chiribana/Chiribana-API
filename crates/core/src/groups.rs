use crate::contract::ApiError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Group {
    pub api: u32,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub order: i64,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityInfo {
    pub id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub authority: String,
    #[serde(default)]
    pub methods: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityCatalog {
    pub api: u32,
    pub domain: String,
    pub capabilities: Vec<CapabilityInfo>,
}

include!(concat!(env!("OUT_DIR"), "/spec.rs"));

pub fn builtin_groups() -> Result<Vec<Group>, ApiError> {
    let mut groups = GROUPS
        .iter()
        .map(|text| serde_json::from_str::<Group>(text))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| ApiError::new("group_invalid", e.to_string()))?;
    groups.sort_by_key(|g| g.order);
    Ok(groups)
}

pub fn builtin_catalogs() -> Result<Vec<CapabilityCatalog>, ApiError> {
    CATALOGS
        .iter()
        .map(|text| serde_json::from_str(text))
        .collect::<Result<_, _>>()
        .map_err(|e| ApiError::new("capability_invalid", e.to_string()))
}

// Keep the v1 no-argument default in spec, independent of file order.
pub const DEFAULT_DOMAIN: &str = include_str!("../../../spec/default-domain");

pub fn builtin_capabilities() -> Result<CapabilityCatalog, ApiError> {
    builtin_catalogs()?
        .into_iter()
        .find(|c| c.domain == DEFAULT_DOMAIN.trim())
        .ok_or_else(|| ApiError::new("capability_domain_unknown", "missing default domain"))
}

pub fn group_map(groups: &[Group]) -> HashMap<String, Group> {
    groups.iter().map(|group| (group.id.clone(), group.clone())).collect()
}

pub fn expand_group_capabilities(
    groups: &[String],
    definitions: &HashMap<String, Group>,
) -> (Vec<String>, Vec<String>) {
    let mut capabilities = Vec::new();
    let mut warnings = Vec::new();
    for group_id in groups {
        if let Some(group) = definitions.get(group_id) {
            capabilities.extend(group.capabilities.iter().cloned());
        } else {
            warnings.push(format!("unknown group: {group_id}"));
        }
    }
    capabilities.sort();
    capabilities.dedup();
    (capabilities, warnings)
}

pub fn add_unique(target: &mut Vec<String>, values: &[String]) {
    let mut known: HashSet<String> = target.iter().cloned().collect();
    for value in values {
        if known.insert(value.clone()) {
            target.push(value.clone());
        }
    }
}
