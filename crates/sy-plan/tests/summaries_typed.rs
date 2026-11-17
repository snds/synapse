//! The summaries files (`_summaries.json`, one per folder, L3.3) are generated data in every
//! built-in layout and dialect: typed `data` with the subtype `summaries`, never unknown, and
//! `sy check` raises nothing about them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sy_index::{Dialect, Dialects, Index};
use sy_model::layout::Class;
use sy_model::node::NodeType;

const PATHS: [&str; 7] = [
    "_summaries.json",
    "03-skills/_summaries.json",
    "07-projects/ledger/_summaries.json",
    ".wsx/_summaries.json",
    "Archive/_summaries.json",
    "skills/_summaries.json",
    "a/b/c/_summaries.json",
];

fn summaries(class: Class<'_>) -> bool {
    matches!(
        class,
        Class::Typed {
            node_type: NodeType::Data,
            subtype: Some("summaries"),
        }
    )
}

#[test]
fn every_built_in_layout_and_dialect_types_them() {
    let dialects = Dialects::builtin();
    for id in dialects.ids() {
        let d = dialects.get(id).unwrap();
        for p in PATHS {
            assert!(summaries(d.classify(p)), "dialect {id}: {p}");
        }
    }
    for (id, _) in sy_index::dialect::LAYOUT_MAPS {
        let l = sy_index::dialect::layout_map(id).unwrap();
        for p in PATHS {
            assert!(summaries(l.classify(p)), "layout map {id}: {p}");
        }
    }
    for id in sy_plan::dialect::names() {
        let l = sy_plan::dialect::layout(id).unwrap();
        for p in PATHS {
            assert!(summaries(l.classify(p)), "sy-plan dialect {id}: {p}");
        }
    }
}

fn copy(src: &Path, dest: &Path) {
    for e in fs::read_dir(src).unwrap().flatten() {
        let (from, to) = (e.path(), dest.join(e.file_name()));
        if e.file_type().unwrap().is_dir() {
            if e.file_name() == ".git" {
                continue;
            }
            fs::create_dir_all(&to).unwrap();
            copy(&from, &to);
        } else if e.file_type().unwrap().is_file() {
            fs::copy(&from, &to).unwrap();
        }
    }
}

fn corpus(set: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus")
        .join(set);
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    out.sort();
    out
}

/// A summaries file in the root and in each top-level folder, in `summary.schema.json`'s shape.
fn plant(root: &Path) -> Vec<String> {
    let mut folders = vec![".".to_owned()];
    for e in fs::read_dir(root).unwrap().flatten() {
        if e.file_type().unwrap().is_dir() && e.file_name() != ".git" {
            folders.push(e.file_name().to_string_lossy().into_owned());
        }
    }
    folders
        .into_iter()
        .map(|f| {
            let rel = if f == "." {
                "_summaries.json".to_owned()
            } else {
                format!("{f}/_summaries.json")
            };
            let text = serde_json::json!({"folder": f, "summaries": [{
                "item": ".", "l0": "A folder.", "l1": "A folder, summarised.",
                "source_hash": format!("sha256:{}", "0".repeat(64)),
                "written": "2026-11-16T10:00:00Z"}]});
            fs::write(root.join(&rel), format!("{text:#}\n")).unwrap();
            rel
        })
        .collect()
}

/// Every T2 and T4 workspace, with summaries planted, through the dialect the index picks and
/// through the layout the command line picks: none is unknown, and no issue names one.
#[test]
fn check_raises_nothing_for_them() {
    for src in corpus("t2").into_iter().chain(corpus("t4")) {
        let tmp = tempfile::tempdir().unwrap();
        copy(&src, tmp.path());
        let root = tmp.path();
        let planted = plant(root);
        let (dialect, _) = Dialects::builtin().detect(root);
        let today = sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect).unwrap();
        let readers: [Arc<dyn Dialect>; 2] = [dialect, Arc::new(today)];
        for reader in readers {
            let name = reader.name().to_owned();
            let mut ix = Index::open_in_memory(root, reader).unwrap();
            ix.refresh().unwrap();
            let files = ix.files().unwrap();
            for rel in &planted {
                let row = files.iter().find(|f| &f.path == rel);
                // A planted file inside an excluded folder (an app's settings) is left out.
                let Some(row) = row else { continue };
                assert_eq!(
                    (row.node_type.as_deref(), row.subtype.as_deref()),
                    (Some("data"), Some("summaries")),
                    "{} ({name}): {rel}",
                    src.display()
                );
            }
            let report = sy_check::run(&ix).unwrap();
            let about: Vec<String> = report
                .issues
                .iter()
                .filter(|i| i.nodes.iter().any(|n| n.ends_with("_summaries.json")))
                .map(|i| format!("{} {:?}: {}", i.check, i.nodes, i.summary))
                .collect();
            assert!(about.is_empty(), "{} ({name}): {about:#?}", src.display());
        }
    }
}
