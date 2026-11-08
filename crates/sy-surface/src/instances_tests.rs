//! Item 14's instances (D203): two installs of one app, each tied to a persona, each read from
//! its own folder.
use super::instances::*;
use super::*;

fn catalog() -> Catalog {
    serde_json::from_str(
        r#"{"surfaces": [{"id": "claude-desktop", "label": "Claude",
          "detect": [{"os": "any", "path": "~/Claude"}],
          "reads": [{"level": "user", "os": "any", "path": "~/Claude/claude_desktop_config.json", "accepts": ["mcp"], "format": "json", "writable": "merge", "key": "mcpServers"},
                    {"level": "user", "os": "any", "path": "~/.shared/CLAUDE.md", "accepts": ["rules"], "format": "markdown", "writable": "file"}]},
          {"id": "cursor", "detect": [{"os": "any", "path": "~/.nope"}]}]}"#,
    )
    .unwrap()
}

fn env(home: &Path) -> Env {
    Env {
        home: home.to_path_buf(),
        var: Box::new(|_| None),
        path: vec![],
        endpoints: false,
    }
}

const TWO: &str = r#"
[[instance]]
id = "claude-desktop@home"
persona = "home"
class = "personal"

[[instance]]
id = "claude-desktop@work"
persona = "work"
folder = "~/Claude-Work"
replaces = "~/Claude"
"#;

#[test]
fn two_installs_each_read_their_own_folder_with_their_persona() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    std::fs::create_dir_all(h.join("Claude")).unwrap();
    let ws = h.join("ws");
    std::fs::create_dir_all(ws.join("personas")).unwrap();
    std::fs::write(
        ws.join("personas/work.md"),
        "---\ntype: persona\nid: work\nclass: employer   # walled\n---\n# Work\n",
    )
    .unwrap();
    let list = parse(TWO, &catalog(), Some(&ws)).unwrap();
    assert_eq!(list[1].class(), Some("employer"), "from the persona file");
    let e = env(h);
    let configs = instance_mcp_configs(&catalog(), &e, &list);
    let got: Vec<(PathBuf, Option<String>)> = configs
        .iter()
        .map(|(c, i)| (c.path.clone(), i.as_ref().map(|i| i.id.clone())))
        .collect();
    assert_eq!(
        got,
        [
            (
                h.join("Claude/claude_desktop_config.json"),
                Some("claude-desktop@home".into())
            ),
            (
                h.join("Claude-Work/claude_desktop_config.json"),
                Some("claude-desktop@work".into())
            ),
        ],
        "the usual install is home's alone"
    );
    // A place outside the folder it replaces is shared with the usual install: not this one's.
    assert_eq!(list[1].place(&e, &h.join(".shared/CLAUDE.md")), None);
    assert_eq!(
        list[0].place(&e, &h.join(".shared/CLAUDE.md")),
        Some(h.join(".shared/CLAUDE.md"))
    );
}

#[test]
fn without_a_usual_instance_the_usual_install_stays_every_personas() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join("Claude")).unwrap();
    let only_work = TWO.split("\n\n").nth(1).unwrap().replace(
        "persona = \"work\"",
        "persona = \"work\"\nclass = \"employer\"",
    );
    let list = parse(&only_work, &catalog(), None).unwrap();
    let configs = instance_mcp_configs(&catalog(), &env(home.path()), &list);
    assert_eq!(configs.len(), 2);
    assert!(configs[0].1.is_none());
    assert_eq!(configs[1].1.as_ref().unwrap().id, "claude-desktop@work");
}

#[test]
fn instances_that_cant_be_told_apart_or_placed_are_refused() {
    let c = catalog();
    let bad = |t: &str| parse(t, &c, None).unwrap_err();
    assert!(
        bad("[[instance]]\nid = \"claude-desktop\"\npersona = \"a\"\nclass = \"personal\"\n")
            .contains("<app>@<name>")
    );
    assert!(
        bad("[[instance]]\nid = \"zed@a\"\npersona = \"a\"\nclass = \"personal\"\n")
            .contains("no app zed")
    );
    assert!(
        bad("[[instance]]\nid = \"claude-desktop@a\"\npersona = \"a\"\n")
            .contains("class isn't known")
    );
    assert!(bad("[[instance]]\nid = \"claude-desktop@a\"\npersona = \"a\"\nclass = \"personal\"\nfolder = \"~/x\"\n").contains("both"));
    let twins = "[[instance]]\nid = \"claude-desktop@a\"\npersona = \"a\"\nclass = \"personal\"\n\n[[instance]]\nid = \"claude-desktop@b\"\npersona = \"b\"\nclass = \"employer\"\n";
    assert!(bad(twins).contains("can't be told apart"));
    assert!(bad("[[instance]]\nid = \"claude-desktop@a\"\npersona = \"a\"\nclass = \"personal\"\nwho = 1\n").contains("doesn't read"));
}

#[test]
fn an_app_sharing_an_instances_file_shares_its_persona() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".cur")).unwrap();
    let cat: Catalog = serde_json::from_str(
        r#"{"surfaces": [
          {"id": "cursor", "detect": [{"os": "any", "path": "~/.cur"}],
           "reads": [{"level": "user", "os": "any", "path": "~/.cur/mcp.json", "accepts": ["mcp"], "format": "json", "writable": "merge", "key": "mcpServers"}]},
          {"id": "cursor-cli", "detect": [{"os": "any", "path": "~/.cur"}],
           "reads": [{"level": "user", "os": "any", "path": "~/.cur/mcp.json", "accepts": ["mcp"], "format": "json", "writable": "merge", "key": "mcpServers"}]}]}"#,
    )
    .unwrap();
    let list = parse(
        "[[instance]]\nid = \"cursor@home\"\npersona = \"home\"\nclass = \"personal\"\n",
        &cat,
        None,
    )
    .unwrap();
    let configs = instance_mcp_configs(&cat, &env(home.path()), &list);
    assert_eq!(configs.len(), 2);
    assert!(
        configs
            .iter()
            .all(|(_, i)| i.as_ref().map(|i| i.id.as_str()) == Some("cursor@home")),
        "{configs:?}"
    );
}

#[test]
fn the_documented_example_reads() {
    let cat = crate::catalog().unwrap();
    let list = parse(
        include_str!("../../../docs/stage-4/instances.example.toml"),
        &cat,
        None,
    )
    .unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].class(), Some("employer"));
}
