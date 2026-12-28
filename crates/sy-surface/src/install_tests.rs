use super::*;

fn env(home: &Path) -> Env {
    Env {
        home: home.to_path_buf(),
        var: Box::new(|_| None),
        path: Vec::new(),
        endpoints: false,
    }
}

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A path as text with forward slashes. On Windows a planned path joins the home folder and the
/// catalog's `~/…` path, so its separators are mixed; the checks compare what it names.
fn slash(p: impl AsRef<Path>) -> String {
    p.as_ref().display().to_string().replace('\\', "/")
}

fn slashed(paths: &[String]) -> Vec<String> {
    paths.iter().map(slash).collect()
}

fn skill(name: &str) -> SkillRef {
    SkillRef {
        name: name.to_owned(),
        description: format!("Does {name} \"well\".\n  Twice."),
        path: format!("03-skills/{name}/SKILL.md"),
        persona: None,
    }
}

const MINE: &str = "# My rules\n- be terse\n";

/// A home with your own Claude Code rules and one skill of yours, and a workspace.
fn setup() -> (tempfile::TempDir, tempfile::TempDir, tempfile::TempDir) {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    write(&home.path().join(".claude/CLAUDE.md"), MINE);
    write(
        &home.path().join(".claude/skills/mine/SKILL.md"),
        "---\nname: mine\ndescription: Mine.\n---\n",
    );
    write(&ws.path().join("AGENTS.md"), "# Contract\n");
    (home, ws, data)
}

#[test]
fn a_block_goes_after_your_lines_and_comes_out_cleanly() {
    let b = "<!-- sy:begin workspace (x) -->\nhi\n<!-- sy:end workspace -->\n";
    // The real markers, so the spans are found.
    let b = b.replace("<!-- sy:begin workspace (x) -->", BEGIN);
    for text in ["", "# Mine\n", "# Mine", "# Mine\n\n"] {
        let with = with_block(text, &b);
        assert!(with.starts_with(text) && with.ends_with(&b), "{with:?}");
        assert_eq!(
            without_block(&with),
            if text == "# Mine" {
                "# Mine\n".to_owned()
            } else {
                text.to_owned()
            },
            "{text:?}"
        );
        let again = with_block(&with, &b.replace("hi", "hello"));
        assert_eq!(again.matches(BEGIN).count(), 1, "replaced, not added twice");
    }
}

#[test]
fn install_then_uninstall_leaves_every_file_as_it_was() {
    let (home, ws, data) = setup();
    let cat = crate::catalog().unwrap();
    let e = env(home.path());
    let p = plan(
        &cat,
        "claude-code",
        &e,
        ws.path(),
        &[skill("mine"), skill("research")],
        &[],
    )
    .unwrap();
    let paths: Vec<String> = p.writes.iter().map(|w| slash(&w.path)).collect();
    let claude_md = home.path().join(".claude/CLAUDE.md");
    let research = home.path().join(".claude/skills/research/SKILL.md");
    assert_eq!(paths, [slash(&claude_md), slash(&research)], "{p:#?}");
    let why = |needle: &str| {
        p.skipped
            .iter()
            .any(|s| slash(&s.path).contains(needle) && !s.why.is_empty())
    };
    assert!(why("skills/mine"), "a skill of yours is never touched");
    assert!(p.skipped.iter().any(|s| s.why.contains("admin-managed")));
    assert!(
        p.skipped.iter().any(|s| s.why.contains("agent bridge")),
        "settings and MCP wait"
    );
    let agents_md = format!("{}/AGENTS.md", slash(ws.path()));
    assert!(slash(&p.writes[0].shown).contains(&agents_md));

    let records = apply(
        &p,
        &data.path().join("backups"),
        "2026-10-18T22:00:00-07:00",
    )
    .unwrap();
    assert_eq!(records.len(), 2);
    assert!(records[0].fingerprint.starts_with("sha256:") && records[0].backup.is_some());
    assert!(records[1].backup.is_none(), "nothing was there");
    let now = std::fs::read_to_string(&claude_md).unwrap();
    assert!(now.starts_with(MINE), "your lines first, unchanged");
    let generated = std::fs::read_to_string(&research).unwrap();
    assert!(
        generated.starts_with(
            "---\nname: research\ndescription: \"Does research \\\"well\\\". Twice.\"\n---\n"
        ),
        "{generated}"
    );
    assert!(reach(&records).iter().all(|(_, s)| *s == "in place"));
    // Planned again: nothing to do.
    let again = plan(
        &cat,
        "claude-code",
        &e,
        ws.path(),
        &[skill("research")],
        &records,
    )
    .unwrap();
    assert!(again.writes.is_empty(), "{:#?}", again.writes);

    let removed = uninstall(&records);
    assert_eq!(slashed(&removed.restored), [slash(&claude_md)]);
    assert_eq!(slashed(&removed.deleted), [slash(&research)]);
    assert_eq!(
        std::fs::read_to_string(&claude_md).unwrap(),
        MINE,
        "byte for byte"
    );
    assert!(
        !research.parent().unwrap().exists(),
        "the folder it made is gone"
    );
    assert!(home.path().join(".claude/skills/mine/SKILL.md").exists());
}

