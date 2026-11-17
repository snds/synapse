//! The routing suite on directions (Stage L item L3.5): X9 (the suite passes on directions in both
//! frontmatter dialects), X10 (a cold agent reaches the right file from directions in fewer tokens
//! than from today's route files), and X8 (a moved file fails the route files' check within one
//! parse) as a family of the suite. Run with `--nocapture` to see the token table.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sy_direct::directions::{Inputs, routes};
use sy_direct::suite::{self, Report};
use sy_direct::summaries;
use sy_index::{Dialects, FileRow, Index, IndexItem, ItemQuery};
use sy_route::suite::Severity;

const NOW: &str = "2026-11-16T10:00:00Z";

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &t);
        } else {
            fs::copy(e.path(), t).unwrap();
        }
    }
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The ten generated workspaces (T2), each in the wsx dialect.
fn t2() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(repo().join("corpus/t2"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("AGENTS.md").is_file())
        .collect();
    out.sort();
    out
}

/// Sean's dialect, small: frontmatter and a registry with load chains (a foundation, a hub, two
/// spokes), a tool, a project with a baton, and a note. Long skill files, as real ones are.
fn layered() -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "AGENTS.md", "# Rules\n\nEvery write is a proposal.\n");
    write(
        r,
        "03-skills/skills.registry.json",
        r#"{"skills": {"base": {"tier": "foundation", "triggers": ["basics"]}, "design": {"tier": "hub", "triggers": ["design work"]}, "color": {"tier": "spoke", "hub": "design", "triggers": ["dark-mode palette", "contrast ratio"]}, "type": {"tier": "spoke", "hub": "design", "triggers": ["type scale"]}}, "load_chains": {"design": ["base", "design"], "color": ["base", "design", "color"], "type": ["base", "design", "type"]}}"#,
    );
    write(
        r,
        "02-shared-references/trigger-routes.json",
        r#"{"routes": [{"triggers": ["design review"], "hint": "03-skills/design/SKILL.md"}]}"#,
    );
    let long = "Read every part of this before you start, and keep it in mind. ".repeat(80);
    for (name, desc) in [
        ("base", "The basics every skill builds on."),
        ("design", "Design foundations: type, space, color."),
        ("color", "Color for interfaces."),
        ("type", "Type scales and pairing."),
    ] {
        write(
            r,
            &format!("03-skills/{name}/SKILL.md"),
            &format!("---\nname: {name}\ndescription: {desc}\n---\n# {name}\n\n{desc}\n\n{long}\n"),
        );
    }
    write(r, "09-tools/lint.py", "print('lint')\n");
    write(r, "06-context/CRITICAL_FACTS.md", "# Facts\n");
    write(
        r,
        "07-projects/01-app/SESSION-STATE.md",
        "# Baton\n\n## Live handoff\n\n- Next action: ship it.\n",
    );
    write(r, "07-projects/01-app/README.md", "# App\n\nThe app.\n");
    write(r, "08-knowledge/tokens.md", "# Tokens\n\nNamed values.\n");
    ws
}

struct Parse {
    items: Vec<IndexItem>,
    files: Vec<FileRow>,
    paths: Vec<String>,
    router: sy_route::Router,
}

fn parse(root: &Path) -> Parse {
    let (dialect, _) = Dialects::builtin().detect(root);
    let mut ix = Index::open_in_memory(root, dialect).unwrap();
    ix.refresh().unwrap();
    ix.sync_items(None).unwrap();
    Parse {
        items: ix.items(&ItemQuery::default()).unwrap(),
        files: ix.files().unwrap(),
        paths: ix.paths().unwrap(),
        router: sy_route::Router::load(root),
    }
}

impl Parse {
    fn inputs<'a>(&'a self, root: &'a Path) -> Inputs<'a> {
        Inputs {
            root,
            items: &self.items,
            files: &self.files,
            router: &self.router,
        }
    }
}

fn run(root: &Path) -> Report {
    let p = parse(root);
    suite::run(p.inputs(root), &p.paths, NOW)
}

/// Summaries and route files, written through proposals as a person would.
fn summarise_and_route(root: &Path) {
    let p = parse(root);
    if let Some(s) = summaries::propose(root, &p.items, &p.paths, None, NOW).unwrap() {
        sy_write::apply(root, &s, Duration::ZERO).unwrap();
    }
    let p = parse(root);
    if let Some(s) = routes::propose(p.inputs(root), &p.paths, None, NOW).unwrap() {
        sy_write::apply(root, &s, Duration::ZERO).unwrap();
    }
}

