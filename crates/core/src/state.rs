//! Local, root-owned metadata. Writers hold a stable sidecar lock during replacement.
use crate::contract::ApiError;
use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn dir() -> PathBuf {
    std::env::var_os("CHIRIBANA_STATE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/data/adb/chiribana"))
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn io(e: std::io::Error) -> ApiError {
    ApiError::new("state_io", e.to_string())
}

pub(crate) fn open(path: &Path, truncate: bool) -> Result<File, ApiError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io)?;
    }
    let mut opt = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opt.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    opt.read(true).write(true).truncate(truncate).create(true).open(path).map_err(io)
}

pub fn lock(path: &Path, busy: Option<&str>) -> Result<File, ApiError> {
    let f = open(path, false)?;
    if let Some(code) = busy {
        match f.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(ApiError::new(code, "operation already running"))
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(io(e)),
        }
    } else {
        f.lock().map_err(io)?;
    }
    Ok(f)
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> Result<T, ApiError> {
    let mut opt = OpenOptions::new();
    opt.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opt.custom_flags(libc::O_NOFOLLOW);
    }
    match opt.open(path).and_then(|mut file| {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut bytes)?;
        Ok(bytes)
    }) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| ApiError::new("state_invalid", e.to_string())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(io(e)),
    }
}

pub fn save(path: &Path, data: &impl Serialize) -> Result<(), ApiError> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let mut f = open(Path::new(&temp), true)?;
    let bytes =
        serde_json::to_vec(data).map_err(|e| ApiError::new("state_invalid", e.to_string()))?;
    f.write_all(&bytes).map_err(io)?;
    f.sync_all().map_err(io)?;
    drop(f);
    fs::rename(temp, path).map_err(io)?;
    #[cfg(unix)]
    if let Some(parent) = path.parent().filter(|v| !v.as_os_str().is_empty()) {
        File::open(parent).and_then(|d| d.sync_all()).map_err(io)?;
    }
    Ok(())
}

/// Use a closed set of file prefixes. Neither keys nor module-provided paths
/// participate in path resolution.
pub enum Area {
    Storage,
    Logs,
}

pub fn module_file(
    registry: &crate::registry::Registry,
    id: &str,
    area: Area,
) -> Result<PathBuf, ApiError> {
    let module = registry.module(id).ok_or_else(|| ApiError::new("module_not_found", id))?;
    if !module.valid {
        return Err(ApiError::new("module_invalid", id));
    }
    let prefix = match area {
        Area::Storage => "storage",
        Area::Logs => "logs",
    };
    Ok(dir().join(format!("{prefix}-{id}.json")))
}

/// Retention may leave gaps. Zero, duplicates, reversal and unallocated IDs
/// are never valid, including before a write or an interrupted-job recovery.
pub fn validate_sequence(
    ids: impl IntoIterator<Item = u64>,
    watermark: u64,
) -> Result<(), ApiError> {
    let mut previous = 0;
    for current in ids {
        if current <= previous || current > watermark {
            return Err(ApiError::new("state_invalid", "invalid record sequence"));
        }
        previous = current;
    }
    Ok(())
}

fn within_depth(value: &serde_json::Value, remaining: usize) -> bool {
    match value {
        serde_json::Value::Object(o) => {
            remaining > 0 && o.values().all(|v| within_depth(v, remaining - 1))
        }
        serde_json::Value::Array(a) => {
            remaining > 0 && a.iter().all(|v| within_depth(v, remaining - 1))
        }
        _ => true,
    }
}

pub fn check_depth(value: &serde_json::Value) -> Result<(), ApiError> {
    if within_depth(value, 32) {
        Ok(())
    } else {
        Err(ApiError::new("value_too_deep", "maximum nesting depth is 32"))
    }
}

// serde_json rejects 128 nested containers. Reserve room for the store,
// record, delivery and response envelope, including paginated responses.
pub(crate) fn check_history_depth(value: &serde_json::Value) -> Result<(), ApiError> {
    if within_depth(value, 120) {
        Ok(())
    } else {
        Err(ApiError::new("value_too_deep", "history payload exceeds 120 levels"))
    }
}

/// A successful operation must not be retried just because its output won't fit.
pub(crate) fn history_result(value: serde_json::Value) -> serde_json::Value {
    if check_history_depth(&value).is_err() {
        serde_json::json!({"omitted":true,"reason":"result_too_deep"})
    } else {
        value
    }
}
