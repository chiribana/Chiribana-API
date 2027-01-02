//! Typed projections of management responses. Unknown fields are ignored.
use super::ProviderError;
use serde_json::{Map, Value};

type Object = Map<String, Value>;

/// A failed section does not invalidate other dashboard results.
#[derive(Debug, Clone)]
pub enum Section<T> {
    Data(T),
    Error(ProviderError),
}

trait Decode: Sized {
    fn decode(value: Value) -> Option<Self>;
    fn field(object: &mut Object, key: &str) -> Option<Self> {
        Self::decode(object.remove(key)?)
    }
}

impl<T: Decode> Decode for Option<T> {
    fn decode(value: Value) -> Option<Self> {
        if value.is_null() {
            Some(None)
        } else {
            T::decode(value).map(Some)
        }
    }
    fn field(object: &mut Object, key: &str) -> Option<Self> {
        Self::decode(object.remove(key).unwrap_or_default())
    }
}

impl<T: Decode> Decode for Vec<T> {
    fn decode(value: Value) -> Option<Self> {
        let Value::Array(values) = value else { return None };
        values.into_iter().map(T::decode).collect()
    }
}

impl<T: Decode> Decode for Section<T> {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        match (row.remove("data"), row.remove("error")) {
            (Some(data), None) => T::decode(data).map(Self::Data),
            (None, Some(error)) => super::decode_error(&error).map(Self::Error),
            _ => None,
        }
    }
}

impl Decode for Value {
    fn decode(value: Value) -> Option<Self> {
        Some(value)
    }
}
impl Decode for Object {
    fn decode(value: Value) -> Option<Self> {
        if let Value::Object(object) = value {
            Some(object)
        } else {
            None
        }
    }
}
impl Decode for String {
    fn decode(value: Value) -> Option<Self> {
        if let Value::String(s) = value {
            Some(s)
        } else {
            None
        }
    }
}
impl Decode for bool {
    fn decode(value: Value) -> Option<Self> {
        value.as_bool()
    }
}
impl Decode for u64 {
    fn decode(value: Value) -> Option<Self> {
        value.as_u64()
    }
}
impl Decode for i64 {
    fn decode(value: Value) -> Option<Self> {
        value.as_i64()
    }
}
impl Decode for f64 {
    fn decode(value: Value) -> Option<Self> {
        value.as_f64()
    }
}

// BEGIN GENERATED COMMANDS
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorCode {
    ApiUnavailable,
    ApiCallFailed,
    ApiTimeout,
    ResponseTooLarge,
    InvalidApiResponse,
    PermissionDenied,
    InvalidArguments,
    MethodNotFound,
    ModuleNotFound,
    ModuleInvalid,
    CapabilityDenied,
    CapabilityUnavailable,
    VersionMismatch,
    InvalidBaseline,
    ContractArguments,
    ContractResult,
    InvalidConfig,
    ConfigConflict,
    ConfigBusy,
    RecoveryRequired,
    TransactionReverted,
    TransactionNotAllowed,
    BackupPreviewChanged,
    StorageKeyMissing,
    InvalidStorageKey,
    StorageConflict,
    StorageQuota,
    InvalidLogLevel,
    InvalidLog,
    TaskNotAllowed,
    TaskNotFound,
    TaskFinished,
    TaskLimit,
    ScheduleNotFound,
    ScheduleLimit,
    ScheduleNotAllowed,
    SchedulerBusy,
    EventNotFound,
    EventNotDead,
    EventConfirmed,
    EventNotDelivered,
    EventStoreInvalid,
    ProviderTimeout,
    StateInvalid,
}

pub fn error_code(code: &str) -> Option<ErrorCode> {
    Some(match code {
        "api_unavailable" => ErrorCode::ApiUnavailable,
        "api_call_failed" => ErrorCode::ApiCallFailed,
        "api_timeout" => ErrorCode::ApiTimeout,
        "response_too_large" => ErrorCode::ResponseTooLarge,
        "invalid_api_response" => ErrorCode::InvalidApiResponse,
        "permission_denied" => ErrorCode::PermissionDenied,
        "invalid_arguments" => ErrorCode::InvalidArguments,
        "method_not_found" => ErrorCode::MethodNotFound,
        "module_not_found" => ErrorCode::ModuleNotFound,
        "module_invalid" => ErrorCode::ModuleInvalid,
        "capability_denied" => ErrorCode::CapabilityDenied,
        "capability_unavailable" => ErrorCode::CapabilityUnavailable,
        "version_mismatch" => ErrorCode::VersionMismatch,
        "invalid_baseline" => ErrorCode::InvalidBaseline,
        "contract_arguments" => ErrorCode::ContractArguments,
        "contract_result" => ErrorCode::ContractResult,
        "invalid_config" => ErrorCode::InvalidConfig,
        "config_conflict" => ErrorCode::ConfigConflict,
        "config_busy" => ErrorCode::ConfigBusy,
        "recovery_required" => ErrorCode::RecoveryRequired,
        "transaction_reverted" => ErrorCode::TransactionReverted,
        "transaction_not_allowed" => ErrorCode::TransactionNotAllowed,
        "backup_preview_changed" => ErrorCode::BackupPreviewChanged,
        "storage_key_missing" => ErrorCode::StorageKeyMissing,
        "invalid_storage_key" => ErrorCode::InvalidStorageKey,
        "storage_conflict" => ErrorCode::StorageConflict,
        "storage_quota" => ErrorCode::StorageQuota,
        "invalid_log_level" => ErrorCode::InvalidLogLevel,
        "invalid_log" => ErrorCode::InvalidLog,
        "task_not_allowed" => ErrorCode::TaskNotAllowed,
        "task_not_found" => ErrorCode::TaskNotFound,
        "task_finished" => ErrorCode::TaskFinished,
        "task_limit" => ErrorCode::TaskLimit,
        "schedule_not_found" => ErrorCode::ScheduleNotFound,
        "schedule_limit" => ErrorCode::ScheduleLimit,
        "schedule_not_allowed" => ErrorCode::ScheduleNotAllowed,
        "scheduler_busy" => ErrorCode::SchedulerBusy,
        "event_not_found" => ErrorCode::EventNotFound,
        "event_not_dead" => ErrorCode::EventNotDead,
        "event_confirmed" => ErrorCode::EventConfirmed,
        "event_not_delivered" => ErrorCode::EventNotDelivered,
        "event_store_invalid" => ErrorCode::EventStoreInvalid,
        "provider_timeout" => ErrorCode::ProviderTimeout,
        "state_invalid" => ErrorCode::StateInvalid,
        _ => return None,
    })
}

#[derive(Debug, Clone)]
pub struct ProviderReply {
    pub capability: String,
    pub method: String,
    pub provider: String,
    pub data: Value,
}

impl Decode for ProviderReply {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            capability: Decode::field(&mut row, "capability")?,
            method: Decode::field(&mut row, "method")?,
            provider: Decode::field(&mut row, "provider")?,
            data: Decode::field(&mut row, "data")?,
        })
    }
}

impl TryFrom<Value> for ProviderReply {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ProviderReply"))
    }
}

#[derive(Debug, Clone)]
pub struct MenuPage {
    pub group: String,
    pub page: String,
    pub sections: Vec<Object>,
}

impl Decode for MenuPage {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            group: Decode::field(&mut row, "group")?,
            page: Decode::field(&mut row, "page")?,
            sections: Decode::field(&mut row, "sections")?,
        })
    }
}

impl TryFrom<Value> for MenuPage {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected MenuPage"))
    }
}

#[derive(Debug, Clone)]
pub struct HookInfo {
    pub module: String,
    pub point: String,
    pub capability: String,
    pub method: String,
    pub priority: i64,
}

impl Decode for HookInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            point: Decode::field(&mut row, "point")?,
            capability: Decode::field(&mut row, "capability")?,
            method: Decode::field(&mut row, "method")?,
            priority: Decode::field(&mut row, "priority")?,
        })
    }
}

