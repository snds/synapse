//! The harness compiler (docs/plan/10-harness-compiler.md): its exit tests HC0–HC7 on the T2
//! workspaces, and on T1c when `SY_T1C_ROOT` names it (`-- --nocapture` prints the plan).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use std::time::Duration;

use sy_harness::accept::proposals;
use sy_harness::compile::{SupplyPlan, compile, wire_text};
use sy_harness::library;
use sy_harness::resolve::Workspace;
use sy_harness::{Role, State, resolve};

const DATE: &str = "2026-10-22";
const T2: [&str; 4] = [
    "researcher",
    "design-system-designer",
    "priya-nair",
    "minimal",
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn open(root: &Path) -> Workspace {
    let dialect = sy_plan::dialect::detect(root).dialect;
    Workspace::open(root, sy_plan::dialect::layout(&dialect).unwrap()).unwrap()
}

/// A workspace `sy create` makes from a T2 profile: model v1, fields under `metadata`.
fn created(id: &str) -> PathBuf {
    let dest = scratch(&format!("created-{id}"));
    let text = fs::read_to_string(repo().join("corpus/t2/profiles.json")).unwrap();
    let spec = sy_plan::create::specs(&text)
        .unwrap()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap();
    sy_plan::write(&sy_plan::create::build(&spec, DATE).unwrap(), None, &dest).unwrap();
    dest
}

/// The fixtures: four `wsx`-made T2 workspaces and two `sy create` made from T2 profiles.
fn fixtures() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = T2
        .iter()
        .map(|w| (format!("wsx:{w}"), repo().join("corpus/t2").join(w)))
        .collect();
    for id in ["researcher", "design-system-designer"] {
        out.push((format!("created:{id}"), created(id)));
    }
    out
}

fn plan(role: &Role, root: &Path) -> SupplyPlan {
    compile(role, &library::harnesses().unwrap(), &open(root), DATE)
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().unwrap().is_dir() {
            if e.file_name() != ".git" {
                copy(&src, &dst);
            }
        } else {
            fs::copy(&src, &dst).unwrap();
        }
    }
}

