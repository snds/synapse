//! Import C (Stage 3 item 4): the baseline, today's routing answers for a fixed request set, so
//! an import can later prove it routes the same (metrics 4 and 5).
//!
//! The request set is `build-routing-oracle.py`'s: every skill trigger, curated route, knowledge
//! hint and knowledge-index trigger, each bare and inside a fixed carrier sentence, then the
//! workspace's own routing cases and the edge cases the caller passes. The answers are this
//! router's, which match `skill-loadset.py` and `prompt_route.py` exactly (E2). The baseline runs
//! twice and says whether the two runs agree.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{REGISTRY, ROUTES, Router};

/// The carrier sentence a trigger is asked inside, as the Python oracle asks it.
pub const CARRIER: &str = "Request for help with: {t}.";

const CASES: &str = "02-shared-references/skill-routing-cases.jsonl";
const KNOWLEDGE_HINTS: &str = "02-shared-references/knowledge-hints.json";
const KNOWLEDGE_INDEX: &str = "08-knowledge/_INDEX.md";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: String,
    /// `skill-trigger`, `curated-route`, `knowledge-hint`, `index-trigger`, `workspace-case` or `edge-case`.
    pub source: String,
    pub utterance: String,
    /// `bare` or `carrier`, for a trigger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// The skill (or index entry) the trigger belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

/// What the router answers for one request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub matched: Vec<String>,
    pub load: Vec<String>,
    pub suggest: Vec<String>,
    pub lenses: Vec<String>,
    pub route_lines: Vec<String>,
    pub unique: usize,
    pub any_layer0: bool,
    pub followthrough: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Row {
    #[serde(flatten)]
    pub request: Request,
    pub expect: Answer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Baseline {
    /// The BLAKE3 hash of each routing input, so a later run knows whether they changed.
    pub inputs: BTreeMap<String, Option<String>>,
    pub rows: Vec<Row>,
    /// The two runs gave the same answers.
    pub stable: bool,
}

/// An edge case: an utterance with its ID.
#[derive(Debug, Clone, Deserialize)]
pub struct EdgeCase {
    pub id: String,
    pub utterance: String,
}

fn carrier(term: &str) -> String {
    CARRIER.replace("{t}", term)
}

impl Router {
    /// The request set for a workspace, in the oracle's order.
    pub fn requests(&self, root: &Path, edge_cases: &[EdgeCase]) -> Vec<Request> {
        let mut out: Vec<Request> = Vec::new();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut add = |source: &str, text: &str, form: Option<&str>, owner: Option<&str>| {
            if text.trim().is_empty() || !seen.insert((source.to_owned(), text.to_owned())) {
                return;
            }
            out.push(Request {
                id: String::new(),
                source: source.to_owned(),
                utterance: text.to_owned(),
                form: form.map(str::to_owned),
                owner: owner.map(str::to_owned),
            });
        };
        let mut trigger = |source: &str, term: &str, owner: Option<&str>| {
            add(source, term, Some("bare"), owner);
            add(source, &carrier(term), Some("carrier"), owner);
        };
        // The oracle walks the registry's skills sorted by name.
        let mut skills: Vec<&crate::Skill> = self.skills.iter().collect();
        skills.sort_by(|a, b| a.name.cmp(&b.name));
        for s in skills {
            for t in &s.triggers {
                trigger("skill-trigger", &t.text, Some(&s.name));
            }
        }
        for (t, _) in &self.curated {
            trigger("curated-route", &t.text, None);
        }
        for (t, _) in &self.knowledge_hints {
            trigger("knowledge-hint", &t.text, None);
        }
        for e in &self.index {
            for t in &e.triggers {
                trigger("index-trigger", &t.text, None);
            }
        }
        if let Ok(text) = std::fs::read_to_string(root.join(CASES)) {
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line)
                    && let Some(u) = v.get("utterance").and_then(|u| u.as_str())
                {
                    add("workspace-case", u, None, None);
                }
            }
        }
        for c in edge_cases {
            add("edge-case", &c.utterance, None, None);
        }
        for (i, r) in out.iter_mut().enumerate() {
            r.id = format!("r{:05}", i + 1);
        }
        out
    }

    /// The answer for one request.
    pub fn answer(&self, utterance: &str) -> Answer {
        let r = self.route(utterance);
        Answer {
            matched: r.load_set.matched,
            load: r.load_set.load,
            suggest: r.load_set.suggest,
            lenses: r.load_set.lenses,
            route_lines: r.hints.lines,
            unique: r.hints.unique,
            any_layer0: r.hints.any_layer0,
            followthrough: r.hints.followthrough,
        }
    }
}

