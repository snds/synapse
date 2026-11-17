//! "Make this a skill" (Stage L item L7.3; plan 18 §5.5, D237; screen SY-52): notice the same
//! steps done by hand across sessions, three or more times, and offer to make them a skill.
//!
//! **What it reads.** Only local evidence, never a prompt or a transcript (LS8):
//!
//! - **Steps** from the hub's event stream: each gate event is one tool pointed at one file
//!   (`Edit CHANGELOG.md`), with the session, its app and its repository. That is all a gate
//!   event holds (`sy_hub::stream::Gate`).
//! - **The route log** (`telemetry/routes/`): which skills each session loaded. A set of steps
//!   that one skill already led in every session is not work done by hand.
//! - **The change ledger** and **the proposal store**: a set of steps already offered (waiting,
//!   applied or turned down here, or applied on any device) is never offered again.
//!
//! **How it decides (the rule of three).** Each session's steps become shapes: the tool and the
//! path, with every run of digits made `#`, so `notes/2026-11-03.md` and `notes/2026-11-07.md`
//! are the same step. Two sessions that share at least [`MIN_STEPS`] shapes give a candidate
//! core. A core done in at least [`MIN_SESSIONS`] sessions within [`WINDOW_DAYS`] is repeated
//! work. Overlapping cores keep only the strongest, and at most [`MAX_CANDIDATES`] show at once,
//! so the person is never flooded.
//!
//! Nothing here writes. The service drafts a candidate through the gather path (L1.7) when the
//! person asks, and the draft arrives as a proposal with origin `grow` and a route test.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;
use sy_write::store::{Saved, State};

use crate::changes::CLOSING;

/// The fewest shared steps that count as the same work.
pub const MIN_STEPS: usize = 3;
/// The rule of three: the fewest sessions that make it repeated work.
pub const MIN_SESSIONS: usize = 3;
/// How far back sessions count, in days ("this month").
pub const WINDOW_DAYS: u64 = 30;
/// The most candidates offered at once.
pub const MAX_CANDIDATES: usize = 3;
/// The most sessions compared (the newest), so a busy month stays quick.
pub const MAX_SESSIONS: usize = 300;
/// The most steps one session contributes.
const MAX_STEPS_PER_SESSION: usize = 200;
/// A make-skill proposal's record carries this note, then the candidate's key.
pub const NOTE: &str = "make-skill ";

/// One step a session took: a tool pointed at a file, from the hub's event stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The hub's session id.
    pub session: String,
    /// When, in seconds since 1970.
    pub at: u64,
    /// The app's surface id (`claude-code`, `codex`, `cursor`), when the session's begin said.
    pub surface: Option<String>,
    /// The repository's shared git folder.
    pub repo: String,
    /// The tool, such as `Edit`.
    pub tool: String,
    /// The file, relative to the session's worktree.
    pub path: String,
}

/// One session the steps were seen in, as SY-52's evidence table shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "MakeSkillSeen")]
pub struct Seen {
    pub session: String,
    /// The session's first matching step, `YYYY-MM-DD`.
    pub date: String,
    /// The app, in words ("Claude Code").
    pub app: String,
    /// The repository's folder name ("26-synapse").
    pub project: String,
}

/// Where a candidate stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "MakeSkillState")]
pub enum CandidateState {
    /// Seen, not drafted yet.
    New,
    /// Drafted: a proposal waits for review.
    Drafted,
}

/// Repeated work, offered as a skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "MakeSkillCandidate")]
pub struct Candidate {
    /// Stable for the same steps: `ms-` and a hash of them.
    pub key: String,
    /// The words the skill is about, from the files' names ("release notes changelog").
    pub topic: String,
    /// "Make release notes a skill".
    pub title: String,
    /// The shared steps, each `Tool path` with `#` for digits.
    pub steps: Vec<String>,
    /// Every session in the window that took them all, oldest first.
    pub seen: Vec<Seen>,
    pub state: CandidateState,
    /// The waiting proposal, once drafted.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal: Option<String>,
}

