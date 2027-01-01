//! One atomic, bounded JSON document per registered module.
use crate::{contract::ApiError, registry::Registry, state};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const MAX_BYTES: usize = 256 * 1024;
const MAX_VALUE: usize = 32 * 1024;
const MAX_KEYS: usize = 128;

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Store {
    revision: u64,
    values: BTreeMap<String, Value>,
}

fn check_key(key: &str) -> Result<(), ApiError> {
    if key.is_empty()
        || key.len() > 64
        || !key.as_bytes()[0].is_ascii_alphanumeric()
        || !key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(ApiError::new("invalid_storage_key", "use 1..64 ASCII identifier characters"));
    }
    Ok(())
}

pub fn inspect(r: &Registry, id: &str, key: Option<&str>) -> Result<Value, ApiError> {
    let store: Store = state::load(&state::module_file(r, id, state::Area::Storage)?)?;
    if let Some(key) = key {
        check_key(key)?;
        let value =
            store.values.get(key).ok_or_else(|| ApiError::new("storage_key_missing", key))?;
        return Ok(json!({"module":id,"revision":store.revision,"key":key,"value":value}));
    }
    Ok(json!({"module":id,"revision":store.revision,"usedBytes":store.values_size(),
        "quotaBytes":MAX_BYTES,"maxKeys":MAX_KEYS,"maxValueBytes":MAX_VALUE,
        "keys":store.values.keys().collect::<Vec<_>>()}))
}

impl Store {
    fn values_size(&self) -> usize {
        serde_json::to_vec(&self.values).expect("JSON values are serializable").len()
    }
}

/// None deletes. Some(null) is a real JSON value.
pub fn write(
    r: &Registry,
    id: &str,
    key: &str,
    value: Option<Value>,
    expected: Option<u64>,
) -> Result<Value, ApiError> {
    check_key(key)?;
    let path = state::module_file(r, id, state::Area::Storage)?;
    let _lock = state::lock(&path.with_extension("lock"), None)?;
    let mut store: Store = state::load(&path)?;
    if expected.is_some_and(|rev| rev != store.revision) {
        return Err(ApiError::new("storage_conflict", "revision mismatch"));
    }
    let changed = if let Some(value) = value {
        state::check_depth(&value)?;
        if value.to_string().len() > MAX_VALUE {
            return Err(ApiError::new("storage_quota", "value exceeds 32 KiB"));
        }
        let changed = store.values.get(key) != Some(&value);
        store.values.insert(key.to_owned(), value);
        changed
    } else {
        store.values.remove(key).is_some()
    };
    if store.values.len() > MAX_KEYS || store.values_size() > MAX_BYTES {
        return Err(ApiError::new("storage_quota", "module quota exceeded"));
    }
    if changed {
        store.revision = store
            .revision
            .checked_add(1)
            .ok_or_else(|| ApiError::new("storage_quota", "revision exhausted"))?;
        state::save(&path, &store)?;
    }
    Ok(
        json!({"module":id,"revision":store.revision,"changed":changed,"usedBytes":store.values_size()}),
    )
}
