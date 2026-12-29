//! Looking inside, offline: a repository shaped like OpenUI (packages, a command-line tool, docs,
//! and a skill kept in another repository), and each check's refusal.

use super::*;

/// Answers from a list of addresses, and nothing else.
#[derive(Default)]
struct Net(Vec<(&'static str, &'static str)>);

impl crate::Http for Net {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        let hit = self.0.iter().find(|(u, _)| *u == url);
        hit.map(|(_, b)| b.as_bytes().to_vec())
            .ok_or_else(|| format!("{url} answered 404"))
    }

    fn post_json(&self, url: &str, _: &Value) -> Result<Vec<u8>, String> {
        self.get(url)
    }
}

fn cx(d: &Path) -> Context {
    Context::new(d.join("ws"), d.join("cache")).with_http(std::sync::Arc::new(Net::default()))
}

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
    look(&up.to_string_lossy(), None, &cx(d.path())).unwrap()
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
fn hidden_text_leaves_out_its_part_and_stops_only_when_nothing_else_is_left() {
    let odd = ("skills/b/SKILL.md", "---\nname: b\n---\nDo\u{200b} this.\n");
    let trap = ("skills/c/SKILL.md", "---\nname: c\n---\nDo\u{E0041} it.\n");
    let flags = |l: &Look| {
        let of = |p: &Part| p.flag.as_ref().map(|f| (f.why, f.can));
        l.parts
            .iter()
            .map(|p| (p.name.clone(), of(p)))
            .collect::<Vec<_>>()
    };
    let l = look_at(&[SKILL, odd, trap]);
    assert_eq!(
        flags(&l),
        [
            ("a".into(), None),
            ("b".into(), Some((Why::Hidden, true))),
            ("c".into(), Some((Why::Hidden, false))),
        ]
    );
    assert!(l.can_add);
    // One the person may add anyway doesn't stop the repository; one nobody may add does.
    assert!(look_at(&[odd]).can_add);
    let l = look_at(&[trap]);
    assert_eq!(state(&l, CheckId::Hidden), State::Stop);
    assert!(!l.can_add);
    // A script beside the skill is read too, as the gate would.
    let l = look_at(&[SKILL, ("skills/a/run.py", "x = '\u{202E}'\n")]);
    assert!(l.parts[0].never());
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
fn a_hosted_connection_keeps_its_address() {
    let manifest = |url: &str, kind: &str| {
        format!(
            r#"{{"$schema":"https://static.modelcontextprotocol.io/schemas/x/server.schema.json","name":"io.x/y","remotes":[{{"type":"{kind}","url":"{url}"}}]}}"#
        )
    };
    let url = |text: &str, file: &str| look_at(&[(file, text)]).parts[0].url.clone();
    let good = "https://mcp.example.com/mcp";
    assert_eq!(
        url(&manifest(good, "streamable-http"), "server.json").as_deref(),
        Some(good)
    );
    for bad in [
        "http://mcp.example.com/mcp",
        "https://{tenant}.example.com/mcp",
        "https://a:b@mcp.example.com/mcp",
        "https://localhost/mcp",
    ] {
        assert_eq!(url(&manifest(bad, "streamable-http"), "server.json"), None);
    }
    assert_eq!(url(&manifest(good, "sse"), "server.json"), None);
    let config = format!(r#"{{"mcpServers":{{"y":{{"type":"http","url":"{good}"}}}}}}"#);
    assert_eq!(url(&config, ".mcp.json").as_deref(), Some(good));
}

#[test]
fn a_companion_is_read_only_under_the_same_owner() {
    let readme = "```\nnpx skills add thesys/skills --skill openui\nnpx skills add -g other/pack\n```\nnpx skills add thesys/openui\n";
    assert_eq!(
        companions_in(readme, Some("thesys/openui")),
        ["thesys/skills", "other/pack"]
    );
    let d = tempfile::tempdir().unwrap();
    let c = companion(
        "other/pack".to_owned(),
        Some("thesys/openui"),
        &cx(d.path()),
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
        checks(&f, home, "MIT", &online::ask(&[], None, &Net::default()))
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

const CLI: &str = "https://registry.npmjs.org/@o%2fcli/latest";
const OSV: &str = "https://api.osv.dev/v1/querybatch";
const HUB: &str = "https://api.github.com/repos/o/r";
const PUBLISHED: &str =
    r#"{"version":"1.2.0","repository":{"url":"git+https://github.com/o/r.git"}}"#;
const LIVE: &str = r#"{"archived":false,"pushed_at":"2999-01-01T00:00:00Z"}"#;
const CLEAN: &str = r#"{"results":[{}]}"#;

fn cli() -> Part {
    Part {
        id: String::new(),
        kind: PartKind::Tool,
        group: Group::Runs,
        name: "@o/cli".into(),
        description: None,
        version: Some("1.0.0".into()),
        path: ".".into(),
        from: None,
        published: Some("npm:@o/cli".into()),
        url: None,
        commands: vec!["o".into()],
        rating: Rating::NoConcern,
        reasons: Vec::new(),
        flag: None,
        licence: "MIT".into(),
    }
}

/// The states of the maker, security and alive checks, with these answers from the network.
fn asked(net: Vec<(&'static str, &'static str)>) -> [State; 3] {
    let mut f = Found {
        parts: vec![cli()],
        ..Found::default()
    };
    let a = online::ask(&f.parts, Some("o/r"), &Net(net));
    flag_packages(&mut f.parts, &a);
    let all = checks(&f, Some("o/r"), "MIT", &a);
    [CheckId::Maker, CheckId::Security, CheckId::Alive]
        .map(|id| all.iter().find(|c| c.id == id).unwrap().state)
}

#[test]
fn the_registry_confirms_the_maker_and_osv_the_version() {
    let ok = asked(vec![(CLI, PUBLISHED), (OSV, CLEAN), (HUB, LIVE)]);
    assert_eq!(ok, [State::Ok; 3]);
}

#[test]
fn known_malware_stops_a_weakness_warns_and_a_silent_service_never_passes() {
    let weak = r#"{"results":[{"vulns":[{"id":"GHSA-x"}]}]}"#;
    assert_eq!(
        asked(vec![(CLI, PUBLISHED), (OSV, weak), (HUB, LIVE)])[1],
        State::Warn
    );
    let bad = r#"{"results":[{"vulns":[{"id":"MAL-2026-1"}]}]}"#;
    assert_eq!(
        asked(vec![(CLI, PUBLISHED), (OSV, bad), (HUB, LIVE)])[1],
        State::Stop
    );
    // It stops the whole repository, whatever else is in it.
    let mut f = Found {
        parts: vec![cli(), cli()],
        ..Found::default()
    };
    f.parts[1].published = None;
    let net = Net(vec![(CLI, PUBLISHED), (OSV, bad), (HUB, LIVE)]);
    let a = online::ask(&f.parts, Some("o/r"), &net);
    flag_packages(&mut f.parts, &a);
    assert!(f.parts[0].never() && f.parts[1].flag.is_none());
    let report = f.parts[0].reasons[0].report.as_deref();
    assert_eq!(report, Some("https://osv.dev/vulnerability/MAL-2026-1"));
    assert!(
        checks(&f, Some("o/r"), "MIT", &a)
            .iter()
            .any(|c| c.state == State::Stop)
    );
    assert_eq!(asked(vec![]), [State::Unknown; 3]);
    // An answer for a different number of packages can't be matched to them.
    let short = r#"{"results":[]}"#;
    assert_eq!(
        asked(vec![(CLI, PUBLISHED), (OSV, short)])[1],
        State::Unknown
    );
}

#[test]
fn a_package_published_from_elsewhere_is_told() {
    let other = r#"{"version":"1.2.0","repository":"github:real/one"}"#;
    assert_eq!(asked(vec![(CLI, other), (OSV, CLEAN)])[0], State::Warn);
}

#[test]
fn an_archived_quiet_or_retired_project_is_told() {
    for hub in [
        r#"{"archived":true,"pushed_at":"2999-01-01T00:00:00Z"}"#,
        r#"{"archived":false,"pushed_at":"2001-01-01T00:00:00Z"}"#,
    ] {
        assert_eq!(asked(vec![(HUB, hub)])[2], State::Warn);
    }
    let retired = r#"{"version":"1.2.0","deprecated":"Use @o/new"}"#;
    assert_eq!(asked(vec![(CLI, retired), (HUB, LIVE)])[2], State::Warn);
}

#[test]
fn a_repository_called_only_skills_takes_its_makers_name() {
    assert_eq!(super::titled("anthropics", "skills"), "Anthropics skills");
    assert_eq!(super::titled("thesysdev", "openui"), "openui");
}
