//! Accepted exceptions (plan 11 §8, D137): findings the workspace's owner reviewed and accepted, so
//! the routing scripts note them instead of raising them again.
//!
//! Sean, 2026-10-23, after keeping `figma`'s execution protocol and `lead-accessibility-architect`'s
//! principles as they are: "allow for exceptions that can be noted and accepted by the routing
//! scripts". An exception is a reviewed line in the workspace, beside its routing cases
//! ([`EXCEPTIONS`]), one JSON object per line:
//!
//! ```json
//! {"id": "figma-protocol", "skill": "figma", "section": "Execution protocol",
//!  "reason": "the protocol is figma's hard gate; kept whole", "accepted_by": "Sean", "date": "2026-10-23"}
//! ```
//!
//! It names what it covers (any of `family`, `skill`, `section`, `contains`; at least one of
//! `skill`, `section` or `contains`), and why, by whom and when. A finding or hub section it
//! matches is listed as accepted, with the reason, and counts as neither a failure nor a warning.
//! An exception that matches nothing any more is reported, so the file doesn't fill with stale
//! entries.

use serde::{Deserialize, Serialize};

/// The workspace's exceptions file, when the caller names no other.
pub const EXCEPTIONS: &str = "02-shared-references/routing-exceptions.jsonl";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exception {
    pub id: String,
    /// The suite family (`architecture`, `noise`, `description` …) or `hubs` for a hub section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// A hub section's heading, exactly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Text the finding's message or request must contain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contains: Option<String>,
    pub reason: String,
    pub accepted_by: String,
    pub date: String,
}

/// Reads an exceptions file: one object per line, blank and `#` lines skipped. Every entry needs
/// an id, a reason, who accepted it and when, and something to match.
pub fn read(text: &str) -> Result<Vec<Exception>, String> {
    let mut out: Vec<Exception> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let e: Exception = serde_json::from_str(l).map_err(|e| format!("line {}: {e}", i + 1))?;
        if e.reason.trim().is_empty() || e.accepted_by.trim().is_empty() || e.date.trim().is_empty()
        {
            return Err(format!(
                "line {}: `{}` needs a reason, accepted_by and date",
                i + 1,
                e.id
            ));
        }
        if e.skill.is_none() && e.section.is_none() && e.contains.is_none() {
            return Err(format!(
                "line {}: `{}` matches everything; name a skill, section or text",
                i + 1,
                e.id
            ));
        }
        if out.iter().any(|o| o.id == e.id) {
            return Err(format!("line {}: id `{}` is used twice", i + 1, e.id));
        }
        out.push(e);
    }
    Ok(out)
}

impl Exception {
    /// Whether it covers a suite finding.
    pub fn covers_finding(
        &self,
        family: &str,
        skill: Option<&str>,
        message: &str,
        utterance: Option<&str>,
    ) -> bool {
        self.family.as_deref().is_none_or(|f| f == family)
            && self.skill.as_deref().is_none_or(|s| Some(s) == skill)
            && self.section.as_deref().is_none_or(|s| message.contains(s))
            && self
                .contains
                .as_deref()
                .is_none_or(|c| message.contains(c) || utterance.is_some_and(|u| u.contains(c)))
    }

    /// Whether it covers one hub section.
    pub fn covers_section(&self, hub: &str, heading: &str) -> bool {
        self.family.as_deref().is_none_or(|f| f == "hubs")
            && self.skill.as_deref().is_none_or(|s| s == hub)
            && self.section.as_deref().is_none_or(|s| s == heading)
            && self.contains.as_deref().is_none_or(|c| heading.contains(c))
            && (self.section.is_some() || self.contains.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_need_provenance_and_a_target() {
        let ok = r#"{"id": "a", "skill": "figma", "section": "Execution protocol", "reason": "kept", "accepted_by": "Sean", "date": "2026-10-23"}"#;
        let v = read(&format!("# comment\n\n{ok}\n")).unwrap();
        assert_eq!(v.len(), 1);
        assert!(v[0].covers_section("figma", "Execution protocol"));
        assert!(!v[0].covers_section("figma", "Routing"));
        assert!(!v[0].covers_section("ds", "Execution protocol"));
        assert!(read(r#"{"id": "b", "skill": "x", "reason": "", "accepted_by": "Sean", "date": "2026-10-23"}"#).is_err());
        assert!(read(r#"{"id": "c", "family": "noise", "reason": "r", "accepted_by": "Sean", "date": "2026-10-23"}"#).is_err());
        assert!(
            read(&format!("{ok}\n{ok}"))
                .unwrap_err()
                .contains("used twice")
        );
    }

    #[test]
    fn findings_are_matched_on_every_field_given() {
        let e: Exception = serde_json::from_str(
            r#"{"id": "n", "family": "noise", "skill": "mobile-platform-craft", "contains": "battery", "reason": "r", "accepted_by": "Sean", "date": "2026-10-23"}"#,
        )
        .unwrap();
        assert!(e.covers_finding(
            "noise",
            Some("mobile-platform-craft"),
            "an everyday sentence fires it",
            Some("My battery died")
        ));
        assert!(!e.covers_finding("lint", Some("mobile-platform-craft"), "battery", None));
        assert!(!e.covers_finding("noise", Some("other"), "battery", None));
    }
}
