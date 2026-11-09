//! One uninstall for everything Synapse wrote outside its own folders (Stage 4 item 11, D208):
//! the doors' writes ([`crate::install`]), the gateway's entries in agent apps' MCP configs, user
//! level and per project ([`crate::surfaces`]), and the Surface installer's rules blocks and
//! skills ([`sy_surface::install`], recorded by the app).
//!
//! - **Newest first, across all three.** Each installer keeps its own records, and each restores
//!   a file byte for byte only while it's exactly as that installer left it. Two installers can
//!   write one file, so the writes are undone one at a time, newest first, whoever made them: the
//!   later write goes back first, and the earlier one then finds the file as it left it.
//! - **The app's switch goes off first.** With "Keep these tools in every agent app" on (D197),
//!   the app's service would put the entries back within 5 minutes, so it's turned off before
//!   anything is undone.
//! - **Plan, then a person applies.** [`list`] names every recorded write and changes nothing;
//!   [`run`] undoes them. The caller refuses an agent's shell, as for the installers themselves.
//! - **Records stay where each installer keeps them,** so `sy access doors --uninstall`, `sy access
//!   surfaces --uninstall` and the app's Disconnect still work on their own, and a write that
//!   can't be undone stays recorded (the Surface installer's are the exception: as in the app,
//!   one left in place is yours from then on).

use serde::Serialize;
use std::path::PathBuf;

/// The D197 switch, in the app's `settings.json` (the service's `keeper::KEY`).
pub const KEEP_KEY: &str = "agent_tools.keep";

/// Where each installer keeps its records.
#[derive(Debug, Clone)]
pub struct Where {
    pub home: PathBuf,
    /// The access process's folder: the doors' and the entries' records and backups.
    pub access: PathBuf,
    /// The app's data folder: `installs/<app>.json` (the Surface installer) and `settings.json`.
    pub app_data: PathBuf,
    /// The git program, run with `HOME` set to `home`.
    pub git: String,
    /// Unload the access process's launch agent from this login session as its file goes (the
    /// real computer; tests leave it off).
    pub unload_login_item: bool,
}

impl Where {
    /// This computer's folders, or None without a home or data folder.
    pub fn here() -> Option<Where> {
        let app_data = app_data_dir()?;
        Some(Where {
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .or_else(|| directories::UserDirs::new().map(|u| u.home_dir().to_path_buf()))?,
            access: crate::daemon::data_dir()?,
            app_data,
            git: "git".to_owned(),
            unload_login_item: true,
        })
    }
    pub fn installs(&self) -> PathBuf {
        self.app_data.join("installs")
    }
    pub fn settings(&self) -> PathBuf {
        self.app_data.join("settings.json")
    }
    fn places(&self) -> crate::install::Places {
        crate::install::Places {
            home: self.home.clone(),
            access: self.access.clone(),
            sy: PathBuf::new(),
            git: self.git.clone(),
            includes: vec![],
        }
    }
}

/// The app's data folder (the access process's folder is `access` inside it).
pub fn app_data_dir() -> Option<PathBuf> {
    Some(
        directories::ProjectDirs::from("design", "snds", "sy")?
            .data_local_dir()
            .to_path_buf(),
    )
}

/// Which installer made a write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "kind", content = "app")]
pub enum Store {
    /// `sy access doors`: the gh stand-in, the PATH block, git's helper and includes.
    Doors,
    /// `sy access surfaces` and the app's switch: the gateway's MCP entries.
    Entries,
    /// The Surface installer, for one app: its rules block and skills.
    Workspace(String),
}

impl Store {
    pub fn label(&self) -> String {
        match self {
            Store::Doors => "the doors".to_owned(),
            Store::Entries => "Synapse's MCP entries".to_owned(),
            Store::Workspace(app) => format!("the workspace in {app}"),
        }
    }
}

/// One recorded write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub store: Store,
    pub path: String,
    pub written_at: String,
    /// For a project's own MCP config, the project folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Newest first: seconds since 1970, then the record's place in its own list.
    #[serde(skip)]
    order: (i64, usize),
}

fn seconds(stamp: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(stamp).map_or(0, |t| t.timestamp())
}

/// The apps with Surface installer records: each `installs/<app>.json`.
fn workspace_apps(w: &Where) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(w.installs())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_suffix(".json").map(str::to_owned)
        })
        .filter(|n| !n.is_empty())
        .collect();
    out.sort();
    out
}

/// Every recorded write, newest first. Changes nothing.
pub fn list(w: &Where) -> Vec<Item> {
    let mut out = vec![];
    for (i, r) in crate::install::load_records(&w.access)
        .into_iter()
        .enumerate()
    {
        out.push(Item {
            store: Store::Doors,
            order: (seconds(&r.written_at), i),
            path: r.path,
            written_at: r.written_at,
            project: None,
        });
    }
    for (i, r) in crate::surfaces::load_records(&w.access)
        .into_iter()
        .enumerate()
    {
        out.push(Item {
            store: Store::Entries,
            order: (seconds(&r.written_at), i),
            path: r.path,
            written_at: r.written_at,
            project: r.project,
        });
    }
    for app in workspace_apps(w) {
        for (i, r) in sy_surface::install::load_records(&w.installs(), &app)
            .into_iter()
            .enumerate()
        {
            out.push(Item {
                store: Store::Workspace(app.clone()),
                order: (seconds(&r.written_at), i),
                path: r.path,
                written_at: r.written_at,
                project: None,
            });
        }
    }
    out.sort_by_key(|i| std::cmp::Reverse(i.order));
    out
}

/// Whether the app's D197 switch is on.
pub fn keeper_on(w: &Where) -> bool {
    std::fs::read_to_string(w.settings())
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get(KEEP_KEY).and_then(|x| x.as_str()).map(|s| s == "on"))
        .unwrap_or(false)
}

