//! Preview and write (L6.7), offline: the catalog's sources are local git repositories.

use std::path::Path;
use std::process::Command;

use serde_json::json;
use sy_model::sources::{ItemKind, ItemRef, LockEntry, Mode, SourcesLock};
use sy_source::catalog::{Catalog, CatalogSource, Persona};

use super::*;
use crate::start::{Person, Start};

const DATE: &str = "2026-11-17";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=test@example.com",
            "-c",
            "user.name=Test",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn write(at: &Path, rel: &str, text: &str) {
    let p = at.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

const PDF: &str = "---\nname: pdf\ndescription: Read, fill and merge PDF files. Use when a PDF is opened, filled or merged.\nlicense: Apache-2.0\n---\n\n# PDF\n\nUse the bundled reference before editing a form.\n";

/// A source repository with two skills and a connector, and a catalog pinning all three.
struct Fixture {
    _tmp: tempfile::TempDir,
    src: std::path::PathBuf,
    catalog: Catalog,
    cx: sy_source::Context,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    write(&src, "skills/pdf/SKILL.md", PDF);
    write(
        &src,
        "skills/pdf/reference.md",
        "# Reference\n\nForms first.\n",
    );
    write(
        &src,
        "skills/brand/SKILL.md",
        "---\nname: brand\ndescription: Brand rules. Use for brand work.\nlicense: Apache-2.0\n---\n\n# Brand\n",
    );
    write(&src, "server.json", "{\"name\": \"files\"}\n");
    git(&src, &["init", "--quiet"]);
    git(&src, &["add", "-A"]);
    git(&src, &["commit", "--quiet", "-m", "first"]);
    let commit = git(&src, &["rev-parse", "HEAD"]);
    let location = format!("file://{}", src.display());
    let entry = |path: &str, kind: ItemKind, name: &str, hash: Option<String>| LockEntry {
        item: ItemRef {
            source: "fixture".to_owned(),
            path: path.to_owned(),
            kind: Some(kind),
            name: Some(name.to_owned()),
        },
        kind,
        commit: Some(commit.clone()),
        version: None,
        hash: hash.unwrap_or_else(|| sy_source::tree::hash(&src, path).unwrap()),
        licence: "Apache-2.0".to_owned(),
        adopted: DATE.to_owned(),
        mode: Mode::Link,
        path: None,
        combined_from: None,
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    };
    let lock = SourcesLock {
        entries: vec![
            entry("skills/pdf", ItemKind::Skill, "pdf", None),
            // Pinned at bytes the source doesn't have: its fetch fails, so it falls back to a link.
            entry(
                "skills/brand",
                ItemKind::Skill,
                "brand",
                Some(format!("sha256:{}", "0".repeat(64))),
            ),
            entry("server.json", ItemKind::McpServer, "files", None),
        ],
        ..Default::default()
    };
    let item = |path: &str, kind: &str, name: &str, part: &str| json!({"source": "fixture", "path": path, "kind": kind, "name": name, "part": part, "offer": "bundle", "licence": "Apache-2.0"});
    let persona = |number: u32,
                   id: &str,
                   items: serde_json::Value,
                   defaults: serde_json::Value|
     -> Persona {
        serde_json::from_value(json!({
            "version": 1, "id": id, "number": number, "name": id, "summary": "A test persona.",
            "default": number == 1, "method": "None", "filing": "None", "gate": "Done means checked",
            "items": items, "defaults": defaults, "links": []
        }))
        .unwrap()
    };
    let base = Catalog::builtin().unwrap();
    let base_defaults = serde_json::to_value(&base.base().unwrap().defaults).unwrap();
    let catalog = Catalog {
        dir: tmp.path().join("catalog"),
        sources: vec![CatalogSource {
            id: "fixture".to_owned(),
            location,
            git_ref: None,
            whole_method: false,
            note: None,
        }],
        personas: vec![
            persona(
                0,
                "base",
                json!([item("server.json", "mcp-server", "files", "connector")]),
                base_defaults,
            ),
            persona(
                1,
                "tester",
                json!([
                    item("skills/pdf", "skill", "pdf", "skill"),
                    item("skills/brand", "skill", "brand", "skill"),
                ]),
                json!([]),
            ),
        ],
        lock,
    };
    let cx = sy_source::Context::new(tmp.path().join("no-workspace"), tmp.path().join("cache"));
    Fixture {
        _tmp: tmp,
        src,
        catalog,
        cx,
    }
}

fn key(path: &str) -> ItemKey {
    ItemKey {
        source: "fixture".to_owned(),
        path: path.to_owned(),
    }
}

fn started(f: &Fixture) -> crate::start::Started {
    crate::start::spec(
        &f.catalog,
        &Start::Persona {
            persona: "tester".to_owned(),
        },
        &Person {
            name: "Ada Lovelace".to_owned(),
            handle: String::new(),
        },
    )
    .unwrap()
}

/// The Create gate on a written plan: every critical or high issue.
fn gate(plan: &Plan) -> Vec<String> {
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("ws");
    crate::write(plan, None, &dest).unwrap();
    let mut ix =
        sy_index::Index::open_in_memory(&dest, crate::dialect::layout("snds-workspace").unwrap())
            .unwrap();
    ix.refresh().unwrap();
    sy_check::run(&ix)
        .unwrap()
        .issues
        .into_iter()
        .filter(|i| i.severity <= sy_check::Severity::High)
        .map(|i| format!("{} {:?}: {}", i.check, i.nodes, i.summary))
        .collect()
}

#[test]
fn each_item_is_fetched_on_its_own_and_a_failure_is_said() {
    let f = fixture();
    let pdf = fetch(&f.catalog, &key("skills/pdf"), &f.cx).unwrap();
    assert_eq!((pdf.state.as_str(), pdf.files), ("copied", 2));
    let link = fetch(&f.catalog, &key("server.json"), &f.cx).unwrap();
    assert_eq!(
        link.state, "linked",
        "a connector is read in place, never copied"
    );
    let brand = fetch(&f.catalog, &key("skills/brand"), &f.cx).unwrap();
    assert_eq!(brand.state, "failed");
    assert!(brand.why.unwrap().contains("changed since it was pinned"));
    // Only catalog items can be fetched: the app names an item, never where to read it.
    assert!(fetch(&f.catalog, &key("../../etc"), &f.cx).is_err());
}

#[test]
fn the_preview_shows_every_file_grouped_with_its_origin_and_the_fallbacks() {
    let f = fixture();
    let s = started(&f);
    let keep: Vec<ItemKey> = s.placements.iter().map(|p| key(&p.path)).collect();
    assert_eq!(keep.len(), 3);
    let (copies, fallbacks) = super::copies(&f.catalog, &keep, &f.cx, DATE).unwrap();
    assert_eq!(
        fallbacks
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>(),
        vec!["brand"]
    );
    let only: Vec<Copy> = copies.iter().map(|(_, c)| c.clone()).collect();
    let plan = build(&s.spec, &only, DATE).unwrap();
    let paths: Vec<&str> = plan.files.iter().map(|x| x.path.as_str()).collect();
    assert!(paths.contains(&"03-skills/pdf/SKILL.md"));
    assert!(paths.contains(&"03-skills/pdf/reference.md"));
    assert!(
        !paths.iter().any(|p| p.starts_with("03-skills/brand")),
        "a fallback is linked, not copied"
    );
    // Every item is in the lock: the copy at its place, the others linked.
    let lock = plan
        .files
        .iter()
        .find(|x| x.path == "sources.lock")
        .unwrap();
    let Content::Text { text } = &lock.content else {
        panic!()
    };
    let lock = sy_model::sources::parse(text).unwrap();
    let modes: Vec<(&str, Mode, Option<&str>)> = lock
        .entries
        .iter()
        .map(|e| (e.item.path.as_str(), e.mode, e.path.as_deref()))
        .collect();
    assert_eq!(
        modes,
        vec![
            ("server.json", Mode::Link, None),
            ("skills/brand", Mode::Link, None),
            ("skills/pdf", Mode::Copy, Some("03-skills/pdf")),
        ]
    );

    let p = preview(&plan, &copies, fallbacks);
    assert_eq!(p.files as usize, plan.files.len());
    let ids: Vec<&str> = p.groups.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(ids, vec!["contract", "skills", "connectors"]);
    assert_eq!(p.groups[0].rows[0].path, "AGENTS.md", "the contract leads");
    let all: Vec<&PreviewRow> = p.groups.iter().flat_map(|g| &g.rows).collect();
    // Every planned file is in exactly one row.
    let mut listed: Vec<&str> = all
        .iter()
        .flat_map(|r| r.files.iter().map(String::as_str))
        .collect();
    listed.sort_unstable();
    assert_eq!(listed, paths);
    let pdf = all.iter().find(|r| r.path == "03-skills/pdf/").unwrap();
    assert_eq!(pdf.origin, "catalog");
    assert_eq!(pdf.licence.as_deref(), Some("Apache-2.0"));
    assert_eq!(pdf.from, format!("file://{}", f.src.display()));
    assert_eq!(pdf.lead, "03-skills/pdf/SKILL.md");
    assert!(pdf.text.starts_with("---\nname: pdf\n"));
    assert_eq!(pdf.key, Some(key("skills/pdf")));
    let agents = all.iter().find(|r| r.path == "AGENTS.md").unwrap();
    assert_eq!(agents.origin, "default");
    assert!(agents.from.starts_with("Synapse default"));
    let link = all
        .iter()
        .find(|r| r.origin == "link" && r.path == "files")
        .unwrap();
    assert!(link.files.is_empty(), "a linked item writes nothing");
    let gated = all
        .iter()
        .find(|r| r.path == "03-skills/done-gate/")
        .unwrap();
    assert_eq!(gated.origin, "default");
    assert!(
        p.groups[2]
            .rows
            .iter()
            .any(|r| r.path == "03-skills/done-gate/")
    );
}

#[test]
fn a_dropped_item_is_left_out_and_the_write_passes_the_create_gate() {
    let f = fixture();
    let s = started(&f);
    // The person drops the connector: only the pdf skill is kept.
    let (copies, fallbacks) = super::copies(&f.catalog, &[key("skills/pdf")], &f.cx, DATE).unwrap();
    assert!(fallbacks.is_empty());
    let only: Vec<Copy> = copies.into_iter().map(|(_, c)| c).collect();
    let plan = build(&s.spec, &only, DATE).unwrap();
    let Content::Text { text } = &plan
        .files
        .iter()
        .find(|x| x.path == "sources.lock")
        .unwrap()
        .content
    else {
        panic!()
    };
    assert!(
        !text.contains("server.json"),
        "a dropped item isn't in the lock"
    );
    assert_eq!(gate(&plan), Vec::<String>::new());

    // The write: one step through Create's writer, the copy's bytes exactly as pinned.
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("ws");
    let w = crate::write(&plan, None, &dest).unwrap();
    assert_eq!(w.files, plan.files.len());
    // The copy as pinned, with only its permanent ID added (the drift audit's rule undoes it).
    let written = std::fs::read_to_string(dest.join("03-skills/pdf/SKILL.md")).unwrap();
    let id = crate::create::node_id(&s.spec.id, "03-skills/pdf/SKILL.md");
    assert_eq!(
        written,
        PDF.replacen(
            "license: Apache-2.0\n",
            &format!("license: Apache-2.0\nmetadata:\n  id: {id}\n  tier: cross-cutting\n"),
            1
        )
    );
    assert_eq!(
        std::fs::read_to_string(dest.join("03-skills/pdf/reference.md")).unwrap(),
        sy_model::id::with_id(
            "# Reference\n\nForms first.\n",
            &crate::create::node_id(&s.spec.id, "03-skills/pdf/reference.md")
        )
    );
    // A second write into the same folder is refused, and changes nothing.
    assert!(crate::write(&plan, None, &dest).is_err());
}

/// A copied skill has no triggers, so before this no request reached one: it wasn't in the
/// registry, and a rebuilt registry listed it with no phrases. The copy itself never changes.
#[test]
fn a_copied_skill_is_found_by_phrase_and_still_matches_its_pin() {
    let f = fixture();
    let s = started(&f);
    let (copies, _) = super::copies(&f.catalog, &[key("skills/pdf")], &f.cx, DATE).unwrap();
    let only: Vec<Copy> = copies.into_iter().map(|(_, c)| c).collect();
    let plan = build(&s.spec, &only, DATE).unwrap();
    let dest = f.src.parent().unwrap().join("found");
    crate::write(&plan, None, &dest).unwrap();

    let router = sy_route::Router::load_on(&dest, &dest.join("no-device"));
    assert_eq!(
        router.load_set("Use the PDF skill on this form").load,
        ["pdf"]
    );
    assert!(router.load_set("a sentence about lunch").load.is_empty());

    let read = |p: &str| std::fs::read_to_string(dest.join(p)).unwrap();
    assert!(!read("03-skills/pdf/SKILL.md").contains("triggers"));
    let lock = sy_model::sources::parse(&read(sy_model::sources::FILE)).unwrap();
    assert_eq!(
        lock.entries[0].check(&dest).unwrap(),
        sy_model::sources::HashCheck::Matches
    );
    assert!(read("03-skills/_INDEX.md").contains("- [pdf](pdf/SKILL.md) — Read, fill and merge"));
    let pack = read(".agents/context-pack.md");
    assert!(
        pack.contains("- **pdf** (the pdf skill): Read, fill and merge"),
        "{pack}"
    );
    // Rebuilding from the files gives the same answer, so the workspace starts current.
    assert_eq!(
        crate::registry::plan(&dest).unwrap(),
        crate::registry::Plan::Current
    );
}

#[test]
fn nothing_kept_is_create_alone_and_a_taken_place_is_refused() {
    let f = fixture();
    let s = started(&f);
    let plain = crate::create::build(&s.spec, DATE).unwrap();
    assert_eq!(build(&s.spec, &[], DATE).unwrap(), plain);

    let (copies, _) = super::copies(&f.catalog, &[key("skills/pdf")], &f.cx, DATE).unwrap();
    let mut c = copies[0].1.clone();
    c.place = Some("03-skills/session-start".to_owned());
    let e = place(plain, &[c], &s.spec.id).unwrap_err();
    assert!(e.contains("already in the workspace"), "{e}");
}

#[test]
fn a_copied_skill_gets_its_id_and_a_tier_where_the_schema_wants_them() {
    let bare = "---\nname: a\ndescription: d\n---\n\n# A\n";
    assert_eq!(
        sy_model::id::with_id_for_copy(bare, "ID"),
        "---\nname: a\ndescription: d\nmetadata:\n  id: ID\n  tier: cross-cutting\n---\n\n# A\n"
    );
    let meta = "---\nname: a\ndescription: d\nmetadata:\n  author: x\n---\n";
    assert_eq!(
        sy_model::id::with_id_for_copy(meta, "ID"),
        "---\nname: a\ndescription: d\nmetadata:\n  id: ID\n  tier: cross-cutting\n  author: x\n---\n"
    );
    let tiered = "---\nname: a\ndescription: d\nmetadata:\n  tier: hub\n---\n";
    assert!(!sy_model::id::with_id_for_copy(tiered, "ID").contains("cross-cutting"));
    // Not a skill: the model's own rule.
    assert_eq!(
        sy_model::id::with_id_for_copy("# Notes\n", "ID"),
        sy_model::id::with_id("# Notes\n", "ID")
    );
}

#[test]
fn the_seam_makes_a_copy_or_a_link_with_its_lock_entry() {
    let f = fixture();
    let pdf = item(&f.catalog, &key("skills/pdf")).unwrap();
    let files =
        sy_source::catalog::fetch::files(&pdf.provenance, pdf.kind, &pdf.name, &f.cx).unwrap();
    let c = crate::start::adopted(&pdf, Some(files), DATE);
    assert_eq!(c.place.as_deref(), Some("03-skills/pdf"));
    assert_eq!(c.entry.mode, Mode::Copy);
    assert_eq!(c.entry.path.as_deref(), Some("03-skills/pdf"));
    assert_eq!(c.entry.adopted, DATE);
    assert_eq!(c.entry.commit, Some(pdf.provenance.commit.clone()));
    let l = crate::start::adopted(&pdf, None, DATE);
    assert_eq!(
        (l.place, l.files.len(), l.entry.mode),
        (None, 0, Mode::Link)
    );
}

#[test]
fn a_copied_skill_goes_under_its_own_name_and_a_clash_is_refused() {
    let f = fixture();
    let s = started(&f);
    // A catalog item named apart from the skill it holds (`blader-humanizer` holds `humanizer`).
    let mut pdf = item(&f.catalog, &key("skills/pdf")).unwrap();
    pdf.name = "acme-pdf".to_owned();
    assert_eq!(
        crate::start::placement(&pdf).place.as_deref(),
        Some("03-skills/acme-pdf"),
        "before its files are read, the catalog's name is all there is"
    );
    let files =
        sy_source::catalog::fetch::files(&pdf.provenance, pdf.kind, &pdf.name, &f.cx).unwrap();
    assert_eq!(crate::start::skill_name(&files).as_deref(), Some("pdf"));
    let c = crate::start::adopted(&pdf, Some(files.clone()), DATE);
    assert_eq!(c.place.as_deref(), Some("03-skills/pdf"));
    assert_eq!(c.entry.path.as_deref(), Some("03-skills/pdf"));
    let plan = build(&s.spec, std::slice::from_ref(&c), DATE).unwrap();
    assert!(
        plan.files
            .iter()
            .any(|x| x.path == "03-skills/pdf/SKILL.md")
    );
    assert_eq!(gate(&plan), Vec::<String>::new());

    // Two items holding skills of one name: the second is refused, not renamed.
    let e = build(&s.spec, &[c.clone(), c], DATE).unwrap_err();
    assert!(e.contains("a skill of that name"), "{e}");

    // A name that can't be a folder: the catalog's name is kept (skills.spec then says so).
    let mut odd = files;
    odd[0].text = odd[0].text.replacen("name: pdf", "name: PDF Tools", 1);
    assert_eq!(crate::start::skill_name(&odd), None);
    let c = crate::start::adopted(&pdf, Some(odd), DATE);
    assert_eq!(c.place.as_deref(), Some("03-skills/acme-pdf"));
}

#[test]
fn a_copy_that_takes_the_name_of_one_of_creates_skills_is_refused() {
    let f = fixture();
    let s = started(&f);
    let pdf = item(&f.catalog, &key("skills/pdf")).unwrap();
    let mut files =
        sy_source::catalog::fetch::files(&pdf.provenance, pdf.kind, &pdf.name, &f.cx).unwrap();
    files[0].text = files[0]
        .text
        .replacen("name: pdf", "name: session-start", 1);
    let c = crate::start::adopted(&pdf, Some(files), DATE);
    assert_eq!(c.place.as_deref(), Some("03-skills/session-start"));
    let e = build(&s.spec, &[c], DATE).unwrap_err();
    assert!(e.contains("already in the workspace"), "{e}");
}

fn registry_of(plan: &Plan) -> serde_json::Value {
    let f = plan
        .files
        .iter()
        .find(|f| f.path == crate::registry::REGISTRY)
        .unwrap();
    let Content::Text { text } = &f.content else {
        panic!("the registry is text")
    };
    serde_json::from_str(text).unwrap()
}

/// Needs the network: every persona's catalog items read from GitHub at their pins, written with
/// the persona's workspace, and the Create gate. Run it by hand:
/// `cargo test -p sy-plan --lib real_catalog -- --ignored --nocapture`.
#[test]
#[ignore = "reads GitHub"]
fn real_catalog_items_are_read_at_their_pins_and_pass_the_create_gate() {
    let catalog = Catalog::builtin().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let cx = sy_source::Context::new(tmp.path().join("no-workspace"), tmp.path().join("cache"));
    let mut failing = Vec::new();
    for b in sy_source::catalog::bundle::bundles(&catalog) {
        let s = crate::start::spec(
            &catalog,
            &Start::Persona {
                persona: b.id.clone(),
            },
            &Person {
                name: "Ada Lovelace".to_owned(),
                handle: String::new(),
            },
        )
        .unwrap();
        let keep: Vec<ItemKey> = s
            .placements
            .iter()
            .map(|p| ItemKey {
                source: p.source.clone(),
                path: p.path.clone(),
            })
            .collect();
        let (copies, fallbacks) = super::copies(&catalog, &keep, &cx, DATE).unwrap();
        for f in &fallbacks {
            println!("{}: {} linked instead: {}", b.id, f.name, f.why);
        }
        let only: Vec<Copy> = copies.into_iter().map(|(_, c)| c).collect();
        let plan = build(&s.spec, &only, DATE).unwrap();
        let reg = registry_of(&plan);
        for c in &only {
            let Some(n) = c
                .place
                .as_deref()
                .and_then(|p| p.strip_prefix("03-skills/"))
            else {
                continue;
            };
            println!("  {n}: {}", reg["skills"][n]["triggers"]);
        }
        let issues = gate(&plan);
        println!(
            "{}: {} files, {} linked instead, {} gate issues",
            b.id,
            plan.files.len(),
            fallbacks.len(),
            issues.len()
        );
        for i in &issues {
            println!("  {}: {i}", b.id);
        }
        failing.extend(issues);
    }
    assert_eq!(failing, Vec::<String>::new());
}

/// D291: a fitted skill's note is written beside it, the skill and its pin stay as they came, and
/// an existing workspace finds only the skills with no note.
#[test]
fn a_fitted_skill_keeps_its_pin_and_its_note_passes_the_create_gate() {
    use crate::fit::{self, Fit};
    let f = fixture();
    let s = started(&f);
    let (copies, _) = super::copies(&f.catalog, &[key("skills/pdf")], &f.cx, DATE).unwrap();
    let only: Vec<Copy> = copies.iter().map(|(_, c)| c.clone()).collect();
    let plain = build(&s.spec, &only, DATE).unwrap();
    let fits = ["pdf", "brand"].map(|n| Fit {
        skill: n.to_owned(),
        changes: vec!["Work at an expert's level: skip the basics.".to_owned()],
    });
    let plan = fit::place(plain.clone(), &fits, &s.spec.id).unwrap();
    let added: Vec<&str> = plan
        .files
        .iter()
        .filter(|x| !plain.files.iter().any(|y| y == *x))
        .map(|x| x.path.as_str())
        .collect();
    // Only the note: nothing for a skill that wasn't copied, and no other file changed.
    assert_eq!(added, ["04-preferences/skills/pdf.md"]);
    assert_eq!(gate(&plan), Vec::<String>::new());

    let shown = preview(&plan, &copies, Vec::new());
    let skills = shown.groups.iter().find(|g| g.id == "skills").unwrap();
    let row = skills.rows.iter().find(|r| r.path == added[0]).unwrap();
    assert_eq!(
        (row.origin.as_str(), row.from.as_str()),
        ("yours", "How a skill fits you")
    );

    let out = tempfile::tempdir().unwrap();
    let write = |plan: &Plan, name: &str| {
        let dest = out.path().join(name);
        crate::write(plan, None, &dest).unwrap();
        dest
    };
    let dest = write(&plan, "fitted");
    let bare = write(&plain, "plain");
    let pin = |root: &Path| {
        let lock = std::fs::read_to_string(root.join("sources.lock")).unwrap();
        let lock = sy_model::sources::parse(&lock).unwrap();
        let entry = lock
            .entries
            .into_iter()
            .find(|e| e.item.path == "skills/pdf");
        entry.unwrap().check(root).unwrap()
    };
    // The skill has no `metadata` of its own, so Create adds a block: that isn't a hand edit.
    assert_eq!(pin(&bare), sy_model::sources::HashCheck::Matches);
    assert_eq!(pin(&dest), sy_model::sources::HashCheck::Matches);
    assert_eq!(fit::unfitted(&dest).unwrap(), vec![]);
    let bare = fit::unfitted(&bare).unwrap();
    assert_eq!(bare.len(), 1);
    assert_eq!(bare[0].0, "pdf");
}
