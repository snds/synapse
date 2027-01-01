//! Remove the app from Settings › About (tray design G14): no terminal. The window shows what
//! goes ([`plan`]), and Remove saves a snapshot of the files it's about to change
//! ([`crate::uninstall::snapshot`]), undoes every write the app recorded outside its folders (their
//! backups restored), turns start at login off, hands nightly upkeep back to each workspace's
//! own timer, clears the app's files from the system's folders, and the data folder too unless it's kept ([`apply`]). The service then quits, and the app
//! moves itself to the Trash. The workspace's own files are never touched.

use serde_json::{Value, json};
use sy_access::uninstall::{self, Store, Where};

/// One line of what goes, in the dialog's words.
fn line(title: String, detail: &str) -> Value {
    json!({"title": title, "detail": detail})
}

/// What Remove takes out, from the writes recorded in `w` (none when there's no access folder)
/// and whether Warpcore is here. Changes nothing.
pub fn lines(stores: &[Store], warpcore: bool) -> Vec<Value> {
    let app = crate::notices::app_name();
    let mut out = Vec::new();
    if stores.contains(&Store::Entries) {
        out.push(line(
            format!("Agent apps lose their {app} entries"),
            "Their own settings come back from backup",
        ));
    }
    let mut workspaces: Vec<&str> = stores
        .iter()
        .filter_map(|s| match s {
            Store::Workspace(a) => Some(a.as_str()),
            _ => None,
        })
        .collect();
    workspaces.sort_unstable();
    workspaces.dedup();
    for a in workspaces {
        out.push(line(
            format!("The rules block in {a} comes out"),
            "Your text around it stays",
        ));
    }
    if stores.contains(&Store::Doors) {
        out.push(line("Git’s sign-in helper goes back to before".into(), ""));
    }
    // The service's own start at login, and the access process's when it has one.
    out.push(line("Start at login is turned off".into(), ""));
    if warpcore {
        out.push(line(
            "Warpcore keeps working on its own".into(),
            "Its own context search and Linear sign-in take over",
        ));
    }
    out
}

/// The dialog's list, for this computer.
pub fn plan() -> Value {
    let w = Where::here();
    let stores: Vec<Store> = w
        .as_ref()
        .map(|w| uninstall::list(w).into_iter().map(|i| i.store).collect())
        .unwrap_or_default();
    let warpcore = crate::connected::current().here;
    json!({"app": crate::notices::app_name(), "lines": lines(&stores, warpcore)})
}

/// Undoes every recorded write, a snapshot first. With no snapshot, nothing is undone.
fn undo(w: &Where) -> Result<(), String> {
    if !uninstall::anything_left(w) && !uninstall::login_item_on(w) {
        return Ok(());
    }
    crate::uninstall::snapshot(w, chrono::Utc::now())
        .map_err(|e| format!("A backup couldn't be saved first: {e}. Nothing was removed."))?;
    let report = uninstall::run(w)?;
    if report.clean() {
        return Ok(());
    }
    let kept = report
        .done
        .iter()
        .filter(|(_, o)| matches!(o, uninstall::Outcome::Kept(_)))
        .count();
    Err(match report.login_item_failed {
        Some(e) => {
            format!("Start at login couldn't be turned off: {e}. Nothing else was removed.")
        }
        None => format!(
            "{kept} change(s) couldn't be undone, so nothing else was removed. Try again, or see Settings › Agent apps."
        ),
    })
}

