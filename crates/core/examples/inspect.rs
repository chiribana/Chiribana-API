//! Offline inspection. Never runs provider executables.
use chiribana_core::{registry::Registry, services, zygisk};
use serde_json::json;
use std::path::Path;
fn main() {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().expect("expected staged modules directory");
    let registry = Registry::load(Path::new(&path)).expect("registry");
    let coverage = chiribana_core::contracts::coverage(&registry, "common").unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    let mut report = json!({
        "coverage":coverage,
        "governance":chiribana_core::governance::report(&registry).unwrap(),
        "modules":registry.modules(),
        "servicePlan":services::plan(&registry,None),
        "services":services::list(&registry)["services"],
        "plan":zygisk::plan(&registry,None)
    });
    if let Some(baseline) = args.next() {
        let data = std::fs::read_to_string(baseline).unwrap_or_else(|e| {
            eprintln!("Cannot read baseline: {e}");
            std::process::exit(2)
        });
        report["diff"] = chiribana_core::contracts::diff(&registry, &data).unwrap_or_else(|e| {
            eprintln!("{}: {}", e.code, e.message);
            std::process::exit(2)
        });
    }
    println!("{report}");
    if registry.modules().is_empty() || registry.modules().iter().any(|m| !m.valid) {
        std::process::exit(1);
    }
}
