use super::*;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A flat wsx workspace to bring in.
fn source() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(r, "README.md", "# Their workspace\n");
    write(
        r,
        "skills/research/SKILL.md",
        "---\nname: research\ndescription: Plans studies.\ntriggers: [study plan, research plan]\n---\n# Research\n",
    );
    write(r, "skills/research/template.md", "# Template\n");
    write(
        r,
        "skills/notes-twin/SKILL.md",
        "---\nname: notes-twin\ndescription: Takes meeting notes with owners.\ntriggers: [minutes]\n---\n# Twin\n",
    );
    write(
        r,
        "skills/shared/SKILL.md",
        "---\nname: shared\ndescription: The same everywhere.\n---\n# Shared\n",
    );
    write(
        r,
        "knowledge/ux/bias.md",
        "# Recruiting bias\n\nSee [the other](./sample-size.md#why) and [the template](../../skills/research/template.md), [[wiki-name]], [site](https://example.com).\n\n```\n[not a link](./sample-size.md)\n```\n",
    );
    write(r, "knowledge/ux/sample-size.md", "# Sample size\n");
    write(r, "knowledge/_INDEX.md", "# Index\n");
    write(r, "projects/launch/README.md", "# Launch\n");
    write(r, "projects/launch/notes/plan.md", "# Plan\n");
    write(
        r,
        "context/memory/fact.md",
        "---\ntype: memory\n---\nA fact.\n",
    );
    write(r, "context/memory/MEMORY.md", "# Memory index\n");
    write(r, "context/profile.md", "# Who they are\n");
    write(r, "frameworks/review.md", "# Review framework\n");
    write(r, "ideas/someday.md", "# Someday\n\nAcme Corp plans.\n");
    write(r, "ideas/meeting.md", "# Weekly sync\n");
    d
}

/// The workspace you have, numbered.
fn target() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(r, "AGENTS.md", "# Contract\n");
    write(r, "06-context/CRITICAL_FACTS.md", "# Facts\n");
    // A clash whose lists union.
    write(
        r,
        "03-skills/research/SKILL.md",
        "---\nname: research\ndescription: My research skill.\ntriggers:\n  - user research\n  - study plan\n---\n# Mine\n",
    );
    // The same bytes.
    write(
        r,
        "03-skills/shared/SKILL.md",
        "---\nname: shared\ndescription: The same everywhere.\n---\n# Shared\n",
    );
    // A near-duplicate of their notes-twin.
    write(
        r,
        "03-skills/meeting-notes/SKILL.md",
        "---\nname: meeting-notes\ndescription: Takes meeting notes   with owners.\ntriggers: [meeting notes]\n---\n# Notes\n",
    );
    // A clash with nothing to union.
    write(r, "01-frameworks/review.md", "# My review framework\n");
    // A near-duplicate by title, elsewhere.
    write(r, "08-knowledge/meetings/sync.md", "# Weekly sync\n");
    d
}

fn item<'a>(p: &'a MergePlan, from: &str) -> &'a Item {
    p.items
        .iter()
        .find(|i| i.from == from)
        .unwrap_or_else(|| panic!("no item for {from}: {:#?}", p.items))
}

#[test]
fn each_file_is_placed_by_its_type_and_clashes_keep_yours() {
    let (s, t) = (source(), target());
    let deny = Deny::parse("acme corp");
    let p = plan(
        s.path(),
        "wsx-flat",
        t.path(),
        "snds-workspace",
        "Their Workspace!",
        Some(&deny),
    )
    .unwrap();
    assert_eq!(p.slug, "their-workspace");
    let to = |from: &str| item(&p, from).to.clone();
    assert_eq!(
        to("skills/research/template.md").as_deref(),
        Some("03-skills/research/template.md")
    );
    assert_eq!(
        to("knowledge/ux/bias.md").as_deref(),
        Some("08-knowledge/ux/bias.md")
    );
    assert_eq!(
        to("projects/launch/notes/plan.md").as_deref(),
        Some("07-projects/launch/notes/plan.md")
    );
    assert_eq!(
        to("context/memory/fact.md").as_deref(),
        Some("06-context/memory/fact.md")
    );
    assert_eq!(
        to("ideas/meeting.md").as_deref(),
        Some("07-projects/their-workspace/notes/ideas/meeting.md")
    );

    for (from, why) in [
        ("README.md", "describe it"),
        ("knowledge/_INDEX.md", "knowledge index"),
        ("context/memory/MEMORY.md", "memory index"),
        ("context/profile.md", "context stays"),
    ] {
        let i = item(&p, from);
        assert_eq!(i.action, Action::Leave, "{from}");
        assert!(i.reason.contains(why), "{from}: {}", i.reason);
    }
    assert_eq!(
        item(&p, "skills/shared/SKILL.md").action,
        Action::SkipIdentical
    );
    let research = item(&p, "skills/research/SKILL.md");
    assert_eq!(research.action, Action::Union);
    assert_eq!(
        research.choices,
        [Action::Union, Action::KeepYours, Action::Replace],
        "a skill can't be kept beside itself"
    );
    let review = item(&p, "frameworks/review.md");
    assert_eq!(review.action, Action::KeepYours);
    assert_eq!(
        review.beside.as_deref(),
        Some("01-frameworks/review.from-their-workspace.md")
    );
    assert!(
        item(&p, "skills/notes-twin/SKILL.md").inbox,
        "the same description under another name"
    );
    assert!(
        item(&p, "ideas/meeting.md").inbox,
        "the same title elsewhere"
    );
    let held = item(&p, "ideas/someday.md");
    assert_eq!(held.action, Action::Held);
    assert!(held.reason.contains("acme corp"));
    assert_eq!(p.counts["inbox"], 2);
}

