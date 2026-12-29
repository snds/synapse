//! Which skills lead a request when integrations are on (skill order spec, sections 1 to 3, and
//! the near-miss question of section 4). The spec and its cases are the reference workspace's
//! `02-shared-references/skill-order-spec.md` and `09-tools/fixtures/skill_order/`, and its Python
//! router passes the same cases.
//!
//! - **The workspace's rules always win.** Frameworks, a matched skill's bans and its after-work
//!   checks are counted before anything becomes a backup.
//! - **Fit is mechanical.** Names and phrases are compared in one normal form ([`crate::words`]);
//!   no model is asked.
//! - **With no integration on, nothing here applies**: the answer is the plain load set's.
//!
//! This file takes plain inputs and reads no files. [`crate::integrations`] builds them.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

use crate::matching::{spans, term_matches};
use crate::words::{Word, find, find_loose, forms, words};

/// The id that stands for the workspace's own skills in the stack.
pub const WORKSPACE: &str = "workspace";

/// What turns a name down when it comes right before it, with "the" allowed between.
const NO: [&str; 19] = [
    "don't use",
    "do not use",
    "not use",
    "never use",
    "stop using",
    "not",
    "not with",
    "not using",
    "not via",
    "no",
    "without",
    "without using",
    "instead of",
    "instead of using",
    "rather than",
    "rather than using",
    "skip",
    "avoid",
    "avoid using",
];
/// Marks that keep a turn-down from reaching the name after them.
const STOPS: [char; 8] = [',', '.', ';', ':', '!', '?', '\u{2013}', '\u{2014}'];
/// What an everyday word needs right before it to count as a name.
const CALLS: [&str; 4] = ["use", "using", "with", "via"];

/// A workspace skill, as the order needs it.
#[derive(Debug, Clone, Default)]
pub struct Skill {
    pub name: String,
    /// Lowercased and trimmed, as the plain router compares them.
    pub triggers: Vec<String>,
    /// Its load chain, foundations first, ending with the skill.
    pub chain: Vec<String>,
    pub foundation: bool,
    pub governed_by: Vec<String>,
    /// Used from an outside source: its own checks and bans never join the workspace's.
    pub linked: bool,
}

/// One part of an integration this request could load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub id: String,
    /// A skill says how to do a job, so one that leads replaces the others. Nothing else does.
    pub skill: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Phrase {
    pub text: String,
    pub strong: bool,
    /// Set by the person, so nothing learned changes it.
    pub by_hand: bool,
    pub parts: Vec<String>,
    /// The phrase it is another wording of, whose parts it has.
    pub stands_for: Option<String>,
}

/// An integration that is on for this request.
#[derive(Debug, Clone, Default)]
pub struct Integration {
    pub id: String,
    pub lead_when_fits: bool,
    /// Its names, each with the parts it loads.
    pub names: Vec<(String, Vec<String>)>,
    pub everyday: bool,
    pub phrases: Vec<Phrase>,
    pub not_for: Vec<String>,
    pub covers: Vec<String>,
    /// The parts that can be used here, in the integration's own order.
    pub parts: Vec<Part>,
}

/// What a caller can show the person.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CanAsk {
    Card,
    Line,
    #[default]
    None,
}

/// What the person said to an earlier near-miss question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub term: String,
    /// The integration and phrase the term now stands for. None when the answer was no, when there
    /// was none, or when it was for another chat.
    pub means: Option<(String, String)>,
}

/// What the caller knows besides the request.
#[derive(Debug, Clone, Default)]
pub struct Caller {
    /// The chat's id, so an answer meant for one chat holds only there.
    pub chat: Option<String>,
    /// Integration and phrase pairs this chat has corrected.
    pub set_aside: Vec<(String, String)>,
    /// Integration and phrase pairs a confirmed learned change made weak.
    pub stepped_back: Vec<(String, String)>,
    pub answers: Vec<Answer>,
    pub can_ask: CanAsk,
    /// This chat already had its question.
    pub asked: bool,
    /// The work is in an employer's repository, or one nobody could identify.
    pub employer: bool,
    /// The caller enforces the limits of a clear risk, so it may have a locked part.
    pub limits: bool,
}

