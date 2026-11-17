//! Notices and session rules (model v1 §17, plan 18 §3.3, D240, D245): what Synapse adds to session
//! start. A `notice` announces one course correction to the next agent in its scope. A
//! `session-rule` is an extra rule in the workspace contract's generated section, with a token
//! budget, a scope and an end date.
//!
//! Both are typed records with length limits, never pasted text (security review LS6). The types
//! follow `schemas/v1/notice.schema.json` and `session-rule.schema.json`; [`Notice::check`] and
//! [`SessionRule::check`] apply the same limits to records built in code, so nothing reaches
//! session start without them. The generator that renders them is `sy_surface::contract`.

use serde::{Deserialize, Serialize};

/// The most tokens a rule may ask for, and the most the generated section may add (X2).
pub const MAX_BUDGET_TOKENS: u32 = 300;

/// Where a notice or rule applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Workspace,
    Project,
    Surface,
}

/// The whole workspace, one named project, or one named surface.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Scope {
    pub fn workspace() -> Scope {
        Scope {
            level: Level::Workspace,
            name: None,
        }
    }

    /// Whether a session on `project` (if any) through `surface` (if any) is in this scope.
    pub fn covers(&self, project: Option<&str>, surface: Option<&str>) -> bool {
        match self.level {
            Level::Workspace => true,
            Level::Project => project.is_some() && project == self.name.as_deref(),
            Level::Surface => surface.is_some() && surface == self.name.as_deref(),
        }
    }

    fn check(&self) -> Result<(), String> {
        match (self.level, &self.name) {
            (Level::Workspace, None) => Ok(()),
            (Level::Workspace, Some(_)) => Err("a workspace scope names nothing".to_owned()),
            (_, Some(n)) if !n.is_empty() => Ok(()),
            (l, _) => Err(format!(
                "a {} scope must name its {}",
                level_word(l),
                level_word(l)
            )),
        }
    }
}

fn level_word(l: Level) -> &'static str {
    match l {
        Level::Workspace => "workspace",
        Level::Project => "project",
        Level::Surface => "surface",
    }
}

/// One session that saw a notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seen {
    pub session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    pub at: String,
}

/// One course correction, announced (`notice.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notice {
    pub id: String,
    pub created: String,
    /// What changed.
    pub changed: String,
    /// Why it changed.
    pub why: String,
    /// What to do differently from now on.
    #[serde(rename = "do")]
    pub todo: String,
    /// The workspace rule the correction serves.
    pub rule: String,
    pub scope: Scope,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    /// The sessions that have seen it. Non-empty means cleared.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seen_by: Vec<Seen>,
}

impl Notice {
    /// Seen by an agent in its scope, so it no longer shows at session start.
    pub fn cleared(&self) -> bool {
        !self.seen_by.is_empty()
    }

    /// The schema's limits, for a notice built in code.
    pub fn check(&self) -> Result<(), String> {
        let at = |e: String| format!("notice {}: {e}", self.id);
        check_id(&self.id).map_err(at)?;
        if !is_date_time(&self.created) {
            return Err(at(format!(
                "created {:?} isn't a date and time",
                self.created
            )));
        }
        for (name, v) in [
            ("changed", &self.changed),
            ("why", &self.why),
            ("do", &self.todo),
            ("rule", &self.rule),
        ] {
            check_len(name, v, 200).map_err(at)?;
        }
        self.scope.check().map_err(at)?;
        if let Some(c) = &self.change {
            check_id(c).map_err(at)?;
        }
        Ok(())
    }
}

/// Whether a session rule is in force (`state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleState {
    Active,
    Retired,
}

/// An extra rule at session start (`session-rule.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionRule {
    pub id: String,
    /// The rule, as agents read it.
    pub text: String,
    /// The most tokens the rule may add to session start.
    pub budget_tokens: u32,
    pub scope: Scope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<String>,
    /// The date it retires (YYYY-MM-DD), unless the evaluator says it still holds.
    pub ends: String,
    pub state: RuleState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
}

impl SessionRule {
    /// In force on `today` (YYYY-MM-DD): active, and its end date not yet reached. On the end
    /// date itself it has retired.
    pub fn in_force(&self, today: &str) -> bool {
        self.state == RuleState::Active && today < self.ends.as_str()
    }

    /// The schema's limits, for a rule built in code.
    pub fn check(&self) -> Result<(), String> {
        let at = |e: String| format!("session rule {}: {e}", self.id);
        check_id(&self.id).map_err(at)?;
        check_len("text", &self.text, 600).map_err(at)?;
        if !(1..=MAX_BUDGET_TOKENS).contains(&self.budget_tokens) {
            return Err(at(format!(
                "budget_tokens is {}; it must be 1 to {MAX_BUDGET_TOKENS}",
                self.budget_tokens
            )));
        }
        self.scope.check().map_err(at)?;
        if !is_date(&self.ends) {
            return Err(at(format!("ends {:?} isn't a date", self.ends)));
        }
        if let Some(a) = self.added.as_deref().filter(|a| !is_date(a)) {
            return Err(at(format!("added {a:?} isn't a date")));
        }
        for id in [&self.notice, &self.change].into_iter().flatten() {
            check_id(id).map_err(at)?;
        }
        Ok(())
    }
}

/// Where the records live: in the workspace, in git, so every device makes the same contract
/// section from the same records. Identifiers carry `sy`, never the app's name (D37).
pub const RECORDS: &str = ".sy";
/// The session-rule records' folder, inside [`RECORDS`].
pub const RULES_DIR: &str = "session-rules";
/// The notice records' folder, inside [`RECORDS`].
pub const NOTICES_DIR: &str = "notices";