/// A fresh folder per call: tests run in parallel and share this process.
fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("sy-compile-{}-{n}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// HC0: the role schema holds, and the built-in roles are the files in `roles/`.
#[test]
fn roles_are_valid_and_each_file_is_its_id() {
    let built_in = library::roles().unwrap();
    let mut files = 0;
    for e in fs::read_dir(repo().join("roles")).unwrap() {
        let p = e.unwrap().path();
        let r = Role::parse(&fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(
            p.file_name().unwrap().to_string_lossy(),
            format!("{}.json", r.id)
        );
        assert!(built_in.contains(&r), "{} is built in", r.id);
        files += 1;
    }
    assert_eq!(files, built_in.len());
    let s = sy_model::schema::Schemas::load().unwrap();
    let ex = repo().join("schemas/v1/examples");
    let errors = |file: &str| {
        let v = serde_json::from_str(&fs::read_to_string(ex.join(file)).unwrap()).unwrap();
        s.validate("role", &v).expect_err(file).join(" | ")
    };
    assert!(errors("role.invalid-path-in-output.json").contains("/produces/1"));
    assert!(errors("role.invalid-harness-and-output.json").contains("/produces/0"));
}

/// HC1: the same role, library and workspace give the same plan, byte for byte.
#[test]
fn the_plan_is_deterministic() {
    let fx = fixtures();
    for role in library::roles().unwrap() {
        for (ws, root) in &fx {
            let a = serde_json::to_string(&plan(&role, root)).unwrap();
            let b = serde_json::to_string(&plan(&role, root)).unwrap();
            assert_eq!(a, b, "{} on {ws}", role.id);
        }
    }
}

/// HC2: every gap of every selected harness is lowered into a requirement, and the prediction
/// says the plan fills them all.
#[test]
fn every_gap_becomes_a_requirement_and_the_plan_fills_it() {
    let lib = library::harnesses().unwrap();
    let fx = fixtures();
    for role in library::roles().unwrap() {
        for (ws, root) in &fx {
            let w = open(root);
            let p = compile(&role, &lib, &w, DATE);
            let served: BTreeSet<(String, String)> = p
                .requirements
                .iter()
                .flat_map(|r| r.needed_by.iter())
                .map(|n| (n.harness.clone(), n.criterion.clone()))
                .collect();
            for hs in &p.harnesses {
                let h = lib.iter().find(|h| h.id == hs.id).unwrap();
                for c in &resolve(h, &w).criteria {
                    if c.supply.iter().any(|b| b.state == State::Gap) {
                        assert!(
                            served.contains(&(h.id.clone(), c.id.clone())),
                            "{} on {ws}: {} {} has a gap and no requirement",
                            role.id,
                            h.id,
                            c.id
                        );
                    }
                }
                assert_eq!(
                    hs.after.gaps, 0,
                    "{} on {ws}: {} after the plan",
                    role.id, hs.id
                );
            }
            // An output with no harness is reported, never dropped.
            let named = role.produces.iter().filter(|o| o.output.is_some()).count();
            assert!(p.uncovered.len() <= named);
        }
    }
}

/// HC3: the prediction holds on disk. The drafts written into a copy of each workspace are typed
/// by its layout, indexed from their own frontmatter, and resolve every gap; and the workspace's
/// checks find nothing in them but the outline marker that says they're still to be written (and,
/// in a workspace not yet migrated, the migration notes every file there shares).
#[test]
fn drafts_written_into_a_copy_resolve_and_pass_the_checks() {
    let lib = library::harnesses().unwrap();
    let fx = fixtures();
    for role in library::roles().unwrap() {
        for (ws, root) in &fx {
            let p = plan(&role, root);
            let dir = scratch(&format!("{}-{}", role.id, ws.replace(':', "-")));
            copy(root, &dir);
            for w in p.requirements.iter().flat_map(|r| &r.fill.wires) {
                let f = dir.join(&w.path);
                let text = fs::read_to_string(&f).unwrap();
                fs::write(&f, wire_text(&text, w)).unwrap();
            }
            let layout = sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect).unwrap();
            let mut paths: BTreeSet<String> = p
                .requirements
                .iter()
                .flat_map(|r| &r.fill.wires)
                .map(|w| w.path.clone())
                .collect();
            for d in p.requirements.iter().filter_map(|r| r.fill.draft.as_ref()) {
                assert!(
                    paths.insert(d.path.clone()),
                    "{} is planned once, never over a wired file",
                    d.path
                );
                assert!(!root.join(&d.path).exists(), "{} is new", d.path);
                assert!(d.content.contains("> **To be written.**"));
                assert!(d.content.contains("## What this must make possible"));
                let to = dir.join(&d.path);
                fs::create_dir_all(to.parent().unwrap()).unwrap();
                fs::write(&to, &d.content).unwrap();
                assert!(
                    matches!(
                        layout.classify(&d.path),
                        sy_model::layout::Class::Typed { .. }
                    ),
                    "{} is typed by the layout",
                    d.path
                );
            }
            let after = open(&dir);
            for hs in &p.harnesses {
                let h = lib.iter().find(|h| h.id == hs.id).unwrap();
                let r = resolve(h, &after);
                assert_eq!(
                    (r.resolved, r.gaps),
                    (hs.after.resolved, hs.after.gaps),
                    "{} on {ws}: {} on disk matches the prediction",
                    role.id,
                    hs.id
                );
            }
            let mut ix = sy_index::Index::open_in_memory(&dir, layout).unwrap();
            ix.refresh().unwrap();
            let report = sy_check::run(&ix).unwrap();
            let new: Vec<String> = report
                .issues
                .iter()
                .filter(|i| i.check != "skills.outline")
                // An un-migrated workspace notes what its migration will change, for every file
                // alike; a draft in its conventions shares those notes. Nothing more is allowed,
                // and a migrated workspace allows nothing at all.
                .filter(|i| report.migrated || i.severity != sy_check::Severity::Info)
                .filter(|i| i.nodes.iter().any(|n| paths.contains(n)))
                .map(|i| format!("{:?} {} {:?}: {}", i.severity, i.check, i.nodes, i.summary))
                .collect();
            assert!(new.is_empty(), "{} on {ws}: {new:#?}", role.id);
            let _ = fs::remove_dir_all(&dir);
        }
    }
}

/// HC4: drafts follow the workspace's own conventions. A generated workspace nests its fields
/// under `metadata` (the Agent Skills spec), so a drafted skill does too, with comma lists.
#[test]
fn drafts_follow_the_workspace_conventions() {
    let role = library::roles()
        .unwrap()
        .into_iter()
        .find(|r| r.id == "ux-researcher")
        .unwrap();
    // A wsx-made workspace keeps its fields at the top, in flow lists.
    let flat = plan(&role, &repo().join("corpus/t2/design-system-designer"));
    assert!(!flat.conventions["hub"].nested);
    let hub = flat
        .requirements
        .iter()
        .find(|r| r.node == "hub")
        .and_then(|r| r.fill.draft.as_ref())
        .unwrap();
    assert!(hub.content.contains("\ntier: hub\n"), "{}", hub.content);
    assert!(
        hub.content.contains("\ntriggers: [research this, find out"),
        "{}",
        hub.content
    );
    // One sy create made nests them under metadata, with comma lists.
    let p = plan(&role, &created("design-system-designer"));
    assert!(p.conventions["hub"].nested);
    let hub = p
        .requirements
        .iter()
        .find(|r| r.node == "hub")
        .and_then(|r| r.fill.draft.as_ref())
        .unwrap();
    let fm = hub.content.split("\n---\n").next().unwrap();
    let top: Vec<&str> = fm
        .lines()
        .skip(1)
        .filter(|l| !l.starts_with(' '))
        .filter_map(|l| l.split_once(':').map(|(k, _)| k))
        .collect();
    assert_eq!(top, ["name", "description", "metadata"]);
    assert!(fm.contains("  tier: hub\n"));
    assert!(
        fm.contains("  level: expert\n"),
        "the role's level in the domain: {fm}"
    );
    assert!(
        fm.contains("  triggers: \"research this, find out"),
        "comma list: {fm}"
    );
    // The hub routes the same requests that select the harness it serves.
    assert!(hub.content.contains("research.finding c1"));
}

/// HC5: a role names outputs, not files. An output with no harness is uncovered; one whose words
/// match a harness picks it.
#[test]
fn outputs_pick_harnesses_by_their_words() {
    let lib = library::harnesses().unwrap();
    let ws = open(&repo().join("corpus/t2/researcher"));
    let role = Role::parse(
        r#"{"id": "analyst", "type": "role", "version": 1, "title": "Analyst",
            "domains": [{"domain": "research", "level": "hobbyist"}],
            "produces": [
              {"output": "research.brief", "terms": ["research finding", "literature review"], "weight": "core"},
              {"output": "deck.slides", "terms": ["slide deck"], "weight": "supporting"}
            ]}"#,
    )
    .unwrap();
    let p = compile(&role, &lib, &ws, DATE);
    assert_eq!(p.harnesses.len(), 1);
    assert_eq!(p.harnesses[0].id, "research.finding");
    assert_eq!(p.harnesses[0].picked, "matched to the output by its words");
    assert_eq!(p.harnesses[0].level, "hobbyist");
    assert_eq!(p.uncovered.len(), 1);
    assert_eq!(p.uncovered[0].output, "deck.slides");
    // A hobbyist's drafts teach.
    let d = p
        .requirements
        .iter()
        .find_map(|r| r.fill.draft.as_ref())
        .unwrap();
    assert!(d.content.contains("**hobbyist**"), "{}", d.content);
}