/// Who does one job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Lead {
    pub phrase: String,
    /// An integration's id, or a workspace skill's name.
    pub lead: String,
    /// What backs it up for this phrase.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backup: Vec<String>,
}

/// How a near-miss question reaches the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "kebab-case")]
pub enum How {
    Card,
    Line,
    /// It isn't shown. It goes on the list.
    List,
}

/// A term that probably means a phrase, and isn't close enough to count as one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct NearMiss {
    /// As the request writes it.
    pub term: String,
    pub phrase: String,
    pub integrations: Vec<String>,
    pub how: How,
}

/// The order for one request. An integration's part is written `integration:part`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Order {
    /// In load order.
    pub load: Vec<String>,
    /// In the order the phrases appear in the request.
    pub leads: Vec<Lead>,
    /// Not loaded, in stack order.
    pub backup: Vec<String>,
    /// The after-work checks of every skill that matched.
    pub checks: Vec<String>,
    /// The backups whose bans still count.
    pub bans_from: Vec<String>,
    /// Integrations to mention without loading.
    pub suggest: Vec<String>,
    pub ask: Option<NearMiss>,
}

/// A stretch of the request: where it starts, and where it has ended.
type Span = (usize, usize);

/// One phrase that made an integration fit.
#[derive(Debug, Clone)]
struct Job {
    /// The integration, by its place in the list.
    of: usize,
    /// In normal form: the phrase, or the one it stands for.
    key: Vec<String>,
    /// The wording that matched, in normal form.
    said: Vec<String>,
    /// Lowercase, as it was written.
    text: String,
    parts: Vec<String>,
    /// Where it is in the request, in words.
    at: Span,
    named: bool,
}

/// How an integration answers the test.
enum Fit {
    No,
    Suggest,
    Yes(Vec<Job>),
}

/// The request, read once.
struct Request {
    text: String,
    words: Vec<Word>,
    lowered: String,
    /// For each byte of `lowered`, the byte of `text` it came from.
    from: Vec<usize>,
}

impl Request {
    fn read(text: &str) -> Request {
        let mut lowered = String::new();
        let mut from = Vec::new();
        for (i, c) in text.char_indices() {
            let before = lowered.len();
            lowered.extend(c.to_lowercase());
            from.extend(std::iter::repeat_n(i, lowered.len() - before));
        }
        from.push(text.len());
        Request {
            words: words(text),
            text: text.to_owned(),
            lowered,
            from,
        }
    }

    /// Where a workspace trigger appears, in bytes of the request.
    fn trigger(&self, t: &str) -> Vec<Span> {
        if !term_matches(t, &self.lowered) {
            return Vec::new();
        }
        let all = spans(t, &self.lowered);
        all.iter()
            .map(|&(a, b)| (self.from[a], self.from[b]))
            .collect()
    }

    /// Words, as bytes of the request.
    fn bytes(&self, (a, b): Span) -> Span {
        (self.words[a].start, self.words[b - 1].end)
    }

    /// The words right before this one are one of these.
    fn after(&self, at: usize, any: &[Vec<String>]) -> Option<usize> {
        any.iter().find_map(|p| {
            let start = at.checked_sub(p.len())?;
            let run = self.words[start..at].iter().map(|w| &w.form);
            run.eq(p.iter()).then_some(start)
        })
    }

    /// Nothing stops the sentence between these words: "No, OpenUI for this" names it.
    fn runs_on(&self, from: usize, to: usize) -> bool {
        self.words[from..=to].windows(2).all(|w| {
            let gap = &self.text[w[0].end..w[1].start];
            !gap.contains(|c| STOPS.contains(&c))
        })
    }

    /// A name here is being turned down. "Why not OpenUI?" suggests it instead.
    fn refused(&self, name: usize) -> bool {
        let at = name;
        let the = at > 0 && self.words[at - 1].form == "the";
        let no: Vec<Vec<String>> = NO.iter().map(|p| forms(p)).collect();
        let places = [Some(at), the.then(|| at - 1)];
        places.into_iter().flatten().any(|at| {
            self.after(at, &no).is_some_and(|start| {
                let why = start > 0 && self.words[start - 1].form == "why";
                !why && self.runs_on(start, name)
            })
        })
    }
}