impl TryFrom<Value> for HookInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected HookInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct HookList {
    pub hooks: Vec<HookInfo>,
}

impl Decode for HookList {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self { hooks: Decode::field(&mut row, "hooks")? })
    }
}

impl TryFrom<Value> for HookList {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected HookList"))
    }
}

#[derive(Debug, Clone)]
pub struct CommandArgument {
    pub name: String,
    pub r#type: String,
    pub optional: Option<bool>,
    pub default: Option<Value>,
    pub kotlin: Option<String>,
    pub nonempty: Option<bool>,
}

impl Decode for CommandArgument {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            name: Decode::field(&mut row, "name")?,
            r#type: Decode::field(&mut row, "type")?,
            optional: Decode::field(&mut row, "optional")?,
            default: Decode::field(&mut row, "default")?,
            kotlin: Decode::field(&mut row, "kotlin")?,
            nonempty: Decode::field(&mut row, "nonempty")?,
        })
    }
}

impl TryFrom<Value> for CommandArgument {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected CommandArgument"))
    }
}

#[derive(Debug, Clone)]
pub struct CommandInfo {
    pub command: String,
    pub args: Vec<CommandArgument>,
    pub rust: String,
    pub kotlin: String,
    pub description: String,
    pub timeout: Option<u64>,
    pub aliases: Option<Vec<String>>,
    pub legacy_extra: Option<bool>,
}

impl Decode for CommandInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            command: Decode::field(&mut row, "command")?,
            args: Decode::field(&mut row, "args")?,
            rust: Decode::field(&mut row, "rust")?,
            kotlin: Decode::field(&mut row, "kotlin")?,
            description: Decode::field(&mut row, "description")?,
            timeout: Decode::field(&mut row, "timeout")?,
            aliases: Decode::field(&mut row, "aliases")?,
            legacy_extra: Decode::field(&mut row, "legacyExtra")?,
        })
    }
}

impl TryFrom<Value> for CommandInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected CommandInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct CommandCatalog {
    pub scope: String,
    pub requires_root: bool,
    pub count: u64,
    pub commands: Vec<CommandInfo>,
}

impl Decode for CommandCatalog {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            scope: Decode::field(&mut row, "scope")?,
            requires_root: Decode::field(&mut row, "requiresRoot")?,
            count: Decode::field(&mut row, "count")?,
            commands: Decode::field(&mut row, "commands")?,
        })
    }
}

impl TryFrom<Value> for CommandCatalog {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected CommandCatalog"))
    }
}

#[derive(Debug, Clone)]
pub struct Issue {
    pub code: String,
    pub module: Option<String>,
    pub capability: Option<String>,
    pub required_by: Option<String>,
    pub component: Option<String>,
    pub path: Option<Vec<String>>,
    pub count: Option<u64>,
}

impl Decode for Issue {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            code: Decode::field(&mut row, "code")?,
            module: Decode::field(&mut row, "module")?,
            capability: Decode::field(&mut row, "capability")?,
            required_by: Decode::field(&mut row, "requiredBy")?,
            component: Decode::field(&mut row, "component")?,
            path: Decode::field(&mut row, "path")?,
            count: Decode::field(&mut row, "count")?,
        })
    }
}

impl TryFrom<Value> for Issue {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected Issue"))
    }
}

#[derive(Debug, Clone)]
pub struct PermissionModule {
    pub module: String,
    pub valid: bool,
    pub strict: bool,
    pub imports: Option<Object>,
    pub providers: Object,
    pub legacy_capabilities: Vec<String>,
    pub optional: Vec<String>,
}

impl Decode for PermissionModule {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            valid: Decode::field(&mut row, "valid")?,
            strict: Decode::field(&mut row, "strict")?,
            imports: Decode::field(&mut row, "imports")?,
            providers: Decode::field(&mut row, "providers")?,
            legacy_capabilities: Decode::field(&mut row, "legacyCapabilities")?,
            optional: Decode::field(&mut row, "optional")?,
        })
    }
}

impl TryFrom<Value> for PermissionModule {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected PermissionModule"))
    }
}

#[derive(Debug, Clone)]
pub struct PermissionAudit {
    pub modules: Vec<PermissionModule>,
    pub warnings: Vec<Issue>,
    pub scope: String,
    pub authenticated: bool,
}

impl Decode for PermissionAudit {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            modules: Decode::field(&mut row, "modules")?,
            warnings: Decode::field(&mut row, "warnings")?,
            scope: Decode::field(&mut row, "scope")?,
            authenticated: Decode::field(&mut row, "authenticated")?,
        })
    }
}

impl TryFrom<Value> for PermissionAudit {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected PermissionAudit"))
    }
}

#[derive(Debug, Clone)]
pub struct PermissionDecision {
    pub allowed: bool,
    pub code: Option<String>,
    pub provider: Option<String>,
    pub version: Option<String>,
    pub normalized: Option<String>,
    pub deprecated: Option<bool>,
}

impl Decode for PermissionDecision {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            allowed: Decode::field(&mut row, "allowed")?,
            code: Decode::field(&mut row, "code")?,
            provider: Decode::field(&mut row, "provider")?,
            version: Decode::field(&mut row, "version")?,
            normalized: Decode::field(&mut row, "normalized")?,
            deprecated: Decode::field(&mut row, "deprecated")?,
        })
    }
}

impl TryFrom<Value> for PermissionDecision {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value).ok_or_else(|| {
            ProviderError::new("invalid_api_response", "Expected PermissionDecision")
        })
    }
}

#[derive(Debug, Clone)]
pub struct DependencyEdge {
    pub module: String,
    pub capability: String,
    pub optional: bool,
    pub requirement: Option<Value>,
    pub candidates: Vec<String>,
    pub satisfied_by: Option<String>,
    pub issue: Option<String>,
}

impl Decode for DependencyEdge {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            capability: Decode::field(&mut row, "capability")?,
            optional: Decode::field(&mut row, "optional")?,
            requirement: Decode::field(&mut row, "requirement")?,
            candidates: Decode::field(&mut row, "candidates")?,
            satisfied_by: Decode::field(&mut row, "satisfiedBy")?,
            issue: Decode::field(&mut row, "issue")?,
        })
    }
}

impl TryFrom<Value> for DependencyEdge {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected DependencyEdge"))
    }
}

#[derive(Debug, Clone)]
pub struct BlockedModule {
    pub module: String,
    pub errors: Vec<String>,
}

impl Decode for BlockedModule {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            errors: Decode::field(&mut row, "errors")?,
        })
    }
}

impl TryFrom<Value> for BlockedModule {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected BlockedModule"))
    }
}

#[derive(Debug, Clone)]
pub struct DependencyGraph {
    pub valid: bool,
    pub order: Vec<String>,
    pub blocked: Vec<BlockedModule>,
    pub cycles: Vec<Vec<String>>,
    pub edges: Vec<DependencyEdge>,
}

impl Decode for DependencyGraph {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            valid: Decode::field(&mut row, "valid")?,
            order: Decode::field(&mut row, "order")?,
            blocked: Decode::field(&mut row, "blocked")?,
            cycles: Decode::field(&mut row, "cycles")?,
            edges: Decode::field(&mut row, "edges")?,
        })
    }
}

impl TryFrom<Value> for DependencyGraph {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected DependencyGraph"))
    }
}

#[derive(Debug, Clone)]
pub struct ContractEntry {
    pub module: String,
    pub capability: String,
    pub method: String,
    pub version: Option<String>,
    pub contract: Object,
}

impl Decode for ContractEntry {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            capability: Decode::field(&mut row, "capability")?,
            method: Decode::field(&mut row, "method")?,
            version: Decode::field(&mut row, "version")?,
            contract: Decode::field(&mut row, "contract")?,
        })
    }
}

