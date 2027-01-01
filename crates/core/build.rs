use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=../../spec");
    let mut generated = String::new();
    for (name, dir, prefix) in
        [("GROUPS", "../../spec/groups", ""), ("CATALOGS", "../../spec", "capabilities.")]
    {
        let mut files: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.extension().is_some_and(|s| s == "json")
                    && p.file_name().unwrap().to_string_lossy().starts_with(prefix)
            })
            .collect();
        files.sort();
        generated.push_str(&format!("const {name}: &[&str] = &["));
        for p in files {
            let text = fs::read_to_string(p).unwrap();
            generated.push_str(&format!("{text:?},"));
        }
        generated.push_str("];\n");
    }
    fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("spec.rs"), generated).unwrap();
}
