//! Preferences with a scope (D149): one list of settings for every device, persona and surface.
//!
//! Each entry says what it sets (`key`), where it applies (`scope`) and its value. A device reads
//! the whole list and picks, for each key, the most specific entry that matches it: this device,
//! then this kind of surface (the desktop app, the tray, the CLI), then the persona in focus, then
//! everywhere. So the list can travel between devices unchanged and each one still knows which
//! settings are its own. The app does that picking (`app/src/lib/prefs.ts`); the service only
//! keeps the list.
//!
//! The list lives under `prefs` in `settings.json`, beside the app's other settings. Where it
//! syncs from is D149's open part; the entries already carry what a synced copy needs (the device
//! that wrote each one, and when).

use serde_json::{Map, Value, json};

/// The scopes an entry can have. `everywhere` has no id; the others name the persona, device or
/// surface they apply to.
const KINDS: [&str; 4] = ["everywhere", "persona", "device", "surface"];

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

fn read() -> Result<Map<String, Value>, String> {
    Ok(std::fs::read_to_string(file()?)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default())
}

/// The list, with the context this device reads it in.
pub fn load() -> Result<Value, String> {
    let profile = crate::profile::current();
    Ok(json!({
        "entries": entries(&read()?),
        "device": profile.device,
    }))
}

/// Writes one change through a temporary file, so a crash never leaves half a file.
pub fn set(key: &str, scope_v: Option<&Value>, value: Option<Value>) -> Result<Value, String> {
    let scope = scope(scope_v)?;
    let path = file()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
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
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    load()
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
}
