//! The overlap detector (Stage L item L2.7; plan 18 §4.4, D233, T3): items across sources that do
//! the same job, and always-on rules that contradict each other.
//!
//! 1. **Detect.** Every pair of items of the same kind, from different sources, is scored on five
//!    signals ([`signals`]). A pair is linked when two or more signals agree. Linked items form a
//!    cluster. Two rules are a **conflicting-rules** pair when they line up and one line says do
//!    where the other says don't.
//! 2. **Rank.** A cluster's members follow the order of preference from the index of sources
//!    ([`sy_index::sources::SourceIndex::rank`]). Members the order can't tell apart (same source
//!    rank, no preference list) are then ordered by evidence: loads in the route log, the change
//!    evaluator's verdict, then freshness.
//! 3. **Recommend** one of four outcomes ([`Outcome`]), with a plain reason.
//! 4. **Never merge.** A cluster starts `open`. Every outcome is a proposal a person accepts; the
//!    combine draft is L2.8's, through chat.
//!
//! Everything runs offline and is deterministic: no network, no model, and the same input always
//! gives the same clusters, in the same order, with the same ids.

pub mod combine;
pub mod contradicts;
pub mod load;
pub mod signals;
pub mod text;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sy_index::sources::SourceIndex;
use sy_model::sources::{ItemKind, ItemRef};

pub use signals::{Score, Signal, Thresholds};

use signals::{Profile, Weights};

/// One item the detector compares: who it is, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The source's id and the item's key in it.
    pub source: String,
    pub path: String,
    pub kind: ItemKind,
    pub name: String,
    pub description: Option<String>,
    /// Phrases that should load the item, from its frontmatter.
    pub triggers: Vec<String>,
    /// The text after the frontmatter.
    pub body: String,
}

impl Candidate {
    pub fn item_ref(&self) -> ItemRef {
        ItemRef {
            source: self.source.clone(),
            path: self.path.clone(),
            kind: Some(self.kind),
            name: Some(self.name.clone()),
        }
    }

    fn key(&self) -> (String, String) {
        (self.source.clone(), self.path.clone())
    }
}

/// The change evaluator's latest verdict on an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Holds,
    Probation,
    Regressed,
    Dead,
}

/// What the ranking uses after the order of preference. Callers fill it from the route log and the
/// change evaluator; anything unknown stays empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    /// Times the route log shows it loading in the evidence window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loads: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    /// The day it last changed, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
}

impl Evidence {
    fn is_empty(&self) -> bool {
        self == &Evidence::default()
    }

    /// Nothing loads it: the route log shows no loads, or the evaluator found it dead.
    fn unused(&self) -> bool {
        self.loads == Some(0) || self.verdict == Some(Verdict::Dead)
    }
}

/// Evidence by item: `(source, key)`.
pub type EvidenceMap = BTreeMap<(String, String), Evidence>;

/// One member of a cluster, as the `overlap` schema writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub item: ItemRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
}

/// Items that look alike, or rules that contradict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Duplicate,
    ConflictingRules,
}

/// The four recommendations (plan 18 §4.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// Keep the first, mute the rest.
    KeepFirst,
    /// Draft one item that takes the best of each (through chat, L2.8).
    Combine,
    /// Keep both and give each its own triggers: they only look alike.
    SplitTriggers,
    /// Nothing loads any of them.
    Retire,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recommendation {
    pub outcome: Outcome,
    /// One plain sentence or two, at most 300 characters.
    pub reason: String,
}

/// Where a cluster stands. Only a person moves it past `open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Open,
    Proposed,
    Applied,
    Dismissed,
}

/// One signal that agreed, as the schema writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Agreed {
    pub signal: Signal,
    pub score: f64,
}

/// For conflicting rules: the two lines that clash, and the proposal that links the rules with
/// `contradicts` once a person asks for one (Stage L L7.4, [`contradicts::propose`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contradiction {
    /// The first-ranked member's line, then the other's.
    pub lines: [String; 2],
    /// The change-effect row of the link proposal, once there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal: Option<String>,
}

