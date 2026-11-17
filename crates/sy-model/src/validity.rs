//! Validity dates and "contradicts" links (Stage L item L7.4; plan 18 §5.5, D237, D61).
//!
//! - **Validity dates.** An item may say when it starts to hold (`valid_from`) and the last day it
//!   holds (`valid_until`). Both are `YYYY-MM-DD`. Notes and rules carry them at the top of their
//!   frontmatter; skills carry them in `metadata`, because the Agent Skills spec allows text
//!   values only there. `valid-from` and `valid-until` are read too, as `as-of` is.
//! - **Expired** means today is after `valid_until`. The check `validity.expired` flags it; it
//!   never deletes anything. A newer item retires an older one with provenance: the older one gets
//!   its `valid_until` and moves to the archive with `superseded_by`, and the newer one says
//!   `refutes` (model v1 §5, the archive-not-delete rule).
//! - **"Contradicts" links** are the model's own typed relation (D61): `relations.contradicts`,
//!   one target or a list. Both items still hold; the link says they pull against each other. A
//!   target is a wikilink to a workspace file, or `<source id>:<item key>` for an item in another
//!   connected source, where a wikilink can't point.
//!
//! Full description: docs/model/validity.md.

use serde::Serialize;
use serde_json::Value;

use crate::values::{Kind, Verdict, check};

/// The frontmatter key for the first day an item holds.
pub const FROM: &str = "valid_from";
/// The frontmatter key for the last day an item holds.
pub const UNTIL: &str = "valid_until";
/// The relation an item uses to name what it contradicts.
pub const CONTRADICTS: &str = "contradicts";
/// Where relations live in a note's frontmatter.
pub const RELATIONS: &str = "relations";

/// An item's validity, as its frontmatter states it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Validity {
    /// The first day it holds, `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The last day it holds, `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// What replaced it, when it has been retired (`superseded_by`, model v1 §12).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
}

/// Where an item stands on a given day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Its `valid_from` is still to come.
    NotYet,
    /// It holds today (also when it states no dates).
    Current,
    /// Today is after its `valid_until`.
    Expired,
}

/// Why an item's dates can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A date that isn't a real `YYYY-MM-DD` date: the key and the value as written.
    NotADate(String, String),
    /// `valid_until` comes before `valid_from`.
    EndsBeforeItStarts { from: String, until: String },
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::NotADate(key, v) => write!(f, "`{key}` is \"{v}\", not a YYYY-MM-DD date"),
            Problem::EndsBeforeItStarts { from, until } => write!(
                f,
                "`{UNTIL}` ({until}) comes before `{FROM}` ({from}), so it never holds"
            ),
        }
    }
}

/// A text value of `key` at the top level, under its hyphen spelling, or under `metadata`.
fn text<'a>(fm: &'a Value, key: &str) -> Option<(&'static str, &'a Value)> {
    let hyphen = key.replace('_', "-");
    let found = fm
        .get(key)
        .or_else(|| fm.get(&hyphen))
        .or_else(|| fm.get("metadata").and_then(|m| m.get(key)));
    found.map(|v| {
        let k = if key == FROM { FROM } else { UNTIL };
        (k, v)
    })
}

fn date(fm: &Value, key: &str) -> Result<Option<String>, Problem> {
    let Some((k, v)) = text(fm, key) else {
        return Ok(None);
    };
    let s = match v {
        Value::String(s) => s.trim().to_owned(),
        Value::Null => return Ok(None),
        other => other.to_string(),
    };
    if check(Kind::Date, &s) == Verdict::Standard {
        Ok(Some(s))
    } else {
        Err(Problem::NotADate(k.to_owned(), s))
    }
}

impl Validity {
    /// Reads an item's validity from its parsed frontmatter.
    pub fn of(fm: &Value) -> Result<Validity, Problem> {
        let from = date(fm, FROM)?;
        let until = date(fm, UNTIL)?;
        if let (Some(f), Some(u)) = (&from, &until)
            && u < f
        {
            return Err(Problem::EndsBeforeItStarts {
                from: f.clone(),
                until: u.clone(),
            });
        }
        let superseded_by = fm
            .get("superseded_by")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        Ok(Validity {
            from,
            until,
            superseded_by,
        })
    }

    /// True when it states either date.
    pub fn is_dated(&self) -> bool {
        self.from.is_some() || self.until.is_some()
    }

    /// Where it stands on `today` (`YYYY-MM-DD`). Dates compare as text, which is exact for
    /// `YYYY-MM-DD`.
    pub fn status(&self, today: &str) -> Status {
        if self.until.as_deref().is_some_and(|u| today > u) {
            Status::Expired
        } else if self.from.as_deref().is_some_and(|f| today < f) {
            Status::NotYet
        } else {
            Status::Current
        }
    }
}

