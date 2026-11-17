//! Stage H's H0 exit tests: the schemas hold (HE1), and the starter harnesses resolve on two T2
//! workspaces and, when `SY_T1C_ROOT` names it, on T1c (HE2). Run the T1c part with:
//! `SY_T1C_ROOT=<snapshot> cargo test -p sy-harness -- --nocapture`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sy_harness::{Harness, Resolution, State, Workspace, resolve};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn library() -> Vec<(String, Harness)> {
    let mut out = Vec::new();
    for e in fs::read_dir(repo().join("harnesses")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "json") {
            let h = Harness::parse(&fs::read_to_string(&p).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            out.push((p.file_name().unwrap().to_string_lossy().into_owned(), h));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn open(root: &Path) -> Workspace {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect).unwrap();
    Workspace::open(root, layout).unwrap()
}

fn report(name: &str, r: &Resolution) {
    eprintln!(
        "{name} · {}: hub {:?}; {} resolved, {} gaps, {} task-bound, {} project-bound; supply resolution {:.0}%",
        r.harness,
        r.hub,
        r.resolved,
        r.gaps,
        r.task_bound,
        r.project_bound,
        r.supply_resolution() * 100.0
    );
    for c in &r.criteria {
        for b in c.supply.iter().filter(|b| b.state == State::Gap) {
            eprintln!(
                "    gap {} {}: {}",
                c.id,
                serde_json::to_string(&b.selector).unwrap(),
                b.note
            );
        }
    }
}

#[test]
fn the_library_is_valid_and_each_file_is_its_id() {
    let lib = library();
    assert_eq!(lib.len(), 6, "the five starters and Synapse's own (L1.4)");
    for (file, h) in &lib {
        assert_eq!(file, &format!("{}.json", h.id));
        assert_eq!(h.hash(), h.clone().hash(), "the hash is stable");
        assert_eq!(h.hash().len(), 64);
    }
}

#[test]
fn planted_invalid_examples_fail_for_the_reason_they_were_planted() {
    let s = sy_model::schema::Schemas::load().unwrap();
    let ex = repo().join("schemas/v1/examples");
    let errors = |file: &str, schema: &str| {
        let v: Value = serde_json::from_str(&fs::read_to_string(ex.join(file)).unwrap()).unwrap();
        s.validate(schema, &v).expect_err(file).join(" | ")
    };
    // A path in a selector: the selector's trigger can't hold a slash or a dot.
    assert!(
        errors("harness.invalid-path-in-selector.json", "harness").contains("/criteria/1/supply/3")
    );
    // A judge counting without an agreement record (D117).
    assert!(
        errors(
            "harness.invalid-counting-judge-without-agreement.json",
            "harness"
        )
        .contains("/criteria/6/check")
    );
    // A named person: a harness only ever names the owner.
    assert!(errors("harness.invalid-named-person.json", "harness").contains("/criteria/4/check"));
    // An unbound criterion, or an advisory judge, can't count (D119).
    assert!(
        errors("verdict.invalid-unbound-counted.json", "verdict").contains("/criteria/2/counted")
    );
    assert!(
        errors("verdict.invalid-advisory-judge-counted.json", "verdict")
            .contains("/criteria/1/counted")
    );
    // A blocked run says why.
    assert!(errors("verdict.invalid-blocked-without-reason.json", "verdict").contains("blocked"));
}

#[test]
fn starters_resolve_on_two_t2_workspaces_the_same_every_time() {
    for ws_name in ["design-system-designer", "researcher"] {
        let root = repo().join("corpus/t2").join(ws_name);
        let ws = open(&root);
        for (_, h) in library() {
            let r = resolve(&h, &ws);
            assert_eq!(
                r,
                resolve(&h, &ws),
                "same workspace, same harness, same resolution"
            );
            let total: usize = h.criteria.iter().map(|c| c.supply.len()).sum();
            assert_eq!(
                r.resolved + r.gaps + r.task_bound + r.project_bound,
                total,
                "every selector ends in a state"
            );
            report(ws_name, &r);
        }
    }
    // Where the workspace has the role, it's found by the area's words, not by a name.
    let researcher = open(&repo().join("corpus/t2/researcher"));
    let research = library()
        .into_iter()
        .find(|(_, h)| h.id == "research.finding")
        .unwrap()
        .1;
    let r = resolve(&research, &researcher);
    assert_eq!(
        r.hub.as_deref(),
        Some("03-skills/research-methods/SKILL.md")
    );
    // Where it doesn't, it's a gap, said plainly: a researcher's workspace has no UI hub.
    let ui = library()
        .into_iter()
        .find(|(_, h)| h.id == "ui.screen")
        .unwrap()
        .1;
    let r = resolve(&ui, &researcher);
    assert!(
        r.hub.is_none(),
        "a researcher's workspace has no UI hub: {:?}",
        r.hub
    );
    assert!(
        r.criteria
            .iter()
            .flat_map(|c| &c.supply)
            .any(|b| b.state == State::Gap && b.note.contains("no hub for the ui area"))
    );
    // And a design-system workspace's UI hub is found by the same words.
    let dsd = open(&repo().join("corpus/t2/design-system-designer"));
    assert_eq!(
        resolve(&ui, &dsd).hub.as_deref(),
        Some("03-skills/lead-ui-designer/SKILL.md")
    );
}

#[test]
fn starters_resolve_on_t1c() {
    let Some(root) = std::env::var_os("SY_T1C_ROOT").map(PathBuf::from) else {
        return;
    };
    let ws = open(&root);
    for (_, h) in library() {
        let r = resolve(&h, &ws);
        assert_eq!(r, resolve(&h, &ws));
        report("t1c", &r);
        let total: usize = h.criteria.iter().map(|c| c.supply.len()).sum();
        assert_eq!(r.resolved + r.gaps + r.task_bound + r.project_bound, total);
    }
}
