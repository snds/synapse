//! Pause (tray design, board TrayMore, approved 2026-11-28): "Pause for 1 hour" in the tray's More
//! menu holds the background work (scheduled checks, upkeep's passes, notifications) until a set
//! time. A pause always ends by itself; while it lasts the tray says when, and one button resumes.
//! What a person asks for directly still runs.

use chrono::{DateTime, Duration, Utc};

/// The key in `settings.json`: when the pause ends, as RFC 3339.
const KEY: &str = "paused_until";
/// The longest pause: it always ends by itself, the same day.
pub const MAX_MINUTES: i64 = 8 * 60;
/// How often a held job looks again.
pub const RECHECK: std::time::Duration = std::time::Duration::from_secs(60);

/// When the pause ends, if one is set and still running at `now`.
pub fn until_at(saved: Option<&str>, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let until = DateTime::parse_from_rfc3339(saved?)
        .ok()?
        .with_timezone(&Utc);
    (until > now).then_some(until)
}

fn saved() -> Option<String> {
    let dir = crate::settings::data_dir()?;
    let text = std::fs::read_to_string(dir.join("settings.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value.get(KEY)?.as_str().map(str::to_owned)
}

/// When the pause ends, if paused now.
pub fn until() -> Option<DateTime<Utc>> {
    until_at(saved().as_deref(), Utc::now())
}

/// Whether background work waits right now.
pub fn active() -> bool {
    until().is_some()
}

/// Pauses for `minutes` (1 to [`MAX_MINUTES`]) from now; returns when it ends.
pub fn pause(minutes: i64) -> Result<DateTime<Utc>, String> {
    let until = Utc::now() + Duration::minutes(minutes.clamp(1, MAX_MINUTES));
    crate::settings::set(KEY, Some(&until.to_rfc3339()))?;
    Ok(until)
}

/// Ends the pause now.
pub fn resume() -> Result<(), String> {
    crate::settings::set(KEY, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_ends_by_itself() {
        let now = Utc::now();
        let later = (now + Duration::minutes(30)).to_rfc3339();
        let earlier = (now - Duration::minutes(1)).to_rfc3339();
        assert!(until_at(Some(&later), now).is_some());
        assert_eq!(until_at(Some(&earlier), now), None);
        assert_eq!(until_at(None, now), None);
        assert_eq!(until_at(Some("soon"), now), None);
    }
}