impl Candidate {
    /// "Same 5 steps in 4 sessions this month."
    pub fn summary(&self) -> String {
        format!(
            "Same {} steps in {} sessions this month.",
            self.steps.len(),
            self.seen.len()
        )
    }
}

/// The note a make-skill proposal's record carries.
pub fn note(key: &str) -> String {
    format!("{NOTE}{key}")
}

/// The key a note names, when it is a make-skill note.
pub fn key_of(note: &str) -> Option<&str> {
    note.strip_prefix(NOTE)
        .map(str::trim)
        .filter(|k| !k.is_empty())
}

/// A path as a step's shape: digits made `#`; `None` for a path that isn't plain and relative.
pub fn shape(path: &str) -> Option<String> {
    let p = path.trim().trim_start_matches("./");
    if p.is_empty()
        || p.starts_with('/')
        || p.starts_with('~')
        || p.contains('\\')
        || p.split('/').any(|s| s == ".." || s == ".git")
        || p.chars().any(char::is_control)
    {
        return None;
    }
    let mut out = String::with_capacity(p.len());
    let mut digit = false;
    for c in p.chars() {
        if c.is_ascii_digit() {
            if !digit {
                out.push('#');
            }
            digit = true;
        } else {
            out.push(c);
            digit = false;
        }
    }
    Some(out)
}

/// The app's name for a surface id.
pub fn app_name(surface: Option<&str>) -> String {
    match surface.unwrap_or_default() {
        "claude-code" | "claude" => "Claude Code".to_owned(),
        "codex" => "Codex".to_owned(),
        "cursor" => "Cursor".to_owned(),
        "" => "Unknown app".to_owned(),
        other => other.to_owned(),
    }
}

/// A repository's folder name from its shared git folder (`/p/26-synapse/.git` → `26-synapse`).
pub fn project_name(repo: &str) -> String {
    let r = repo.trim_end_matches('/');
    let r = r.strip_suffix("/.git").unwrap_or(r);
    let last = r.rsplit('/').next().unwrap_or(r);
    last.strip_suffix(".git").unwrap_or(last).to_owned()
}

/// FNV-1a over the steps: a short, stable key for the same set.
fn key_for(steps: &[String]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for s in steps {
        for b in s.bytes().chain(std::iter::once(0)) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("ms-{h:016x}")
}

const GENERIC: [&str; 22] = [
    "md", "json", "jsonl", "toml", "yaml", "yml", "txt", "rs", "ts", "tsx", "py", "js", "skill",
    "index", "readme", "mod", "lib", "src", "docs", "the", "and", "of",
];

/// The topic's words, from the steps' file and folder names, most used first (at most three).
pub fn topic_of(steps: &[String]) -> String {
    let mut count: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut order = 0;
    for s in steps {
        let path = s.split_once(' ').map_or(s.as_str(), |(_, p)| p);
        let mut parts: Vec<&str> = path.rsplit('/').take(2).collect();
        parts.reverse();
        for part in parts {
            for w in part
                .split(|c: char| !c.is_ascii_alphanumeric())
                .map(str::to_lowercase)
                .filter(|w| w.len() > 1 && !w.chars().all(|c| c.is_ascii_digit()))
                .filter(|w| !GENERIC.contains(&w.as_str()))
            {
                let e = count.entry(w).or_insert((0, order));
                e.0 += 1;
                order += 1;
            }
        }
    }
    let mut words: Vec<(String, (usize, usize))> = count.into_iter().collect();
    words.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.1.1.cmp(&b.1.1)));
    let topic: Vec<String> = words.into_iter().take(3).map(|(w, _)| w).collect();
    if topic.is_empty() {
        "repeated steps".to_owned()
    } else {
        topic.join(" ")
    }
}