impl TryFrom<Value> for ContractEntry {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ContractEntry"))
    }
}

#[derive(Debug, Clone)]
pub struct ContractCoverage {
    pub module: String,
    pub declared_methods: u64,
    pub covered: u64,
    pub unversioned_providers: u64,
}

impl Decode for ContractCoverage {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            declared_methods: Decode::field(&mut row, "declaredMethods")?,
            covered: Decode::field(&mut row, "covered")?,
            unversioned_providers: Decode::field(&mut row, "unversionedProviders")?,
        })
    }
}

impl TryFrom<Value> for ContractCoverage {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ContractCoverage"))
    }
}

#[derive(Debug, Clone)]
pub struct ContractList {
    pub declared_methods: u64,
    pub covered: u64,
    pub result_only: Option<u64>,
    pub contracts: Vec<ContractEntry>,
    pub modules: Option<Vec<ContractCoverage>>,
}

impl Decode for ContractList {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            declared_methods: Decode::field(&mut row, "declaredMethods")?,
            covered: Decode::field(&mut row, "covered")?,
            result_only: Decode::field(&mut row, "resultOnly")?,
            contracts: Decode::field(&mut row, "contracts")?,
            modules: Decode::field(&mut row, "modules")?,
        })
    }
}

impl TryFrom<Value> for ContractList {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ContractList"))
    }
}

#[derive(Debug, Clone)]
pub struct ContractChange {
    pub module: String,
    pub capability: Option<String>,
    pub method: Option<String>,
    pub severity: String,
    pub code: String,
    pub before_version: Option<String>,
    pub after_version: Option<String>,
    pub major_increased: Option<bool>,
}

impl Decode for ContractChange {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            capability: Decode::field(&mut row, "capability")?,
            method: Decode::field(&mut row, "method")?,
            severity: Decode::field(&mut row, "severity")?,
            code: Decode::field(&mut row, "code")?,
            before_version: Decode::field(&mut row, "beforeVersion")?,
            after_version: Decode::field(&mut row, "afterVersion")?,
            major_increased: Decode::field(&mut row, "majorIncreased")?,
        })
    }
}

impl TryFrom<Value> for ContractChange {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ContractChange"))
    }
}

#[derive(Debug, Clone)]
pub struct ContractDiff {
    pub breaking: u64,
    pub review: u64,
    pub compatible: u64,
    pub without_major_increase: u64,
    pub unknown_baseline_versions: u64,
    pub changes: Vec<ContractChange>,
}

impl Decode for ContractDiff {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            breaking: Decode::field(&mut row, "breaking")?,
            review: Decode::field(&mut row, "review")?,
            compatible: Decode::field(&mut row, "compatible")?,
            without_major_increase: Decode::field(&mut row, "withoutMajorIncrease")?,
            unknown_baseline_versions: Decode::field(&mut row, "unknownBaselineVersions")?,
            changes: Decode::field(&mut row, "changes")?,
        })
    }
}

impl TryFrom<Value> for ContractDiff {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ContractDiff"))
    }
}

#[derive(Debug, Clone)]
pub struct ContractCheck {
    pub valid: bool,
    pub checked_arguments: bool,
    pub checked_result: bool,
    pub deprecated: bool,
}

impl Decode for ContractCheck {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            valid: Decode::field(&mut row, "valid")?,
            checked_arguments: Decode::field(&mut row, "checkedArguments")?,
            checked_result: Decode::field(&mut row, "checkedResult")?,
            deprecated: Decode::field(&mut row, "deprecated")?,
        })
    }
}

impl TryFrom<Value> for ContractCheck {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ContractCheck"))
    }
}

#[derive(Debug, Clone)]
pub struct GovernanceReport {
    pub permissions: PermissionAudit,
    pub dependencies: DependencyGraph,
    pub contracts: ContractList,
}

impl Decode for GovernanceReport {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            permissions: Decode::field(&mut row, "permissions")?,
            dependencies: Decode::field(&mut row, "dependencies")?,
            contracts: Decode::field(&mut row, "contracts")?,
        })
    }
}

impl TryFrom<Value> for GovernanceReport {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected GovernanceReport"))
    }
}

#[derive(Debug, Clone)]
pub struct StorageInfo {
    pub module: String,
    pub revision: u64,
    pub used_bytes: u64,
    pub quota_bytes: u64,
    pub max_keys: u64,
    pub max_value_bytes: u64,
    pub keys: Vec<String>,
}

impl Decode for StorageInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            revision: Decode::field(&mut row, "revision")?,
            used_bytes: Decode::field(&mut row, "usedBytes")?,
            quota_bytes: Decode::field(&mut row, "quotaBytes")?,
            max_keys: Decode::field(&mut row, "maxKeys")?,
            max_value_bytes: Decode::field(&mut row, "maxValueBytes")?,
            keys: Decode::field(&mut row, "keys")?,
        })
    }
}

impl TryFrom<Value> for StorageInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected StorageInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct StorageValue {
    pub module: String,
    pub revision: u64,
    pub key: String,
    pub value: Value,
}

impl Decode for StorageValue {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            revision: Decode::field(&mut row, "revision")?,
            key: Decode::field(&mut row, "key")?,
            value: Decode::field(&mut row, "value")?,
        })
    }
}

impl TryFrom<Value> for StorageValue {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected StorageValue"))
    }
}

#[derive(Debug, Clone)]
pub struct StorageChange {
    pub module: String,
    pub revision: u64,
    pub changed: bool,
    pub used_bytes: u64,
}

impl Decode for StorageChange {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            revision: Decode::field(&mut row, "revision")?,
            changed: Decode::field(&mut row, "changed")?,
            used_bytes: Decode::field(&mut row, "usedBytes")?,
        })
    }
}

impl TryFrom<Value> for StorageChange {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected StorageChange"))
    }
}

#[derive(Debug, Clone)]
pub struct LogReceipt {
    pub seq: u64,
    pub rotated: u64,
}

impl Decode for LogReceipt {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            seq: Decode::field(&mut row, "seq")?,
            rotated: Decode::field(&mut row, "rotated")?,
        })
    }
}

impl TryFrom<Value> for LogReceipt {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected LogReceipt"))
    }
}

#[derive(Debug, Clone)]
pub struct LogRecord {
    pub seq: u64,
    pub time_ms: u64,
    pub level: String,
    pub message: String,
    pub fields: Object,
    pub module: Option<String>,
}

impl Decode for LogRecord {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            seq: Decode::field(&mut row, "seq")?,
            time_ms: Decode::field(&mut row, "timeMs")?,
            level: Decode::field(&mut row, "level")?,
            message: Decode::field(&mut row, "message")?,
            fields: Decode::field(&mut row, "fields")?,
            module: Decode::field(&mut row, "module")?,
        })
    }
}

impl TryFrom<Value> for LogRecord {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected LogRecord"))
    }
}

#[derive(Debug, Clone)]
pub struct LogPage {
    pub module: String,
    pub oldest: Option<u64>,
    pub cursor: u64,
    pub more: bool,
    pub gap: bool,
    pub entries: Vec<LogRecord>,
}

impl Decode for LogPage {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            oldest: Decode::field(&mut row, "oldest")?,
            cursor: Decode::field(&mut row, "cursor")?,
            more: Decode::field(&mut row, "more")?,
            gap: Decode::field(&mut row, "gap")?,
            entries: Decode::field(&mut row, "entries")?,
        })
    }
}

impl TryFrom<Value> for LogPage {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected LogPage"))
    }
}

#[derive(Debug, Clone)]
pub struct LogExport {
    pub module: String,
    pub oldest: Option<u64>,
    pub cursor: u64,
    pub more: bool,
    pub gap: bool,
    pub jsonl: String,
}

