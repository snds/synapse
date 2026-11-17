//! Validity dates (`validity.*`; Stage L item L7.4, plan 18 §5.5, D237).
//!
//! An item may state the first and last day it holds (`valid_from`, `valid_until`;
//! [`sy_model::validity`]). This check reads them from every typed file's frontmatter:
//!
//! - `validity.expired`: today is after the item's `valid_until`, and it is still live. It never
//!   deletes or moves anything. A person renews the date, or retires the item to the archive with
//!   `superseded_by`, so nothing is lost.
//! - `validity.range`: a date that isn't a real `YYYY-MM-DD` date, or a `valid_until` before the
//!   `valid_from`, so the item would never hold.
//!
//! Archived files and templates are skipped: an archived item is expected to have expired, and a
//! template holds placeholders.

use sy_model::validity::{Status, Validity};

use crate::{Issue, Severity, Snapshot, is_template};

fn archived(path: &str) -> bool {
    path.starts_with("_archive/") || path.contains("/_archive/")
}

/// The validity issues in `snap` on `today` (`YYYY-MM-DD`).
pub fn issues(snap: &Snapshot, today: &str) -> Vec<Issue> {
    let mut out = Vec::new();
    for f in &snap.files {
        if f.class != "typed"
            || archived(&f.path)
            || f.node_type.as_deref() == Some("archive")
            || is_template(f)
        {
            continue;
        }
        let Some(fm) = &f.frontmatter else { continue };
        match Validity::of(fm) {
            Ok(v) if v.status(today) == Status::Expired => out.push(Issue::one(
                "validity.expired",
                Severity::Medium,
                "stale",
                &f.path,
                format!(
                    "Its last valid day was {}, but it is still live.",
                    v.until.as_deref().unwrap_or_default()
                ),
                "Renew valid_until if it still holds. If not, retire it to the archive with superseded_by naming what replaced it.",
                "edit",
            )),
            Ok(_) => {}
            Err(why) => out.push(Issue::one(
                "validity.range",
                Severity::Medium,
                "frontmatter",
                &f.path,
                format!("Its validity dates don't read: {why}."),
                "Write both dates as YYYY-MM-DD, with valid_until on or after valid_from.",
                "edit",
            )),
        }
    }
    out
}

pub(crate) fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let today = chrono::Utc::now().date_naive().to_string();
    issues.extend(self::issues(snap, &today));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sy_index::FileRow;

    fn row(path: &str, fm: serde_json::Value) -> FileRow {
        FileRow {
            path: path.to_owned(),
            class: "typed".to_owned(),
            node_type: Some("decision".to_owned()),
            subtype: None,
            id: None,
            title: None,
            fm_status: Some("ok".to_owned()),
            fm_error: None,
            frontmatter: Some(fm),
            size: 10,
        }
    }

    fn snap(files: Vec<FileRow>) -> Snapshot {
        Snapshot {
            files,
            edges: Vec::new(),
            nested_repos: Vec::new(),
            root: std::path::PathBuf::from("/nowhere"),
            tracked: None,
            migrated: true,
        }
    }

    fn found(s: &Snapshot, today: &str) -> Vec<(String, String)> {
        issues(s, today)
            .into_iter()
            .map(|i| (i.check, i.nodes[0].clone()))
            .collect()
    }

    #[test]
    fn an_item_past_its_last_day_is_flagged_and_nothing_else() {
        let s = snap(vec![
            row("decisions/old.md", json!({"valid_until": "2026-10-31"})),
            row(
                "decisions/last-day.md",
                json!({"valid_until": "2026-11-16"}),
            ),
            row("decisions/later.md", json!({"valid_from": "2026-12-01"})),
            row("decisions/undated.md", json!({"title": "No dates"})),
            row(
                "skills/a/SKILL.md",
                json!({"name": "a", "metadata": {"valid_until": "2026-01-01"}}),
            ),
            row("_archive/gone.md", json!({"valid_until": "2020-01-01"})),
        ]);
        assert_eq!(
            found(&s, "2026-11-16"),
            vec![
                ("validity.expired".to_owned(), "decisions/old.md".to_owned()),
                (
                    "validity.expired".to_owned(),
                    "skills/a/SKILL.md".to_owned()
                ),
            ]
        );
        let i = &issues(&s, "2026-11-16")[0];
        assert_eq!(
            (i.severity, i.category.as_str()),
            (Severity::Medium, "stale")
        );
        assert!(i.summary.contains("2026-10-31"), "{}", i.summary);
    }

    #[test]
    fn dates_that_never_hold_or_dont_read_are_flagged() {
        let s = snap(vec![
            row(
                "a.md",
                json!({"valid_from": "2026-05-01", "valid_until": "2026-04-01"}),
            ),
            row("b.md", json!({"valid_until": "soon"})),
        ]);
        assert_eq!(
            found(&s, "2026-01-01"),
            vec![
                ("validity.range".to_owned(), "a.md".to_owned()),
                ("validity.range".to_owned(), "b.md".to_owned()),
            ]
        );
    }

    #[test]
    fn templates_and_untyped_files_are_skipped() {
        let mut t = row(
            "templates/decision.md",
            json!({"valid_until": "2020-01-01"}),
        );
        t.node_type = Some("template".into());
        let mut u = row("loose.md", json!({"valid_until": "2020-01-01"}));
        u.class = "unknown".into();
        assert!(found(&snap(vec![t, u]), "2026-11-16").is_empty());
    }
}
