//! Looking inside, offline: a repository shaped like OpenUI (packages, a command-line tool, docs,
//! and a skill kept in another repository), and each check's refusal.

use super::*;

fn write(at: &Path, rel: &str, text: &str) {
    let p = at.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn look_at(files: &[(&str, &str)]) -> Look {
    let d = tempfile::tempdir().unwrap();
    let up = d.path().join("up");
    std::fs::create_dir_all(&up).unwrap();
    for (rel, text) in files {
        write(&up, rel, text);
    }
    let cx = Context::new(d.path().join("ws"), d.path().join("cache"));
    look(&up.to_string_lossy(), None, &cx).unwrap()
}

fn state(l: &Look, id: CheckId) -> State {
    l.checks.iter().find(|c| c.id == id).unwrap().state
}

const MIT: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy";
const SKILL: (&str, &str) = (
    "skills/a/SKILL.md",
    "---\nname: a\ndescription: Does a.\n---\nDo a.\n",
);

#[test]
fn a_monorepo_lists_its_tool_packages_and_docs() {
    let l = look_at(&[
        ("LICENSE", MIT),
        (
            "package.json",
            r#"{"name":"OpenThing","private":true,"description":"Builds things"}"#,
        ),
        (
            "packages/cli/package.json",
            r#"{"name":"@open/cli","version":"0.6.6","license":"MIT","bin":{"openthing":"x.js"}}"#,
        ),
        (
            "packages/core/package.json",
            r#"{"name":"@open/core","scripts":{"postinstall":"node p.cjs","prepare":"tsc"}}"#,
        ),
        (
            "packages/internal/package.json",
            r#"{"name":"internal","private":true}"#,
        ),
        (
            "packages/py/pyproject.toml",
            "[project]\nname = \"open-py\"\nversion = \"1.0\"\n",
        ),
        ("examples/one/package.json", r#"{"name":"example-one"}"#),
        ("docs/start.md", "Start here."),
        (
            "packages/cli/README.md",
            "Set DO_NOT_TRACK=1 to turn off telemetry.\n",
        ),
    ]);
    let got: Vec<_> = l.parts.iter().map(|p| (p.kind, p.name.as_str())).collect();
    assert_eq!(
        got,
        [
            (PartKind::Docs, "Docs"),
            (PartKind::Examples, "Examples"),
            (PartKind::Tool, "@open/cli"),
            (PartKind::Package, "@open/core"),
            (PartKind::Package, "open-py"),
        ]
    );
    assert_eq!(l.name, "OpenThing");
    assert_eq!(l.description.as_deref(), Some("Builds things"));
    assert_eq!(l.licence, "MIT");
    let cli = &l.parts[2];
    assert_eq!(cli.commands, ["openthing"]);
    assert_eq!(cli.published.as_deref(), Some("npm:@open/cli"));
    assert_eq!(cli.group, Group::Runs);
    let runs = l
        .checks
        .iter()
        .find(|c| c.id == CheckId::RunsByItself)
        .unwrap();
    // `prepare` runs for the maker, not for whoever installs it.
    assert_eq!(runs.seen, ["@open/core: postinstall runs node p.cjs"]);
    assert_eq!(state(&l, CheckId::Tracking), State::Warn);
    assert_eq!(state(&l, CheckId::WorksHere), State::Unknown);
    assert!(l.can_add);
}

#[test]
fn hidden_text_in_a_skill_stops_it_and_in_docs_only_warns() {
    let l = look_at(&[("skills/a/SKILL.md", "---\nname: a\n---\nDo\u{200b} this.\n")]);
    assert_eq!(state(&l, CheckId::Hidden), State::Stop);
    assert!(!l.can_add);
    let l = look_at(&[SKILL, ("docs/x.md", "A\u{200b}b\n")]);
    assert_eq!(state(&l, CheckId::Hidden), State::Warn);
    assert!(l.can_add);
}

#[test]
fn nothing_usable_stops_it() {
    let l = look_at(&[("README.md", "A list of links."), ("docs/a.md", "x")]);
    assert_eq!(state(&l, CheckId::Usable), State::Stop);
    assert!(!l.can_add);
}

#[test]
fn an_unlicensed_part_is_told_and_can_still_be_added() {
    let l = look_at(&[SKILL]);
    assert_eq!(l.parts[0].licence, "NONE");
    assert_eq!(state(&l, CheckId::Licence), State::Warn);
    assert!(l.can_add);
}

#[test]
fn an_mcp_server_is_a_connection_and_another_server_json_is_not() {
    let l = look_at(&[
        (
            "server.json",
            r#"{"$schema":"https://static.modelcontextprotocol.io/schemas/x/server.schema.json","name":"io.x/y","title":"Y"}"#,
        ),
        ("deploy/server.json", r#"{"name":"mine","port":1}"#),
        (
            "package.json",
            r#"{"name":"y-mcp","mcpName":"io.x/y","bin":"y.js"}"#,
        ),
    ]);
    let got: Vec<_> = l.parts.iter().map(|p| (p.kind, p.name.as_str())).collect();
    assert_eq!(
        got,
        [(PartKind::Connection, "Y"), (PartKind::Connection, "y-mcp")]
    );
    assert_eq!(l.parts[0].group, Group::Sends);
}

#[test]
fn a_companion_is_read_only_under_the_same_owner() {
    let readme = "```\nnpx skills add thesys/skills --skill openui\nnpx skills add -g other/pack\n```\nnpx skills add thesys/openui\n";
    assert_eq!(
        companions_in(readme, Some("thesys/openui")),
        ["thesys/skills", "other/pack"]
    );
    let d = tempfile::tempdir().unwrap();
    let cx = Context::new(d.path(), d.path().join("cache"));
    let c = companion(
        "other/pack".to_owned(),
        Some("thesys/openui"),
        &cx,
        &mut Found::default(),
    );
    assert!(!c.read);
    assert_eq!(c.why.as_deref(), Some("another owner"));
}

#[test]
fn a_package_that_names_another_home_is_told() {
    let f = Found {
        homes: vec![
            ("a".into(), "git+https://github.com/o/real.git".into()),
            ("b".into(), "github:o/copy".into()),
        ],
        ..Found::default()
    };
    let maker = |home| {
        checks(&f, home, "MIT")
            .into_iter()
            .find(|c| c.id == CheckId::Maker)
            .unwrap()
    };
    let c = maker(Some("o/copy"));
    assert_eq!(c.state, State::Warn);
    assert_eq!(c.seen.len(), 1);
    assert_eq!(maker(None).state, State::Unknown);
}

#[test]
fn repository_addresses_read_the_same() {
    for s in [
        "o/r",
        "https://github.com/o/r",
        "https://github.com/o/r.git",
        "git+https://github.com/o/r.git",
        "git@github.com:o/r.git",
        "https://github.com/o/r/tree/main/skills",
        "github:o/r",
    ] {
        assert_eq!(owner_repo(s).as_deref(), Some("o/r"), "{s}");
    }
    for s in ["o", "o/r/x", "https://gitlab.com/o/r", "./skills"] {
        assert_eq!(owner_repo(s), None, "{s}");
    }
}

#[test]
fn an_os_list_says_where_it_runs() {
    let l = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert!(runs_on(&l(&["darwin", "linux"]), "darwin"));
    assert!(!runs_on(&l(&["linux"]), "darwin"));
    assert!(!runs_on(&l(&["!win32"]), "win32"));
    assert!(runs_on(&l(&["!win32"]), "darwin"));
}
