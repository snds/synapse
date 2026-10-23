//! The routing suite (plan 11): does this workspace's router send each request to the skill that
//! owns it, in the right order, without loading what the request didn't ask for, and cheaply?
//!
//! It works on any workspace [`Router::load`] reads, in either dialect, because it writes most of
//! its cases from the workspace itself instead of from a fixed list:
//!
//! - **own-trigger** (gate): every trigger, bare and inside neutral carrier sentences, reaches
//!   its own skill. A miss means the matcher can't hit what the author wrote.
//! - **chain** (gate): every load chain ends with its skill, lists each step once, puts tiers in
//!   order and names only skills that exist; every answer loads what it matched, once.
//! - **reach** (warn): each skill is reached by its own triggers, through another skill's chain,
//!   as a lens, by a curated route, or only by its hub's prose; unreachable is a gate.
//! - **description** (recall): the phrases a description quotes ("Trigger on …") reach the
//!   skill. Prose the router never reads is where the design-skill audit found most misses.
//! - **noise** (warn, gate past a rate): everyday sentences load nothing.
//! - **metamorphic** (warn): politeness, case and the carrier don't change what matches.
//! - **lint** (gate and warn): stopword and one-letter triggers, filler phrases, collisions
//!   across chains.
//! - **architecture** (warn): one hub per area, one domain per name prefix, spokes with a hub,
//!   thin hubs, likely duplicate spokes under different hubs, and hub depth ([`crate::hubs`]).
//! - **cases** (gate): the workspace's own expectations (`skill-routing-cases.jsonl` shape).
//! - **efficiency** (gate past a budget): tokens loaded per answer and time per answer.
//!
//! Nothing here writes to the workspace. The report names triggers, which can be private, so it
//! is for the person who owns the workspace and is never sent anywhere.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::matching::{normalize, term_matches};
use crate::{Router, SkillView};

/// The workspace's own routing cases, when the caller names no file.
pub const CASES: &str = "02-shared-references/skill-routing-cases.jsonl";

/// Neutral sentences a trigger is asked inside. `{t}` is the trigger. Their own words must load
/// nothing; the suite checks that with [`PROBE`] in place of the trigger.
pub const CARRIERS: [&str; 3] = [
    "Can you help me with {t}?",
    "Next up on my list: {t}.",
    "I keep getting stuck on {t} — where do I start?",
];
/// A word no workspace uses, so a carrier with it in place of the trigger shows what the carrier
/// alone fires.
pub const PROBE: &str = "zqxvplomb";

/// Everyday sentences that ask for no skill (`corpus/routing/noise.txt`).
pub const NOISE: &str = include_str!("../../../corpus/routing/noise.txt");

/// One-word triggers that fire inside ordinary English.
const STOPWORDS: [&str; 26] = [
    "a", "an", "the", "i", "to", "of", "in", "on", "for", "and", "or", "is", "it", "be", "we",
    "you", "me", "as", "at", "by", "from", "this", "that", "with", "do", "if",
];
/// A multi-word trigger made only of these words fires on ordinary sentences.
const FILLER: &str = "what which who whom whose how when where why should would could can will \
    shall may might must use used using are was were been am my your our their his her its they \
    them us he she so up out all any some about there here have has had get got go make does did \
    just not no yes now then than too very one thing things way like want need";
/// Words too common to tell two descriptions apart.
const COMMON: &str = "skill skills use used using when this that with from into your their there \
    which what work works also only more most each every other such about across over under \
    like than then them they these those will would should could must have does done make \
    makes made user users the and for are not any all can its it's via per one two three";

/// How many of the widest answers the report names.
const WIDEST: usize = 5;

const TIER_RANK: [(&str, u8); 4] = [
    ("foundation", 0),
    ("hub", 1),
    ("spoke", 2),
    ("cross-cutting", 3),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warn,
    Fail,
}

/// One thing the suite found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub family: String,
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utterance: Option<String>,
    pub message: String,
}

/// A family's tally.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub run: usize,
    pub passed: usize,
    pub failed: usize,
    pub warned: usize,
    /// Findings an accepted exception covers: listed, not counted as failed or warned.
    pub accepted: usize,
}

/// How each skill is reached.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reach {
    /// By its own triggers.
    pub direct: usize,
    /// Only when another skill that names it in its chain fires (hubs, foundations).
    pub via_chain: usize,
    /// Only as a lens after another skill's work.
    pub as_lens: usize,
    /// Only by a curated route that names its file.
    pub curated: usize,
    /// A spoke with no way in but its hub's prose: an agent must read the hub to find it.
    pub hub_prose: usize,
    pub unreachable: usize,
}

