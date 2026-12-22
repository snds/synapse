use super::*;

const SKILL: &str = r#"---
name: <% tp.file.title.toLowerCase().replace(/ /g, "-") %>
description: >
  One or two sentences. What this skill is.
aliases:
  - <% tp.file.title.toLowerCase().replace(/ /g, "-") %>
metadata:
  synapse.triggers: "keyword, another phrase"
  synapse.tier: "spoke"
  synapse.hub: "<parent-hub>"
  synapse.prerequisites: "<parent-hub>"
  synapse.spec_version: "3.0"
---

# <% tp.file.title %>

> **How to use this template:** see [[skill-frontmatter]].

## Purpose
What problem this solves. For a spoke, state the one
line: "Foundations: [[<foundation>]]. This spoke covers <medium>-specific application only."
Name the layer it realizes.

## Defers-to
<!-- Delete when it wraps nothing. -->
- Workspace doctrine wins: [[13-domain-rigor-stack]]

## Related
- hub → [[<parent-hub>]]
- peer ↔ [[<sibling-skill>]]
"#;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn at(day: u32) -> NaiveDateTime {
    chrono::NaiveDate::from_ymd_opt(2026, 12, day)
        .unwrap()
        .and_hms_opt(9, 0, 0)
        .unwrap()
}

fn make(root: &Path, kind: &Kind) -> Result<Made, Refused> {
    plan(root, kind, at(22), &BTreeMap::new())
}

fn text(m: &Made, path: &str) -> String {
    let p = m.proposal.as_ref().unwrap();
    let c = p.changes.iter().find(|c| c.path == path).unwrap();
    String::from_utf8(c.after.clone()).unwrap()
}

fn new_project(title: &str, triggers: &[&str]) -> Kind {
    Kind::Project {
        title: title.into(),
        summary: "Plan the move.".into(),
        triggers: triggers.iter().map(|t| (*t).to_owned()).collect(),
    }
}

fn new_skill(name: &str, tier: &str, hub: Option<&str>, triggers: &[&str]) -> Kind {
    Kind::Skill {
        name: name.into(),
        tier: tier.into(),
        hub: hub.map(str::to_owned),
        description: String::new(),
        triggers: triggers.iter().map(|t| (*t).to_owned()).collect(),
    }
}

fn hub(root: &Path) {
    write(
        root,
        "03-skills/lead-qa/SKILL.md",
        "---\nname: lead-qa\ndescription: Quality.\nmetadata:\n  synapse.tier: hub\n  synapse.triggers: \"qa, testing\"\n---\n\n## Related\n- spoke → [[old]]\n- peer ↔ [[x]]\n",
    );
}

#[test]
fn a_project_gets_the_next_number_a_baton_and_its_line() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(r, "07-projects/09-old/README.md", "x");
    write(
        r,
        "06-context/project-context.md",
        "# C\n\n## Active Projects\n\n_Notes._\n\n- **Old:** x\n\n## Later\n\n- y\n",
    );
    let m = make(r, &new_project("Garden Move: v2", &["garden"])).unwrap();
    assert_eq!(m.path, "07-projects/10-garden-move-v2/README.md");
    let readme = text(&m, &m.path);
    assert!(
        readme.contains("title: \"Garden Move: v2\"\nstatus: Planning\ntriggers: [\"garden\"]\ncreated: 2026-12-22\n"),
        "{readme}"
    );
    assert!(readme.ends_with("# Garden Move: v2\n\nPlan the move.\n"));
    let baton = text(&m, "07-projects/10-garden-move-v2/SESSION-STATE.md");
    assert!(baton.starts_with("# SESSION-STATE — Garden Move: v2\n") && !baton.contains("{{"));
    assert_eq!(
        text(&m, "06-context/project-context.md"),
        "# C\n\n## Active Projects\n\n_Notes._\n\n- **Garden Move: v2 (2026-12-22, new):** Plan the move. Live state → [handoff](../07-projects/10-garden-move-v2/SESSION-STATE.md).\n- **Old:** x\n\n## Later\n\n- y\n"
    );
    assert_eq!(
        make(r, &new_project("Old", &[])).unwrap_err(),
        no("name: There's already a project at 09-old.")
    );
    assert!(matches!(
        make(r, &new_project(" … ", &[])),
        Err(Refused::Words(_))
    ));
}

