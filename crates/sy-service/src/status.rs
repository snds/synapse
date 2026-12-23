//! The workspace's status, as the tray shows it: a level, the counts behind it, and words. Status
//! is never color alone (D84): every level has its own glyph and a sentence.

use std::collections::BTreeMap;

use sy_check::{CheckReport, Severity};

/// What the tray icon shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// No critical, high, medium or low issues.
    Good,
    /// Medium or low issues.
    Warnings,
    /// Something critical or high.
    Critical,
    /// The service is locked (item 14).
    Locked,
    /// The workspace can't be read.
    Unreachable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub level: Level,
    /// Issues by severity, migration groups (D88) left out.
    pub counts: BTreeMap<Severity, usize>,
    /// For the tooltip and the menu, such as "52 high, 1 medium".
    pub words: String,
}

impl Status {
    /// The status a check report gives. Migration groups are information, not problems.
    pub fn of(report: &CheckReport) -> Status {
        let mut counts = BTreeMap::new();
        for i in report
            .issues
            .iter()
            .filter(|i| i.severity != Severity::Info)
        {
            *counts.entry(i.severity).or_insert(0usize) += 1;
        }
        let level = if counts.keys().any(|s| *s <= Severity::High) {
            Level::Critical
        } else if counts.is_empty() {
            Level::Good
        } else {
            Level::Warnings
        };
        let words = if counts.is_empty() {
            "No issues".to_owned()
        } else {
            counts
                .iter()
                .map(|(s, n)| format!("{n} {}", format!("{s:?}").to_lowercase()))
                .collect::<Vec<_>>()
                .join(", ")
        };
        Status {
            level,
            counts,
            words,
        }
    }

    /// Issue counts from critical to info, for the history of runs.
    pub fn counts(report: &CheckReport) -> [usize; 5] {
        let mut out = [0; 5];
        for i in &report.issues {
            let at = match i.severity {
                Severity::Critical => 0,
                Severity::High => 1,
                Severity::Medium => 2,
                Severity::Low => 3,
                Severity::Info => 4,
            };
            out[at] += 1;
        }
        out
    }

    pub fn unreachable(why: &str) -> Status {
        Status {
            level: Level::Unreachable,
            counts: BTreeMap::new(),
            words: format!("Can't read the workspace: {why}"),
        }
    }
}

/// What waits on you, for the tray: fixes and harness changes to review, and agents' asks to run something.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NeedsYou {
    pub fixes: usize,
    pub harness_changes: usize,
    pub asks: usize,
}

impl NeedsYou {
    pub fn total(self) -> usize {
        self.fixes + self.harness_changes + self.asks
    }

    /// The menu's line: "Needs you: 3", or "Nothing needs you".
    pub fn words(self) -> String {
        match self.total() {
            0 => "Nothing needs you".to_owned(),
            n => format!("Needs you: {n}"),
        }
    }

    /// Where the menu's line opens: the waiting fixes, else the harness changes, else Upkeep for
    /// agents' asks.
    pub fn link(self) -> &'static str {
        if self.fixes == 0 && self.harness_changes > 0 {
            crate::glance::HARNESS_REVIEW
        } else if self.fixes == 0 && self.asks > 0 {
            "sy-app://settings?section=upkeep"
        } else {
            "sy-app://health?tab=fixes"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sy_check::Issue;

    fn issue(severity: Severity) -> Issue {
        Issue {
            check: "c".into(),
            severity,
            category: "x".into(),
            nodes: vec!["a.md".into()],
            count: 1,
            line: None,
            summary: "s".into(),
            fix: "f".into(),
            fix_kind: "edit".into(),
        }
    }

    #[test]
    fn levels_and_words() {
        let report = |sev: &[Severity]| CheckReport {
            issues: sev.iter().map(|s| issue(*s)).collect(),
            ..Default::default()
        };
        let s = Status::of(&report(&[Severity::Info]));
        assert_eq!((s.level, s.words.as_str()), (Level::Good, "No issues"));
        let s = Status::of(&report(&[
            Severity::Low,
            Severity::Medium,
            Severity::Medium,
        ]));
        assert_eq!(
            (s.level, s.words.as_str()),
            (Level::Warnings, "2 medium, 1 low")
        );
        let s = Status::of(&report(&[Severity::High, Severity::Low]));
        assert_eq!(
            (s.level, s.words.as_str()),
            (Level::Critical, "1 high, 1 low")
        );
    }

    #[test]
    fn what_needs_you_is_counted_and_opens_where_it_waits() {
        let none = NeedsYou::default();
        assert_eq!(none.words(), "Nothing needs you");
        let fixes = NeedsYou {
            fixes: 2,
            harness_changes: 0,
            asks: 1,
        };
        assert_eq!(fixes.words(), "Needs you: 3");
        assert_eq!(fixes.link(), "sy-app://health?tab=fixes");
        let asks = NeedsYou {
            asks: 1,
            ..NeedsYou::default()
        };
        assert_eq!(asks.link(), "sy-app://settings?section=upkeep");
        let changes = NeedsYou {
            harness_changes: 4,
            ..asks
        };
        assert_eq!(changes.words(), "Needs you: 5");
        assert_eq!(changes.link(), "sy-app://harnesses?tab=review");
    }
}
