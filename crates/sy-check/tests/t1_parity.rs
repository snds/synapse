//! Parity with today's tools on the local T1 snapshot (exit test E1, for the checks ported so
//! far). Runs only where the snapshot and the saved tool output exist:
//!   SY_T1_ROOT=<snapshot> SY_LAYOUT=<layout.json> SY_T1_LINT=<standards-lint output.json> \
//!     cargo test --release -p sy-check --test t1_parity -- --ignored --nocapture
//! Prints counts only: the snapshot's paths can name private projects.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;
use sy_check::portable;
use sy_index::Index;
use sy_model::layout::Layout;

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("set {name}"))
}

/// `frontmatter.portable` and the rest of the frontmatter rules against `standards-lint.py`:
/// the same files with frontmatter, the same hit totals per rule, and the same files per rule.
#[test]
#[ignore = "needs the local T1 snapshot and its standards-lint output"]
fn standards_lint_frontmatter() {
    let root = PathBuf::from(env("SY_T1_ROOT"));
    let layout = Layout::from_json(&std::fs::read_to_string(env("SY_LAYOUT")).unwrap()).unwrap();
    let lint: Value =
        serde_json::from_str(&std::fs::read_to_string(env("SY_T1_LINT")).unwrap()).unwrap();

    let mut ix = Index::open_in_memory(&root, layout).unwrap();
    ix.refresh().unwrap();
    let skip = [
        ".git",
        "node_modules",
        ".obsidian",
        "_archive",
        ".venv",
        "__pycache__",
    ];
    let mut with_fm = 0;
    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    let mut files: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for f in ix.files().unwrap() {
        let dirs: Vec<&str> = f.path.split('/').collect();
        if !f.path.ends_with(".md") || dirs[..dirs.len() - 1].iter().any(|d| skip.contains(d)) {
            continue;
        }
        let text =
            String::from_utf8_lossy(&std::fs::read(root.join(&f.path)).unwrap()).into_owned();
        let Some(fm) = portable::split(&text) else {
            continue;
        };
        with_fm += 1;
        for (rule, n) in portable::hits(fm) {
            *totals.entry(rule).or_default() += n;
            files.entry(rule).or_default().insert(f.path.clone());
        }
    }

    let want_totals: BTreeMap<String, usize> =
        serde_json::from_value(lint["summary"]["frontmatter"].clone()).unwrap();
    let got_totals: BTreeMap<String, usize> =
        totals.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    println!(
        "files with frontmatter: {with_fm} (linter {})",
        lint["summary"]["markdown_with_frontmatter"]
    );
    println!("hit totals: {got_totals:?}\nlinter:     {want_totals:?}");
    assert_eq!(
        with_fm,
        lint["summary"]["markdown_with_frontmatter"]
            .as_u64()
            .unwrap() as usize
    );
    assert_eq!(got_totals, want_totals);
    for (rule, got) in &files {
        let want: BTreeSet<String> =
            serde_json::from_value(lint["files"][rule].clone()).unwrap_or_default();
        assert_eq!(got, &want, "files for {rule}");
    }

    // The check reports exactly the files with a portability rule's hit.
    let report = sy_check::run(&ix).unwrap();
    let reported: BTreeSet<String> = report
        .issues
        .iter()
        .filter(|i| i.check == "frontmatter.portable")
        .flat_map(|i| i.nodes.clone())
        .collect();
    let expected: BTreeSet<String> = portable::reported_rules()
        .flat_map(|r| files.get(r).cloned().unwrap_or_default())
        .collect();
    println!("frontmatter.portable: {} files", reported.len());
    assert_eq!(reported, expected);
}
