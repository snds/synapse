use super::*;
use crate::install::{apply, uninstall};
use std::path::PathBuf;

fn env(home: &Path) -> Env {
    Env {
        home: home.to_path_buf(),
        var: Box::new(|_| None),
        path: vec![],
        endpoints: false,
    }
}

const SY: &str = "/opt/sy/bin/sy";
const WS: &str = "/work/my workspace";

fn claude() -> &'static Dialect {
    dialect("claude-code").unwrap()
}

#[test]
fn knows_its_own_commands_and_nobody_elses() {
    assert!(is_ours("/opt/sy/bin/sy prime claude-code /w --hook"));
    assert!(is_ours(
        "'/Applications/My Apps/sy' sessions hook stop --surface codex"
    ));
    assert!(is_ours("sy.exe sessions hook prompt"));
    assert!(!is_ours("/usr/bin/say prime x"));
    assert!(
        !is_ours("sy harness hook stop /w"),
        "the harness gate's hook is its own"
    );
    assert!(!is_ours("npx something sy prime"));
    let d = claude();
    let c = d.command(Event::Start, Path::new(SY), Path::new(WS));
    assert_eq!(
        c,
        if cfg!(windows) {
            r#"/opt/sy/bin/sy prime claude-code "/work/my workspace" --hook"#
        } else {
            "/opt/sy/bin/sy prime claude-code '/work/my workspace' --hook"
        }
    );
    assert!(is_ours(&c));
    assert!(is_ours(&d.command(
        Event::PreTool,
        Path::new("/a b/sy"),
        Path::new(WS)
    )));
}

#[test]
fn hooks_merge_in_and_come_out_byte_for_byte() {
    let theirs = "{\n  \"model\": \"opus\",\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"say done\"\n          }\n        ]\n      }\n    ]\n  },\n  \"theme\": \"dark\"\n}\n";
    let with = with_hooks(theirs, claude(), Path::new(SY), Path::new(WS)).unwrap();
    assert!(has_hooks(&with, Some(claude())));
    assert!(!has_hooks(theirs, Some(claude())));
    let v: Value = serde_json::from_str(&with).unwrap();
    assert_eq!(v["model"], "opus");
    assert_eq!(v["theme"], "dark");
    assert_eq!(
        v["hooks"]["Stop"].as_array().unwrap().len(),
        2,
        "theirs kept"
    );
    assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
    assert_eq!(v["hooks"]["PreToolUse"][0]["matcher"], EDITS);
    assert!(
        with.starts_with("{\n  \"model\": \"opus\",\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"hooks\": ["),
        "the bytes before the change stay: {with}"
    );
    // Again changes nothing.
    assert_eq!(
        with_hooks(&with, claude(), Path::new(SY), Path::new(WS)).unwrap(),
        with
    );
    assert_eq!(without_hooks(&with).unwrap(), theirs);
}

#[test]
fn a_file_with_no_hooks_or_no_file_gets_only_ours() {
    let empty = with_hooks("", claude(), Path::new(SY), Path::new(WS)).unwrap();
    let v: Value = serde_json::from_str(&empty).unwrap();
    assert_eq!(v["hooks"].as_object().unwrap().len(), 5);
    let out = without_hooks(&empty).unwrap();
    assert!(nothing_else(&out), "{out}");
    let plain = "{\"a\": 1}";
    let w = with_hooks(plain, claude(), Path::new(SY), Path::new(WS)).unwrap();
    assert_eq!(without_hooks(&w).unwrap(), plain);
}

#[test]
fn an_older_entry_of_ours_gives_way() {
    let old = with_hooks("", claude(), Path::new("/old/sy"), Path::new(WS)).unwrap();
    let new = with_hooks(&old, claude(), Path::new(SY), Path::new(WS)).unwrap();
    assert!(!new.contains("/old/sy"), "{new}");
    let v: Value = serde_json::from_str(&new).unwrap();
    for (e, _, _) in claude().events {
        assert_eq!(v["hooks"][*e].as_array().unwrap().len(), 1, "{e}");
    }
}

#[test]
fn cursor_gets_its_flat_file_with_a_version() {
    let d = dialect("cursor").unwrap();
    let made = with_hooks("", d, Path::new(SY), Path::new(WS)).unwrap();
    let v: Value = serde_json::from_str(&made).unwrap();
    assert_eq!(v["version"], 1);
    assert!(
        v["hooks"]["sessionStart"][0]["command"]
            .as_str()
            .unwrap()
            .contains(" prime cursor ")
    );
    assert!(has_hooks(&made, Some(d)));
    assert!(nothing_else(&without_hooks(&made).unwrap()));
    assert!(!d.enforced, "Cursor joins as advised (D266)");
    assert!(claude().enforced);
}

#[test]
fn a_file_that_isnt_plain_json_is_left_alone() {
    let e = with_hooks("{ // mine\n}", claude(), Path::new(SY), Path::new(WS)).unwrap_err();
    assert!(e.contains("isn't plain JSON"), "{e}");
    let e = with_hooks("{\"hooks\": []}", claude(), Path::new(SY), Path::new(WS)).unwrap_err();
    assert!(e.contains("isn't an object"), "{e}");
}

