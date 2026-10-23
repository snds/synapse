//! The harness lint and supply coverage (Stage H, H1; item 7).
//!
//! **The lint:** a harness is portable (D118), so its text names no path, brand, person or model.
//! Every string in the harness is read. A path is a file extension, a folder with a slash, or a
//! home or drive prefix. Brands and model names come from a short built-in list; people are the
//! names the caller passes (a workspace's owner and team), and a person check's `who` must be a
//! role word, never a name. Standards (WCAG, APCA) and generic words aren't brands.
//!
//! **Coverage:** for each harness, how much of its supply resolves in one workspace, and which
//! criteria have no supply at all here (every workspace-bound selector a gap).

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use crate::model::{Check, Harness};
use crate::resolve::{State, Workspace, resolve};

/// Tool and company names a portable harness shouldn't carry. A workspace that wants a brand
/// binds it through its own values or files, never the harness. Names that are also everyday
/// words (a text cursor, a linear scale, to sketch) are left out, so the lint doesn't fire on
/// prose.
pub const BRANDS: &[&str] = &[
    "adobe",
    "anthropic",
    "apple",
    "atlassian",
    "canva",
    "confluence",
    "figma",
    "framer",
    "github",
    "google",
    "jira",
    "material design",
    "microsoft",
    "miro",
    "obsidian",
    "openai",
    "penpot",
    "storybook",
    "tailwind",
    "windsurf",
    "zeplin",
];

/// Model and model-family names: a harness outlives any one model.
pub const MODELS: &[&str] = &[
    "chatgpt", "claude", "codex", "copilot", "deepseek", "fable", "gemini", "gpt", "grok", "haiku",
    "llama", "mistral", "opus", "qwen", "sonnet",
];

/// Who a person check may name: roles, never people.
pub const ROLES: &[&str] = &[
    "owner",
    "reviewer",
    "author",
    "lead",
    "editor",
    "approver",
    "maintainer",
    "requester",
];

static PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        \.(md|mdx|json|jsonl|ya?ml|toml|txt|py|rs|ts|tsx|js|css|html|svg|png|fig)\b
        | (^|[\s(`'\x22])(~|\.{1,2})?/[\w.-]+
        | \b[\w.-]+/[\w.-]+/
        | \b\d{2}-[a-z][\w-]*/
        | \b[A-Za-z]:\\
        ",
    )
    .expect("valid pattern")
});

/// One lint finding: where (a JSON pointer into the harness), what kind, and the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub at: String,
    /// `path`, `brand`, `model` or `person`.
    pub kind: String,
    pub text: String,
}

fn word_at(hay: &str, word: &str) -> bool {
    let lower = hay.to_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(word) {
        let start = from + i;
        let end = start + word.len();
        let before = lower[..start].chars().next_back();
        let after = lower[end..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if edge(before) && edge(after) {
            return true;
        }
        from = end;
    }
    false
}

fn walk(v: &Value, at: &str, out: &mut Vec<(String, String)>) {
    match v {
        Value::String(s) => out.push((at.to_owned(), s.clone())),
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                walk(x, &format!("{at}/{i}"), out);
            }
        }
        Value::Object(m) => {
            for (k, x) in m {
                walk(x, &format!("{at}/{k}"), out);
            }
        }
        _ => {}
    }
}

/// Lints one harness. `people` are names to refuse (a workspace's owner and team); the lint
/// always refuses a person check whose `who` isn't a role word.
pub fn lint(h: &Harness, people: &[String]) -> Vec<Finding> {
    let value = serde_json::to_value(h).expect("a harness serializes");
    let mut strings = Vec::new();
    walk(&value, "", &mut strings);
    let mut out = Vec::new();
    for (at, s) in &strings {
        if let Some(m) = PATH.find(s) {
            out.push(Finding {
                at: at.clone(),
                kind: "path".to_owned(),
                text: m.as_str().trim().to_owned(),
            });
        }
        for (kind, list) in [("brand", BRANDS), ("model", MODELS)] {
            for w in list.iter().filter(|w| word_at(s, w)) {
                out.push(Finding {
                    at: at.clone(),
                    kind: kind.to_owned(),
                    text: (*w).to_owned(),
                });
            }
        }
        for p in people.iter().filter(|p| !p.trim().is_empty()) {
            if word_at(s, &p.trim().to_lowercase()) {
                out.push(Finding {
                    at: at.clone(),
                    kind: "person".to_owned(),
                    text: p.trim().to_owned(),
                });
            }
        }
    }
    for (i, c) in h.criteria.iter().enumerate() {
        if let Check::Person { who } = &c.check
            && !ROLES.contains(&who.trim().to_lowercase().as_str())
        {
            out.push(Finding {
                at: format!("/criteria/{i}/check/who"),
                kind: "person".to_owned(),
                text: format!("`{who}` isn't a role ({})", ROLES.join(", ")),
            });
        }
    }
    out.sort_by(|a, b| (&a.at, &a.kind, &a.text).cmp(&(&b.at, &b.kind, &b.text)));
    out.dedup();
    out
}

/// One harness's supply in one workspace.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Coverage {
    pub harness: String,
    pub version: u32,
    pub hub: Option<String>,
    pub resolved: usize,
    pub gaps: usize,
    pub task_bound: usize,
    pub project_bound: usize,
    /// Resolved over workspace-bound (resolved plus gaps).
    pub supply_resolution: f64,
    /// Criteria whose every workspace-bound selector is a gap: nothing here supplies them.
    pub unsupplied: Vec<String>,
}

/// Coverage for each harness in `library` on `ws`, in library order.
pub fn coverage(library: &[Harness], ws: &Workspace) -> Vec<Coverage> {
    library
        .iter()
        .map(|h| {
            let r = resolve(h, ws);
            let unsupplied = r
                .criteria
                .iter()
                .filter(|c| {
                    let bound: Vec<_> = c
                        .supply
                        .iter()
                        .filter(|b| matches!(b.state, State::Resolved | State::Gap))
                        .collect();
                    !bound.is_empty() && bound.iter().all(|b| b.state == State::Gap)
                })
                .map(|c| c.id.clone())
                .collect();
            Coverage {
                harness: r.harness.clone(),
                version: r.version,
                hub: r.hub.clone(),
                resolved: r.resolved,
                gaps: r.gaps,
                task_bound: r.task_bound,
                project_bound: r.project_bound,
                supply_resolution: r.supply_resolution(),
                unsupplied,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_found_and_prose_is_not() {
        for s in [
            "read 03-skills/ui/SKILL.md first",
            "see ~/Projects/x",
            "the file tokens.json",
            "C:\\work",
            "under 08-knowledge/design/",
        ] {
            assert!(PATH.is_match(s), "{s}");
        }
        for s in [
            "light and dark, and/or high contrast",
            "Lc 75 for body text",
            "every state: hover, focus, pressed",
        ] {
            assert!(!PATH.is_match(s), "{s}");
        }
    }

    #[test]
    fn brands_match_whole_words() {
        assert!(word_at("Built in Figma.", "figma"));
        assert!(!word_at("a configuration", "figma"));
        assert!(!word_at("a figmatic idea", "figma"));
        assert!(word_at("use Material Design", "material design"));
    }
}