/// HC6: wire before write. Knowledge on the words that only lacks the selector's domain is
/// tagged, not drafted again; a hub of another area is offered, never chosen.
#[test]
fn an_existing_node_is_wired_before_anything_is_written() {
    let dir = scratch("wire");
    copy(&repo().join("corpus/t2/researcher"), &dir);
    let note = dir.join("08-knowledge/general/citing-sources.md");
    fs::create_dir_all(note.parent().unwrap()).unwrap();
    fs::write(
        &note,
        "---\ntitle: Citing sources\ntriggers: [citations, sources]\ncreated: 2026-10-01\n---\n\n# Citing sources\n\nHow we cite.\n",
    )
    .unwrap();
    let role = library::roles()
        .unwrap()
        .into_iter()
        .find(|r| r.id == "ux-researcher")
        .unwrap();
    let p = plan(&role, &dir);
    let r = p
        .requirements
        .iter()
        .find(|r| r.node == "knowledge" && r.words.contains(&"citations".to_owned()))
        .unwrap();
    assert_eq!(r.fill.action, "wire");
    assert!(r.fill.draft.is_none());
    assert_eq!(
        r.fill.wires[0].path,
        "08-knowledge/general/citing-sources.md"
    );
    assert_eq!(
        (
            r.fill.wires[0].field.as_str(),
            r.fill.wires[0].add.as_slice()
        ),
        ("tags", &["research".to_owned()][..])
    );
    let h = p
        .harnesses
        .iter()
        .find(|h| h.id == "research.finding")
        .unwrap();
    assert_eq!(h.after.gaps, 0);
    // Accepting the wire tags the note in its own list form, once.
    let text = fs::read_to_string(&note).unwrap();
    let wired = wire_text(&text, &r.fill.wires[0]);
    assert!(wired.contains("\ntags: [research]\n"), "{wired}");
    assert_eq!(
        wire_text(&wired, &r.fill.wires[0]),
        wired,
        "applying twice changes nothing"
    );
    let flow = wire_text(
        "---\nprerequisites: [a]\n---\nbody\n",
        &sy_harness::compile::Wire {
            path: String::new(),
            field: "prerequisites".into(),
            add: vec!["b".into()],
            why: String::new(),
        },
    );
    assert_eq!(flow, "---\nprerequisites: [a, b]\n---\nbody\n");
    let nested = wire_text(
        "---\nname: x\nmetadata:\n  tier: hub\n  prerequisites: \"a\"\n---\nbody\n",
        &sy_harness::compile::Wire {
            path: String::new(),
            field: "prerequisites".into(),
            add: vec!["b".into()],
            why: String::new(),
        },
    );
    assert_eq!(
        nested,
        "---\nname: x\nmetadata:\n  tier: hub\n  prerequisites: \"a, b\"\n---\nbody\n"
    );
    // The compiler wrote nothing: the note is as it was.
    assert!(
        fs::read_to_string(&note)
            .unwrap()
            .starts_with("---\ntitle: Citing sources\n")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compiles_on_t1c() {
    let Some(root) = std::env::var_os("SY_T1C_ROOT").map(PathBuf::from) else {
        return;
    };
    for role in library::roles().unwrap() {
        let p = plan(&role, &root);
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            serde_json::to_string(&plan(&role, &root)).unwrap()
        );
        for h in &p.harnesses {
            eprintln!(
                "t1c · {} · {}: {}/{} → {}/{}",
                role.id,
                h.id,
                h.before.resolved,
                h.before.resolved + h.before.gaps,
                h.after.resolved,
                h.after.resolved + h.after.gaps
            );
            assert_eq!(h.after.gaps, 0);
        }
        for r in &p.requirements {
            eprintln!(
                "    {} {} {} [{}]: {}",
                r.id,
                r.node,
                r.fill.action,
                r.words.join(", "),
                r.fill
                    .draft
                    .as_ref()
                    .map(|d| d.path.clone())
                    .or(r
                        .fill
                        .wires
                        .first()
                        .map(|w| format!("{} {} += {:?}", w.path, w.field, w.add)))
                    .unwrap_or_default()
            );
        }
    }
}

/// Every file under `root` and its bytes.
fn tree(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, fs::read(&p).unwrap());
            }
        }
    }
    out
}

