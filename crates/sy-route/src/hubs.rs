//! Hub depth (plan 11 §7): does a hub hold depth that belongs in its spokes?
//!
//! A hub loads in full before any of its spokes. When it also carries a subspecialty's depth, an
//! agent answers from the hub, the spoke never loads, and the two copies drift (the design audit's
//! `ds-advisor`: 6,743 words of strategy, tokens and visual foundations above its own spokes).
//! This reads each hub's sections and sorts every one into a kind:
//!
//! - **routing:** points at the hub's spokes (a spoke table, "route to …"). Hub material.
//! - **contract:** a section every hub carries by design: principles, boundaries, the execution
//!   protocol and verb grammar (framework #13's L2), references. Hub material unless its wording
//!   is copied; one over [`Limits::heavy_words`] is reported as heavy.
//! - **standard:** short guidance that holds for the whole area. Hub material.
//! - **duplicate:** its wording is largely in one spoke or foundation already.
//! - **territory:** it covers what one spoke or foundation covers, in other words.
//! - **homeless:** long and specific, and no spoke owns its subject: a spoke, or a reference file
//!   the hub reads on demand, is missing.
//!
//! The comparisons are mechanical: five-word shingles for wording, TF-IDF cosine over the whole
//! workspace's skills for subject. The kinds are a reviewer's starting point, not an edit: moving
//! a section is a reviewed change, and nothing here writes.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Router;
use crate::suite::{Entry, entries};

/// Words too common to tell two texts apart.
const STOP: &str = "the and for are not any all can its this that with from into your their there \
    which what when where will would should could must have has had does done make makes made \
    use used using also only more most each every other such about across over under like than \
    then them they these those been being were was you our out one two three how why who skill \
    skills spoke spokes hub hubs load loads see per via just very much many some same here";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Routing,
    Contract,
    Standard,
    Duplicate,
    Territory,
    Homeless,
}

impl Kind {
    /// Whether the section is a candidate to move out of the hub.
    pub fn movable(self) -> bool {
        matches!(self, Kind::Duplicate | Kind::Territory | Kind::Homeless)
    }
}

/// The thresholds that sort a section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    /// Share of a section's five-word shingles found in one spoke: a duplicate.
    pub duplicate: f64,
    /// TF-IDF cosine with one spoke: its territory.
    pub territory: f64,
    /// A section this long that no spoke owns is homeless.
    pub homeless_words: usize,
    /// Shorter sections are standards unless they duplicate.
    pub min_words: usize,
    /// A section must resemble its one spoke this much more than the next spoke to be territory.
    pub focus: f64,
    /// A contract section this long is reported as heavy.
    pub heavy_words: usize,
    /// The thin-hub budget (the routing suite's).
    pub hub_words: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            duplicate: 0.15,
            territory: 0.30,
            homeless_words: 250,
            min_words: 120,
            focus: 0.15,
            heavy_words: 600,
            hub_words: 1_500,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Section {
    pub heading: String,
    pub words: usize,
    pub kind: Kind,
    /// The spoke or foundation it duplicates or covers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Its best shingle containment and cosine against the hub's spokes and foundations.
    pub shared_wording: f64,
    pub subject: f64,
    /// The second-best cosine: a section about the whole area resembles every spoke a little.
    pub second: f64,
    /// Cosine with all the hub's spokes together.
    pub area: f64,
    /// How many of the hub's spokes it names.
    pub names: usize,
    /// A contract section over the heavy limit.
    pub heavy: bool,
    /// What a reviewer needs beside the flag (movable sections only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<Context>,
    /// An accepted exception that covers it ([`crate::exceptions`]): `id: reason`. An accepted
    /// section is listed, never counted as movable or heavy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accepted: Option<String>,
}

