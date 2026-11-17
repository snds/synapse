//! The contract section and the notice block (Stage L item L0.5, plan 18 §3.3, D240, D245,
//! security review LS6, exit test X2).
//!
//! - **The contract section** is a marked block in the workspace's `AGENTS.md` (or the file the
//!   workspace uses instead). It lists the session rules in force, so every surface that reads
//!   `AGENTS.md` gets them with no Synapse running. A rule scoped to one project or one surface is
//!   labelled with it, since the file is shared.
//! - **The notice block** is the session-start card's part: the notices for this session's
//!   project and surface that no agent in their scope has seen yet.
//! - **Only typed records reach either one** (LS6). Every record passes its schema's limits first.
//!   Its text is made one plain line: line breaks become spaces, hidden and direction-changing
//!   characters are dropped, and `<`, `>` and `&` are escaped, so no record can open a comment,
//!   close the block or start a heading.
//! - **The budget (X2):** the section, and the section plus a session's notice block, stay within
//!   [`BUDGET`] tokens, and each rule's line within its own `budget_tokens`. Over budget is an
//!   error naming the records to retire; nothing is cut silently.
//! - **The marker carries a hash** of the block's body. A hand edit inside the block no longer
//!   matches it; [`inspect`] reports it and the next proposal replaces it.
//! - **Writing goes through the writer** ([`propose`]): a `sy_write` proposal that places or
//!   replaces only the block, keeps every other byte, and undoes exactly.
//!
//! Tokens are estimated as bytes / 4, rounded up: the workspace harness's estimate
//! (`workspace-harness.py`, `sy-service`'s `est_tokens`), never rounded down.

use std::path::Path;

use sha2::{Digest, Sha256};
use sy_model::notice::{Level, Notice, Scope, SessionRule};

use crate::install::{place_between, remove_between, span_between};

/// The most tokens the generated text adds to session start (X2).
pub const BUDGET: usize = 300;

/// The contract file, unless the workspace names another.
pub const CONTRACT_FILE: &str = "AGENTS.md";

const BEGIN: &str = "<!-- sy:begin contract";
const END: &str = "<!-- sy:end contract -->";
const HEADING: &str = "## Session rules from Synapse";
const NOTICE_HEADING: &str = "Synapse corrected these since an agent here last looked:";

/// The token estimate: bytes / 4, rounded up.
pub fn tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

fn sha(text: &str) -> String {
    let d = Sha256::digest(text.as_bytes());
    format!(
        "sha256:{}",
        d.iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}

/// Characters that hide text or change its direction (zero-width, bidi controls, the BOM).
fn hidden(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}')
}

/// A record's text as one inert line: whitespace runs (line breaks included) become one space,
/// controls and hidden characters go, and `&`, `<` and `>` are escaped.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() || c.is_control() {
            space = !out.is_empty();
            continue;
        }
        if hidden(c) {
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

fn label(scope: &Scope) -> String {
    let name = scope.name.as_deref().map(clean).unwrap_or_default();
    match scope.level {
        Level::Workspace => String::new(),
        Level::Project => format!("In project {name}: "),
        Level::Surface => format!("In {name}: "),
    }
}

/// One rule's line, as the section has it.
pub fn rule_line(r: &SessionRule) -> String {
    format!("- {}{}\n", label(&r.scope), clean(&r.text))
}

/// One notice's line, as the notice block has it.
pub fn notice_line(n: &Notice) -> String {
    format!(
        "- {}{} Why: {} From now on: {} (rule: {})\n",
        label(&n.scope),
        clean(&n.changed),
        clean(&n.why),
        clean(&n.todo),
        clean(&n.rule)
    )
}

/// Too many tokens: what was over, and the records whose retiring brings it back in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Over {
    /// One rule's line is over its own `budget_tokens`.
    Rule {
        id: String,
        tokens: usize,
        budget: u32,
    },
    /// The whole is over [`BUDGET`].
    Total {
        what: &'static str,
        tokens: usize,
        /// Records to retire (rules, soonest end first) or clear (notices, oldest first), with
        /// the tokens each frees.
        retire: Vec<(String, usize)>,
    },
    /// A record fails its schema's limits.
    Invalid(String),
}

