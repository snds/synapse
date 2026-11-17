//! The adopt gate, the service's half (Stage L item L2.4; plan 18 §4.3; security review LS3,
//! LS4). The engine is `sy_source::adopt`; screen SY-26 calls these:
//!
//! - `adopt_preview {source, item, link?, place?}` builds the gate: every file the item would
//!   write, the hidden-text and skill scans, the hooks, MCP servers and scripts it brings, its
//!   licence, where it lands by the workspace's routing map, and the commit and hash it would be
//!   pinned to. Nothing is written.
//! - `adopt_propose {source, item, link?, place?, hash, consent: [tool id]}` builds the gate again
//!   and saves one proposal, only when the hash is the one the person saw, nothing stopped the gate,
//!   and every tool has a yes. It answers with the saved proposal.
//!
//! - `adopt_provenance {source?, item?, path?}` answers "where did this come from" (L2.6): for one
//!   item by its source and key, or by a workspace file inside its copy, or every adopted item
//!   when neither is given. Read from `sources.lock` and the change ledger; nothing is written.
//! - `adopt_revert {source, item}` takes one adoption back (L2.6): the applied proposal that
//!   adopted the item is undone, its files and folders go, its lock entry goes, and its ledger row
//!   gets a closing verdict. Other items adopted since stay. It answers with the proposal, now
//!   undone.
//!
//! The proposal is saved like every other write (L1.5, X3): with plan 12's review context, an
//! `adopt` evaluator record whose test is `none`, and a fence. The fence is Synapse's own (L1.4,
//! LS7: never project work, never the agent configs the floor protects), with two exceptions the
//! gate itself grants: a script inside the adopted item, and an agent config the person said yes to
//! at the gate. Those are what the gate is for.

use std::path::Path;

use serde_json::{Value, json};
use sy_model::layout::Layout;
use sy_model::node::NodeType;
use sy_source::adopt::{self, Adopted, Answer, Ask};
use sy_write::store::{Fence, Meta, Store};

fn ask_of(params: &Value) -> Result<Ask, String> {
    let s = |k: &str| params.get(k).and_then(Value::as_str);
    Ok(Ask {
        source: s("source").ok_or("missing parameter source")?.to_owned(),
        item: s("item").ok_or("missing parameter item")?.to_owned(),
        link: params.get("link").and_then(Value::as_bool).unwrap_or(false),
        place: s("place")
            .filter(|p| !p.trim().is_empty())
            .map(str::to_owned),
    })
}