fn input_hash(root: &Path, rel: &str) -> Option<String> {
    std::fs::read(root.join(rel))
        .ok()
        .map(|b| blake3::hash(&b).to_hex().to_string())
}

/// The baseline of a workspace: every request answered, twice.
pub fn baseline(root: &Path, edge_cases: &[EdgeCase]) -> Baseline {
    let router = Router::load(root);
    let requests = router.requests(root, edge_cases);
    let run = |router: &Router| -> Vec<Answer> {
        requests
            .iter()
            .map(|r| router.answer(&r.utterance))
            .collect()
    };
    let first = run(&router);
    // The second run reads the inputs again, as a fresh process would.
    let second = run(&Router::load(root));
    let stable = first == second;
    let inputs = [REGISTRY, ROUTES, KNOWLEDGE_HINTS, KNOWLEDGE_INDEX, CASES]
        .into_iter()
        .map(|rel| (rel.to_owned(), input_hash(root, rel)))
        .collect();
    Baseline {
        inputs,
        rows: requests
            .into_iter()
            .zip(first)
            .map(|(request, expect)| Row { request, expect })
            .collect(),
        stable,
    }
}

/// How an output routes against a baseline (metrics 4 and 5): exact load sets, exact lens sets,
/// and foundations no later than the source put them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Equivalence {
    pub requests: usize,
    pub load_exact: usize,
    pub lenses_exact: usize,
    /// Requests whose output loads a foundation after a non-foundation where the baseline didn't.
    pub foundations_out_of_order: usize,
    /// Requests whose baseline answer already did (the source's own finding, not the import's).
    pub baseline_foundations_late: usize,
    /// The first few requests that differ, by ID.
    pub differing: Vec<String>,
}

impl Equivalence {
    pub fn load_share(&self) -> f64 {
        if self.requests == 0 {
            1.0
        } else {
            self.load_exact as f64 / self.requests as f64
        }
    }
    pub fn lens_share(&self) -> f64 {
        if self.requests == 0 {
            1.0
        } else {
            self.lenses_exact as f64 / self.requests as f64
        }
    }
}

/// Whether a load set has a foundation after a skill that isn't one.
pub fn foundation_late(load: &[String], is_foundation: &dyn Fn(&str) -> bool) -> bool {
    let mut seen_other = false;
    for s in load {
        if is_foundation(s) {
            if seen_other {
                return true;
            }
        } else {
            seen_other = true;
        }
    }
    false
}

