//! Preferences with a scope (D149): one list of settings for every device, class of workspace and
//! surface.
//!
//! Each entry says what it sets (`key`), where it applies (`scope`) and its value. A device reads
//! the whole list and picks, for each key, the most specific entry that matches it: this device,
//! then this kind of surface (the desktop app, the tray, the CLI), then the open workspace's class
//! (personal or employer, D278), then everywhere. So the list can travel between devices unchanged and each one still knows which
//! settings are its own. The app does that picking (`app/src/lib/prefs.ts`); the service only
//! keeps the list.
//!
//! The list lives under `prefs` in `settings.json`, beside the app's other settings. Where it
//! syncs from is D149's open part; the entries already carry what a synced copy needs (the device
//! that wrote each one, and when).

use serde_json::{Map, Value, json};
use std::path::Path;

/// The scopes an entry can have. `everywhere` has no id; the others name the class, device or
/// surface they apply to.
const KINDS: [&str; 4] = ["everywhere", "class", "device", "surface"];

/// The largest value one entry may hold, as JSON. Preferences are small; anything bigger belongs
/// in a file of the workspace.
const MAX_VALUE: usize = 16 * 1024;

/// A key is dotted lowercase words, such as `region.hour_cycle`.
fn valid_key(key: &str) -> bool {
    (3..=64).contains(&key.len())
        && key.contains('.')
        && key.split('.').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

/// A scope as `{kind, id}`, checked. `everywhere` drops any id.
pub fn scope(v: Option<&Value>) -> Result<Value, String> {
    let v = v.ok_or("a preference needs a scope")?;
    let kind = v
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("a scope needs a kind")?;
    if !KINDS.contains(&kind) {
        return Err(format!("{kind} isn't a scope: use {}", KINDS.join(", ")));
    }
    if kind == "everywhere" {
        return Ok(json!({"kind": "everywhere"}));
    }
    let id = v
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty() && s.len() <= 128);
    match id {
        Some(id) => Ok(json!({"kind": kind, "id": id})),
        None => Err(format!("a {kind} scope needs an id")),
    }
}