/// Removes everything the app added outside the workspace. `keep_data` keeps the data folder
/// (history and findings). Stops before the app's own files when a recorded write couldn't be
/// undone, so its backup isn't deleted with the data folder.
pub fn apply(keep_data: bool) -> Result<Value, String> {
    if let Some(w) = Where::here() {
        undo(&w)?;
    }
    crate::autostart::disable()?;
    #[cfg(windows)]
    sy_os::toast::forget()?;
    let home = directories::UserDirs::new()
        .ok_or("no home folder")?
        .home_dir()
        .to_path_buf();
    // The workspace's fallback timer takes nightly upkeep back.
    if let Some(at) = crate::upkeep_run::Places::here() {
        crate::upkeep_run::leave(&at)?;
    }
    let data = crate::settings::data_dir();
    let removed = crate::uninstall::clean(&home, data.as_deref(), !keep_data);
    Ok(json!({
        "removed": removed.removed.len(),
        "failed": removed.failed.iter().map(|(p, e)| format!("{}: {e}", p.display())).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_says_what_goes_in_plain_words() {
        let stores = [
            Store::Entries,
            Store::Entries,
            Store::Workspace("AGENTS.md".into()),
            Store::Doors,
        ];
        let l = lines(&stores, true);
        let titles: Vec<&str> = l.iter().map(|v| v["title"].as_str().unwrap()).collect();
        assert!(titles[0].starts_with("Agent apps lose their "));
        assert_eq!(titles[1], "The rules block in AGENTS.md comes out");
        assert_eq!(titles[2], "Git’s sign-in helper goes back to before");
        assert_eq!(titles[3], "Start at login is turned off");
        assert_eq!(titles[4], "Warpcore keeps working on its own");
        assert_eq!(titles.len(), 5, "one line per kind of change");
    }

    #[test]
    fn nothing_recorded_and_no_warpcore_is_a_short_list() {
        let l = lines(&[], false);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0]["title"], "Start at login is turned off");
    }

    /// A made-up computer: Claude Code's rules file with the app's block in it, edited since.
    fn connected(d: &std::path::Path) -> (Where, std::path::PathBuf, String) {
        let home = d.join("home");
        let app_data = d.join("data");
        let w = Where {
            home: home.clone(),
            access: app_data.join("access"),
            app_data: app_data.clone(),
            git: "git".into(),
            unload_login_item: false,
        };
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(w.installs()).unwrap();
        std::fs::write(w.settings(), "{\n  \"agent_tools.keep\": \"on\"\n}").unwrap();
        let rules = home.join(".claude/CLAUDE.md");
        let before = b"# My rules\n".to_vec();
        std::fs::write(&rules, &before).unwrap();
        let block = sy_surface::install::block(d);
        let after = format!("# My rules\n\n{block}\n");
        let plan = sy_surface::install::InstallPlan {
            surface: "claude-code".into(),
            label: "Claude Code".into(),
            persona: None,
            writes: vec![sy_surface::install::Planned {
                path: rules.display().to_string(),
                level: "user".into(),
                mode: "marked-block".into(),
                content: vec!["rules".into()],
                before: Some(before),
                after: after.clone().into_bytes(),
                shown: block,
            }],
            skipped: vec![],
        };
        let made = sy_surface::install::apply(
            &plan,
            &w.installs().join("backups"),
            "2026-12-31T10:00:00Z",
        )
        .unwrap();
        sy_surface::install::save_records(&w.installs(), "claude-code", &made).unwrap();
        let edited = format!("{after}\nAdded later.\n");
        std::fs::write(&rules, &edited).unwrap();
        (w, rules, edited)
    }

    #[test]
    fn remove_saves_the_files_as_they_are_before_it_changes_them() {
        let d = tempfile::tempdir().unwrap();
        let (w, rules, edited) = connected(d.path());
        let settings = std::fs::read_to_string(w.settings()).unwrap();
        let records = std::fs::read_to_string(w.installs().join("claude-code.json")).unwrap();

        undo(&w).unwrap();
        assert_ne!(std::fs::read_to_string(&rules).unwrap(), edited, "undone");
        assert!(!uninstall::anything_left(&w));

        let taken: Vec<_> = std::fs::read_dir(w.app_data.join(crate::uninstall::SNAPSHOTS))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(taken.len(), 1, "{taken:?}");
        let snap = &taken[0];
        let m: crate::uninstall::Manifest =
            serde_json::from_slice(&std::fs::read(snap.join("snapshot.json")).unwrap()).unwrap();
        let saved = |p: &std::path::Path| {
            let f = m
                .files
                .iter()
                .find(|f| std::path::Path::new(&f.path) == p)
                .unwrap_or_else(|| panic!("{} isn't in the snapshot", p.display()));
            std::fs::read_to_string(snap.join(&f.copy)).unwrap()
        };
        assert_eq!(saved(&rules), edited, "with the edits made since");
        assert_eq!(saved(&w.settings()), settings, "before the switch went off");
        assert_eq!(saved(&w.installs().join("claude-code.json")), records);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &std::path::Path| p.metadata().unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(snap), 0o700);
            for f in &m.files {
                assert_eq!(mode(&snap.join(&f.copy)), 0o600, "{}", f.path);
            }
        }
    }

    #[test]
    fn with_no_snapshot_nothing_is_removed() {
        let d = tempfile::tempdir().unwrap();
        let (w, rules, edited) = connected(d.path());
        // A file where the snapshots' folder goes, so none can be saved.
        std::fs::write(w.app_data.join(crate::uninstall::SNAPSHOTS), "x").unwrap();
        let e = undo(&w).unwrap_err();
        assert!(e.ends_with("Nothing was removed."), "{e}");
        assert_eq!(std::fs::read_to_string(&rules).unwrap(), edited);
        assert!(uninstall::anything_left(&w), "still recorded");
        assert!(uninstall::keeper_on(&w), "the switch is as it was");
    }

    #[test]
    fn nothing_recorded_saves_no_snapshot() {
        let d = tempfile::tempdir().unwrap();
        let w = Where {
            home: d.path().join("home"),
            access: d.path().join("data/access"),
            app_data: d.path().join("data"),
            git: "git".into(),
            unload_login_item: false,
        };
        undo(&w).unwrap();
        assert!(!w.app_data.exists());
    }
}
