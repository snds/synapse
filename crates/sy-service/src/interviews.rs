//! The interview, the service's half (Stage L item L6.2; plan 18 §7.2, D243, D263; SY-82, SY-84).
//!
//! The engine is `sy_plan::interview`: the script, the next step, the tailored setup. This module
//! runs the agent's part through the bridge and gives the app four methods:
//!
//! - `interview_next {replies, draft?}`: the next step (a question, its follow-up, or done), the
//!   progress and the minutes left, the script's suggestion to skip to a persona when it makes
//!   one, and `suggested`: Synapse's own defaults that fit the answers so far (SY-92). They are
//!   ranked by the bundled matching model when its files are present, else by the script's
//!   keywords (`by` says which; D273). `draft` is the answer being typed: it counts toward
//!   `suggested` only, so the list follows the person as they type.
//! - `interview_ask {id, replies}`: the next step, and a run on account `id` that says it in the
//!   agent's own words. The script and the replies go to the agent as fenced data (LS1), never as
//!   instructions. The app follows the run with `bridge_run`.
//! - `interview_said {run}`: what the person sees from that run: the agent's question, or the
//!   script's own words when the run gave nothing usable.
//! - `interview_plan {replies, name?, found?, bio?}`: the setup the answers make, with no model,
//!   plus the public-work findings the person kept (`found`) or their pasted bio (L6.3): Create's spec,
//!   the table of parts and the answers they came from, the size, the files and the Create gate.
//!   Writing is `create_write` with that spec, as for a persona.
//!
//! Reference: `docs/model/interview.md`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};
use sy_plan::interview::{self, Reply, Script, Step};

use crate::bridge::{Bridge, RunState, Scope};

/// The step each interview run was asked to say, until its words are read. Keyed by the bridge's
/// folder and the run, since a run's id is only unique within its bridge.
fn key(b: &Bridge, run: &str) -> String {
    format!("{}#{run}", b.dir.display())
}

fn pending() -> &'static Mutex<BTreeMap<String, Step>> {
    static P: OnceLock<Mutex<BTreeMap<String, Step>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// The most replies one interview holds: every question and its follow-up, twice over.
const MAX_REPLIES: usize = 64;
/// The longest one reply is kept, in characters.
const MAX_REPLY: usize = 4_000;

fn replies(params: &Value) -> Result<Vec<Reply>, String> {
    let r: Vec<Reply> = match params.get("replies") {
        None | Some(Value::Null) => vec![],
        Some(v) => {
            serde_json::from_value(v.clone()).map_err(|e| format!("the replies don't read: {e}"))?
        }
    };
    if r.len() > MAX_REPLIES {
        return Err("too many replies for one interview".to_owned());
    }
    Ok(r.into_iter()
        .map(|mut r| {
            if r.text.chars().count() > MAX_REPLY {
                r.text = r.text.chars().take(MAX_REPLY).collect();
            }
            r
        })
        .collect())
}

fn loaded() -> Result<(Script, sy_source::catalog::Catalog), String> {
    let script = Script::builtin()?;
    let catalog = sy_source::catalog::Catalog::builtin().map_err(|e| e.join("; "))?;
    Ok((script, catalog))
}

/// `interview_next`.
pub fn next(params: &Value) -> Result<Value, String> {
    let (script, catalog) = loaded()?;
    let draft: Option<String> = params
        .get("draft")
        .and_then(Value::as_str)
        .map(|d| d.chars().take(MAX_REPLY).collect());
    let step = interview::next_with(
        &script,
        &catalog,
        &replies(params)?,
        sy_embed::shared(),
        draft.as_deref(),
    );
    serde_json::to_value(step).map_err(|e| e.to_string())
}

/// `interview_ask`: the next step, and the run that says it.
pub fn ask(b: &Bridge, root: &Path, params: &Value) -> Result<Value, String> {
    let account = params
        .get("id")
        .and_then(Value::as_str)
        .ok_or("missing parameter id")?;
    let (script, catalog) = loaded()?;
    let replies = replies(params)?;
    let step = interview::next(&script, &catalog, &replies);
    let context = interview::context(&script, &replies, &|label, text| {
        crate::mcp::bounded(label, text)
    });
    let scope = Scope {
        item: None,
        label: Some("the interview".to_owned()),
    };
    let run = b.start_packed(
        account,
        root,
        &interview::request(&step),
        scope,
        Some(context),
    )?;
    pending()
        .lock()
        .map_err(|e| e.to_string())?
        .insert(key(b, &run.id), step.clone());
    Ok(json!({"step": step, "run": run}))
}

/// `interview_said`: the words to show for a finished run.
pub fn said(b: &Bridge, params: &Value) -> Result<Value, String> {
    let id = params
        .get("run")
        .and_then(Value::as_str)
        .ok_or("missing parameter run")?;
    let step = pending()
        .lock()
        .map_err(|e| e.to_string())?
        .get(&key(b, id))
        .cloned()
        .ok_or_else(|| format!("run {id} isn't an interview this service started"))?;
    let view = b.run(id).ok_or_else(|| format!("no run {id}"))?;
    let (text, agent) = match (view.state, &view.answer) {
        (RunState::Running, _) => return Err("The agent is still writing.".to_owned()),
        (RunState::Done, Some(a)) => {
            let t = interview::phrasing(a, &step);
            let agent = t != step.text;
            (t, agent)
        }
        _ => (step.text.clone(), false),
    };
    if let Ok(mut all) = pending().lock() {
        all.remove(&key(b, id));
    }
    Ok(json!({"text": text, "agent": agent, "step": step}))
}

