//! The five signals (plan 18 §4.4), each scored 0 to 1 for one pair of items, with what matched.
//!
//! | Signal | What it compares |
//! |---|---|
//! | `name` | the names' words, or their letter triples for one-word names like `pdf` |
//! | `triggers` | the trigger phrases: a `triggers` list, and phrases quoted in the description |
//! | `description` | the descriptions' content words, weighted so rare words count more |
//! | `embedding` | a local fingerprint of the body: its content words and word pairs, weighted the same way |
//! | `body-diff` | how many lines of each body line up with a line of the other, headings included |
//!
//! The fingerprint is not a model's embedding. It is a weighted word count, computed offline and
//! the same every run. The schema's `embedding` slot holds it until a local model is chosen.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::Candidate;
use crate::text::{self, Line};

/// One of the five signals, as the `overlap` schema writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Signal {
    Name,
    Triggers,
    Description,
    Embedding,
    BodyDiff,
}

impl Signal {
    pub const ALL: [Signal; 5] = [
        Signal::Name,
        Signal::Triggers,
        Signal::Description,
        Signal::Embedding,
        Signal::BodyDiff,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Signal::Name => "name",
            Signal::Triggers => "triggers",
            Signal::Description => "description",
            Signal::Embedding => "embedding",
            Signal::BodyDiff => "body-diff",
        }
    }
}

/// The score at or above which each signal agrees. A pair needs two agreeing signals.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Thresholds {
    pub name: f64,
    pub triggers: f64,
    pub description: f64,
    pub embedding: f64,
    pub body_diff: f64,
    /// Two lines line up when they share at least two content words and their Dice score reaches
    /// this.
    pub line: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds {
            name: 0.6,
            triggers: 0.3,
            description: 0.25,
            embedding: 0.2,
            body_diff: 0.3,
            line: 0.5,
        }
    }
}

impl Thresholds {
    pub fn of(&self, s: Signal) -> f64 {
        match s {
            Signal::Name => self.name,
            Signal::Triggers => self.triggers,
            Signal::Description => self.description,
            Signal::Embedding => self.embedding,
            Signal::BodyDiff => self.body_diff,
        }
    }
}

/// What one item looks like to the signals, worked out once.
#[derive(Debug, Clone)]
pub(crate) struct Profile {
    name_words: BTreeSet<String>,
    name_grams: BTreeSet<String>,
    triggers: BTreeSet<String>,
    description: BTreeMap<String, f64>,
    whole: BTreeMap<String, f64>,
    pub(crate) lines: Vec<Line>,
}

impl Profile {
    pub(crate) fn of(c: &Candidate) -> Profile {
        let description = c.description.clone().unwrap_or_default();
        let mut phrases: Vec<String> = c.triggers.clone();
        phrases.extend(quoted(&description));
        // The fingerprint reads the body, so it stays apart from the name, trigger and
        // description signals. An item with no body is read by its description.
        let whole = if c.body.trim().is_empty() {
            description.clone()
        } else {
            c.body.clone()
        };
        Profile {
            name_words: text::content(&c.name.replace(['-', '_'], " "))
                .into_iter()
                .collect(),
            name_grams: text::trigrams(&c.name),
            triggers: phrases.iter().flat_map(|p| text::content(p)).collect(),
            description: text::terms(&description, false),
            whole: text::terms(&whole, true),
            lines: text::lines(&c.body),
        }
    }
}

/// Phrases in double quotes (straight or curly) inside a description, which skill authors use for
/// the words that should load the skill.
fn quoted(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    for ch in s.chars() {
        match (ch, &mut cur) {
            ('"' | '“' | '”', Some(c)) => {
                if !c.trim().is_empty() {
                    out.push(c.trim().to_owned());
                }
                cur = None;
            }
            ('"' | '“', None) => cur = Some(String::new()),
            (_, Some(c)) => c.push(ch),
            _ => {}
        }
    }
    out
}

/// How common each term is across every item, as inverse document frequency.
#[derive(Debug, Clone, Default)]
pub(crate) struct Weights {
    description: BTreeMap<String, f64>,
    whole: BTreeMap<String, f64>,
}

impl Weights {
    pub(crate) fn of(profiles: &[Profile]) -> Weights {
        let n = profiles.len() as f64;
        let idf = |pick: &dyn Fn(&Profile) -> &BTreeMap<String, f64>| {
            let mut df: BTreeMap<String, f64> = BTreeMap::new();
            for p in profiles {
                for t in pick(p).keys() {
                    *df.entry(t.clone()).or_default() += 1.0;
                }
            }
            df.into_iter()
                .map(|(t, d)| (t, ((n + 1.0) / (d + 1.0)).ln() + 1.0))
                .collect::<BTreeMap<_, _>>()
        };
        Weights {
            description: idf(&|p| &p.description),
            whole: idf(&|p| &p.whole),
        }
    }
}

/// One signal's score for a pair, and what matched.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Score {
    pub signal: Signal,
    pub score: f64,
    /// What matched: shared words, trigger words, headings or lined-up lines, strongest first.
    pub shared: Vec<String>,
}

