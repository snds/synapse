//! Plain text handling for the signals: words, a light stemmer, lines and polarity. Everything here
//! is deterministic and offline, so the same input always gives the same clusters.

use std::collections::{BTreeMap, BTreeSet};

/// Words that carry no meaning about an item's job. Polarity words ("never", "always", "not") are
/// here too: they are read apart, by [`polarity`], so two lines that differ only in polarity still
/// line up.
const STOP: &[&str] = &[
    "a",
    "about",
    "after",
    "again",
    "all",
    "also",
    "an",
    "and",
    "any",
    "are",
    "as",
    "at",
    "be",
    "because",
    "been",
    "before",
    "being",
    "both",
    "but",
    "by",
    "can",
    "could",
    "did",
    "do",
    "does",
    "doing",
    "done",
    "each",
    "eg",
    "either",
    "every",
    "few",
    "for",
    "from",
    "get",
    "gets",
    "had",
    "has",
    "have",
    "here",
    "how",
    "i",
    "ie",
    "if",
    "in",
    "into",
    "is",
    "it",
    "its",
    "itself",
    "just",
    "let",
    "lets",
    "like",
    "may",
    "me",
    "might",
    "more",
    "most",
    "much",
    "must",
    "my",
    "no",
    "nor",
    "not",
    "of",
    "on",
    "once",
    "one",
    "only",
    "or",
    "other",
    "our",
    "out",
    "over",
    "own",
    "per",
    "same",
    "should",
    "so",
    "some",
    "such",
    "than",
    "that",
    "the",
    "their",
    "them",
    "then",
    "there",
    "these",
    "they",
    "this",
    "those",
    "through",
    "to",
    "too",
    "under",
    "until",
    "up",
    "upon",
    "us",
    "use",
    "used",
    "uses",
    "using",
    "very",
    "via",
    "was",
    "we",
    "were",
    "what",
    "when",
    "where",
    "whether",
    "which",
    "while",
    "who",
    "whom",
    "why",
    "will",
    "with",
    "within",
    "without",
    "would",
    "yet",
    "you",
    "your",
    "yours",
    "always",
    "never",
    "dont",
    "don",
    "t",
    "avoid",
    "cannot",
    "can't",
    "won't",
    "isn't",
    "aren't",
    "doesn't",
    "didn't",
    "shouldn't",
    "s",
    "ll",
    "re",
    "ve",
    "d",
    "m",
];

/// Words that make a directive negative.
const NEGATIVE: &[&str] = &[
    "never",
    "not",
    "dont",
    "don't",
    "no",
    "avoid",
    "cannot",
    "can't",
    "won't",
    "shouldn't",
    "mustn't",
    "doesn't",
    "skip",
    "without",
];

fn is_stop(w: &str) -> bool {
    STOP.contains(&w)
}

/// A light, deterministic stemmer: enough that "testing", "tests" and "test" meet, and "writing"
/// and "write" meet. It strips one of `ing`, `ed`, `es`, `s`, then a final `e`, then halves a
/// doubled final consonant. It never leaves fewer than three letters.
pub fn stem(word: &str) -> String {
    let mut w = word.to_owned();
    for suffix in ["ing", "ed", "es", "s"] {
        if w.len() >= suffix.len() + 3 && w.ends_with(suffix) {
            if suffix == "s" && (w.ends_with("ss") || w.ends_with("us") || w.ends_with("is")) {
                break;
            }
            w.truncate(w.len() - suffix.len());
            break;
        }
    }
    if w.len() > 3 && w.ends_with('e') {
        w.pop();
    }
    let b = w.as_bytes();
    if b.len() > 3 {
        let (x, y) = (b[b.len() - 1], b[b.len() - 2]);
        if x == y && !b"aeiouls".contains(&x) {
            w.pop();
        }
    }
    w
}

/// Lower-case words, split on anything that isn't a letter, digit or apostrophe.
pub fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\'').to_lowercase())
        .filter(|w| !w.is_empty())
        .collect()
}

/// The words that say what something is about: no stop words, stemmed.
pub fn content(text: &str) -> Vec<String> {
    words(text)
        .into_iter()
        .filter(|w| w.len() > 1 && !is_stop(w) && !w.chars().all(|c| c.is_ascii_digit()))
        .map(|w| stem(&w))
        .collect()
}

/// Whether a line says to do something (true) or not to (false).
pub fn polarity(line: &str) -> bool {
    !words(line).iter().any(|w| NEGATIVE.contains(&w.as_str()))
}

/// Term counts of the content words, with each pair of neighbours as a term of its own
/// (`a b`), so word order counts a little.
pub fn terms(text: &str, pairs: bool) -> BTreeMap<String, f64> {
    let c = content(text);
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for w in &c {
        *out.entry(w.clone()).or_default() += 1.0;
    }
    if pairs {
        for p in c.windows(2) {
            *out.entry(format!("{} {}", p[0], p[1])).or_default() += 1.0;
        }
    }
    out
}

/// Dice's coefficient of two sets: twice the shared count over the total. 0 when both are empty.
pub fn dice<T: Ord>(a: &BTreeSet<T>, b: &BTreeSet<T>) -> f64 {
    let total = a.len() + b.len();
    if total == 0 {
        return 0.0;
    }
    let shared = a.intersection(b).count();
    2.0 * shared as f64 / total as f64
}

/// Letter triples of a name with its separators removed, for names like `pdf` and `pdf-toolkit`.
pub fn trigrams(name: &str) -> BTreeSet<String> {
    let s: Vec<char> = name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    if s.len() < 3 {
        return std::iter::once(s.iter().collect()).collect();
    }
    s.windows(3).map(|w| w.iter().collect()).collect()
}

/// One meaningful line of a body.
#[derive(Debug, Clone)]
pub struct Line {
    /// The line as written, with Markdown marks removed.
    pub text: String,
    pub words: BTreeSet<String>,
    pub heading: bool,
    /// True for "do", false for "don't".
    pub positive: bool,
}

/// The lines of a body that carry meaning: headings with at least one content word, and other
/// lines with at least two. Code fences, table rules and list marks are stripped; long lines are
/// split at sentence ends, so a paragraph lines up sentence by sentence.
pub fn lines(body: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for raw in body.lines() {
        let t = raw.trim();
        if t.starts_with("```") || t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
            continue;
        }
        let heading = t.starts_with('#');
        let t = t
            .trim_start_matches('#')
            .trim_start_matches(['-', '*', '>', '|'])
            .trim_start();
        let t = t
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .trim_start_matches(['.', ')']);
        let t = t.replace("**", "").replace('`', "");
        let t = t.trim();
        let parts: Vec<&str> = if heading {
            vec![t]
        } else {
            t.split_inclusive(". ").collect()
        };
        for part in parts {
            let words: BTreeSet<String> = content(part).into_iter().collect();
            if words.is_empty() || (!heading && words.len() < 2) {
                continue;
            }
            out.push(Line {
                text: part.trim().to_owned(),
                words,
                heading,
                positive: polarity(part),
            });
        }
    }
    out
}

/// Cuts text to at most `max` characters, at a character boundary, ending in an ellipsis when cut.
pub fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}
