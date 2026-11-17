//! "Make this a skill" in the service (Stage L item L7.3; plan 18 §5.5; screen SY-52).
//!
//! - **The evidence** ([`steps`]): the hub's event stream, read here on this machine. A gate event
//!   gives one step (a tool and the file it was pointed at); a `begin` event gives the session's
//!   app. Nothing else in an event is kept, and no prompt or transcript is ever read (LS8).
//! - **Personal work only.** A step counts when its repository is the workspace's own, or the
//!   persona walls class it `personal` (D15, the same rule as the event stream's). Employer work
//!   never feeds a draft into the workspace.
//! - **The decision** is [`sy_check::make_skill::candidates`]: the same steps in three or more
//!   sessions this month, not led by one skill, not offered before.
//! - **Drafting** runs only when the person asks ("Draft the skill"): the gathering (L1.7) with the
//!   evidence as source [1], saved through `propose_change` with origin `grow` and a route test.
//! - **Not now** hides a candidate until it is seen in three more sessions. That is kept in the
//!   service's own data folder, never in the workspace.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde_json::{Value, json};
use sy_check::make_skill::{self, Candidate, CandidateState, Step};
use sy_session::stream::Walls;
use sy_write::store::Saved;

use crate::bridge::Bridge;
use crate::gather::{Gatherer, Grow, State as GatherState};

/// The service's file of candidates put off with "Not now": key → sessions seen then.
pub const LATER: &str = "make-skill-later.json";
/// The most events read from the hub for one look.
const MAX_EVENTS: usize = 200_000;

/// A drafted candidate's proposal, as SY-52 shows it beside the evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "MakeSkillDraft")]
pub struct Draft {
    /// The skill's file.
    pub path: String,
    pub text: String,
    /// The change record: its guess, its test in words, and its window in days.
    pub guess: String,
    pub test: String,
    pub window_days: u32,
}

/// One candidate as SY-52 shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "MakeSkillOffer")]
pub struct Offer {
    #[serde(flatten)]
    #[ts(flatten)]
    pub candidate: Candidate,
    /// "Same 5 steps in 4 sessions this month."
    pub summary: String,
    /// A gathering drafting it now.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gathering: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<Draft>,
}

/// SY-52's make-this-a-skill view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "MakeSkillView")]
pub struct View {
    pub offers: Vec<Offer>,
    /// Make-skill proposals that were applied and held their trial (X19).
    pub held: Vec<String>,
}

/// Every step in the hub's stream since `since`, from repositories `counts` lets in. The steps
/// keep a tool, a relative path, the session, its app and its repository: nothing more.
pub fn steps(
    hub: &sy_session::registry::Store,
    since: u64,
    counts: &dyn Fn(&str) -> bool,
) -> Vec<Step> {
    struct Ev {
        at: u64,
        repo: String,
        kind: String,
        session: Option<String>,
        what: String,
        data: Option<BTreeMap<String, String>>,
    }
    let mut events: Vec<Ev> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let device = hub.device().unwrap_or_default();
    let mut after = 0;
    if let Ok(entries) = sy_session::ledger::read(hub) {
        for e in entries {
            if e.device == device {
                after = after.max(e.seq);
            }
            if seen.insert((e.device.clone(), e.seq)) {
                events.push(Ev {
                    at: e.at,
                    repo: e.repo,
                    kind: e.kind,
                    session: e.session,
                    what: e.what,
                    data: e.data,
                });
            }
        }
    }
    // What the ledger doesn't have yet is still in the hub's SQLite.
    while events.len() < MAX_EVENTS {
        let Ok(b) = sy_session::stream::since(hub, after, sy_session::stream::PAGE) else {
            break;
        };
        if b.events.is_empty() || b.through <= after {
            break;
        }
        after = b.through;
        for e in b.events {
            if seen.insert((e.device.clone(), e.seq)) {
                events.push(Ev {
                    at: e.at,
                    repo: e.repo,
                    kind: e.kind,
                    session: e.session,
                    what: e.what,
                    data: e.data,
                });
            }
        }
    }
    let mut surface: BTreeMap<String, String> = BTreeMap::new();
    for e in events.iter().filter(|e| e.kind == "begin") {
        // "<id> (<surface>) began on <branch>": the surface is a token, never free text.
        if let (Some(s), Some(open)) = (&e.session, e.what.find('('))
            && let Some(close) = e.what[open..].find(')')
        {
            let word = &e.what[open + 1..open + close];
            if !word.is_empty()
                && word.len() <= 32
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                surface.insert(s.clone(), word.to_owned());
            }
        }
    }
    let mut allowed: BTreeMap<String, bool> = BTreeMap::new();
    events
        .into_iter()
        .filter(|e| e.kind == "gate" && e.at >= since)
        .filter_map(|e| {
            let data = e.data?;
            if data.get("outcome").map(String::as_str) == Some("block") {
                return None;
            }
            let ok = *allowed
                .entry(e.repo.clone())
                .or_insert_with(|| counts(&e.repo));
            if !ok {
                return None;
            }
            let session = e.session?;
            Some(Step {
                surface: surface.get(&session).cloned(),
                session,
                at: e.at,
                repo: e.repo,
                tool: data.get("tool")?.clone(),
                path: data.get("path")?.clone(),
            })
        })
        .collect()
}