fn inside((a, b): Span, (c, d): Span) -> bool {
    c <= a && b <= d
}

/// The first place a name is used, and whether any place turns it down.
fn named(r: &Request, name: &str, everyday: bool) -> (Option<Span>, bool) {
    let calls: Vec<Vec<String>> = CALLS.iter().map(|c| forms(c)).collect();
    let mut all = find(&forms(name), &r.words);
    all.retain(|&(at, _)| !everyday || r.after(at, &calls).is_some());
    let no = all.iter().any(|&(at, _)| r.refused(at));
    (all.first().copied(), no)
}

/// Every phrase of an integration here, with answers that taught it another wording.
fn phrases(i: &Integration, caller: &Caller) -> Vec<Phrase> {
    let mut all = i.phrases.clone();
    for a in &caller.answers {
        if let Some((_, phrase)) = a.means.as_ref().filter(|(id, _)| *id == i.id) {
            all.push(Phrase {
                text: a.term.clone(),
                strong: true,
                by_hand: true,
                parts: Vec::new(),
                stands_for: Some(phrase.clone()),
            });
        }
    }
    let known = all.clone();
    for p in &mut all {
        let Some(of) = p.stands_for.as_deref().map(forms) else {
            continue;
        };
        if let Some(main) = known
            .iter()
            .find(|k| k.stands_for.is_none() && forms(&k.text) == of)
        {
            p.parts.clone_from(&main.parts);
        }
    }
    all
}

fn listed(pairs: &[(String, String)], id: &str, key: &[String]) -> bool {
    pairs.iter().any(|(i, p)| i == id && forms(p) == key)
}

impl Phrase {
    /// What it is compared as: itself, or the phrase it stands for.
    fn key(&self) -> Vec<String> {
        forms(self.stands_for.as_deref().unwrap_or(&self.text))
    }

    fn main(&self) -> String {
        let text = self.stands_for.as_deref().unwrap_or(&self.text);
        text.to_lowercase()
    }
}

/// Where an integration's phrases with a usable part are in the request, in bytes.
fn matches(r: &Request, i: &Integration, caller: &Caller) -> Vec<Span> {
    let here = |p: &Phrase| i.parts.iter().any(|x| p.parts.contains(&x.id));
    let all = phrases(i, caller).into_iter().filter(here);
    all.flat_map(|p| find(&forms(&p.text), &r.words))
        .map(|at| r.bytes(at))
        .collect()
}

/// The test of section 2, from "is it turned down" on. `longer` holds every phrase and trigger
/// that matched, and `own` this integration's: once the request names it, only its own count.
fn fit(
    r: &Request,
    of: usize,
    i: &Integration,
    caller: &Caller,
    longer: &[Span],
    own: &[Span],
) -> Fit {
    let usable = |ids: &[String]| -> Vec<String> {
        let here = |id: &&String| i.parts.iter().any(|p| p.id == **id);
        ids.iter().filter(here).cloned().collect()
    };
    let mut name = None;
    for (text, parts) in &i.names {
        let (at, no) = named(r, text, i.everyday);
        if no {
            return Fit::No;
        }
        if let (Some(at), None) = (at, &name) {
            name = Some((text, usable(parts), at));
        }
    }

    let mut strong = Vec::new();
    let mut weak = Vec::new();
    let mut aside = false;
    for p in phrases(i, caller) {
        let parts = usable(&p.parts);
        let said = forms(&p.text);
        let places = find(&said, &r.words);
        let key = p.key();
        let whole = |at: &Span| {
            let at = r.bytes(*at);
            let longer = if name.is_some() { own } else { longer };
            !longer.iter().any(|&l| l != at && inside(at, l))
        };
        let Some(&first) = places.first().filter(|_| !parts.is_empty()) else {
            continue;
        };
        let back = !p.by_hand && listed(&caller.stepped_back, &i.id, &key);
        let job = |at: Span| Job {
            of,
            text: p.main(),
            key: key.clone(),
            said: said.clone(),
            parts: parts.clone(),
            at,
            named: name.is_some(),
        };
        if !p.strong || back {
            weak.push(job(first));
        } else if let Some(&at) = places.iter().find(|at| whole(at)) {
            aside |= listed(&caller.set_aside, &i.id, &key);
            strong.push(job(at));
        }
    }

    if let Some((text, parts, at)) = name {
        if !strong.is_empty() {
            return Fit::Yes(strong);
        }
        if !weak.is_empty() {
            return Fit::Yes(weak);
        }
        if !parts.is_empty() {
            let said = forms(text);
            return Fit::Yes(vec![Job {
                of,
                key: said.clone(),
                said,
                text: text.to_lowercase(),
                parts,
                at,
                named: true,
            }]);
        }
    }
    let bars = i.not_for.iter().map(|n| forms(n));
    if bars.into_iter().any(|n| !find(&n, &r.words).is_empty()) {
        return Fit::No;
    }
    if aside {
        strong.retain(|j| !listed(&caller.set_aside, &i.id, &j.key));
    }
    if !strong.is_empty() {
        Fit::Yes(strong)
    } else if aside || !weak.is_empty() {
        Fit::Suggest
    } else {
        Fit::No
    }
}

