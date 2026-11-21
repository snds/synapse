//! The interview engine (Stage L item L6.2; plan 18 §7.2, D243, D263, X16; screens SY-82, SY-84).
//!
//! A live agent follows a recommended script, asks a follow-up only when an answer is vague, and
//! keeps within about 15 minutes. Completing it builds a setup tailored from the answers, with no
//! persona pick (D263). The parts:
//!
//! - **The script is data** ([`Script`], `templates/interview/script.json`): the questions in
//!   order, when an answer counts as vague, the follow-up for it, and the rules that turn words in
//!   an answer into Create's spec fields, persona signals and Synapse defaults. It also says when to
//!   suggest skipping to a starter persona.
//! - **The next step is computed, not chosen by the agent** ([`next`]): from the replies so far,
//!   the next question or follow-up, the progress and the minutes left. The agent's part is to say
//!   that step in its own words ([`request`], [`context`], [`phrasing`]); the script and the
//!   answers reach it as fenced data, never as instructions.
//! - **Every answer maps to the spec deterministically** ([`tailor`]): the same replies always make
//!   the same spec, so the result is tested with no model. The closest persona is the base the
//!   setup starts from ([`crate::start::apply`]); the answers add to it. Each part of the setup
//!   says which answer it came from (SY-84).
//! - **Suggested so far** ([`suggest`], SY-92, D273): Synapse's own defaults that fit the answers,
//!   ranked by the bundled matching model when its files are present, else by the script's
//!   keywords. Every step carries them.
//! - **The timing model** ([`timing`]) estimates the person's own time: reading each question,
//!   thinking, typing and waiting for the agent, plus the steps around the interview. The progress
//!   panel's minutes left and the X16 harness both use it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sy_source::catalog::bundle;
use sy_source::catalog::{Catalog, Part};

use crate::start::{self, Person, Start, Started};

const SCRIPT: &str = include_str!("../../../templates/interview/script.json");

/// The recommended script.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub version: u32,
    #[serde(default)]
    pub description: String,
    /// The interview's budget, in minutes of the person's time.
    pub budget_minutes: u32,
    /// The most follow-ups in one interview; at most one per question.
    pub max_follow_ups: u32,
    /// A whole answer that is one of these is a skip.
    #[serde(default)]
    pub skip_words: Vec<String>,
    pub timing: Timing,
    pub suggest: Suggest,
    pub questions: Vec<Question>,
}

/// The person-time model (X16).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    pub reading_wpm: f64,
    pub typing_cpm: f64,
    pub think_seconds: f64,
    /// How long the person waits for the agent to say each question.
    pub wait_seconds: f64,
    /// A usual answer's length, for the minutes left.
    pub typical_answer_chars: f64,
    /// The steps around the interview that count toward reaching the baseline.
    #[serde(default)]
    pub around: Vec<Around>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Around {
    pub step: String,
    pub seconds: f64,
}

/// When to suggest skipping to a starter persona.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suggest {
    /// After this many skipped questions in a row.
    pub skips_in_a_row: usize,
    /// Once the estimate of time used passes the budget.
    pub over_budget: bool,
    /// When an answer says one of these ("just set it up").
    #[serde(default)]
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    /// The topic as the script panel lists it.
    pub topic: String,
    /// The question as written; the agent says it in its own words.
    pub ask: String,
    #[serde(default)]
    pub follow_up: Option<String>,
    pub vague: Vague,
    /// The answer's own words go in this spec field.
    #[serde(default)]
    pub raw: Option<Raw>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Named items found in the answer make an inline list.
    #[serde(default)]
    pub list: Option<ListTo>,
    /// Web links in the answer make an inline list.
    #[serde(default)]
    pub links: Option<Items>,
    /// The answer, split into items, makes an inline list of things never to do.
    #[serde(default)]
    pub banned: Option<Items>,
}

/// When an answer is vague enough to ask the follow-up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vague {
    /// Fewer words than this.
    pub min_words: usize,
    /// No rule, list item or link matched.
    pub needs_match: bool,
    /// Two personas are equally likely from this answer.
    pub ambiguous: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Raw {
    pub key: String,
    pub max: usize,
    /// Only the answer's first clause (up to a comma, full stop or semicolon).
    #[serde(default)]
    pub first_clause: bool,
}