/// The saved entries, oldest first.
pub fn entries(saved: &Map<String, Value>) -> Vec<Value> {
    saved
        .get("prefs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The list with every persona's entries moved to its workspace class (D278). `classes` says what
/// each persona's id was. Two personas of one class with a value for the same key: the one set
/// last stands, and a class's own entry stands over both. Which persona was in focus is dropped,
/// since the open workspace says it now. Doing it again changes nothing.
pub fn by_class(list: &[Value], classes: &Map<String, Value>) -> Vec<Value> {
    let old = |e: &Value| e["scope"]["kind"] == "persona";
    let mut out: Vec<Value> = list
        .iter()
        .filter(|e| !old(e) && e["key"] != "persona.focus")
        .cloned()
        .collect();
    let mut moved: Vec<Value> = list.iter().filter(|e| old(e)).cloned().collect();
    moved.sort_by_key(|e| std::cmp::Reverse(e["at"].as_u64().unwrap_or(0)));
    for mut e in moved {
        let class = match e["scope"]["id"].as_str() {
            Some(c @ ("personal" | "employer")) => json!(c),
            Some("work") if !classes.contains_key("work") => json!("employer"),
            Some(id) => match classes.get(id) {
                Some(c) => c.clone(),
                None => continue,
            },
            None => continue,
        };
        e["scope"] = json!({"kind": "class", "id": class});
        if !out
            .iter()
            .any(|o| o["key"] == e["key"] && o["scope"] == e["scope"])
        {
            out.push(e);
        }
    }
    out
}

/// The class of the persona this device was focused on, before workspaces had one.
fn focused(list: &[Value], device: &str, classes: &Map<String, Value>) -> Option<String> {
    let who = Reader {
        device: device.to_owned(),
        surface: "desktop",
        class: None,
    };
    let id = resolve(list, "persona.focus", &who)?.as_str()?;
    Some(classes.get(id)?.as_str()?.to_owned())
}

/// Moves this device's preferences from personas to classes, once. Answers the class of the
/// persona that was in focus, for the open workspace's first setting.
pub fn carry_over(classes: &Map<String, Value>) -> Result<Option<String>, String> {
    let mut saved = read()?;
    let was = entries(&saved);
    let focus = focused(&was, &crate::profile::current().device, classes);
    let now = by_class(&was, classes);
    if now != was {
        saved.insert("prefs".to_owned(), Value::Array(now));
        save(&saved)?;
    }
    Ok(focus)
}

/// Sets or clears one key in one scope, keeping every other entry. `value: None` removes the
/// entry, so the next scope out applies again.
pub fn put(
    saved: &mut Map<String, Value>,
    key: &str,
    scope: Value,
    value: Option<Value>,
    device: &str,
    at: u64,
) -> Result<(), String> {
    if !valid_key(key) {
        return Err(format!(
            "{key} isn't a preference key such as region.hour_cycle"
        ));
    }
    if let Some(v) = &value
        && serde_json::to_string(v).map_err(|e| e.to_string())?.len() > MAX_VALUE
    {
        return Err(format!("{key}'s value is over {MAX_VALUE} bytes"));
    }
    let mut list = entries(saved);
    list.retain(|e| {
        !(e.get("key").and_then(Value::as_str) == Some(key) && e.get("scope") == Some(&scope))
    });
    if let Some(value) = value {
        list.push(json!({"key": key, "scope": scope, "value": value, "device": device, "at": at}));
    }
    saved.insert("prefs".to_owned(), Value::Array(list));
    Ok(())
}

fn file() -> Result<std::path::PathBuf, String> {
    Ok(crate::settings::data_dir()
        .ok_or("no home folder")?
        .join("settings.json"))
}

/// The saved settings. A file that doesn't parse is an error, never an empty list, so `set` and
/// `choose` can't save over it.
fn read() -> Result<Map<String, Value>, String> {
    crate::settings::read_map(&file()?)
}

/// The list, with the context this device reads it in.
pub fn load() -> Result<Value, String> {
    let profile = crate::profile::current();
    Ok(json!({
        "entries": entries(&read()?),
        "device": profile.device,
    }))
}

/// The saved entries, for the service's own reading (Settings → Notifications).
pub fn current() -> Vec<Value> {
    read().map(|s| entries(&s)).unwrap_or_default()
}

/// Who reads a preference: a device, a surface and the open workspace's class, as in
/// `app/src/lib/prefs.ts`.
#[derive(Debug, Clone)]
pub struct Reader {
    pub device: String,
    pub surface: &'static str,
    pub class: Option<String>,
}

impl Reader {
    /// The tray service on this device, with the class of the workspace it has open.
    pub fn service(device: String) -> Reader {
        Reader {
            device,
            surface: "tray",
            class: crate::workspaces::open_class(),
        }
    }
}

/// The value `who` sees for `key`, the same pick the app makes (`resolve` in
/// `app/src/lib/prefs.ts`): this device's own entry, then the surface's, the class's, then
/// everywhere's. `None`: nothing is set, so the default applies.
pub fn resolve<'a>(list: &'a [Value], key: &str, who: &Reader) -> Option<&'a Value> {
    let mine: Vec<&Value> = list
        .iter()
        .filter(|e| e.get("key").and_then(Value::as_str) == Some(key))
        .collect();
    for kind in ["device", "surface", "class", "everywhere"] {
        let id = match kind {
            "device" => Some(who.device.as_str()),
            "surface" => Some(who.surface),
            "class" => who.class.as_deref(),
            _ => None,
        };
        let hit = mine.iter().find(|e| {
            let scope = &e["scope"];
            scope["kind"].as_str() == Some(kind)
                && (kind == "everywhere" || (id.is_some() && scope["id"].as_str() == id))
        });
        if let Some(e) = hit {
            return e.get("value");
        }
    }
    None
}

/// Writes a file through a temporary one, so a crash never leaves half a file.
pub(crate) fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn save(saved: &Map<String, Value>) -> Result<(), String> {
    write_atomic(
        &file()?,
        &serde_json::to_string_pretty(saved).map_err(|e| e.to_string())?,
    )
}

/// Sets one entry, then keeps the workspace's backup current when the person keeps one.
pub fn set(
    key: &str,
    scope_v: Option<&Value>,
    value: Option<Value>,
    root: Option<&Path>,
) -> Result<Value, String> {
    let scope = scope(scope_v)?;
    let mut saved = read()?;
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    put(
        &mut saved,
        key,
        scope,
        value,
        &crate::profile::current().device,
        at,
    )?;
    save(&saved)?;
    if let Some(root) = root {
        sync_started(root)?;
    }
    load()
}