/// What was already offered: the keys in the store (waiting, applied, turned down or undone) and
/// in the ledger (applied on any device), with the waiting proposal's id.
fn offered(saved: &[Saved], ledger: &str) -> (BTreeSet<String>, BTreeMap<String, String>) {
    let mut done = BTreeSet::new();
    let mut waiting = BTreeMap::new();
    for s in saved.iter().filter(|s| s.state != State::Superseded) {
        if let Some(k) = s
            .record
            .as_ref()
            .and_then(|r| r.note.as_deref())
            .and_then(key_of)
        {
            if s.state == State::Proposed {
                waiting.insert(k.to_owned(), s.id.clone());
            } else {
                done.insert(k.to_owned());
            }
        }
    }
    for r in crate::growth::rows(ledger) {
        if r["kind"] == "change"
            && let Some(k) = r["note"].as_str().and_then(key_of)
        {
            done.insert(k.to_owned());
        }
    }
    (done, waiting)
}

/// The skills each session loaded, from the route log (rows with `session` and `targets`). A hub
/// session `cc-<id>` matches a route-log session `<id>`.
fn skills_by_session(routes: &[Value]) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in routes {
        let Some(s) = r["session"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let skills = r["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|t| t.ends_with("SKILL.md"))
            .map(str::to_owned);
        out.entry(s.to_owned()).or_default().extend(skills);
    }
    out
}

fn loaded<'a>(
    skills: &'a BTreeMap<String, BTreeSet<String>>,
    session: &str,
) -> Option<&'a BTreeSet<String>> {
    skills
        .get(session)
        .or_else(|| session.strip_prefix("cc-").and_then(|s| skills.get(s)))
}

/// The repeated work in the evidence, strongest first. `now` is seconds since 1970. The caller
/// passes only steps from repositories that may feed a draft (the service keeps employer work out).
pub fn candidates(
    steps: &[Step],
    routes: &[Value],
    ledger: &str,
    saved: &[Saved],
    now: u64,
) -> Vec<Candidate> {
    let from = now.saturating_sub(WINDOW_DAYS * 86_400);
    // Each session's steps as shapes, and its first time, app and project.
    struct Session {
        shapes: BTreeSet<String>,
        first: BTreeMap<String, u64>,
        start: u64,
        surface: Option<String>,
        repo: String,
    }
    let mut sessions: BTreeMap<String, Session> = BTreeMap::new();
    for s in steps.iter().filter(|s| s.at >= from && s.at <= now) {
        let Some(path) = shape(&s.path) else { continue };
        let tool: String = s
            .tool
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if tool.is_empty() {
            continue;
        }
        let e = sessions
            .entry(s.session.clone())
            .or_insert_with(|| Session {
                shapes: BTreeSet::new(),
                first: BTreeMap::new(),
                start: s.at,
                surface: None,
                repo: s.repo.clone(),
            });
        if e.surface.is_none() {
            e.surface.clone_from(&s.surface);
        }
        e.start = e.start.min(s.at);
        if e.shapes.len() < MAX_STEPS_PER_SESSION {
            let step = format!("{tool} {path}");
            e.first
                .entry(step.clone())
                .and_modify(|t| *t = (*t).min(s.at))
                .or_insert(s.at);
            e.shapes.insert(step);
        }
    }
    let mut list: Vec<(String, Session)> = sessions
        .into_iter()
        .filter(|(_, s)| s.shapes.len() >= MIN_STEPS)
        .collect();
    list.sort_by(|a, b| b.1.start.cmp(&a.1.start).then(a.0.cmp(&b.0)));
    list.truncate(MAX_SESSIONS);

    // Cores: what each pair of sessions shares.
    let mut cores: BTreeSet<Vec<String>> = BTreeSet::new();
    for i in 0..list.len() {
        for j in i + 1..list.len() {
            let shared: Vec<String> = list[i]
                .1
                .shapes
                .intersection(&list[j].1.shapes)
                .cloned()
                .collect();
            if shared.len() >= MIN_STEPS {
                cores.insert(shared);
            }
        }
    }
    // Each core with the sessions that took it all.
    let skills = skills_by_session(routes);
    let mut found: Vec<(Vec<String>, Vec<usize>)> = cores
        .into_iter()
        .filter_map(|core| {
            let who: Vec<usize> = (0..list.len())
                .filter(|&i| core.iter().all(|c| list[i].1.shapes.contains(c)))
                .collect();
            (who.len() >= MIN_SESSIONS).then_some((core, who))
        })
        // Work one skill led in every session isn't done by hand.
        .filter(|(_, who)| {
            let mut common: Option<BTreeSet<String>> = None;
            for &i in who {
                let s = loaded(&skills, &list[i].0).cloned().unwrap_or_default();
                common = Some(match common {
                    None => s,
                    Some(c) => c.intersection(&s).cloned().collect(),
                });
            }
            common.is_none_or(|c| c.is_empty())
        })
        .collect();
    // Strongest first: more sessions, then more steps.
    found.sort_by(|a, b| {
        (b.1.len() * b.0.len())
            .cmp(&(a.1.len() * a.0.len()))
            .then(b.1.len().cmp(&a.1.len()))
            .then(a.0.cmp(&b.0))
    });
    let (done, waiting) = offered(saved, ledger);
    let mut taken: Vec<Vec<String>> = Vec::new();
    let mut out = Vec::new();
    for (core, who) in found {
        // A core that mostly overlaps a stronger one is the same work.
        if taken.iter().any(|t| {
            let shared = t.iter().filter(|s| core.contains(s)).count();
            shared * 2 >= core.len().min(t.len())
        }) {
            continue;
        }
        taken.push(core.clone());
        let key = key_for(&core);
        if done.contains(&key) {
            continue;
        }
        let mut seen: Vec<Seen> = who
            .iter()
            .map(|&i| {
                let (id, s) = &list[i];
                let at = core
                    .iter()
                    .filter_map(|c| s.first.get(c))
                    .min()
                    .copied()
                    .unwrap_or(s.start);
                Seen {
                    session: id.clone(),
                    date: date(at),
                    app: app_name(s.surface.as_deref()),
                    project: project_name(&s.repo),
                }
            })
            .collect();
        seen.sort_by(|a, b| a.date.cmp(&b.date).then(a.session.cmp(&b.session)));
        let topic = topic_of(&core);
        let proposal = waiting.get(&key).cloned();
        out.push(Candidate {
            title: format!("Make {topic} a skill"),
            topic,
            steps: core,
            seen,
            state: if proposal.is_some() {
                CandidateState::Drafted
            } else {
                CandidateState::New
            },
            proposal,
            key,
        });
        if out.len() >= MAX_CANDIDATES {
            break;
        }
    }
    out
}