/// Where everything sits in the stack.
struct Stack(BTreeMap<String, (usize, usize)>);

impl Stack {
    fn new(stack: &[Vec<String>], integrations: &[Integration]) -> Stack {
        let mut at = BTreeMap::new();
        for (n, entry) in stack.iter().enumerate() {
            for (m, id) in entry.iter().enumerate() {
                at.entry(id.clone()).or_insert((n, m));
            }
        }
        let ids: BTreeSet<&str> = integrations.iter().map(|i| i.id.as_str()).collect();
        for id in ids.into_iter().chain([WORKSPACE]) {
            let next = at.values().map(|(n, _)| n + 1).max().unwrap_or(0);
            at.entry(id.to_owned()).or_insert((next, 0));
        }
        Stack(at)
    }

    fn at(&self, id: &str) -> (usize, usize) {
        self.0.get(id).copied().unwrap_or((usize::MAX, 0))
    }

    /// Ids from top to bottom.
    fn ids(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self.0.keys().map(String::as_str).collect();
        all.sort_by_key(|id| self.at(id));
        all
    }
}

/// The phrases that are one job: the same phrase, or ones that share a workspace skill, however
/// many steps that takes. Each group and the list are in the order of the request.
fn grouped(jobs: &[Job], same: &[BTreeSet<usize>]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for n in 0..jobs.len() {
        let one = |m: &usize| jobs[*m].key == jobs[n].key || !same[*m].is_disjoint(&same[n]);
        let (with, mut rest): (Vec<_>, Vec<_>) = out
            .into_iter()
            .partition(|g: &Vec<usize>| g.iter().any(one));
        let mut group: Vec<usize> = with.into_iter().flatten().chain([n]).collect();
        group.sort_unstable();
        rest.push(group);
        rest.sort_unstable();
        out = rest;
    }
    out
}

fn push(list: &mut Vec<String>, item: &str) {
    if !list.iter().any(|x| x == item) {
        list.push(item.to_owned());
    }
}

/// Skills' chains merged, each skill once.
fn chains<'a>(skills: &'a [Skill], names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out = Vec::new();
    for name in names {
        for step in skills
            .iter()
            .filter(|s| s.name == name)
            .flat_map(|s| &s.chain)
        {
            push(&mut out, step);
        }
    }
    out
}

/// What a request says about an item by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub item: String,
    /// An integration, not a workspace skill.
    pub integration: bool,
    /// It turns it down, instead of asking for it.
    pub refused: bool,
}