/// Cosine similarity of two weighted term counts, and the shared terms that weigh most.
fn cosine(
    a: &BTreeMap<String, f64>,
    b: &BTreeMap<String, f64>,
    idf: &BTreeMap<String, f64>,
) -> (f64, Vec<String>) {
    let w = |m: &BTreeMap<String, f64>| -> BTreeMap<String, f64> {
        m.iter()
            .map(|(t, tf)| {
                (
                    t.clone(),
                    (1.0 + tf.ln()) * idf.get(t).copied().unwrap_or(1.0),
                )
            })
            .collect()
    };
    let (wa, wb) = (w(a), w(b));
    let norm = |m: &BTreeMap<String, f64>| m.values().map(|v| v * v).sum::<f64>().sqrt();
    let (na, nb) = (norm(&wa), norm(&wb));
    if na == 0.0 || nb == 0.0 {
        return (0.0, Vec::new());
    }
    let mut shared: Vec<(f64, &String)> = wa
        .iter()
        .filter_map(|(t, x)| wb.get(t).map(|y| (x * y, t)))
        .collect();
    let dot: f64 = shared.iter().map(|(v, _)| v).sum();
    shared.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.cmp(y.1)));
    let top = shared
        .into_iter()
        .filter(|(_, t)| !t.contains(' '))
        .take(6)
        .map(|(_, t)| t.clone())
        .collect();
    (dot / (na * nb), top)
}

/// How the lines of two bodies line up.
#[derive(Debug, Clone, Default)]
pub(crate) struct Alignment {
    /// For each line of `a`, the best line of `b` it lines up with.
    pub(crate) a_to_b: Vec<Option<usize>>,
    /// For each line of `b`, the best line of `a`.
    pub(crate) b_to_a: Vec<Option<usize>>,
}

pub(crate) fn align(a: &[Line], b: &[Line], at: f64) -> Alignment {
    let best = |x: &Line, ys: &[Line]| -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        for (j, y) in ys.iter().enumerate() {
            // One shared word is too weak to line two lines up, however short they are.
            if x.words.intersection(&y.words).nth(1).is_none() {
                continue;
            }
            let s = text::dice(&x.words, &y.words);
            if s >= at && best.is_none_or(|(b, _)| s > b) {
                best = Some((s, j));
            }
        }
        best.map(|(_, j)| j)
    };
    Alignment {
        a_to_b: a.iter().map(|x| best(x, b)).collect(),
        b_to_a: b.iter().map(|y| best(y, a)).collect(),
    }
}

/// Every signal's score for one pair. `body-diff` is worked out only when another signal already
/// agrees, since a pair needs two.
pub(crate) fn score(a: &Profile, b: &Profile, w: &Weights, t: &Thresholds) -> Vec<Score> {
    let mut out = Vec::new();
    let words = text::dice(&a.name_words, &b.name_words);
    let grams = text::dice(&a.name_grams, &b.name_grams);
    out.push(Score {
        signal: Signal::Name,
        score: words.max(grams),
        shared: a.name_words.intersection(&b.name_words).cloned().collect(),
    });
    if !a.triggers.is_empty() && !b.triggers.is_empty() {
        out.push(Score {
            signal: Signal::Triggers,
            score: text::dice(&a.triggers, &b.triggers),
            shared: a.triggers.intersection(&b.triggers).cloned().collect(),
        });
    }
    if !a.description.is_empty() && !b.description.is_empty() {
        let (s, shared) = cosine(&a.description, &b.description, &w.description);
        out.push(Score {
            signal: Signal::Description,
            score: s,
            shared,
        });
    }
    let (s, shared) = cosine(&a.whole, &b.whole, &w.whole);
    out.push(Score {
        signal: Signal::Embedding,
        score: s,
        shared,
    });
    if out.iter().any(|s| s.score >= t.of(s.signal)) && !a.lines.is_empty() && !b.lines.is_empty() {
        let al = align(&a.lines, &b.lines, t.line);
        let lined = al.a_to_b.iter().flatten().count() + al.b_to_a.iter().flatten().count();
        let score = lined as f64 / (a.lines.len() + b.lines.len()) as f64;
        let mut shared: Vec<String> = al
            .a_to_b
            .iter()
            .enumerate()
            .filter_map(|(i, j)| j.map(|j| (i, j)))
            .filter(|&(i, j)| a.lines[i].heading && b.lines[j].heading)
            .map(|(i, _)| format!("# {}", a.lines[i].text))
            .collect();
        shared.push(format!(
            "{} of {} lines line up",
            lined,
            a.lines.len() + b.lines.len()
        ));
        out.push(Score {
            signal: Signal::BodyDiff,
            score,
            shared,
        });
    }
    out
}

/// A pair of lined-up lines where one says do and the other says don't: a contradiction.
pub(crate) fn contradiction(a: &Profile, b: &Profile, t: &Thresholds) -> Option<(String, String)> {
    let al = align(&a.lines, &b.lines, t.line);
    al.a_to_b
        .iter()
        .enumerate()
        .filter_map(|(i, j)| j.map(|j| (i, j)))
        .find(|&(i, j)| !a.lines[i].heading && a.lines[i].positive != b.lines[j].positive)
        .map(|(i, j)| (a.lines[i].text.clone(), b.lines[j].text.clone()))
}