/// Words in an answer and what they set. A word ending in `*` matches any word it starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub when: Vec<String>,
    #[serde(default)]
    pub set: BTreeMap<String, String>,
    #[serde(default)]
    pub personas: BTreeMap<String, i32>,
    #[serde(default)]
    pub defaults: Vec<String>,
    /// What the setup's table says this rule gives.
    #[serde(default)]
    pub gives: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListTo {
    pub key: String,
    /// The first item named also goes here.
    #[serde(default)]
    pub first: Option<String>,
    /// Each item's id and the words that name it.
    pub items: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Items {
    pub key: String,
    pub max_items: usize,
    #[serde(default)]
    pub max: Option<usize>,
}

impl Script {
    /// The script this build carries.
    pub fn builtin() -> Result<Script, String> {
        Script::parse(SCRIPT)
    }

    pub fn parse(text: &str) -> Result<Script, String> {
        let s: Script =
            serde_json::from_str(text).map_err(|e| format!("the interview script: {e}"))?;
        s.check()?;
        Ok(s)
    }

    /// The script's own sense: unique ids, a budget, words to match.
    pub fn check(&self) -> Result<(), String> {
        if self.questions.is_empty() {
            return Err("the interview script has no questions".to_owned());
        }
        if self.budget_minutes == 0 {
            return Err("the interview script has no budget".to_owned());
        }
        let mut seen = std::collections::BTreeSet::new();
        for q in &self.questions {
            if !seen.insert(q.id.as_str()) {
                return Err(format!("the interview script asks {} twice", q.id));
            }
            if q.rules.iter().any(|r| r.when.is_empty()) {
                return Err(format!("a rule in {} has no words to match", q.id));
            }
        }
        Ok(())
    }

    fn question(&self, id: &str) -> Option<&Question> {
        self.questions.iter().find(|q| q.id == id)
    }
}

/// One reply the person gave: to a question, or to its follow-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "InterviewReply")]
pub struct Reply {
    pub question: String,
    #[serde(default)]
    pub follow_up: bool,
    pub text: String,
}

/// The next thing the interview does.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "InterviewStep")]
pub struct Step {
    /// `ask`, or `done` when every question has its answer.
    pub kind: String,
    /// The question's id; none when done.
    pub question: Option<String>,
    pub follow_up: bool,
    /// The script's own words for it: what is shown when no agent says it.
    pub text: String,
    pub progress: Progress,
    /// Skip to this starter persona: the script's suggestion, when it makes one.
    pub suggest: Option<Suggestion>,
    /// The Synapse defaults that fit the answers so far (SY-92's "Suggested so far"), by the
    /// matching model when it's present, else by keywords ([`suggest`]).
    pub suggested: suggest::Suggested,
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "InterviewProgress")]
pub struct Progress {
    /// The question being asked, counted from 1 (the total when done).
    pub current: u32,
    pub total: u32,
    pub answered: u32,
    pub follow_ups: u32,
    /// Each topic with its state: `done`, `skipped`, `current` or `next`.
    pub topics: Vec<Topic>,
    /// The estimate of the person's time used so far, and left, in seconds.
    pub used_seconds: u32,
    pub left_seconds: u32,
    pub budget_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "InterviewTopic")]
pub struct Topic {
    pub id: String,
    pub topic: String,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "InterviewSuggestion")]
pub struct Suggestion {
    /// The persona to skip to: the closest so far.
    pub persona: String,
    /// `skips`, `over-budget` or `asked`.
    pub why: String,
}

// ---- Matching -------------------------------------------------------------------------------

/// An answer's words, lowercase, with the punctuation between them gone.
pub(crate) fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '/' || c == '\''))
        .map(|w| w.trim_matches(['-', '\'', '/']).to_owned())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Whether `term` is in the answer: a word or phrase, each word whole, or starting a word when it
/// ends in `*`. The position of its first word, for quoting.
fn find(ws: &[String], term: &str) -> Option<usize> {
    let parts: Vec<String> = term.split_whitespace().map(str::to_lowercase).collect();
    if parts.is_empty() || parts.len() > ws.len() {
        return None;
    }
    let one = |w: &str, p: &str| match p.strip_suffix('*') {
        Some(stem) => w.starts_with(stem),
        None => w == p,
    };
    (0..=ws.len() - parts.len())
        .find(|&i| parts.iter().enumerate().all(|(k, p)| one(&ws[i + k], p)))
}

pub(crate) fn matches(ws: &[String], terms: &[String]) -> Option<(usize, String)> {
    terms
        .iter()
        .filter_map(|t| find(ws, t).map(|at| (at, t.clone())))
        .min_by_key(|(at, _)| *at)
}