/// A cluster, exactly as `overlap.schema.json` describes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Overlap {
    pub id: String,
    pub kind: Kind,
    /// Ranked: the first is the one that would be used.
    pub members: Vec<Member>,
    pub signals: Vec<Agreed>,
    pub recommendation: Recommendation,
    pub state: State,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal: Option<String>,
    /// Set exactly when `kind` is conflicting rules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contradicts: Option<Contradiction>,
    pub found: String,
}

/// A cluster with what the Overlaps screen (SY-24) shows beside it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cluster {
    pub overlap: Overlap,
    /// Each agreeing signal with what matched, from the cluster's strongest link.
    pub why: Vec<Score>,
    /// For conflicting rules: the line from each rule that clash, first member's line first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clash: Option<(String, String)>,
    /// The member an agent gets today: the first live one. None when none is live.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_use: Option<ItemRef>,
}

/// Everything one run found.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Report {
    pub clusters: Vec<Cluster>,
    /// What didn't line up, such as a member the index of sources doesn't have.
    pub notes: Vec<String>,
}

/// How a run is set up.
#[derive(Debug, Clone)]
pub struct Options {
    /// The time stamped on new clusters, an ISO date-time. Passed in so runs are repeatable.
    pub found: String,
    pub thresholds: Thresholds,
}

impl Options {
    pub fn new(found: impl Into<String>) -> Options {
        Options {
            found: found.into(),
            thresholds: Thresholds::default(),
        }
    }
}

/// A link between two items: the signals that agreed, and a clash for contradicting rules.
struct Link {
    a: usize,
    b: usize,
    scores: Vec<Score>,
    clash: Option<(String, String)>,
}

impl Link {
    fn agreed(&self, t: &Thresholds) -> impl Iterator<Item = &Score> {
        self.scores.iter().filter(|s| s.score >= t.of(s.signal))
    }
    fn strength(&self, t: &Thresholds) -> f64 {
        self.agreed(t).map(|s| s.score).sum()
    }
}

fn find(parent: &mut [usize], i: usize) -> usize {
    let mut r = i;
    while parent[r] != r {
        r = parent[r];
    }
    let mut i = i;
    while parent[i] != r {
        let next = parent[i];
        parent[i] = r;
        i = next;
    }
    r
}

/// Finds the clusters among `items`, ranks them with `index` and `evidence`, and recommends an
/// outcome for each. Clusters come out in a stable order: by their first member's place in the
/// index, then by id.
pub fn detect(
    items: &[Candidate],
    index: &SourceIndex,
    evidence: &EvidenceMap,
    opts: &Options,
) -> Report {
    let t = &opts.thresholds;
    let mut notes = Vec::new();
    let mut seen = BTreeSet::new();
    let items: Vec<&Candidate> = items.iter().filter(|c| seen.insert(c.key())).collect();
    let profiles: Vec<Profile> = items.iter().map(|c| Profile::of(c)).collect();
    let weights = Weights::of(&profiles);

    let mut links = Vec::new();
    for a in 0..items.len() {
        for b in a + 1..items.len() {
            if items[a].kind != items[b].kind || items[a].source == items[b].source {
                continue;
            }
            let scores = signals::score(&profiles[a], &profiles[b], &weights, t);
            if scores.iter().filter(|s| s.score >= t.of(s.signal)).count() < 2 {
                continue;
            }
            let clash = (items[a].kind == ItemKind::Rule)
                .then(|| signals::contradiction(&profiles[a], &profiles[b], t))
                .flatten();
            links.push(Link {
                a,
                b,
                scores,
                clash,
            });
        }
    }

    let mut parent: Vec<usize> = (0..items.len()).collect();
    for l in &links {
        let (ra, rb) = (find(&mut parent, l.a), find(&mut parent, l.b));
        if ra != rb {
            parent[ra.max(rb)] = ra.min(rb);
        }
    }
    let roots: Vec<usize> = (0..items.len()).map(|i| find(&mut parent, i)).collect();
    let mut groups: BTreeMap<usize, (Vec<usize>, Vec<&Link>)> = BTreeMap::new();
    for l in &links {
        groups.entry(roots[l.a]).or_default().1.push(l);
    }
    for (i, r) in roots.iter().enumerate() {
        if let Some(g) = groups.get_mut(r) {
            g.0.push(i);
        }
    }

    let mut clusters = Vec::new();
    for (members, mine) in groups.into_values() {
        clusters.push(build(
            &items, &profiles, &members, &mine, index, evidence, opts, &mut notes,
        ));
    }
    clusters.sort_by(|x, y| {
        let first = |c: &Cluster| {
            let m = &c.overlap.members[0].item;
            index.get(&m.source, &m.path).map_or(u32::MAX, |e| e.order)
        };
        first(x)
            .cmp(&first(y))
            .then_with(|| x.overlap.id.cmp(&y.overlap.id))
    });
    Report { clusters, notes }
}