/// The numbers a reader compares across runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Metrics {
    pub skills: usize,
    pub triggers: usize,
    pub reach: Reach,
    /// Own-trigger cases that reached their skill.
    pub own_recall: f64,
    /// Description phrases whose request loaded the skill; `None` when no description quotes one.
    pub description_recall: Option<f64>,
    pub description_phrases: usize,
    /// Noise sentences that loaded anything.
    pub noise_fire_rate: f64,
    pub cross_chain_collisions: usize,
    /// Estimated tokens (bytes / 4) of the files one answer loads, over every answer that loads.
    pub tokens_p50: usize,
    pub tokens_p95: usize,
    pub tokens_max: usize,
    pub chain_max: usize,
    /// Answers that load a foundation after another chain's hub or spoke: each chain is in
    /// order, the merge across chains isn't.
    pub foundation_late: usize,
    /// Microseconds per routed request.
    pub micros_p95: u128,
    pub micros_max: u128,
    pub hand_cases: usize,
    pub hand_passed: usize,
    /// Hub sections an accepted exception keeps as they are.
    pub accepted_sections: usize,
}

/// The limits that turn a number into a failure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    pub tokens_p95: usize,
    pub tokens_max: usize,
    /// A hub's own words; a longer one is reported, never failed.
    pub hub_words: usize,
    pub micros_max: u128,
    pub noise_fire_rate: f64,
    /// Two spokes under different hubs whose descriptions share this much are reported.
    pub duplicate_overlap: f64,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            tokens_p95: 16_000,
            tokens_max: 32_000,
            hub_words: 1_500,
            micros_max: 50_000,
            noise_fire_rate: 0.05,
            duplicate_overlap: 0.5,
        }
    }
}

/// One expectation from the workspace's cases file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct HandCase {
    pub id: String,
    pub utterance: String,
    #[serde(default)]
    pub expect_skills: Vec<String>,
    #[serde(default)]
    pub forbid_skills: Vec<String>,
    #[serde(default)]
    pub expect_routes: Vec<String>,
    #[serde(default)]
    pub forbid_routes: Vec<String>,
    #[serde(default)]
    pub expect_knowledge: Vec<String>,
    #[serde(default)]
    pub forbid_knowledge: Vec<String>,
    #[serde(default)]
    pub min_layer0: Option<usize>,
}

/// Reads a cases file: one JSON object per line; blank lines and `#` lines skipped.
pub fn read_cases(text: &str) -> Result<Vec<HandCase>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let c: HandCase = serde_json::from_str(l).map_err(|e| format!("line {}: {e}", i + 1))?;
        out.push(c);
    }
    Ok(out)
}

/// Everything the suite reports.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub dialect: String,
    pub budget: Budget,
    pub metrics: Metrics,
    pub families: BTreeMap<String, Tally>,
    pub findings: Vec<Finding>,
    /// Findings the workspace's exceptions accept ([`crate::exceptions`]), with the exception.
    pub accepted: Vec<Accepted>,
    /// `pass`, `warn` or `fail`.
    pub status: String,
}

/// A finding an exception accepts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Accepted {
    pub finding: Finding,
    pub exception: String,
    pub reason: String,
}

impl Report {
    pub fn failed(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Fail)
            .count()
    }
    pub fn warned(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Warn)
            .count()
    }
}

/// A skill with what its file says beyond the router's view.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) view: SkillView,
    pub(crate) hub: Option<String>,
    area: Option<String>,
    pub(crate) domain: Option<String>,
    description: String,
    /// The text after the frontmatter.
    pub(crate) body: String,
    /// Body words (frontmatter excluded).
    pub(crate) words: usize,
    /// Estimated tokens of the whole file.
    tokens: usize,
}

fn rank(tier: Option<&str>) -> u8 {
    TIER_RANK
        .iter()
        .find(|(t, _)| Some(*t) == tier)
        .map_or(4, |(_, r)| *r)
}

pub(crate) fn frontmatter(text: &str) -> (serde_json::Map<String, Value>, &str) {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = t
        .strip_prefix("---\n")
        .or_else(|| t.strip_prefix("---\r\n"))
    else {
        return (Default::default(), text);
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            let yaml = &rest[..offset];
            let body = &rest[offset + line.len()..];
            let map = match serde_saphyr::from_str::<Value>(yaml) {
                Ok(Value::Object(m)) => m,
                _ => Default::default(),
            };
            return (map, body);
        }
        offset += line.len();
    }
    (Default::default(), text)
}

fn text_field(m: &serde_json::Map<String, Value>, k: &str) -> Option<String> {
    match m.get(k) {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        _ => None,
    }
}

