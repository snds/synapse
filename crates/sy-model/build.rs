//! Bakes every schema in schemas/v1 into the library, so validation never reads the network or
//! the disk at run time (standards check: JSON Schema offline).
use std::{env, fs, path::Path};

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/v1");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .expect("schemas/v1 exists")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".schema.json"))
        .collect();
    entries.sort();
    let mut out = String::from(
        "/// (schema name, JSON text), one per schemas/v1/*.schema.json.\npub const EMBEDDED: &[(&str, &str)] = &[\n",
    );
    for p in &entries {
        // Each file too: a directory alone is watched for added and removed files, and a schema
        // edited in place once left a stale copy baked in (2026-10-31, sy hid every manifest
        // that used the new field).
        println!("cargo:rerun-if-changed={}", p.display());
        let name = p
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_end_matches(".schema.json")
            .to_owned();
        out.push_str(&format!(
            "    ({name:?}, include_str!({:?})),\n",
            p.canonicalize().unwrap()
        ));
    }
    out.push_str("];\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("schemas.rs"),
        out,
    )
    .unwrap();
}