fn fails(r: &Report) -> Vec<String> {
    r.findings
        .iter()
        .filter(|f| f.severity == Severity::Fail)
        .map(|f| {
            format!(
                "{} {}: {}",
                f.family,
                f.skill.as_deref().unwrap_or(""),
                f.message
            )
        })
        .collect()
}

fn line(label: &str, r: &Report) -> String {
    let t = &r.tokens;
    let s = &t.by_skill;
    format!(
        "{label:<34} {:<8} skills {:>3} (L1 {:>3})  today {:>7}  floor {:>7}  call {:>7}  route file {:>7}  saving {:>5.1}%  over floor {:>6.1}%",
        r.dialect,
        t.skills,
        t.with_summaries,
        s.today,
        s.floor,
        s.call,
        s.route_file,
        t.saving * 100.0,
        t.saving_over_floor * 100.0
    )
}

#[test]
fn x9_x10_registry_dialect_passes_with_and_without_summaries() {
    let ws = layered();
    let root = ws.path();

    let before = run(root);
    assert_eq!(before.dialect, "registry");
    assert!(fails(&before).is_empty(), "{:#?}", fails(&before));
    assert_eq!(before.tokens.skills, 4);
    assert_eq!(
        before.routed, 6,
        "four skills, a tool and a project: {before:#?}"
    );
    assert!(before.families["directions"].run >= 6);
    assert_eq!(
        before.families["directions-request"].run, 5,
        "one per own trigger"
    );
    // X10 with no summaries: every step is a whole file, and this fixture's map is so small that
    // the hashes a direction carries cost more than it. That is a warning, not a failure.
    let b = &before.tokens.by_skill;
    assert_eq!(before.tokens.with_summaries, 0);
    assert!(b.call > b.floor, "{b:?}");
    assert!(
        before
            .findings
            .iter()
            .any(|f| f.family == "tokens" && f.severity == Severity::Warn),
        "{:#?}",
        before.findings
    );
    assert!(
        before.tokens.saving_over_floor <= 0.0,
        "no summaries: no cheaper than the chain's files: {b:?}"
    );
    assert!(
        before
            .findings
            .iter()
            .any(|f| f.family == "tokens" && f.message.contains("no skill's path reads"))
    );

    summarise_and_route(root);
    let after = run(root);
    assert!(fails(&after).is_empty(), "{:#?}", fails(&after));
    assert_eq!(
        after.route_files.files, 6,
        "one per skill, tool and project: {:?}",
        after.route_files
    );
    assert_eq!(after.route_files.stale, 0);
    assert_eq!(after.route_files.out_of_date, 0);
    assert!(after.families["route-files"].passed >= 6);
    // X10 with summaries: what loads before is read at L1, so even the chain's files cost more.
    let a = &after.tokens.by_skill;
    assert_eq!(
        after.tokens.with_summaries, 3,
        "every skill with a chain: {a:?}"
    );
    assert!(a.call < a.floor, "{a:?}");
    assert!(a.route_file < a.today, "{a:?}");
    assert!(after.tokens.saving > before.tokens.saving);
    assert_eq!(after.tokens.dearer, 0);
    let q = &after.tokens.by_request;
    assert!(q.call < q.today, "{q:?}");
    println!("{}", line("layered fixture, no summaries", &before));
    println!("{}", line("layered fixture, fresh summaries", &after));
}

#[test]
fn x9_x10_the_t2_corpus_passes_in_the_wsx_dialect_with_and_without_summaries() {
    let all = tempfile::tempdir().unwrap();
    let mut seen = 0;
    for src in t2() {
        seen += 1;
        let name = src.file_name().unwrap().to_string_lossy().into_owned();
        let before = run(&src);
        assert_eq!(before.dialect, "wsx", "{name}");
        assert!(before.tokens.skills > 0, "{name}");
        assert!(fails(&before).is_empty(), "{name}: {:#?}", fails(&before));
        let b = &before.tokens.by_skill;
        assert!(b.call < b.today, "{name}: {b:?}");

        // A copy with summaries and route files written.
        let ws = all.path().join(&name);
        copy(&src, &ws);
        summarise_and_route(&ws);
        let after = run(&ws);
        assert!(fails(&after).is_empty(), "{name}: {:#?}", fails(&after));
        assert!(after.route_files.files > 0, "{name}");
        assert_eq!(after.route_files.out_of_date, 0, "{name}");
        let a = &after.tokens.by_skill;
        assert!(a.call < a.today, "{name}: {a:?}");
        println!("{}", line(&format!("T2 {name}, no summaries"), &before));
        println!("{}", line(&format!("T2 {name}, with summaries"), &after));
    }
    assert_eq!(seen, 10);
}

