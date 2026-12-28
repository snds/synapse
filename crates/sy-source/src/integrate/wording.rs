//! The names and phrases that make an integration fit a request, and its place in the order
//! (skill order spec, sections 2 and 3).
//!
//! - **The lock holds each phrase's strength.** It is tested once, here, when the person approves
//!   the phrase; the routers only read it.
//! - **Only the person's yes puts a phrase in the lock.** [`offered`] finds some in the
//!   repository's own words, for the screen that asks.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;
use sy_model::sources::SourcesLock;
use sy_model::sources::integration::{Integration, Name, Origin, PartKind, Phrase, Strength};
use sy_model::words::{Word, find, forms, words};

use crate::look::Look;
use crate::switches::{Edit, checked};

/// The workspace's saved requests: a phrase common in them is weak.
const REQUESTS: &str = "02-shared-references/skill-routing-cases.jsonl";
/// A phrase in this share of the saved requests, in percent, is weak.
const COMMON: usize = 2;
/// How many phrases a repository's own words may offer.
const OFFERED: usize = 12;

/// Words that say nothing about a job.
const FILLER: &[&str] = &[
    "a", "about", "all", "an", "and", "any", "are", "as", "at", "be", "by", "can", "do", "for",
    "from", "get", "give", "go", "have", "help", "how", "i", "if", "in", "into", "is", "it", "its",
    "just", "let", "like", "make", "me", "my", "need", "new", "now", "of", "on", "or", "our",
    "out", "please", "so", "some", "that", "the", "their", "them", "then", "there", "these",
    "this", "those", "to", "up", "us", "use", "using", "want", "was", "we", "what", "when",
    "where", "which", "will", "with", "you", "your",
];

/// The workspace's saved requests, in normal form.
#[derive(Debug, Default)]
pub struct Requests(Vec<Vec<Word>>);

impl Requests {
    /// Reads them. A workspace without the file has none, so only the other tests apply there.
    pub fn read(root: &Path) -> Requests {
        let text = std::fs::read_to_string(root.join(REQUESTS)).unwrap_or_default();
        let said = |l: &str| {
            let v: serde_json::Value = serde_json::from_str(l).ok()?;
            Some(words(v.get("utterance")?.as_str()?))
        };
        Requests(text.lines().filter_map(said).collect())
    }

    /// How strong a phrase is. None when it is only filler words, which can't be a phrase.
    pub fn strength(&self, text: &str, names: &[Name]) -> Option<Strength> {
        let p = forms(text);
        let filler: BTreeSet<String> = FILLER.iter().flat_map(|w| forms(w)).collect();
        if p.iter().all(|w| filler.contains(w)) {
            return None;
        }
        let name = names.iter().any(|n| forms(&n.text) == p);
        let hits = self.0.iter().filter(|r| !find(&p, r).is_empty()).count();
        let common = hits > 0 && hits * 100 >= self.0.len() * COMMON;
        let weak = common || (p.len() == 1 && !name);
        Some(if weak {
            Strength::Weak
        } else {
            Strength::Strong
        })
    }
}

/// A phrase as a screen sends it. What is left out is worked out here.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhraseSetting {
    pub text: String,
    #[serde(default)]
    pub parts: Vec<String>,
    /// Set by hand. Left out, the phrase is tested.
    #[serde(default)]
    pub strength: Option<Strength>,
    /// The person's own when left out.
    #[serde(default)]
    pub origin: Option<Origin>,
    #[serde(default)]
    pub stands_for: Option<String>,
}

/// The phrases as the lock keeps them. One that was there and didn't change keeps its record, and
/// any change makes it the person's.
pub fn phrases(
    i: &Integration,
    to: &[PhraseSetting],
    requests: &Requests,
) -> Result<Vec<Phrase>, String> {
    let one = |s: &PhraseSetting| -> Result<Phrase, String> {
        let text = s.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let tested = requests.strength(&text, &i.names).ok_or_else(|| {
            format!(
                "\"{text}\" is only everyday words, so it can't pick {}.",
                i.name
            )
        })?;
        let was = i.phrases.iter().find(|p| forms(&p.text) == forms(&text));
        let mut p = Phrase {
            text,
            strength: s.strength.or(was.map(|w| w.strength)).unwrap_or(tested),
            origin: s.origin.unwrap_or(Origin::Person),
            parts: s.parts.clone(),
            stands_for: s.stands_for.clone(),
        };
        if let Some(w) = was {
            p.origin = w.origin;
            if *w != p {
                p.origin = Origin::Person;
            }
        } else if s.strength.is_some_and(|x| x != tested) {
            p.origin = Origin::Person;
        }
        Ok(p)
    };
    to.iter().map(one).collect()
}