/// Whether a reply is a skip: nothing, or one of the script's skip words.
pub fn is_skip(script: &Script, text: &str) -> bool {
    let t = text
        .trim()
        .trim_end_matches(['.', '!'])
        .trim()
        .to_lowercase();
    t.is_empty() || script.skip_words.contains(&t)
}

/// One question's answer: the reply, and its follow-up's, as one text.
fn answer_of(replies: &[Reply], id: &str) -> (Option<String>, Option<String>) {
    let main = replies
        .iter()
        .rev()
        .find(|r| r.question == id && !r.follow_up)
        .map(|r| r.text.clone());
    let follow = replies
        .iter()
        .rev()
        .find(|r| r.question == id && r.follow_up)
        .map(|r| r.text.clone());
    (main, follow)
}

/// What one answer gives, before it is merged into the spec.
#[derive(Debug, Clone, Default, PartialEq)]
struct Read {
    set: BTreeMap<String, String>,
    personas: BTreeMap<String, i32>,
    defaults: Vec<String>,
    gives: Vec<String>,
    /// The first matched term's place in the answer, for the quote.
    quote_at: Option<usize>,
    matched: bool,
}

/// A text made safe for a profile field: one line, no YAML or list marks, within `max` chars.
pub fn clean(text: &str, max: usize) -> String {
    let one: String = text
        .chars()
        .map(|c| match c {
            '\n' | '\r' | '\t' => ' ',
            ':' => '-',
            '[' | ']' | '{' | '}' | '#' | '"' | '`' | '|' | '>' | '<' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let one = one.split_whitespace().collect::<Vec<_>>().join(" ");
    cap(&one, max)
}

fn cap(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out = out.trim_end().to_owned();
    out.push('…');
    out
}

/// The answer's first clause.
fn first_clause(text: &str) -> &str {
    text.split(['.', ',', ';', '\n', '!', '?'])
        .map(str::trim)
        .find(|c| !c.is_empty())
        .unwrap_or("")
}

/// The web links in an answer, as written, http and https only.
pub fn links_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.split_whitespace() {
        let w =
            w.trim_matches(|c: char| matches!(c, '(' | ')' | '<' | '>' | ',' | ';' | '"' | '\''));
        let w = w.trim_end_matches(['.', '!', '?']);
        let lower = w.to_lowercase();
        if (lower.starts_with("https://") || lower.starts_with("http://"))
            && w.len() > "https://".len()
            && !w.contains(['[', ']', '{', '}', '|', '`'])
            && !out.iter().any(|o| o == w)
        {
            out.push(w.to_owned());
        }
    }
    out
}

/// The things never to do, one per clause or "and".
fn banned_in(text: &str, max_items: usize, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in text.split([',', ';', '\n', '.']) {
        for p in part.split(" and ").flat_map(|p| p.split(" or ")) {
            let c = clean(p, max).replace(',', " ");
            let c = c.trim().trim_start_matches("never ").trim();
            if c.split_whitespace().count() >= 1 && !out.iter().any(|o| o.eq_ignore_ascii_case(c)) {
                let mut c = c.to_owned();
                if let Some(f) = c.get(..1) {
                    c = f.to_uppercase() + &c[1..];
                }
                out.push(c);
            }
        }
    }
    out.truncate(max_items);
    out
}

fn list_value(items: &[String]) -> String {
    format!("[{}]", items.join(", "))
}

/// What one question's answer gives.
fn read(q: &Question, text: &str) -> Read {
    let ws = words(text);
    let mut r = Read::default();
    for rule in &q.rules {
        if let Some((at, _)) = matches(&ws, &rule.when) {
            r.matched = true;
            r.quote_at = Some(r.quote_at.map_or(at, |a| a.min(at)));
            for (k, v) in &rule.set {
                r.set.entry(k.clone()).or_insert_with(|| v.clone());
            }
            for (p, w) in &rule.personas {
                *r.personas.entry(p.clone()).or_default() += w;
            }
            for d in &rule.defaults {
                if !r.defaults.contains(d) {
                    r.defaults.push(d.clone());
                }
            }
            if let Some(g) = &rule.gives
                && !r.gives.contains(g)
            {
                r.gives.push(g.clone());
            }
        }
    }
    if let Some(l) = &q.list {
        let mut found: Vec<(usize, String)> = l
            .items
            .iter()
            .filter_map(|(id, terms)| matches(&ws, terms).map(|(at, _)| (at, id.clone())))
            .collect();
        found.sort();
        if !found.is_empty() {
            r.matched = true;
            r.quote_at = Some(found[0].0);
            let ids: Vec<String> = found.iter().map(|(_, id)| id.clone()).collect();
            if let Some(first) = &l.first {
                r.set.insert(first.clone(), ids[0].clone());
            }
            r.set.insert(l.key.clone(), list_value(&ids));
        }
    }
    if let Some(l) = &q.links {
        let mut links = links_in(text);
        links.truncate(l.max_items);
        if !links.is_empty() {
            r.matched = true;
            r.set.insert(l.key.clone(), list_value(&links));
        }
    }
    if let Some(b) = &q.banned {
        let items = banned_in(text, b.max_items, b.max.unwrap_or(80));
        if !items.is_empty() {
            r.set.insert(b.key.clone(), list_value(&items));
        }
    }
    if let Some(raw) = &q.raw {
        let t = if raw.first_clause {
            first_clause(text)
        } else {
            text
        };
        let v = clean(t, raw.max);
        if !v.is_empty() {
            r.set.entry(raw.key.clone()).or_insert(v);
        }
    }
    r
}

/// Whether a question's answer needs its follow-up.
fn vague(q: &Question, text: &str) -> bool {
    if q.follow_up.is_none() {
        return false;
    }
    let ws = words(text);
    if ws.len() < q.vague.min_words {
        return true;
    }
    let r = read(q, text);
    if q.vague.needs_match && !r.matched {
        return true;
    }
    if q.vague.ambiguous {
        let mut scores: Vec<i32> = r.personas.values().copied().filter(|s| *s > 0).collect();
        scores.sort_unstable_by(|a, b| b.cmp(a));
        if scores.len() >= 2 && scores[0] == scores[1] {
            return true;
        }
    }
    false
}

// ---- The next step ------------------------------------------------------------------------------

/// The persona scores from every answer so far, with the everyday persona's tie-break order.
fn scores(script: &Script, replies: &[Reply]) -> BTreeMap<String, i32> {
    let mut out: BTreeMap<String, i32> = BTreeMap::new();
    for q in &script.questions {
        // The follow-up was asked to settle a vague or mixed answer, so its words count double.
        let (main, follow) = answer_of(replies, &q.id);
        for (text, weight) in [(main, 1), (follow, 2)] {
            let Some(t) = text.filter(|t| !is_skip(script, t)) else {
                continue;
            };
            for (p, w) in read(q, &t).personas {
                *out.entry(p).or_default() += w * weight;
            }
        }
    }
    out
}

/// A question's answer as one text, or none when it was skipped or isn't given yet.
fn joined(replies: &[Reply], id: &str, script: &Script) -> Option<String> {
    let (main, follow) = answer_of(replies, id);
    let parts: Vec<String> = [main, follow]
        .into_iter()
        .flatten()
        .filter(|t| !is_skip(script, t))
        .collect();
    let mut out = String::new();
    for p in parts {
        let p = p.trim();
        if !out.is_empty() {
            out.push_str(if out.ends_with(['.', '!', '?']) {
                " "
            } else {
                ". "
            });
        }
        out.push_str(p);
    }
    (!out.is_empty()).then_some(out)
}

/// The closest persona: the highest score, ties to the lower number; the everyday persona when
/// nothing points anywhere (18a §3: the default when the interview can't tell). The runner-up too.
pub fn closest(catalog: &Catalog, script: &Script, replies: &[Reply]) -> (String, Option<String>) {
    closest_with(catalog, script, replies, &BTreeMap::new())
}

/// [`closest`], with more persona weight from outside the answers: the public-work findings the
/// person kept (L6.3, [`Extra::scores`]).
pub fn closest_with(
    catalog: &Catalog,
    script: &Script,
    replies: &[Reply],
    extra: &BTreeMap<String, i32>,
) -> (String, Option<String>) {
    let mut s = scores(script, replies);
    for (p, w) in extra {
        *s.entry(p.clone()).or_default() += w;
    }
    let mut ranked: Vec<(i32, u32, String)> = s
        .iter()
        .filter(|(_, w)| **w > 0)
        .filter_map(|(id, w)| catalog.persona(id).map(|p| (*w, p.number, p.id.clone())))
        .filter(|(_, n, _)| *n > 0)
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let fallback = bundle::bundles(catalog)
        .into_iter()
        .find(|b| b.default)
        .map(|b| b.id)
        .unwrap_or_else(|| "everyday".to_owned());
    match ranked.as_slice() {
        [] => (fallback, None),
        [one] => (one.2.clone(), None),
        [one, two, ..] => (one.2.clone(), Some(two.2.clone())),
    }
}

/// The person's seconds for one step: reading it, thinking, typing the reply, waiting for the
/// agent to say the next.
pub(crate) fn step_seconds(t: &Timing, question: &str, reply_chars: usize) -> f64 {
    let read = question.split_whitespace().count() as f64 / t.reading_wpm * 60.0;
    let typing = reply_chars as f64 / t.typing_cpm * 60.0;
    read + t.think_seconds + typing + t.wait_seconds
}

/// The next step from the replies so far: the first question without an answer, or the
/// follow-up of a vague one, within the follow-up limit. Its suggestions come from the bundled
/// matching model when its files are present ([`sy_embed::shared`]), else from keywords.
pub fn next(script: &Script, catalog: &Catalog, replies: &[Reply]) -> Step {
    next_with(script, catalog, replies, sy_embed::shared(), None)
}

/// The question being asked next, and whether it's the follow-up: none when done.
fn at(script: &Script, replies: &[Reply]) -> Option<(usize, bool)> {
    let follow_ups: u32 = replies.iter().filter(|r| r.follow_up).count() as u32;
    for (n, q) in script.questions.iter().enumerate() {
        let (main, follow) = answer_of(replies, &q.id);
        match main {
            None => return Some((n, false)),
            Some(text) => {
                if follow.is_none()
                    && !is_skip(script, &text)
                    && follow_ups < script.max_follow_ups
                    && vague(q, &text)
                {
                    return Some((n, true));
                }
            }
        }
    }
    None
}

/// [`at`], as the question's id.
fn next_question(script: &Script, replies: &[Reply]) -> Option<(String, bool)> {
    at(script, replies).map(|(n, f)| (script.questions[n].id.clone(), f))
}

/// [`next`] with the matching model given (or none, for keywords only) and the answer being
/// typed (`draft`), which counts toward the suggestions only.
pub fn next_with(
    script: &Script,
    catalog: &Catalog,
    replies: &[Reply],
    model: Option<&sy_embed::Model>,
    draft: Option<&str>,
) -> Step {
    let t = &script.timing;
    let follow_ups: u32 = replies.iter().filter(|r| r.follow_up).count() as u32;
    let mut used = 0.0;
    for r in replies {
        let q = script.question(&r.question);
        let asked = q
            .map(|q| {
                if r.follow_up {
                    q.follow_up.clone().unwrap_or_default()
                } else {
                    q.ask.clone()
                }
            })
            .unwrap_or_default();
        used += step_seconds(t, &asked, r.text.chars().count());
    }
    let at = at(script, replies);
    let total = script.questions.len() as u32;
    let answered = script
        .questions
        .iter()
        .filter(|q| answer_of(replies, &q.id).0.is_some())
        .count() as u32;
    let topics = script
        .questions
        .iter()
        .enumerate()
        .map(|(n, q)| {
            let main = answer_of(replies, &q.id).0;
            let state = match (at, main) {
                (Some((i, _)), _) if i == n => "current",
                (_, Some(t)) if is_skip(script, &t) => "skipped",
                (_, Some(_)) => "done",
                _ => "next",
            };
            Topic {
                id: q.id.clone(),
                topic: q.topic.clone(),
                state: state.to_owned(),
            }
        })
        .collect();
    // What's left: each question not answered yet, at a usual answer's length.
    let left: f64 = script
        .questions
        .iter()
        .filter(|q| answer_of(replies, &q.id).0.is_none())
        .map(|q| step_seconds(t, &q.ask, t.typical_answer_chars as usize))
        .sum::<f64>()
        + match at {
            Some((n, true)) => step_seconds(
                t,
                script.questions[n].follow_up.as_deref().unwrap_or(""),
                t.typical_answer_chars as usize,
            ),
            _ => 0.0,
        };
    let budget = script.budget_minutes as f64 * 60.0;
    let progress = Progress {
        current: at.map_or(total, |(n, _)| n as u32 + 1),
        total,
        answered,
        follow_ups,
        topics,
        used_seconds: used.round() as u32,
        left_seconds: left.round() as u32,
        budget_seconds: budget as u32,
    };
    let suggest = suggestion(script, catalog, replies, used, budget);
    let suggested = suggest::suggested(script, catalog, replies, model, draft);
    match at {
        None => Step {
            kind: "done".to_owned(),
            question: None,
            follow_up: false,
            text: String::new(),
            progress,
            suggest: None,
            suggested,
        },
        Some((n, follow)) => {
            let q = &script.questions[n];
            Step {
                kind: "ask".to_owned(),
                question: Some(q.id.clone()),
                follow_up: follow,
                text: if follow {
                    q.follow_up.clone().unwrap_or_default()
                } else {
                    q.ask.clone()
                },
                progress,
                suggest,
                suggested,
            }
        }
    }
}

/// The script's suggestion to skip to a persona: after a run of skips, once over budget, or when
/// the person asks for it in so many words.
fn suggestion(
    script: &Script,
    catalog: &Catalog,
    replies: &[Reply],
    used: f64,
    budget: f64,
) -> Option<Suggestion> {
    let s = &script.suggest;
    let mains: Vec<&Reply> = replies.iter().filter(|r| !r.follow_up).collect();
    let run = mains
        .iter()
        .rev()
        .take_while(|r| is_skip(script, &r.text))
        .count();
    let asked = replies.iter().any(|r| {
        let ws = words(&r.text);
        s.words.iter().any(|w| find(&ws, w).is_some())
    });
    let why = if s.skips_in_a_row > 0 && run >= s.skips_in_a_row {
        "skips"
    } else if s.over_budget && used > budget {
        "over-budget"
    } else if asked {
        "asked"
    } else {
        return None;
    };
    Some(Suggestion {
        persona: closest(catalog, script, replies).0,
        why: why.to_owned(),
    })
}

// ---- The agent's part ---------------------------------------------------------------------------

/// What the agent is asked to do for one step. The script and the answers are in the context, as
/// data; only the step's id and kind are named here.
pub fn request(step: &Step) -> String {
    match (step.question.as_deref(), step.follow_up) {
        (None, _) => {
            "The interview is complete. Thank the person in one short sentence. Ask nothing more."
                .to_owned()
        }
        (Some(id), follow) => {
            let which = if follow {
                format!("the follow-up of question `{id}`, because their answer to it was vague")
            } else {
                format!("question `{id}`")
            };
            format!(
                "You are running a short setup interview, following the script in the data above. Ask the person {which}, in your own words: plain, friendly, one or two short sentences. If an earlier answer helps, refer to it briefly. Ask only that one question. Don't answer for them, don't ask anything the script doesn't, don't use any tool, and reply with the question only."
            )
        }
    }
}

/// The run's context: the script and the replies so far, each fenced as data by `fence` (the
/// service passes its `read` tool's bounds, LS1).
pub fn context(script: &Script, replies: &[Reply], fence: &dyn Fn(&str, &str) -> String) -> String {
    let questions: Vec<serde_json::Value> = script
        .questions
        .iter()
        .map(|q| serde_json::json!({"id": q.id, "topic": q.topic, "ask": q.ask, "follow_up": q.follow_up}))
        .collect();
    let script_text = serde_json::to_string_pretty(&serde_json::json!({
        "budget_minutes": script.budget_minutes,
        "questions": questions,
    }))
    .unwrap_or_default();
    let answers = serde_json::to_string_pretty(replies).unwrap_or_default();
    format!(
        "This chat is a setup interview with someone who is starting a workspace. The script and their answers so far are below.\n\n{}\n\n{}",
        fence("interview/script.json", &script_text),
        fence("interview/answers.json", &answers),
    )
}

/// What the person sees from the agent's reply: its first few sentences, one paragraph, or the
/// script's own words when the reply is empty or runs long.
pub fn phrasing(answer: &str, step: &Step) -> String {
    let one = answer
        .trim()
        .trim_matches('"')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if one.is_empty() || one.chars().count() > 400 || !one.contains('?') && step.question.is_some()
    {
        return step.text.clone();
    }
    one
}

// ---- The tailored setup -------------------------------------------------------------------------

/// One row of SY-84's table: a part of the setup, what it gives, and the answer it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "TailoredRow")]
pub struct Row {
    /// `contract`, `method`, `skills`, `filing`, `connectors`, `checks` or `about`.
    pub part: String,
    pub gives: String,
    /// The answer's words it came from; none when the question was skipped.
    pub from: Option<String>,
    /// The question it came from.
    pub question: String,
}

/// The setup's size (SY-84's right column).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "TailoredSize")]
pub struct Size {
    pub skills: u32,
    pub base_skills: u32,
    pub sources: u32,
    /// Every source is licensed: always true from the catalog, said rather than assumed.
    pub licensed: bool,
    /// Synapse defaults added by the answers, beyond the closest persona's.
    pub added_defaults: Vec<String>,
}

/// The interview's result: Create's spec and its catalog items, the table and the size.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tailored {
    pub started: Started,
    /// The persona the setup starts from, named only as context (D263: no pick).
    pub closest: String,
    pub closest_name: String,
    pub runner_up: Option<String>,
    pub rows: Vec<Row>,
    pub size: Size,
}