/// The integrations and workspace skills a request names. A name inside a longer one that is also
/// named doesn't count.
pub fn said<'a>(
    request: &str,
    skills: impl Iterator<Item = &'a str>,
    integrations: &[Integration],
) -> Vec<Said> {
    let r = Request::read(request);
    let mut found: Vec<(Span, Said)> = Vec::new();
    let mut look = |item: &str, name: &str, everyday: bool, integration: bool| {
        if let (Some(at), refused) = named(&r, name, everyday) {
            let item = item.to_owned();
            found.push((
                at,
                Said {
                    item,
                    integration,
                    refused,
                },
            ));
        }
    };
    for i in integrations {
        for (name, _) in &i.names {
            look(&i.id, name, i.everyday, true);
        }
    }
    for s in skills {
        look(s, s, forms(s).len() == 1, false);
    }
    let mut out: Vec<Said> = Vec::new();
    for (at, s) in &found {
        let longer = found.iter().any(|(l, _)| l != at && inside(*at, *l));
        if !longer && !out.iter().any(|o| o.item == s.item) {
            out.push(s.clone());
        }
    }
    out
}

/// The integration and phrase pairs in a request that would lead on their own, even when a learned
/// step back, an earlier correction or a higher integration kept them from it.
pub fn held(request: &str, integrations: &[Integration], caller: &Caller) -> Vec<(String, String)> {
    let r = Request::read(request);
    let mut out = Vec::new();
    for i in integrations {
        for p in phrases(i, caller).iter().filter(|p| p.strong) {
            let pair = (i.id.clone(), p.main());
            let there = !find(&forms(&p.text), &r.words).is_empty();
            if there && !out.contains(&pair) {
                out.push(pair);
            }
        }
    }
    out
}

