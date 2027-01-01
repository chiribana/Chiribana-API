//! Provider method contracts apply to all transports and invocation paths.
mod compatibility;
mod coverage;
pub use compatibility::diff;
pub use coverage::coverage;

use crate::{contract::ApiError, manifest::Provider, registry::Registry};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    String,
    Integer,
    Number,
    Boolean,
    Object,
    Array,
    Null,
}
impl Kind {
    fn accepts(self, v: &Value) -> bool {
        match self {
            Self::String => v.is_string(),
            Self::Integer => v.is_i64() || v.is_u64(),
            Self::Number => v.is_number(),
            Self::Boolean => v.is_boolean(),
            Self::Object => v.is_object(),
            Self::Array => v.is_array(),
            Self::Null => v.is_null(),
        }
    }
}

// Serde also accepts externally tagged unit variants such as {"integer":null}.
// Only a string can be a primitive type. Objects always describe nested fields.
fn kind_name<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Kind, D::Error> {
    let name = String::deserialize(d)?;
    Kind::deserialize(serde::de::value::StringDeserializer::<D::Error>::new(name))
}

const MAX_ARGS: usize = 32;
const MAX_FIELDS: usize = 64;
const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
enum Shape {
    Fields(BTreeMap<String, Shape>),
    Scalar(#[serde(deserialize_with = "kind_name")] Kind),
}

fn valid_fields(fields: &BTreeMap<String, Shape>, depth: usize, left: &mut usize) -> bool {
    if depth > MAX_DEPTH || fields.is_empty() || fields.len() > *left {
        return false;
    }
    *left -= fields.len();
    fields.iter().all(|(key, shape)| !key.is_empty() && shape.valid(depth, left))
}

impl Shape {
    fn valid(&self, depth: usize, left: &mut usize) -> bool {
        match self {
            Self::Fields(fields) => valid_fields(fields, depth + 1, left),
            Self::Scalar(_) => true,
        }
    }

    fn accepts(&self, value: &Value) -> bool {
        match self {
            Self::Fields(fields) => value.is_object() && matches_fields(fields, value),
            Self::Scalar(kind) => kind.accepts(value),
        }
    }

    fn accepts_arg(&self, raw: &str) -> bool {
        matches!(self, Self::Scalar(Kind::String))
            || serde_json::from_str::<Value>(raw).is_ok_and(|value| self.accepts(&value))
    }
}

fn matches_fields(fields: &BTreeMap<String, Shape>, value: &Value) -> bool {
    fields.iter().all(|(key, shape)| value.get(key).is_some_and(|v| shape.accepts(v)))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Method {
    args: Vec<Shape>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    optional_args: Vec<Shape>,
    #[serde(
        default,
        deserialize_with = "crate::manifest::present",
        skip_serializing_if = "Option::is_none"
    )]
    rest: Option<Shape>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    result_only: bool,
    #[serde(deserialize_with = "kind_name")]
    result: Kind,
    #[serde(default)]
    required: BTreeMap<String, Shape>,
    #[serde(default)]
    pub deprecated: bool,
}

impl Provider {
    pub(crate) fn contract(&self, name: &str) -> Option<&Definition> {
        self.contracts.get(name).or_else(|| self.extended_contracts.get(name))
    }