/// HC7: accepted one by one through the proposal flow, a plan lands as predicted; undone in
/// reverse, every byte is back. A wire keeps its file's line endings.
#[test]
fn accepted_proposals_apply_as_predicted_and_undo_cleanly() {
    let lib = library::harnesses().unwrap();
    let mut fx = fixtures();
    fx.retain(|(w, _)| w != "wsx:minimal" && w != "wsx:priya-nair");
    for role in library::roles().unwrap() {
        for (ws, root) in &fx {
            let dir = scratch(&format!("accept-{}-{}", role.id, ws.replace(':', "-")));
            copy(root, &dir);
            // A note on citing sources, written on Windows: the plan wires it, CRLF kept.
            let note = dir.join("08-knowledge/general/citing-sources.md");
            fs::create_dir_all(note.parent().unwrap()).unwrap();
            fs::write(
                &note,
                "---\r\ntitle: Citing sources\r\ntriggers: [citations, sources]\r\n---\r\n\r\nHow we cite.\r\n",
            )
            .unwrap();
            let before = tree(&dir);
            let p = plan(&role, &dir);
            let accepted = proposals(&p, &dir, &[]).unwrap();
            assert_eq!(
                accepted.len(),
                p.requirements.len(),
                "{} on {ws}: one proposal per requirement",
                role.id
            );
            let mut done: Vec<sy_write::Applied> = Vec::new();
            let mut seen: Vec<String> = Vec::new();
            for a in &accepted {
                for n in &a.needs {
                    assert!(seen.contains(n), "{}: {n} comes first", a.requirement);
                }
                done.push(sy_write::apply(&dir, &a.proposal, Duration::ZERO).unwrap());
                seen.push(a.requirement.clone());
            }
            if role
                .produces
                .iter()
                .any(|o| o.harness.as_deref() == Some("research.finding"))
            {
                let wired = fs::read_to_string(&note).unwrap();
                assert!(wired.contains("tags: [research]\r\n"), "{ws}: {wired:?}");
                assert!(
                    !wired.replace("\r\n", "").contains('\n'),
                    "CRLF kept: {wired:?}"
                );
            }
            let after = open(&dir);
            for hs in &p.harnesses {
                let h = lib.iter().find(|h| h.id == hs.id).unwrap();
                let r = resolve(h, &after);
                assert_eq!(
                    (r.resolved, r.gaps),
                    (hs.after.resolved, hs.after.gaps),
                    "{} on {ws}: {} accepted matches the prediction",
                    role.id,
                    hs.id
                );
            }
            for a in done.iter().rev() {
                sy_write::undo(&dir, a).unwrap();
            }
            assert_eq!(
                tree(&dir),
                before,
                "{} on {ws}: undo puts every byte back",
                role.id
            );
            let _ = fs::remove_dir_all(&dir);
        }
    }
}