/// Every baseline request asked again of `root`'s router, compared with the baseline's answer.
/// `is_foundation` names the foundation skills, for the foundations-first rule.
pub fn compare(baseline: &[Row], root: &Path, is_foundation: &dyn Fn(&str) -> bool) -> Equivalence {
    let router = Router::load(root);
    let mut e = Equivalence {
        requests: baseline.len(),
        ..Equivalence::default()
    };
    for row in baseline {
        let now = router.answer(&row.request.utterance);
        // A baseline taken before D133 may load a foundation late across chains; the same skills
        // with foundations moved first are the same answer.
        let load_same = now.load == crate::foundations_first(&row.expect.load, is_foundation);
        if load_same {
            e.load_exact += 1;
        }
        if now.lenses == row.expect.lenses {
            e.lenses_exact += 1;
        }
        let was_late = foundation_late(&row.expect.load, is_foundation);
        if was_late {
            e.baseline_foundations_late += 1;
        } else if foundation_late(&now.load, is_foundation) {
            e.foundations_out_of_order += 1;
        }
        if (!load_same || now.lenses != row.expect.lenses) && e.differing.len() < 20 {
            e.differing.push(row.request.id.clone());
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn workspace() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        write(
            r,
            REGISTRY,
            r#"{"skills": {
                 "zeta": {"triggers": ["zeta work"], "tier": "spoke"},
                 "alpha": {"triggers": ["alpha work", "zeta work"], "tier": "spoke"},
                 "found": {"triggers": [], "tier": "foundation"}
               },
               "load_chains": {"alpha": ["found", "alpha"], "zeta": ["zeta"]}}"#,
        );
        write(
            r,
            ROUTES,
            r#"{"routes": {"release notes": "load `03-skills/zeta/SKILL.md`"}}"#,
        );
        write(
            r,
            KNOWLEDGE_HINTS,
            r#"{"hints": {"color math": "08-knowledge/color.md"}}"#,
        );
        write(
            r,
            KNOWLEDGE_INDEX,
            "- [[color]] — color. Triggers: `oklch`\n",
        );
        write(
            r,
            CASES,
            "{\"utterance\": \"alpha work and zeta work\"}\n\n{\"other\": 1}\n",
        );
        d
    }

    #[test]
    fn the_request_set_follows_the_oracle_order() {
        let ws = workspace();
        let router = Router::load(ws.path());
        let edge = [EdgeCase {
            id: "e1".into(),
            utterance: "hi".into(),
        }];
        let reqs = router.requests(ws.path(), &edge);
        let got: Vec<(&str, &str, Option<&str>)> = reqs
            .iter()
            .map(|r| (r.source.as_str(), r.utterance.as_str(), r.owner.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                // Skills by name; a trigger two skills share is asked once.
                ("skill-trigger", "alpha work", Some("alpha")),
                (
                    "skill-trigger",
                    "Request for help with: alpha work.",
                    Some("alpha")
                ),
                ("skill-trigger", "zeta work", Some("alpha")),
                (
                    "skill-trigger",
                    "Request for help with: zeta work.",
                    Some("alpha")
                ),
                ("curated-route", "release notes", None),
                (
                    "curated-route",
                    "Request for help with: release notes.",
                    None
                ),
                ("knowledge-hint", "color math", None),
                ("knowledge-hint", "Request for help with: color math.", None),
                ("index-trigger", "oklch", None),
                ("index-trigger", "Request for help with: oklch.", None),
                ("workspace-case", "alpha work and zeta work", None),
                ("edge-case", "hi", None),
            ]
        );
        assert_eq!(reqs[0].id, "r00001");
        assert_eq!(reqs[11].id, "r00012");
        assert_eq!(reqs[1].form.as_deref(), Some("carrier"));
    }

    #[test]
    fn a_baseline_is_stable_and_compares_equal_to_itself() {
        let ws = workspace();
        let b = baseline(ws.path(), &[]);
        assert!(b.stable);
        assert_eq!(b.rows.len(), 11);
        assert!(b.inputs.values().all(Option::is_some), "{:?}", b.inputs);
        // Chains merge in registry order (zeta, then alpha's chain); D133 moves alpha's
        // foundation ahead of zeta.
        let both = b
            .rows
            .iter()
            .find(|r| r.request.source == "workspace-case")
            .unwrap();
        assert_eq!(both.expect.load, ["found", "zeta", "alpha"]);

        let router = Router::load(ws.path());
        let found = |s: &str| router.tier(s) == Some("foundation");
        let same = compare(&b.rows, ws.path(), &found);
        assert_eq!(
            (
                same.load_exact,
                same.lenses_exact,
                same.foundations_out_of_order
            ),
            (11, 11, 0)
        );
        assert_eq!(same.baseline_foundations_late, 0);
        assert!(same.differing.is_empty());

        // A baseline taken before D133 loaded the foundation late; it is the source's own
        // finding, and the same skills with foundations first still count as the same answer.
        let mut old = b.rows.clone();
        for r in &mut old {
            if r.expect.load == ["found", "zeta", "alpha"] {
                r.expect.load = vec!["zeta".into(), "found".into(), "alpha".into()];
            }
        }
        let pre = compare(&old, ws.path(), &found);
        assert_eq!((pre.load_exact, pre.foundations_out_of_order), (11, 0));
        assert!(pre.baseline_foundations_late > 0);

        // An output that drops alpha's own trigger routes differently.
        let out = workspace();
        write(
            out.path(),
            REGISTRY,
            r#"{"skills": {
                 "zeta": {"triggers": ["zeta work"], "tier": "spoke"},
                 "alpha": {"triggers": ["zeta work"], "tier": "spoke"},
                 "found": {"triggers": [], "tier": "foundation"}
               },
               "load_chains": {"alpha": ["found", "alpha"], "zeta": ["zeta"]}}"#,
        );
        let e = compare(&b.rows, out.path(), &found);
        assert!(e.load_exact < 11 && !e.differing.is_empty(), "{e:?}");
        assert!(e.load_share() < 1.0);
    }

    #[test]
    fn a_late_foundation_is_one_after_another_skill() {
        let f = |s: &str| s.starts_with("found");
        let v = |xs: &[&str]| xs.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(!foundation_late(&v(&["found-a", "found-b", "x"]), &f));
        assert!(foundation_late(&v(&["x", "found-a"]), &f));
        assert!(!foundation_late(&[], &f));
    }
}
