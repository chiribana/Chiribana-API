//! Cooperative registration only. No code or target expressions are executed here.
use crate::{contract::ApiError, registry::Registry};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Registration {
    pub api_version: Option<u32>,
    pub claims: Vec<Claim>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub process: Process,
    pub target: String,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub exclusive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Process {
    App,
    SystemServer,
}

impl Registration {
    pub fn validate(&self) -> Result<(), ApiError> {
        let mut seen = BTreeSet::new();
        if self.api_version == Some(0) || !(1..=128).contains(&self.claims.len()) {
            return Err(ApiError::new(
                "invalid_zygisk",
                "expected a positive API version and 1..128 claims",
            ));
        }
        for claim in &self.claims {
            if claim.target.is_empty()
                || claim.target.len() > 256
                || !claim.target.bytes().all(|b| b.is_ascii_graphic())
                || !seen.insert((claim.process, &claim.target))
            {
                return Err(ApiError::new("invalid_zygisk", "invalid or duplicate process/target"));
            }
        }
        Ok(())
    }
}

fn libraries(dir: &Path) -> Vec<&'static str> {
    ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
        .into_iter()
        .filter(|abi| dir.join("zygisk").join(format!("{abi}.so")).is_file())
        .collect()
}

pub fn status(dir: &Path) -> Value {
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok();
    let marker = fs::read_to_string(dir.join(".zygisk-server-boot")).ok();
    let observed = boot
        .as_deref()
        .is_some_and(|id| id.trim().len() == 36 && Some(id.trim()) == marker.as_deref());
    json!({"observerApiVersion":4, "libraries":libraries(dir),
        "preServerSpecialize": if observed {"observed_this_boot"} else {"unknown"}})
}

pub fn list(registry: &Registry) -> Value {
    let modules: Vec<_> = registry
        .modules()
        .iter()
        .filter_map(|m| {
            let libs = libraries(&m.dir);
            if libs.is_empty() && m.manifest.zygisk.is_none() {
                return None;
            }
            Some(json!({
                "module": m.id, "valid": m.valid,
                "registration": m.manifest.zygisk, "libraries": libs
            }))
        })
        .collect();
    json!({"modules":modules})
}

pub fn plan(registry: &Registry, filter: Option<&str>) -> Value {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for m in registry.modules().iter().filter(|m| m.valid) {
        let Some(reg) = &m.manifest.zygisk else { continue };
        for c in &reg.claims {
            if filter.is_some_and(|f| f != c.target) {
                continue;
            }
            groups.entry((c.process, &c.target)).or_default().push((&m.id, c));
        }
    }
    let mut conflicts = 0;
    let targets: Vec<_> = groups
        .into_iter()
        .map(|((process, target), mut claims)| {
            claims.sort_by_key(|(id, c)| (std::cmp::Reverse(c.priority), *id));
            let exclusive = claims.len() > 1 && claims.iter().any(|(_, c)| c.exclusive);
            let tie = claims.windows(2).any(|p| p[0].1.priority == p[1].1.priority);
            if exclusive || tie {
                conflicts += 1;
            }
            let participants: Vec<_> = claims
                .iter()
                .map(|(id, c)| {
                    json!({
                        "module":id,"priority":c.priority,"exclusive":c.exclusive
                    })
                })
                .collect();
            json!({"process":process,"target":target,"participants":participants,
               "exclusiveConflict":exclusive,"priorityTie":tie})
        })
        .collect();
    json!({"advisory":true, "conflictCount":conflicts, "targets":targets})
}
