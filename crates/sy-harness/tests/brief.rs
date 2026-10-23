//! Stage H's H1 exit tests: the lint keeps the starters portable (HE2), the brief is the same on
//! every repeat (HE3), supply resolves where the workspace has it (HE4), and the brief costs no
//! more than the router's own load set (HE5). The T1c parts run with
//! `SY_T1C_ROOT=<snapshot> cargo test -p sy-harness --test brief -- --nocapture`.

use std::fs;
use std::path::{Path, PathBuf};

use sy_harness::brief::LEVEL1_BUDGET;
use sy_harness::lint::{coverage, lint};
use sy_harness::model::Check;
use sy_harness::{Harness, Workspace, plan};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn open(root: &Path) -> Workspace {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect).unwrap();
    Workspace::open(root, layout).unwrap()
}

fn library() -> Vec<Harness> {
    sy_harness::library::harnesses().unwrap()
}

/// The two T2 workspaces H0 resolved on, and T1c when it's named.
fn workspaces() -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = ["design-system-designer", "researcher"]
        .iter()
        .map(|n| ((*n).to_owned(), repo().join("corpus/t2").join(n)))
        .collect();
    if let Some(t1c) = std::env::var_os("SY_T1C_ROOT") {
        v.push(("t1c".to_owned(), PathBuf::from(t1c)));
    }
    v
}

const TASKS: [&str; 3] = [
    "",
    "design a settings screen for the dashboard",
    "check this capture against the source",
];

#[test]
fn he2_the_starters_lint_clean_and_planted_names_are_caught() {
    for h in library() {
        assert_eq!(lint(&h, &[]), vec![], "{} lints clean", h.id);
    }
    let base = library().into_iter().find(|h| h.id == "ui.screen").unwrap();
    let planted = |statement: &str| {
        let mut h = base.clone();
        h.criteria[0].statement = statement.to_owned();
        h
    };
    for (statement, kind) in [
        ("Read 03-skills/lead-ui-designer/SKILL.md first.", "path"),
        ("Values come from tokens.json.", "path"),
        ("Every frame is a Figma component instance.", "brand"),
        ("Ask Claude to check the contrast.", "model"),
        ("A GPT judge decides.", "model"),
        ("Sean signs off on the layout.", "person"),
    ] {
        let found = lint(&planted(statement), &["Sean".to_owned()]);
        assert!(
            found
                .iter()
                .any(|f| f.kind == kind && f.at == "/criteria/0/statement"),
            "{statement}: {found:?}"
        );
    }
    let mut named = base.clone();
    named.criteria[0].check = Check::Person {
        who: "Priya".to_owned(),
    };
    assert!(
        lint(&named, &[])
            .iter()
            .any(|f| f.kind == "person" && f.at == "/criteria/0/check/who"),
        "a person check names a role, not a person"
    );
    // Prose that only looks like a name or a path stays quiet.
    assert_eq!(
        lint(
            &planted("Light and dark, and/or high contrast; the text cursor is visible."),
            &[]
        ),
        vec![]
    );
}

#[test]
fn he3_the_same_task_index_and_harness_give_the_same_brief_twenty_times() {
    let all = |ws: &Workspace| -> Vec<String> {
        let mut v = Vec::new();
        for h in library() {
            for task in TASKS {
                let p = plan(&h, ws, task);
                v.push(serde_json::to_string(&(p.clone(), p.brief(ws))).unwrap());
            }
        }
        v
    };
    for (name, root) in workspaces() {
        let first = open(&root);
        let want = all(&first);
        for i in 0..20 {
            // A fresh read each time: a new index, the same bytes.
            assert_eq!(all(&open(&root)), want, "{name}, repeat {i}");
        }
        for h in library() {
            let keys: Vec<String> = TASKS.iter().map(|t| plan(&h, &first, t).key.key).collect();
            assert!(
                keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2],
                "a different task is a different plan"
            );
        }
    }
}