#[allow(clippy::too_many_arguments)]
fn build(
    items: &[&Candidate],
    profiles: &[Profile],
    members: &[usize],
    links: &[&Link],
    index: &SourceIndex,
    evidence: &EvidenceMap,
    opts: &Options,
    notes: &mut Vec<String>,
) -> Cluster {
    let t = &opts.thresholds;
    let ranked = rank(items, members, index, evidence, notes);

    // The signals that agreed on any link, each scored by its mean over the links it agreed on.
    let mut agreed: BTreeMap<Signal, Vec<f64>> = BTreeMap::new();
    for l in links {
        for s in l.agreed(t) {
            agreed.entry(s.signal).or_default().push(s.score);
        }
    }
    let signals: Vec<Agreed> = agreed
        .iter()
        .map(|(s, v)| Agreed {
            signal: *s,
            score: round(v.iter().sum::<f64>() / v.len() as f64),
        })
        .collect();
    let strongest = links
        .iter()
        .max_by(|x, y| x.strength(t).total_cmp(&y.strength(t)))
        .expect("a cluster has a link");
    let why: Vec<Score> = strongest
        .agreed(t)
        .map(|s| Score {
            score: round(s.score),
            ..s.clone()
        })
        .collect();

    let clash_link = links.iter().find(|l| l.clash.is_some());
    let kind = if clash_link.is_some() {
        Kind::ConflictingRules
    } else {
        Kind::Duplicate
    };
    // The clash, with the first-ranked member's line first.
    let clash = clash_link.and_then(|l| {
        let (x, y) = l.clash.clone()?;
        let pos = |i: usize| ranked.iter().position(|&r| r == i);
        Some(if pos(l.a) <= pos(l.b) { (x, y) } else { (y, x) })
    });

    let refs: Vec<ItemRef> = ranked.iter().map(|&i| items[i].item_ref()).collect();
    let recommendation = recommend(
        kind,
        items,
        profiles,
        &ranked,
        links,
        clash.as_ref(),
        evidence,
        t,
    );
    let in_use = index.first_live(&refs).map(|e| e.item_ref());
    let overlap = Overlap {
        id: cluster_id(&refs),
        kind,
        members: ranked
            .iter()
            .map(|&i| Member {
                item: items[i].item_ref(),
                evidence: evidence
                    .get(&items[i].key())
                    .filter(|e| !e.is_empty())
                    .cloned(),
            })
            .collect(),
        signals,
        recommendation,
        state: State::Open,
        proposal: None,
        contradicts: clash.as_ref().map(|(x, y)| Contradiction {
            lines: [x.clone(), y.clone()],
            proposal: None,
        }),
        found: opts.found.clone(),
    };
    Cluster {
        overlap,
        why,
        clash,
        in_use,
    }
}

fn round(x: f64) -> f64 {
    ((x * 100.0).round() / 100.0).clamp(0.0, 1.0)
}