impl std::fmt::Display for Over {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Over::Rule { id, tokens, budget } => write!(
                f,
                "session rule {id} takes {tokens} tokens, over its own budget of {budget}. \
                 Shorten its text or raise its budget_tokens"
            ),
            Over::Total {
                what,
                tokens,
                retire,
            } => {
                let names: Vec<String> = retire
                    .iter()
                    .map(|(id, t)| format!("{id} ({t} tokens)"))
                    .collect();
                write!(
                    f,
                    "{what} would add {tokens} tokens to session start, over the budget of {BUDGET} by {}. \
                     Nothing was cut. To fit, retire or clear: {}",
                    tokens - BUDGET,
                    names.join(", ")
                )
            }
            Over::Invalid(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Over {}

/// The rules in force on `today`, checked, in their fixed order: workspace first, then each
/// project, then each surface, by name, then by id.
pub fn rules_in_force<'a>(
    rules: &'a [SessionRule],
    today: &str,
) -> Result<Vec<&'a SessionRule>, Over> {
    for r in rules {
        r.check().map_err(Over::Invalid)?;
    }
    let mut on: Vec<&SessionRule> = rules.iter().filter(|r| r.in_force(today)).collect();
    on.sort_by(|a, b| (&a.scope, &a.id).cmp(&(&b.scope, &b.id)));
    Ok(on)
}

/// The notices a session on `project` through `surface` should see: unseen and in scope, oldest
/// first.
pub fn notices_for<'a>(
    notices: &'a [Notice],
    project: Option<&str>,
    surface: Option<&str>,
) -> Result<Vec<&'a Notice>, Over> {
    for n in notices {
        n.check().map_err(Over::Invalid)?;
    }
    let mut on: Vec<&Notice> = notices
        .iter()
        .filter(|n| !n.cleared() && n.scope.covers(project, surface))
        .collect();
    on.sort_by(|a, b| (&a.created, &a.id).cmp(&(&b.created, &b.id)));
    Ok(on)
}

/// The block's body: everything between its two marker lines.
fn body(rules: &[&SessionRule]) -> String {
    let mut out = format!("{HEADING}\n\n");
    for r in rules {
        out.push_str(&rule_line(r));
    }
    out
}

fn wrap(body: &str) -> String {
    format!(
        "{BEGIN} {} (generated from session rules; a hand edit here is replaced) -->\n{body}{END}\n",
        sha(body)
    )
}

/// The contract section for the rules in force on `today`, or none when there are none. LF line
/// endings; [`propose`] turns them into the file's own.
pub fn section(rules: &[SessionRule], today: &str) -> Result<Option<String>, Over> {
    let on = rules_in_force(rules, today)?;
    if on.is_empty() {
        return Ok(None);
    }
    for r in &on {
        let t = tokens(&rule_line(r));
        if t > r.budget_tokens as usize {
            return Err(Over::Rule {
                id: r.id.clone(),
                tokens: t,
                budget: r.budget_tokens,
            });
        }
    }
    let text = wrap(&body(&on));
    // The blank line placed before the block counts too.
    let t = tokens(&text) + 1;
    if t > BUDGET {
        return Err(Over::Total {
            what: "the contract section",
            tokens: t,
            retire: retire(t, &on, &[]),
        });
    }
    Ok(Some(text))
}