impl Decode for LogExport {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            oldest: Decode::field(&mut row, "oldest")?,
            cursor: Decode::field(&mut row, "cursor")?,
            more: Decode::field(&mut row, "more")?,
            gap: Decode::field(&mut row, "gap")?,
            jsonl: Decode::field(&mut row, "jsonl")?,
        })
    }
}

impl TryFrom<Value> for LogExport {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected LogExport"))
    }
}

#[derive(Debug, Clone)]
pub struct LogSearch {
    pub entries: Vec<LogRecord>,
    pub cursors: Object,
    pub gaps: Vec<String>,
    pub more: bool,
}

impl Decode for LogSearch {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            entries: Decode::field(&mut row, "entries")?,
            cursors: Decode::field(&mut row, "cursors")?,
            gaps: Decode::field(&mut row, "gaps")?,
            more: Decode::field(&mut row, "more")?,
        })
    }
}

impl TryFrom<Value> for LogSearch {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected LogSearch"))
    }
}

#[derive(Debug, Clone)]
pub struct LogTail {
    pub module: String,
    pub lines: Vec<String>,
    pub truncated: bool,
}

impl Decode for LogTail {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            lines: Decode::field(&mut row, "lines")?,
            truncated: Decode::field(&mut row, "truncated")?,
        })
    }
}

impl TryFrom<Value> for LogTail {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected LogTail"))
    }
}

#[derive(Debug, Clone)]
pub struct BackupArchive {
    pub sha256: String,
    pub body: String,
}

impl Decode for BackupArchive {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            sha256: Decode::field(&mut row, "sha256")?,
            body: Decode::field(&mut row, "body")?,
        })
    }
}

impl TryFrom<Value> for BackupArchive {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected BackupArchive"))
    }
}

#[derive(Debug, Clone)]
pub struct BackupCheck {
    pub module: String,
    pub schema_version: u64,
    pub created_ms: u64,
    pub keys: Vec<String>,
    pub valid: bool,
}

impl Decode for BackupCheck {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            schema_version: Decode::field(&mut row, "schemaVersion")?,
            created_ms: Decode::field(&mut row, "createdMs")?,
            keys: Decode::field(&mut row, "keys")?,
            valid: Decode::field(&mut row, "valid")?,
        })
    }
}

impl TryFrom<Value> for BackupCheck {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected BackupCheck"))
    }
}

#[derive(Debug, Clone)]
pub struct FieldChange {
    pub key: String,
    pub before: Value,
    pub after: Value,
}

impl Decode for FieldChange {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            key: Decode::field(&mut row, "key")?,
            before: Decode::field(&mut row, "before")?,
            after: Decode::field(&mut row, "after")?,
        })
    }
}

impl TryFrom<Value> for FieldChange {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected FieldChange"))
    }
}

#[derive(Debug, Clone)]
pub struct BackupPreview {
    pub snapshot: ConfigSnapshot,
    pub changes: Vec<FieldChange>,
}

impl Decode for BackupPreview {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            snapshot: Decode::field(&mut row, "snapshot")?,
            changes: Decode::field(&mut row, "changes")?,
        })
    }
}

impl TryFrom<Value> for BackupPreview {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected BackupPreview"))
    }
}

#[derive(Debug, Clone)]
pub struct ConfigSnapshot {
    pub module: String,
    pub schema_version: u64,
    pub revision: u64,
    pub values: Object,
    pub restore_digest: Option<String>,
}

impl Decode for ConfigSnapshot {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            schema_version: Decode::field(&mut row, "schemaVersion")?,
            revision: Decode::field(&mut row, "revision")?,
            values: Decode::field(&mut row, "values")?,
            restore_digest: Decode::field(&mut row, "restoreDigest")?,
        })
    }
}

impl TryFrom<Value> for ConfigSnapshot {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ConfigSnapshot"))
    }
}

#[derive(Debug, Clone)]
pub struct ConfigChange {
    pub revision: u64,
    pub changed: bool,
    pub commit: Option<String>,
}

impl Decode for ConfigChange {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            revision: Decode::field(&mut row, "revision")?,
            changed: Decode::field(&mut row, "changed")?,
            commit: Decode::field(&mut row, "commit")?,
        })
    }
}

impl TryFrom<Value> for ConfigChange {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ConfigChange"))
    }
}

#[derive(Debug, Clone)]
pub struct ConfigCheck {
    pub valid: bool,
    pub schema_version: u64,
}

impl Decode for ConfigCheck {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            valid: Decode::field(&mut row, "valid")?,
            schema_version: Decode::field(&mut row, "schemaVersion")?,
        })
    }
}

impl TryFrom<Value> for ConfigCheck {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ConfigCheck"))
    }
}

#[derive(Debug, Clone)]
pub struct ConfigMigration {
    pub schema_version: u64,
    pub values: Object,
}

impl Decode for ConfigMigration {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            schema_version: Decode::field(&mut row, "schemaVersion")?,
            values: Decode::field(&mut row, "values")?,
        })
    }
}

impl TryFrom<Value> for ConfigMigration {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ConfigMigration"))
    }
}

#[derive(Debug, Clone)]
pub struct ConfigRevision {
    pub revision: u64,
    pub stage: String,
    pub schema_version: u64,
    pub keys: Vec<String>,
}

impl Decode for ConfigRevision {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            revision: Decode::field(&mut row, "revision")?,
            stage: Decode::field(&mut row, "stage")?,
            schema_version: Decode::field(&mut row, "schemaVersion")?,
            keys: Decode::field(&mut row, "keys")?,
        })
    }
}

impl TryFrom<Value> for ConfigRevision {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ConfigRevision"))
    }
}

#[derive(Debug, Clone)]
pub struct ConfigHistory {
    pub revision: u64,
    pub history: Vec<ConfigRevision>,
}

impl Decode for ConfigHistory {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            revision: Decode::field(&mut row, "revision")?,
            history: Decode::field(&mut row, "history")?,
        })
    }
}

impl TryFrom<Value> for ConfigHistory {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ConfigHistory"))
    }
}

#[derive(Debug, Clone)]
pub struct ConfigRollback {
    pub revision: u64,
    pub reverted: u64,
}

impl Decode for ConfigRollback {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            revision: Decode::field(&mut row, "revision")?,
            reverted: Decode::field(&mut row, "reverted")?,
        })
    }
}

impl TryFrom<Value> for ConfigRollback {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ConfigRollback"))
    }
}

#[derive(Debug, Clone)]
pub struct TaskJob {
    pub kind: String,
    pub module: Option<String>,
    pub capability: Option<String>,
    pub method: Option<String>,
    pub event: Option<String>,
}

impl Decode for TaskJob {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            kind: Decode::field(&mut row, "kind")?,
            module: Decode::field(&mut row, "module")?,
            capability: Decode::field(&mut row, "capability")?,
            method: Decode::field(&mut row, "method")?,
            event: Decode::field(&mut row, "event")?,
        })
    }
}

impl TryFrom<Value> for TaskJob {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected TaskJob"))
    }
}

#[derive(Debug, Clone)]
pub struct TaskInfo {
    pub id: u64,
    pub job: TaskJob,
    pub state: String,
    pub progress: u64,
    pub created_ms: u64,
    pub updated_ms: u64,
    pub result: Option<Value>,
    pub error: Option<String>,
}

impl Decode for TaskInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            id: Decode::field(&mut row, "id")?,
            job: Decode::field(&mut row, "job")?,
            state: Decode::field(&mut row, "state")?,
            progress: Decode::field(&mut row, "progress")?,
            created_ms: Decode::field(&mut row, "createdMs")?,
            updated_ms: Decode::field(&mut row, "updatedMs")?,
            result: Decode::field(&mut row, "result")?,
            error: Decode::field(&mut row, "error")?,
        })
    }
}

impl TryFrom<Value> for TaskInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected TaskInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct TaskList {
    pub tasks: Vec<TaskInfo>,
}