    fn definitions(&self) -> impl Iterator<Item = (&String, &Definition)> {
        self.contracts.iter().chain(&self.extended_contracts)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Definition {
    Ref(String),
    Inline(Method),
}
impl Definition {
    pub fn resolve(&self) -> Result<&Method, ApiError> {
        static SHARED: OnceLock<Result<BTreeMap<String, Method>, ApiError>> = OnceLock::new();
        match self {
            Self::Inline(method) => Ok(method),
            Self::Ref(name) => SHARED
                .get_or_init(|| {
                    serde_json::from_str(include_str!("../../../spec/contracts.json"))
                        .map_err(|e| ApiError::new("invalid_contract", e.to_string()))
                })
                .as_ref()
                .map_err(Clone::clone)?
                .get(name)
                .ok_or_else(|| ApiError::new("invalid_contract", "unknown contract reference")),
        }
    }
}

pub fn validate(p: &Provider) -> Result<(), ApiError> {
    if p.extended_contracts.keys().any(|name| p.contracts.contains_key(name)) {
        return Err(ApiError::new("invalid_contract", "duplicate method contract"));
    }
    for (name, def) in p.definitions() {
        let c = def.resolve()?;
        let zero_only = p.tasks.contains(name) || p.queries.contains(name);
        if !p.methods.contains(name) || !c.valid(zero_only) {
            return Err(ApiError::new(
                "invalid_contract",
                "check method, field shapes and argument count",
            ));
        }
    }
    Ok(())
}
impl Method {
    fn valid(&self, zero_only: bool) -> bool {
        let mut left = MAX_FIELDS;
        let slots = self.args.len() + self.optional_args.len();
        let typed = slots > 0 || self.rest.is_some();
        slots + usize::from(self.rest.is_some()) <= MAX_ARGS
            && !(self.result_only && typed)
            && !(zero_only && (typed || self.result_only))
            && (self.required.is_empty()
                || (self.result == Kind::Object && valid_fields(&self.required, 1, &mut left)))
            && self
                .args
                .iter()
                .chain(&self.optional_args)
                .chain(&self.rest)
                .all(|s| s.valid(0, &mut left))
    }

    fn max_args(&self) -> usize {
        if self.rest.is_some() {
            MAX_ARGS
        } else {
            self.args.len() + self.optional_args.len()
        }
    }

    fn input(&self, args: &[String]) -> Result<(), ApiError> {
        if args.iter().any(|raw| raw.contains('\0')) {
            return Err(ApiError::new("contract_arguments", "NUL in argument"));
        }
        // Preserve the transport's original argument list for result-only declarations.
        if self.result_only {
            return Ok(());
        }
        let max = self.max_args();
        if !(self.args.len()..=max).contains(&args.len()) {
            return Err(ApiError::new("contract_arguments", "wrong argument count"));
        }
        let mut shapes = self.args.iter().chain(&self.optional_args);
        for (index, raw) in args.iter().enumerate() {
            if !shapes.next().or(self.rest.as_ref()).is_some_and(|shape| shape.accepts_arg(raw)) {
                return Err(ApiError::new(
                    "contract_arguments",
                    format!("wrong type at index {index}"),
                ));
            }
        }
        Ok(())
    }
    fn output(&self, value: &Value) -> Result<(), ApiError> {
        if !self.result.accepts(value) || !matches_fields(&self.required, value) {
            return Err(ApiError::new(
                "contract_result",
                "provider data does not satisfy the method contract",
            ));
        }
        Ok(())
    }
}
pub(crate) fn input(p: &Provider, name: &str, args: &[String]) -> Result<(), ApiError> {
    if let Some(def) = p.contract(name) {
        def.resolve()?.input(args)?;
    }
    Ok(())
}
pub(crate) fn output(p: &Provider, name: &str, envelope: &Value) -> Result<(), ApiError> {
    if let Some(def) = p.contract(name) {
        let data =
            envelope.get("data").ok_or_else(|| ApiError::new("contract_result", "missing data"))?;
        def.resolve()?.output(data)?;
    }
    Ok(())
}

pub fn check(
    r: &Registry,
    module: &str,
    cap: &str,
    method: &str,
    sample: &str,
) -> Result<Value, ApiError> {
    let p =
        r.module(module).filter(|m| m.valid).and_then(|m| m.provides.get(cap)).ok_or_else(
            || ApiError::new("capability_unavailable", "missing module or capability"),
        )?;
    let def = p
        .contract(method)
        .ok_or_else(|| ApiError::new("contract_missing", "no contract declared"))?;
    let v: Value = serde_json::from_str(sample)
        .map_err(|_| ApiError::new("invalid_arguments", "expected JSON object"))?;
    let c = def.resolve()?;
    if v.as_object().is_none_or(|o| o.keys().any(|k| k != "args" && k != "data"))
        || (c.result_only && v.get("data").is_none())
    {
        return Err(ApiError::new(
            "invalid_arguments",
            "expected args and/or data for this contract",
        ));
    }
    if !c.result_only || v.get("args").is_some() {
        let args: Vec<String> = serde_json::from_value(v["args"].clone())
            .map_err(|_| ApiError::new("invalid_arguments", "expected args array of strings"))?;
        c.input(&args)?;
    }
    if let Some(data) = v.get("data") {
        c.output(data)?;
    }
    Ok(
        json!({"valid":true,"checkedArguments":!c.result_only,"checkedResult":v.get("data").is_some(),"deprecated":c.deprecated}),
    )
}

pub fn list(r: &Registry) -> Result<Value, ApiError> {
    let mut items = Vec::new();
    let mut methods = 0;
    let mut result_only = 0;
    let mut modules = BTreeMap::new();
    for m in r.modules().iter().filter(|m| m.valid) {
        let mut declared = 0;
        let mut covered = 0;
        let mut unversioned = 0;
        for (cap, p) in &m.provides {
            declared += p.methods.len();
            unversioned += usize::from(crate::governance::version(&p.version).is_none());
            for (method, def) in p.definitions() {
                let contract = def.resolve()?;
                covered += 1;
                result_only += usize::from(contract.result_only);
                items.push(json!({"module":m.id,"capability":cap,"method":method,"version":p.version,"contract":contract}));
            }
        }
        methods += declared;
        modules.insert(
            &m.id,
            json!({"module":m.id, "declaredMethods":declared, "covered":covered,
            "unversionedProviders":unversioned}),
        );
    }
    items.sort_by_cached_key(|v| {
        (v["module"].to_string(), v["capability"].to_string(), v["method"].to_string())
    });
    Ok(
        json!({"declaredMethods":methods,"covered":items.len(),"resultOnly":result_only,"contracts":items,"modules":modules.into_values().collect::<Vec<_>>()}),
    )
}
