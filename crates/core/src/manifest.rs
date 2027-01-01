use crate::contract::ApiError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

// An explicitly supplied null must not silently disable a policy.
pub(crate) fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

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
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub imports: Option<std::collections::BTreeMap<String, crate::governance::Import>>,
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
    #[serde(default)]
    pub zygisk: Option<crate::zygisk::Registration>,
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
    pub module_only: bool,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub allowed_callers: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub contracts: std::collections::BTreeMap<String, crate::contracts::Definition>,
    // Older v1 registries ignore this provider field. Never put a mandatory policy here.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub extended_contracts: std::collections::BTreeMap<String, crate::contracts::Definition>,
    #[serde(default)]
    pub queries: Vec<String>,
    #[serde(default)]
    pub tasks: Vec<String>,
    #[serde(default)]
    pub transaction_keys: Vec<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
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
    #[serde(default)]
    pub filters: HashMap<String, HashMap<String, serde_json::Value>>,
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
        ApiError::new("manifest_missing", format!("cannot read {}: {error}", path.display()))
    })?;
    let manifest: Manifest = serde_json::from_str(&text)
        .map_err(|error| ApiError::new("manifest_invalid", error.to_string()))?;
    validate(&manifest)?;
    Ok(manifest)
}

fn relative_file(value: &str) -> bool {
    !value.is_empty()
        && !value.contains(['\\', ':', '\0'])
        && Path::new(value)
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// Shared by discovery and execution. Resolve links before comparing directory boundaries.
pub fn module_file(dir: &Path, relative: &str) -> Option<PathBuf> {
    if !relative_file(relative) {
        return None;
    }
    let base = dir.canonicalize().ok()?;
    let path = base.join(relative).canonicalize().ok()?;
    (path.starts_with(&base) && path.is_file()).then_some(path)
}

pub(crate) fn validate_id(value: &str) -> bool {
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
    value
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-' || c == '.')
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
            return Err(ApiError::new("invalid_group_id", format!("invalid group id: {group}")));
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
    if let Some(registration) = &manifest.zygisk {
        registration.validate()?;
    }
    for (event, filter) in &manifest.events.filters {
        if !manifest.events.listens.contains(event) || filter.keys().any(String::is_empty) {
            return Err(ApiError::new(
                "invalid_event_filter",
                "filter requires a subscribed event and nonempty keys",
            ));
        }
    }
    for event in &manifest.events.emits {
        if !event
            .split_once(':')
            .is_some_and(|(source, name)| source == manifest.id && validate_id(name))
        {
            return Err(ApiError::new("invalid_event", format!("invalid event: {event}")));
        }
    }
    if manifest.capability_catalog.as_deref().is_some_and(|s| !relative_file(s)) {
        return Err(ApiError::new("invalid_catalog_path", "expected a module-relative catalog"));
    }
    crate::governance::validate_imports(manifest)?;
    for (capability, provider) in &manifest.provides {
        if let Some(callers) = &provider.allowed_callers {
            if callers.len() > 128
                || callers.iter().any(|id| !validate_id(id))
                || callers.iter().collect::<std::collections::HashSet<_>>().len() != callers.len()
            {
                return Err(ApiError::new("invalid_callers", "expected distinct module IDs"));
            }
        }
        crate::contracts::validate(provider)?;
        if provider.entry.iter().chain(provider.classpath.iter()).any(|path| !relative_file(path)) {
            return Err(ApiError::new(
                "invalid_provider",
                "expected module-relative entry and classpath",
            ));
        }
        if provider.transport.as_deref() == Some("app_process")
            && (provider.class.as_deref().is_none_or(|s| s.trim().is_empty())
                || provider.classpath.is_none())
        {
            return Err(ApiError::new(
                "invalid_provider",
                "app_process requires class and classpath",
            ));
        }
        let deps = &provider.depends_on;
        if !deps.is_empty()
            && (capability != "service"
                || deps.len() > 64
                || deps.iter().any(|dep| !validate_id(dep))
                || deps.iter().collect::<std::collections::HashSet<_>>().len() != deps.len())
        {
            return Err(ApiError::new(
                "invalid_service_dependencies",
                "expected up to 64 distinct service module IDs",
            ));
        }
        if !provider.transaction_keys.is_empty() {
            let schema = provider.schema.as_ref();
            let fields = schema.and_then(|s| s.get("fields").unwrap_or(s).as_array());
            let mut keys = std::collections::HashSet::new();
            if capability != "settings"
                || !["values", "set"].iter().all(|m| provider.methods.iter().any(|s| s == m))
                || schema.is_some_and(|s| s["writable"] == false)
                || provider.transaction_keys.iter().any(|key| {
                    key.is_empty()
                        || !keys.insert(key)
                        || fields.is_none_or(|fields| {
                            let mut matched = fields.iter().filter(|f| f["id"] == *key);
                            matched
                                .next()
                                .is_none_or(|f| f["readonly"] == true || f["disabled"] == true)
                                || matched.next().is_some()
                        })
                })
            {
                return Err(ApiError::new(
                    "invalid_transaction_keys",
                    "expected unique writable schema keys and settings.values/set",
                ));
            }
        }
        if provider.queries.iter().chain(&provider.tasks).any(|m| !provider.methods.contains(m)) {
            return Err(ApiError::new(
                "invalid_provider_method",
                "query or task must be a declared method",
            ));
        }
        if !matches!(provider.transport.as_deref(), None | Some("exec" | "app_process")) {
            return Err(ApiError::new("invalid_provider", "unknown transport"));
        }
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