impl Decode for TaskList {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self { tasks: Decode::field(&mut row, "tasks")? })
    }
}

impl TryFrom<Value> for TaskList {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected TaskList"))
    }
}

#[derive(Debug, Clone)]
pub struct TaskPage {
    pub tasks: Vec<TaskInfo>,
    pub cursor: u64,
    pub more: bool,
    pub gap: bool,
}

impl Decode for TaskPage {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            tasks: Decode::field(&mut row, "tasks")?,
            cursor: Decode::field(&mut row, "cursor")?,
            more: Decode::field(&mut row, "more")?,
            gap: Decode::field(&mut row, "gap")?,
        })
    }
}

impl TryFrom<Value> for TaskPage {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected TaskPage"))
    }
}

#[derive(Debug, Clone)]
pub struct TaskCounts {
    pub total: u64,
    pub active: u64,
    pub failed: u64,
}

impl Decode for TaskCounts {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            total: Decode::field(&mut row, "total")?,
            active: Decode::field(&mut row, "active")?,
            failed: Decode::field(&mut row, "failed")?,
        })
    }
}

impl TryFrom<Value> for TaskCounts {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected TaskCounts"))
    }
}

#[derive(Debug, Clone)]
pub struct EventCounts {
    pub pending: u64,
    pub delivered: u64,
    pub confirmed: u64,
    pub dead: u64,
}

impl Decode for EventCounts {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            pending: Decode::field(&mut row, "pending")?,
            delivered: Decode::field(&mut row, "delivered")?,
            confirmed: Decode::field(&mut row, "confirmed")?,
            dead: Decode::field(&mut row, "dead")?,
        })
    }
}

impl TryFrom<Value> for EventCounts {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected EventCounts"))
    }
}

#[derive(Debug, Clone)]
pub struct EventRef {
    pub seq: u64,
    pub event: String,
    pub attempts: Option<u64>,
}

impl Decode for EventRef {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            seq: Decode::field(&mut row, "seq")?,
            event: Decode::field(&mut row, "event")?,
            attempts: Decode::field(&mut row, "attempts")?,
        })
    }
}

impl TryFrom<Value> for EventRef {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected EventRef"))
    }
}

#[derive(Debug, Clone)]
pub struct EventSummary {
    pub counts: EventCounts,
    pub dead: Vec<EventRef>,
    pub delivered: Vec<EventRef>,
}

impl Decode for EventSummary {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            counts: Decode::field(&mut row, "counts")?,
            dead: Decode::field(&mut row, "dead")?,
            delivered: Decode::field(&mut row, "delivered")?,
        })
    }
}

impl TryFrom<Value> for EventSummary {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected EventSummary"))
    }
}

#[derive(Debug, Clone)]
pub struct EventRecord {
    pub seq: u64,
    pub event: String,
    pub source: String,
    pub payload: Value,
    pub delivered: bool,
    pub deliveries: Vec<Value>,
    pub idempotency_key: Option<String>,
    pub attempts: u64,
    pub confirmed: bool,
    pub dead_letter: bool,
}

impl Decode for EventRecord {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            seq: Decode::field(&mut row, "seq")?,
            event: Decode::field(&mut row, "event")?,
            source: Decode::field(&mut row, "source")?,
            payload: Decode::field(&mut row, "payload")?,
            delivered: Decode::field(&mut row, "delivered")?,
            deliveries: Decode::field(&mut row, "deliveries")?,
            idempotency_key: Decode::field(&mut row, "idempotency_key")?,
            attempts: Decode::field(&mut row, "attempts")?,
            confirmed: Decode::field(&mut row, "confirmed")?,
            dead_letter: Decode::field(&mut row, "deadLetter")?,
        })
    }
}

impl TryFrom<Value> for EventRecord {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected EventRecord"))
    }
}

#[derive(Debug, Clone)]
pub struct EventQueue {
    pub events: Vec<EventRecord>,
}

impl Decode for EventQueue {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self { events: Decode::field(&mut row, "events")? })
    }
}

impl TryFrom<Value> for EventQueue {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected EventQueue"))
    }
}

#[derive(Debug, Clone)]
pub struct EventPage {
    pub events: Vec<EventRecord>,
    pub cursor: u64,
    pub more: bool,
    pub gap: bool,
}

impl Decode for EventPage {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            events: Decode::field(&mut row, "events")?,
            cursor: Decode::field(&mut row, "cursor")?,
            more: Decode::field(&mut row, "more")?,
            gap: Decode::field(&mut row, "gap")?,
        })
    }
}

impl TryFrom<Value> for EventPage {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected EventPage"))
    }
}

#[derive(Debug, Clone)]
pub struct Subscription {
    pub module: String,
    pub event: String,
    pub priority: i64,
    pub filter: Option<Object>,
}

impl Decode for Subscription {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            event: Decode::field(&mut row, "event")?,
            priority: Decode::field(&mut row, "priority")?,
            filter: Decode::field(&mut row, "filter")?,
        })
    }
}

impl TryFrom<Value> for Subscription {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected Subscription"))
    }
}

#[derive(Debug, Clone)]
pub struct Subscriptions {
    pub subscriptions: Vec<Subscription>,
}

impl Decode for Subscriptions {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self { subscriptions: Decode::field(&mut row, "subscriptions")? })
    }
}

impl TryFrom<Value> for Subscriptions {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected Subscriptions"))
    }
}

#[derive(Debug, Clone)]
pub struct MetricGroup {
    pub operation: String,
    pub minute_ms: Option<u64>,
    pub calls: u64,
    pub failures: u64,
    pub timeouts: u64,
    pub success_rate: f64,
    pub mean_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
}

impl Decode for MetricGroup {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            operation: Decode::field(&mut row, "operation")?,
            minute_ms: Decode::field(&mut row, "minuteMs")?,
            calls: Decode::field(&mut row, "calls")?,
            failures: Decode::field(&mut row, "failures")?,
            timeouts: Decode::field(&mut row, "timeouts")?,
            success_rate: Decode::field(&mut row, "successRate")?,
            mean_us: Decode::field(&mut row, "meanUs")?,
            p50_us: Decode::field(&mut row, "p50Us")?,
            p95_us: Decode::field(&mut row, "p95Us")?,
            p99_us: Decode::field(&mut row, "p99Us")?,
        })
    }
}

impl TryFrom<Value> for MetricGroup {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected MetricGroup"))
    }
}

#[derive(Debug, Clone)]
pub struct MetricsReport {
    pub enabled: bool,
    pub capacity: u64,
    pub samples: u64,
    pub groups: Vec<MetricGroup>,
}

impl Decode for MetricsReport {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            enabled: Decode::field(&mut row, "enabled")?,
            capacity: Decode::field(&mut row, "capacity")?,
            samples: Decode::field(&mut row, "samples")?,
            groups: Decode::field(&mut row, "groups")?,
        })
    }
}

impl TryFrom<Value> for MetricsReport {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected MetricsReport"))
    }
}

#[derive(Debug, Clone)]
pub struct MetricsState {
    pub enabled: bool,
}

impl Decode for MetricsState {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self { enabled: Decode::field(&mut row, "enabled")? })
    }
}

impl TryFrom<Value> for MetricsState {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected MetricsState"))
    }
}

#[derive(Debug, Clone)]
pub struct ScheduleSpec {
    pub module: String,
    pub capability: String,
    pub method: String,
    pub delay_sec: u64,
    pub every_sec: Option<u64>,
    pub after_task: Option<u64>,
    pub retries: u64,
}

impl Decode for ScheduleSpec {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            capability: Decode::field(&mut row, "capability")?,
            method: Decode::field(&mut row, "method")?,
            delay_sec: Decode::field(&mut row, "delaySec")?,
            every_sec: Decode::field(&mut row, "everySec")?,
            after_task: Decode::field(&mut row, "afterTask")?,
            retries: Decode::field(&mut row, "retries")?,
        })
    }
}