/// A session rule's record, workspace-relative: `.sy/session-rules/<id>.json`.
pub fn rule_path(id: &str) -> String {
    format!("{RECORDS}/{RULES_DIR}/{id}.json")
}

/// A session rule's record text, the same bytes for the same rule: pretty JSON and a final line
/// break.
pub fn rule_text(r: &SessionRule) -> String {
    let mut s = serde_json::to_string_pretty(r).unwrap_or_default();
    s.push('\n');
    s
}

/// Records as files: `<dir>/session-rules/*.json` and `<dir>/notices/*.json`, each checked against
/// its schema, in file-name order. A missing folder is no records.
pub fn load(dir: &std::path::Path) -> Result<(Vec<SessionRule>, Vec<Notice>), String> {
    let schemas = crate::schema::Schemas::load()?;
    Ok((
        read_records(&schemas, &dir.join(RULES_DIR), "session-rule")?,
        read_records(&schemas, &dir.join(NOTICES_DIR), "notice")?,
    ))
}

fn read_records<T: serde::de::DeserializeOwned>(
    schemas: &crate::schema::Schemas,
    dir: &std::path::Path,
    kind: &str,
) -> Result<Vec<T>, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(Vec::new());
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for p in paths {
        let shown = p.display();
        let bytes = crate::text::read_capped(&p).map_err(|e| format!("{shown}: {e}"))?;
        let v: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("{shown}: {e}"))?;
        schemas
            .validate(kind, &v)
            .map_err(|e| format!("{shown}: not a valid {kind}: {}", e.join("; ")))?;
        out.push(serde_json::from_value(v).map_err(|e| format!("{shown}: {e}"))?);
    }
    Ok(out)
}

/// `^[a-z0-9][a-z0-9-]{1,63}$`, as the schemas have it.
fn check_id(id: &str) -> Result<(), String> {
    let ok = (2..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-');
    if ok {
        Ok(())
    } else {
        Err(format!(
            "{id:?} isn't a record id (a-z, 0-9 and -, 2 to 64)"
        ))
    }
}

fn check_len(name: &str, v: &str, max: usize) -> Result<(), String> {
    let n = v.chars().count();
    if n == 0 || n > max {
        Err(format!("{name} is {n} characters; it must be 1 to {max}"))
    } else {
        Ok(())
    }
}

/// YYYY-MM-DD.
pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// YYYY-MM-DDTHH:MM, then optional seconds and fraction, then Z or an offset.
fn is_date_time(s: &str) -> bool {
    s.len() >= 17 && is_date(&s[..10]) && s.as_bytes()[10] == b'T' && {
        let rest = &s[11..];
        let zone = rest
            .find(['Z', '+', '-'])
            .map(|i| &rest[i..])
            .unwrap_or_default();
        !zone.is_empty()
            && (zone == "Z" || (zone.len() == 6 && zone.as_bytes()[3] == b':'))
            && rest[..rest.len() - zone.len()]
                .bytes()
                .all(|c| c.is_ascii_digit() || c == b':' || c == b'.')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(name: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/../../schemas/v1/examples/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn the_schema_examples_read_and_check() {
        let n: Notice = serde_json::from_str(&example("notice.valid.json")).unwrap();
        n.check().unwrap();
        assert!(n.cleared());
        assert_eq!(
            n.todo,
            "Keep the Live handoff to the newest five entries; older ones go to history/."
        );
        let r: SessionRule = serde_json::from_str(&example("session-rule.valid.json")).unwrap();
        r.check().unwrap();
        assert!(r.in_force("2026-11-16"));
        assert!(!r.in_force("2027-02-14"), "retired on its end date");
        // Round trip: what we write is what the schema reads.
        let back: Notice = serde_json::from_str(&serde_json::to_string(&n).unwrap()).unwrap();
        assert_eq!(back, n);
    }

    #[test]
    fn the_invalid_examples_are_refused() {
        assert!(serde_json::from_str::<Notice>(&example("notice.invalid-no-rule.json")).is_err());
        assert!(
            serde_json::from_str::<SessionRule>(&example("session-rule.invalid-no-end-date.json"))
                .is_err()
        );
        let unnamed: Notice =
            serde_json::from_str(&example("notice.invalid-unnamed-project-scope.json")).unwrap();
        assert!(
            unnamed
                .check()
                .unwrap_err()
                .contains("must name its project")
        );
        let over: SessionRule =
            serde_json::from_str(&example("session-rule.invalid-over-budget.json")).unwrap();
        assert!(over.check().unwrap_err().contains("budget_tokens"));
    }

    #[test]
    fn scopes_cover_their_sessions() {
        let p = Scope {
            level: Level::Project,
            name: Some("warpcore".into()),
        };
        assert!(p.covers(Some("warpcore"), None));
        assert!(!p.covers(Some("other"), Some("warpcore")));
        assert!(!p.covers(None, None));
        assert!(Scope::workspace().covers(None, None));
        let s = Scope {
            level: Level::Surface,
            name: Some("cursor".into()),
        };
        assert!(s.covers(None, Some("cursor")) && !s.covers(Some("cursor"), None));
    }

    #[test]
    fn dates() {
        assert!(is_date("2027-02-14") && !is_date("2027-2-14"));
        for ok in [
            "2026-11-16T11:20:00Z",
            "2026-11-16T11:20Z",
            "2026-11-16T11:20:00.5+01:00",
        ] {
            assert!(is_date_time(ok), "{ok}");
        }
        for bad in ["2026-11-16", "2026-11-16T11:20:00", "2026-11-16 11:20Z"] {
            assert!(!is_date_time(bad), "{bad}");
        }
    }
}