fn answer_of(params: &Value) -> Result<Answer, String> {
    Ok(Answer {
        hash: params
            .get("hash")
            .and_then(Value::as_str)
            .ok_or("missing parameter hash: the gate's hash, so what you saw is what is written")?
            .to_owned(),
        consent: params
            .get("consent")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

fn layout_of(root: &Path) -> Result<Layout, String> {
    sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect)
}

fn context(root: &Path) -> Result<sy_source::Context, String> {
    let cache = sy_source::Context::default_cache().ok_or("no cache folder")?;
    Ok(sy_source::Context::new(root, cache))
}

fn lock(root: &Path) -> Result<sy_model::sources::SourcesLock, String> {
    sy_write::sources::read(root)?
        .ok_or_else(|| "There's no sources.lock yet. Connect a source first.".to_owned())
}

/// `adopt_preview`: the gate, built now.
pub fn preview(root: &Path, cx: &sy_source::Context, params: &Value) -> Result<Value, String> {
    let ask = ask_of(params)?;
    let layout = layout_of(root)?;
    let g = adopt::preview(root, cx, &lock(root)?, Some(&layout), &ask)?;
    Ok(json!({ "gate": g }))
}

/// The fence an adopt proposal is saved with: Synapse's own, less what the gate grants.
pub fn fence(root: &Path, layout: &Layout, a: &Adopted, now: &str) -> Result<Fence, String> {
    let mut f = sy_harness::steward::Steward::open(root, layout.clone(), None, &[], now)?.fence();
    // Code files typed by the routing map are project work, unless they sit inside the item the
    // person adopts: those are its scripts, each listed at the gate.
    let code: Vec<&str> = layout
        .rules
        .iter()
        .filter(|r| r.node_type == NodeType::Code)
        .map(|r| r.pattern.as_str())
        .collect();
    let place = a.gate.place.as_deref();
    let inside = |p: &str| place.is_some_and(|pl| p == pl || p.starts_with(&format!("{pl}/")));
    let changed: Vec<&str> = a.proposal.effective().map(|c| c.path.as_str()).collect();
    f.refuse.retain(|fenced| {
        let only_inside_item = code.contains(&fenced.glob.as_str())
            && changed
                .iter()
                .filter(|p| sy_model::layout::full_match(p, &fenced.glob))
                .all(|p| inside(p));
        // An agent config changes through this gate's consent (L1.4's floor says so).
        let consented = a
            .consented
            .iter()
            .any(|p| sy_model::layout::full_match(p, &fenced.glob))
            && changed
                .iter()
                .filter(|p| sy_model::layout::full_match(p, &fenced.glob))
                .all(|p| a.consented.iter().any(|c| c == p));
        !(only_inside_item || consented)
    });
    f.by = "The adopt gate".to_owned();
    Ok(f)
}

/// What an adopt proposal is saved with (L1.5, X3).
fn meta_of(root: &Path, layout: &Layout, a: &Adopted, now: &str) -> Result<Meta, String> {
    let p = &a.proposal;
    let mut record = crate::reviewed::own_record(
        "adopt",
        if a.gate.kind == sy_model::sources::ItemKind::Rule {
            "rule"
        } else {
            "other"
        },
        &format!(
            "{}: the item does its job here, and what it brings stays as consented at the gate.",
            p.title
        ),
        14,
    );
    record.note = Some(format!(
        "Adopted through the gate (L2.4): pinned to {}.",
        adopt::short_hash(&a.entry.hash)
    ));
    Ok(Meta {
        fence: Some(fence(root, layout, a, now)?),
        review: Some(crate::reviewed::review(root, layout, None, p, now)),
        record: Some(record),
        notice: None,
    })
}

/// `adopt_propose`: one saved proposal, if the gate lets it through.
pub fn propose(
    root: &Path,
    cx: &sy_source::Context,
    store: &Store,
    params: &Value,
    now: &str,
) -> Result<Value, String> {
    let ask = ask_of(params)?;
    let answer = answer_of(params)?;
    let layout = layout_of(root)?;
    let today = now.get(..10).unwrap_or(now);
    let a = adopt::propose(root, cx, &lock(root)?, Some(&layout), &ask, &answer, today)?;
    let meta = meta_of(root, &layout, &a, now)?;
    // The fence travels with the proposal; checked now too, so a refusal shows at the gate and
    // nothing is saved.
    if let Some(f) = &meta.fence {
        f.check(a.proposal.effective().map(|c| c.path.as_str()))?;
    }
    let saved = store.save_with(&a.proposal, now, &meta)?;
    Ok(json!({
        "proposal": crate::api::saved_json(&saved, true),
        "entry": a.entry,
    }))
}

/// `adopt_provenance`: one item's provenance (by `source` and `item`, or by `path`), or every
/// adopted item's.
pub fn provenance(root: &Path, params: &Value) -> Result<Value, String> {
    let s = |k: &str| params.get(k).and_then(Value::as_str);
    use sy_write::provenance as p;
    match (s("source"), s("item"), s("path")) {
        (Some(source), Some(item), _) => Ok(json!({ "provenance": p::of(root, source, item)? })),
        (_, _, Some(path)) => Ok(json!({ "provenance": p::of_path(root, path)? })),
        (None, None, None) => Ok(json!({ "items": p::all(root)? })),
        _ => Err("give source and item, or path, or neither for every item".to_owned()),
    }
}

/// `adopt_revert`: the applied proposal that adopted `source`/`item`, taken back (L2.6). `open`
/// unseals a sealed proposal. Returns the proposal, marked undone and saved.
pub fn revert(
    root: &Path,
    store: &Store,
    params: &Value,
    ts: &str,
    open: impl FnOnce(sy_write::store::Saved) -> Result<sy_write::store::Saved, String>,
) -> Result<sy_write::store::Saved, String> {
    let s = |k: &str| {
        params
            .get(k)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("missing parameter {k}"))
    };
    let found = sy_write::provenance::adopting(root, store, s("source")?, s("item")?)?;
    let mut saved = open(found)?;
    sy_write::ledger::revert(root, &saved, ts).map_err(|e| format!("nothing written: {e}"))?;
    saved.state = sy_write::store::State::Undone;
    store
        .update(&saved)
        .map_err(|e| format!("reverted, but the proposal's state wasn't saved: {e}"))?;
    Ok(saved)
}

/// The `adopt_*` methods.
pub fn api(
    method: &str,
    params: &Value,
    root: &Path,
    store: Option<&Store>,
) -> Result<Value, String> {
    let cx = context(root)?;
    match method {
        "adopt_preview" => preview(root, &cx, params),
        "adopt_provenance" => provenance(root, params),
        "adopt_revert" => {
            let store = store.ok_or("this service keeps no proposals")?;
            let saved = revert(
                root,
                store,
                params,
                &crate::reviewed::ledger_now(),
                |s| match s.sealed {
                    None => Ok(s),
                    Some(_) => Err("locked: unlock to revert this adoption".to_owned()),
                },
            )?;
            Ok(json!({ "proposal": crate::api::saved_json(&saved, false) }))
        }
        "adopt_propose" => {
            let store = store.ok_or("this service keeps no proposals")?;
            let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            propose(root, &cx, store, params, &now)
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests;
