//! `values.standard-form` (model §6, D42, D74): frontmatter values stored in the standard forms.
//!
//! Which fields hold which kind of value comes from the model's common fields (§4.1: `created`,
//! `updated` and `as_of` are dates) and from plain naming: `date` and any `*_date` field is a
//! date, and `locale`, `lang` and `language` hold a language tag. Money, numbers and durations
//! are checked once the schemas mark which fields hold them. Templates are skipped: their
//! placeholders aren't values yet.

use serde_json::Value;
use sy_model::values::{Kind, Verdict, check as judge};

use crate::{Issue, Severity, Snapshot};

/// The kind of value a top-level frontmatter field holds, by its name.
fn kind_of(field: &str) -> Option<Kind> {
    match field {
        "created" | "updated" | "as_of" | "date" => Some(Kind::Date),
        "locale" | "lang" | "language" => Some(Kind::Locale),
        f if f.ends_with("_date") => Some(Kind::Date),
        _ => None,
    }
}

/// A date field may also hold a full date-time, as long as it has an offset.
fn judge_date(text: &str) -> Verdict {
    match judge(Kind::Date, text) {
        Verdict::Standard => Verdict::Standard,
        not_a_date => match judge(Kind::DateTime, text) {
            Verdict::NonStandard(_) => not_a_date,
            other => other,
        },
    }
}

pub(crate) fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    for f in snap.files.iter().filter(|f| !crate::is_template(f)) {
        let Some(fm) = f.frontmatter.as_ref().and_then(Value::as_object) else {
            continue;
        };
        let mut local = Vec::new();
        let mut wrong = Vec::new();
        for (field, value) in fm {
            let Some(kind) = kind_of(field) else { continue };
            let Some(text) = value.as_str() else {
                if !value.is_null() {
                    wrong.push(format!("`{field}` isn't text"));
                }
                continue;
            };
            let verdict = if kind == Kind::Date {
                judge_date(text)
            } else {
                judge(kind, text)
            };
            match verdict {
                Verdict::Standard => {}
                Verdict::LocalTime => local.push(format!("`{field}: {text}`")),
                Verdict::NonStandard(why) => wrong.push(format!("`{field}: {text}` is {why}")),
            }
        }
        if !local.is_empty() {
            issues.push(Issue::one(
                "values.standard-form",
                Severity::Medium,
                "frontmatter",
                &f.path,
                format!("A date-time without an offset, read as local time on whichever device wrote it: {}.", local.join(", ")),
                "Add the offset, such as -07:00 (D74).",
                "mechanical",
            ));
        }
        if !wrong.is_empty() {
            issues.push(Issue::one(
                "values.standard-form",
                Severity::Medium,
                "frontmatter",
                &f.path,
                format!("Not in the standard form (model §6): {}.", wrong.join("; ")),
                "Write dates as YYYY-MM-DD, date-times with an offset, and languages as BCP 47 tags (en-US).",
                "edit",
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_by_name() {
        assert_eq!(kind_of("created"), Some(Kind::Date));
        assert_eq!(kind_of("pinned_date"), Some(Kind::Date));
        assert_eq!(kind_of("lang"), Some(Kind::Locale));
        assert_eq!(kind_of("title"), None);
        assert_eq!(kind_of("update"), None);
    }

    #[test]
    fn dates_take_a_date_or_an_offset_date_time() {
        assert_eq!(judge_date("2026-10-14"), Verdict::Standard);
        assert_eq!(judge_date("2026-10-14T16:15:00-07:00"), Verdict::Standard);
        assert_eq!(judge_date("2026-10-14T09:30:00"), Verdict::LocalTime);
        assert!(matches!(judge_date("2026-13-40"), Verdict::NonStandard(_)));
        assert!(matches!(judge_date("10/14/2026"), Verdict::NonStandard(_)));
    }
}