#[test]
fn he3_an_edited_file_or_harness_changes_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let src = repo().join("corpus/t2/design-system-designer");
    copy(&src, dir.path());
    let h = library().into_iter().find(|h| h.id == "ui.screen").unwrap();
    let before = plan(&h, &open(dir.path()), "");
    let note = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "md"))
        .expect("a markdown file at the root");
    let mut text = fs::read_to_string(&note).unwrap();
    text.push_str("\nOne more line.\n");
    fs::write(&note, text).unwrap();
    let after = plan(&h, &open(dir.path()), "");
    assert_ne!(before.key.index_hash, after.key.index_hash);
    assert_ne!(before.key.key, after.key.key);
    let mut bumped = h.clone();
    bumped.criteria[2].statement.push_str(" Always.");
    let edited = plan(&bumped, &open(dir.path()), "");
    assert_ne!(edited.key.harness_hash, after.key.harness_hash);
    assert_ne!(edited.key.key, after.key.key);
}

fn copy(from: &Path, to: &Path) {
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            if e.file_name() == ".git" {
                continue;
            }
            fs::create_dir_all(&dest).unwrap();
            copy(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

#[test]
fn he4_supply_resolves_on_t1c_and_gaps_are_listed_on_t2() {
    // The three H0 starters; the component-spec harness (item 23) is the compiler's to fill.
    let starters: Vec<Harness> = library()
        .into_iter()
        .filter(|h| h.id != "design-system.component-spec")
        .collect();
    for (name, root) in workspaces() {
        let cov = coverage(&starters, &open(&root));
        let (resolved, bound) = cov.iter().fold((0, 0), |(r, b), c| {
            (r + c.resolved, b + c.resolved + c.gaps)
        });
        let share = resolved as f64 / bound.max(1) as f64;
        eprintln!(
            "{name}: supply resolution {:.0}% ({resolved} of {bound})",
            share * 100.0
        );
        for c in &cov {
            eprintln!(
                "  {} {:.0}%; unsupplied {:?}",
                c.harness,
                c.supply_resolution * 100.0,
                c.unsupplied
            );
            assert!(c.resolved + c.gaps + c.task_bound + c.project_bound > 0);
        }
        if name == "t1c" {
            assert!(share >= 0.9, "HE4: at least 90% on T1c, got {share:.2}");
        }
    }
}

#[test]
fn he5_level1_is_short_and_the_brief_never_reads_more_than_the_router() {
    for (name, root) in workspaces() {
        let ws = open(&root);
        for h in library() {
            for task in TASKS {
                let p = plan(&h, &ws, task);
                let b = p.brief(&ws);
                assert!(
                    b.level1_tokens < LEVEL1_BUDGET,
                    "{name} · {}: Level 1 is {} tokens",
                    h.id,
                    b.level1_tokens
                );
                assert!(
                    b.level2.iter().all(|r| p.load_set.contains(&r.path)),
                    "Level 2 is a subset of the load set"
                );
                assert!(b.level2_tokens <= b.load_set_tokens);
                assert!(
                    b.level1_tokens + b.level2_tokens <= b.load_set_tokens + LEVEL1_BUDGET,
                    "the brief adds at most Level 1 to the load set"
                );
                // Level 2 keeps the load set's order, so foundations stay first.
                let order: Vec<usize> = b
                    .level2
                    .iter()
                    .map(|r| p.load_set.iter().position(|q| q == &r.path).unwrap())
                    .collect();
                assert!(order.windows(2).all(|w| w[0] < w[1]));
                if task.is_empty() {
                    eprintln!(
                        "{name} · {}: Level 1 ~{}, Level 2 ~{} of the load set's ~{} ({} left out)",
                        h.id,
                        b.level1_tokens,
                        b.level2_tokens,
                        b.load_set_tokens,
                        b.dropped.len()
                    );
                }
            }
            assert!(plan(&h, &ws, "").open(&ws, "no-such").is_none());
        }
    }
}