/// The order for a request. `integrations` holds only the ones that are on here.
pub fn order(
    request: &str,
    skills: &[Skill],
    integrations: &[Integration],
    stack: &[Vec<String>],
    caller: &Caller,
) -> Order {
    let r = Request::read(request);
    let stack = Stack::new(stack, integrations);
    let hits: Vec<Vec<Span>> = skills
        .iter()
        .map(|s| s.triggers.iter().flat_map(|t| r.trigger(t)).collect())
        .collect();

    // Every phrase and trigger that matched, so a short one inside a longer one doesn't count.
    let mut longer: Vec<Span> = hits.iter().flatten().copied().collect();
    let own: Vec<Vec<Span>> = integrations
        .iter()
        .map(|i| matches(&r, i, caller))
        .collect();
    longer.extend(own.iter().flatten());

    let mut jobs: Vec<Job> = Vec::new();
    let mut out = Order::default();
    let mut by_stack: Vec<usize> = (0..integrations.len()).collect();
    by_stack.sort_by_key(|&n| stack.at(&integrations[n].id));
    for &n in &by_stack {
        match fit(&r, n, &integrations[n], caller, &longer, &own[n]) {
            Fit::No => {}
            Fit::Suggest => out.suggest.push(integrations[n].id.clone()),
            Fit::Yes(found) => {
                for j in found {
                    if !jobs.iter().any(|k| k.of == j.of && k.key == j.key) {
                        jobs.push(j);
                    }
                }
            }
        }
    }
    jobs.sort_by_key(|j| j.at.0);

    // The workspace skills that do each job. One that shares the phrase counts as matched, even
    // where the plain router's exact match missed it.
    let mut matched: Vec<bool> = hits.iter().map(|h| !h.is_empty()).collect();
    let mut same: Vec<BTreeSet<usize>> = Vec::new();
    let shares = |j: &Job, s: &Skill| {
        let mut all = s.triggers.iter().map(|t| forms(t));
        all.any(|t| t == j.key || t == j.said)
    };
    for j in &jobs {
        let mut with = BTreeSet::new();
        for (n, s) in skills.iter().enumerate() {
            if shares(j, s) {
                matched[n] = true;
                with.insert(n);
            } else if matched[n] && integrations[j.of].covers.contains(&s.name) {
                with.insert(n);
            }
        }
        same.push(with);
    }

    // Whether the request names each skill, or turns it down. One word on its own, such as "figma",
    // is a name only where an everyday word would be.
    let said: Vec<(bool, bool)> = skills
        .iter()
        .map(|s| {
            let (at, no) = named(&r, &s.name, forms(&s.name).len() == 1);
            (at.is_some() && !no, no && !jobs.is_empty())
        })
        .collect();

    // Who leads each job, and what that leaves as a backup.
    let mut parts_in: BTreeSet<(usize, String)> = BTreeSet::new();
    let mut parts_out: Vec<(usize, String)> = Vec::new();
    let mut skills_in: HashSet<usize> = HashSet::new();
    let mut skills_out: HashSet<usize> = (0..skills.len())
        .filter(|&n| matched[n] && said[n].1)
        .collect();
    for group in grouped(&jobs, &same) {
        let rivals: Vec<&Job> = group.iter().map(|&n| &jobs[n]).collect();
        let with: BTreeSet<usize> = group.iter().flat_map(|&n| &same[n]).copied().collect();
        let able: Vec<usize> = with.iter().copied().filter(|&s| !said[s].1).collect();
        let place = |k: &Job| stack.at(&integrations[k.of].id);
        let best = |keep: &dyn Fn(&Job) -> bool| -> Option<&Job> {
            let kept = rivals.iter().copied().filter(|k| keep(k));
            kept.min_by_key(|k| place(k))
        };
        let called = able.iter().copied().find(|&s| said[s].0);
        let by_name = best(&|k| k.named);
        // In order: the one the request names, the highest integration that is preferred, the
        // workspace's skills, the highest integration.
        let lead: Result<&Job, usize> = match (by_name, called) {
            (Some(k), Some(s)) if stack.at(WORKSPACE) < place(k) => Err(s),
            (Some(k), _) => Ok(k),
            (None, Some(s)) => Err(s),
            (None, None) => match best(&|k| integrations[k.of].lead_when_fits) {
                Some(k) => Ok(k),
                None => able
                    .first()
                    .map_or_else(|| Ok(best(&|_| true).unwrap_or(rivals[0])), |&s| Err(s)),
            },
        };

        let entry = |id: &str| stack.at(id).0;
        let (id, text, whole, at) = match lead {
            Ok(k) => {
                let i = &integrations[k.of];
                let mine = |p: &Part| {
                    rivals
                        .iter()
                        .any(|r| r.of == k.of && r.parts.contains(&p.id))
                };
                let skill = i.parts.iter().any(|p| p.skill && mine(p));
                (i.id.as_str(), k.text.as_str(), skill, entry(&i.id))
            }
            Err(s) => {
                let first = rivals[0].text.as_str();
                (skills[s].name.as_str(), first, true, entry(WORKSPACE))
            }
        };
        // A lead with no skill in it doesn't say how to do the job, so nothing steps back for it.
        let stays = |id: &str| !whole || entry(id) == at;
        let mut backup = Vec::new();
        for k in &rivals {
            let i = &integrations[k.of];
            let loads = lead.is_ok_and(|l| l.of == k.of) || stays(&i.id);
            for p in &k.parts {
                if loads {
                    parts_in.insert((k.of, p.clone()));
                } else {
                    parts_out.push((k.of, p.clone()));
                    push(&mut backup, &format!("{}:{p}", i.id));
                }
            }
        }
        for &s in &with {
            if !said[s].1 && (lead.is_err() || stays(WORKSPACE)) {
                skills_in.insert(s);
            } else {
                skills_out.insert(s);
                push(&mut backup, &skills[s].name);
            }
        }
        out.leads.push(Lead {
            phrase: text.to_owned(),
            lead: id.to_owned(),
            backup,
        });
    }

    // A skill that steps back for one phrase still loads for another of its own.
    let elsewhere = |s: usize| {
        let gone = |at: Span| {
            let mut mine = jobs.iter().zip(&same).filter(|(_, w)| w.contains(&s));
            mine.any(|(j, _)| {
                inside(at, r.bytes(j.at)) || integrations[j.of].covers.contains(&skills[s].name)
            })
        };
        !said[s].1 && hits[s].iter().any(|&at| !gone(at))
    };
    let loads = |s: usize| {
        matched[s] && (!skills_out.contains(&s) || skills_in.contains(&s) || elsewhere(s))
    };

    let names = |keep: &dyn Fn(usize) -> bool| -> Vec<&str> {
        let all = skills.iter().enumerate().filter(|(n, _)| keep(*n));
        all.map(|(_, s)| s.name.as_str()).collect()
    };
    let load = chains(skills, names(&loads).into_iter());
    let is_foundation = |n: &str| skills.iter().any(|s| s.name == n && s.foundation);
    let load = crate::foundations_first(&load, is_foundation);
    let backup = names(&|n| matched[n] && !loads(n) && !load.contains(&skills[n].name));

    for id in stack.ids() {
        if id == WORKSPACE {
            out.load.extend(load.iter().cloned());
            out.backup.extend(backup.iter().map(|b| (*b).to_owned()));
        }
        for j in jobs.iter().filter(|j| integrations[j.of].id == id) {
            for p in &j.parts {
                if parts_in.contains(&(j.of, p.clone())) {
                    push(&mut out.load, &format!("{id}:{p}"));
                }
            }
        }
        for (of, p) in &parts_out {
            if integrations[*of].id == id && !parts_in.contains(&(*of, p.clone())) {
                push(&mut out.backup, &format!("{id}:{p}"));
            }
        }
    }
    for l in &mut out.leads {
        l.backup.retain(|b| out.backup.contains(b));
    }

    // The checks of every skill that matched, before any stepped back.
    for name in chains(skills, names(&|n| matched[n]).into_iter()) {
        let own = skills.iter().filter(|s| s.name == name && !s.linked);
        for check in own.flat_map(|s| &s.governed_by) {
            push(&mut out.checks, check);
        }
    }
    let own = skills.iter().filter(|s| !s.linked);
    let own: HashSet<&str> = own.map(|s| s.name.as_str()).collect();
    let bans = out.backup.iter().filter(|b| own.contains(b.as_str()));
    out.bans_from = bans.cloned().collect();

    if jobs.is_empty() && !said.iter().any(|s| s.0) {
        out.ask = near_miss(&r, integrations, &by_stack, &hits, caller);
    }
    out
}