/// Accepting part of a plan proposes only that part, and a stale draft is refused.
#[test]
fn accepting_part_of_a_plan_and_a_stale_plan() {
    let role = library::roles()
        .unwrap()
        .into_iter()
        .find(|r| r.id == "ux-researcher")
        .unwrap();
    let dir = scratch("accept-part");
    copy(&repo().join("corpus/t2/design-system-designer"), &dir);
    let p = plan(&role, &dir);
    let spoke = p.requirements.iter().find(|r| r.node == "spokes").unwrap();
    let hub = p.requirements.iter().find(|r| r.node == "hub").unwrap();
    let one = proposals(&p, &dir, std::slice::from_ref(&spoke.id)).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(
        one[0].needs,
        vec![hub.id.clone()],
        "a spoke's new hub comes first"
    );
    assert!(
        one[0]
            .proposal
            .why
            .contains(&format!("Accept {} first.", hub.id))
    );
    // Someone wrote the hub's file since the plan was made: the plan is stale.
    let d = hub.fill.draft.as_ref().unwrap();
    fs::create_dir_all(dir.join(&d.path).parent().unwrap()).unwrap();
    fs::write(dir.join(&d.path), "mine\n").unwrap();
    let err = proposals(&p, &dir, std::slice::from_ref(&hub.id)).unwrap_err();
    assert!(err.contains("compile the plan again"), "{err}");
    let _ = fs::remove_dir_all(&dir);
}

/// L1.7: a draft on a topic, with no role behind it, follows the workspace's conventions.
#[test]
fn a_topic_draft_follows_the_workspace_conventions() {
    use sy_harness::compile::{TopicKind, topic_draft, topic_words};
    assert_eq!(
        topic_words("What do I already know about the release notes?"),
        ["release", "notes"]
    );
    for (name, root) in fixtures() {
        let ws = open(&root);
        let note = topic_draft(&ws, TopicKind::Note, "release notes", "writing", DATE)
            .unwrap_or_else(|| panic!("{name}: no note"));
        assert!(
            note.path.ends_with("release-notes.md"),
            "{name}: {}",
            note.path
        );
        assert!(!root.join(&note.path).exists(), "{name}: {}", note.path);
        assert!(note.content.starts_with("---\n"), "{name}");
        assert!(note.content.contains("\n# Release Notes\n"), "{name}");
        assert!(note.content.contains("> **To be written.**"), "{name}");
        assert!(
            !note.content.contains("What this must make possible"),
            "{name}: a gathering meets no criteria"
        );
        let skill = topic_draft(&ws, TopicKind::Skill, "release notes", "writing", DATE)
            .unwrap_or_else(|| panic!("{name}: no skill"));
        assert!(skill.path.ends_with("/SKILL.md"), "{name}: {}", skill.path);
        assert!(skill.content.contains("tier"), "{name}");
        // The layout types where it lands, so the index reads it as what it is.
        let dialect = sy_plan::dialect::detect(&root).dialect;
        let layout = sy_plan::dialect::layout(&dialect).unwrap();
        for (path, t) in [(&note.path, "knowledge"), (&skill.path, "skill")] {
            assert!(
                matches!(layout.classify(path), sy_model::layout::Class::Typed { node_type, .. } if node_type.as_str() == t),
                "{name}: {path}"
            );
        }
    }
    let ws = open(&fixtures()[0].1);
    assert!(topic_draft(&ws, TopicKind::Note, "the of and", "x", DATE).is_none());
}
