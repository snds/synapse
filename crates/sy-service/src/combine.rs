//! Combine through chat, the service's half (Stage L item L2.8; plan 18 §4.4, T3).
//!
//! The engine is `sy_overlap::combine`. This module runs it through the agent bridge:
//!
//! - `overlap_combine_start {id, overlap, target?, prompt?}` reads each member's text (the
//!   workspace's from its files, another source's through its connector, into a scratch folder),
//!   fences them as data with the `read` tool's bounds (LS1), and starts a run on account `id` with
//!   them as the context. It keeps the texts the agent was given, by run.
//! - `overlap_combine_finish {run}` reads the finished run's answer, checks every quoted passage
//!   against those texts, and saves one proposal: the combined item, every member switched off,
//!   and the lock entry with `combined_from`. It answers with the saved proposal, the draft line by
//!   line with where each line came from, and what each member lost. A member that changed while
//!   the agent worked stops it: the draft would quote old text.
//!
//! Reference: `docs/model/combine.md`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};
use sy_model::sources::{SourceKind, SourcesLock};
use sy_overlap::Overlap;
use sy_overlap::combine::{self, Source, Target};
use sy_write::store::Store;

use crate::bridge::{Bridge, RunState, Scope};

/// What a combine run was given, kept until its draft is proposed.
#[derive(Debug, Clone)]
struct Pending {
    overlap: Overlap,
    members: Vec<Source>,
    target: Target,
    workspace: String,
}

fn pending() -> &'static Mutex<BTreeMap<String, Pending>> {
    static P: OnceLock<Mutex<BTreeMap<String, Pending>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// The workspace's own source in the lock.
fn workspace_id(lock: &SourcesLock) -> Result<String, String> {
    lock.sources
        .iter()
        .find(|s| s.kind == SourceKind::Workspace)
        .map(|s| s.id.clone())
        .ok_or_else(|| "sources.lock has no workspace source".to_owned())
}

/// One member's text: from the workspace's files, or through its source's connector.
fn read_member(
    root: &Path,
    lock: &SourcesLock,
    workspace: &str,
    item: &sy_model::sources::ItemRef,
) -> Result<String, String> {
    let file = combine::text_file(item)
        .ok_or_else(|| format!("{}:{} has no Markdown text", item.source, item.path))?;
    if item.source == workspace {
        let full = sy_write::proposal::inside(root, &file).map_err(|e| e.to_string())?;
        return sy_model::text::read_to_string_capped(&full).map_err(|e| format!("{file}: {e}"));
    }
    let source = lock
        .source(&item.source)
        .ok_or_else(|| format!("no source {} in sources.lock", item.source))?;
    let cache = sy_source::Context::default_cache().ok_or("no cache folder")?;
    let cx = sy_source::Context::new(root, cache);
    let listing = sy_source::list(source, &cx).map_err(|e| e.to_string())?;
    let listed = listing
        .items
        .iter()
        .find(|i| i.path == item.path)
        .ok_or_else(|| format!("{} no longer lists {}", item.source, item.path))?;
    let scratch = tempfile::tempdir().map_err(|e| format!("a scratch folder: {e}"))?;
    let got = sy_source::fetch(source, listed, &cx, scratch.path()).map_err(|e| e.to_string())?;
    let at = if got.path.is_dir() {
        got.path.join("SKILL.md")
    } else {
        got.path
    };
    sy_model::text::read_to_string_capped(&at).map_err(|e| format!("{}:{file}: {e}", item.source))
}

fn members_of(
    root: &Path,
    lock: &SourcesLock,
    workspace: &str,
    o: &Overlap,
) -> Result<Vec<Source>, String> {
    o.members
        .iter()
        .map(|m| {
            Ok(Source {
                item: m.item.clone(),
                text: read_member(root, lock, workspace, &m.item)?,
            })
        })
        .collect()
}

