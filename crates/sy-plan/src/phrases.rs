//! Trigger phrases for a skill that names none.
//!
//! A skill copied from a library has a name and a description, and no `triggers`: that field is
//! this workspace's, not the Agent Skills spec's. Without one, no request loads it. The registry
//! gives it phrases made from its own words, by fixed rules and with no model, and the copy's
//! file never changes, so it still matches its pin ([`crate::registry`]).
//!
//! The rules are the workspace project's (`connection-trace.py`: `plain_name`, `asks_in` and
//! `phrase_problem`; `nearest.py`: `telling`), followed here. They are its to change:
//!
//! - its own name comes first, then what its description quotes ([`from_own_words`]);
//! - a phrase is 2 to 6 plain words, not all everyday ones, since one word fires on ordinary
//!   sentences;
//! - a phrase another skill has is left to that skill, since sharing it would load both.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

/// The most phrases one skill is given: the workspace's own limit for a skill it repairs.
const MAX: usize = 4;

/// Words that don't say what a request is about (`nearest.py`'s `STOP`).
const STOP: &str = "a an and any are as at be but by can could do does for from get give go have \
    help how i if in into is it its just let like make me my need new of on or our out please \
    should some something so that the their them then there these this to up us use using want was \
    we what when where which who why will with would you your about some work working create \
    creating write writing build building one more ok okay thank look good great nice time go \
    ahead right now here help before after against without";

/// More words that say nothing on their own (`evaluate-skill-routing.py`'s `FILLER`).
const FILLER: &str = "a an the i to of in on for and or is it be we you me as at by from this \
    that with do if what which who whom whose how when where why should would could can will \
    shall may might must use used using are was were been am my your our their his her its they \
    them us he she so up out all any some about there here have has had get got go make does did \
    just not no yes now then than too very one thing things way like want need";

static STOPPED: LazyLock<BTreeSet<String>> =
    LazyLock::new(|| STOP.split_whitespace().map(stem).collect());
static FILLER_WORDS: LazyLock<BTreeSet<&str>> =
    LazyLock::new(|| FILLER.split_whitespace().collect());
static WORD: LazyLock<Regex> = LazyLock::new(|| re("[a-z0-9]+"));
static PHRASE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^[a-z0-9][a-z0-9 +#.&/'-]{2,46}[a-z0-9+#]$"));
static NOT_FOR: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?s)\b(?:Not for|Does not|NOT)\b.*?(?:\.\s|$)"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| re("[\"“]([^\"”]{4,48})[\"”]"));
static ANY_QUOTED: LazyLock<Regex> = LazyLock::new(|| re("[\"“][^\"”]*[\"”]"));
static BREAK: LazyLock<Regex> = LazyLock::new(|| re(r"[,;:.()\n—]|\s-\s"));
static LEAD_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:and|or|the|a|an|any)\s+"));
static NUMBER: LazyLock<Regex> = LazyLock::new(|| re(r"^\d+-"));

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

/// Small and predictable: modeling, modelling, models and model are one word (`nearest.py`'s
/// `stem`, step for step).
fn stem(word: &str) -> String {
    let mut w = word.to_owned();
    if w.len() > 4 && w.ends_with("ies") {
        w.truncate(w.len() - 3);
        w.push('y');
    } else if w.len() > 3 && w.ends_with('s') && !["ss", "us", "is"].iter().any(|e| w.ends_with(e))
    {
        w.pop();
    }
    if let Some(end) = ["ing", "ers", "er", "ed"]
        .iter()
        .find(|e| w.ends_with(**e) && w.len() - e.len() >= 4)
    {
        w.truncate(w.len() - end.len());
        let b = w.as_bytes();
        let (last, before) = (b[b.len() - 1], b[b.len() - 2]);
        if last == before && !b"se".contains(&last) {
            w.pop();
        }
    }
    if w.len() > 4 && w.ends_with('e') {
        w.pop();
    }
    w
}

/// A phrase's words, each cut by [`stem`].
fn words(phrase: &str) -> impl Iterator<Item = String> {
    WORD.find_iter(phrase).map(|m| stem(m.as_str()))
}

/// How many different words say what the phrase is about.
fn telling(phrase: &str) -> usize {
    words(&phrase.to_lowercase())
        .filter(|w| w.len() > 1 && !STOPPED.contains(w))
        .collect::<BTreeSet<_>>()
        .len()
}

/// A skill's name as a person would say it.
fn plain_name(name: &str) -> String {
    let name = name.strip_prefix("lead-").unwrap_or(name);
    NUMBER.replace(name, "").replace('-', " ").to_lowercase()
}

