//! Item 11's one uninstall (D208), in a made-up home folder with the real git: the doors, the
//! gateway's entries and the Surface installer's writes all undone byte for byte, newest first
//! across installers, the app's switch turned off first, and a write that changed kept recorded.
use crate::uninstall::*;
use crate::{install, surfaces};
use std::path::{Path, PathBuf};

const ZSHRC: &str = "export EDITOR=vim\n";
const GITCONFIG: &str = "[user]\n\tname = Pat\n";
const CLAUDE_JSON: &str = "{\n  \"numStartups\": 42,\n  \"mcpServers\": {}\n}\n";
const CLAUDE_MD: &str = "# My rules\n";
const SETTINGS: &str = "{\n  \"workspace\": \"/ws\",\n  \"agent_tools.keep\": \"on\"\n}";

struct World {
    _d: tempfile::TempDir,
    w: Where,
    sy: PathBuf,
    ws: PathBuf,
}

fn world() -> World {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    std::fs::write(home.join(".zshrc"), ZSHRC).unwrap();
    std::fs::write(home.join(".gitconfig"), GITCONFIG).unwrap();
    std::fs::write(home.join(".claude.json"), CLAUDE_JSON).unwrap();
    std::fs::write(home.join(".claude/CLAUDE.md"), CLAUDE_MD).unwrap();
    let app_data = d.path().join("data");
    std::fs::create_dir_all(&app_data).unwrap();
    std::fs::write(app_data.join("settings.json"), SETTINGS).unwrap();
    let sy = d.path().join("bin/sy");
    std::fs::create_dir_all(sy.parent().unwrap()).unwrap();
    std::fs::write(&sy, "#!/bin/sh\n").unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("AGENTS.md"), "# Contract\n").unwrap();
    World {
        w: Where {
            home,
            access: app_data.join("access"),
            app_data,
            git: "git".into(),
            unload_login_item: false,
        },
        _d: d,
        sy,
        ws,
    }
}

fn places(x: &World) -> install::Places {
    install::Places {
        home: x.w.home.clone(),
        access: x.w.access.clone(),
        sy: x.sy.clone(),
        git: "git".into(),
        includes: vec![],
    }
}

fn doors(x: &World, at: &str) {
    let p = places(x);
    install::apply(&p, &install::plan(&p), at).unwrap();
}

fn entries(x: &World, at: &str) {
    let t = surfaces::Target {
        apps: vec!["claude-code".into()],
        path: x.w.home.join(".claude.json"),
        key: "mcpServers".into(),
        shape: surfaces::Shape::Typed,
        placement: None,
    };
    let services = vec!["linear".to_owned()];
    let p = surfaces::plan(&x.w.access, std::slice::from_ref(&t), &x.sy, &services);
    assert_eq!(p.changes.len(), 1, "{p:?}");
    surfaces::apply(&x.w.access, &p, &x.sy, at).unwrap();
}

/// The Surface installer for Claude Code, as the app runs it, with its records where the app
/// keeps them.
fn workspace(x: &World, at: &str) {
    use sy_surface::install as si;
    let env = sy_surface::Env {
        home: x.w.home.clone(),
        var: Box::new(|_| None),
        path: Vec::new(),
        endpoints: false,
    };
    let catalog = sy_surface::catalog().unwrap();
    let p = si::plan(&catalog, "claude-code", &env, &x.ws, &[], &[]).unwrap();
    assert!(!p.writes.is_empty(), "{p:?}");
    let made = si::apply(&p, &x.w.installs().join("backups"), at).unwrap();
    si::save_records(&x.w.installs(), "claude-code", &made).unwrap();
}

/// A Surface installer block written into a file the doors wrote first, so two installers'
/// writes sit in one file.
fn workspace_block_in(x: &World, path: &Path, at: &str) {
    use sy_surface::install as si;
    let before = std::fs::read(path).unwrap();
    let block = si::block(&x.ws);
    let after = si::with_block(&String::from_utf8_lossy(&before), &block);
    let p = si::InstallPlan {
        surface: "codex".into(),
        label: "Codex".into(),
        persona: None,
        writes: vec![si::Planned {
            path: path.display().to_string(),
            level: "user".into(),
            mode: "marked-block".into(),
            content: vec!["rules".into()],
            before: Some(before),
            after: after.into_bytes(),
            shown: block,
        }],
        skipped: vec![],
    };
    let made = si::apply(&p, &x.w.installs().join("backups"), at).unwrap();
    si::save_records(&x.w.installs(), "codex", &made).unwrap();
}

fn read(p: impl AsRef<Path>) -> String {
    std::fs::read_to_string(p).unwrap()
}