/// The plain target inside a relation value: `[[note|label]]` and `[[note#part]]` give `note`.
pub fn target_of(raw: &str) -> String {
    let s = raw.trim();
    let s = s
        .strip_prefix("[[")
        .and_then(|x| x.strip_suffix("]]"))
        .unwrap_or(s);
    s.split(['|', '#']).next().unwrap_or("").trim().to_owned()
}

/// The raw values of one relation in a note's frontmatter, as written: one target or a list.
pub fn relation(fm: &Value, kind: &str) -> Vec<String> {
    match fm.get(RELATIONS).and_then(|r| r.get(kind)) {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// What an item says it contradicts: each target, without its brackets.
pub fn contradicts(fm: &Value) -> Vec<String> {
    relation(fm, CONTRADICTS)
        .iter()
        .map(|t| target_of(t))
        .filter(|t| !t.is_empty())
        .collect()
}

/// The target that names an item in another connected source: `<source id>:<item key>`.
pub fn item_target(source: &str, key: &str) -> String {
    format!("{source}:{key}")
}

/// The wikilink that names a workspace file: its path without `.md`, which every resolver reads
/// (model v1 §5); other extensions, such as Cursor's `.mdc`, stay.
pub fn file_link(path: &str) -> String {
    format!("[[{}]]", path.strip_suffix(".md").unwrap_or(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dates_are_read_from_the_top_from_hyphens_and_from_skill_metadata() {
        let v = Validity::of(&json!({"valid_from": "2026-01-01", "valid_until": "2026-12-31"}));
        assert_eq!(
            v.unwrap(),
            Validity {
                from: Some("2026-01-01".into()),
                until: Some("2026-12-31".into()),
                superseded_by: None
            }
        );
        let v = Validity::of(&json!({"valid-until": "2026-12-31"})).unwrap();
        assert_eq!(v.until.as_deref(), Some("2026-12-31"));
        let v = Validity::of(&json!({"name": "a", "metadata": {"valid_until": "2026-06-30"}}));
        assert_eq!(v.unwrap().until.as_deref(), Some("2026-06-30"));
        let v = Validity::of(&json!({"title": "No dates"})).unwrap();
        assert!(!v.is_dated());
        assert_eq!(v.status("2030-01-01"), Status::Current);
    }

    #[test]
    fn status_on_a_day() {
        let v = Validity::of(&json!({"valid_from": "2026-03-01", "valid_until": "2026-03-31"}))
            .unwrap();
        assert_eq!(v.status("2026-02-28"), Status::NotYet);
        assert_eq!(v.status("2026-03-01"), Status::Current);
        assert_eq!(
            v.status("2026-03-31"),
            Status::Current,
            "the last day still holds"
        );
        assert_eq!(v.status("2026-04-01"), Status::Expired);
    }

    #[test]
    fn bad_dates_are_problems() {
        assert_eq!(
            Validity::of(&json!({"valid_until": "next spring"})),
            Err(Problem::NotADate(UNTIL.into(), "next spring".into()))
        );
        assert!(Validity::of(&json!({"valid_until": "2026-02-30"})).is_err());
        let e = Validity::of(&json!({"valid_from": "2026-05-01", "valid_until": "2026-04-01"}))
            .unwrap_err();
        assert!(e.to_string().contains("never holds"), "{e}");
    }

    #[test]
    fn superseded_by_is_carried() {
        let v = Validity::of(&json!({"valid_until": "2026-01-01", "superseded_by": "[[new]]"}));
        assert_eq!(v.unwrap().superseded_by.as_deref(), Some("[[new]]"));
    }

    #[test]
    fn contradicts_targets() {
        let fm = json!({"relations": {"contradicts": ["[[rules/history]]", "team:rules/merging.md", "[[a|label]]"], "refutes": "[[old]]"}});
        assert_eq!(
            contradicts(&fm),
            vec!["rules/history", "team:rules/merging.md", "a"]
        );
        let fm = json!({"relations": {"contradicts": "[[one]]"}});
        assert_eq!(contradicts(&fm), vec!["one"]);
        assert!(contradicts(&json!({})).is_empty());
    }

    #[test]
    fn targets_for_files_and_items() {
        assert_eq!(file_link("rules/history.md"), "[[rules/history]]");
        assert_eq!(file_link(".cursor/rules/a.mdc"), "[[.cursor/rules/a.mdc]]");
        assert_eq!(
            item_target("team", "rules/merging.md"),
            "team:rules/merging.md"
        );
    }
}
