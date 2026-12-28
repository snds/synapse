//! The workspaces this device knows, and switching between them (X16 fixes; the briefs' Y-01).
//!
//! The service works on one workspace at a time: `settings.json`'s `workspace` ([`Settings`]).
//! Every workspace Create writes is remembered in the same file's `workspaces` list, so the
//! workspace menu shows it at once, with no separate import. Opening one sets `workspace` and
//! restarts the service, which opens the new folder's index on its way up.
//!
//! | Method | What it does |
//! |---|---|
//! | `workspaces` | The open workspace and the others this device knows, as the menu lists them |
//! | `workspace_update {path, class?, conduct?}` | What a workspace is used for, and how changes land in it |
//! | `workspace_forget {path}` | Takes a workspace off this device's list; its folder stays |
//! | `workspace_open {path}` | Makes a known workspace the open one; the service restarts to open it |
//! | `create_dest {}` | Where a new workspace goes by default: a free `Synapse` folder in the home folder |
//!
//! Each workspace has a class, `personal` or `employer` (D278), kept with the access process's own
//! files ([`sy_access::workspaces`]) since it decides accounts, commit names and what may leave.
//! [`seed`] fills it in once for a workspace that has none, from what was already set up. A
//! `workspace.json` carries it too, so the workspace brings it to the next device.
//!
//! [`Settings`]: crate::settings::Settings

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use sy_access::policy::{Remote, RepoRef, parse_remote};
use sy_access::workspaces::{self as records, DIRECT, REVIEW, Workspace};

/// The key in `settings.json` that lists the workspaces this device knows.
const KEY: &str = "workspaces";