/// Whether a repository's steps may feed a draft: the workspace's own, or a personal one.
pub fn counts_with<'a>(own: Option<String>, walls: &'a dyn Walls) -> impl Fn(&str) -> bool + 'a {
    move |repo: &str| {
        own.as_deref() == Some(repo)
            || walls.class_of(repo).as_deref() == Some(sy_session::stream::SENDABLE)
    }
}

fn read_later(data: &Path) -> BTreeMap<String, usize> {
    std::fs::read_to_string(data.join(LATER))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Puts a candidate off until it is seen in three more sessions.
pub fn later(data: &Path, key: &str, sessions: usize) -> Result<(), String> {
    let mut all = read_later(data);
    all.insert(key.to_owned(), sessions);
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let tmp = data.join(format!("{LATER}.tmp"));
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::rename(tmp, data.join(LATER)).map_err(|e| e.to_string())
}

/// The candidates still offered: those put off come back after three more sessions.
pub fn offered(cands: Vec<Candidate>, data: &Path) -> Vec<Candidate> {
    let later = read_later(data);
    cands
        .into_iter()
        .filter(|c| {
            c.state == CandidateState::Drafted
                || later
                    .get(&c.key)
                    .is_none_or(|&n| c.seen.len() >= n + make_skill::MIN_SESSIONS)
        })
        .collect()
}

/// The route test in words: `"release notes" loads release-notes`.
fn test_words(test: &Value) -> String {
    match test["type"].as_str() {
        Some("route") => {
            let expect: Vec<&str> = test["expect"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            format!(
                "\"{}\" loads {}",
                test["utterance"].as_str().unwrap_or_default(),
                expect.join(", ")
            )
        }
        Some(t) => t.to_owned(),
        None => "none".to_owned(),
    }
}

fn draft_of(s: &Saved) -> Option<Draft> {
    let c = s
        .changes
        .iter()
        .find(|c| c.path.ends_with("SKILL.md"))
        .or_else(|| s.changes.first())?;
    let r = s.record.as_ref()?;
    Some(Draft {
        path: c.path.clone(),
        text: c.after.clone(),
        guess: r.guess.clone(),
        test: test_words(&r.test),
        window_days: r.window_days,
    })
}

/// Gatherings drafting a candidate now: key → gathering id.
static DRAFTING: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn drafting(g: &Gatherer, bridge: Option<&Bridge>, root: &Path, key: &str) -> Option<String> {
    let id = DRAFTING.lock().ok()?.get(key).cloned()?;
    let state = bridge
        .and_then(|b| g.get(b, root, &id).ok())
        .map(|v| v.state);
    match state {
        Some(GatherState::Drafting) => Some(id),
        _ => None,
    }
}

/// Where the inputs live.
pub struct Inputs<'a> {
    pub root: &'a Path,
    /// The proposals, opened where they can be.
    pub saved: &'a [Saved],
    pub steps: &'a [Step],
    pub routes: &'a [Value],
    /// The service's data folder (for "Not now").
    pub data: &'a Path,
    pub now: u64,
}

/// The candidates as they stand now.
pub fn candidates(i: &Inputs) -> Vec<Candidate> {
    let ledger = std::fs::read_to_string(i.root.join(sy_write::ledger::LEDGER)).unwrap_or_default();
    let all = make_skill::candidates(i.steps, i.routes, &ledger, i.saved, i.now);
    offered(all, i.data)
}

/// SY-52's view: each candidate with its draft once drafted, and the ones that held.
pub fn view(i: &Inputs, g: &Gatherer, bridge: Option<&Bridge>) -> View {
    let ledger = std::fs::read_to_string(i.root.join(sy_write::ledger::LEDGER)).unwrap_or_default();
    let offers = candidates(i)
        .into_iter()
        .map(|c| {
            let draft = c
                .proposal
                .as_deref()
                .and_then(|id| i.saved.iter().find(|s| s.id == id))
                .and_then(draft_of);
            Offer {
                summary: c.summary(),
                gathering: drafting(g, bridge, i.root, &c.key),
                draft,
                candidate: c,
            }
        })
        .collect();
    View {
        offers,
        held: make_skill::held(i.saved, &ledger),
    }
}

/// Starts drafting a candidate with the agent account `account`; returns the gathering.
pub fn draft(
    i: &Inputs,
    g: &Gatherer,
    bridge: &Bridge,
    account: &str,
    key: &str,
) -> Result<crate::gather::Gathering, String> {
    let c = candidates(i)
        .into_iter()
        .find(|c| c.key == key)
        .ok_or_else(|| format!("{key} isn't offered now"))?;
    if c.state == CandidateState::Drafted {
        return Err("this skill is already drafted; review its proposal".to_owned());
    }
    if let Some(id) = drafting(g, Some(bridge), i.root, key) {
        return g.get(bridge, i.root, &id);
    }
    let grow = Grow {
        key: c.key.clone(),
        evidence: make_skill::evidence_text(&c),
        steps: c.steps.len(),
        sessions: c.seen.len(),
    };
    let started = g.start_grow(bridge, account, i.root, &c.topic, grow)?;
    if let Ok(mut d) = DRAFTING.lock() {
        d.insert(c.key, started.id.clone());
    }
    Ok(started)
}

/// The route log on this machine (`telemetry/routes/`), as the change evaluator reads it.
pub fn routes() -> Vec<Value> {
    std::env::var_os("HOME")
        .map(|h| {
            sy_harness::changes::read_routes(&sy_harness::changes::route_log_dir(Path::new(&h)))
        })
        .unwrap_or_default()
}

/// The service's data folder for "Not now".
pub fn data_dir() -> Option<PathBuf> {
    crate::settings::data_dir()
}

/// The steps from this machine's hub, the workspace's own repository and personal ones only.
pub fn hub_steps(root: &Path, access: Option<&Path>, now: u64) -> Vec<Step> {
    let Some(dir) = sy_session::registry::Store::default_dir() else {
        return Vec::new();
    };
    let hub = sy_session::registry::Store::at(dir);
    if !hub.db().exists() {
        return Vec::new();
    }
    let own = sy_session::registry::locate(root).ok().map(|(r, _, _)| r);
    let walls: Box<dyn Walls> = match access {
        Some(a) => Box::new(crate::transport::walls(a)),
        None => Box::new(sy_session::stream::Closed),
    };
    let counts = counts_with(own, walls.as_ref());
    steps(
        &hub,
        now.saturating_sub(make_skill::WINDOW_DAYS * 86_400),
        &counts,
    )
}

/// The local-API methods: `make_skill` (the view), `make_skill_draft` (`key`, `id`: the account),
/// `make_skill_later` (`key`).
pub fn api(
    method: &str,
    params: &Value,
    i: &Inputs,
    bridge: Option<&Bridge>,
) -> Result<Value, String> {
    let g = crate::gather::here();
    let key = || {
        params["key"]
            .as_str()
            .filter(|k| !k.is_empty())
            .ok_or("missing parameter key")
    };
    match method {
        "make_skill" => serde_json::to_value(view(i, g, bridge)).map_err(|e| e.to_string()),
        "make_skill_draft" => {
            let bridge = bridge.ok_or("no agent bridge in this service")?;
            let account = params["id"].as_str().ok_or("missing parameter id")?;
            serde_json::to_value(draft(i, g, bridge, account, key()?)?).map_err(|e| e.to_string())
        }
        "make_skill_later" => {
            let key = key()?;
            let c = candidates(i)
                .into_iter()
                .find(|c| c.key == key)
                .ok_or_else(|| format!("{key} isn't offered now"))?;
            later(i.data, key, c.seen.len())?;
            Ok(json!({"later": key}))
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
#[path = "make_skill_tests.rs"]
mod tests;