impl TryFrom<Value> for ScheduleSpec {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ScheduleSpec"))
    }
}

#[derive(Debug, Clone)]
pub struct Schedule {
    pub id: u64,
    pub spec: ScheduleSpec,
    pub paused: bool,
    pub next_ms: Option<u64>,
    pub task_id: Option<u64>,
    pub waiting: bool,
    pub retries_used: u64,
    pub last: String,
}

impl Decode for Schedule {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            id: Decode::field(&mut row, "id")?,
            spec: Decode::field(&mut row, "spec")?,
            paused: Decode::field(&mut row, "paused")?,
            next_ms: Decode::field(&mut row, "nextMs")?,
            task_id: Decode::field(&mut row, "taskId")?,
            waiting: Decode::field(&mut row, "waiting")?,
            retries_used: Decode::field(&mut row, "retriesUsed")?,
            last: Decode::field(&mut row, "last")?,
        })
    }
}

impl TryFrom<Value> for Schedule {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected Schedule"))
    }
}

#[derive(Debug, Clone)]
pub struct ScheduleList {
    pub plans: Vec<Schedule>,
}

impl Decode for ScheduleList {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self { plans: Decode::field(&mut row, "plans")? })
    }
}

impl TryFrom<Value> for ScheduleList {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ScheduleList"))
    }
}

#[derive(Debug, Clone)]
pub struct ScheduleAction {
    pub schedule: u64,
    pub action: String,
}

impl Decode for ScheduleAction {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            schedule: Decode::field(&mut row, "schedule")?,
            action: Decode::field(&mut row, "action")?,
        })
    }
}

impl TryFrom<Value> for ScheduleAction {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ScheduleAction"))
    }
}

#[derive(Debug, Clone)]
pub struct StartedTask {
    pub schedule: u64,
    pub task: u64,
}

impl Decode for StartedTask {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            schedule: Decode::field(&mut row, "schedule")?,
            task: Decode::field(&mut row, "task")?,
        })
    }
}

impl TryFrom<Value> for StartedTask {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected StartedTask"))
    }
}

#[derive(Debug, Clone)]
pub struct ScheduleTick {
    pub started: Vec<StartedTask>,
    pub plans: Vec<Schedule>,
}

impl Decode for ScheduleTick {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            started: Decode::field(&mut row, "started")?,
            plans: Decode::field(&mut row, "plans")?,
        })
    }
}

impl TryFrom<Value> for ScheduleTick {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ScheduleTick"))
    }
}

#[derive(Debug, Clone)]
pub struct ServicePlan {
    pub valid: bool,
    pub target: Option<String>,
    pub order: Vec<String>,
    pub blocked: Vec<String>,
    pub issues: Vec<Issue>,
}

impl Decode for ServicePlan {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            valid: Decode::field(&mut row, "valid")?,
            target: Decode::field(&mut row, "target")?,
            order: Decode::field(&mut row, "order")?,
            blocked: Decode::field(&mut row, "blocked")?,
            issues: Decode::field(&mut row, "issues")?,
        })
    }
}

impl TryFrom<Value> for ServicePlan {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ServicePlan"))
    }
}

#[derive(Debug, Clone)]
pub struct ServiceInfo {
    pub module: String,
    pub name: String,
    pub valid: bool,
    pub probe: Option<Object>,
    pub actions: Vec<String>,
    pub version: String,
    pub depends_on: Vec<String>,
}

impl Decode for ServiceInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            name: Decode::field(&mut row, "name")?,
            valid: Decode::field(&mut row, "valid")?,
            probe: Decode::field(&mut row, "probe")?,
            actions: Decode::field(&mut row, "actions")?,
            version: Decode::field(&mut row, "version")?,
            depends_on: Decode::field(&mut row, "dependsOn")?,
        })
    }
}

impl TryFrom<Value> for ServiceInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ServiceInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct ServiceList {
    pub services: Vec<ServiceInfo>,
}

impl Decode for ServiceList {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self { services: Decode::field(&mut row, "services")? })
    }
}

impl TryFrom<Value> for ServiceList {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ServiceList"))
    }
}

#[derive(Debug, Clone)]
pub struct Diagnostics {
    pub modules: u64,
    pub providers: u64,
    pub service_plan: ServicePlan,
    pub tasks: Option<TaskCounts>,
    pub events: Option<EventCounts>,
    pub conflict_count: u64,
    pub issues: Vec<Issue>,
}

impl Decode for Diagnostics {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            modules: Decode::field(&mut row, "modules")?,
            providers: Decode::field(&mut row, "providers")?,
            service_plan: Decode::field(&mut row, "servicePlan")?,
            tasks: Decode::field(&mut row, "tasks")?,
            events: Decode::field(&mut row, "events")?,
            conflict_count: Decode::field(&mut row, "conflictCount")?,
            issues: Decode::field(&mut row, "issues")?,
        })
    }
}

impl TryFrom<Value> for Diagnostics {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected Diagnostics"))
    }
}

#[derive(Debug, Clone)]
pub struct SystemInfo {
    pub name: String,
    pub version: String,
    pub version_code: u64,
    pub api_version: u64,
    pub root: bool,
}

impl Decode for SystemInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            name: Decode::field(&mut row, "name")?,
            version: Decode::field(&mut row, "version")?,
            version_code: Decode::field(&mut row, "versionCode")?,
            api_version: Decode::field(&mut row, "apiVersion")?,
            root: Decode::field(&mut row, "root")?,
        })
    }
}

impl TryFrom<Value> for SystemInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected SystemInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct ModuleInfo {
    pub id: String,
    pub name: String,
    pub directory: String,
    pub author: String,
    pub description: String,
    pub enabled: bool,
    pub has_web_ui: bool,
    pub pending_update: bool,
    pub api_version: u64,
    pub version: String,
    pub version_code: u64,
    pub groups: Vec<String>,
    pub requires: Vec<String>,
    pub optional_requires: Vec<String>,
    pub conflicts: Vec<String>,
    pub provides: Object,
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub effective_capabilities: Vec<String>,
    pub optional_capabilities: Vec<String>,
}

impl Decode for ModuleInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            id: Decode::field(&mut row, "id")?,
            name: Decode::field(&mut row, "name")?,
            directory: Decode::field(&mut row, "directory")?,
            author: Decode::field(&mut row, "author")?,
            description: Decode::field(&mut row, "description")?,
            enabled: Decode::field(&mut row, "enabled")?,
            has_web_ui: Decode::field(&mut row, "hasWebUi")?,
            pending_update: Decode::field(&mut row, "pendingUpdate")?,
            api_version: Decode::field(&mut row, "apiVersion")?,
            version: Decode::field(&mut row, "version")?,
            version_code: Decode::field(&mut row, "versionCode")?,
            groups: Decode::field(&mut row, "groups")?,
            requires: Decode::field(&mut row, "requires")?,
            optional_requires: Decode::field(&mut row, "optionalRequires")?,
            conflicts: Decode::field(&mut row, "conflicts")?,
            provides: Decode::field(&mut row, "provides")?,
            valid: Decode::field(&mut row, "valid")?,
            errors: Decode::field(&mut row, "errors")?,
            warnings: Decode::field(&mut row, "warnings")?,
            effective_capabilities: Decode::field(&mut row, "effectiveCapabilities")?,
            optional_capabilities: Decode::field(&mut row, "optionalCapabilities")?,
        })
    }
}

impl TryFrom<Value> for ModuleInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ModuleInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct GroupInfo {
    pub id: String,
    pub title: String,
    pub description: String,
    pub order: i64,
    pub capabilities: Vec<String>,
    pub members: Vec<String>,
}