fn date(at: u64) -> String {
    chrono::DateTime::from_timestamp(i64::try_from(at).unwrap_or(0), 0)
        .map(|d| d.date_naive().to_string())
        .unwrap_or_default()
}

/// The evidence as text the drafting agent reads (fenced as data by the gather prompt): the
/// steps, then where each session ran. No prompt and no file's content is in it.
pub fn evidence_text(c: &Candidate) -> String {
    let mut t = format!(
        "Repeated work Synapse noticed: the same {} steps, done by hand in {} sessions in the last {WINDOW_DAYS} days. Each step is a tool and the file it was pointed at; # stands for any number.\n\nThe steps:\n",
        c.steps.len(),
        c.seen.len()
    );
    for s in &c.steps {
        t.push_str(&format!("- {s}\n"));
    }
    t.push_str("\nThe sessions:\n");
    for s in &c.seen {
        t.push_str(&format!("- {} · {} · {}\n", s.date, s.app, s.project));
    }
    t
}

/// The make-skill proposals whose trial closed with `holds`: X19 is met by one of these.
pub fn held(saved: &[Saved], ledger: &str) -> Vec<String> {
    let rows = crate::growth::rows(ledger);
    let verdict = |id: &str| {
        rows.iter()
            .filter(|r| r["kind"] == "verdict" && r["id"] == id)
            .filter_map(|r| r["verdict"].as_str())
            .rfind(|v| CLOSING.contains(v))
            .map(str::to_owned)
    };
    saved
        .iter()
        .filter(|s| s.state == State::Applied)
        .filter_map(|s| {
            let r = s.record.as_ref()?;
            key_of(r.note.as_deref()?)?;
            (verdict(r.ledger_id.as_deref()?)? == "holds").then(|| s.id.clone())
        })
        .collect()
}

#[cfg(test)]
#[path = "make_skill_tests.rs"]
mod tests;
