//! Settings › Helper model and the tray's helper row (tray design G6, D2 and D5, approved
//! 2026-11-28).
//!
//! The helper is the small model on this computer that the background jobs use when wording or
//! judgment makes a result better. It stays until the person removes it. When it hasn't run for a
//! day, one quiet row says so with Repair; nothing else ever nags about it. Jobs keep working
//! without it: mechanical first, then the helper, then an agent only with an estimate and an OK.

use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use sy_models::{ModelRecord, ModelSpec, Models, RemovalReason, Status};

/// How long the helper may go without running before the one notice shows.
pub const DOWN_AFTER_HOURS: i64 = 24;

/// Only one download at a time.
static DOWNLOADING: AtomicBool = AtomicBool::new(false);

/// Ready, but not run for a day. A helper that has never run yet isn't down: nothing has asked it.
pub fn down(rec: &ModelRecord, now: DateTime<Utc>) -> bool {
    rec.status == Status::Ready
        && rec
            .last_used
            .is_some_and(|t| now - t > Duration::hours(DOWN_AFTER_HOURS))
}

/// What Settings and the tray show. `fits`: this computer has the memory and disk for it.
/// `available`: this build can fetch it (its file is published and checked). `shared`: Warpcore is
/// on this computer too, and uses the same one (D2).
pub fn view(
    rec: &ModelRecord,
    spec: &ModelSpec,
    fits: bool,
    shared: bool,
    now: DateTime<Utc>,
) -> Value {
    json!({
        "status": rec.status,
        "bytes": rec.bytes,
        "size": spec.size,
        "available": spec.is_pinned(),
        "fits": fits,
        "shared": shared,
        "last_used": rec.last_used,
        "error": rec.error,
        "removed": rec.removed.as_ref().map(|r| r.reason.notice()),
        "down": down(rec, now),
    })
}

fn models() -> Result<Models, String> {
    Models::open_default().ok_or_else(|| "no home folder".to_owned())
}

/// The helper on this computer, now.
pub fn current() -> Result<Value, String> {
    let models = models()?;
    let spec = sy_models::writer();
    let rec = models.record(&spec.id).map_err(|e| e.to_string())?;
    let fits = sy_models::Resources::read(models.dir()).offer_writer(&spec);
    let shared = crate::connected::current().here;
    Ok(view(&rec, &spec, fits, shared, Utc::now()))
}

/// Starts the download (or Repair) in the background; Settings asks again to see it move. A
/// download already running is left to finish.
pub fn download() -> Result<Value, String> {
    let models = models()?;
    let spec = sy_models::writer();
    if !spec.is_pinned() {
        return Err("This version can't download the helper yet. It comes with an update.".into());
    }
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return current();
    }
    std::thread::spawn(move || {
        if let Err(e) = models.download(&spec, &mut |_| std::ops::ControlFlow::Continue(())) {
            eprintln!("helper model: download stopped: {e:?}");
        }
        DOWNLOADING.store(false, Ordering::SeqCst);
    });
    current()
}

/// Removes the helper because the person asked to. Jobs fall back to plain wording.
pub fn remove() -> Result<Value, String> {
    let models = models()?;
    models
        .remove(&sy_models::writer(), RemovalReason::ByPerson, Utc::now())
        .map_err(|e| e.to_string())?;
    current()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(last_used: Option<DateTime<Utc>>) -> ModelRecord {
        ModelRecord {
            status: Status::Ready,
            bytes: 10,
            last_used,
            ..ModelRecord::default()
        }
    }

    #[test]
    fn down_only_when_ready_and_idle_past_a_day() {
        let now = Utc::now();
        assert!(!down(&ready(None), now));
        assert!(!down(&ready(Some(now - Duration::hours(23))), now));
        assert!(down(&ready(Some(now - Duration::hours(25))), now));
        let absent = ModelRecord {
            last_used: Some(now - Duration::days(9)),
            ..ModelRecord::default()
        };
        assert!(!down(&absent, now));
    }

    #[test]
    fn the_view_says_what_settings_needs() {
        let now = Utc::now();
        let spec = sy_models::writer();
        let v = view(
            &ready(Some(now - Duration::days(2))),
            &spec,
            true,
            true,
            now,
        );
        assert_eq!(v["status"], "ready");
        assert_eq!(v["down"], true);
        assert_eq!(v["shared"], true);
        assert_eq!(v["available"], spec.is_pinned());
        assert_eq!(v["size"], spec.size);
    }
}