/// The lateral context a movable section's review needs, or why it needs none (Sean, 2026-10-23:
/// a change for review brings the context it needs to be judged, and says when it needs none).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Context {
    pub needed: bool,
    /// Why it is or isn't needed, in one line.
    pub reason: String,
    /// What the section shares with its target: the longest common passages (a duplicate) or the
    /// terms that carry the shared subject (territory); for a homeless section, the nearest spoke.
    pub evidence: Vec<String>,
    /// Skills whose load chain brings this hub in, so this section loads with each of them.
    pub loaded_with: usize,
    /// Workspace files that point at this section (its anchor or heading) or at the target.
    pub referrers: Vec<String>,
    /// Decision and memory notes that name the hub or the target.
    pub governed_by: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hub {
    pub name: String,
    pub words: usize,
    pub spokes: usize,
    pub sections: Vec<Section>,
    /// Words in sections that are candidates to move.
    pub movable: usize,
    /// The hub's size if they moved.
    pub after: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub limits: Limits,
    pub hubs: Vec<Hub>,
    /// Exceptions for hub sections that matched no section: stale, to remove.
    pub unused_exceptions: Vec<String>,
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

fn terms(text: &str, stop: &HashSet<&str>) -> Vec<String> {
    words(text)
        .into_iter()
        .filter(|w| {
            w.chars().count() >= 3
                && !stop.contains(w.as_str())
                && !w.chars().all(|c| c.is_ascii_digit())
        })
        .collect()
}

fn shingles(text: &str) -> HashSet<String> {
    let w = words(text);
    w.windows(5).map(|s| s.join(" ")).collect()
}

/// A TF-IDF vector, normalized.
fn vector(text: &str, idf: &HashMap<String, f64>, stop: &HashSet<&str>) -> HashMap<String, f64> {
    let mut v: HashMap<String, f64> = HashMap::new();
    for t in terms(text, stop) {
        *v.entry(t).or_default() += 1.0;
    }
    for (t, x) in v.iter_mut() {
        *x *= idf.get(t).copied().unwrap_or(1.0);
    }
    let norm = v.values().map(|x| x * x).sum::<f64>().sqrt();
    if norm > 0.0 {
        for x in v.values_mut() {
            *x /= norm;
        }
    }
    v
}

fn cosine(a: &HashMap<String, f64>, b: &HashMap<String, f64>) -> f64 {
    let (small, large) = if a.len() < b.len() { (a, b) } else { (b, a) };
    small
        .iter()
        .map(|(t, x)| x * large.get(t).copied().unwrap_or(0.0))
        .sum()
}

/// A body's level-two sections: (heading, text). The text before the first heading is the
/// intro; the generated `## Related` block is left out.
fn sections(body: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![("(intro)".to_owned(), String::new())];
    let mut fence = false;
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        if !fence && let Some(h) = line.strip_prefix("## ") {
            out.push((h.trim().to_owned(), String::new()));
            continue;
        }
        let last = out.last_mut().expect("an intro");
        last.1.push_str(line);
        last.1.push('\n');
    }
    out.into_iter()
        .filter(|(h, t)| h != "Related" && !t.trim().is_empty())
        .collect()
}

/// Headings of the sections a hub carries by design.
const CONTRACT: [&str; 23] = [
    "principle",
    "protocol",
    "grammar",
    "routing",
    "spoke",
    "network",
    "boundar",
    "cross-hub",
    "reference",
    "directive",
    "defaults",
    "when to use",
    "done-gate",
    "gate",
    "failure mode",
    "anti-pattern",
    "contract",
    "verbs",
    "modes",
    "disambiguation",
    "pillar",
    "operating",
    "command",
];

fn is_contract(heading: &str) -> bool {
    let h = heading.to_lowercase();
    CONTRACT.iter().any(|c| h.contains(c))
}

/// What one section looks like next to the hub's spokes.
#[derive(Debug, Clone, Copy)]
struct Signals {
    words: usize,
    /// Spokes it names, and the share of its lines that name one.
    names: usize,
    name_lines: f64,
    /// Best shingle containment in one spoke.
    wording: f64,
    /// Best and second-best cosine with one spoke; cosine with all the spokes together.
    best: f64,
    second: f64,
    area: f64,
}

