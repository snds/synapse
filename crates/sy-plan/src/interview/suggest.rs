//! "Suggested so far" (D273 §1, SY-92): the Synapse defaults that fit the answers given so far,
//! shown beside the interview and updated as the person types.
//!
//! The catalog is Synapse's own defaults (`templates/defaults/defaults.json`), never anything from
//! the person's library (D252). The defaults every workspace gets (`personas: all`) are left out:
//! suggesting them says nothing about the answers.
//!
//! Two ways to rank, the same screens either way:
//!
//! - **The matching model** ([`sy_embed`], when its files are present): each default's name and
//!   description against each answer, by meaning. A default's score is its best cosine with any
//!   answer, in thousandths; the top [`TOP`] at or above [`FLOOR`] and within [`MARGIN`] of the
//!   best are shown, ties in the manifest's order. Same answers, same list.
//! - **Keywords** (no model): today's matching. The defaults the script's rules name for the
//!   answers' words, then the closest persona's own defaults once any answer points to one.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use sy_embed::{Model, Vector};
use sy_source::catalog::{Catalog, bundle};

use super::{Reply, Script, closest, is_skip, joined, read, scores};
use crate::defaults::{self, StarterDefault};

/// The most suggestions shown.
pub const TOP: usize = 5;

/// The lowest score (cosine, in thousandths) a default needs to be suggested by the model.
/// Below it a default shares words or tone with an answer but not its subject (tuned on the
/// fixed answers in the tests: a newsletter writer's 283 for "Ask before send" is noise).
pub const FLOOR: u32 = 300;

/// How far below the best suggestion another may be and still be shown, in thousandths. Keeps
/// a strong match from being padded out with weak ones that only cleared [`FLOOR`].
pub const MARGIN: u32 = 150;

/// The longest description read for a default.
const MAX_TEXT: usize = 400;

/// What's suggested so far, and how it was matched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "InterviewSuggested")]
pub struct Suggested {
    /// `model` (the bundled matching model) or `keywords` (no model).
    pub by: String,
    pub items: Vec<SuggestedItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "InterviewSuggestedItem")]
pub struct SuggestedItem {
    /// The default's id in `templates/defaults/defaults.json`.
    pub id: String,
    pub name: String,
    /// The part of the workspace it fills: `skill`, `check`, `filing`, `method` or `contract`.
    pub part: String,
    /// How close it is to the answers, 0 to 1000; none when matched by keywords.
    pub score: Option<u32>,
}

/// The defaults that can be suggested: every one not given to every workspace, in the
/// manifest's order.
pub fn catalog() -> Vec<&'static StarterDefault> {
    defaults::manifest()
        .defaults
        .iter()
        .filter(|d| d.personas.trim() != "all")
        .collect()
}

/// The words a default is matched by: its name, then its description (the template's
/// `description:`, or its first line of prose when it has none).
pub fn text(d: &StarterDefault) -> String {
    let about = d
        .files
        .iter()
        .filter_map(|f| f.template.as_deref())
        .find_map(defaults::template)
        .and_then(describe)
        .unwrap_or_else(|| d.gap.clone());
    let sep = if d.name.ends_with(['.', '?', '!']) {
        " "
    } else {
        ". "
    };
    let mut t = format!("{}{sep}{}", d.name, about);
    if t.chars().count() > MAX_TEXT {
        t = t.chars().take(MAX_TEXT).collect();
    }
    t
}

/// A template's own description: its frontmatter `description:`, else its first line of prose.
fn describe(template: &str) -> Option<String> {
    let mut lines = template.lines();
    let mut body: Vec<&str> = Vec::new();
    if template.starts_with("---") {
        lines.next();
        for l in lines.by_ref() {
            if l.trim() == "---" {
                break;
            }
            if let Some(v) = l.trim_start().strip_prefix("description:") {
                let v = v.trim().trim_matches('"').trim();
                if !v.is_empty() {
                    return Some(v.to_owned());
                }
            }
        }
    }
    body.extend(lines);
    body.into_iter()
        .map(str::trim)
        .find(|l| {
            !l.is_empty()
                && !l.starts_with('#')
                && !l.starts_with('|')
                && !l.starts_with("<!--")
                && !l.starts_with('>')
                && !l.starts_with('{')
                // A form's field label ("**Owner:** who decides"), not prose.
                && !l.starts_with("**")
                && !l.contains(":**")
        })
        .map(|l| l.trim_start_matches(['-', ' ']).replace("**", ""))
}

/// The answers to match, one text each: every reply that isn't a skip, then what's being typed.
fn answers(script: &Script, replies: &[Reply], draft: Option<&str>) -> Vec<String> {
    replies
        .iter()
        .map(|r| r.text.trim())
        .chain(draft.map(str::trim))
        .filter(|t| !t.is_empty() && !is_skip(script, t))
        .map(str::to_owned)
        .collect()
}