/// Orders evidence: more loads first, then a better verdict, then the most recent change.
fn by_evidence(a: Option<&Evidence>, b: Option<&Evidence>) -> std::cmp::Ordering {
    let key = |e: Option<&Evidence>| {
        let e = e.cloned().unwrap_or_default();
        (
            std::cmp::Reverse(e.loads.unwrap_or(0)),
            e.verdict.map_or(2, |v| match v {
                Verdict::Holds => 0,
                Verdict::Probation => 1,
                Verdict::Regressed => 3,
                Verdict::Dead => 4,
            }),
            std::cmp::Reverse(e.updated.unwrap_or_default()),
        )
    };
    key(a).cmp(&key(b))
}

/// The members in ranked order: the index's order of preference first. Runs of members the order
/// doesn't separate (the same source rank, no preference list) are then ordered by evidence.
/// Members the index doesn't have go last, by evidence, with a note.
fn rank(
    items: &[&Candidate],
    members: &[usize],
    index: &SourceIndex,
    evidence: &EvidenceMap,
    notes: &mut Vec<String>,
) -> Vec<usize> {
    let refs: Vec<ItemRef> = members.iter().map(|&i| items[i].item_ref()).collect();
    let at = |e: &sy_index::sources::Entry| {
        members
            .iter()
            .copied()
            .find(|&i| items[i].source == e.source && items[i].path == e.path)
    };
    let entries = index.rank(&refs);
    let mut out: Vec<usize> = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let mut run_rank: Option<u32> = None;
    let ev = |i: usize| evidence.get(&items[i].key());
    let flush = |run: &mut Vec<usize>, out: &mut Vec<usize>| {
        run.sort_by(|&x, &y| by_evidence(ev(x), ev(y)));
        out.append(run);
    };
    for e in entries {
        let Some(i) = at(e) else { continue };
        if e.preferred.is_some() || run_rank != Some(e.rank) {
            flush(&mut run, &mut out);
            run_rank = (e.preferred.is_none()).then_some(e.rank);
        }
        if e.preferred.is_some() {
            out.push(i);
        } else {
            run.push(i);
        }
    }
    flush(&mut run, &mut out);
    let mut missing: Vec<usize> = members
        .iter()
        .copied()
        .filter(|i| !out.contains(i))
        .collect();
    for &i in &missing {
        notes.push(format!(
            "{}/{}: not in the index of sources, so ranked last",
            items[i].source, items[i].path
        ));
    }
    missing.sort_by(|&x, &y| {
        by_evidence(ev(x), ev(y)).then_with(|| items[x].key().cmp(&items[y].key()))
    });
    out.extend(missing);
    out
}