#[test]
fn each_app_names_its_session_and_answers_in_its_own_terms() {
    let d = claude();
    assert_eq!(
        d.session_id(&json!({"session_id": "abc"})).as_deref(),
        Some("cc-abc")
    );
    assert_eq!(d.session_id(&json!({})), None);
    let c = dialect("cursor").unwrap();
    assert_eq!(
        c.session_id(&json!({"conversation_id": "x1"})).as_deref(),
        Some("cu-x1")
    );
    assert_eq!(d.output(Event::Start, "hi"), "hi");
    assert_eq!(
        c.output(Event::Start, "hi"),
        json!({"additional_context": "hi"}).to_string()
    );
    assert_eq!(c.output(Event::Prompt, ""), "{\"continue\":true}");
    assert_eq!(
        dialect("codex")
            .unwrap()
            .session_id(&json!({"session_id": "t"}))
            .as_deref(),
        Some("cx-t")
    );
}

fn home_with(settings: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".claude")).unwrap();
    let p = home.path().join(".claude/settings.json");
    if let Some(s) = settings {
        std::fs::write(&p, s).unwrap();
    }
    (home, p)
}

#[test]
fn setup_plans_hooks_and_the_rules_block_and_uninstall_restores_the_file() {
    let cat = crate::catalog().unwrap();
    let mine = "{\n  \"model\": \"opus\"\n}\n";
    let (home, settings) = home_with(Some(mine));
    let ws = tempfile::tempdir().unwrap();
    std::fs::write(ws.path().join("AGENTS.md"), "# rules\n").unwrap();
    let s = plan(
        &cat,
        "claude-code",
        &env(home.path()),
        ws.path(),
        Path::new(SY),
        &[],
    )
    .unwrap();
    assert!(s.connector && s.enforced);
    assert_eq!(s.events.len(), 5);
    let modes: Vec<&str> = s.plan.writes.iter().map(|w| w.mode.as_str()).collect();
    assert!(
        modes.contains(&"merged-entry") && modes.contains(&"marked-block"),
        "{modes:?}"
    );
    assert!(
        !s.plan
            .skipped
            .iter()
            .any(|k| k.why.contains("agent bridge")),
        "the connector answers for hooks now"
    );
    let backups = home.path().join("backups");
    let records = apply(&s.plan, &backups, "2026-11-16T10:00:00Z").unwrap();
    let hook = records.iter().find(|r| r.mode == "merged-entry").unwrap();
    assert_eq!(hook.content, ["hooks"]);
    assert!(hook.backup.is_some());
    assert_eq!(
        crate::install::reach(&records)
            .iter()
            .filter(|r| r.1 == "in place")
            .count(),
        2
    );
    // Planning again: everything is in place.
    let again = plan(
        &cat,
        "claude-code",
        &env(home.path()),
        ws.path(),
        Path::new(SY),
        &records,
    )
    .unwrap();
    assert!(again.plan.writes.is_empty(), "{:?}", again.plan.writes);
    let r = uninstall(&records);
    assert_eq!((r.restored.len(), r.deleted.len()), (1, 1), "{r:?}");
    assert_eq!(
        std::fs::read_to_string(&settings).unwrap(),
        mine,
        "byte for byte"
    );
}

#[test]
fn after_the_app_changes_its_file_only_our_entries_come_out() {
    let cat = crate::catalog().unwrap();
    let (home, settings) = home_with(None);
    let ws = tempfile::tempdir().unwrap();
    let s = plan(
        &cat,
        "claude-code",
        &env(home.path()),
        ws.path(),
        Path::new(SY),
        &[],
    )
    .unwrap();
    let records = apply(&s.plan, &home.path().join("b"), "2026-11-16T10:00:00Z").unwrap();
    let hooks: Vec<_> = records
        .into_iter()
        .filter(|r| r.mode == "merged-entry")
        .collect();
    assert!(hooks[0].backup.is_none(), "the file is Synapse's own");
    // The app adds a setting of its own.
    let text = std::fs::read_to_string(&settings).unwrap();
    let edited = text.replacen("{\n", "{\n  \"theme\": \"dark\",\n", 1);
    std::fs::write(&settings, &edited).unwrap();
    assert_eq!(crate::install::reach(&hooks)[0].1, "in place");
    let r = uninstall(&hooks);
    assert_eq!(r.unblocked.len(), 1, "{r:?}");
    let left: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(left, json!({"theme": "dark"}));
    // A file holding only our entries when it goes is removed.
    let (home2, settings2) = home_with(None);
    let s = plan(
        &cat,
        "claude-code",
        &env(home2.path()),
        ws.path(),
        Path::new(SY),
        &[],
    )
    .unwrap();
    let records = apply(&s.plan, &home2.path().join("b"), "2026-11-16T10:00:00Z").unwrap();
    let hooks: Vec<_> = records
        .into_iter()
        .filter(|r| r.mode == "merged-entry")
        .collect();
    let r = uninstall(&hooks);
    assert_eq!(r.deleted.len(), 1);
    assert!(!settings2.exists());
}

#[test]
fn an_app_with_no_connector_joins_as_advised() {
    let cat = crate::catalog().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let s = plan(
        &cat,
        "gemini-cli",
        &env(home.path()),
        ws.path(),
        Path::new(SY),
        &[],
    )
    .unwrap();
    assert!(!s.connector && !s.enforced);
    assert!(s.plan.skipped.iter().any(|k| k.why.contains("advised")));
    assert!(
        plan(
            &cat,
            "nope",
            &env(home.path()),
            ws.path(),
            Path::new(SY),
            &[]
        )
        .is_err()
    );
}