fn warnings(r: &Report, family: &str) -> Vec<String> {
    r.findings
        .iter()
        .filter(|f| f.family == family && f.severity == Severity::Warn)
        .map(|f| f.message.clone())
        .collect()
}

#[test]
fn x10_passes_on_corpus_x3_where_some_files_are_shorter_than_their_summaries() {
    // corpus/x3's foundation is two lines: shorter than its summary as read. A step reads
    // whichever is cheaper, so no path reads a summary dearer than its file, and the token gate
    // passes with summaries too. (Its map is smaller than the hashes a direction carries, which
    // is the warning the suite gives any workspace without a summary's saving.)
    let ws = tempfile::tempdir().unwrap();
    let root = ws.path();
    copy(&repo().join("corpus/x3/workspace"), root);
    let before = run(root);
    summarise_and_route(root);
    let after = run(root);
    for r in [&before, &after] {
        assert!(fails(r).is_empty(), "{:#?}", fails(r));
        assert_eq!(r.families["tokens"].failed, 0, "{:#?}", r.findings);
        let a = &r.tokens.by_skill;
        assert!(a.steps <= a.floor, "never dearer than the files: {a:?}");
    }
    assert_eq!(after.tokens.with_summaries, 0, "{:#?}", after.tokens);
    assert_eq!(after.tokens.by_skill, before.tokens.by_skill);
    assert!(
        warnings(&after, "route-files").is_empty(),
        "{:#?}",
        after.findings
    );
    let p = parse(root);
    let d = sy_direct::directions::for_item(p.inputs(root), "tidy", NOW).unwrap();
    assert_eq!(
        (
            d.direction.steps[0].path.as_str(),
            d.direction.steps[0].depth
        ),
        (
            "03-skills/base/SKILL.md",
            sy_direct::directions::Depth::Full
        ),
        "the foundation is shorter than its summary, so it is read whole"
    );
    println!("{}", line("corpus/x3, no summaries", &before));
    println!("{}", line("corpus/x3, fresh summaries", &after));
}

#[test]
fn route_files_stay_cheap_in_a_folder_of_hundreds_of_skills() {
    // One folder of 320 skills, as on the owner's workspace: reaching one skill from its own
    // route file costs less than today's registry, so the suite doesn't warn.
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "AGENTS.md", "# Rules\n");
    let long = "Read every part of this before you start, and keep it in mind. ".repeat(40);
    let mut skills = serde_json::Map::new();
    let mut chains = serde_json::Map::new();
    for n in 0..320 {
        let name = format!("s{n:03}");
        let tier = if n == 0 { "foundation" } else { "spoke" };
        skills.insert(
            name.clone(),
            serde_json::json!({"tier": tier, "triggers": [format!("work on {name}")]}),
        );
        let chain = if n == 0 {
            serde_json::json!([name])
        } else {
            serde_json::json!(["s000", name])
        };
        chains.insert(name.clone(), chain);
        write(
            r,
            &format!("03-skills/{name}/SKILL.md"),
            &format!("---\nname: {name}\ndescription: Skill {name}.\n---\n# {name}\n\n{long}\n"),
        );
    }
    write(
        r,
        "03-skills/skills.registry.json",
        &serde_json::json!({"skills": skills, "load_chains": chains}).to_string(),
    );
    summarise_and_route(r);
    let rep = run(r);
    assert!(fails(&rep).is_empty(), "{:#?}", fails(&rep));
    let t = &rep.tokens.by_skill;
    assert!(t.route_file < t.today, "{t:?}");
    assert!(
        warnings(&rep, "tokens")
            .iter()
            .all(|m| !m.contains("from the route files")),
        "{:#?}",
        rep.findings
    );
    // Per skill: one small file, then the whole files it names.
    let per = t.route_file / rep.tokens.skills as u64;
    let today = t.today / rep.tokens.skills as u64;
    assert!(per * 2 < today, "{per} vs {today}");
    println!("{}", line("320 skills in one folder", &rep));
}