impl Decode for GroupInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            id: Decode::field(&mut row, "id")?,
            title: Decode::field(&mut row, "title")?,
            description: Decode::field(&mut row, "description")?,
            order: Decode::field(&mut row, "order")?,
            capabilities: Decode::field(&mut row, "capabilities")?,
            members: Decode::field(&mut row, "members")?,
        })
    }
}

impl TryFrom<Value> for GroupInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected GroupInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct ProviderInfo {
    pub module: String,
    pub capability: String,
    pub available: bool,
    pub module_only: bool,
    pub queries: Vec<String>,
    pub tasks: Vec<String>,
    pub transport: String,
    pub entry: String,
    pub classpath: Option<String>,
    pub class: Option<String>,
    pub binder_service: Option<String>,
    pub priority: i64,
    pub version: String,
    pub methods: Vec<String>,
}

impl Decode for ProviderInfo {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            module: Decode::field(&mut row, "module")?,
            capability: Decode::field(&mut row, "capability")?,
            available: Decode::field(&mut row, "available")?,
            module_only: Decode::field(&mut row, "moduleOnly")?,
            queries: Decode::field(&mut row, "queries")?,
            tasks: Decode::field(&mut row, "tasks")?,
            transport: Decode::field(&mut row, "transport")?,
            entry: Decode::field(&mut row, "entry")?,
            classpath: Decode::field(&mut row, "classpath")?,
            class: Decode::field(&mut row, "class")?,
            binder_service: Decode::field(&mut row, "binderService")?,
            priority: Decode::field(&mut row, "priority")?,
            version: Decode::field(&mut row, "version")?,
            methods: Decode::field(&mut row, "methods")?,
        })
    }
}

impl TryFrom<Value> for ProviderInfo {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ProviderInfo"))
    }
}

#[derive(Debug, Clone)]
pub struct ProviderHealth {
    pub providers: Vec<ProviderInfo>,
    pub count: u64,
}

impl Decode for ProviderHealth {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            providers: Decode::field(&mut row, "providers")?,
            count: Decode::field(&mut row, "count")?,
        })
    }
}

impl TryFrom<Value> for ProviderHealth {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ProviderHealth"))
    }
}

#[derive(Debug, Clone)]
pub struct ModuleList {
    pub modules: Vec<Object>,
    pub installed_count: u64,
}

impl Decode for ModuleList {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            modules: Decode::field(&mut row, "modules")?,
            installed_count: Decode::field(&mut row, "installedCount")?,
        })
    }
}

impl TryFrom<Value> for ModuleList {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected ModuleList"))
    }
}

#[derive(Debug, Clone)]
pub struct GroupList {
    pub groups: Vec<Object>,
}

impl Decode for GroupList {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self { groups: Decode::field(&mut row, "groups")? })
    }
}

impl TryFrom<Value> for GroupList {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected GroupList"))
    }
}

#[derive(Debug, Clone)]
pub struct DashboardSnapshot {
    pub modules_list: ModuleList,
    pub groups_list: GroupList,
    pub system_info: SystemInfo,
    pub zygisk_status: Object,
    pub zygisk_plan: Object,
}

impl Decode for DashboardSnapshot {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            modules_list: Decode::field(&mut row, "modules.list")?,
            groups_list: Decode::field(&mut row, "groups.list")?,
            system_info: Decode::field(&mut row, "system.info")?,
            zygisk_status: Decode::field(&mut row, "zygisk.status")?,
            zygisk_plan: Decode::field(&mut row, "zygisk.plan")?,
        })
    }
}

impl TryFrom<Value> for DashboardSnapshot {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected DashboardSnapshot"))
    }
}

#[derive(Debug, Clone)]
pub struct DashboardRuntime {
    pub diagnostics_summary: Section<Diagnostics>,
    pub services_list: Section<ServiceList>,
    pub tasks_list: Section<TaskList>,
    pub events_summary: Section<EventSummary>,
    pub metrics_summary: Section<MetricsReport>,
    pub scheduler_list: Section<ScheduleList>,
}

impl Decode for DashboardRuntime {
    fn decode(value: Value) -> Option<Self> {
        let mut row = Object::decode(value)?;
        Some(Self {
            diagnostics_summary: Decode::field(&mut row, "diagnostics.summary")?,
            services_list: Decode::field(&mut row, "services.list")?,
            tasks_list: Decode::field(&mut row, "tasks.list")?,
            events_summary: Decode::field(&mut row, "events.summary")?,
            metrics_summary: Decode::field(&mut row, "metrics.summary")?,
            scheduler_list: Decode::field(&mut row, "scheduler.list")?,
        })
    }
}

impl TryFrom<Value> for DashboardRuntime {
    type Error = ProviderError;
    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Self::decode(value)
            .ok_or_else(|| ProviderError::new("invalid_api_response", "Expected DashboardRuntime"))
    }
}

pub fn permissions_audit() -> Result<PermissionAudit, ProviderError> {
    super::permissions_audit()?.try_into()
}

pub fn permissions_check(
    caller: &str,
    capability: &str,
    method: &str,
) -> Result<PermissionDecision, ProviderError> {
    super::permissions_check(caller, capability, method)?.try_into()
}

pub fn versions_resolve(
    capability: &str,
    method: &str,
    range: &str,
) -> Result<PermissionDecision, ProviderError> {
    super::versions_resolve(capability, method, range)?.try_into()
}

pub fn dependencies_graph() -> Result<DependencyGraph, ProviderError> {
    super::dependencies_graph()?.try_into()
}

pub fn contracts_list() -> Result<ContractList, ProviderError> {
    super::contracts_list()?.try_into()
}

pub fn contracts_diff(baseline: &Value) -> Result<ContractDiff, ProviderError> {
    super::contracts_diff(baseline)?.try_into()
}

pub fn contracts_check(
    module: &str,
    capability: &str,
    method: &str,
    sample: &Value,
) -> Result<ContractCheck, ProviderError> {
    super::contracts_check(module, capability, method, sample)?.try_into()
}

pub fn governance_report() -> Result<GovernanceReport, ProviderError> {
    super::governance_report()?.try_into()
}

pub fn commands_list() -> Result<CommandCatalog, ProviderError> {
    super::commands_list()?.try_into()
}

pub fn storage_info(module: &str) -> Result<StorageInfo, ProviderError> {
    super::storage_info(module)?.try_into()
}

pub fn storage_get(module: &str, key: &str) -> Result<StorageValue, ProviderError> {
    super::storage_get(module, key)?.try_into()
}

pub fn storage_put(
    module: &str,
    key: &str,
    value: &Value,
    revision: Option<u64>,
) -> Result<StorageChange, ProviderError> {
    super::storage_put(module, key, value, revision)?.try_into()
}

pub fn storage_remove(
    module: &str,
    key: &str,
    revision: Option<u64>,
) -> Result<StorageChange, ProviderError> {
    super::storage_remove(module, key, revision)?.try_into()
}

pub fn log_append(
    module: &str,
    level: &str,
    message: &str,
    fields: &Value,
) -> Result<LogReceipt, ProviderError> {
    super::log_append(module, level, message, fields)?.try_into()
}

pub fn log_query(
    module: &str,
    minimum: &str,
    since: u64,
    limit: usize,
) -> Result<LogPage, ProviderError> {
    super::log_query(module, minimum, since, limit)?.try_into()
}

pub fn log_export(
    module: &str,
    minimum: &str,
    since: u64,
    limit: usize,
) -> Result<LogExport, ProviderError> {
    super::log_export(module, minimum, since, limit)?.try_into()
}

pub fn log_search(filter: &Value) -> Result<LogSearch, ProviderError> {
    super::log_search(filter)?.try_into()
}

pub fn log_tail(module: &str, limit: usize) -> Result<LogTail, ProviderError> {
    super::log_tail(module, limit)?.try_into()
}

pub fn backup_create(module: &str, keys: &[String]) -> Result<BackupArchive, ProviderError> {
    super::backup_create(module, keys)?.try_into()
}

