//! Research my public work, the service's half (Stage L item L6.3; plan 18 §7.2, D265; SY-83).
//!
//! The engine is `sy_plan::research`: the links, the fetch budget, robots.txt, the findings and
//! the agent's check. This module gives the app four methods:
//!
//! - `research_links {links}`: the links the person gave, each with what will be read from it or
//!   why it won't be, and the budget. Nothing is fetched.
//! - `research_run {links}`: reads them, read-only and within the budget, and gives each link's
//!   outcome and the findings in Synapse's words, each with its page and place. The pages stay in
//!   this process's memory for the agent's pass; they are never written or sent anywhere.
//! - `research_ask {id, research, consent}`: a run on agent account `id` that looks for more
//!   findings in those pages. Off unless the person ticked "Let my agent read these pages":
//!   without `consent: true` it is refused and nothing is sent. The pages reach the agent only as
//!   fenced data (LS1), with contact details taken out. The app follows the run with `bridge_run`.
//! - `research_said {run}`: the agent's findings, each checked against the pages: a guess with no
//!   quote on the page it cites, a copied one or a private one is dropped and counted.
//!
//! What the person keeps goes to `interview_plan` as `found` (and a pasted bio as `bio`); nothing
//! shapes the setup before that.
//!
//! Reference: `docs/model/research.md`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};
use sy_plan::research::{self, Findings, Policy, Research, System, Web};

use crate::bridge::{Bridge, RunState, Scope};

/// The research runs this process holds, newest last, at most [`KEEP`].
fn runs() -> &'static Mutex<Vec<(String, Research)>> {
    static R: OnceLock<Mutex<Vec<(String, Research)>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// The agent runs started by `research_ask`, to the research they read.
fn pending() -> &'static Mutex<BTreeMap<String, String>> {
    static P: OnceLock<Mutex<BTreeMap<String, String>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

const KEEP: usize = 4;

fn key(b: &Bridge, run: &str) -> String {
    format!("{}#{run}", b.dir.display())
}

/// The `links` parameter: a list of strings, at most a few more than the engine reads.
fn given(params: &Value) -> Result<Vec<String>, String> {
    let v: Vec<String> = match params.get("links") {
        None | Some(Value::Null) => vec![],
        Some(v) => {
            serde_json::from_value(v.clone()).map_err(|e| format!("the links don't read: {e}"))?
        }
    };
    if v.len() > research::MAX_LINKS * 4 {
        return Err("too many links".to_owned());
    }
    Ok(v.into_iter()
        .map(|s| s.chars().take(2_000).collect())
        .collect())
}

/// `research_links`.
pub fn links(params: &Value) -> Result<Value, String> {
    let policy = Policy::public();
    Ok(json!({
        "links": research::links(&given(params)?, &policy),
        "budget": policy.budget,
    }))
}

/// Keep a run, and give its id.
fn keep(r: Research) -> Result<(String, Research), String> {
    let id = format!(
        "r{}",
        &blake3::hash(format!("{:?}{:?}", std::time::SystemTime::now(), r.links).as_bytes())
            .to_hex()[..12]
    );
    let mut all = runs().lock().map_err(|e| e.to_string())?;
    all.push((id.clone(), r.clone()));
    let over = all.len().saturating_sub(KEEP);
    all.drain(..over);
    Ok((id, r))
}

fn shown(id: &str, r: &Research) -> Result<Value, String> {
    let mut v = serde_json::to_value(r).map_err(|e| e.to_string())?;
    v["id"] = json!(id);
    Ok(v)
}

/// `research_run`, with the policy, fetcher and resolver given: the app's are
/// [`Policy::public`], [`Web`] and [`System`]; tests pass their own.
pub fn run_with(
    params: &Value,
    policy: &Policy,
    fetch: &dyn research::Fetch,
    resolve: &dyn research::Resolve,
) -> Result<Value, String> {
    let findings = Findings::builtin()?;
    let r = research::run(&given(params)?, policy, fetch, resolve, &findings);
    let (id, r) = keep(r)?;
    shown(&id, &r)
}

/// `research_run`.
pub fn run(params: &Value) -> Result<Value, String> {
    run_with(params, &Policy::public(), &Web, &System)
}

fn held(id: &str) -> Result<Research, String> {
    runs()
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .find(|(i, _)| i == id)
        .map(|(_, r)| r.clone())
        .ok_or_else(|| format!("research {id} isn't held any more; search the links again"))
}

/// `research_ask`: a run that looks for more findings in a research run's pages.
pub fn ask(b: &Bridge, root: &Path, params: &Value) -> Result<Value, String> {
    let account = params
        .get("id")
        .and_then(Value::as_str)
        .ok_or("missing parameter id")?;
    let rid = params
        .get("research")
        .and_then(Value::as_str)
        .ok_or("missing parameter research")?;
    // The pages' text goes to the agent app only with the person's OK, given on SY-83 each time.
    if params.get("consent").and_then(Value::as_bool) != Some(true) {
        return Err(
            "The agent reads these pages only with your OK: tick \"Let my agent read these pages\"."
                .to_owned(),
        );
    }
    let r = held(rid)?;
    if r.pages.is_empty() {
        return Err("No pages were read, so there is nothing for the agent to look at.".to_owned());
    }
    let context = research::context(&r, &|label, text| crate::mcp::bounded(label, text));
    let scope = Scope {
        item: None,
        label: Some("research my public work".to_owned()),
    };
    let run = b.start_packed(account, root, &research::request(), scope, Some(context))?;
    pending()
        .lock()
        .map_err(|e| e.to_string())?
        .insert(key(b, &run.id), rid.to_owned());
    Ok(json!({"run": run}))
}

/// `research_said`: the agent's findings, checked against the pages.
pub fn said(b: &Bridge, params: &Value) -> Result<Value, String> {
    let id = params
        .get("run")
        .and_then(Value::as_str)
        .ok_or("missing parameter run")?;
    let rid = pending()
        .lock()
        .map_err(|e| e.to_string())?
        .get(&key(b, id))
        .cloned()
        .ok_or_else(|| format!("run {id} isn't a research run this service started"))?;
    let view = b.run(id).ok_or_else(|| format!("no run {id}"))?;
    let answer = match (view.state, &view.answer) {
        (RunState::Running, _) => return Err("The agent is still reading.".to_owned()),
        (RunState::Done, Some(a)) => a.clone(),
        _ => String::new(),
    };
    let r = held(&rid)?;
    let (findings, dropped) = research::verify(&answer, &r);
    if let Ok(mut all) = pending().lock() {
        all.remove(&key(b, id));
    }
    Ok(json!({"findings": findings, "dropped": dropped}))
}

/// The `found` and `bio` parameters of `interview_plan`: what the person kept, as the setup's
/// extra. Empty when neither is given.
pub fn extra(params: &Value) -> Result<sy_plan::interview::Extra, String> {
    let kept: Vec<research::Kept> = match params.get("found") {
        None | Some(Value::Null) => vec![],
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|e| format!("the kept findings don't read: {e}"))?,
    };
    let bio = params.get("bio").and_then(Value::as_str);
    research::shaped(&kept, bio, &Findings::builtin()?)
}

/// The `research_*` methods.
pub fn api(
    bridge: impl FnOnce() -> Result<&'static Bridge, String>,
    root: &Path,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    match method {
        "research_links" => links(params),
        "research_run" => run(params),
        "research_ask" => ask(bridge()?, root, params),
        "research_said" => said(bridge()?, params),
        other => Err(format!("no method {other}")),
    }
}

#[cfg(all(test, unix))]
mod tests;
