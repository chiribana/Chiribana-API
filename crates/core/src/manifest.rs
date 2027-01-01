use crate::contract::ApiError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub const FILE_NAME: &str = "chiribana.json";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub api: u32,
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub version_code: u64,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub optional_requires: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub hooks: Vec<HookDefinition>,
    #[serde(default)]
    pub provides: HashMap<String, Provider>,
    #[serde(default)]
    pub events: Events,
    #[serde(default)]
    pub capability_catalog: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HookDefinition {
    #[serde(default)]
    pub point: String,
    #[serde(default)]
    pub capability: String,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub priority: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub priority: i64,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub transport: Option<String>,
    #[serde(default)]
    pub classpath: Option<String>,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub binder_service: Option<String>,
    #[serde(default)]
    pub schema: Option<serde_json::Value>,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Events {
    #[serde(default)]
    pub emits: Vec<String>,
    #[serde(default)]
    pub listens: Vec<String>,
    #[serde(default)]
    pub priorities: HashMap<String, i64>,
}

pub fn read_module_manifest(module_dir: &Path) -> Result<Manifest, ApiError> {
    let root_path = module_dir.join(FILE_NAME);
    let path = if root_path.is_file() {
        root_path
    } else {
        let bin_path = module_dir.join("bin").join(FILE_NAME);
        if bin_path.is_file() {
            bin_path
        } else {
            root_path
        }
    };
    let text = fs::read_to_string(&path).map_err(|error| {
        ApiError::new(
            "manifest_missing",
            format!("cannot read {}: {error}", path.display()),
        )
    })?;
    let manifest: Manifest = serde_json::from_str(&text)
        .map_err(|error| ApiError::new("manifest_invalid", error.to_string()))?;
    validate(&manifest)?;
    Ok(manifest)
}

fn validate_id(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-' || c == '.')
}

fn validate_capability(value: &str) -> bool {
    if value.is_empty() || !value.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        return false;
    }
    value.chars().all(|c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-' || c == '.'
    })
}

pub fn validate(manifest: &Manifest) -> Result<(), ApiError> {
    if manifest.api != 1 {
        return Err(ApiError::new(
            "api_version_unsupported",
            format!("manifest api must be 1, got {}", manifest.api),
        ));
    }
    if !validate_id(&manifest.id) || manifest.id == "chiribana" {
        return Err(ApiError::new(
            "invalid_module_id",
            format!("invalid module id: {}", manifest.id),
        ));
    }
    for group in &manifest.groups {
        if !group.contains(":group.") {
            return Err(ApiError::new(
                "invalid_group_id",
                format!("invalid group id: {group}"),
            ));
        }
    }
    for capability in manifest
        .requires
        .iter()
        .chain(manifest.optional_requires.iter())
        .chain(manifest.provides.keys())
    {
        if !validate_capability(capability) {
            return Err(ApiError::new(
                "invalid_capability_id",
                format!("invalid capability id: {capability}"),
            ));
        }
    }
    for (capability, provider) in &manifest.provides {
        let methods = &provider.methods;
        if methods.iter().any(|method| method.is_empty()) {
            return Err(ApiError::new(
                "invalid_provider_method",
                format!("{capability} has an empty provider method"),
            ));
        }
    }
    Ok(())
}