pub(crate) fn entries(root: &Path, router: &Router) -> Vec<Entry> {
    router
        .skill_views()
        .into_iter()
        .map(|view| {
            let text = std::fs::read_to_string(root.join(&view.path)).unwrap_or_default();
            let (fm, body) = frontmatter(&text);
            Entry {
                hub: text_field(&fm, "hub"),
                area: text_field(&fm, "area"),
                domain: text_field(&fm, "domain"),
                description: text_field(&fm, "description").unwrap_or_default(),
                words: body.split_whitespace().count(),
                body: body.to_owned(),
                tokens: text.len() / 4,
                view,
            }
        })
        .collect()
}

/// Quoted phrases in a description: what its author says a request sounds like.
fn quoted_phrases(description: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = description.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let close = match chars[i] {
            '"' => Some('"'),
            '“' => Some('”'),
            _ => None,
        };
        if let Some(close) = close
            && let Some(j) = chars[i + 1..].iter().position(|&c| c == close || c == '\n')
        {
            let inner: String = chars[i + 1..i + 1 + j].iter().collect();
            let words = inner.split_whitespace().count();
            if chars[i + 1 + j] == close && (2..=10).contains(&words) && !inner.contains('`') {
                out.push(inner.trim().to_owned());
            }
            i += j + 2;
            continue;
        }
        i += 1;
    }
    out.sort();
    out.dedup();
    out
}

fn content_words(text: &str) -> HashSet<String> {
    let common: HashSet<&str> = COMMON.split_whitespace().collect();
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 4 && !common.contains(w))
        .map(str::to_owned)
        .collect()
}

fn percentile(sorted: &[usize], p: f64) -> usize {
    if sorted.is_empty() {
        return 0;
    }
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

struct Run<'a> {
    router: &'a Router,
    tokens: HashMap<String, usize>,
    findings: Vec<Finding>,
    families: BTreeMap<String, Tally>,
    answer_tokens: Vec<usize>,
    micros: Vec<u128>,
    /// The widest answers seen: (tokens, request, load).
    widest: Vec<(usize, String, Vec<String>)>,
    foundations: HashSet<String>,
    /// Answers where a foundation loads after a skill that isn't one.
    foundation_late: usize,
}

impl Run<'_> {
    fn note(
        &mut self,
        family: &str,
        severity: Severity,
        skill: Option<&str>,
        utterance: Option<&str>,
        message: String,
    ) {
        let t = self.families.entry(family.to_owned()).or_default();
        match severity {
            Severity::Fail => t.failed += 1,
            Severity::Warn => t.warned += 1,
            Severity::Info => {}
        }
        self.findings.push(Finding {
            family: family.to_owned(),
            severity,
            skill: skill.map(str::to_owned),
            utterance: utterance.map(str::to_owned),
            message,
        });
    }

    fn count(&mut self, family: &str, passed: bool) {
        let t = self.families.entry(family.to_owned()).or_default();
        t.run += 1;
        if passed {
            t.passed += 1;
        }
    }

    /// Routes one request, timing it and pricing what it loads.
    fn route(&mut self, utterance: &str) -> crate::LoadSet {
        let start = Instant::now();
        let ls = self.router.load_set(utterance);
        self.micros.push(start.elapsed().as_micros());
        if !ls.load.is_empty() {
            let tokens: usize = ls
                .load
                .iter()
                .map(|n| self.tokens.get(n).copied().unwrap_or(0))
                .sum();
            self.answer_tokens.push(tokens);
            if crate::baseline::foundation_late(&ls.load, &|s| self.foundations.contains(s)) {
                self.foundation_late += 1;
            }
            if !self.widest.iter().any(|(_, _, l)| *l == ls.load) {
                self.widest
                    .push((tokens, utterance.to_owned(), ls.load.clone()));
                self.widest.sort_by_key(|a| std::cmp::Reverse(a.0));
                self.widest.truncate(WIDEST);
            }
        }
        ls
    }
}

/// Runs the whole suite on one workspace.
pub fn run(root: &Path, cases: &[HandCase], budget: &Budget) -> Report {
    run_with(root, cases, budget, &[])
}