/// The words around an answer's first matched term, as the table quotes it.
fn quote(text: &str, at: Option<usize>) -> String {
    let clauses: Vec<&str> = text
        .split(['.', ',', ';', '\n', '!', '?'])
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    let pick = at
        .and_then(|at| {
            // The clause holding the at-th word.
            let mut seen = 0;
            clauses.iter().find(|c| {
                seen += words(c).len();
                seen > at
            })
        })
        .or(clauses.first())
        .copied()
        .unwrap_or("");
    let c = clean(pick, 40);
    let mut c = c;
    if let Some(f) = c.get(..1) {
        c = f.to_uppercase() + &c[1..];
    }
    c
}

/// What shapes the setup beyond the answers: the public-work findings the person kept, or the
/// short bio they pasted instead (L6.3; built by [`crate::research::shaped`]). Empty by default.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Extra {
    /// More weight for the closest persona.
    pub scores: BTreeMap<String, i32>,
    /// Profile fields, over the answers' (`contexts.public.found`, `contexts.public.bio`).
    pub set: BTreeMap<String, String>,
    /// The `about` row's "what you get" and "from your answer", in place of the links count.
    pub about: Option<(String, Option<String>)>,
}

/// The replies made into Create's spec, deterministically. The closest persona's bundle is the
/// base ([`start::apply`]); the answers' fields, defaults and rows go on top.
pub fn tailor(
    script: &Script,
    catalog: &Catalog,
    replies: &[Reply],
    person: &Person,
) -> Result<Tailored, String> {
    tailor_with(script, catalog, replies, person, &Extra::default())
}