/// Records to take out, cheapest decision first, until `tokens` fits: notices oldest first (an
/// agent reading them clears them), then rules whose end date comes soonest.
fn retire(
    mut tokens_now: usize,
    rules: &[&SessionRule],
    notices: &[&Notice],
) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut by_end: Vec<&&SessionRule> = rules.iter().collect();
    by_end.sort_by(|a, b| (&a.ends, &a.id).cmp(&(&b.ends, &b.id)));
    let candidates = notices
        .iter()
        .map(|n| (format!("notice {}", n.id), tokens(&notice_line(n))))
        .chain(by_end.iter().map(|r| {
            (
                format!("session rule {} (ends {})", r.id, r.ends),
                tokens(&rule_line(r)),
            )
        }));
    for (id, t) in candidates {
        if tokens_now <= BUDGET {
            break;
        }
        tokens_now = tokens_now.saturating_sub(t);
        out.push((id, t));
    }
    out
}

/// What one session gets at start: the contract section and its notice block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionStart {
    pub section: Option<String>,
    /// The notice block for the session-start card, or none when nothing is waiting.
    pub notices: Option<String>,
    /// The notices it shows, so the card can mark them seen.
    pub shown: Vec<String>,
    /// What both add, by the estimate (X2: at most [`BUDGET`]).
    pub tokens: usize,
}

/// The notice block alone, or none.
pub fn notice_block(notices: &[&Notice]) -> Option<String> {
    if notices.is_empty() {
        return None;
    }
    let mut out = format!("{NOTICE_HEADING}\n");
    for n in notices {
        out.push_str(&notice_line(n));
    }
    Some(out)
}

/// The session start for a session on `project` through `surface`, within budget.
pub fn session_start(
    rules: &[SessionRule],
    notices: &[Notice],
    project: Option<&str>,
    surface: Option<&str>,
    today: &str,
) -> Result<SessionStart, Over> {
    let section = section(rules, today)?;
    let waiting = notices_for(notices, project, surface)?;
    let block = notice_block(&waiting);
    let t = section.as_deref().map_or(0, |s| tokens(s) + 1) + block.as_deref().map_or(0, tokens);
    if t > BUDGET {
        let on = rules_in_force(rules, today)?;
        return Err(Over::Total {
            what: "the contract section and the notice block",
            tokens: t,
            retire: retire(t, &on, &waiting),
        });
    }
    Ok(SessionStart {
        section,
        notices: block,
        shown: waiting.iter().map(|n| n.id.clone()).collect(),
        tokens: t,
    })
}

/// What a contract file holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// No contract section.
    Missing,
    /// A section whose body matches its marker's hash.
    InPlace { hash: String },
    /// A section edited by hand: its body no longer matches the marker's hash.
    HandEdited { recorded: String, actual: String },
}

/// Finds the section in a contract file's text. A second section, or a begin marker without its
/// end, is an error: the writer won't guess which bytes are the block.
pub fn inspect(text: &str) -> Result<(Found, Option<(usize, usize)>), String> {
    let starts = text.matches(BEGIN).count();
    if starts > 1 {
        return Err(format!(
            "the contract file has {starts} contract sections; remove all but one by hand"
        ));
    }
    let Some((a, b)) = span_between(text, BEGIN, END) else {
        if starts == 1 {
            return Err(format!(
                "the contract section has no end marker ({END}); put it back or remove the section by hand"
            ));
        }
        return Ok((Found::Missing, None));
    };
    let block = &text[a..b];
    let first_end = block.find('\n').map_or(block.len(), |i| i + 1);
    let begin_line = &block[..first_end];
    let end_at = block.rfind(END).unwrap_or(block.len());
    let inner = block.get(first_end..end_at).unwrap_or_default();
    let actual = sha(&inner.replace("\r\n", "\n"));
    let recorded = begin_line
        .split_whitespace()
        .find(|w| w.starts_with("sha256:"))
        .unwrap_or_default()
        .to_owned();
    let found = if recorded == actual {
        Found::InPlace { hash: actual }
    } else {
        Found::HandEdited { recorded, actual }
    };
    Ok((found, Some((a, b))))
}