#[test]
fn your_later_edits_stay_and_a_changed_file_is_yours() {
    let (home, ws, data) = setup();
    let cat = crate::catalog().unwrap();
    let p = plan(
        &cat,
        "claude-code",
        &env(home.path()),
        ws.path(),
        &[skill("research")],
        &[],
    )
    .unwrap();
    let records = apply(&p, &data.path().join("backups"), "t").unwrap();
    let claude_md = home.path().join(".claude/CLAUDE.md");
    let research = home.path().join(".claude/skills/research/SKILL.md");
    // You add a line after the block, and edit the generated skill.
    let mut text = std::fs::read_to_string(&claude_md).unwrap();
    text.push_str("- and kind\n");
    std::fs::write(&claude_md, &text).unwrap();
    std::fs::write(&research, "my own now\n").unwrap();
    assert_eq!(reach(&records)[1].1, "changed");
    let removed = uninstall(&records);
    assert_eq!(slashed(&removed.unblocked), [slash(&claude_md)]);
    assert_eq!(
        std::fs::read_to_string(&claude_md).unwrap(),
        format!("{MINE}\n- and kind\n"),
        "only the block went"
    );
    assert_eq!(removed.kept.len(), 1);
    assert!(removed.kept[0].why.contains("yours now"));
    assert_eq!(std::fs::read_to_string(&research).unwrap(), "my own now\n");
}

#[test]
fn a_file_the_installer_made_goes_and_a_stale_review_is_refused() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".codex")).unwrap();
    let cat = crate::catalog().unwrap();
    let p = plan(&cat, "codex", &env(home.path()), ws.path(), &[], &[]).unwrap();
    let agents = home.path().join(".codex/AGENTS.md");
    assert!(
        p.writes.iter().any(|w| slash(&w.path) == slash(&agents)),
        "{p:#?}"
    );
    assert!(
        p.skipped
            .iter()
            .any(|s| s.path.contains("AGENTS.override.md")),
        "never touched"
    );
    // Something changes between the review and the write: refused, nothing written.
    write(&agents, "# Made meanwhile\n");
    assert!(
        apply(&p, data.path(), "t")
            .unwrap_err()
            .contains("changed since the review")
    );
    std::fs::remove_file(&agents).unwrap();
    let records = apply(&p, data.path(), "t").unwrap();
    assert!(agents.is_file());
    let removed = uninstall(&records);
    assert_eq!(slashed(&removed.deleted), [slash(&agents)]);
    assert!(!agents.exists());
    save_records(data.path(), "codex", &records).unwrap();
    assert_eq!(load_records(data.path(), "codex"), records);
    save_records(data.path(), "codex", &[]).unwrap();
    assert!(load_records(data.path(), "codex").is_empty());
}