/// Picks one of the four outcomes, with a reason a person can read in one go.
#[allow(clippy::too_many_arguments)]
fn recommend(
    kind: Kind,
    items: &[&Candidate],
    profiles: &[Profile],
    ranked: &[usize],
    links: &[&Link],
    clash: Option<&(String, String)>,
    evidence: &EvidenceMap,
    t: &Thresholds,
) -> Recommendation {
    let first = &items[ranked[0]].name;
    let reason = |s: String| text::clip(&s, 300);
    if let (Kind::ConflictingRules, Some((x, y))) = (kind, clash) {
        return Recommendation {
            outcome: Outcome::KeepFirst,
            reason: reason(format!(
                "These rules contradict: \"{}\" against \"{}\". {first} comes first in your order, so it wins until one is changed.",
                text::clip(x, 100),
                text::clip(y, 100)
            )),
        };
    }
    let all_unused = ranked
        .iter()
        .all(|&i| evidence.get(&items[i].key()).is_some_and(Evidence::unused));
    if all_unused {
        return Recommendation {
            outcome: Outcome::Retire,
            reason: reason("Nothing loads any of these, and they do the same job.".to_owned()),
        };
    }
    // Bodies that line up, or whole texts with the same fingerprint, mean the same job. Agreement
    // only on the surface (name, triggers, description) means they only look alike.
    let deep = links.iter().any(|l| {
        l.agreed(t)
            .any(|s| matches!(s.signal, Signal::BodyDiff | Signal::Embedding))
    });
    if !deep {
        let surface: BTreeSet<&str> = links
            .iter()
            .flat_map(|l| l.agreed(t).map(|s| s.signal.as_str()))
            .collect();
        let surface: Vec<&str> = surface.into_iter().collect();
        return Recommendation {
            outcome: Outcome::SplitTriggers,
            reason: reason(format!(
                "They match on {} but their bodies differ, so they likely do different jobs. Keep both and give each its own triggers.",
                surface.join(" and ")
            )),
        };
    }
    // What each other member holds that the first lacks: its lines that line up with nothing in
    // the first.
    let f = &profiles[ranked[0]];
    let mut extra: Vec<(usize, usize)> = Vec::new();
    for &i in &ranked[1..] {
        let p = &profiles[i];
        let al = signals::align(&p.lines, &f.lines, t.line);
        let unique = al.a_to_b.iter().filter(|m| m.is_none()).count();
        if p.lines.len() >= 2 && unique as f64 >= 0.4 * p.lines.len() as f64 {
            extra.push((i, unique));
        }
    }
    if let Some(&(i, n)) = extra
        .iter()
        .max_by_key(|(i, n)| (*n, std::cmp::Reverse(*i)))
    {
        return Recommendation {
            outcome: Outcome::Combine,
            reason: reason(format!(
                "They do the same job, but {} has {n} lines that {first} lacks. Combine them into one; the draft quotes what it takes from each.",
                items[i].name
            )),
        };
    }
    Recommendation {
        outcome: Outcome::KeepFirst,
        reason: reason(format!(
            "{first} already covers what the others say. Keep it and mute the rest."
        )),
    }
}

/// A stable id from the members, whatever their order: `ov-`, the first name in sorted order, and
/// eight hex digits of a hash of every member.
pub fn cluster_id(members: &[ItemRef]) -> String {
    let mut keys: Vec<(String, String)> = members
        .iter()
        .map(|r| (r.source.clone(), r.path.clone()))
        .collect();
    keys.sort();
    // FNV-1a, 64-bit: tiny, fixed and the same on every machine.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (s, p) in &keys {
        for b in s.bytes().chain([0]).chain(p.bytes()).chain([0xff]) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    let leaf = keys[0]
        .1
        .rsplit('/')
        .next()
        .unwrap_or("item")
        .trim_end_matches(".md")
        .trim_end_matches(".mdc");
    let slug: String = leaf
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let slug: String = slug.chars().take(40).collect();
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "item" } else { slug };
    format!("ov-{slug}-{:08x}", (h >> 32) as u32)
}

/// Carries a person's decisions over from an earlier run: a cluster with the same id keeps its
/// state and proposal, and a conflicting-rules cluster its link proposal, so a dismissed overlap
/// stays dismissed. New clusters stay open.
pub fn carry(previous: &[Overlap], report: &mut Report) {
    let before: BTreeMap<&str, &Overlap> = previous.iter().map(|o| (o.id.as_str(), o)).collect();
    for c in &mut report.clusters {
        if let Some(old) = before.get(c.overlap.id.as_str()) {
            c.overlap.state = old.state;
            c.overlap.proposal = old.proposal.clone();
            c.overlap.found = old.found.clone();
            if let (Some(now), Some(then)) = (&mut c.overlap.contradicts, &old.contradicts) {
                now.proposal = then.proposal.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests;

/// Every signal's score for two of `items`, as [`detect`] weighs them: for a person asking why two
/// items did or didn't cluster. Weights come from the whole set, so pass the same items `detect` saw.
pub fn compare(items: &[Candidate], a: usize, b: usize, t: &Thresholds) -> Vec<Score> {
    let profiles: Vec<Profile> = items.iter().map(Profile::of).collect();
    let weights = Weights::of(&profiles);
    let mut forced = *t;
    forced.name = 0.0;
    signals::score(&profiles[a], &profiles[b], &weights, &forced)
        .into_iter()
        .map(|s| Score {
            score: round(s.score),
            ..s
        })
        .collect()
}