/// Sorts one section. Area-wide guidance resembles every spoke a little, so territory needs
/// focus: clearly more like one spoke than the next, and than the spokes together.
fn classify(heading: &str, s: Signals, l: &Limits) -> Kind {
    let contract = is_contract(heading);
    if s.names >= 2 && s.name_lines >= 0.25 {
        Kind::Routing
    } else if contract && s.names >= 2 && s.wording < l.duplicate {
        // A protocol that hands each stage to a different spoke is routing in prose.
        Kind::Contract
    } else if s.wording >= l.duplicate && !heading.to_lowercase().contains("reference") {
        Kind::Duplicate
    } else if s.best > s.area
        && ((s.words >= l.min_words && s.best >= l.territory && s.best - s.second >= l.focus)
            // A long section twice as like one spoke as the next: the design audit's
            // ds-advisor, whose 2,689 words of visual principles were design-foundations'.
            || (s.words >= l.heavy_words && s.best >= l.territory * 2.0 / 3.0 && s.best >= 2.0 * s.second))
    {
        Kind::Territory
    } else if contract {
        Kind::Contract
    } else if s.words >= l.homeless_words && s.best < l.territory && s.area < l.territory {
        Kind::Homeless
    } else {
        Kind::Standard
    }
}

/// Reviews every hub with spokes in one workspace.
pub fn review(root: &Path, limits: &Limits) -> Report {
    review_with(root, limits, &[])
}

