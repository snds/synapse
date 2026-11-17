//! `sy cleanup <workspace>` (Stage L item L6.10): the clean-up scan, read only. It lists each
//! finding with its rule and what it proposes; the app's Clean-up view (SY-53) saves the
//! proposals. The engine is `sy_check::cleanup`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sy_check::cleanup::{self, Config, Inputs};

use super::flag;

pub(crate) fn run(args: &[String]) -> (u8, String) {
    let json = args.iter().any(|a| a == "--json");
    let pos = super::positionals(args, &["--routes"]);
    let [workspace] = pos.as_slice() else {
        return (
            2,
            "usage: sy cleanup <workspace> [--routes <dir>] [--json]".to_owned(),
        );
    };
    let root = Path::new(workspace);
    let dir = flag(args, "--routes").map(PathBuf::from).or_else(|| {
        std::env::var_os("HOME").map(|h| sy_harness::changes::route_log_dir(Path::new(&h)))
    });
    let routes = dir
        .map(|d| sy_harness::changes::read_routes(&d))
        .unwrap_or_default();
    let layout = match sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect) {
        Ok(l) => l,
        Err(e) => return (1, format!("sy cleanup: {e}")),
    };
    let archive = sy_harness::steward::archive_dir(&layout, root);
    let changed = sy_plan::cleanup::changed(root);
    let place = sy_plan::cleanup::placer(root);
    let kept = BTreeSet::new();
    let s = match cleanup::scan(&Inputs {
        root,
        routes: &routes,
        now: chrono::Utc::now(),
        archive: &archive,
        changed: &changed,
        place: Some(&*place),
        kept: &kept,
        cfg: Config::default(),
    }) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy cleanup: {e}")),
    };
    if json {
        return (0, serde_json::to_string_pretty(&s).unwrap_or_default());
    }
    let mut out = format!(
        "{} files checked. {} {} safe to remove ({} KB, about {} tokens at every session start).\n",
        s.files,
        s.safe,
        if s.safe == 1 { "item is" } else { "items are" },
        s.bytes.div_ceil(1024),
        s.tokens
    );
    for n in &s.notes {
        out.push_str(&format!("note: {n}\n"));
    }
    for g in &s.groups {
        out.push_str(&format!(
            "\n{} ({}, {}): {}\n",
            g.title, g.rule, g.count, g.reason
        ));
        for f in s.findings.iter().filter(|f| f.group == g.key) {
            let mark = if f.safe { "x" } else { " " };
            let held = f
                .held
                .as_deref()
                .map(|h| format!(" (held back: {h})"))
                .unwrap_or_default();
            out.push_str(&format!("  [{mark}] {}  {}{held}\n", f.path, f.detail));
        }
    }
    (0, out)
}
