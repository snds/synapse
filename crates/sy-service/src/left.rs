//! "Leave it for now" in Checks (Sean's design decision 2, option A, 2027-01-01): a problem the
//! person puts aside until a date they pick. It stays out of Checks' list and its counts until
//! that day, then comes back by itself. Kept in `left.json` in the data folder, per workspace, by
//! each issue's id, so a new problem of the same check still shows.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::NaiveDate;

/// The file in the data folder.
pub const FILE: &str = "left.json";

/// Issue ids and the day each comes back (`YYYY-MM-DD`).
pub type Left = BTreeMap<String, String>;

/// Every workspace's, by its folder.
type All = BTreeMap<String, Left>;

fn load(dir: &Path) -> Result<All, String> {
    match std::fs::read(dir.join(FILE)) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{FILE} doesn't read: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(All::new()),
        Err(e) => Err(format!("{FILE}: {e}")),
    }
}

/// Dates written this way sort as text. Anything that isn't a date counts as past.
fn drop_past(left: &mut Left, today: NaiveDate) {
    left.retain(|_, until| until.parse::<NaiveDate>().is_ok_and(|d| d > today));
}

/// What is put aside in `workspace` on `today`. A day that has come is no longer aside, and a file
/// that doesn't read puts nothing aside, so a problem is shown rather than lost.
pub fn now(dir: &Path, workspace: &str, today: NaiveDate) -> Left {
    let mut left = load(dir)
        .unwrap_or_default()
        .remove(workspace)
        .unwrap_or_default();
    drop_past(&mut left, today);
    left
}

/// [`now`] from the app's data folder, on the local day.
pub fn here(workspace: &str) -> Left {
    crate::settings::data_dir()
        .map(|d| now(&d, workspace, chrono::Local::now().date_naive()))
        .unwrap_or_default()
}

/// Puts `ids` aside until a day, or brings them back (`None`). Days that have come are dropped.
pub fn set(
    dir: &Path,
    workspace: &str,
    ids: &[String],
    until: Option<NaiveDate>,
    today: NaiveDate,
) -> Result<Left, String> {
    if ids.is_empty() {
        return Err("name at least one problem".to_owned());
    }
    if until.is_some_and(|d| d <= today) {
        return Err("pick a day after today".to_owned());
    }
    let mut all = load(dir)?;
    let left = all.entry(workspace.to_owned()).or_default();
    drop_past(left, today);
    for id in ids {
        match until {
            Some(d) => left.insert(id.clone(), d.to_string()),
            None => left.remove(id),
        };
    }
    let saved = left.clone();
    all.retain(|_, l| !l.is_empty());
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    let json = serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join(FILE)).map_err(|e| e.to_string())?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    fn ids(all: &[&str]) -> Vec<String> {
        all.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_problem_stays_aside_until_its_day_and_can_come_back_sooner() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let today = day("2027-01-01");
        set(
            d,
            "/a",
            &ids(&["x:1.md", "x:2.md"]),
            Some(day("2027-02-01")),
            today,
        )
        .unwrap();
        assert_eq!(now(d, "/a", today).len(), 2);
        assert!(now(d, "/b", today).is_empty(), "another workspace's own");
        assert_eq!(now(d, "/a", day("2027-01-31")).len(), 2);
        assert!(
            now(d, "/a", day("2027-02-01")).is_empty(),
            "back on its day"
        );
        let left = set(d, "/a", &ids(&["x:1.md"]), None, today).unwrap();
        assert_eq!(left.keys().collect::<Vec<_>>(), ["x:2.md"]);
    }

    #[test]
    fn a_past_day_and_an_unreadable_file_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let today = day("2027-01-01");
        assert!(set(d, "/a", &ids(&["x"]), Some(today), today).is_err());
        assert!(set(d, "/a", &[], Some(day("2027-02-01")), today).is_err());
        std::fs::write(d.join(FILE), "not json").unwrap();
        assert!(now(d, "/a", today).is_empty());
        // Never written over: what it held may still be wanted.
        assert!(set(d, "/a", &ids(&["x"]), Some(day("2027-02-01")), today).is_err());
    }
}