/// [`review`], with the workspace's accepted exceptions applied.
pub fn review_with(
    root: &Path,
    limits: &Limits,
    exceptions: &[crate::exceptions::Exception],
) -> Report {
    let mut used: HashSet<&str> = HashSet::new();
    let router = Router::load(root);
    let all: Vec<Entry> = entries(root, &router);
    let stop: HashSet<&str> = STOP.split_whitespace().collect();
    let by_name: HashMap<&str, &Entry> = all.iter().map(|e| (e.view.name.as_str(), e)).collect();

    // Document frequency over every skill's body.
    let n = all.len().max(1) as f64;
    let mut df: HashMap<String, usize> = HashMap::new();
    for e in &all {
        let seen: HashSet<String> = terms(&e.body, &stop).into_iter().collect();
        for t in seen {
            *df.entry(t).or_default() += 1;
        }
    }
    let idf: HashMap<String, f64> = df
        .into_iter()
        .map(|(t, d)| (t, (n / (1.0 + d as f64)).ln() + 1.0))
        .collect();

    let mut hubs = Vec::new();
    for h in all.iter().filter(|e| e.view.tier.as_deref() == Some("hub")) {
        let spokes: Vec<&Entry> = all
            .iter()
            .filter(|e| {
                e.hub.as_deref() == Some(h.view.name.as_str()) && e.view.name != h.view.name
            })
            .collect();
        if spokes.is_empty() {
            continue;
        }
        // What the hub's sections are compared with: its spokes and the foundations it loads.
        let mut others: Vec<&Entry> = spokes.clone();
        for step in &h.view.chain {
            if let Some(f) = by_name
                .get(step.as_str())
                .filter(|f| f.view.tier.as_deref() == Some("foundation"))
            {
                others.push(f);
            }
        }
        let other_vecs: Vec<(&str, HashMap<String, f64>, HashSet<String>)> = others
            .iter()
            .map(|o| {
                (
                    o.view.name.as_str(),
                    vector(&o.body, &idf, &stop),
                    shingles(&o.body),
                )
            })
            .collect();
        let spoke_names: Vec<String> = spokes.iter().map(|s| s.view.name.to_lowercase()).collect();
        let together: String = spokes
            .iter()
            .map(|s| s.body.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let area_vec = vector(&together, &idf, &stop);

        let mut out = Vec::new();
        for (heading, text) in sections(&h.body) {
            let wn = text.split_whitespace().count();
            let lower = text.to_lowercase();
            let names = spoke_names
                .iter()
                .filter(|s| lower.contains(s.as_str()))
                .count();
            let lines: Vec<&str> = lower.lines().filter(|l| !l.trim().is_empty()).collect();
            let name_lines = if lines.is_empty() {
                0.0
            } else {
                lines
                    .iter()
                    .filter(|l| spoke_names.iter().any(|s| l.contains(s.as_str())))
                    .count() as f64
                    / lines.len() as f64
            };
            let sv = vector(&text, &idf, &stop);
            let ss = shingles(&text);
            let mut best_w = (0.0, None);
            let mut best_s = (0.0, None);
            let mut second = 0.0f64;
            for (name, v, sh) in &other_vecs {
                let w = if ss.is_empty() {
                    0.0
                } else {
                    ss.intersection(sh).count() as f64 / ss.len() as f64
                };
                if w > best_w.0 {
                    best_w = (w, Some((*name).to_owned()));
                }
                let c = cosine(&sv, v);
                if c > best_s.0 {
                    second = second.max(best_s.0);
                    best_s = (c, Some((*name).to_owned()));
                } else {
                    second = second.max(c);
                }
            }
            let area = cosine(&sv, &area_vec);
            let kind = classify(
                &heading,
                Signals {
                    words: wn,
                    names,
                    name_lines,
                    wording: best_w.0,
                    best: best_s.0,
                    second,
                    area,
                },
                limits,
            );
            let target = match kind {
                Kind::Duplicate => best_w.1.clone(),
                Kind::Territory => best_s.1.clone(),
                _ => None,
            };
            // Evidence now, while the vectors are at hand; the workspace-wide parts come after.
            let evidence = match kind {
                Kind::Duplicate => other_vecs
                    .iter()
                    .find(|(n, _, _)| Some(*n) == best_w.1.as_deref())
                    .map(|(_, _, sh)| shared_runs(&text, sh))
                    .unwrap_or_default(),
                Kind::Territory => other_vecs
                    .iter()
                    .find(|(n, _, _)| Some(*n) == best_s.1.as_deref())
                    .map(|(_, v, _)| {
                        vec![format!(
                            "shared subject: {}",
                            shared_terms(&sv, v).join(", ")
                        )]
                    })
                    .unwrap_or_default(),
                Kind::Homeless => vec![format!(
                    "nearest: {} at {:.2}; the spokes together at {:.2}",
                    best_s.1.as_deref().unwrap_or("none"),
                    best_s.0,
                    area
                )],
                _ => Vec::new(),
            };
            let accepted = exceptions
                .iter()
                .find(|e| e.covers_section(&h.view.name, &heading));
            if let Some(e) = accepted {
                used.insert(e.id.as_str());
            }
            let context = (kind.movable() && accepted.is_none())
                .then(|| judge(kind, wn, best_w.0, best_w.1.as_deref(), evidence));
            out.push(Section {
                accepted: accepted.map(|e| format!("{}: {}", e.id, e.reason)),
                context,
                heading,
                words: wn,
                kind,
                target,
                shared_wording: (best_w.0 * 100.0).round() / 100.0,
                subject: (best_s.0 * 100.0).round() / 100.0,
                second: (second * 100.0).round() / 100.0,
                area: (area * 100.0).round() / 100.0,
                names,
                heavy: kind == Kind::Contract && wn > limits.heavy_words && accepted.is_none(),
            });
        }
        let movable: usize = out
            .iter()
            .filter(|s| s.kind.movable() && s.accepted.is_none())
            .map(|s| s.words)
            .sum();
        hubs.push(Hub {
            name: h.view.name.clone(),
            words: h.words,
            spokes: spokes.len(),
            after: h.words.saturating_sub(movable),
            movable,
            sections: out,
        });
    }
    // The workspace-wide context, only when some section needs it.
    if hubs
        .iter()
        .flat_map(|h| &h.sections)
        .any(|s| s.context.as_ref().is_some_and(|c| c.needed))
    {
        let notes = markdown_files(root);
        for h in &mut hubs {
            let loaded_with = all
                .iter()
                .filter(|e| e.view.name != h.name && e.view.chain.contains(&h.name))
                .count();
            for s in &mut h.sections {
                let Some(c) = s.context.as_mut().filter(|c| c.needed) else {
                    continue;
                };
                c.loaded_with = loaded_with;
                let anchor = slug(&s.heading);
                let target = s.target.clone();
                for (rel, text) in &notes {
                    if rel.ends_with(&format!("{}/SKILL.md", h.name)) {
                        continue;
                    }
                    let lower = text.to_lowercase();
                    let names_hub = lower.contains(&h.name);
                    let points = names_hub
                        && (lower.contains(&format!("#{anchor}"))
                            || lower.contains(&s.heading.to_lowercase()));
                    if points && c.referrers.len() < 8 {
                        c.referrers.push(rel.clone());
                    }
                    let decision = rel.contains("decision") || lower.contains("\ntype: decision");
                    let names_target = target.as_ref().is_some_and(|t| {
                        lower.contains(&format!("[[{t}]]")) || lower.contains(&format!("`{t}`"))
                    });
                    let names_hub_strictly = lower.contains(&format!("[[{}]]", h.name))
                        || lower.contains(&format!("`{}`", h.name));
                    if decision && (names_hub_strictly || names_target) && c.governed_by.len() < 6 {
                        c.governed_by.push(rel.clone());
                    }
                }
            }
        }
    }
    hubs.sort_by_key(|h| std::cmp::Reverse(h.movable));
    let unused_exceptions = exceptions
        .iter()
        .filter(|e| {
            (e.family.as_deref() == Some("hubs") || e.section.is_some())
                && !used.contains(e.id.as_str())
        })
        .map(|e| e.id.clone())
        .collect();
    Report {
        limits: limits.clone(),
        hubs,
        unused_exceptions,
    }
}

/// Whether a movable section needs context to be judged. An exact, short copy of what the
/// target already says needs none: removing it changes nothing else. A move of meaning does.
fn judge(
    kind: Kind,
    words: usize,
    wording: f64,
    target: Option<&str>,
    evidence: Vec<String>,
) -> Context {
    let (needed, reason) = match kind {
        Kind::Duplicate if wording >= 0.9 && words < 150 => (
            false,
            format!("no context needed: the same words are already in {}, so removing the copy changes nothing else", target.unwrap_or("the target")),
        ),
        Kind::Duplicate => (true, "part of it is copied: the reviewer needs the shared passages and what else points here before merging".to_owned()),
        Kind::Territory => (true, "a move of meaning: the reviewer needs the shared subject, what loads the hub, and the notes that govern either side".to_owned()),
        Kind::Homeless => (true, "no spoke owns it: the reviewer needs the nearest spoke and what points here to choose a new spoke or a reference file".to_owned()),
        _ => (false, String::new()),
    };
    Context {
        needed,
        reason,
        evidence,
        loaded_with: 0,
        referrers: Vec::new(),
        governed_by: Vec::new(),
    }
}

/// The longest passages a section shares with a target, from their common five-word runs.
fn shared_runs(text: &str, target: &HashSet<String>) -> Vec<String> {
    let w = words(text);
    let hit: Vec<bool> = (0..w.len().saturating_sub(4))
        .map(|i| target.contains(&w[i..i + 5].join(" ")))
        .collect();
    let mut covered = vec![false; w.len()];
    for (i, h) in hit.iter().enumerate() {
        if *h {
            for c in covered.iter_mut().skip(i).take(5) {
                *c = true;
            }
        }
    }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < w.len() {
        if covered[i] {
            let start = i;
            while i < w.len() && covered[i] {
                i += 1;
            }
            runs.push((start, i));
        } else {
            i += 1;
        }
    }
    runs.sort_by_key(|(a, b)| std::cmp::Reverse(b - a));
    runs.into_iter()
        .take(3)
        .map(|(a, b)| {
            let end = b.min(a + 25);
            let more = if b > end { " …" } else { "" };
            format!("\u{201c}{}{more}\u{201d}", w[a..end].join(" "))
        })
        .collect()
}

/// The terms that carry most of the cosine between two vectors.
fn shared_terms(a: &HashMap<String, f64>, b: &HashMap<String, f64>) -> Vec<String> {
    let mut t: Vec<(&String, f64)> = a
        .iter()
        .filter_map(|(k, x)| b.get(k).map(|y| (k, x * y)))
        .collect();
    t.sort_by(|x, y| y.1.total_cmp(&x.1));
    t.into_iter().take(8).map(|(k, _)| k.clone()).collect()
}

/// A heading's anchor, as GitHub and Obsidian make it.
pub(crate) fn slug(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
}

/// Every Markdown file in the workspace, as (relative path, text), skipping git, archives and
/// build output.
pub(crate) fn markdown_files(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in read.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !matches!(
                    name.as_str(),
                    ".git" | "_archive" | "node_modules" | "target" | ".obsidian"
                ) {
                    stack.push(p);
                }
            } else if name.ends_with(".md")
                && let (Ok(text), Ok(rel)) = (std::fs::read_to_string(&p), p.strip_prefix(root))
            {
                out.push((rel.to_string_lossy().replace('\\', "/"), text));
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_skip_related_and_code() {
        let body =
            "Intro line.\n\n## Spokes\n- a\n```\n## not a heading\n```\n## Related\n- hub → x\n";
        let s = sections(body);
        assert_eq!(
            s.iter().map(|(h, _)| h.as_str()).collect::<Vec<_>>(),
            ["(intro)", "Spokes"]
        );
        assert!(s[1].1.contains("## not a heading"));
    }

    #[test]
    fn context_is_judged() {
        let exact = judge(Kind::Duplicate, 60, 1.0, Some("spoke-a"), Vec::new());
        assert!(
            !exact.needed && exact.reason.starts_with("no context needed"),
            "{exact:?}"
        );
        assert!(judge(Kind::Duplicate, 400, 0.3, Some("spoke-a"), Vec::new()).needed);
        assert!(judge(Kind::Territory, 300, 0.0, Some("spoke-a"), Vec::new()).needed);
        assert!(judge(Kind::Homeless, 300, 0.0, None, Vec::new()).needed);
        assert_eq!(
            slug("Icon Positioning in Figma Components (Critical)"),
            "icon-positioning-in-figma-components-critical"
        );
        let target: HashSet<String> = shingles("one two three four five six seven");
        assert_eq!(
            shared_runs("zero one two three four five six seven eight", &target),
            ["\u{201c}one two three four five six seven\u{201d}"]
        );
    }

    #[test]
    fn the_kinds_follow_the_limits() {
        let l = Limits::default();
        let s = |words, names, name_lines, wording, best, second, area| Signals {
            words,
            names,
            name_lines,
            wording,
            best,
            second,
            area,
        };
        assert_eq!(
            classify("Spokes", s(80, 3, 0.6, 0.0, 0.1, 0.1, 0.1), &l),
            Kind::Routing
        );
        assert_eq!(
            classify("Setup", s(80, 0, 0.0, 0.4, 0.1, 0.1, 0.1), &l),
            Kind::Duplicate
        );
        assert_eq!(
            classify("References", s(80, 0, 0.0, 0.4, 0.1, 0.1, 0.1), &l),
            Kind::Contract
        );
        assert_eq!(
            classify("Core Principles", s(500, 0, 0.0, 0.0, 0.3, 0.25, 0.35), &l),
            Kind::Contract
        );
        // ds-advisor's visual principles (2026-10-22): long, and twice as like one foundation.
        assert_eq!(
            classify(
                "Foundational Design Principles",
                s(2689, 0, 0.0, 0.0, 0.25, 0.10, 0.12),
                &l
            ),
            Kind::Territory
        );
        // One spoke's subject, clearly: territory. Like every spoke a little: area-wide.
        assert_eq!(
            classify("Shading", s(300, 0, 0.0, 0.0, 0.5, 0.2, 0.4), &l),
            Kind::Territory
        );
        assert_eq!(
            classify("Shading", s(300, 0, 0.0, 0.0, 0.5, 0.45, 0.5), &l),
            Kind::Standard
        );
        assert_eq!(
            classify("Delta analysis", s(400, 0, 0.0, 0.0, 0.2, 0.1, 0.2), &l),
            Kind::Homeless
        );
        assert_eq!(
            classify("Delta analysis", s(400, 0, 0.0, 0.0, 0.2, 0.1, 0.35), &l),
            Kind::Standard
        );
        assert_eq!(
            classify("Notes", s(90, 0, 0.0, 0.0, 0.5, 0.1, 0.3), &l),
            Kind::Standard
        );
    }
}
