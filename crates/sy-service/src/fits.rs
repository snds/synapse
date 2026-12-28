//! Fitting a setup's library skills to the person, the service's half (SEA-155, D291).
//!
//! The engine is `sy_plan::fit`. While the preview is open, one short run on a small model reads
//! what the person said about their work and the start of each copied skill, and says which should
//! work differently for them:
//!
//! - `skills_fit {id, spec, keep}`: starts that run on account `id`. `run` is null when there is
//!   nothing to fit: the person said nothing about their work, or no skill is copied. The app
//!   follows it with `bridge_run`.
//! - `skills_fitted {run}`: the fits, made safe (`sy_plan::fit::parse`); none when the run failed
//!   or gave nothing usable, so every skill is written as it came.
//!
//! The app shows the fits in the preview by sending them back as `fits` in `start_preview` and
//! `start_write`. Nothing is written here.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};
use sy_plan::fit;

use crate::bridge::{Bridge, RunState, Scope};
use crate::creates::ToFit;

/// The skills each run was asked about, until its answer is read, by the bridge's folder and run.
fn asked() -> &'static Mutex<BTreeMap<String, Vec<String>>> {
    static A: OnceLock<Mutex<BTreeMap<String, Vec<String>>>> = OnceLock::new();
    A.get_or_init(Default::default)
}

fn key(b: &Bridge, run: &str) -> String {
    format!("{}#{run}", b.dir.display())
}

fn text<'a>(params: &'a Value, name: &str) -> Result<&'a str, String> {
    params
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing parameter {name}"))
}

/// Starts the run for what `to_fit` found.
fn start(b: &Bridge, root: &Path, account: &str, to_fit: Option<ToFit>) -> Result<Value, String> {
    let Some((about, mut skills)) = to_fit else {
        return Ok(json!({"run": null}));
    };
    skills.truncate(fit::MAX_SKILLS);
    let context = fit::context(&about, &skills, &|label, text| {
        crate::mcp::bounded(label, text)
    });
    let scope = Scope {
        item: None,
        label: Some("fitting your skills".to_owned()),
    };
    let run = b.start_with(
        account,
        root,
        &fit::request(),
        scope,
        Some(context),
        crate::interviews::DRAFT,
    )?;
    asked().lock().map_err(|e| e.to_string())?.insert(
        key(b, &run.id),
        skills.into_iter().map(|(name, _)| name).collect(),
    );
    Ok(json!({"run": run}))
}

/// The fits a finished run gave. Each run is read once.
fn fitted(b: &Bridge, run: &str) -> Result<Value, String> {
    let names = asked()
        .lock()
        .map_err(|e| e.to_string())?
        .get(&key(b, run))
        .cloned()
        .ok_or_else(|| format!("run {run} isn't a fit this service started"))?;
    let view = b.run(run).ok_or_else(|| format!("no run {run}"))?;
    let fits = match (view.state, &view.answer) {
        (RunState::Running, _) => return Err("The agent is still writing.".to_owned()),
        (RunState::Done, Some(a)) => fit::parse(a, &names),
        _ => Vec::new(),
    };
    if let Ok(mut all) = asked().lock() {
        all.remove(&key(b, run));
    }
    Ok(json!({"fits": fits}))
}

/// The `skills_fit` and `skills_fitted` methods.
pub fn api(
    bridge: impl FnOnce() -> Result<&'static Bridge, String>,
    root: &Path,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    match method {
        "skills_fit" => {
            let account = text(params, "id")?;
            start(bridge()?, root, account, crate::creates::to_fit(params)?)
        }
        "skills_fitted" => fitted(bridge()?, text(params, "run")?),
        other => Err(format!("no method {other}")),
    }
}

#[cfg(all(test, unix))]
mod tests;
