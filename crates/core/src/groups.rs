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

const TEE_GROUP_JSON: &str = include_str!("../../../spec/groups/tee.json");
const HIDE_GROUP_JSON: &str = include_str!("../../../spec/groups/hide.json");
const STORAGE_GROUP_JSON: &str = include_str!("../../../spec/groups/storage.json");
const TEE_CAPABILITIES_JSON: &str = include_str!("../../../spec/capabilities.tee.json");
const HMA_CAPABILITIES_JSON: &str = include_str!("../../../spec/capabilities.hma.json");

pub fn builtin_groups() -> Result<Vec<Group>, ApiError> {
    let tee: Group = serde_json::from_str(TEE_GROUP_JSON)
        .map_err(|error| ApiError::new("group_invalid", error.to_string()))?;
    let hide: Group = serde_json::from_str(HIDE_GROUP_JSON)
        .map_err(|error| ApiError::new("group_invalid", error.to_string()))?;
    let storage: Group = serde_json::from_str(STORAGE_GROUP_JSON)
        .map_err(|error| ApiError::new("group_invalid", error.to_string()))?;
    Ok(vec![hide, storage, tee])
}

pub fn builtin_capabilities_for(domain: &str) -> Result<CapabilityCatalog, ApiError> {
    let text = match domain {
        "tee" => TEE_CAPABILITIES_JSON,
        "hma" => HMA_CAPABILITIES_JSON,
        _ => {
            return Err(ApiError::new(
                "capability_domain_unknown",
                format!("unknown capability domain: {domain}"),
            ));
        }
    };
    serde_json::from_str(text)
        .map_err(|error| ApiError::new("capability_invalid", error.to_string()))
}

pub fn builtin_capabilities() -> Result<CapabilityCatalog, ApiError> {
    builtin_capabilities_for("tee")
}

pub fn group_map(groups: &[Group]) -> HashMap<String, Group> {
    groups
        .iter()
        .map(|group| (group.id.clone(), group.clone()))
        .collect()
}

pub fn expand_group_capabilities(groups: &[String], definitions: &HashMap<String, Group>) -> (Vec<String>, Vec<String>) {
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