/// The product's name, for the default folder (D37: from the brand file, never spelled).
fn brand_name() -> String {
    serde_json::from_str::<Value>(include_str!("../../../brand/brand.json"))
        .ok()
        .and_then(|v| v["name"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "Workspace".to_owned())
}

/// The workspaces remembered in `file`, in the order they were added.
pub fn known_in(file: &Path) -> Vec<PathBuf> {
    crate::settings::read_map(file)
        .ok()
        .and_then(|m| m.get(KEY).cloned())
        .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

/// Adds `path` to the list in `file`, once; the other keys stay as they are.
pub fn remember_in(file: &Path, path: &Path) -> Result<(), String> {
    let mut saved = crate::settings::read_map(file)?;
    let mut list = known_in(file);
    if list.iter().any(|p| p == path) {
        return Ok(());
    }
    list.push(path.to_path_buf());
    let list: Vec<String> = list.iter().map(|p| p.display().to_string()).collect();
    saved.insert(KEY.to_owned(), json!(list));
    let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    crate::prefs::write_atomic(file, &text)
}

/// The settings file in the app's data folder.
fn settings_file() -> Result<PathBuf, String> {
    Ok(crate::settings::data_dir()
        .ok_or("no data folder")?
        .join("settings.json"))
}

/// Remembers a workspace Create just wrote, so the menu lists it.
pub fn remember(path: &Path) -> Result<(), String> {
    remember_in(&settings_file()?, path)
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// The name of the manifest a migrated or created workspace has.
const MANIFEST: &str = "workspace.json";

fn manifest(root: &Path) -> Map<String, Value> {
    std::fs::read_to_string(root.join(MANIFEST))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// A folder's remotes, as repositories.
fn repos(root: &Path) -> Vec<RepoRef> {
    sy_access::policy::remotes_in(root)
        .unwrap_or_default()
        .iter()
        .filter_map(|u| match parse_remote(u) {
            Ok(Remote::Repo(r)) => Some(r),
            _ => None,
        })
        .collect()
}

/// The class a workspace's own tables give these repositories, for a device with no access
/// policy yet. Any class but `personal` takes the whole repository, as in the policy.
fn class_by_owner(tables: &Path, repos: &[RepoRef]) -> Option<String> {
    let t: Value = std::fs::read_to_string(tables.join(sy_access::OWNERS))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())?;
    let mut found: Vec<&str> = t["owners"]
        .as_array()?
        .iter()
        .filter(|o| {
            let is = |k: &str, v: &str| o[k].as_str().is_some_and(|x| x.eq_ignore_ascii_case(v));
            repos
                .iter()
                .any(|r| is("host", &r.host) && is("owner", &r.owner))
        })
        .filter_map(|o| o["class"].as_str())
        .collect();
    found.sort_by_key(|c| *c == "personal");
    found
        .first()
        .filter(|c| ["personal", "employer"].contains(c))
        .map(|c| (*c).to_owned())
}

/// Each identity's class, from the open workspace's tables and the access policy: what an old
/// persona's id meant.
pub fn identity_classes(access: &Path, root: &Path) -> Map<String, Value> {
    let mut out = Map::new();
    let tables: Value = std::fs::read_to_string(root.join(sy_access::DEVICES))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for i in tables["identities"].as_array().into_iter().flatten() {
        if let (Some(id), Some(c)) = (i["id"].as_str(), i["class"].as_str()) {
            out.insert(id.to_owned(), json!(c));
        }
    }
    for i in sy_access::daemon::load_policy(access)
        .map(|p| p.identities)
        .unwrap_or_default()
    {
        out.entry(i.id).or_insert(json!(i.class));
    }
    out
}

/// What a workspace that has no record is used for, from what's already set up: what its
/// `workspace.json` says, whose repository it is, the persona Create gave it, then the persona
/// that was in focus on this device while it was open (`focus`).
fn first_class(access: &Path, tables: &Path, root: &Path, focus: Option<&str>) -> String {
    let m = manifest(root);
    let says = |k: &str| m.get(k).and_then(Value::as_str);
    let known = |c: &str| (c == "personal" || c == "employer").then(|| c.to_owned());
    let repos = repos(root);
    says("class")
        .and_then(known)
        .or_else(|| {
            let p = sy_access::daemon::load_policy(access).ok()?;
            sy_access::engine::classify(&p, &repos).ok().flatten()
        })
        .or_else(|| class_by_owner(tables, &repos))
        .or_else(|| match says("default_persona") {
            Some("work" | "employer") => Some("employer".to_owned()),
            Some("personal") => Some("personal".to_owned()),
            _ => None,
        })
        .or_else(|| focus.and_then(known))
        .unwrap_or_else(|| "personal".to_owned())
}

/// Records every workspace this device knows that has no record yet. `focus` is the class of the
/// persona that was in focus, for the open one. Runs each time the service starts, and changes
/// nothing once each has a record.
pub fn seed(access: &Path, file: &Path, open: &Path, focus: Option<&str>) -> Result<(), String> {
    let known = known_in(file);
    for root in std::iter::once(open).chain(known.iter().map(PathBuf::as_path)) {
        if !root.is_dir() || records::get(access, root)?.is_some() {
            continue;
        }
        let class = first_class(access, open, root, focus.filter(|_| root == open));
        let conduct = match manifest(root).get("conduct").and_then(Value::as_str) {
            Some(DIRECT) => DIRECT,
            Some(REVIEW) => REVIEW,
            _ => records::default_conduct(&class),
        };
        records::set(access, root, &class, conduct)?;
    }
    Ok(())
}

/// `text` with one top-level string key set, every other byte as it was. Err when that can't be
/// done safely, and then nothing should be written.
fn with_key(text: &str, key: &str, value: &str) -> Result<String, String> {
    let was: Map<String, Value> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut want = was.clone();
    want.insert(key.to_owned(), json!(value));
    if want == was {
        return Ok(text.to_owned());
    }
    let new = json!(value).to_string();
    let name = format!("\"{key}\"");
    let places: Vec<String> = text
        .match_indices(&name)
        .filter_map(|(at, _)| {
            let after = &text[at + name.len()..];
            let colon = after.find(':').filter(|c| after[..*c].trim().is_empty())?;
            let rest = &after[colon + 1..];
            let gap = rest.len() - rest.trim_start().len();
            let end = rest[gap..].strip_prefix('"')?.find('"')? + 2;
            let start = at + name.len() + colon + 1 + gap;
            Some(format!("{}{new}{}", &text[..start], &text[start + end..]))
        })
        .collect();
    let open = text.find('{').ok_or("not an object")?;
    let sep = if was.is_empty() { "" } else { "," };
    let added = format!(
        "{}\n  {name}: {new}{sep}{}",
        &text[..=open],
        &text[open + 1..]
    );
    places
        .into_iter()
        .chain([added])
        .find(|t| serde_json::from_str::<Map<String, Value>>(t).is_ok_and(|m| m == want))
        .ok_or_else(|| format!("{key} can't be set without rewriting the file"))
}

/// Sets what a workspace is used for and how changes land there. A workspace with a
/// `workspace.json` carries it too. Changing the class alone brings that class's usual conduct.
pub fn update_in(
    access: &Path,
    file: &Path,
    open: &Path,
    path: &Path,
    class: Option<&str>,
    conduct: Option<&str>,
) -> Result<Workspace, String> {
    must_know(file, open, path)?;
    let was = records::get(access, path)?;
    let class = class
        .or(was.as_ref().map(|w| w.class.as_str()))
        .ok_or("personal or employer?")?;
    if class != "personal"
        && class != "employer"
        && !sy_access::daemon::load_policy(access)
            .is_ok_and(|p| p.identities.iter().any(|i| i.class == class))
    {
        return Err(format!("{class} isn't a class this device knows"));
    }
    let same = was.as_ref().filter(|w| w.class == class);
    let conduct = conduct
        .or(same.map(|w| w.conduct.as_str()))
        .unwrap_or_else(|| records::default_conduct(class));
    let w = records::set(access, path, class, conduct)?;
    let f = path.join(MANIFEST);
    if let Ok(text) = std::fs::read_to_string(&f) {
        let new = with_key(&text, "class", class).and_then(|t| with_key(&t, "conduct", conduct));
        match new {
            Ok(t) if t != text => crate::prefs::write_atomic(&f, &t)?,
            Ok(_) => {}
            Err(e) => eprintln!("sy-service: {}: {e}", f.display()),
        }
    }
    Ok(w)
}

/// Takes `path` off this device's list, with its record. Not the open one.
pub fn forget_in(access: &Path, file: &Path, open: &Path, path: &Path) -> Result<(), String> {
    if path == open {
        return Err("open another workspace first".to_owned());
    }
    must_know(file, open, path)?;
    let mut saved = crate::settings::read_map(file)?;
    let list: Vec<String> = known_in(file)
        .iter()
        .filter(|p| *p != path)
        .map(|p| p.display().to_string())
        .collect();
    saved.insert(KEY.to_owned(), json!(list));
    let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    crate::prefs::write_atomic(file, &text)?;
    records::remove(access, path)
}

/// Only a workspace this device knows, or the open one.
fn must_know(file: &Path, open: &Path, path: &Path) -> Result<(), String> {
    if path != open && !known_in(file).iter().any(|p| p == path) {
        return Err(format!(
            "{} isn't a workspace on this device",
            path.display()
        ));
    }
    Ok(())
}

/// The class of the workspace `settings.json` in `data` has open, for what follows it (which
/// notices show). None: it can't be told.
pub fn open_class() -> Option<String> {
    let open = crate::settings::Settings::load().ok()?.workspace;
    records::class_of(&sy_access::daemon::data_dir()?, &open).ok()?
}

/// The menu's rows: the open workspace first, then the others this device knows that are still
/// folders. `files` is the open one's count from the index; the others' aren't counted.
pub fn list_in(
    access: &Path,
    file: &Path,
    open: &Path,
    files: Option<u64>,
) -> Result<Value, String> {
    let row = |p: &Path, is_open: bool, files: Option<u64>| -> Result<Value, String> {
        let w = records::get(access, p)?;
        Ok(json!({
            "path": p.display().to_string(), "name": name_of(p), "open": is_open,
            "remote": repos(p).first().map(ToString::to_string),
            "class": w.as_ref().map(|w| &w.class), "conduct": w.as_ref().map(|w| &w.conduct),
            "files": files,
        }))
    };
    let mut rows = vec![row(open, true, files)?];
    for p in known_in(file) {
        if p == open || !p.is_dir() {
            continue;
        }
        rows.push(row(&p, false, None)?);
    }
    Ok(Value::Array(rows))
}

/// Makes `path` the open workspace in `file`. Only a workspace this device knows, or the open
/// one, and only while it is a folder.
pub fn open_in(file: &Path, open: &Path, path: &Path) -> Result<(), String> {
    must_know(file, open, path)?;
    if !path.is_dir() {
        return Err(format!("{} isn't a folder any more", path.display()));
    }
    crate::settings::set_in(file, "workspace", Some(&path.display().to_string()))
}

/// The first free place for a new workspace in `home`: `<home>/<name>`, else `<name>-2`, `-3`…
/// A folder that is there but empty is free too, since Create writes into an empty folder.
pub fn default_dest_in(home: &Path, name: &str) -> PathBuf {
    let free = |p: &Path| match std::fs::read_dir(p) {
        Ok(mut d) => d.next().is_none(),
        Err(_) => !p.exists(),
    };
    let first = home.join(name);
    if free(&first) {
        return first;
    }
    (2..1000)
        .map(|n| home.join(format!("{name}-{n}")))
        .find(|p| free(p))
        .unwrap_or(first)
}

/// The `workspaces`, `workspace_open` and `create_dest` methods. `open` is the workspace the
/// service has open; `files` its file count.
pub fn api(method: &str, params: &Value, open: &Path, files: Option<u64>) -> Result<Value, String> {
    let text = |k: &str| {
        params
            .get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|p| !p.is_empty())
    };
    let which = || text("path").map(PathBuf::from).ok_or("which workspace?");
    let access = || sy_access::daemon::data_dir().ok_or("no data folder for the access process");
    match method {
        "workspaces" => {
            let (access, file) = (access()?, settings_file()?);
            // A workspace added since the service started gets its record here.
            seed(&access, &file, open, None)?;
            list_in(&access, &file, open, files)
        }
        "workspace_update" => {
            let (access, file) = (access()?, settings_file()?);
            update_in(
                &access,
                &file,
                open,
                &which()?,
                text("class"),
                text("conduct"),
            )?;
            // The name commits carry there follows, where the doors are installed.
            if let Ok(p) = sy_access::daemon::load_policy(&access)
                && let Some(d) = sy_access::watch::device_id(&p, &sy_access::run::hostname())
            {
                sy_access::install::refresh_workspaces(&access, &p, &d)?;
            }
            list_in(&access, &file, open, files)
        }
        "workspace_forget" => {
            let (access, file) = (access()?, settings_file()?);
            forget_in(&access, &file, open, &which()?)?;
            list_in(&access, &file, open, files)
        }
        "workspace_open" => {
            let path = which()?;
            if path == open {
                return Ok(json!({"path": path.display().to_string(), "restarting": false}));
            }
            let file = settings_file()?;
            open_in(&file, open, &path)?;
            // The new workspace opens as the service starts: it exits once it has answered, and
            // the app's next call starts it again (as for an update, "quit").
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(300));
                std::process::exit(0);
            });
            Ok(json!({"path": path.display().to_string(), "restarting": true}))
        }
        "create_dest" => {
            let home = directories::UserDirs::new()
                .ok_or("no home folder")?
                .home_dir()
                .to_path_buf();
            let dest = default_dest_in(&home, &brand_name());
            Ok(json!({"home": home.display().to_string(), "dest": dest.display().to_string()}))
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_workspace_is_remembered_once_and_listed_after_the_open_one() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("data").join("settings.json");
        let open = d.path().join("workspace");
        let made = d.path().join("Synapse");
        std::fs::create_dir_all(&open).unwrap();
        std::fs::create_dir_all(&made).unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        crate::settings::set_in(&file, "region", Some("en-GB")).unwrap();
        remember_in(&file, &made).unwrap();
        remember_in(&file, &made).unwrap();
        assert_eq!(known_in(&file), vec![made.clone()]);
        // The other keys stay.
        assert_eq!(crate::settings::read_map(&file).unwrap()["region"], "en-GB");
        let access = d.path().join("access");
        let rows = list_in(&access, &file, &open, Some(12)).unwrap();
        let rows = rows.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["open"], true);
        assert_eq!(rows[0]["files"], 12);
        assert_eq!(rows[1]["name"], "Synapse");
        assert_eq!(rows[1]["open"], false);
        // A remembered folder that is gone isn't listed.
        std::fs::remove_dir(&made).unwrap();
        let rows = list_in(&access, &file, &open, None).unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 1);
    }

    #[test]
    fn only_a_known_folder_can_be_opened() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("settings.json");
        let open = d.path().join("workspace");
        let made = d.path().join("made");
        let stranger = d.path().join("stranger");
        for p in [&open, &made, &stranger] {
            std::fs::create_dir_all(p).unwrap();
        }
        let e = open_in(&file, &open, &stranger).unwrap_err();
        assert!(e.contains("isn't a workspace on this device"), "{e}");
        remember_in(&file, &made).unwrap();
        open_in(&file, &open, &made).unwrap();
        let saved = crate::settings::read_map(&file).unwrap();
        assert_eq!(saved["workspace"], made.display().to_string());
    }

    const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

    fn repo(at: &Path, remote: Option<&str>) {
        std::fs::create_dir_all(at).unwrap();
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("git")
                    .arg("-C")
                    .arg(at)
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "-q"]);
        if let Some(r) = remote {
            git(&["remote", "add", "origin", r]);
        }
    }

    #[test]
    fn a_workspace_starts_as_what_was_already_set_up() {
        let d = tempfile::tempdir().unwrap();
        let (access, file) = (d.path().join("access"), d.path().join("settings.json"));
        let at = |n: &str| d.path().join(n);
        let open = at("open");
        repo(&open, None);
        // Whose repository it is, from the open workspace's own tables: no policy here yet.
        let owners = open.join(sy_access::OWNERS);
        std::fs::create_dir_all(owners.parent().unwrap()).unwrap();
        std::fs::write(&owners, r#"{"owners": [{"host": "github.com", "owner": "Acme-Employer", "class": "employer"}, {"host": "github.com", "owner": "snds", "class": "personal"}]}"#).unwrap();
        repo(
            &at("theirs"),
            Some("https://github.com/acme-employer/w.git"),
        );
        repo(&at("mine"), Some("git@github.com:snds/w.git"));
        // One Create made for work, before classes; one that says; one with nothing.
        repo(&at("made"), None);
        std::fs::write(at("made").join(MANIFEST), r#"{"default_persona": "work"}"#).unwrap();
        repo(&at("says"), Some("https://github.com/snds/w.git"));
        std::fs::write(
            at("says").join(MANIFEST),
            r#"{"class": "employer", "conduct": "direct-commit"}"#,
        )
        .unwrap();
        repo(&at("bare"), None);
        for n in ["theirs", "mine", "made", "says", "bare"] {
            remember_in(&file, &at(n)).unwrap();
        }
        seed(&access, &file, &open, Some("employer")).unwrap();
        let is = |n: &str| {
            let w = records::get(&access, &at(n)).unwrap().unwrap();
            (w.class, w.conduct)
        };
        let pair = |c: &str, k: &str| (c.to_owned(), k.to_owned());
        assert_eq!(is("open"), pair("employer", REVIEW), "the persona in focus");
        assert_eq!(is("theirs"), pair("employer", REVIEW));
        assert_eq!(is("mine"), pair("personal", DIRECT));
        assert_eq!(is("made"), pair("employer", REVIEW));
        assert_eq!(is("says"), pair("employer", DIRECT));
        assert_eq!(
            is("bare"),
            pair("personal", DIRECT),
            "the focus was the open one's"
        );
        // The person's own choice is never seeded over.
        update_in(&access, &file, &open, &at("theirs"), Some("personal"), None).unwrap();
        seed(&access, &file, &open, None).unwrap();
        assert_eq!(is("theirs"), pair("personal", DIRECT));
        let rows = list_in(&access, &file, &open, None).unwrap();
        assert_eq!(rows[1]["remote"], "github.com/acme-employer/w");
        assert_eq!(rows[1]["class"], "personal");
        assert_eq!(rows[0]["conduct"], REVIEW);
    }

    #[test]
    fn a_policy_says_whose_repository_a_workspace_is() {
        let d = tempfile::tempdir().unwrap();
        let access = d.path().join("access");
        std::fs::create_dir_all(&access).unwrap();
        std::fs::write(sy_access::daemon::policy_path(&access), POLICY).unwrap();
        let open = d.path().join("w");
        repo(&open, Some("git@github.com:acme-employer/w.git"));
        seed(&access, &d.path().join("s.json"), &open, Some("personal")).unwrap();
        let w = records::get(&access, &open).unwrap().unwrap();
        assert_eq!(w.class, "employer");
        assert_eq!(
            identity_classes(&access, &open)["linear-personal"],
            "personal"
        );
    }

    #[test]
    fn setting_what_a_workspace_is_for_keeps_the_rest_of_its_manifest() {
        let d = tempfile::tempdir().unwrap();
        let (access, file) = (d.path().join("access"), d.path().join("settings.json"));
        let open = d.path().join("w");
        std::fs::create_dir_all(&open).unwrap();
        let text = "{\n    \"name\": \"class\",\n    \"layout\": [ {\"class\": \"x\"} ],\n    \"class\" : \"personal\"\n}\n";
        std::fs::write(open.join(MANIFEST), text).unwrap();
        let w = update_in(&access, &file, &open, &open, Some("employer"), None).unwrap();
        assert_eq!((w.class.as_str(), w.conduct.as_str()), ("employer", REVIEW));
        let now = std::fs::read_to_string(open.join(MANIFEST)).unwrap();
        assert_eq!(
            now,
            text.replace("\"personal\"", "\"employer\"").replacen(
                "{\n",
                "{\n  \"conduct\": \"branch-pr-review\",\n",
                1
            )
        );
        // Conduct alone keeps the class; anything else is refused.
        let w = update_in(&access, &file, &open, &open, None, Some(DIRECT)).unwrap();
        assert_eq!((w.class.as_str(), w.conduct.as_str()), ("employer", DIRECT));
        assert!(update_in(&access, &file, &open, &open, Some("other"), None).is_err());
        assert!(update_in(&access, &file, &open, &open, None, Some("sometimes")).is_err());
        let stranger = d.path().join("stranger");
        assert!(update_in(&access, &file, &open, &stranger, Some("personal"), None).is_err());
        assert_eq!(
            with_key("{}", "class", "personal").unwrap(),
            "{\n  \"class\": \"personal\"}"
        );
    }

    #[test]
    fn a_forgotten_workspace_leaves_the_list_and_its_folder_stays() {
        let d = tempfile::tempdir().unwrap();
        let (access, file) = (d.path().join("access"), d.path().join("settings.json"));
        let (open, made) = (d.path().join("w"), d.path().join("made"));
        std::fs::create_dir_all(&open).unwrap();
        std::fs::create_dir_all(&made).unwrap();
        remember_in(&file, &made).unwrap();
        seed(&access, &file, &open, None).unwrap();
        assert!(forget_in(&access, &file, &open, &open).is_err());
        forget_in(&access, &file, &open, &made).unwrap();
        assert!(made.is_dir() && known_in(&file).is_empty());
        assert_eq!(records::get(&access, &made).unwrap(), None);
    }

    #[test]
    fn the_default_folder_is_the_first_free_one_in_the_home_folder() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        assert_eq!(default_dest_in(h, "Synapse"), h.join("Synapse"));
        // An empty folder is still free.
        std::fs::create_dir(h.join("Synapse")).unwrap();
        assert_eq!(default_dest_in(h, "Synapse"), h.join("Synapse"));
        std::fs::write(h.join("Synapse").join("notes.md"), "mine").unwrap();
        assert_eq!(default_dest_in(h, "Synapse"), h.join("Synapse-2"));
    }
}