/// A planned regeneration of the contract section.
#[derive(Debug, Clone)]
pub struct Plan {
    /// What the file held.
    pub found: Found,
    /// The section's tokens, with the blank line before it (0 when there are no rules).
    pub tokens: usize,
    /// The proposal, or none when the file already says exactly this.
    pub proposal: Option<sy_write::Proposal>,
}

/// Why the section can't be planned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    Over(Over),
    /// The file can't be read or changed (outside the workspace, not UTF-8, broken markers).
    File(String),
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlanError::Over(o) => write!(f, "{o}"),
            PlanError::File(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PlanError {}

/// The proposal that makes `rel` (usually [`CONTRACT_FILE`]) carry the section for the rules in
/// force on `today`: placed after everything else the first time, replaced in place after, and
/// taken out when no rule is in force. Every other byte stays, in the file's own encoding and line
/// ending; applying and undoing go through `sy_write`.
pub fn propose(
    root: &Path,
    rel: &str,
    rules: &[SessionRule],
    today: &str,
) -> Result<Plan, PlanError> {
    let section = section(rules, today).map_err(PlanError::Over)?;
    let path = sy_write::proposal::inside(root, rel).map_err(|e| PlanError::File(e.to_string()))?;
    let bytes = match sy_model::text::read_capped(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(PlanError::File(format!("{rel}: {e}"))),
    };
    let (text, enc) =
        sy_write::encoding::decode(&bytes).map_err(|e| PlanError::File(format!("{rel}: {e}")))?;
    let (found, span) = inspect(&text).map_err(|e| PlanError::File(format!("{rel}: {e}")))?;
    let nl = enc.ending;
    let after = match &section {
        Some(s) => place_between(&text, &s.replace('\n', nl), span, nl),
        None => remove_between(&text, span, nl),
    };
    let tokens = section.as_deref().map_or(0, |s| tokens(s) + 1);
    if after == text {
        return Ok(Plan {
            found,
            tokens,
            proposal: None,
        });
    }
    let n = rules_in_force(rules, today).map_err(PlanError::Over)?.len();
    let mut why = match n {
        0 => format!("No session rule is in force on {today}, so the section comes out."),
        1 => format!("Regenerated from the 1 session rule in force on {today} ({tokens} tokens)."),
        n => {
            format!("Regenerated from the {n} session rules in force on {today} ({tokens} tokens).")
        }
    };
    if matches!(found, Found::HandEdited { .. }) {
        why.push_str(
            " The section was edited by hand; only Synapse writes it, so this replaces the edit.",
        );
    }
    let change = sy_write::Change::new(rel, bytes, sy_write::encoding::encode(&after, enc));
    Ok(Plan {
        found,
        tokens,
        proposal: Some(sy_write::Proposal {
            title: format!("Update the contract section in {rel}"),
            why,
            changes: vec![change],
        }),
    })
}

/// Records as files: `<dir>/session-rules/*.json` and `<dir>/notices/*.json`, each checked against
/// its schema. A missing folder is no records.
pub fn load(dir: &Path) -> Result<(Vec<SessionRule>, Vec<Notice>), String> {
    let schemas = sy_model::schema::Schemas::load()?;
    fn read<T: serde::de::DeserializeOwned>(
        schemas: &sy_model::schema::Schemas,
        dir: &Path,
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
            let bytes = sy_model::text::read_capped(&p).map_err(|e| format!("{shown}: {e}"))?;
            let v: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|e| format!("{shown}: {e}"))?;
            schemas
                .validate(kind, &v)
                .map_err(|e| format!("{shown}: not a valid {kind}: {}", e.join("; ")))?;
            out.push(serde_json::from_value(v).map_err(|e| format!("{shown}: {e}"))?);
        }
        Ok(out)
    }
    Ok((
        read(&schemas, &dir.join("session-rules"), "session-rule")?,
        read(&schemas, &dir.join("notices"), "notice")?,
    ))
}

#[cfg(test)]
#[path = "contract_tests.rs"]
mod tests;
