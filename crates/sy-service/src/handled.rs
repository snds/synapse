//! "Handled N things today" (tray design G10, approved 2026-11-28): one quiet line in the tray for
//! what upkeep did on its own, so a person sees the app working without being asked anything.
//! Kept in `handled.json` in the data folder: today's count and the latest few, by the local day.

use std::path::Path;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

/// The file in the data folder.
pub const FILE: &str = "handled.json";
/// How many of today's things are kept by name.
const KEEP: usize = 20;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Day {
    /// The local day, `YYYY-MM-DD`.
    pub day: String,
    pub count: usize,
    /// The latest first: what was done, in a few words.
    pub items: Vec<String>,
}

fn day_of(now: DateTime<Local>) -> String {
    now.format("%Y-%m-%d").to_string()
}

fn load(dir: &Path) -> Day {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Today's things, as of `now`. Yesterday's count reads as none.
pub fn today(dir: &Path, now: DateTime<Local>) -> Day {
    let saved = load(dir);
    if saved.day == day_of(now) {
        saved
    } else {
        Day {
            day: day_of(now),
            ..Day::default()
        }
    }
}

/// Records things done on their own. A failed write only loses the line in the tray.
pub fn record(dir: &Path, what: &[String], now: DateTime<Local>) {
    if what.is_empty() {
        return;
    }
    let mut d = today(dir, now);
    d.count += what.len();
    for w in what {
        d.items.insert(0, w.clone());
    }
    d.items.truncate(KEEP);
    let Ok(json) = serde_json::to_vec_pretty(&d) else {
        return;
    };
    let tmp = dir.join(format!("{FILE}.tmp"));
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join(FILE));
    }
}

/// [`record`] in the app's data folder.
pub fn record_here(what: &[String]) {
    if let Some(dir) = crate::settings::data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        record(&dir, what, Local::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn counts_today_and_starts_again_tomorrow() {
        let dir = tempfile::tempdir().unwrap();
        let morning = Local.with_ymd_and_hms(2026, 11, 30, 7, 0, 0).unwrap();
        record(dir.path(), &["Placed tools in Cursor".into()], morning);
        record(dir.path(), &["A".into(), "B".into()], morning);
        let d = today(dir.path(), morning);
        assert_eq!(d.count, 3);
        assert_eq!(d.items[0], "B");
        let tomorrow = Local.with_ymd_and_hms(2026, 12, 1, 7, 0, 0).unwrap();
        assert_eq!(today(dir.path(), tomorrow).count, 0);
    }
}
