use super::*;
use std::fs;
use std::time::Duration;

fn ws(files: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (p, t) in files {
        let f = d.path().join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, t).unwrap();
    }
    d
}

fn ready(root: &Path) -> Proposal {
    match look(root).unwrap() {
        State::Ready { proposal } => proposal,
        s => panic!("not ready: {s:?}"),
    }
}

fn apply(root: &Path, p: &Proposal) -> sy_write::Applied {
    sy_write::apply(root, p, Duration::ZERO).unwrap()
}

/// Every file and its bytes.
fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    files(root)
        .into_iter()
        .map(|p| (p.clone(), fs::read(root.join(p)).unwrap()))
        .collect()
}

fn clashes(files: &[(&str, &str)]) -> Vec<String> {
    match look(ws(files).path()).unwrap() {
        State::MayClash { said } => said
            .iter()
            .map(|s| format!("{}:{}", s.path, s.line))
            .collect(),
        s => panic!("no clash: {s:?}"),
    }
}

/// The installed record made to say an older version, with `file` holding older text.
fn age(root: &Path, file: &str) {
    let mut r = installed(root).unwrap().unwrap();
    r.version = "0.9.0".to_owned();
    fs::write(root.join(at(file)), "old\n").unwrap();
    r.files.insert(file.to_owned(), print("old\n"));
    fs::write(
        root.join(RECORD),
        serde_json::to_string_pretty(&r).unwrap() + "\n",
    )
    .unwrap();
}

const PLAIN: (&str, &str) = ("AGENTS.md", "# Kite\n\nWrite plainly.\n");

#[test]
fn installing_twice_changes_nothing_the_second_time() {
    let d = ws(&[PLAIN]);
    apply(d.path(), &ready(d.path()));
    let once = tree(d.path());
    assert!(matches!(look(d.path()).unwrap(), State::Current { version: v } if v == version()));
    assert_eq!(tree(d.path()), once);
    let agents = fs::read_to_string(d.path().join("AGENTS.md")).unwrap();
    assert!(agents.starts_with(PLAIN.1));
    assert_eq!(agents.matches(BEGIN).count(), 1);
    for (name, text) in FILES {
        assert_eq!(fs::read_to_string(d.path().join(at(name))).unwrap(), text);
    }
}

#[test]
fn undo_and_remove_each_put_every_byte_back() {
    for contract in [
        Some("# Kite\n\nWrite plainly.\n"),
        Some("# Kite\r\n\r\nPlain.\r\n"),
        None,
    ] {
        let mut start = vec![("notes/a.md", "a\n")];
        start.extend(contract.map(|c| ("AGENTS.md", c)));
        let d = ws(&start);
        let before = tree(d.path());
        let done = apply(d.path(), &ready(d.path()));
        sy_write::undo(d.path(), &done).unwrap();
        assert_eq!(tree(d.path()), before);

        apply(d.path(), &ready(d.path()));
        let (p, left) = remove(d.path()).unwrap().unwrap();
        apply(d.path(), &p);
        assert!(left.is_empty());
        assert_eq!(tree(d.path()), before);
    }
    assert!(remove(ws(&[PLAIN]).path()).unwrap().is_none());
}

#[test]
fn a_rule_already_there_means_nothing_is_added() {
    assert_eq!(
        clashes(&[(
            "AGENTS.md",
            "# Kite\n\nAgents must file every task in Trello, never in Linear.\n"
        )]),
        ["AGENTS.md:3"]
    );
    // In any file an agent app reads, wherever it is, and in a file one of those names.
    assert_eq!(
        clashes(&[PLAIN, (".cursor/rules/work.mdc", "Use Jira.\n")]),
        [".cursor/rules/work.mdc:1"]
    );
    assert_eq!(
        clashes(&[PLAIN, ("app/CLAUDE.md", "Save what you learn to memory.\n")]),
        ["app/CLAUDE.md:1"]
    );
    for named in [
        "[how](docs/how.md)",
        "`docs/how.md`",
        "@docs/how.md",
        "[[how]]",
    ] {
        assert_eq!(
            clashes(&[
                ("AGENTS.md", &format!("Read {named} first.\n")),
                ("docs/how.md", "Put bugs in the sheet.\n")
            ]),
            ["docs/how.md:1"],
            "{named}"
        );
    }
    // A note nothing points an agent to isn't a rule.
    let d = ws(&[PLAIN, ("notes/a.md", "The Trello board is old.\n")]);
    ready(d.path());
}

