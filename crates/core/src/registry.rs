use crate::contract::ApiError;
use crate::groups::{add_unique, builtin_groups, expand_group_capabilities, group_map, Group};
use crate::manifest::{module_file, read_module_manifest, Manifest, Provider};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub use crate::contract::API_VERSION;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleRecord {
    pub id: String,
    pub name: String,
    pub directory: String,
    pub author: String,
    pub description: String,
    pub enabled: bool,
    pub has_web_ui: bool,
    pub pending_update: bool,
    pub api_version: u32,
    pub version: String,
    pub version_code: u64,
    pub groups: Vec<String>,
    pub requires: Vec<String>,
    pub optional_requires: Vec<String>,
    pub conflicts: Vec<String>,
    pub provides: HashMap<String, Provider>,
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub effective_capabilities: Vec<String>,
    pub optional_capabilities: Vec<String>,
    #[serde(skip)]
    pub dir: PathBuf,
    #[serde(skip)]
    pub manifest: Manifest,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupInfo {
    pub id: String,
    pub api: u32,
    pub title: String,
    pub description: String,
    pub order: i64,
    pub capabilities: Vec<String>,
    pub members: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCandidate {
    pub module: String,
    pub capability: String,
    pub priority: i64,
    pub methods: Vec<String>,
    pub entry: String,
    pub version: String,
    pub description: String,
    pub transport: String,
    pub classpath: Option<String>,
    pub class: Option<String>,
    pub binder_service: Option<String>,
    pub available: bool,
    pub module_only: bool,
    #[serde(skip)]
    pub(crate) allowed_callers: Option<Vec<String>>,
    pub queries: Vec<String>,
    pub tasks: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ProviderSelection {
    pub provider: ProviderCandidate,
    pub entry_path: PathBuf,
    pub module_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Registry {
    pub modules: Vec<ModuleRecord>,
    pub groups: Vec<Group>,
    pub installed_count: usize,
    pub dependencies: crate::dependencies::Graph,
}

pub fn module_props(module_dir: &Path) -> HashMap<String, String> {
    let mut result = HashMap::new();
    let Ok(text) = fs::read_to_string(module_dir.join("module.prop")) else {
        return result;
    };
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if let Some((key, value)) = line.split_once('=') {
            result.insert(key.to_string(), value.to_string());
        }
    }
    result
}

fn entry_path(provider: &Provider) -> String {
    provider.entry.clone().unwrap_or_else(|| "bin/chiribana-provider".to_string())
}

impl Registry {
    pub fn load(modules_dir: &Path) -> Result<Self, ApiError> {
        let groups = builtin_groups()?;
        let definitions = group_map(&groups);
        let mut modules = Vec::new();
        let entries = fs::read_dir(modules_dir)
            .map_err(|error| ApiError::new("modules_dir_unavailable", error.to_string()))?;
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                if path.is_dir() {
                    Some(path)
                } else {
                    None
                }
            })
            .collect();
        dirs.sort();

        let installed_count = dirs.iter().filter(|dir| dir.join("module.prop").is_file()).count();
        for dir in dirs {
            if !dir.join("chiribana.json").is_file()
                && !dir.join("bin").join("chiribana.json").is_file()
            {
                continue;
            }
            let props = module_props(&dir);
            let id_from_dir =
                dir.file_name().and_then(|value| value.to_str()).unwrap_or("").to_string();
            let enabled = !dir.join("disable").exists() && !dir.join("remove").exists();
            let pending_update = dir.join("update").exists();
            let has_web_ui = dir.join("webroot/index.html").is_file();
            let author = props.get("author").cloned().unwrap_or_default();
            let description = props.get("description").cloned().unwrap_or_default();
            match read_module_manifest(&dir) {
                Ok(manifest) => {
                    let errors =
                        if enabled { Vec::new() } else { vec!["module_disabled".to_string()] };
                    let mut warnings = Vec::new();
                    let (group_caps, group_warnings) =
                        expand_group_capabilities(&manifest.groups, &definitions);
                    warnings.extend(group_warnings);
                    if manifest.id != id_from_dir {
                        warnings.push(format!(
                            "manifest id {} does not match directory {}",
                            manifest.id, id_from_dir
                        ));
                    }
                    let mut effective = manifest.requires.clone();
                    add_unique(&mut effective, &group_caps);
                    effective.sort();
                    effective.dedup();
                    let optional_capabilities = manifest.optional_requires.clone();
                    let record = ModuleRecord {
                        directory: id_from_dir,
                        author,
                        description,
                        enabled,
                        has_web_ui,
                        pending_update,
                        api_version: manifest.api,
                        id: manifest.id.clone(),
                        name: if manifest.name.is_empty() {
                            props.get("name").cloned().unwrap_or_else(|| manifest.id.clone())
                        } else {
                            manifest.name.clone()
                        },
                        version: if manifest.version.is_empty() {
                            props.get("version").cloned().unwrap_or_default()
                        } else {
                            manifest.version.clone()
                        },
                        version_code: if manifest.version_code == 0 {
                            props
                                .get("versionCode")
                                .and_then(|value| value.parse().ok())
                                .unwrap_or(0)
                        } else {
                            manifest.version_code
                        },
                        groups: manifest.groups.clone(),
                        requires: manifest.requires.clone(),
                        optional_requires: manifest.optional_requires.clone(),
                        conflicts: manifest.conflicts.clone(),
                        provides: manifest.provides.clone(),
                        valid: enabled,
                        errors,
                        warnings,
                        effective_capabilities: effective,
                        optional_capabilities,
                        dir: dir.clone(),
                        manifest,
                    };
                    modules.push(record);
                }
                Err(error) => {
                    let errors = vec![format!("{}: {}", error.code, error.message)];
                    let warnings = Vec::new();
                    let id = id_from_dir;
                    modules.push(ModuleRecord {
                        directory: id.clone(),
                        author,
                        description,
                        enabled,
                        has_web_ui,
                        pending_update,
                        api_version: 0,
                        id: id.clone(),
                        name: props.get("name").cloned().unwrap_or_else(|| id.clone()),
                        version: props.get("version").cloned().unwrap_or_default(),
                        version_code: props
                            .get("versionCode")
                            .and_then(|value| value.parse().ok())
                            .unwrap_or(0),
                        groups: Vec::new(),
                        requires: Vec::new(),
                        optional_requires: Vec::new(),
                        conflicts: Vec::new(),
                        provides: HashMap::new(),
                        valid: false,
                        errors,
                        warnings,
                        effective_capabilities: Vec::new(),
                        optional_capabilities: Vec::new(),
                        dir,
                        manifest: Manifest {
                            api: 0,
                            id,
                            name: String::new(),
                            version: String::new(),
                            version_code: 0,
                            groups: Vec::new(),
                            requires: Vec::new(),
                            imports: None,
                            optional_requires: Vec::new(),
                            conflicts: Vec::new(),
                            hooks: Vec::new(),
                            provides: HashMap::new(),
                            events: Default::default(),
                            capability_catalog: None,
                            zygisk: None,
                        },
                    });
                }
            }
        }

        let mut ids = HashSet::new();
        let duplicates: HashSet<_> =
            modules.iter().filter(|m| !ids.insert(m.id.clone())).map(|m| m.id.clone()).collect();
        for m in &mut modules {
            if duplicates.contains(&m.id) {
                m.valid = false;
                m.errors.push(format!("duplicate_module_id: {}", m.id));
            }
        }
        let provider_modules: HashMap<String, Vec<String>> = {
            let mut map: HashMap<String, Vec<String>> = HashMap::new();
            for module in modules.iter().filter(|m| m.valid) {
                for capability in module.manifest.provides.keys() {
                    map.entry(capability.clone()).or_default().push(module.id.clone());
                }
            }
            map
        };
        let module_ids: HashSet<String> =
            modules.iter().filter(|m| m.valid).map(|module| module.id.clone()).collect();
        for module in &mut modules {
            for conflict in &module.conflicts {
                let provider_conflict = provider_modules
                    .get(conflict)
                    .is_some_and(|ids| ids.iter().any(|id| id != &module.id));
                let module_conflict = conflict != &module.id && module_ids.contains(conflict);
                if provider_conflict || module_conflict {
                    module.errors.push(format!("conflict_detected: {conflict}"));
                    module.valid = false;
                }
            }
        }

        let dependencies = crate::dependencies::build(&mut modules)?;
        Ok(Self { modules, groups, installed_count, dependencies })
    }

    pub fn module(&self, id: &str) -> Option<&ModuleRecord> {
        self.modules.iter().find(|module| module.id == id)
    }

    pub fn modules(&self) -> &[ModuleRecord] {
        &self.modules
    }

    pub fn group(&self, id: &str) -> Option<GroupInfo> {
        self.groups.iter().find(|group| group.id == id).map(|group| {
            let members = self
                .modules
                .iter()
                .filter(|module| module.valid && module.groups.iter().any(|value| value == id))
                .map(|module| module.id.clone())
                .collect();
            GroupInfo {
                id: group.id.clone(),
                api: group.api,
                title: group.title.clone(),
                description: group.description.clone(),
                order: group.order,
                capabilities: group.capabilities.clone(),
                members,
            }
        })
    }

    pub fn group_infos(&self) -> Vec<GroupInfo> {
        self.groups.iter().map(|group| self.group(&group.id).expect("group exists")).collect()
    }

    pub fn candidates(&self, capability: &str) -> Vec<ProviderCandidate> {
        let mut result = Vec::new();
        for module in &self.modules {
            if !module.valid {
                continue;
            }
            let Some(provider) = module.manifest.provides.get(capability) else {
                continue;
            };
            result.push(Self::candidate(module, capability, provider));
        }
        result.sort_by(|left, right| {
            right.priority.cmp(&left.priority).then_with(|| left.module.cmp(&right.module))
        });
        result
    }

    /// Enumerate declarations once, preserving the per-capability selection order.
    pub fn all_candidates(&self) -> Vec<ProviderCandidate> {
        let mut result = Vec::new();
        for module in self.modules.iter().filter(|m| m.valid) {
            for (cap, provider) in &module.manifest.provides {
                result.push(Self::candidate(module, cap, provider));
            }
        }
        result.sort_by(|a, b| {
            a.capability
                .cmp(&b.capability)
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| a.module.cmp(&b.module))
        });
        result
    }
    fn candidate(
        module: &ModuleRecord,
        capability: &str,
        provider: &Provider,
    ) -> ProviderCandidate {
        let entry = entry_path(provider);
        let available = if provider.transport.as_deref() == Some("app_process") {
            provider.class.as_deref().is_some_and(|class| !class.is_empty())
                && provider
                    .classpath
                    .as_deref()
                    .is_some_and(|classpath| module_file(&module.dir, classpath).is_some())
        } else {
            module_file(&module.dir, &entry).is_some()
        };
        ProviderCandidate {
            module: module.id.clone(),
            capability: capability.to_string(),
            priority: provider.priority,
            methods: provider.methods.clone(),
            entry,
            version: provider.version.clone(),
            description: provider.description.clone(),
            transport: provider.transport.clone().unwrap_or_else(|| "exec".to_string()),
            classpath: provider.classpath.clone(),
            class: provider.class.clone(),
            binder_service: provider.binder_service.clone(),
            available,
            module_only: provider.module_only,
            allowed_callers: provider.allowed_callers.clone(),
            queries: provider.queries.clone(),
            tasks: provider.tasks.clone(),
        }
    }
    pub fn select_provider(&self, capability: &str) -> Result<Option<ProviderSelection>, ApiError> {
        self.select_method(capability, None)
    }

    pub fn select_method(
        &self,
        capability: &str,
        method: Option<&str>,
    ) -> Result<Option<ProviderSelection>, ApiError> {
        self.select_filtered(capability, method, None, None, None)
    }
    pub(crate) fn select_filtered(
        &self,
        capability: &str,
        method: Option<&str>,
        caller: Option<&str>,
        grant: Option<&crate::governance::Import>,
        explicit: Option<&semver::VersionReq>,
    ) -> Result<Option<ProviderSelection>, ApiError> {
        let constraint = grant
            .and_then(|rule| rule.version.as_deref())
            .map(crate::governance::requirement)
            .transpose()?;
        let mut candidates = self.candidates(capability);
        candidates.retain(|c| !c.module_only);
        if let Some(method) = method {
            if !candidates.is_empty() {
                candidates
                    .retain(|c| c.methods.is_empty() || c.methods.iter().any(|m| m == method));
                if candidates.is_empty() {
                    return Err(ApiError::new(
                        "method_not_allowed",
                        format!("no provider exposes {capability}.{method}"),
                    ));
                }
            }
        }
        if candidates.is_empty() {
            return Ok(None);
        }
        candidates.retain(|p| crate::governance::supports(&p.methods, grant));
        if candidates.is_empty() {
            return Err(ApiError::new(
                "method_not_allowed",
                "provider does not expose all imported methods",
            ));
        }
        candidates.retain(|p| crate::governance::permits(p.allowed_callers.as_deref(), caller));
        if candidates.is_empty() {
            return Err(ApiError::new("capability_denied", "provider does not accept this caller"));
        }
        candidates.retain(|p| {
            [constraint.as_ref(), explicit]
                .into_iter()
                .all(|req| crate::governance::matches_version(&p.version, req))
        });
        if candidates.is_empty() {
            return Err(ApiError::new("version_mismatch", "no compatible provider version"));
        }
        let available: Vec<&ProviderCandidate> =
            candidates.iter().filter(|candidate| candidate.available).collect();
        if available.is_empty() {
            return Err(ApiError::new(
                "capability_unavailable",
                format!("no available provider for {capability}"),
            ));
        }
        let top_priority = available[0].priority;
        let top: Vec<&ProviderCandidate> =
            available.into_iter().filter(|candidate| candidate.priority == top_priority).collect();
        if top.len() > 1 {
            return Err(ApiError::new(
                "ambiguous_provider",
                format!("multiple providers share priority {top_priority} for {capability}"),
            ));
        }
        let provider = top[0].clone();
        let module = self
            .module(&provider.module)
            .ok_or_else(|| ApiError::new("provider_not_found", "provider module disappeared"))?;
        let entry_path = module.dir.join(&provider.entry);
        Ok(Some(ProviderSelection { provider, entry_path, module_dir: module.dir.clone() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(name: &str) -> PathBuf {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("chiribana-test-{name}-{nonce}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn write_module(root: &Path, id: &str, manifest: &str, provider: bool) {
        let dir = root.join(id);
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::write(
            dir.join("module.prop"),
            format!("id={id}\nname={id}\nversion=1\nversionCode=1\n"),
        )
        .unwrap();
        fs::write(dir.join("chiribana.json"), manifest).unwrap();
        if provider {
            fs::write(dir.join("bin").join("chiribana-provider"), "#!/bin/sh\n").unwrap();
        }
    }

    #[test]
    fn group_membership_expands_capabilities() {
        let root = temp_root("group");
        write_module(
            &root,
            "mod_a",
            r#"{"api":1,"id":"mod_a","groups":["chiribana:group.tee"]}"#,
            false,
        );
        let registry = Registry::load(&root).unwrap();
        let group = registry.group("chiribana:group.tee").unwrap();
        assert_eq!(group.members, vec!["mod_a"]);
        let module = registry.module("mod_a").unwrap();
        assert!(module.effective_capabilities.iter().any(|value| value == "tee.keybox"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unknown_group_warns_but_does_not_disable() {
        let root = temp_root("unknown-group");
        write_module(
            &root,
            "mod_a",
            r#"{"api":1,"id":"mod_a","groups":["vendor:group.missing"]}"#,
            false,
        );
        let registry = Registry::load(&root).unwrap();
        let module = registry.module("mod_a").unwrap();
        assert!(module.valid);
        assert!(module.warnings.iter().any(|value| value.contains("unknown group")));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn provider_priority_selects_highest_available() {
        let root = temp_root("provider");
        write_module(
            &root,
            "mod_high",
            r#"{"api":1,"id":"mod_high","provides":{"tee.test":{"entry":"bin/chiribana-provider","priority":100}}}"#,
            true,
        );
        write_module(
            &root,
            "mod_low",
            r#"{"api":1,"id":"mod_low","provides":{"tee.test":{"entry":"bin/chiribana-provider","priority":50}}}"#,
            true,
        );
        let registry = Registry::load(&root).unwrap();
        let selected = registry.select_provider("tee.test").unwrap().unwrap();
        assert_eq!(selected.provider.module, "mod_high");
        fs::remove_dir_all(root).unwrap();
    }
}