/// [`run`], with the workspace's accepted exceptions applied.
pub fn run_with(
    root: &Path,
    cases: &[HandCase],
    budget: &Budget,
    exceptions: &[crate::exceptions::Exception],
) -> Report {
    let router = Router::load(root);
    let entries = entries(root, &router);
    let by_name: HashMap<&str, &Entry> =
        entries.iter().map(|e| (e.view.name.as_str(), e)).collect();
    let mut r = Run {
        router: &router,
        tokens: entries
            .iter()
            .map(|e| (e.view.name.clone(), e.tokens))
            .collect(),
        findings: Vec::new(),
        families: BTreeMap::new(),
        answer_tokens: Vec::new(),
        micros: Vec::new(),
        widest: Vec::new(),
        foundations: entries
            .iter()
            .filter(|e| e.view.tier.as_deref() == Some("foundation"))
            .map(|e| e.view.name.clone())
            .collect(),
        foundation_late: 0,
    };
    let mut m = Metrics {
        skills: entries.len(),
        ..Metrics::default()
    };
    // A workspace may have no curated routes or knowledge hints; no skills at all is a failure.
    for w in &router.warnings {
        r.note(
            "inputs",
            Severity::Info,
            None,
            None,
            format!("routing input unreadable, treated as empty: {w}"),
        );
    }
    if entries.is_empty() {
        r.note(
            "inputs",
            Severity::Fail,
            None,
            None,
            "the router reads no skills here".to_owned(),
        );
    }

    // Carrier contamination: what a carrier fires with nothing in it.
    let mut carrier_noise: HashSet<String> = HashSet::new();
    for c in CARRIERS {
        let probe = c.replace("{t}", PROBE);
        let ls = router.load_set(&probe);
        for s in &ls.matched {
            carrier_noise.insert(s.clone());
            r.note("noise", Severity::Warn, Some(s), Some(&probe), "a carrier sentence alone fires this skill: one of its triggers is an everyday word".to_owned());
        }
    }

    // own-trigger, metamorphic
    let mut own_ok = 0usize;
    let mut own_run = 0usize;
    let mut reached_directly: HashSet<String> = HashSet::new();
    for e in &entries {
        for trig in &e.view.triggers {
            let norm = normalize(trig);
            if norm.chars().count() < 2 {
                continue; // the lint reports it
            }
            m.triggers += 1;
            let mut forms = vec![trig.clone()];
            forms.extend(CARRIERS.iter().map(|c| c.replace("{t}", trig)));
            let mut all = true;
            for (i, u) in forms.iter().enumerate() {
                let ls = r.route(u);
                let ok = ls.matched.contains(&e.view.name);
                own_run += 1;
                r.count("own-trigger", ok);
                if ok {
                    own_ok += 1;
                } else {
                    all = false;
                    let form = if i == 0 { "bare" } else { "in a carrier" };
                    r.note(
                        "own-trigger",
                        Severity::Fail,
                        Some(&e.view.name),
                        Some(u),
                        format!("its own trigger `{trig}`, {form}, doesn't reach it"),
                    );
                }
                if i == 1 && ok {
                    // Politeness and case must not change what matches.
                    let base: BTreeSet<&String> = ls
                        .matched
                        .iter()
                        .filter(|s| !carrier_noise.contains(*s))
                        .collect();
                    for variant in [format!("Please — {u} Thanks!"), u.to_uppercase()] {
                        let v = router.load_set(&variant);
                        let got: BTreeSet<&String> = v
                            .matched
                            .iter()
                            .filter(|s| !carrier_noise.contains(*s))
                            .collect();
                        let ok = got == base;
                        r.count("metamorphic", ok);
                        if !ok {
                            let extra: Vec<&&String> = got.symmetric_difference(&base).collect();
                            r.note(
                                "metamorphic",
                                Severity::Warn,
                                Some(&e.view.name),
                                Some(&variant),
                                format!("politeness or case changed what matches: {extra:?}"),
                            );
                        }
                    }
                }
            }
            if all {
                reached_directly.insert(e.view.name.clone());
            }
        }
    }
    m.own_recall = if own_run == 0 {
        1.0
    } else {
        own_ok as f64 / own_run as f64
    };

    // chain
    let chainless = router.is_wsx();
    let mut hubless = 0usize;
    for e in &entries {
        let chain = &e.view.chain;
        let mut problems = Vec::new();
        if chain.last() != Some(&e.view.name) {
            problems.push("its chain doesn't end with it".to_owned());
        }
        let mut seen = HashSet::new();
        for step in chain {
            if !seen.insert(step) {
                problems.push(format!("`{step}` appears twice in its chain"));
            }
            if !by_name.contains_key(step.as_str()) {
                problems.push(format!("its chain names `{step}`, which no skill is"));
            }
        }
        // Foundations, then hubs, then spokes. A cross-cutting prerequisite (a lens a spoke
        // builds on) and an untiered skill may sit anywhere: the hard edges put them there.
        let ranks: Vec<u8> = chain
            .iter()
            .map(|s| rank(by_name.get(s.as_str()).and_then(|x| x.view.tier.as_deref())))
            .filter(|r| *r <= 2)
            .collect();
        if ranks.windows(2).any(|w| w[0] > w[1]) {
            problems.push(format!(
                "its chain loads a later tier before an earlier one: {}",
                chain.join(" → ")
            ));
        }
        if let Some(hub) = &e.hub
            && hub != &e.view.name
            && by_name.contains_key(hub.as_str())
            && !chain.contains(hub)
        {
            if chainless {
                hubless += 1;
            } else {
                problems.push(format!("its hub `{hub}` isn't in its chain"));
            }
        }
        let ok = problems.is_empty();
        r.count("chain", ok);
        for p in problems {
            r.note("chain", Severity::Fail, Some(&e.view.name), None, p);
        }
        m.chain_max = m.chain_max.max(chain.len());
    }

    if hubless > 0 {
        r.note("chain", Severity::Warn, None, None, format!("this dialect's router loads no chains: {hubless} spokes load without their hub or foundation"));
    }

    // reach
    let in_chain_of_other: HashSet<&str> = entries
        .iter()
        .flat_map(|e| {
            e.view
                .chain
                .iter()
                .filter(|s| **s != e.view.name)
                .map(String::as_str)
        })
        .collect();
    let lenses: HashSet<&str> = entries
        .iter()
        .flat_map(|e| e.view.governed_by.iter().map(String::as_str))
        .collect();
    let curated = router.curated_terms();
    let curated_files: HashSet<String> = entries
        .iter()
        .filter(|e| curated.iter().any(|(_, h)| h.contains(&e.view.path)))
        .map(|e| e.view.name.clone())
        .collect();
    for e in &entries {
        let n = e.view.name.as_str();
        let (sev, msg) = if reached_directly.contains(n) {
            m.reach.direct += 1;
            (None, "")
        } else if in_chain_of_other.contains(n) {
            m.reach.via_chain += 1;
            (None, "")
        } else if lenses.contains(n) {
            m.reach.as_lens += 1;
            (None, "")
        } else if curated_files.contains(n) {
            m.reach.curated += 1;
            (None, "")
        } else if e
            .hub
            .as_ref()
            .is_some_and(|h| by_name.contains_key(h.as_str()))
        {
            m.reach.hub_prose += 1;
            (
                Some(Severity::Warn),
                "no trigger of its own: a request reaches it only if the agent reads its hub and picks it",
            )
        } else {
            m.reach.unreachable += 1;
            (
                Some(Severity::Fail),
                "no trigger, no chain, no lens and no route reaches it",
            )
        };
        r.count("reach", sev.is_none());
        if let Some(sev) = sev {
            r.note("reach", sev, Some(n), None, msg.to_owned());
        }
    }

    // description
    let mut phrases = 0usize;
    let mut phrase_hits = 0usize;
    for e in &entries {
        for p in quoted_phrases(&e.description) {
            phrases += 1;
            let ls = r.route(&p);
            let hit = ls.load.contains(&e.view.name);
            r.count("description", hit);
            if hit {
                phrase_hits += 1;
            } else {
                let hub_only = e.hub.as_ref().is_some_and(|h| ls.load.contains(h));
                let why = if hub_only {
                    "reaches only its hub".to_owned()
                } else if ls.load.is_empty() {
                    "loads nothing".to_owned()
                } else {
                    format!("loads {} instead", ls.matched.join(", "))
                };
                r.note(
                    "description",
                    Severity::Warn,
                    Some(&e.view.name),
                    Some(&p),
                    format!("a phrase its description quotes {why}"),
                );
            }
        }
    }
    m.description_phrases = phrases;
    m.description_recall = (phrases > 0).then(|| phrase_hits as f64 / phrases as f64);

    // noise
    let noise: Vec<&str> = NOISE
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let mut fired = 0usize;
    for u in &noise {
        let ls = r.route(u);
        let ok = ls.matched.is_empty();
        r.count("noise", ok);
        if !ok {
            fired += 1;
            for s in &ls.matched {
                let lowered = u.to_lowercase();
                let by: Vec<&String> = by_name
                    .get(s.as_str())
                    .map(|e| {
                        e.view
                            .triggers
                            .iter()
                            .filter(|t| term_matches(&normalize(t), &lowered))
                            .collect()
                    })
                    .unwrap_or_default();
                r.note(
                    "noise",
                    Severity::Warn,
                    Some(s),
                    Some(u),
                    format!("an everyday sentence fires it, by {by:?}"),
                );
            }
        }
    }
    m.noise_fire_rate = if noise.is_empty() {
        0.0
    } else {
        fired as f64 / noise.len() as f64
    };
    if m.noise_fire_rate > budget.noise_fire_rate {
        r.note(
            "noise",
            Severity::Fail,
            None,
            None,
            format!(
                "{fired} of {} everyday sentences load a skill ({:.0}%, budget {:.0}%)",
                noise.len(),
                m.noise_fire_rate * 100.0,
                budget.noise_fire_rate * 100.0
            ),
        );
    }

    // lint
    let filler: HashSet<&str> = FILLER.split_whitespace().chain(STOPWORDS).collect();
    let mut owners: BTreeMap<String, Vec<&Entry>> = BTreeMap::new();
    for e in &entries {
        for t in &e.view.triggers {
            let n = normalize(t);
            let toks: Vec<&str> = n
                .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-'))
                .filter(|w| !w.is_empty())
                .collect();
            let issue = if STOPWORDS.contains(&n.as_str()) {
                Some((
                    Severity::Fail,
                    "is a stopword: it fires on ordinary English",
                ))
            } else if n.chars().count() < 2 {
                Some((
                    Severity::Fail,
                    "is one character: the matcher never fires it",
                ))
            } else if toks.len() > 1
                && (toks.iter().all(|w| filler.contains(w))
                    || (toks.len() == 2 && ["a", "an", "the"].contains(&toks[0])))
            {
                Some((
                    Severity::Warn,
                    "is only filler words: it fires on ordinary sentences",
                ))
            } else {
                None
            };
            r.count("lint", issue.is_none());
            if let Some((sev, why)) = issue {
                r.note(
                    "lint",
                    sev,
                    Some(&e.view.name),
                    None,
                    format!("trigger `{t}` {why}"),
                );
            }
            owners.entry(n).or_default().push(e);
        }
    }
    for (t, list) in &owners {
        let mut names: Vec<&str> = list.iter().map(|e| e.view.name.as_str()).collect();
        names.sort();
        names.dedup();
        if names.len() < 2 {
            continue;
        }
        // Same chain (one is in the other's chain) is fine: the request loads one line.
        let unrelated = names.iter().enumerate().any(|(i, a)| {
            names[i + 1..].iter().any(|b| {
                let ca = &by_name[a].view.chain;
                let cb = &by_name[b].view.chain;
                !ca.iter().any(|s| s == b) && !cb.iter().any(|s| s == a)
            })
        });
        if unrelated {
            m.cross_chain_collisions += 1;
            r.note(
                "lint",
                Severity::Info,
                None,
                None,
                format!("trigger `{t}` loads unrelated chains: {}", names.join(", ")),
            );
        }
    }

    // architecture
    let mut areas: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in &entries {
        if let Some(a) = &e.area {
            areas.entry(a.as_str()).or_default().push(&e.view.name);
        }
    }
    for (a, hubs) in &areas {
        let ok = hubs.len() == 1;
        r.count("architecture", ok);
        if !ok {
            r.note(
                "architecture",
                Severity::Fail,
                None,
                None,
                format!(
                    "area `{a}` is claimed by {}: one home per subspecialty",
                    hubs.join(", ")
                ),
            );
        }
    }
    let hubs: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.view.tier.as_deref() == Some("hub"))
        .collect();
    let spokes_of = |h: &str| {
        entries
            .iter()
            .filter(|e| e.hub.as_deref() == Some(h) && e.view.name != h)
            .count()
    };
    for h in &hubs {
        if h.area.is_none() && spokes_of(&h.view.name) > 0 && !areas.is_empty() {
            r.note(
                "architecture",
                Severity::Info,
                Some(&h.view.name),
                None,
                "a hub with spokes that declares no `area`".to_owned(),
            );
        }
        if h.words > budget.hub_words {
            r.note(
                "architecture",
                Severity::Info,
                Some(&h.view.name),
                None,
                format!(
                    "hub is {} words (thin-hub budget {}): it loads in full before any spoke",
                    h.words, budget.hub_words
                ),
            );
        }
    }
    let domain_of = |e: &Entry| -> Option<String> {
        e.domain.clone().or_else(|| {
            e.hub
                .as_ref()
                .and_then(|h| by_name.get(h.as_str()))
                .and_then(|h| h.domain.clone())
        })
    };
    let mut prefixes: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    for e in entries
        .iter()
        .filter(|e| e.view.tier.as_deref() == Some("spoke"))
    {
        let Some((p, _)) = e.view.name.split_once('-') else {
            continue;
        };
        if let Some(d) = domain_of(e) {
            prefixes
                .entry(p.to_owned())
                .or_default()
                .entry(d)
                .or_default()
                .push(e.view.name.clone());
        }
    }
    for (p, domains) in &prefixes {
        let ok = domains.len() == 1;
        r.count("architecture", ok);
        if !ok {
            let detail: Vec<String> = domains
                .iter()
                .map(|(d, s)| format!("{d} ({})", s.join(", ")))
                .collect();
            r.note(
                "architecture",
                Severity::Warn,
                None,
                None,
                format!("prefix `{p}-` spans domains: {}", detail.join("; ")),
            );
        }
    }
    for e in entries
        .iter()
        .filter(|e| e.view.tier.as_deref() == Some("spoke"))
    {
        match &e.hub {
            None => r.note(
                "architecture",
                Severity::Warn,
                Some(&e.view.name),
                None,
                "a spoke with no `hub`".to_owned(),
            ),
            Some(h) if !by_name.contains_key(h.as_str()) => r.note(
                "architecture",
                Severity::Fail,
                Some(&e.view.name),
                None,
                format!("its hub `{h}` is no skill"),
            ),
            _ => {}
        }
    }
    let spokes: Vec<(&Entry, HashSet<String>)> = entries
        .iter()
        .filter(|e| e.view.tier.as_deref() == Some("spoke") && !e.description.is_empty())
        .map(|e| (e, content_words(&e.description)))
        .collect();
    for (i, (a, wa)) in spokes.iter().enumerate() {
        for (b, wb) in &spokes[i + 1..] {
            if a.hub == b.hub || wa.len() < 8 || wb.len() < 8 {
                continue;
            }
            let inter = wa.intersection(wb).count() as f64;
            let overlap = inter / (wa.len().min(wb.len()) as f64);
            if overlap >= budget.duplicate_overlap {
                r.note("architecture", Severity::Info, Some(&a.view.name), None, format!("may duplicate `{}` (under {}): {:.0}% of the shorter description's words shared", b.view.name, b.hub.as_deref().unwrap_or("no hub"), overlap * 100.0));
            }
        }
    }

    // hub depth (plan 11 §7): a hub's sections that read like a spoke's, notes only
    let hub_review = crate::hubs::review_with(root, &crate::hubs::Limits::default(), exceptions);
    let hub_unused = hub_review.unused_exceptions.clone();
    m.accepted_sections = hub_review
        .hubs
        .iter()
        .flat_map(|h| &h.sections)
        .filter(|s| s.accepted.is_some())
        .count();
    for h in hub_review.hubs {
        if h.movable > 0 {
            let parts: Vec<String> = h
                .sections
                .iter()
                .filter(|s| s.kind.movable() && s.accepted.is_none())
                .map(|s| {
                    format!(
                        "{} ({} words{})",
                        s.heading,
                        s.words,
                        s.target
                            .as_deref()
                            .map(|t| format!(", like {t}"))
                            .unwrap_or_default()
                    )
                })
                .collect();
            r.note(
                "architecture",
                Severity::Info,
                Some(&h.name),
                None,
                format!(
                    "hub depth: {} of {} words may belong in a spoke: {}; see `sy routing hubs`",
                    h.movable,
                    h.words,
                    parts.join("; ")
                ),
            );
        }
    }

    // cases
    let index = router.index_terms();
    for c in cases {
        let ls = r.route(&c.utterance);
        let lowered = c.utterance.to_lowercase();
        let routes: HashSet<String> = curated
            .iter()
            .filter(|(t, _)| term_matches(&normalize(t), &lowered))
            .map(|(t, _)| t.clone())
            .collect();
        let knowledge: HashSet<String> = index
            .iter()
            .filter(|(_, ts)| ts.iter().any(|t| term_matches(&normalize(t), &lowered)))
            .map(|(n, _)| n.clone())
            .collect();
        let skills: HashSet<String> = ls.matched.iter().cloned().collect();
        let mut errs = Vec::new();
        let mut check = |kind: &str, want: &[String], forbid: &[String], got: &HashSet<String>| {
            for w in want.iter().filter(|w| !got.contains(*w)) {
                let mut g: Vec<&String> = got.iter().collect();
                g.sort();
                errs.push(format!("expected {kind} `{w}`, got {g:?}"));
            }
            for f in forbid.iter().filter(|f| got.contains(*f)) {
                errs.push(format!("forbidden {kind} `{f}` fired"));
            }
        };
        check("skill", &c.expect_skills, &c.forbid_skills, &skills);
        check("route", &c.expect_routes, &c.forbid_routes, &routes);
        check(
            "knowledge",
            &c.expect_knowledge,
            &c.forbid_knowledge,
            &knowledge,
        );
        if let Some(min) = c.min_layer0 {
            let n = skills.len() + routes.len() + knowledge.len();
            if n < min {
                errs.push(format!("Layer 0 under-fired ({n} < {min})"));
            }
        }
        r.count("cases", errs.is_empty());
        m.hand_cases += 1;
        if errs.is_empty() {
            m.hand_passed += 1;
        }
        for e in errs {
            r.note(
                "cases",
                Severity::Fail,
                None,
                Some(&c.utterance),
                format!("{}: {e}", c.id),
            );
        }
    }

    // determinism: a second answer to the same request is the same answer.
    for u in noise
        .iter()
        .take(5)
        .copied()
        .chain(cases.iter().take(20).map(|c| c.utterance.as_str()))
    {
        let ok = router.route(u) == router.route(u);
        r.count("chain", ok);
        if !ok {
            r.note(
                "chain",
                Severity::Fail,
                None,
                Some(u),
                "two answers to the same request differ".to_owned(),
            );
        }
    }

    // efficiency
    m.foundation_late = r.foundation_late;
    if r.foundation_late > 0 {
        r.note("chain", Severity::Warn, None, None, format!("{} of {} answers load a foundation after another chain's hub or spoke (each chain is in order; the merge across chains isn't)", r.foundation_late, r.answer_tokens.len()));
    }
    let mut toks = r.answer_tokens.clone();
    toks.sort_unstable();
    m.tokens_p50 = percentile(&toks, 0.5);
    m.tokens_p95 = percentile(&toks, 0.95);
    m.tokens_max = toks.last().copied().unwrap_or(0);
    let mut us = r.micros.clone();
    us.sort_unstable();
    m.micros_p95 = us
        .get(((us.len().max(1) - 1) as f64 * 0.95).round() as usize)
        .copied()
        .unwrap_or(0);
    m.micros_max = us.last().copied().unwrap_or(0);
    r.count("efficiency", m.tokens_p95 <= budget.tokens_p95);
    if m.tokens_p95 > budget.tokens_p95 {
        r.note(
            "efficiency",
            Severity::Fail,
            None,
            None,
            format!(
                "p95 answer loads {} tokens (budget {})",
                m.tokens_p95, budget.tokens_p95
            ),
        );
    }
    r.count("efficiency", m.tokens_max <= budget.tokens_max);
    if m.tokens_max > budget.tokens_max {
        r.note(
            "efficiency",
            Severity::Warn,
            None,
            None,
            format!(
                "the widest answer loads {} tokens (budget {})",
                m.tokens_max, budget.tokens_max
            ),
        );
    }
    r.count("efficiency", m.micros_max <= budget.micros_max);
    if m.micros_max > budget.micros_max {
        r.note(
            "efficiency",
            Severity::Fail,
            None,
            None,
            format!(
                "the slowest answer took {} µs (budget {})",
                m.micros_max, budget.micros_max
            ),
        );
    }

    for (tokens, u, load) in std::mem::take(&mut r.widest) {
        r.note(
            "efficiency",
            Severity::Info,
            load.last().map(String::as_str),
            Some(&u),
            format!(
                "one of the widest answers: {tokens} tokens, {}",
                load.join(" → ")
            ),
        );
    }

    // Accepted exceptions: a finding one covers is listed with it, and counts as neither a
    // failure nor a warning. One that covers nothing is reported, so the file stays current.
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut accepted = Vec::new();
    let mut kept = Vec::new();
    for f in std::mem::take(&mut r.findings) {
        match exceptions.iter().find(|e| {
            e.covers_finding(
                &f.family,
                f.skill.as_deref(),
                &f.message,
                f.utterance.as_deref(),
            )
        }) {
            Some(e) => {
                used.insert(e.id.clone());
                let t = r.families.entry(f.family.clone()).or_default();
                match f.severity {
                    Severity::Fail => t.failed = t.failed.saturating_sub(1),
                    Severity::Warn => t.warned = t.warned.saturating_sub(1),
                    Severity::Info => {}
                }
                t.accepted += 1;
                accepted.push(Accepted {
                    finding: f,
                    exception: e.id.clone(),
                    reason: e.reason.clone(),
                });
            }
            None => kept.push(f),
        }
    }
    r.findings = kept;
    for e in exceptions {
        let hub_kind = e.family.as_deref() == Some("hubs") || e.section.is_some();
        let stale = if hub_kind {
            hub_unused.contains(&e.id)
        } else {
            !used.contains(&e.id)
        };
        if stale {
            r.note(
                "exceptions",
                Severity::Info,
                e.skill.as_deref(),
                None,
                format!("exception `{}` matches nothing any more; remove it", e.id),
            );
        }
    }

    let mut findings = r.findings;
    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then(a.family.cmp(&b.family))
            .then(a.skill.cmp(&b.skill))
    });
    let status = if findings.iter().any(|f| f.severity == Severity::Fail) {
        "fail"
    } else if findings.iter().any(|f| f.severity == Severity::Warn) {
        "warn"
    } else {
        "pass"
    };
    Report {
        dialect: if router.is_wsx() { "wsx" } else { "registry" }.to_owned(),
        budget: budget.clone(),
        metrics: m,
        families: r.families,
        findings,
        accepted,
        status: status.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_phrases_take_two_to_ten_words() {
        let d = r#"Use it. Trigger on "audit our tokens", "x", “is this token architecture sound”, or "`/ds` grammar"."#;
        assert_eq!(
            quoted_phrases(d),
            vec!["audit our tokens", "is this token architecture sound"]
        );
    }

    #[test]
    fn the_carriers_and_probe_are_neutral_words() {
        for c in CARRIERS {
            assert!(c.contains("{t}"));
        }
        assert!(!NOISE.trim().is_empty());
    }
}
