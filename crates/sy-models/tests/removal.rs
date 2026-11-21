//! When the writing model removes itself, and what removing it leaves behind.

use chrono::{Duration, TimeZone, Utc};
use sy_models::{
    ModelRecord, ModelSpec, Models, RemovalReason, Status, UNUSED_DAYS, should_remove,
};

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
fn removed_once_the_interview_is_done_and_an_agent_app_ran_a_session() {
    let rec = ready(Some(day(20)));
    assert_eq!(
        should_remove(&rec, day(20), true, true),
        Some(RemovalReason::AgentTookOver)
    );
}

#[test]
fn kept_while_only_one_of_the_two_has_happened() {
    let rec = ready(Some(day(20)));
    assert_eq!(should_remove(&rec, day(20), true, false), None);
    assert_eq!(should_remove(&rec, day(20), false, true), None);
}

#[test]
fn removed_after_thirty_days_unused() {
    let used = day(2);
    let rec = ready(Some(used));
    let almost = used + Duration::days(UNUSED_DAYS) - Duration::seconds(1);
    assert_eq!(should_remove(&rec, almost, false, false), None);
    assert_eq!(
        should_remove(&rec, used + Duration::days(UNUSED_DAYS), false, false),
        Some(RemovalReason::Unused)
    );
}

#[test]
fn never_used_counts_from_the_download() {
    let rec = ready(None);
    let downloaded = rec.downloaded_at.unwrap();
    assert_eq!(
        should_remove(&rec, downloaded + Duration::days(29), false, false),
        None
    );
    assert_eq!(
        should_remove(&rec, downloaded + Duration::days(30), false, false),
        Some(RemovalReason::Unused)
    );
}

#[test]
fn only_a_ready_model_is_removed() {
    for status in [Status::Absent, Status::Downloading, Status::Failed] {
        let rec = ModelRecord {
            status,
            ..ready(Some(day(1)))
        };
        assert_eq!(
            should_remove(&rec, day(30) + Duration::days(60), true, true),
            None
        );
    }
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
        .remove(&spec, RemovalReason::Unused, day(20))
        .unwrap();
    assert!(!models.file_path(&spec).exists());
    assert!(!models.partial_path(&spec).exists());

    let rec = models.record(&spec.id).unwrap();
    assert_eq!(rec.status, Status::Absent);
    assert_eq!(rec.bytes, 0);
    assert_eq!(rec.removed, Some(removal.clone()));
    assert_eq!(removal.reason, RemovalReason::Unused);
    assert!(removal.reason.notice().contains("30 days"));
    assert!(
        RemovalReason::AgentTookOver
            .notice()
            .contains("download it again")
    );

    // Removing again is fine: nothing left to delete.
    models
        .remove(&spec, RemovalReason::ByPerson, day(21))
        .unwrap();
}

#[test]
fn mark_used_restarts_the_thirty_days() {
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let mut state = models.load_state().unwrap();
    state.models.insert("writer".into(), ready(Some(day(1))));
    models.save_state(&state).unwrap();

    models.mark_used("writer", day(25)).unwrap();
    let rec = models.record("writer").unwrap();
    assert_eq!(rec.last_used, Some(day(25)));
    assert_eq!(
        should_remove(&rec, day(25) + Duration::days(29), false, false),
        None
    );
}