#[test]
fn x8_a_moved_file_fails_the_route_files_family_within_one_parse() {
    // Both dialects: the layered fixture and a T2 workspace.
    let wsx = tempfile::tempdir().unwrap();
    copy(&t2()[0], wsx.path());
    let layered = layered();
    for root in [layered.path(), wsx.path()] {
        summarise_and_route(root);
        assert!(fails(&run(root)).is_empty());
        // Move one skill's file away; no regeneration in between.
        let skill = parse(root).router.skill_views()[0].path.clone();
        let moved = format!("{skill}.moved");
        fs::rename(root.join(&skill), root.join(&moved)).unwrap();
        let r = run(root);
        assert!(r.route_files.stale > 0, "{:?}", r.route_files);
        assert!(
            r.findings
                .iter()
                .any(|f| f.family == "route-files" && f.severity == Severity::Fail),
            "{:#?}",
            r.findings
        );
        fs::rename(root.join(&moved), root.join(&skill)).unwrap();
        assert!(fails(&run(root)).is_empty(), "moving it back clears it");
    }
}

#[test]
fn planted_defects_are_caught_by_the_family_that_owns_them() {
    // A load chain that names a skill the workspace doesn't have.
    let ws = layered();
    let root = ws.path();
    write(
        root,
        "03-skills/skills.registry.json",
        r#"{"skills": {"base": {"tier": "foundation", "triggers": ["basics"]}, "color": {"tier": "spoke", "triggers": ["dark-mode palette"]}}, "load_chains": {"color": ["base", "ghost", "color"]}}"#,
    );
    let r = run(root);
    assert!(
        r.findings.iter().any(|f| f.family == "directions"
            && f.severity == Severity::Fail
            && f.message.contains("ghost")),
        "{:#?}",
        r.findings
    );

    // A route file whose step carries a hash its file doesn't have.
    let ws = layered();
    let root = ws.path();
    summarise_and_route(root);
    let path = root.join("_directions/07-projects/01-app.json");
    let text = fs::read_to_string(&path).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["direction"]["steps"][0]["hash"] = serde_json::json!(format!("sha256:{}", "0".repeat(64)));
    fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let r = run(root);
    assert!(
        r.findings
            .iter()
            .any(|f| f.family == "route-files" && f.severity == Severity::Fail),
        "{:#?}",
        r.findings
    );

    // A summary that turns fresh after the route files were written: they are out of date (a
    // warning), not stale.
    let ws = layered();
    let root = ws.path();
    let p = parse(root);
    let made = routes::propose(p.inputs(root), &p.paths, None, NOW)
        .unwrap()
        .unwrap();
    sy_write::apply(root, &made, Duration::ZERO).unwrap();
    let p = parse(root);
    let s = summaries::propose(root, &p.items, &p.paths, None, NOW)
        .unwrap()
        .unwrap();
    sy_write::apply(root, &s, Duration::ZERO).unwrap();
    let r = run(root);
    assert!(fails(&r).is_empty(), "{:#?}", fails(&r));
    assert!(r.route_files.out_of_date > 0, "{:?}", r.route_files);
}

#[test]
fn merged_into_the_routing_suite_report_they_count_and_gate() {
    let ws = layered();
    let root = ws.path();
    let mut rep = sy_route::suite::run(root, &[], &sy_route::suite::Budget::default());
    let base_fails = rep.failed();
    let d = run(root);
    suite::merge(&mut rep, &d, &[]);
    for fam in ["directions", "directions-request", "tokens"] {
        assert!(rep.families.contains_key(fam), "{fam}");
    }
    assert_eq!(rep.failed(), base_fails);

    // A failing directions finding fails the report; an exception covering it accepts it.
    let mut planted = d.clone();
    planted.findings.push(sy_route::suite::Finding {
        family: "directions".to_owned(),
        severity: Severity::Fail,
        skill: Some("color".to_owned()),
        utterance: None,
        message: "planted".to_owned(),
    });
    let mut failing = rep.clone();
    suite::merge(&mut failing, &planted, &[]);
    assert_eq!(failing.status, "fail");
    let ex = sy_route::exceptions::read(
        r#"{"id": "p", "family": "directions", "skill": "color", "contains": "planted", "reason": "a test", "accepted_by": "test", "date": "2026-11-16"}"#,
    )
    .unwrap();
    let mut accepted = rep.clone();
    suite::merge(&mut accepted, &planted, &ex);
    assert_ne!(accepted.status, "fail");
    assert!(accepted.accepted.iter().any(|a| a.exception == "p"));
}