#[test]
fn a_skill_an_external_provides_gets_no_pointer() {
    let (home, ws, _data) = setup();
    write(
        &ws.path().join("02-shared-references/externals.json"),
        r#"{"spec_version": "1.0", "externals": {"rea": {"kind": "npm", "skills": [{"name": "reverse-engineer-anything", "path": "skills/reverse-engineer-anything"}]}}, "removed": {}}"#,
    );
    let cat = crate::catalog().unwrap();
    let p = plan(
        &cat,
        "claude-code",
        &env(home.path()),
        ws.path(),
        &[skill("reverse-engineer-anything"), skill("research")],
        &[],
    )
    .unwrap();
    assert!(
        !p.writes
            .iter()
            .any(|w| w.path.contains("reverse-engineer-anything")),
        "{p:#?}"
    );
    assert!(
        p.skipped
            .iter()
            .any(|s| s.path.contains("reverse-engineer-anything")
                && s.why.contains("externals.json"))
    );
    assert!(
        p.writes
            .iter()
            .any(|w| slash(&w.path).contains("skills/research")),
        "others still go"
    );
}

#[test]
fn an_instance_gets_its_own_folder_its_persona_in_the_block_and_only_its_skills() {
    let (home, ws, data) = setup();
    let cat = crate::catalog().unwrap();
    let e = env(home.path());
    let work = crate::instances::parse(
        "[[instance]]\nid = \"claude-code@work\"\npersona = \"work\"\nclass = \"employer\"\nfolder = \"~/.claude-work\"\nreplaces = \"~/.claude\"\n",
        &cat,
        None,
    )
    .unwrap()
    .remove(0);
    let mut home_skill = skill("diary");
    home_skill.persona = Some("home".into());
    let mut work_skill = skill("tickets");
    work_skill.persona = Some("work".into());
    let p = plan_for(
        &cat,
        "claude-code",
        Some(&work),
        &e,
        ws.path(),
        &[home_skill, work_skill, skill("research")],
        &[],
    )
    .unwrap();
    assert_eq!(p.surface, "claude-code@work");
    let rules = home.path().join(".claude-work/CLAUDE.md");
    let w = p
        .writes
        .iter()
        .find(|w| slash(&w.path) == slash(&rules))
        .unwrap_or_else(|| panic!("{p:#?}"));
    assert!(
        w.shown.contains("for the work persona (employer)"),
        "{}",
        w.shown
    );
    let skills: Vec<String> = p
        .writes
        .iter()
        .filter(|w| w.mode == "generated-file")
        .map(|w| slash(&w.path))
        .collect();
    assert!(
        skills.iter().all(|s| s.contains(".claude-work/skills/")),
        "{skills:?}"
    );
    assert!(
        skills.iter().any(|s| s.contains("tickets"))
            && skills.iter().any(|s| s.contains("research"))
    );
    assert!(
        !skills.iter().any(|s| s.contains("diary")),
        "home's skill isn't work's"
    );
    assert!(
        p.skipped
            .iter()
            .any(|s| s.why.contains("belongs to the home persona"))
    );
    // The usual install's own files are untouched, and the records say whose the writes are.
    let made = apply(&p, &data.path().join("backups"), "2026-11-08T10:00:00Z").unwrap();
    assert!(
        made.iter()
            .all(|r| r.surface_instance == "claude-code@work"
                && r.persona.as_deref() == Some("work"))
    );
    assert_eq!(
        std::fs::read_to_string(home.path().join(".claude/CLAUDE.md")).unwrap(),
        MINE
    );
    let r = uninstall(&made);
    assert!(r.kept.is_empty(), "{r:?}");
    assert!(!rules.exists());
}

#[test]
fn a_pointer_names_the_persons_note_on_the_skill_when_there_is_one() {
    let (home, ws, _data) = setup();
    let text = || {
        let cat = crate::catalog().unwrap();
        let p = plan(
            &cat,
            "claude-code",
            &env(home.path()),
            ws.path(),
            &[skill("research")],
            &[],
        )
        .unwrap();
        let w = p.writes.iter().find(|w| w.mode == "generated-file");
        w.unwrap().shown.clone()
    };
    assert!(!text().contains("04-preferences"));
    write(
        &ws.path().join("04-preferences/skills/research.md"),
        "# How I use research\n",
    );
    assert!(text().contains("04-preferences/skills/research.md`: where the two differ"));
}