/// `interview_plan`: the tailored setup, its files and the gate.
pub fn plan(params: &Value) -> Result<Value, String> {
    let (script, catalog) = loaded()?;
    let replies = replies(params)?;
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty());
    let person = sy_plan::start::Person {
        name: name.unwrap_or("You").to_owned(),
        handle: params
            .get("handle")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    };
    // What the person kept from their public work, or the bio they pasted (L6.3).
    let extra = crate::research::extra(params)?;
    let mut t = interview::tailor_with(&script, &catalog, &replies, &person, &extra)?;
    // The skills drafted from their answers that the person kept (X16 fixes), made safe again
    // here: the app sends them back, so they are read as any agent's answer is.
    if let Some(v) = params.get("skills").filter(|v| !v.is_null()) {
        let drafted = sy_plan::draft::parse(&v.to_string());
        sy_plan::draft::add(&mut t, drafted);
    }
    let mut planned = crate::creates::call("create_plan", &json!({"spec": t.started.spec}))?;
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let built = sy_plan::create::build(&t.started.spec, &date)?;
    planned["spec"] = serde_json::to_value(&t.started.spec).map_err(|e| e.to_string())?;
    planned["placements"] =
        serde_json::to_value(&t.started.placements).map_err(|e| e.to_string())?;
    planned["rows"] = serde_json::to_value(&t.rows).map_err(|e| e.to_string())?;
    planned["size"] = serde_json::to_value(&t.size).map_err(|e| e.to_string())?;
    planned["closest"] = json!({"id": t.closest, "name": t.closest_name});
    planned["runner_up"] = match &t.runner_up {
        Some(id) => {
            let n = catalog.persona(id).map(|p| p.name.clone());
            json!({"id": id, "name": n})
        }
        None => Value::Null,
    };
    planned["session_tokens"] = json!(interview::session_tokens(&built));
    planned["named"] = json!(name.is_some());
    planned["complete"] = json!(interview::next(&script, &catalog, &replies).kind == "done");
    Ok(planned)
}

/// The runs started by `skills_draft`, until their skills are read.
fn drafts() -> &'static Mutex<std::collections::BTreeSet<String>> {
    static D: OnceLock<Mutex<std::collections::BTreeSet<String>>> = OnceLock::new();
    D.get_or_init(Default::default)
}

/// A draft is a quick pass: the smallest Claude model, and two minutes at most.
pub(crate) const DRAFT: crate::bridge::RunOptions = crate::bridge::RunOptions {
    claude_model: Some("haiku"),
    timeout: Some(std::time::Duration::from_secs(120)),
};

/// The first few skills from what the person said about their work (X16 fixes):
///
/// - `skills_draft {id, about: {role, summary, interests}}`: one run on account `id`, on a small
///   model, with the person's words fenced as data (LS1). The app follows it with `bridge_run`.
/// - `skills_drafted {run}`: the skills that run drafted, made safe (`sy_plan::draft::parse`);
///   none when it failed or gave nothing usable, so the screen carries on without them.
pub fn skills(
    bridge: impl FnOnce() -> Result<&'static Bridge, String>,
    root: &Path,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    skills_in(bridge()?, root, method, params)
}

/// [`skills`], on a given bridge.
pub fn skills_in(b: &Bridge, root: &Path, method: &str, params: &Value) -> Result<Value, String> {
    use sy_plan::draft;
    match method {
        "skills_draft" => {
            let account = params
                .get("id")
                .and_then(Value::as_str)
                .ok_or("missing parameter id")?;
            let about: draft::About = match params.get("about") {
                Some(v) => serde_json::from_value(v.clone())
                    .map_err(|e| format!("about doesn't read: {e}"))?,
                None => draft::About::default(),
            };
            if about.is_empty() {
                return Err("nothing to draft skills from yet".to_owned());
            }
            let context = draft::context(&about, &|label, text| crate::mcp::bounded(label, text));
            let scope = Scope {
                item: None,
                label: Some("your first skills".to_owned()),
            };
            let run = b.start_with(
                account,
                root,
                &draft::request(),
                scope,
                Some(context),
                DRAFT,
            )?;
            drafts()
                .lock()
                .map_err(|e| e.to_string())?
                .insert(key(b, &run.id));
            Ok(json!({"run": run}))
        }
        "skills_drafted" => {
            let id = params
                .get("run")
                .and_then(Value::as_str)
                .ok_or("missing parameter run")?;
            if !drafts()
                .lock()
                .map_err(|e| e.to_string())?
                .contains(&key(b, id))
            {
                return Err(format!(
                    "run {id} isn't a skills draft this service started"
                ));
            }
            let view = b.run(id).ok_or_else(|| format!("no run {id}"))?;
            let skills = match (view.state, &view.answer) {
                (RunState::Running, _) => return Err("The agent is still writing.".to_owned()),
                (RunState::Done, Some(a)) => draft::parse(a),
                _ => Vec::new(),
            };
            if let Ok(mut all) = drafts().lock() {
                all.remove(&key(b, id));
            }
            Ok(json!({"skills": skills}))
        }
        other => Err(format!("no method {other}")),
    }
}

/// The `interview_*` methods.
pub fn api(
    bridge: impl FnOnce() -> Result<&'static Bridge, String>,
    root: &Path,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    match method {
        "interview_next" => next(params),
        "interview_plan" => plan(params),
        "interview_ask" => ask(bridge()?, root, params),
        "interview_said" => said(bridge()?, params),
        other => Err(format!("no method {other}")),
    }
}

#[cfg(all(test, unix))]
mod tests;