pub fn backup_verify(module: &str, archive: &Value) -> Result<BackupCheck, ProviderError> {
    super::backup_verify(module, archive)?.try_into()
}

pub fn backup_preview(
    module: &str,
    archive: &Value,
    keys: &[String],
) -> Result<BackupPreview, ProviderError> {
    super::backup_preview(module, archive, keys)?.try_into()
}

pub fn backup_apply(
    module: &str,
    archive: &Value,
    snapshot: &Value,
    keys: &[String],
) -> Result<ConfigChange, ProviderError> {
    super::backup_apply(module, archive, snapshot, keys)?.try_into()
}

pub fn dashboard_snapshot() -> Result<DashboardSnapshot, ProviderError> {
    super::dashboard_snapshot()?.try_into()
}

pub fn dashboard_runtime() -> Result<DashboardRuntime, ProviderError> {
    super::dashboard_runtime()?.try_into()
}

pub fn diagnostics() -> Result<Diagnostics, ProviderError> {
    super::diagnostics()?.try_into()
}

pub fn service_plan(module: Option<&str>) -> Result<ServicePlan, ProviderError> {
    super::service_plan(module)?.try_into()
}

pub fn metrics_summary() -> Result<MetricsReport, ProviderError> {
    super::metrics_summary()?.try_into()
}

pub fn metrics_trend() -> Result<MetricsReport, ProviderError> {
    super::metrics_trend()?.try_into()
}

pub fn metrics_enable() -> Result<MetricsState, ProviderError> {
    super::metrics_enable()?.try_into()
}

pub fn metrics_disable() -> Result<MetricsState, ProviderError> {
    super::metrics_disable()?.try_into()
}

pub fn clear_metrics() -> Result<MetricsState, ProviderError> {
    super::clear_metrics()?.try_into()
}

pub fn create_schedule(spec: &Value) -> Result<Schedule, ProviderError> {
    super::create_schedule(spec)?.try_into()
}

pub fn schedules() -> Result<ScheduleList, ProviderError> {
    super::schedules()?.try_into()
}

pub fn pause_schedule(id: u64) -> Result<ScheduleAction, ProviderError> {
    super::pause_schedule(id)?.try_into()
}

pub fn resume_schedule(id: u64) -> Result<ScheduleAction, ProviderError> {
    super::resume_schedule(id)?.try_into()
}

pub fn remove_schedule(id: u64) -> Result<ScheduleAction, ProviderError> {
    super::remove_schedule(id)?.try_into()
}

pub fn tick_schedules() -> Result<ScheduleTick, ProviderError> {
    super::tick_schedules()?.try_into()
}

pub fn run_schedules(seconds: u64) -> Result<ScheduleTick, ProviderError> {
    super::run_schedules(seconds)?.try_into()
}

pub fn config_snapshot(module: &str) -> Result<ConfigSnapshot, ProviderError> {
    super::config_snapshot(module)?.try_into()
}

pub fn commit_config(
    module: &str,
    snapshot: &Value,
    changes: &Value,
) -> Result<ConfigChange, ProviderError> {
    super::commit_config(module, snapshot, changes)?.try_into()
}

pub fn validate_config(module: &str, changes: &Value) -> Result<ConfigCheck, ProviderError> {
    super::validate_config(module, changes)?.try_into()
}

pub fn config_transaction(
    module: &str,
    changes: &Value,
    revision: Option<u64>,
) -> Result<ConfigChange, ProviderError> {
    super::config_transaction(module, changes, revision)?.try_into()
}

pub fn migrate_config(
    module: &str,
    version: u32,
    changes: &Value,
) -> Result<ConfigMigration, ProviderError> {
    super::migrate_config(module, version, changes)?.try_into()
}

pub fn config_history(module: &str) -> Result<ConfigHistory, ProviderError> {
    super::config_history(module)?.try_into()
}

pub fn rollback_config(module: &str, revision: u64) -> Result<ConfigRollback, ProviderError> {
    super::rollback_config(module, revision)?.try_into()
}

pub fn start_task(module: &str, capability: &str, method: &str) -> Result<TaskInfo, ProviderError> {
    super::start_task(module, capability, method)?.try_into()
}

pub fn list_tasks() -> Result<TaskList, ProviderError> {
    super::list_tasks()?.try_into()
}

pub fn task(id: u64) -> Result<TaskInfo, ProviderError> {
    super::task(id)?.try_into()
}

pub fn cancel_task(id: u64) -> Result<TaskInfo, ProviderError> {
    super::cancel_task(id)?.try_into()
}

pub fn event_queue(
    since: u64,
    event: &str,
    status: Option<&str>,
) -> Result<EventQueue, ProviderError> {
    super::event_queue(since, event, status)?.try_into()
}

pub fn event_summary() -> Result<EventSummary, ProviderError> {
    super::event_summary()?.try_into()
}

pub fn event_subscriptions() -> Result<Subscriptions, ProviderError> {
    super::event_subscriptions()?.try_into()
}

pub fn dead_events(event: Option<&str>) -> Result<EventQueue, ProviderError> {
    super::dead_events(event)?.try_into()
}

pub fn acknowledge_event(seq: u64) -> Result<EventRecord, ProviderError> {
    super::acknowledge_event(seq)?.try_into()
}

pub fn retry_event(seq: u64) -> Result<EventRecord, ProviderError> {
    super::retry_event(seq)?.try_into()
}

pub fn retry_dead_event(seq: u64) -> Result<EventRecord, ProviderError> {
    super::retry_dead_event(seq)?.try_into()
}

pub fn list_modules() -> Result<ModuleList, ProviderError> {
    super::list_modules()?.try_into()
}

pub fn get_module(module: &str) -> Result<ModuleInfo, ProviderError> {
    super::get_module(module)?.try_into()
}

pub fn list_groups() -> Result<GroupList, ProviderError> {
    super::list_groups()?.try_into()
}

pub fn get_group(group: &str) -> Result<GroupInfo, ProviderError> {
    super::get_group(group)?.try_into()
}

pub fn list_services() -> Result<ServiceList, ProviderError> {
    super::list_services()?.try_into()
}

pub fn get_service_info(module: &str) -> Result<ServiceInfo, ProviderError> {
    super::get_service_info(module)?.try_into()
}

pub fn provider_health(capability: Option<&str>) -> Result<ProviderHealth, ProviderError> {
    super::provider_health(capability)?.try_into()
}

pub fn event_page(filter: &Value) -> Result<EventPage, ProviderError> {
    super::event_page(filter)?.try_into()
}

pub fn task_page(filter: &Value) -> Result<TaskPage, ProviderError> {
    super::task_page(filter)?.try_into()
}

pub fn get_menu(group: &str, page: Option<&str>) -> Result<MenuPage, ProviderError> {
    super::get_menu(group, page)?.try_into()
}

pub fn list_apps(module: &str) -> Result<ProviderReply, ProviderError> {
    super::list_apps(module)?.try_into()
}

pub fn app_detail(module: &str, package_name: &str) -> Result<ProviderReply, ProviderError> {
    super::app_detail(module, package_name)?.try_into()
}

pub fn module_status(module: &str) -> Result<ProviderReply, ProviderError> {
    super::module_status(module)?.try_into()
}

pub fn read_logs(module: &str, extra: &[String]) -> Result<ProviderReply, ProviderError> {
    super::read_logs(module, extra)?.try_into()
}

pub fn export_backup(module: &str, extra: &[String]) -> Result<ProviderReply, ProviderError> {
    super::export_backup(module, extra)?.try_into()
}

pub fn check_update(module: &str) -> Result<ProviderReply, ProviderError> {
    super::check_update(module)?.try_into()
}

pub fn list_hooks() -> Result<HookList, ProviderError> {
    super::list_hooks()?.try_into()
}
// END GENERATED COMMANDS