// ---- The backup in the workspace (D149, Sean 2026-10-27) ----
//
// Preferences sync through the app's own sync. A person may also keep a backup of them in the
// workspace, so a workspace imported from an old account still brings its preferences back. The
// backup is written the same way every time: entries sorted, one layout, no clock of its own, so
// an unchanged list leaves the file byte for byte as it was and git sees no change.

/// Where the backup lives in a workspace. Identifiers carry `sy`, never the app's name (D37).
pub const BACKUP: &str = ".sy/preferences.json";

/// The key that turns the backup on.
pub const BACKUP_KEY: &str = "backup.workspace";

fn sort_key(e: &Value) -> (String, String, String) {
    let s = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or("").to_owned();
    (
        s(e.get("key")),
        s(e.get("scope").and_then(|x| x.get("kind"))),
        s(e.get("scope").and_then(|x| x.get("id"))),
    )
}

/// The backup's exact text for a list: the same list always gives the same bytes.
pub fn canonical(list: &[Value]) -> String {
    let mut sorted = list.to_vec();
    sorted.sort_by_key(sort_key);
    let doc = json!({"format": 1, "entries": sorted});
    // serde_json keeps map keys sorted (no preserve_order feature), so nested values are stable too.
    serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n"
}

/// Whether the person keeps a backup: an entry for the key, set to true, in any scope.
pub fn backup_on(list: &[Value]) -> bool {
    list.iter().any(|e| {
        e.get("key").and_then(Value::as_str) == Some(BACKUP_KEY)
            && e.get("value") == Some(&Value::Bool(true))
    })
}

/// Writes the backup only when its text would change. True when it wrote.
pub fn write_backup(root: &Path, list: &[Value]) -> Result<bool, String> {
    let path = root.join(BACKUP);
    let text = canonical(list);
    if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
        return Ok(false);
    }
    write_atomic(&path, &text)?;
    Ok(true)
}

/// Run when a sync starts (and, until the app's own sync exists, when the app opens and after each
/// change): refreshes the backup if the person keeps one. Idempotent.
pub fn sync_started(root: &Path) -> Result<bool, String> {
    let list = entries(&read()?);
    if backup_on(&list) {
        write_backup(root, &list)
    } else {
        Ok(false)
    }
}

/// The entries a workspace's backup holds, if it has one.
pub fn backup_entries(root: &Path) -> Option<Vec<Value>> {
    let text = std::fs::read_to_string(root.join(BACKUP)).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let list = v.get("entries").and_then(Value::as_array)?;
    // A backup from before workspaces had a class still names personas.
    let classes = sy_access::daemon::data_dir()
        .map(|a| crate::workspaces::identity_classes(&a, root))
        .unwrap_or_default();
    Some(by_class(list, &classes))
}

/// The backup's entries this app lacks (no entry for that key and scope) and those it holds
/// differently, compared by key, scope and value only.
pub fn differences(app: &[Value], backup: &[Value]) -> (Vec<Value>, Vec<Value>) {
    let same_place =
        |a: &Value, b: &Value| a.get("key") == b.get("key") && a.get("scope") == b.get("scope");
    let mut missing = Vec::new();
    let mut changed = Vec::new();
    for b in backup {
        match app.iter().find(|a| same_place(a, b)) {
            None => missing.push(b.clone()),
            Some(a) if a.get("value") != b.get("value") => changed.push(b.clone()),
            Some(_) => {}
        }
    }
    (missing, changed)
}