/// Turns the switch off, keeping the app's other settings (as the service's `settings::set`).
fn keeper_off(w: &Where) -> Result<(), String> {
    let file = w.settings();
    let mut saved: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&file)
        .map_err(|e| format!("{}: {e}", file.display()))
        .and_then(|t| serde_json::from_str(&t).map_err(|e| format!("{}: {e}", file.display())))?;
    saved.insert(KEEP_KEY.to_owned(), serde_json::Value::String("off".into()));
    let tmp = file.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &file).map_err(|e| format!("{}: {e}", file.display()))
}

/// What happened to one write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// Put back exactly as it was before the install.
    Restored,
    /// Only the installer's lines or entries taken out; later edits kept.
    TakenOut,
    /// A file the install made, removed.
    Deleted,
    /// It wasn't there any more.
    AlreadyGone,
    /// Left as it is, with why.
    Kept(String),
}

/// What [`run`] did, newest write first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub done: Vec<(Item, Outcome)>,
    /// The D197 switch was on and is now off.
    pub keeper_turned_off: bool,
    /// The access process's login item, which was on and is now off.
    pub login_item_removed: Option<String>,
    /// Why the login item couldn't be turned off.
    pub login_item_failed: Option<String>,
}

impl Report {
    /// Every write undone or already gone.
    pub fn clean(&self) -> bool {
        self.login_item_failed.is_none()
            && self
                .done
                .iter()
                .all(|(_, o)| !matches!(o, Outcome::Kept(_)))
    }
    pub fn touched(&self, s: &Store) -> bool {
        self.done
            .iter()
            .any(|(i, o)| i.store == *s && *o != Outcome::AlreadyGone)
    }
}

fn outcome(
    path: &str,
    restored: &[String],
    taken_out: &[String],
    deleted: &[String],
    kept: &[(String, String)],
) -> Outcome {
    let has = |l: &[String]| l.iter().any(|p| p == path);
    if has(restored) {
        Outcome::Restored
    } else if has(taken_out) {
        Outcome::TakenOut
    } else if has(deleted) {
        Outcome::Deleted
    } else {
        match kept.iter().find(|(p, _)| p == path) {
            Some((_, w)) if w == "already gone" => Outcome::AlreadyGone,
            Some((_, w)) => Outcome::Kept(w.clone()),
            None => Outcome::AlreadyGone,
        }
    }
}

/// Undoes every recorded write, newest first, after turning the app's switch off. Stops before
/// undoing anything when the switch can't be turned off, since the app would put entries back.
pub fn run(w: &Where) -> Result<Report, String> {
    let mut report = Report::default();
    if keeper_on(w) {
        keeper_off(w).map_err(|e| {
            format!("couldn't turn off \"Keep these tools in every agent app\" ({e}); nothing was undone")
        })?;
        report.keeper_turned_off = true;
    }
    let places = w.places();
    for item in list(w) {
        let one = |path: &str, at: &str| path == item.path && at == item.written_at;
        let o = match &item.store {
            Store::Doors => {
                let r = crate::install::uninstall_only(&places, &|r| one(&r.path, &r.written_at));
                outcome(&item.path, &r.restored, &r.unblocked, &r.deleted, &r.kept)
            }
            Store::Entries => {
                let r =
                    crate::surfaces::uninstall_only(&w.access, &|r| one(&r.path, &r.written_at));
                outcome(
                    &item.path,
                    &r.restored,
                    &r.entries_removed,
                    &r.deleted,
                    &r.kept,
                )
            }
            Store::Workspace(app) => {
                let dir = w.installs();
                let mut records = sy_surface::install::load_records(&dir, app);
                let Some(at) = records.iter().position(|r| one(&r.path, &r.written_at)) else {
                    continue;
                };
                let r = sy_surface::install::uninstall(&[records.remove(at)]);
                // As in the app's Disconnect: what's undone, or left in place, is no longer the
                // installer's.
                let saved = sy_surface::install::save_records(&dir, app, &records);
                let kept: Vec<(String, String)> = r
                    .kept
                    .iter()
                    .map(|k| (k.path.clone(), k.why.clone()))
                    .collect();
                match saved {
                    Err(e) => Outcome::Kept(format!("its record couldn't be saved: {e}")),
                    Ok(()) => outcome(&item.path, &r.restored, &r.unblocked, &r.deleted, &kept),
                }
            }
        };
        report.done.push((item, o));
    }
    // Last, so the access process can't start again at the next login and serve doors that are
    // gone. Its folder (the vault, the audit log) stays, like the app's data folder.
    match crate::login_item::off(&w.home, w.unload_login_item) {
        Ok(crate::login_item::Off::Removed(p)) => {
            report.login_item_removed = Some(p.display().to_string());
        }
        Ok(crate::login_item::Off::AlreadyOff) => {}
        Err(e) => report.login_item_failed = Some(e),
    }
    Ok(report)
}

/// Whether the access process still starts at login (its launch agent or autostart entry).
pub fn login_item_on(w: &Where) -> bool {
    crate::login_item::path(&w.home).is_some_and(|p| p.exists())
}

/// Whether anything Synapse wrote outside its folders is still recorded (the app's own
/// uninstall checks this, so their backups aren't deleted with the data folder).
pub fn anything_left(w: &Where) -> bool {
    !list(w).is_empty()
}

/// The path, with its project when it has one.
pub fn shown(i: &Item) -> String {
    match &i.project {
        Some(p) => format!("{} (project {p})", i.path),
        None => i.path.clone(),
    }
}

#[cfg(test)]
#[path = "uninstall_tests.rs"]
mod tests;