/// What a description says people ask for: the phrases it quotes, and the short items it lists.
/// What it says the skill is *not* for is left out.
fn asks_in(description: &str) -> (Vec<String>, Vec<String>) {
    let text = NOT_FOR.replace_all(description, " ");
    let telling_two = |s: &str| telling(s) >= 2;
    let quoted = QUOTED
        .captures_iter(&text)
        // American style puts the comma inside: "help me decide," is that phrase.
        .map(|c| {
            c[1].trim()
                .trim_end_matches([',', '.', '?', '!'])
                .to_lowercase()
        })
        // "look into X" is a pattern, and nobody types the X.
        .filter(|s| telling_two(s) && !s.split(' ').any(|w| w == "x"))
        .collect();
    let plain = ANY_QUOTED.replace_all(&text, " ");
    let listed = BREAK
        .split(&plain)
        .map(|s| LEAD_WORD.replace(s.trim(), "").to_lowercase())
        // "For emails, see emails" sends the reader to another skill.
        .filter(|s| !s.starts_with("for ") && !s.starts_with("see "))
        .filter(|s| (2..=4).contains(&s.split_whitespace().count()) && telling_two(s))
        .collect();
    (quoted, listed)
}

/// Whether a phrase may be a trigger (`phrase_problem`, but for who else has it).
fn fits(phrase: &str) -> bool {
    let words: Vec<&str> = phrase.split_whitespace().collect();
    let filler = words.iter().all(|w| FILLER_WORDS.contains(w))
        || (words.len() == 2 && ["a", "an", "the"].contains(&words[0]));
    PHRASE.is_match(phrase) && (2..=6).contains(&words.len()) && telling(phrase) > 0 && !filler
}

/// The phrases for a skill that names none, best first: its name, then what its description
/// quotes. A one-word name can't be a phrase, so it is asked for as "the pdf skill", and the
/// items its description lists count too when they hold that word ("filling pdf forms"). Other
/// listed items are left out: cut from a sentence, they are as likely to be about something else.
/// `taken` is every phrase another skill has, in lowercase.
pub fn from_own_words(name: &str, description: &str, taken: &BTreeSet<String>) -> Vec<String> {
    let (quoted, listed) = asks_in(description);
    let plain = plain_name(name);
    let mut asks = Vec::new();
    if plain.contains(' ') {
        asks.push(plain);
        asks.extend(quoted);
    } else {
        let own = stem(&plain);
        asks.push(format!("the {plain} skill"));
        asks.extend(quoted);
        asks.extend(listed.into_iter().filter(|p| words(p).any(|w| w == own)));
    }
    let mut out: Vec<String> = Vec::new();
    for p in asks {
        if fits(&p) && !taken.contains(&p) && !out.contains(&p) {
            out.push(p);
        }
    }
    out.truncate(MAX);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(name: &str, description: &str) -> Vec<String> {
        from_own_words(name, description, &BTreeSet::new())
    }

    #[test]
    fn a_name_of_two_words_or_more_is_the_first_phrase_then_what_is_quoted() {
        assert_eq!(
            of(
                "accessibility-review",
                "Audit a page. Trigger with \"audit accessibility\", \"check a11y\", \"is it?\", or when reviewing color contrast, touch target size."
            ),
            ["accessibility review", "audit accessibility", "check a11y"]
        );
        assert_eq!(of("lead-ui-designer", "Leads."), ["ui designer"]);
    }

    #[test]
    fn a_one_word_name_is_never_a_phrase_alone() {
        assert_eq!(
            of(
                "pdf",
                "Reads a document: rotating pages, filling PDF forms, and OCR."
            ),
            ["the pdf skill", "filling pdf forms"]
        );
        // Items that send the reader elsewhere aren't its own.
        assert_eq!(
            of(
                "launch",
                "Triggers on \"plan my launch,\" or launch checklists. For marketing after launch, see launch ideas."
            ),
            ["the launch skill", "plan my launch"]
        );
        // Nothing listed is about the word itself, so nothing listed is used.
        assert_eq!(
            of(
                "search",
                "Looks across chat, cloud storage, or a project tracker."
            ),
            ["the search skill"]
        );
    }

    #[test]
    fn everyday_words_and_what_it_is_not_for_are_left_out() {
        assert_eq!(
            of("do-it", "Does \"what should i do\"."),
            Vec::<String>::new()
        );
        assert_eq!(
            of(
                "brand-voice",
                "Sets the voice. Not for \"legal copy review\"."
            ),
            ["brand voice"]
        );
    }

    #[test]
    fn a_phrase_another_skill_has_is_left_to_it_and_four_is_the_most() {
        let taken = BTreeSet::from(["design system".to_owned()]);
        assert_eq!(
            from_own_words("design-system", "\"token audit\"", &taken),
            ["token audit"]
        );
        let many = "\"alpha beta\" \"gamma delta\" \"token audit\" \"color ramp\" \"type scale\"";
        assert_eq!(of("design-system", many).len(), MAX);
    }

    #[test]
    fn words_are_cut_as_the_workspaces_lookup_cuts_them() {
        for (a, b) in [
            ("modeling", "models"),
            ("modelling", "model"),
            ("queries", "query"),
            ("writing", "writer"),
        ] {
            assert_eq!(stem(a), stem(b), "{a} {b}");
        }
    }
}