/// Which source the person chose for a workspace, remembered per workspace path.
fn chosen(saved: &Map<String, Value>, root: &Path) -> Option<String> {
    saved
        .get("prefs_sources")
        .and_then(|m| m.get(root.to_string_lossy().as_ref()))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// What the app shows about this workspace's backup, and whether to ask which source to use: the
/// backup holds preferences this app doesn't have, and the person hasn't chosen yet.
pub fn status(root: &Path) -> Result<Value, String> {
    let saved = read()?;
    let app = entries(&saved);
    let backup = backup_entries(root);
    let (missing, changed) = backup
        .as_deref()
        .map(|b| differences(&app, b))
        .unwrap_or_default();
    let choice = chosen(&saved, root);
    let current = backup.as_deref().map(canonical) == Some(canonical(&app));
    Ok(json!({
        "path": BACKUP,
        "on": backup_on(&app),
        "exists": backup.is_some(),
        "count": backup.as_ref().map_or(0, Vec::len),
        "current": current,
        "missing": missing,
        "changed": changed,
        "choice": choice,
        "ask": backup.is_some() && choice.is_none() && !(missing.is_empty() && changed.is_empty()),
    }))
}

/// Applies a choice of source to a list: `workspace` takes the backup whole, `combine` adds what
/// the app lacks and keeps the app's own values, `app` keeps the app's list, and `pick` takes from
/// the backup only the settings named in `take` (each `{key, scope}`), one by one, and keeps the
/// app's for the rest (Sean, 2026-11-21: choose setting by setting).
pub fn apply_choice(
    app: Vec<Value>,
    backup: &[Value],
    choice: &str,
    take: &[Value],
) -> Result<Vec<Value>, String> {
    let same_place =
        |a: &Value, b: &Value| a.get("key") == b.get("key") && a.get("scope") == b.get("scope");
    match choice {
        "workspace" => Ok(backup.to_vec()),
        "combine" => {
            let (missing, _) = differences(&app, backup);
            Ok(app.into_iter().chain(missing).collect())
        }
        "app" => Ok(app),
        "pick" => {
            let mut out = app;
            for t in take {
                let b = backup.iter().find(|b| same_place(b, t)).ok_or_else(|| {
                    format!(
                        "{} isn't among the workspace's preferences",
                        t.get("key").and_then(Value::as_str).unwrap_or("a setting")
                    )
                })?;
                match out.iter_mut().find(|a| same_place(a, b)) {
                    Some(a) => *a = b.clone(),
                    None => out.push(b.clone()),
                }
            }
            Ok(out)
        }
        other => Err(format!(
            "{other} isn't a source: use workspace, combine, app or pick"
        )),
    }
}

/// The person's choice for this workspace: applied, remembered, and the backup refreshed to match.
/// `take` names the settings a `pick` takes from the workspace.
pub fn choose(root: &Path, choice: &str, take: &[Value]) -> Result<Value, String> {
    let mut saved = read()?;
    let backup = backup_entries(root).unwrap_or_default();
    let list = apply_choice(entries(&saved), &backup, choice, take)?;
    saved.insert("prefs".to_owned(), Value::Array(list));
    let mut sources = saved
        .get("prefs_sources")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    sources.insert(root.to_string_lossy().into_owned(), json!(choice));
    saved.insert("prefs_sources".to_owned(), Value::Object(sources));
    save(&saved)?;
    sync_started(root)?;
    status(root)
}

/// Writes the backup now (the "Back up now" button), whether or not it's kept on.
pub fn backup_now(root: &Path) -> Result<Value, String> {
    let written = write_backup(root, &entries(&read()?))?;
    let mut s = status(root)?;
    s["written"] = json!(written);
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_dotted_lowercase_words() {
        assert!(valid_key("region.hour_cycle"));
        assert!(valid_key("appearance.theme"));
        assert!(!valid_key("theme"));
        assert!(!valid_key("Region.x"));
        assert!(!valid_key("region..x"));
        assert!(!valid_key("region.x-y"));
    }

    #[test]
    fn a_scope_is_checked_and_everywhere_drops_its_id() {
        assert_eq!(
            scope(Some(&json!({"kind": "everywhere", "id": "x"}))).unwrap(),
            json!({"kind": "everywhere"})
        );
        assert_eq!(
            scope(Some(&json!({"kind": "device", "id": "laptop"}))).unwrap(),
            json!({"kind": "device", "id": "laptop"})
        );
        assert!(scope(Some(&json!({"kind": "device"}))).is_err());
        assert!(scope(Some(&json!({"kind": "planet", "id": "x"}))).is_err());
        assert!(scope(None).is_err());
    }

    #[test]
    fn one_entry_per_key_and_scope_and_null_clears_it() {
        let mut saved = Map::new();
        let everywhere = json!({"kind": "everywhere"});
        let laptop = json!({"kind": "device", "id": "laptop"});
        put(
            &mut saved,
            "region.language",
            everywhere.clone(),
            Some(json!("en-US")),
            "laptop",
            1,
        )
        .unwrap();
        put(
            &mut saved,
            "region.language",
            laptop.clone(),
            Some(json!("de-DE")),
            "laptop",
            2,
        )
        .unwrap();
        put(
            &mut saved,
            "region.language",
            everywhere.clone(),
            Some(json!("en-GB")),
            "desk",
            3,
        )
        .unwrap();
        let list = entries(&saved);
        assert_eq!(list.len(), 2);
        assert_eq!(list[1]["value"], json!("en-GB"));
        assert_eq!(list[1]["device"], json!("desk"));
        put(&mut saved, "region.language", laptop, None, "laptop", 4).unwrap();
        assert_eq!(entries(&saved).len(), 1);
    }

    #[test]
    fn other_settings_are_kept() {
        let mut saved = Map::new();
        saved.insert("workspace".into(), json!("/w"));
        put(
            &mut saved,
            "appearance.theme",
            json!({"kind": "everywhere"}),
            Some(json!("dark")),
            "d",
            1,
        )
        .unwrap();
        assert_eq!(saved["workspace"], json!("/w"));
    }

    #[test]
    fn a_huge_value_is_refused() {
        let mut saved = Map::new();
        let big = json!("x".repeat(MAX_VALUE + 1));
        assert!(
            put(
                &mut saved,
                "notes.big",
                json!({"kind": "everywhere"}),
                Some(big),
                "d",
                1
            )
            .is_err()
        );
    }

    fn entry(key: &str, kind: &str, value: Value) -> Value {
        let scope = if kind == "everywhere" {
            json!({"kind": "everywhere"})
        } else {
            json!({"kind": kind, "id": "x"})
        };
        json!({"key": key, "scope": scope, "value": value, "device": "d", "at": 1})
    }

    #[test]
    fn the_backup_text_is_the_same_whatever_the_order() {
        let a = entry("region.language", "everywhere", json!("de-DE"));
        let b = entry("appearance.theme", "device", json!("dark"));
        assert_eq!(canonical(&[a.clone(), b.clone()]), canonical(&[b, a]));
    }

    #[test]
    fn an_unchanged_list_leaves_the_backup_untouched() {
        let root = std::env::temp_dir().join(format!("sy-prefs-backup-{}", std::process::id()));
        let list = vec![entry("appearance.theme", "everywhere", json!("dark"))];
        assert!(write_backup(&root, &list).unwrap());
        assert!(!write_backup(&root, &list).unwrap(), "same list, no write");
        assert_eq!(backup_entries(&root).unwrap().len(), 1);
        let changed = vec![entry("appearance.theme", "everywhere", json!("light"))];
        assert!(write_backup(&root, &changed).unwrap());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn differences_name_what_the_app_lacks_and_what_it_holds_differently() {
        let app = vec![entry("appearance.theme", "everywhere", json!("light"))];
        let backup = vec![
            entry("appearance.theme", "everywhere", json!("dark")),
            entry("region.language", "everywhere", json!("de-DE")),
        ];
        let (missing, changed) = differences(&app, &backup);
        assert_eq!(missing.len(), 1);
        assert_eq!(changed.len(), 1);
    }

    #[test]
    fn each_source_applies_as_named() {
        let app = vec![entry("appearance.theme", "everywhere", json!("light"))];
        let backup = vec![
            entry("appearance.theme", "everywhere", json!("dark")),
            entry("region.language", "everywhere", json!("de-DE")),
        ];
        assert_eq!(
            apply_choice(app.clone(), &backup, "workspace", &[]).unwrap(),
            backup
        );
        let combined = apply_choice(app.clone(), &backup, "combine", &[]).unwrap();
        assert_eq!(combined.len(), 2);
        assert_eq!(
            combined[0]["value"],
            json!("light"),
            "the app's own value stays"
        );
        assert_eq!(apply_choice(app.clone(), &backup, "app", &[]).unwrap(), app);
        assert!(apply_choice(app, &backup, "other", &[]).is_err());
    }

    #[test]
    fn a_pick_takes_only_the_named_settings() {
        let app = vec![
            entry("appearance.theme", "everywhere", json!("light")),
            entry("region.language", "everywhere", json!("en-US")),
        ];
        let backup = vec![
            entry("appearance.theme", "everywhere", json!("dark")),
            entry("region.language", "everywhere", json!("de-DE")),
            entry("notify.sync", "everywhere", json!(true)),
        ];
        let take = [
            json!({"key": "appearance.theme", "scope": {"kind": "everywhere"}}),
            json!({"key": "notify.sync", "scope": {"kind": "everywhere"}}),
        ];
        let picked = apply_choice(app.clone(), &backup, "pick", &take).unwrap();
        let value = |k: &str| picked.iter().find(|e| e["key"] == k).unwrap()["value"].clone();
        assert_eq!(value("appearance.theme"), json!("dark"), "taken");
        assert_eq!(
            value("region.language"),
            json!("en-US"),
            "kept: English stays"
        );
        assert_eq!(value("notify.sync"), json!(true), "added");
        assert_eq!(picked.len(), 3);
        // Nothing named keeps the app's list; a setting the workspace doesn't have is refused.
        assert_eq!(
            apply_choice(app.clone(), &backup, "pick", &[]).unwrap(),
            app
        );
        let stray = [json!({"key": "region.units", "scope": {"kind": "everywhere"}})];
        assert!(apply_choice(app, &backup, "pick", &stray).is_err());
    }

    #[test]
    fn the_backup_is_on_only_when_its_key_is_true() {
        assert!(!backup_on(&[entry(BACKUP_KEY, "everywhere", json!(false))]));
        assert!(backup_on(&[entry(BACKUP_KEY, "everywhere", json!(true))]));
    }

    #[test]
    fn a_personas_preferences_become_its_class_s() {
        let classes = json!({"pat": "personal", "acme-pat": "employer", "client-pat": "employer"});
        let classes = classes.as_object().unwrap();
        let at = |id: &str, value: Value, at: u64| json!({"key": "notify.sync", "scope": {"kind": "persona", "id": id}, "value": value, "at": at});
        let list = vec![
            entry("notify.sync", "everywhere", json!(true)),
            at("acme-pat", json!(false), 5),
            at("client-pat", json!(true), 9),
            at("someone-gone", json!(true), 9),
            json!({"key": "persona.focus", "scope": {"kind": "device", "id": "desk"}, "value": "acme-pat"}),
        ];
        let now = by_class(&list, classes);
        assert_eq!(now.len(), 2, "{now:?}");
        assert_eq!(now[1]["scope"], json!({"kind": "class", "id": "employer"}));
        assert_eq!(now[1]["value"], json!(true), "set last");
        assert_eq!(by_class(&now, classes), now, "again changes nothing");
        assert_eq!(focused(&list, "desk", classes).as_deref(), Some("employer"));
        assert_eq!(focused(&list, "laptop", classes), None);
        assert!(scope(Some(&json!({"kind": "persona", "id": "pat"}))).is_err());
    }

    #[test]
    fn the_service_picks_the_most_specific_entry_as_the_app_does() {
        let scoped = |kind: &str, id: &str, value: Value| json!({"key": "notify.approvals", "scope": {"kind": kind, "id": id}, "value": value});
        let list = vec![
            entry("notify.approvals", "everywhere", json!(true)),
            scoped("class", "employer", json!(false)),
        ];
        let reader = |device: &str, class: &str| Reader {
            device: device.to_owned(),
            surface: "tray",
            class: Some(class.to_owned()),
        };
        let desk = reader("desk", "employer");
        assert_eq!(
            resolve(&list, "notify.approvals", &desk),
            Some(&json!(false))
        );
        let laptop = reader("laptop", "personal");
        assert_eq!(
            resolve(&list, "notify.approvals", &laptop),
            Some(&json!(true))
        );
        let mut mine = list.clone();
        mine.push(scoped("device", "desk", json!(true)));
        mine.push(scoped("surface", "tray", json!(false)));
        assert_eq!(
            resolve(&mine, "notify.approvals", &desk),
            Some(&json!(true)),
            "the device's own choice wins"
        );
        assert_eq!(resolve(&list, "notify.sync", &desk), None);
    }
}
