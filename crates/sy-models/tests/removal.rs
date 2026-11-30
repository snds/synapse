//! What removing the helper model leaves behind. It never removes itself (D5, 2026-11-28).

use chrono::{TimeZone, Utc};
use sy_models::{ModelRecord, ModelSpec, Models, RemovalReason, Status};

fn ready(last_used: Option<chrono::DateTime<Utc>>) -> ModelRecord {
    ModelRecord {
        status: Status::Ready,
        bytes: 3,
        downloaded_at: Some(Utc.with_ymd_and_hms(2026, 11, 1, 9, 0, 0).unwrap()),
        last_used,
        ..ModelRecord::default()
    }
}

fn day(d: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, d, 9, 0, 0).unwrap()
}

#[test]
fn remove_deletes_the_files_and_records_why() {
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let spec = ModelSpec {
        file_name: "model.gguf".into(),
        ..sy_models::writer()
    };
    std::fs::create_dir_all(models.dir()).unwrap();
    std::fs::write(models.file_path(&spec), b"abc").unwrap();
    std::fs::write(models.partial_path(&spec), b"a").unwrap();
    let mut state = models.load_state().unwrap();
    state.models.insert(spec.id.clone(), ready(Some(day(1))));
    models.save_state(&state).unwrap();

    let removal = models
        .remove(&spec, RemovalReason::ByPerson, day(20))
        .unwrap();
    assert!(!models.file_path(&spec).exists());
    assert!(!models.partial_path(&spec).exists());

    let rec = models.record(&spec.id).unwrap();
    assert_eq!(rec.status, Status::Absent);
    assert_eq!(rec.bytes, 0);
    assert_eq!(rec.removed, Some(removal.clone()));
    assert_eq!(removal.reason, RemovalReason::ByPerson);
    assert!(removal.reason.notice().contains("download it again"));
    // A record from before D5 still reads, with its own notice.
    assert!(RemovalReason::Unused.notice().contains("30 days"));

    // Removing again is fine: nothing left to delete.
    models
        .remove(&spec, RemovalReason::ByPerson, day(21))
        .unwrap();
}

#[test]
fn mark_used_records_when_it_was_last_used() {
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let mut state = models.load_state().unwrap();
    state.models.insert("writer".into(), ready(Some(day(1))));
    models.save_state(&state).unwrap();

    models.mark_used("writer", day(25)).unwrap();
    let rec = models.record("writer").unwrap();
    assert_eq!(rec.last_used, Some(day(25)));
    // Kept however long it goes unused: nothing here removes it.
    assert_eq!(rec.status, Status::Ready);
}