/// "Generating UIs" probably means "generative UI", and word forms can't join them safely. When
/// that leaves the agent with nothing to go on, the person is asked once.
fn near_miss(
    r: &Request,
    integrations: &[Integration],
    by_stack: &[usize],
    hits: &[Vec<Span>],
    caller: &Caller,
) -> Option<NearMiss> {
    if caller.employer {
        return None;
    }
    let mut near: Vec<(usize, Vec<String>, String, Span)> = Vec::new();
    for &n in by_stack {
        let i = &integrations[n];
        let said: Vec<_> = i
            .names
            .iter()
            .map(|(t, _)| named(r, t, i.everyday))
            .collect();
        let refused = said.iter().any(|(_, no)| *no);
        if !refused && said.iter().any(|(at, _)| at.is_some()) {
            return None;
        }
        let mut bars = i.not_for.iter().map(|t| forms(t));
        // Only one that could lead makes a term unclear.
        if refused || !i.lead_when_fits || bars.any(|b| !find(&b, &r.words).is_empty()) {
            continue;
        }
        for p in phrases(i, caller) {
            let said = forms(&p.text);
            let key = p.key();
            let back = !p.by_hand && listed(&caller.stepped_back, &i.id, &key);
            if !p.strong || back || said.len() < 2 {
                continue;
            }
            for at in find_loose(&said, &r.words) {
                let usable = i.parts.iter().any(|x| p.parts.contains(&x.id));
                if usable && !listed(&caller.set_aside, &i.id, &key) {
                    near.push((n, key.clone(), p.main(), at));
                }
            }
        }
    }
    let (_, key, phrase, at) = near.first()?.clone();
    if near.iter().any(|(_, k, _, _)| *k != key) {
        return None;
    }
    let span = r.bytes(at);
    if hits.iter().flatten().any(|&h| !inside(h, span)) {
        return None;
    }
    let term = r.text[span.0..span.1].to_owned();
    let same = forms(&term);
    if caller.answers.iter().any(|a| forms(&a.term) == same) {
        return None;
    }
    let mut who = Vec::new();
    for (n, ..) in &near {
        push(&mut who, &integrations[*n].id);
    }
    let how = match caller.can_ask {
        _ if caller.asked => How::List,
        CanAsk::Card => How::Card,
        CanAsk::Line => How::Line,
        CanAsk::None => How::List,
    };
    Some(NearMiss {
        term,
        phrase,
        integrations: who,
        how,
    })
}