#[test]
fn a_skill_from_the_workspaces_template_leaves_nothing_unfilled() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    hub(r);
    write(r, "00-bootstrap/templates/skill.md", SKILL);
    let m = make(
        r,
        &new_skill("release-notes", "spoke", Some("lead-qa"), &["what shipped"]),
    )
    .unwrap();
    assert_eq!(
        text(&m, "03-skills/release-notes/SKILL.md"),
        r#"---
name: release-notes
description: "Release Notes. Use for what shipped."
aliases:
  - release-notes
metadata:
  synapse.triggers: "what shipped"
  synapse.tier: "spoke"
  synapse.hub: "lead-qa"
  synapse.prerequisites: "lead-qa"
  synapse.spec_version: "3.0"
---

# Release Notes

## Purpose

What problem this solves. Name the layer it realizes.

## Related

- hub → [[lead-qa]]
"#
    );
    assert!(
        text(&m, "03-skills/lead-qa/SKILL.md")
            .ends_with("- spoke → [[old]]\n- spoke → [[release-notes]]\n- peer ↔ [[x]]\n")
    );
    let alone = make(r, &new_skill("solo", "hub", None, &["solo"])).unwrap();
    let alone = text(&alone, "03-skills/solo/SKILL.md");
    assert!(!alone.contains("hub:") && !alone.contains("[["), "{alone}");
}

#[test]
fn a_skill_says_which_field_is_wrong() {
    let d = tempfile::tempdir().unwrap();
    hub(d.path());
    let field = |k: Kind| match make(d.path(), &k).unwrap_err() {
        Refused::Words(w) => w.split(':').next().unwrap().to_owned(),
        Refused::Asks(_) => panic!(),
    };
    assert_eq!(field(new_skill("Bad Name", "hub", None, &[])), "name");
    assert_eq!(field(new_skill("lead-qa", "hub", None, &[])), "name");
    assert_eq!(field(new_skill("a", "spoke", None, &[])), "hub");
    assert_eq!(field(new_skill("a", "spoke", Some("gone"), &[])), "hub");
    assert_eq!(field(new_skill("a", "hub", None, &["Testing"])), "triggers");
}

#[test]
fn a_skill_without_a_template_joins_the_registry_the_app_writes() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    hub(r);
    write(
        r,
        registry::REGISTRY,
        "{\"skills\": {}, \"load_chains\": {}}",
    );
    let m = make(r, &new_skill("base", "foundation", None, &["base"])).unwrap();
    assert!(text(&m, "03-skills/base/SKILL.md").contains("\n  tier: foundation\n"));
    let reg: serde_json::Value = serde_json::from_str(&text(&m, registry::REGISTRY)).unwrap();
    assert_eq!(reg["skills"]["base"]["tier"], "foundation");
    assert_eq!(reg["skills"]["lead-qa"]["tier"], "hub");
    write(
        r,
        registry::REGISTRY,
        "{\"generated_from\": \"x.py\", \"skills\": {}}",
    );
    let m = make(r, &new_skill("base", "foundation", None, &["base"])).unwrap();
    assert_eq!(m.proposal.unwrap().changes.len(), 1);
}

#[test]
fn a_daily_note_carries_open_tasks_and_is_never_written_over() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(
        r,
        "05-artifacts/active/daily/2026/2026-12-19.md",
        "## Tasks\n- [ ] Call Ada\n  - by noon\n- [x] Done\n- [ ] \n- [ ] Call Ada\n\n## Notes\n- [ ] not a task\n",
    );
    write(
        r,
        "05-artifacts/active/daily/2025/2025-12-30.md",
        "## Tasks\n- [ ] Older\n",
    );
    let m = make(r, &Kind::Daily).unwrap();
    assert_eq!(m.path, "05-artifacts/active/daily/2026/2026-12-22.md");
    let note = text(&m, &m.path);
    assert!(note.contains("# 2026-12-22 — Tuesday\n"));
    assert!(
        note.contains("### Carried forward\n- [ ] Call Ada\n  - by noon\n\n### New\n- [ ] \n"),
        "{note}"
    );
    write(r, &m.path, "mine");
    let again = make(r, &Kind::Daily).unwrap();
    assert!(again.proposal.is_none() && again.path == m.path);
}

#[test]
fn a_template_prompt_is_asked_and_an_unknown_call_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let t = "00-bootstrap/templates/daily-note.md";
    write(r, t, "m: <% tp.system.prompt(\"Machine\") %>\n");
    assert_eq!(
        make(r, &Kind::Daily).unwrap_err(),
        Refused::Asks(vec!["Machine".into()])
    );
    let answers = BTreeMap::from([("Machine".to_owned(), "Voyager".to_owned())]);
    let m = plan(r, &Kind::Daily, at(22), &answers).unwrap();
    assert_eq!(text(&m, &m.path), "m: Voyager\n");
    write(
        r,
        "02-shared-references/devices.json",
        r#"{"devices": [{"hostnames": ["Voyager-2"]}]}"#,
    );
    let known = machine(r, "voyager-2.local", BTreeMap::new());
    assert_eq!(known["Machine"], "Voyager-2");
    write(r, t, "<% tp.web.daily_quote() %>");
    assert_eq!(
        make(r, &Kind::Daily).unwrap_err(),
        no("The template asks for something that can't be filled here: tp.web.daily_quote()")
    );
}