#[test]
fn every_installer_is_undone_byte_for_byte_and_the_switch_goes_off_first() {
    let x = world();
    doors(&x, "2026-11-08T09:00:00Z");
    entries(&x, "2026-11-08T10:00:00+01:00"); // 09:00Z too: the same second, another zone
    workspace(&x, "2026-11-08T09:30:00Z");
    let home = &x.w.home;
    assert_ne!(read(home.join(".zshrc")), ZSHRC);
    assert_ne!(read(home.join(".claude.json")), CLAUDE_JSON);
    assert_ne!(read(home.join(".claude/CLAUDE.md")), CLAUDE_MD);

    // The list names every write, newest first, and changes nothing.
    let items = list(&x.w);
    assert_eq!(items[0].store, Store::Workspace("claude-code".into()));
    assert!(items.iter().any(|i| i.store == Store::Doors));
    assert!(items.iter().any(|i| i.store == Store::Entries));
    assert!(anything_left(&x.w));
    assert!(keeper_on(&x.w));
    assert_ne!(read(home.join(".zshrc")), ZSHRC);

    let r = run(&x.w).unwrap();
    assert!(r.keeper_turned_off && r.clean(), "{r:?}");
    assert!(r.touched(&Store::Doors) && r.touched(&Store::Entries));
    // Every file as it was.
    assert_eq!(read(home.join(".zshrc")), ZSHRC);
    assert_eq!(read(home.join(".gitconfig")), GITCONFIG);
    assert_eq!(read(home.join(".claude.json")), CLAUDE_JSON);
    assert_eq!(read(home.join(".claude/CLAUDE.md")), CLAUDE_MD);
    assert!(!home.join(".zshenv").exists(), "the doors made it");
    assert!(!places(&x).shim_dir().exists());
    // The switch is off, the app's other settings kept.
    let s: serde_json::Value = serde_json::from_str(&read(x.w.settings())).unwrap();
    assert_eq!(s["agent_tools.keep"], "off");
    assert_eq!(s["workspace"], "/ws");
    // Nothing left recorded; a second run has nothing to do.
    assert!(!anything_left(&x.w));
    let again = run(&x.w).unwrap();
    assert!(again.done.is_empty() && !again.keeper_turned_off);
}

#[test]
fn two_installers_in_one_file_go_back_newest_first() {
    let x = world();
    doors(&x, "2026-11-08T09:00:00Z");
    let zshrc = x.w.home.join(".zshrc");
    workspace_block_in(&x, &zshrc, "2026-11-08T11:00:00Z");
    let r = run(&x.w).unwrap();
    let on_zshrc: Vec<(&Store, &Outcome)> = r
        .done
        .iter()
        .filter(|(i, _)| i.path == zshrc.display().to_string())
        .map(|(i, o)| (&i.store, o))
        .collect();
    // The later write goes back first, so each finds the file as it left it.
    assert_eq!(
        on_zshrc,
        [
            (&Store::Workspace("codex".into()), &Outcome::Restored),
            (&Store::Doors, &Outcome::Restored),
        ]
    );
    assert_eq!(read(&zshrc), ZSHRC);
}

#[test]
fn a_write_changed_since_stays_recorded_and_your_later_edits_stay() {
    let x = world();
    std::fs::write(x.w.settings(), "{}").unwrap();
    doors(&x, "2026-11-08T09:00:00Z");
    // The stand-in edited by hand: it's yours now.
    let shim = places(&x).shim_dir().join("gh");
    std::fs::write(&shim, "#!/bin/sh\necho mine\n").unwrap();
    // A line added below the PATH block.
    let zshrc = x.w.home.join(".zshrc");
    let edited = format!("{}alias g=git\n", read(&zshrc));
    std::fs::write(&zshrc, &edited).unwrap();

    let r = run(&x.w).unwrap();
    assert!(!r.keeper_turned_off);
    assert!(!r.clean(), "{r:?}");
    let of = |p: &Path| {
        r.done
            .iter()
            .find(|(i, _)| i.path == p.display().to_string())
            .map(|(_, o)| o.clone())
            .unwrap()
    };
    assert!(matches!(of(&shim), Outcome::Kept(w) if w.contains("yours now")));
    assert_eq!(of(&zshrc), Outcome::TakenOut);
    assert_eq!(read(&zshrc), format!("{ZSHRC}alias g=git\n"));
    assert_eq!(read(&shim), "#!/bin/sh\necho mine\n");
    // Only the kept write is still recorded, so it can be undone once it's put back.
    let left = list(&x.w);
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].path, shim.display().to_string());
}

#[test]
fn a_switch_that_cant_be_turned_off_stops_before_anything_is_undone() {
    let x = world();
    doors(&x, "2026-11-08T09:00:00Z");
    // The switch is on, and its new settings file can't be written (a folder is in the way).
    std::fs::create_dir_all(x.w.settings().with_extension("json.tmp")).unwrap();
    let e = run(&x.w).unwrap_err();
    assert!(e.contains("nothing was undone"), "{e}");
    assert_ne!(read(x.w.home.join(".zshrc")), ZSHRC);
    assert!(keeper_on(&x.w));
    assert!(list(&x.w).iter().all(|i| i.store == Store::Doors));
    // Settings that aren't plain JSON read as off, as the app reads them.
    std::fs::write(x.w.settings(), "{\"agent_tools.keep\": \"on\",}").unwrap();
    assert!(!keeper_on(&x.w));
}

#[test]
fn the_access_processs_login_item_goes_too() {
    let x = world();
    let Some(item) = crate::login_item::path(&x.w.home) else {
        return; // Windows has no login item yet (item 17).
    };
    std::fs::create_dir_all(item.parent().unwrap()).unwrap();
    std::fs::write(&item, "<plist/>").unwrap();
    assert!(login_item_on(&x.w));
    let r = run(&x.w).unwrap();
    assert!(!item.exists());
    assert_eq!(
        r.login_item_removed.as_deref(),
        Some(item.display().to_string().as_str())
    );
    assert!(r.login_item_failed.is_none() && r.clean());
    assert!(!login_item_on(&x.w));
    // Again: nothing to remove, still clean.
    let again = run(&x.w).unwrap();
    assert!(again.login_item_removed.is_none() && again.clean());
}
