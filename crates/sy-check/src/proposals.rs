//! Every write arrives as a proposal with review context and an evaluator record (Stage L item
//! L1.5, exit test X3).
//!
//! These checks read a saved proposal, and the change ledger after it is applied. They say what
//! is missing in plain words; they never judge whether a change helped (that is the evaluator's).
//!
//! - [`missing`]: what a waiting proposal lacks: its review context (plan 12) or its evaluator
//!   record (plan 16), or a record the change ledger would refuse.
//! - [`ledger_row`]: the change-ledger row an applied proposal wrote: there, once, read by the
//!   `change-effect` schema, and naming where the change came from (`origin`).

use serde_json::Value;
use sy_model::schema::Schemas;
use sy_write::store::{ORIGINS, Saved};

/// What a saved proposal lacks to count as a reviewed write: none when it has everything.
pub fn missing(saved: &Saved) -> Vec<String> {
    let mut out = Vec::new();
    match &saved.review {
        None => out.push("it carries no review context".to_owned()),
        Some(r) if r.reason.trim().is_empty() => {
            out.push("its review context gives no reason".to_owned());
        }
        Some(_) => {}
    }
    match &saved.record {
        None => out.push("it carries no evaluator record".to_owned()),
        Some(r) => {
            if let Err(e) = sy_write::ledger::check_record(r) {
                out.push(e);
            }
        }
    }
    out
}

/// The change-ledger row an applied proposal wrote, from the ledger's text: the one row with its
/// record's `ledger_id`, read by the schema, with an origin.
pub fn ledger_row(saved: &Saved, ledger: &str, schemas: &Schemas) -> Result<Value, String> {
    let id = saved
        .record
        .as_ref()
        .and_then(|r| r.ledger_id.as_deref())
        .ok_or_else(|| format!("{} names no ledger row", saved.id))?;
    let rows: Vec<Value> = ledger
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["kind"] == "change" && v["id"] == id)
        .collect();
    let [row] = rows.as_slice() else {
        return Err(format!(
            "the ledger has {} change rows with id {id}, not one",
            rows.len()
        ));
    };
    schemas
        .validate("change-effect", row)
        .map_err(|e| format!("the schema refuses row {id}: {}", e.join("; ")))?;
    match row["origin"].as_str() {
        Some(o) if ORIGINS.contains(&o) => Ok(row.clone()),
        other => Err(format!("row {id} has no origin ({other:?})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sy_write::store::{Meta, Record, Review, Store};
    use sy_write::{Change, Proposal};

    fn record() -> Record {
        Record {
            origin: "adopt".into(),
            class: "other".into(),
            guess: "The updated copy works where the old one did.".into(),
            test: json!({"type": "none"}),
            window_days: 14,
            surface: "synapse".into(),
            family: "synapse".into(),
            device: "test".into(),
            fires: None,
            window_sessions: None,
            baseline: None,
            note: None,
            ledger_id: None,
            ledger_ts: None,
        }
    }

    #[test]
    fn a_bare_proposal_lacks_both_and_a_full_one_nothing() {
        let data = tempfile::tempdir().unwrap();
        let ws = tempfile::tempdir().unwrap();
        let store = Store::at(data.path());
        let p = Proposal {
            title: "Add a".into(),
            why: "w".into(),
            changes: vec![Change::new("a.md", vec![], b"a\n".to_vec())],
        };
        let bare = store.save(&p, "now").unwrap();
        assert_eq!(missing(&bare).len(), 2, "{:?}", missing(&bare));
        let meta = Meta {
            review: Some(Review {
                needed: false,
                reason: "a new file nothing points at yet".into(),
                parts: json!([]),
            }),
            record: Some(record()),
            ..Meta::default()
        };
        let mut full = store.save_with(&p, "now", &meta).unwrap();
        assert!(missing(&full).is_empty(), "{:?}", missing(&full));

        let schemas = Schemas::load().unwrap();
        assert!(ledger_row(&full, "", &schemas).is_err(), "not applied yet");
        sy_write::ledger::apply(
            ws.path(),
            &mut full,
            std::time::Duration::ZERO,
            "2026-11-16T10:00:00Z",
        )
        .unwrap();
        let text = std::fs::read_to_string(ws.path().join(sy_write::ledger::LEDGER)).unwrap();
        let row = ledger_row(&full, &text, &schemas).unwrap();
        assert_eq!(row["origin"], "adopt");
        assert!(ledger_row(&full, &format!("{text}{text}"), &schemas).is_err());
    }
}
