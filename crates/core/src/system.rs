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

fn module_value(module_dir: &Path, key: &str) -> String {
    let Ok(text) = fs::read_to_string(module_dir.join("module.prop")) else {
        return String::new();
    };
    text.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}=")))
        .unwrap_or("")
        .trim_end_matches('\r')
        .to_string()
}

pub fn info(module_dir: &Path) -> SystemInfo {
    SystemInfo {
        name: "Chiribana API".to_string(),
        version: module_value(module_dir, "version"),
        version_code: module_value(module_dir, "versionCode")
            .parse()
            .unwrap_or(0),
        api_version: API_VERSION,
        root: unsafe { libc::geteuid() == 0 },
    }
}
