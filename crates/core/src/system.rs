use crate::contract::API_VERSION;
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub name: String,
    pub version: String,
    pub version_code: u64,
    pub api_version: u32,
    pub root: bool,
}

pub fn info(module_dir: &Path) -> SystemInfo {
    let text = fs::read_to_string(module_dir.join("module.prop")).unwrap_or_default();
    let value =
        |prefix: &str| text.lines().find_map(|line| line.strip_prefix(prefix)).unwrap_or("");
    SystemInfo {
        name: "Chiribana API".to_string(),
        version: value("version=").to_owned(),
        version_code: value("versionCode=").parse().unwrap_or(0),
        api_version: API_VERSION,
        root: is_root(),
    }
}

#[cfg(unix)]
pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(unix))]
pub fn is_root() -> bool {
    false
}
