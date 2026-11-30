//! Remove the app from Settings › About (tray design G14): no terminal. The window shows what
//! goes ([`plan`]), and Remove undoes every write the app recorded outside its folders (their
//! backups restored), turns start at login off, clears the app's files from the system's folders,
//! and the data folder too unless it's kept ([`apply`]). The service then quits, and the app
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

/// Removes everything the app added outside the workspace. `keep_data` keeps the data folder
/// (history and findings). Stops before the app's own files when a recorded write couldn't be
/// undone, so its backup isn't deleted with the data folder.
pub fn apply(keep_data: bool) -> Result<Value, String> {
    if let Some(w) = Where::here()
        && (uninstall::anything_left(&w) || uninstall::login_item_on(&w))
    {
        let report = uninstall::run(&w)?;
        if !report.clean() {
            let kept = report
                .done
                .iter()
                .filter(|(_, o)| matches!(o, uninstall::Outcome::Kept(_)))
                .count();
            return Err(match report.login_item_failed {
                Some(e) => {
                    format!("Start at login couldn't be turned off: {e}. Nothing else was removed.")
                }
                None => format!(
                    "{kept} change(s) couldn't be undone, so nothing else was removed. Try again, or see Settings › Agent apps."
                ),
            });
        }
    }
    crate::autostart::disable()?;
    #[cfg(windows)]
    sy_os::toast::forget()?;
    let home = directories::UserDirs::new()
        .ok_or("no home folder")?
        .home_dir()
        .to_path_buf();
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
}