/// `overlap_combine_start`: starts the run that drafts the combined item.
pub fn start(b: &Bridge, root: &Path, params: &Value) -> Result<Value, String> {
    let account = params
        .get("id")
        .and_then(Value::as_str)
        .ok_or("missing parameter id")?;
    let o: Overlap = serde_json::from_value(
        params
            .get("overlap")
            .cloned()
            .ok_or("missing parameter overlap")?,
    )
    .map_err(|e| format!("the overlap doesn't read: {e}"))?;
    let lock = sy_write::sources::read(root)?.ok_or(
        "There's no sources.lock, so the items can't be switched off. Connect the sources first.",
    )?;
    let workspace = workspace_id(&lock)?;
    let target = match params.get("target").and_then(Value::as_str) {
        Some(key) => combine::target_at(
            key,
            o.members
                .first()
                .and_then(|m| m.item.kind)
                .unwrap_or(sy_model::sources::ItemKind::Skill),
        )?,
        None => combine::target(&o, &|p| root.join(p).exists())?,
    };
    let members = members_of(root, &lock, &workspace, &o)?;
    let context = combine::context(&members, &|label, text| crate::mcp::bounded(label, text));
    let extra = params.get("prompt").and_then(Value::as_str).unwrap_or("");
    let request = combine::request(&o, &target, extra);
    let scope = Scope {
        item: None,
        label: Some(format!("overlap {}", o.id)),
    };
    let run = b.start_packed(account, root, &request, scope, Some(context))?;
    pending().lock().map_err(|e| e.to_string())?.insert(
        run.id.clone(),
        Pending {
            overlap: o,
            members,
            target: target.clone(),
            workspace,
        },
    );
    Ok(json!({"run": run, "target": target}))
}

/// `overlap_combine_finish`: turns a finished run's draft into one saved proposal.
pub fn finish(
    b: &Bridge,
    root: &Path,
    store: &Store,
    params: &Value,
    now: &str,
) -> Result<Value, String> {
    let id = params
        .get("run")
        .and_then(Value::as_str)
        .ok_or("missing parameter run")?;
    let p = pending()
        .lock()
        .map_err(|e| e.to_string())?
        .get(id)
        .cloned()
        .ok_or_else(|| format!("run {id} isn't a combine this service started"))?;
    let view = b.run(id).ok_or_else(|| format!("no run {id}"))?;
    let answer = match (view.state, &view.answer) {
        (RunState::Done, Some(a)) => a.clone(),
        (RunState::Running, _) => return Err("The agent is still drafting.".to_owned()),
        _ => return Err("The agent gave no draft. Ask again.".to_owned()),
    };
    let draft = combine::parse(&answer)?;
    // The texts as they are now: a member that changed since the agent read it voids the quotes.
    let lock = sy_write::sources::read(root)?.ok_or("sources.lock is gone")?;
    let now_members = members_of(root, &lock, &p.workspace, &p.overlap)?;
    if let Some(m) = now_members
        .iter()
        .zip(&p.members)
        .find(|(a, b)| a.text != b.text)
        .map(|(a, _)| a)
    {
        return Err(format!(
            "{}:{} changed while the agent worked, so its quotes may be out of date. Ask again.",
            m.item.source, m.item.path
        ));
    }
    let today = now.get(..10).unwrap_or(now);
    let c = combine::propose(
        root,
        &p.workspace,
        &p.overlap,
        &p.members,
        &draft,
        &p.target,
        today,
    )?;
    let meta = meta_of(root, &c.proposal, view.kind, now)?;
    let saved = store.save_with(&c.proposal, now, &meta)?;
    let mut overlap = p.overlap.clone();
    combine::mark(&mut overlap, &saved.id);
    if let Ok(mut all) = pending().lock() {
        all.remove(id);
    }
    Ok(json!({
        "proposal": crate::api::saved_json(&saved, true),
        "draft": c.checked,
        "target": c.target,
        "entry": c.entry,
        "overlap": overlap,
    }))
}

/// What a combine's proposal is saved with (L1.5, X3): Synapse's fence (LS7), plan 12's review
/// context, and a `combine` record naming the agent app that drafted it. Its test is `none`:
/// whether the combined item does the job of the ones it replaces is the owner's to judge.
fn meta_of(
    root: &Path,
    p: &sy_write::Proposal,
    agent: crate::bridge::Kind,
    now: &str,
) -> Result<sy_write::store::Meta, String> {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect)?;
    let fence = sy_harness::steward::Steward::open(root, layout.clone(), None, &[], now)?.fence();
    let mut record = crate::reviewed::own_record(
        "combine",
        "other",
        &format!(
            "{}: the combined item does the job of the items it replaces, and nothing they held is missed.",
            p.title
        ),
        14,
    );
    let who = crate::reviewed::who(Some(agent.id()));
    record.family = who.family;
    Ok(sy_write::store::Meta {
        fence: Some(fence),
        review: Some(crate::reviewed::review(root, &layout, None, p, now)),
        record: Some(record),
        notice: None,
        asked: None,
    })
}

/// The `overlap_combine_*` methods.
pub fn api(
    b: &Bridge,
    method: &str,
    params: &Value,
    root: &Path,
    store: Option<&Store>,
) -> Result<Value, String> {
    match method {
        "overlap_combine_start" => start(b, root, params),
        "overlap_combine_finish" => {
            let store = store.ok_or("this service keeps no proposals")?;
            let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            finish(b, root, store, params, &now)
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(all(test, unix))]
mod tests;