#[test]
fn the_writes_follow_your_choices_and_rewrite_links() {
    let (s, t) = (source(), target());
    let p = plan(
        s.path(),
        "wsx-flat",
        t.path(),
        "snds-workspace",
        "theirs",
        None,
    )
    .unwrap();
    let w = writes(&p, &BTreeMap::new()).unwrap();
    let by: BTreeMap<&str, &Write> = w.iter().map(|x| (x.path.as_str(), x)).collect();
    // Union: yours, with their new trigger, and nothing else of theirs.
    let research = String::from_utf8(by["03-skills/research/SKILL.md"].after.clone()).unwrap();
    assert!(
        research.contains("- user research")
            && research.contains("- research plan")
            && research.contains("# Mine"),
        "{research}"
    );
    assert_eq!(research.matches("study plan").count(), 1);
    // Kept yours: not written. Identical: not written.
    assert!(
        !by.contains_key("01-frameworks/review.md")
            && !by.contains_key("03-skills/shared/SKILL.md")
    );
    // Links: the knowledge note moved with its neighbour and the skill's template.
    let bias = String::from_utf8(by["08-knowledge/ux/bias.md"].after.clone()).unwrap();
    assert!(bias.contains("[the other](sample-size.md#why)"), "{bias}");
    assert!(
        bias.contains("[the template](../../03-skills/research/template.md)"),
        "{bias}"
    );
    assert!(bias.contains("[[wiki-name]]") && bias.contains("(https://example.com)"));
    assert!(
        bias.contains("```\n[not a link](./sample-size.md)\n```"),
        "code is left alone"
    );
    assert!(
        by["08-knowledge/ux/bias.md"].before.is_empty(),
        "a new file"
    );

    // Your choices: keep both for the framework, replace for the skill, leave a note.
    let mut c = BTreeMap::new();
    c.insert("frameworks/review.md".to_owned(), Action::KeepBoth);
    c.insert("skills/research/SKILL.md".to_owned(), Action::Replace);
    c.insert("ideas/meeting.md".to_owned(), Action::Leave);
    let w = writes(&p, &c).unwrap();
    let by: BTreeMap<&str, &Write> = w.iter().map(|x| (x.path.as_str(), x)).collect();
    assert_eq!(
        by["01-frameworks/review.from-theirs.md"].after,
        b"# Review framework\n"
    );
    assert!(
        String::from_utf8_lossy(&by["03-skills/research/SKILL.md"].after).contains("# Research")
    );
    assert!(!by.keys().any(|k| k.contains("meeting")));
    c.insert("skills/research/SKILL.md".to_owned(), Action::KeepBoth);
    assert!(
        writes(&p, &c)
            .unwrap_err()
            .contains("isn't one of its choices")
    );
}

#[test]
fn links_and_paths_resolve_as_files_do() {
    assert_eq!(normalize("a/b/../c/./d.md").as_deref(), Some("a/c/d.md"));
    assert_eq!(normalize("../x"), None);
    assert_eq!(
        relative("08-knowledge/ux", "03-skills/a/b.md"),
        "../../03-skills/a/b.md"
    );
    assert_eq!(relative("", "a.md"), "a.md");
    assert_eq!(
        beside("07-projects/x/notes", "s"),
        "07-projects/x/notes.from-s"
    );
    assert_eq!(slug("  Research Vault (2024) "), "research-vault-2024");
    assert_eq!(
        under("a/08-knowledge/x/y.md", &["08-knowledge"]),
        Some("x/y.md")
    );
    assert_eq!(under("knowledge", &["knowledge"]), None);
}

#[test]
fn a_file_with_a_secret_is_held_back_and_cannot_be_chosen() {
    let (s, t) = (source(), target());
    let key = "a1B2".repeat(10);
    write(
        s.path(),
        "ideas/setup.md",
        &format!("# Setup\n\napi_key: {key}\n"),
    );
    let p = plan(
        s.path(),
        "wsx-flat",
        t.path(),
        "snds-workspace",
        "theirs",
        None,
    )
    .unwrap();
    let held = item(&p, "ideas/setup.md");
    assert_eq!(held.action, Action::Held);
    assert!(held.reason.starts_with("line 3 looks like an API key"));
    assert!(!held.reason.contains(&key), "the secret isn't repeated");
    // Asking for it anyway doesn't bring it in.
    let ask = BTreeMap::from([("ideas/setup.md".to_owned(), Action::Add)]);
    let brought = writes(&p, &ask).unwrap_or_default();
    assert!(brought.iter().all(|w| !w.path.ends_with("setup.md")));
}

/// What `wsx bridge extract` was for: another AI tool's saved memory is a plain folder of notes,
/// and comes in like any other.
#[test]
fn another_tools_memory_folder_comes_in_as_notes() {
    let (s, t) = (tempfile::tempdir().unwrap(), target());
    write(s.path(), "MEMORY.md", "# Index\n");
    write(
        s.path(),
        "feedback_tone.md",
        "---\nname: tone\ntype: feedback\n---\nPlain words.\n",
    );
    let dialect = crate::dialect::detect(s.path()).dialect;
    let p = plan(
        s.path(),
        &dialect,
        t.path(),
        "snds-workspace",
        "memory",
        None,
    )
    .unwrap();
    let i = item(&p, "feedback_tone.md");
    assert_eq!(i.action, Action::Add);
    assert_eq!(
        i.to.as_deref(),
        Some("07-projects/memory/notes/feedback_tone.md")
    );
}