/// Each catalog default's vector, made once per model folder.
fn catalog_vectors(model: &Model) -> Result<Vec<Vector>, String> {
    static CACHE: Mutex<Option<(PathBuf, Vec<Vector>)>> = Mutex::new(None);
    let mut c = CACHE.lock().map_err(|e| e.to_string())?;
    if let Some((dir, v)) = c.as_ref()
        && dir == model.dir()
    {
        return Ok(v.clone());
    }
    let texts: Vec<String> = catalog().into_iter().map(text).collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let v = model.embed(&refs)?;
    *c = Some((model.dir().to_owned(), v.clone()));
    Ok(v)
}

/// A cosine as a whole number of thousandths, at least 0, so the order never depends on the
/// last digits of a float.
fn thousandths(c: f32) -> u32 {
    (c.max(0.0) * 1000.0).round() as u32
}

/// The model's ranking. `Err` when the model fails, so the caller falls back to keywords.
pub fn by_model(
    model: &Model,
    script: &Script,
    replies: &[Reply],
    draft: Option<&str>,
) -> Result<Suggested, String> {
    let said = answers(script, replies, draft);
    let mut items = Vec::new();
    if !said.is_empty() {
        let refs: Vec<&str> = said.iter().map(String::as_str).collect();
        let a = model.embed(&refs)?;
        let cat = catalog_vectors(model)?;
        let mut ranked: Vec<(u32, usize, &StarterDefault)> = catalog()
            .into_iter()
            .zip(&cat)
            .enumerate()
            .map(|(n, (d, v))| {
                let best = a
                    .iter()
                    .map(|x| thousandths(sy_embed::cosine(x, v)))
                    .max()
                    .unwrap_or(0);
                (best, n, d)
            })
            .filter(|(s, _, _)| *s >= FLOOR)
            .collect();
        ranked.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
        let best = ranked.first().map_or(0, |r| r.0);
        items = ranked
            .into_iter()
            .filter(|(s, _, _)| *s + MARGIN >= best)
            .take(TOP)
            .map(|(s, _, d)| item(d, Some(s)))
            .collect();
    }
    Ok(Suggested {
        by: "model".to_owned(),
        items,
    })
}

/// Today's keyword matching: the defaults the script's rules name for the answers, then the
/// closest persona's own defaults once any answer points to a persona.
pub fn by_keywords(
    script: &Script,
    catalog_: &Catalog,
    replies: &[Reply],
    draft: Option<&str>,
) -> Suggested {
    let shown = catalog();
    let can = |id: &str| shown.iter().any(|d| d.id == id);
    let mut ids: Vec<String> = Vec::new();
    let push = |id: &str, ids: &mut Vec<String>| {
        if can(id) && !ids.iter().any(|i| i == id) {
            ids.push(id.to_owned());
        }
    };
    // What's being typed counts as the current question's answer.
    let mut all: Vec<Reply> = replies.to_vec();
    if let Some(d) = draft.map(str::trim).filter(|d| !d.is_empty()) {
        let at = super::next_question(script, replies);
        if let Some((q, follow_up)) = at {
            all.push(Reply {
                question: q,
                follow_up,
                text: d.to_owned(),
            });
        }
    }
    for q in &script.questions {
        if let Some(t) = joined(&all, &q.id, script) {
            for d in read(q, &t).defaults {
                push(&d, &mut ids);
            }
        }
    }
    let pointed: BTreeMap<String, i32> = scores(script, &all);
    if pointed.values().any(|s| *s > 0) {
        let (basis, _) = closest(catalog_, script, &all);
        if let Ok(b) = bundle::bundle(catalog_, &basis) {
            for d in &b.defaults {
                push(&d.id, &mut ids);
            }
        }
    }
    let items = ids
        .iter()
        .filter_map(|id| defaults::get(id))
        .take(TOP)
        .map(|d| item(d, None))
        .collect();
    Suggested {
        by: "keywords".to_owned(),
        items,
    }
}

fn item(d: &StarterDefault, score: Option<u32>) -> SuggestedItem {
    SuggestedItem {
        id: d.id.clone(),
        name: d.name.clone(),
        part: d.part.clone(),
        score,
    }
}

/// What's suggested so far: by the model when there is one, else by keywords.
pub fn suggested(
    script: &Script,
    catalog_: &Catalog,
    replies: &[Reply],
    model: Option<&Model>,
    draft: Option<&str>,
) -> Suggested {
    if let Some(m) = model {
        match by_model(m, script, replies, draft) {
            Ok(s) => return s,
            Err(e) => eprintln!("matching model: {e}; matching by keywords instead"),
        }
    }
    by_keywords(script, catalog_, replies, draft)
}

#[cfg(test)]
#[path = "suggest_tests.rs"]
mod tests;