#[test]
fn a_workspace_that_keeps_the_rules_itself_gets_no_copy() {
    let d = ws(&[
        ("AGENTS.md", "File work by the filing rules.\n"),
        ("02-shared-references/filing-rules/filing-rules.json", RULES),
    ]);
    assert!(
        matches!(look(d.path()).unwrap(), State::Own { path } if path.starts_with("02-shared"))
    );
}

#[test]
fn an_update_replaces_only_untouched_files() {
    let d = ws(&[PLAIN]);
    apply(d.path(), &ready(d.path()));
    let new = tree(d.path());
    age(d.path(), "filing-rules.md");
    apply(d.path(), &ready(d.path()));
    assert_eq!(tree(d.path()), new);

    age(d.path(), "filing-rules.md");
    fs::write(d.path().join(at("filing-rules.md")), "mine\n").unwrap();
    assert!(
        matches!(look(d.path()).unwrap(), State::Edited { files, .. } if files == [at("filing-rules.md")])
    );
    let (p, left) = remove(d.path()).unwrap().unwrap();
    apply(d.path(), &p);
    assert_eq!(left, [at("filing-rules.md")]);
    assert_eq!(tree(d.path()).len(), 2);
}

#[test]
fn a_newer_version_and_windows_line_endings_are_left_alone() {
    let d = ws(&[PLAIN]);
    apply(d.path(), &ready(d.path()));
    let rules = fs::read_to_string(d.path().join(at("filing-rules.md"))).unwrap();
    age(d.path(), "filing-check.py");
    fs::write(
        d.path().join(at("filing-rules.md")),
        rules.replace('\n', "\r\n"),
    )
    .unwrap();
    ready(d.path());
    let r = fs::read_to_string(d.path().join(RECORD)).unwrap();
    fs::write(d.path().join(RECORD), r.replace("0.9.0", "99.0.0")).unwrap();
    assert!(matches!(look(d.path()).unwrap(), State::Newer { .. }));
}

#[test]
fn a_new_workspace_has_them_with_its_own_folders() {
    let specs = crate::create::specs(include_str!("../../../corpus/t2/profiles.json")).unwrap();
    let plan = crate::create::build(&specs[0], "2026-12-31").unwrap();
    let d = tempfile::tempdir().unwrap();
    for f in &plan.files {
        let Content::Text { text } = &f.content else {
            panic!("{} is a copy", f.path);
        };
        let p = d.path().join(&f.path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    assert!(matches!(look(d.path()).unwrap(), State::Current { .. }));
    let set: serde_json::Value =
        serde_json::from_slice(&fs::read(d.path().join(SETTINGS)).unwrap()).unwrap();
    for (kind, home) in set["homes"].as_object().unwrap() {
        if kind != "project_state" {
            let home = home.as_str().unwrap();
            assert!(d.path().join(home).exists(), "{kind}: {home}");
        }
    }
    // The settings follow an update, unless the person changed them.
    age(d.path(), "filing-check.py");
    let s = d.path().join(SETTINGS);
    let now = fs::read_to_string(&s).unwrap();
    let old = now.replace(&version(), "0.9.0");
    fs::write(&s, &old).unwrap();
    let mut r = installed(d.path()).unwrap().unwrap();
    r.settings = Some(print(&old));
    fs::write(d.path().join(RECORD), serde_json::to_string(&r).unwrap()).unwrap();
    apply(d.path(), &ready(d.path()));
    assert_eq!(fs::read_to_string(&s).unwrap(), now);
}

#[test]
fn a_copy_with_only_the_pointer_gets_the_rules_back_and_one_pointer() {
    let d = ws(&[PLAIN]);
    apply(d.path(), &ready(d.path()));
    let whole = tree(d.path());
    fs::remove_dir_all(d.path().join(".sy")).unwrap();
    apply(d.path(), &ready(d.path()));
    assert_eq!(tree(d.path()), whole);
}