/// What a request can call a new integration by. Its name loads its skills, or everything it has
/// when it has none.
pub fn names(i: &Integration) -> Vec<Name> {
    let parts = main_parts(i.parts.iter().map(|p| (p.id.as_str(), p.kind)));
    let named = !forms(&i.name).is_empty() && !parts.is_empty();
    let one = || Name {
        text: i.name.clone(),
        parts: parts.clone(),
    };
    named.then(one).into_iter().collect()
}

fn main_parts<'a>(all: impl Iterator<Item = (&'a str, PartKind)>) -> Vec<String> {
    let all: Vec<(&str, PartKind)> = all.filter(|(_, k)| *k != PartKind::Hook).collect();
    let skills = all.iter().any(|(_, k)| *k == PartKind::Skill);
    let main = all.iter().filter(|(_, k)| !skills || *k == PartKind::Skill);
    main.map(|(id, _)| (*id).to_owned()).collect()
}

/// Whether a name could be an ordinary word: "Motion" could, and "OpenUI" or "Three.js" couldn't.
/// It then counts only after "use" and the like, until the person says otherwise.
pub fn everyday(name: &str) -> bool {
    let plain = |w: &str| w.chars().skip(1).all(|c| c.is_lowercase());
    let first = |w: &str| w.starts_with(char::is_alphabetic);
    let mut all = name.split_whitespace();
    matches!((all.next(), all.next()), (Some(w), None) if first(w) && plain(w))
}

/// Phrases found in the repository's own words, for the person to approve: its skills' names when
/// it has several, what their descriptions quote, and what its packages' keywords say.
pub fn offered(seen: &Look, requests: &Requests) -> Vec<Phrase> {
    let named = main_parts(seen.parts.iter().map(|p| (p.id.as_str(), p.kind)));
    let name = Name {
        text: seen.name.clone(),
        parts: named.clone(),
    };
    let mut out: Vec<Phrase> = Vec::new();
    let skills: Vec<_> = seen
        .parts
        .iter()
        .filter(|p| p.kind == PartKind::Skill)
        .collect();
    // A repository of many skills is asked for by the one that's needed, and its own name says
    // little. A one-word name, such as `pdf`, is offered weak, so it starts switched off.
    let several = if skills.len() > 1 { skills.len() } else { 0 };
    let mut add = |text: &str, parts: &[String], shortest: usize, most: usize| {
        let text = text.trim().replace(['-', '_'], " ").to_lowercase();
        let p = forms(&text);
        let known = p == forms(&name.text) || out.iter().any(|x| forms(&x.text) == p);
        if !(shortest..=4).contains(&p.len()) || known || out.len() >= most {
            return;
        }
        if let Some(strength) = requests.strength(&text, std::slice::from_ref(&name)) {
            out.push(Phrase {
                text,
                strength,
                origin: Origin::Source,
                parts: parts.to_vec(),
                stands_for: None,
            });
        }
    };
    if several > 0 {
        for p in &skills {
            add(&p.name, std::slice::from_ref(&p.id), 1, several);
        }
    }
    for p in &skills {
        let about = p.description.as_deref().unwrap_or("");
        let about = about.replace(['\u{201c}', '\u{201d}'], "\"");
        for quoted in about.split('"').skip(1).step_by(2) {
            add(quoted, std::slice::from_ref(&p.id), 2, several + OFFERED);
        }
    }
    for k in &seen.keywords {
        add(k, &named, 2, several + OFFERED);
    }
    out
}

/// Takes out of the names and phrases what the integration no longer has.
pub fn tidy(i: &mut Integration) {
    let ids: BTreeSet<String> = i.parts.iter().map(|p| p.id.clone()).collect();
    for n in &mut i.names {
        n.parts.retain(|p| ids.contains(p));
    }
    i.names.retain(|n| !n.parts.is_empty());
    for p in &mut i.phrases {
        p.parts.retain(|x| ids.contains(x));
    }
    i.phrases
        .retain(|p| p.stands_for.is_some() || !p.parts.is_empty());
    let mains: Vec<Vec<String>> = i
        .phrases
        .iter()
        .filter(|p| p.stands_for.is_none())
        .map(|p| forms(&p.text))
        .collect();
    i.phrases.retain(|p| {
        let of = p.stands_for.as_deref().map(forms);
        of.is_none_or(|of| mains.contains(&of))
    });
}

/// The lock with its integrations in this order, top first. `workspace` stands for the
/// workspace's own skills.
pub fn arrange(lock: &SourcesLock, stack: &[Vec<String>]) -> Result<Edit, String> {
    let mut out = lock.clone();
    out.stack = stack.to_vec();
    out.stack.retain(|e| !e.is_empty());
    let missing = |id: &String| !out.stack.iter().flatten().any(|x| x == id);
    let gone: Vec<&str> = lock
        .integrations
        .iter()
        .filter(|i| missing(&i.id))
        .map(|i| i.name.as_str())
        .collect();
    if !gone.is_empty() {
        return Err(format!("The order leaves out {}.", gone.join(", ")));
    }
    checked(out, "Change the order".to_owned(), "Which one leads.")
}
