//! Cooperative v1 routing policies. Caller IDs are declarations, not OS identities.
use crate::{
    contract::ApiError,
    manifest::Manifest,
    registry::{ModuleRecord, ProviderSelection, Registry},
};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    pub methods: Vec<String>,
    #[serde(
        default,
        deserialize_with = "crate::manifest::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub version: Option<String>,
}
pub fn requirement(text: &str) -> Result<VersionReq, ApiError> {
    VersionReq::parse(text)
        .map_err(|_| ApiError::new("invalid_version_range", "expected a Cargo SemVer requirement"))
}
pub fn version(text: &str) -> Option<Version> {
    let parts = text.split('.').count();
    if parts < 3 && text.split('.').all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    {
        return Version::parse(&format!("{}{}", text, ".0".repeat(3 - parts))).ok();
    }
    Version::parse(text).ok()
}
pub fn matches_version(text: &str, req: Option<&VersionReq>) -> bool {
    req.is_none_or(|r| version(text).is_some_and(|v| r.matches(&v)))
}

pub(crate) fn supports(methods: &[String], grant: Option<&Import>) -> bool {
    methods.is_empty() || grant.is_none_or(|rule| rule.methods.iter().all(|s| methods.contains(s)))
}

pub fn validate_imports(m: &Manifest) -> Result<(), ApiError> {
    let Some(imports) = &m.imports else { return Ok(()) };
    if m.requires.iter().chain(&m.optional_requires).any(|cap| !imports.contains_key(cap)) {
        return Err(ApiError::new(
            "invalid_import",
            "imports must cover all declared dependencies",
        ));
    }
    for (cap, rule) in imports {
        if !(m.requires.contains(cap) || m.optional_requires.contains(cap))
            || rule.methods.is_empty()
            || rule.methods.iter().any(|name| name.is_empty())
            || rule.methods.iter().collect::<BTreeSet<_>>().len() != rule.methods.len()
        {
            return Err(ApiError::new(
                "invalid_import",
                "expected declared dependency and distinct methods",
            ));
        }
        if let Some(req) = &rule.version {
            requirement(req)?;
        }
    }
    Ok(())
}
pub(crate) fn permits(allowed: Option<&[String]>, caller: Option<&str>) -> bool {
    allowed.is_none_or(|ids| caller.is_some_and(|id| ids.iter().any(|v| v == id)))
}
pub(crate) fn import<'a>(m: &'a ModuleRecord, cap: &str) -> Option<&'a Import> {
    m.manifest.imports.as_ref()?.get(cap)
}

pub fn route(
    r: &Registry,
    caller: Option<&str>,
    cap: &str,
    method: Option<&str>,
    explicit: Option<&VersionReq>,
) -> Result<Option<ProviderSelection>, ApiError> {
    let mut grant = None;
    if let Some(id) = caller {
        let denied = || ApiError::new("capability_denied", "caller has no grant for this method");
        let m = r.module(id).filter(|m| m.valid).ok_or_else(denied)?;
        if m.manifest.imports.is_some() {
            let requested = import(m, cap).ok_or_else(denied)?;
            if method.is_some_and(|name| !requested.methods.iter().any(|s| s == name)) {
                return Err(denied());
            }
            grant = Some(requested);
        } else if !m.effective_capabilities.iter().chain(&m.optional_capabilities).any(|c| c == cap)
        {
            return Err(denied());
        }
    }
    r.select_filtered(cap, method, caller, grant, explicit)
}
fn selected(
    r: &Registry,
    caller: Option<&str>,
    cap: &str,
    method: &str,
    req: Option<&VersionReq>,
) -> Result<Value, ApiError> {
    let p = route(r, caller, cap, Some(method), req)?
        .ok_or_else(|| ApiError::new("capability_unavailable", "no public provider"))?
        .provider;
    let deprecated = r
        .module(&p.module)
        .and_then(|m| m.provides.get(cap))
        .and_then(|p| p.contract(method))
        .is_some_and(|def| def.resolve().is_ok_and(|c| c.deprecated));
    Ok(
        json!({"allowed":true,"provider":p.module,"version":p.version,"normalized":version(&p.version).map(|v|v.to_string()),"deprecated":deprecated}),
    )
}

pub fn check(r: &Registry, caller: &str, cap: &str, method: &str) -> Result<Value, ApiError> {
    match selected(r, Some(caller), cap, method, None) {
        Ok(value) => Ok(value),
        Err(e) => Ok(json!({"allowed":false,"code":e.code})),
    }
}
pub fn resolve(
    r: &Registry,
    cap: &str,
    method: &str,
    range: &str,
    caller: Option<&str>,
) -> Result<Value, ApiError> {
    selected(r, caller, cap, method, Some(&requirement(range)?))
}
pub fn audit(r: &Registry) -> Result<Value, ApiError> {
    let mut modules = Vec::new();
    let mut warnings = Vec::new();
    for m in r.modules() {
        let strict = m.manifest.imports.is_some();
        let mut providers = std::collections::BTreeMap::new();
        for (cap, p) in &m.provides {
            providers.insert(cap,json!({"version":p.version,"moduleOnly":p.module_only,"allowedCallers":p.allowed_callers,"methods":p.methods}));
            if p.methods.is_empty() {
                warnings.push(json!({"module":m.id,"capability":cap,"code":"wildcard_methods"}));
            }
            if version(&p.version).is_none() {
                warnings.push(json!({"module":m.id,"capability":cap,"code":"unversioned"}));
            }
        }
        if !strict && (!m.effective_capabilities.is_empty() || !m.optional_capabilities.is_empty())
        {
            warnings.push(json!({"module":m.id,"code":"legacy_scope"}));
        }
        modules.push(json!({"module":m.id,"valid":m.valid,"strict":strict,"imports":m.manifest.imports,
            "legacyCapabilities":m.effective_capabilities,"optional":m.optional_capabilities,"providers":providers}));
    }
    warnings.sort_by_cached_key(Value::to_string);
    Ok(
        json!({"modules":modules,"warnings":warnings,"scope":"capability.call","authenticated":false}),
    )
}

pub fn report(r: &Registry) -> Result<Value, ApiError> {
    Ok(
        json!({"permissions":audit(r)?,"dependencies":crate::dependencies::report(r)?,"contracts":crate::contracts::list(r)?}),
    )
}