/// [`tailor`], with what the person kept from their public work on top (L6.3).
pub fn tailor_with(
    script: &Script,
    catalog: &Catalog,
    replies: &[Reply],
    person: &Person,
    extra: &Extra,
) -> Result<Tailored, String> {
    let (basis, runner_up) = closest_with(catalog, script, replies, &extra.scores);
    let mut started = start::spec(
        catalog,
        &Start::Persona {
            persona: basis.clone(),
        },
        person,
    )?;
    started.spec.id = format!("{}-tailored", started.spec.handle);
    let b = bundle::bundle(catalog, &basis)?;
    let own: Vec<String> = b.defaults.iter().map(|d| d.id.clone()).collect();

    let mut reads: BTreeMap<String, (Read, Option<String>)> = BTreeMap::new();
    for q in &script.questions {
        let text = joined(replies, &q.id, script);
        let r = text.as_deref().map(|t| read(q, t)).unwrap_or_default();
        for (k, v) in &r.set {
            started
                .spec
                .set
                .entry(k.clone())
                .or_insert_with(|| v.clone());
        }
        for d in &r.defaults {
            if !started.spec.defaults.contains(d) {
                started.spec.defaults.push(d.clone());
            }
        }
        reads.insert(q.id.clone(), (r, text));
    }
    for (k, v) in &extra.set {
        started.spec.set.insert(k.clone(), v.clone());
    }
    // The defaults resolve, or the script names one that doesn't exist.
    crate::defaults::resolve(&started.spec.defaults)?;
    let added: Vec<String> = started
        .spec
        .defaults
        .iter()
        .filter(|d| !own.contains(d))
        .cloned()
        .collect();

    let from = |id: &str| -> Option<String> {
        reads
            .get(id)
            .and_then(|(r, t)| t.as_deref().map(|t| quote(t, r.quote_at)))
    };
    let gives_of = |id: &str| -> Vec<String> {
        reads
            .get(id)
            .map(|(r, _)| r.gives.clone())
            .unwrap_or_default()
    };
    let on = |parts: &[Part]| -> Vec<String> {
        b.items
            .iter()
            .filter(|i| i.on && !i.base && parts.contains(&i.part))
            .map(|i| i.name.clone())
            .collect()
    };
    let list = |names: &[String], n: usize| -> String {
        let mut s = names.iter().take(n).cloned().collect::<Vec<_>>().join(", ");
        if names.len() > n {
            s.push('…');
        }
        s
    };
    let skills = b.counts.skills as u32;
    let base_skills = b
        .items
        .iter()
        .filter(|i| i.on && i.base && matches!(i.part, Part::Skill | Part::Method))
        .count() as u32;
    let mut rows = Vec::new();
    let contract_from = if reads.get("never").is_some_and(|(_, t)| t.is_some()) {
        "never"
    } else {
        "remember"
    };
    let mut contract = "AGENTS.md: who you are, your tone, what you never allow".to_owned();
    for g in gives_of("never").iter().chain(gives_of("ship").iter()) {
        contract.push_str(&format!("; {g}"));
    }
    rows.push(Row {
        part: "contract".to_owned(),
        gives: contract,
        from: from(contract_from),
        question: contract_from.to_owned(),
    });
    rows.push(Row {
        part: "method".to_owned(),
        gives: b.method.clone(),
        from: from("use"),
        question: "use".to_owned(),
    });
    let names = on(&[Part::Skill, Part::Method]);
    let mut skill_line = format!("{skills}");
    if !names.is_empty() {
        skill_line.push_str(&format!(": {}", list(&names, 4)));
    }
    let extras = gives_of("remember");
    if !extras.is_empty() {
        skill_line.push_str(&format!("; plus {}", extras.join(", ")));
    }
    rows.push(Row {
        part: "skills".to_owned(),
        gives: skill_line,
        from: from("use"),
        question: "use".to_owned(),
    });
    rows.push(Row {
        part: "filing".to_owned(),
        gives: gives_of("filing")
            .first()
            .cloned()
            .unwrap_or_else(|| b.filing.clone()),
        from: from("filing"),
        question: "filing".to_owned(),
    });
    let mut connectors = on(&[Part::Connector]);
    for c in b
        .items
        .iter()
        .filter(|i| i.on && i.base && i.part == Part::Connector)
    {
        connectors.push(c.name.clone());
    }
    rows.push(Row {
        part: "connectors".to_owned(),
        gives: list(&connectors, 5),
        from: from("apps").or_else(|| from("use")),
        question: if from("apps").is_some() {
            "apps"
        } else {
            "use"
        }
        .to_owned(),
    });
    rows.push(Row {
        part: "checks".to_owned(),
        gives: b.gate.clone(),
        from: from("ship"),
        question: "ship".to_owned(),
    });
    let links = reads
        .get("research")
        .map(|(r, _)| r.set.values().next().cloned())
        .and_then(|v| v)
        .map(|v| v.trim_matches(['[', ']']).split(", ").count())
        .unwrap_or(0);
    if let Some((gives, from)) = &extra.about {
        rows.push(Row {
            part: "about".to_owned(),
            gives: gives.clone(),
            from: from.clone(),
            question: "research".to_owned(),
        });
    } else {
        rows.push(Row {
            part: "about".to_owned(),
            gives: if links == 0 {
                "Nothing researched".to_owned()
            } else {
                format!(
                    "{links} {} to research, each result kept only with your OK",
                    if links == 1 { "link" } else { "links" }
                )
            },
            from: (links > 0).then(|| "Research my public work".to_owned()),
            question: "research".to_owned(),
        });
    }

    let mut sources: Vec<&str> = started
        .placements
        .iter()
        .map(|p| p.source.as_str())
        .collect();
    sources.sort_unstable();
    sources.dedup();
    Ok(Tailored {
        closest_name: b.name.clone(),
        closest: basis,
        runner_up,
        rows,
        size: Size {
            skills,
            base_skills,
            sources: sources.len() as u32,
            licensed: started.placements.iter().all(|p| !p.licence.is_empty()),
            added_defaults: added,
        },
        started,
    })
}

/// About how many tokens an agent reads at each session start in a planned workspace: the
/// contract, the hot facts, the preferences, the session-start skill and the log's head.
pub fn session_tokens(plan: &crate::Plan) -> u64 {
    const READ: [&str; 5] = [
        "AGENTS.md",
        "06-context/CRITICAL_FACTS.md",
        "04-preferences/user-preferences.md",
        "03-skills/session-start/SKILL.md",
        "06-context/session-log.md",
    ];
    plan.files
        .iter()
        .filter(|f| READ.contains(&f.path.as_str()))
        .map(|f| match &f.content {
            crate::Content::Text { text } => text.len() as u64,
            crate::Content::Copy { .. } => 0,
        })
        .sum::<u64>()
        / 4
}

pub mod suggest;
pub mod timing;

#[cfg(test)]
#[path = "interview_tests.rs"]
mod tests;
