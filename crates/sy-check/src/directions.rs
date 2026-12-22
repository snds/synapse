//! `directions.stale` (Stage L item L3.4, X8): a generated route file (`_directions/<item>.json`) whose
//! steps no longer match the workspace. Each step carries its file's hash; a file that moved, went
//! or changed since the direction was made fails here at the next parse, before anything is made
//! again, so an agent is never sent to the wrong place. The route files and the hash rule are
//! `sy_direct::directions::routes`.

use sy_direct::directions::routes::{self, Fault};

use crate::{Issue, Severity, Snapshot, counted};

/// One issue per stale direction, and one per route file that doesn't read.
pub fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let paths: Vec<String> = snap.files.iter().map(|f| f.path.clone()).collect();
    let v = routes::verify(&snap.root, &paths);
    const FIX: &str = "Make the directions again from where the files are now: `sy directions propose <workspace>`, then apply it.";
    for d in &v.stale {
        let gone = d.steps.iter().filter(|s| s.fault == Fault::Gone).count();
        let changed = d.steps.len() - gone;
        let what = match (gone, changed) {
            (0, n) => format!("{} changed", counted(n, "step's file", "steps' files")),
            (n, 0) => format!(
                "{} moved or went",
                counted(n, "step's file", "steps' files")
            ),
            (g, c) => format!(
                "{} moved or went and {} changed",
                counted(g, "step's file", "steps' files"),
                counted(c, "other", "others")
            ),
        };
        let mut nodes = vec![d.file.clone()];
        nodes.extend(d.steps.iter().map(|s| s.path.clone()));
        issues.push(Issue {
            check: "directions.stale".to_owned(),
            severity: Severity::High,
            category: "stale".to_owned(),
            count: nodes.len(),
            nodes,
            line: None,
            summary: format!(
                "The directions for {} would send an agent to the wrong place: {what} since they were made ({}).",
                d.item,
                d.steps
                    .iter()
                    .map(|s| s.path.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            fix: FIX.to_owned(),
            fix_kind: "mechanical".to_owned(),
        });
    }
    for p in &v.problems {
        issues.push(Issue::one(
            "directions.stale",
            Severity::High,
            "stale",
            &p.file,
            format!("A route file can't be trusted: {}.", p.why),
            FIX,
            "mechanical",
        ));
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::json;
    use sy_index::Index;
    use sy_model::layout::Layout;

    const LAYOUT: &str = r#"{"name": "test", "layout": [
        {"match": "AGENTS.md", "type": "workspace"},
        {"match": "03-skills/*/SKILL.md", "type": "skill"}
    ]}"#;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    fn stale(root: &Path) -> Vec<crate::Issue> {
        let mut ix = Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap();
        ix.refresh().unwrap();
        crate::run(&ix)
            .unwrap()
            .issues
            .into_iter()
            .filter(|i| i.check == "directions.stale")
            .collect()
    }

    #[test]
    fn a_moved_file_fails_the_check_at_the_next_run() {
        let ws = tempfile::tempdir().unwrap();
        let r = ws.path();
        write(r, "AGENTS.md", "# Rules\n");
        write(
            r,
            "03-skills/base/SKILL.md",
            "---\nname: base\n---\n# Base\n",
        );
        write(
            r,
            "03-skills/tidy/SKILL.md",
            "---\nname: tidy\n---\n# Tidy\n",
        );
        let h = |rel: &str| sy_model::sources::content_hash(&r.join(rel)).unwrap();
        let route = json!({"direction": {
            "item": {"source": "workspace", "path": "03-skills/tidy", "kind": "skill", "name": "tidy"},
            "steps": [
                {"path": "03-skills/base", "hash": h("03-skills/base"), "depth": "l1", "tokens": 20},
                {"path": "03-skills/tidy/SKILL.md", "hash": h("03-skills/tidy/SKILL.md"), "depth": "full", "tokens": 9}
            ],
            "generated": "2026-11-16T10:00:00Z"
        }, "summaries": {"03-skills/base": "L0: The basics.\nL1: The basics."}});
        write(r, "_directions/03-skills/tidy.json", &route.to_string());
        assert!(stale(r).is_empty(), "{:?}", stale(r));

        fs::rename(r.join("03-skills/base"), r.join("03-skills/basics")).unwrap();
        let found = stale(r);
        assert_eq!(found.len(), 1, "{found:?}");
        let i = &found[0];
        assert_eq!(i.severity, crate::Severity::High, "it fails `sy check`");
        assert_eq!(
            i.nodes,
            ["_directions/03-skills/tidy.json", "03-skills/base"]
        );
        assert!(i.summary.contains("03-skills/tidy"), "{}", i.summary);
        assert!(i.summary.contains("moved or went"), "{}", i.summary);

        write(r, "_directions/03-skills/tidy.json", "{");
        let found = stale(r);
        assert_eq!(found[0].nodes, ["_directions/03-skills/tidy.json"]);
        assert!(found[0].summary.contains("can't be trusted"));
    }
}
