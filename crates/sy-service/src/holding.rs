//! Import through the holding area, the service's half (Stage L item L6.9; plan 18 §7.4; screens
//! SY-100 to SY-104). The engine is `sy_plan::holding`.
//!
//! - `holding_look {folder}`: a read-only quick look (SY-100): files, folders, size, git, which
//!   agent apps read it.
//! - `holding_start {folder}`: the quick scan (SY-101). A read-only snapshot in the app's data
//!   folder (`holding/<id>/`), every item sorted live, dead or unsure, the record beside the
//!   snapshot, and the deep scan's estimate (Stage 3's scan, run from Imports). Free: no agent.
//! - `holding_list`, `holding_get {id}`: the imports, and one with its sort, layout map, batches
//!   and what is promoted already (SY-102 to SY-104).
//! - `holding_overrule {id, item, verdict}`: "It is still used" (SY-102).
//! - `holding_layout {id, chosen}`: the person's answer for a folder (SY-104).
//! - `holding_connect {id}`: one proposal that connects the snapshot as a holding area.
//! - `holding_preview {id, batch, hold}` and `holding_promote {id, batch, hold, consent, digest}`:
//!   a batch through the adopt gate, then one proposal for it (SY-103).
//!
//! Nothing here writes the workspace: connecting and promoting are proposals, saved with review
//! context, an `adopt` evaluator record and a fence, like the adopt gate's own (L2.4).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sy_model::layout::Layout;
use sy_model::node::NodeType;
use sy_plan::holding::{self, Config, Inputs, Pick, Verdict};
use sy_write::store::{Meta, Store};

/// One import through the holding area, as the screens list it (`holding/<id>/info.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Info {
    pub id: String,
    /// The folder or repository read.
    pub source: String,
    pub snapshot: String,
    pub created: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The deep scan's estimate, in tokens (Stage 3's scan, run from Imports).
    #[serde(default)]
    pub deep_tokens: u64,
    #[serde(default)]
    pub deep_files: usize,
    /// The person's answers on the layout map: folder → kind.
    #[serde(default)]
    pub chosen: BTreeMap<String, NodeType>,
}

fn base() -> Result<PathBuf, String> {
    Ok(crate::settings::data_dir()
        .ok_or("no data folder")?
        .join("holding"))
}

fn info_path(id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("{id:?} isn't an import's id"));
    }
    Ok(base()?.join(id).join("info.json"))
}

fn read_info(id: &str) -> Result<Info, String> {
    let p = info_path(id)?;
    let text = std::fs::read_to_string(&p).map_err(|e| format!("no import {id}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
}

fn write_info(i: &Info) -> Result<(), String> {
    let p = info_path(&i.id)?;
    let text = serde_json::to_string_pretty(i).map_err(|e| e.to_string())?;
    std::fs::write(&p, text + "\n").map_err(|e| format!("{}: {e}", p.display()))
}

fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

fn str_param<'a>(params: &'a Value, k: &str) -> Result<&'a str, String> {
    params
        .get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing parameter {k}"))
}

fn strings(params: &Value, k: &str) -> Vec<String> {
    params
        .get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// `holding_look`: what the folder is, read only (SY-100's quick look).
pub fn look(folder: &Path) -> Result<Value, String> {
    if !folder.is_dir() {
        return Err(format!("{} isn't a folder", folder.display()));
    }
    let files = sy_source::workspace::files(folder);
    let mut folders = std::collections::BTreeSet::new();
    let mut bytes = 0u64;
    for f in &files {
        if let Some((d, _)) = f.rsplit_once('/') {
            folders.insert(d.to_owned());
        }
        bytes += std::fs::metadata(folder.join(f)).map_or(0, |m| m.len());
    }
    let has = |p: &str| folder.join(p).exists();
    let apps: Vec<&str> = [
        ("CLAUDE.md", "Claude Code"),
        (".claude", "Claude Code"),
        (".cursor", "Cursor"),
        (".codex", "Codex"),
        ("GEMINI.md", "Gemini"),
        (".windsurf", "Windsurf"),
    ]
    .into_iter()
    .filter(|(p, _)| has(p))
    .map(|(_, a)| a)
    .collect::<std::collections::BTreeSet<_>>()
    .into_iter()
    .collect();
    let contract: Vec<&str> = ["AGENTS.md", "CLAUDE.md"]
        .into_iter()
        .filter(|p| has(p))
        .collect();
    let is_git = git(folder, &["rev-parse", "--show-toplevel"]).is_some();
    let gitv = is_git.then(|| {
        json!({
            "remote": git(folder, &["remote", "get-url", "origin"]),
            "branch": git(folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
            "head": git(folder, &["rev-parse", "--short=8", "HEAD"]),
            "dirty": git(folder, &["status", "--porcelain"]).is_some_and(|s| !s.is_empty()),
        })
    });
    Ok(json!({
        "folder": folder.display().to_string(),
        "files": files.len(),
        "folders": folders.len(),
        "bytes": bytes,
        "git": gitv,
        "apps": apps,
        "contract": contract,
        "dialect": sy_plan::dialect::detect(folder).dialect,
    }))
}

fn routes() -> Vec<Value> {
    std::env::var_os("HOME")
        .map(|h| {
            sy_harness::changes::read_routes(&sy_harness::changes::route_log_dir(Path::new(&h)))
        })
        .unwrap_or_default()
}

fn new_id(folder: &Path) -> Result<String, String> {
    let name: String = folder
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-');
    let name = if name.is_empty() { "workspace" } else { name };
    let b = base()?;
    let mut n = 1;
    loop {
        let id = if n == 1 {
            name.to_owned()
        } else {
            format!("{name}-{n}")
        };
        if !b.join(&id).exists() {
            return Ok(id);
        }
        n += 1;
    }
}

/// `holding_start`: the quick scan. A snapshot, the sort and its record, and the deep scan's
/// estimate. The folder is only read.
pub fn start(folder: &Path) -> Result<Value, String> {
    let folder = std::fs::canonicalize(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let id = new_id(&folder)?;
    let dir = base()?.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let created = now();
    let stamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let (snap, manifest) = sy_plan::snapshot::take(&folder, &dir, Some("snapshot"), None, &stamp)?;
    let routes = routes();
    let sort = holding::sort(
        &Inputs {
            snapshot: &snap,
            original: Some(&folder),
            routes: &routes,
            now: chrono::Utc::now(),
        },
        Config::default(),
    )?;
    let rec = holding::record(&id, &snap, Some(&folder), &sort, &created);
    holding::write_record(&snap, &rec)?;
    // The deep scan's estimate: Stage 3's pre-pass and packets, not run here.
    let detected = sy_plan::dialect::detect(&snap);
    let (deep_tokens, deep_files) = sy_plan::prepass::prepass(&snap, &detected.dialect, &[])
        .map(|pre| {
            let rules = sy_plan::scan::rule_findings(&pre.issues);
            let e = sy_plan::scan::estimate(&sy_plan::scan::jobs(&id, &pre.packets, &rules));
            (e.tokens, e.files)
        })
        .unwrap_or_default();
    let info = Info {
        id: id.clone(),
        source: folder.display().to_string(),
        snapshot: snap.display().to_string(),
        created,
        commit: manifest.commit,
        deep_tokens,
        deep_files,
        chosen: BTreeMap::new(),
    };
    write_info(&info)?;
    Ok(
        json!({ "info": info, "live": sort.live, "dead": sort.dead, "unsure": sort.unsure, "items": sort.items.len() }),
    )
}

/// `holding_list`: every import through the holding area, newest first.
pub fn list() -> Result<Value, String> {
    let mut out: Vec<Info> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(base()?) {
        for e in rd.flatten() {
            if let Ok(i) = read_info(&e.file_name().to_string_lossy()) {
                out.push(i);
            }
        }
    }
    out.sort_by(|a, b| b.created.cmp(&a.created));
    Ok(json!(out))
}

fn lock(root: &Path) -> Result<sy_model::sources::SourcesLock, String> {
    Ok(sy_write::sources::read(root)?.unwrap_or_default())
}

/// `holding_get`: the import, its sort, layout map, batches, and what's connected and promoted.
pub fn get(root: &Path, id: &str) -> Result<Value, String> {
    let info = read_info(id)?;
    let snap = PathBuf::from(&info.snapshot);
    let rec = holding::read_record(&snap)?;
    let layout = holding::layout_map(&snap, &info.chosen);
    let batches = holding::batches(&rec.sort, root);
    let l = lock(root)?;
    let connected = l.source(id).is_some_and(|s| s.location == info.snapshot);
    let promoted: Vec<&str> = l
        .entries
        .iter()
        .filter(|e| e.item.source == id)
        .map(|e| e.item.path.as_str())
        .collect();
    let unchanged = rec
        .original
        .as_deref()
        .map(|o| holding::changed_originals(Path::new(o), &rec.fingerprints).is_empty());
    Ok(json!({
        "info": info,
        "sort": rec.sort,
        "archived": rec.archived,
        "layout": layout,
        "batches": batches,
        "connected": connected,
        "promoted": promoted,
        "originals_unchanged": unchanged,
    }))
}

/// `holding_overrule`: the person's word on one item.
pub fn overrule(id: &str, item: &str, verdict: &str) -> Result<Value, String> {
    let info = read_info(id)?;
    let snap = PathBuf::from(&info.snapshot);
    let mut rec = holding::read_record(&snap)?;
    let v = match verdict {
        "live" => Verdict::Live,
        "dead" => Verdict::Dead,
        other => return Err(format!("{other} isn't live or dead")),
    };
    holding::overrule(&mut rec.sort, item, v)?;
    let original = rec.original.clone().map(PathBuf::from);
    let mut fresh = holding::record(id, &snap, None, &rec.sort, &now());
    fresh.original = original.map(|o| o.display().to_string());
    fresh.fingerprints = rec.fingerprints;
    holding::write_record(&snap, &fresh)?;
    Ok(json!({ "live": fresh.sort.live, "dead": fresh.sort.dead, "unsure": fresh.sort.unsure }))
}

/// `holding_layout`: the person's kind for a folder (or none, to clear it).
pub fn layout(id: &str, params: &Value) -> Result<Value, String> {
    let mut info = read_info(id)?;
    let folder = str_param(params, "folder")?.to_owned();
    match params.get("kind").and_then(Value::as_str) {
        Some(k) => {
            let t = k
                .parse::<NodeType>()
                .map_err(|_| format!("{k} isn't a kind"))?;
            info.chosen.insert(folder, t);
        }
        None => {
            info.chosen.remove(&folder);
        }
    }
    write_info(&info)?;
    Ok(json!(holding::layout_map(
        Path::new(&info.snapshot),
        &info.chosen
    )))
}

fn layout_of(root: &Path) -> Result<Layout, String> {
    sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect)
}

fn context(root: &Path) -> Result<sy_source::Context, String> {
    let cache = sy_source::Context::default_cache().ok_or("no cache folder")?;
    Ok(sy_source::Context::new(root, cache))
}

/// `holding_connect`: one proposal that connects the snapshot as a holding area.
pub fn connect(root: &Path, store: &Store, id: &str) -> Result<Value, String> {
    let info = read_info(id)?;
    let snap = PathBuf::from(&info.snapshot);
    let rec = holding::read_record(&snap)?;
    let now = now();
    let src = holding::source(id, &snap, Some(&rec.sort), now.get(..10).unwrap_or(&now));
    let Some(p) = holding::connect(root, &lock(root)?, src)? else {
        return Ok(json!({ "proposal": Value::Null }));
    };
    let layout = layout_of(root)?;
    let mut record = crate::reviewed::own_record(
        "adopt",
        "other",
        "The imported workspace stays read-only in the holding area until its items are promoted.",
        14,
    );
    record.note = Some("Connects an import's holding area (L6.9).".to_owned());
    let meta = Meta {
        fence: None,
        review: Some(crate::reviewed::review(root, &layout, None, &p, &now)),
        record: Some(record),
        notice: None,
        asked: None,
    };
    let saved = store.save_with(&p, &now, &meta)?;
    Ok(json!({ "proposal": crate::api::saved_json(&saved, true) }))
}

/// The batch and its items as previewed now, with the ones held back.
fn previewed(
    root: &Path,
    id: &str,
    params: &Value,
) -> Result<(holding::Batch, Vec<Value>, Vec<Pick>), String> {
    let info = read_info(id)?;
    let rec = holding::read_record(Path::new(&info.snapshot))?;
    let n = params
        .get("batch")
        .and_then(Value::as_u64)
        .ok_or("missing parameter batch")? as usize;
    let b = holding::batches(&rec.sort, root)
        .into_iter()
        .find(|b| b.n == n)
        .ok_or_else(|| format!("there is no batch {n}"))?;
    let hold = strings(params, "hold");
    let consent = strings(params, "consent");
    let cx = context(root)?;
    let l = lock(root)?;
    let mut rows = Vec::new();
    let mut picks = Vec::new();
    for (item, g) in holding::preview(root, &cx, &l, id, &b.items) {
        let placed = b.items.iter().find(|p| p.item == item).cloned();
        let place = placed.as_ref().map(|p| p.place.clone()).unwrap_or_default();
        let mut row = json!({ "item": item, "place": place, "name": placed.as_ref().map(|p| p.name.clone()) });
        let held = placed.and_then(|p| p.held);
        match g {
            Err(e) => row["held"] = json!(held.unwrap_or(e)),
            Ok(g) => {
                if let Some(h) = held {
                    row["held"] = json!(h);
                } else if !g.blocked.is_empty() {
                    row["held"] = json!(g.blocked.join(" "));
                } else if hold.contains(&item) {
                    row["held"] = json!("You held it back");
                } else {
                    picks.push(Pick {
                        item: item.clone(),
                        place: place.clone(),
                        hash: g.hash.clone(),
                        consent: g
                            .tools
                            .iter()
                            .filter(|t| consent.contains(&t.id))
                            .map(|t| t.id.clone())
                            .collect(),
                    });
                }
                row["gate"] = json!(g);
            }
        }
        rows.push(row);
    }
    Ok((b, rows, picks))
}

/// `holding_preview`: each item's gate, and the batch's digest.
pub fn preview(root: &Path, id: &str, params: &Value) -> Result<Value, String> {
    let (b, rows, picks) = previewed(root, id, params)?;
    let routing = routing_diff(root, &picks);
    Ok(json!({
        "batch": b,
        "items": rows,
        "digest": holding::digest(&picks),
        "promoting": picks.len(),
        "routing": routing,
    }))
}

/// What the batch changes in the routing map's view of the workspace: each folder the batch adds
/// to, and how many items land there (SY-103's diff).
fn routing_diff(root: &Path, picks: &[Pick]) -> Value {
    let layout = layout_of(root).ok();
    let mut by: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for p in picks {
        let folder = p
            .place
            .rsplit_once('/')
            .map_or(".".to_owned(), |(d, _)| d.to_owned());
        let lands = layout
            .as_ref()
            .map(|l| match l.classify(&p.place) {
                sy_model::layout::Class::Typed { node_type, .. } => node_type.as_str().to_owned(),
                _ => match l.classify(&format!("{}/SKILL.md", p.place)) {
                    sy_model::layout::Class::Typed { node_type, .. } => {
                        node_type.as_str().to_owned()
                    }
                    _ => "not typed".to_owned(),
                },
            })
            .unwrap_or_default();
        let e = by.entry(folder).or_insert((lands, 0));
        e.1 += 1;
    }
    json!(
        by.into_iter()
            .map(|(f, (k, n))| json!({ "folder": f, "lands_as": k, "items": n }))
            .collect::<Vec<_>>()
    )
}

/// The fence a promotion is saved with: Synapse's own, less what the gate grants (the adopt
/// gate's rule, for every item of the batch).
fn fence(
    root: &Path,
    layout: &Layout,
    p: &holding::Promoted,
    now: &str,
) -> Result<sy_write::store::Fence, String> {
    let mut f = sy_harness::steward::Steward::open(root, layout.clone(), None, &[], now)?.fence();
    let code: Vec<&str> = layout
        .rules
        .iter()
        .filter(|r| r.node_type == NodeType::Code)
        .map(|r| r.pattern.as_str())
        .collect();
    let places: Vec<&str> = p.gates.iter().filter_map(|g| g.place.as_deref()).collect();
    let inside = |x: &str| {
        places
            .iter()
            .any(|pl| x == *pl || x.starts_with(&format!("{pl}/")))
    };
    let changed: Vec<&str> = p.proposal.effective().map(|c| c.path.as_str()).collect();
    f.refuse.retain(|fenced| {
        let matching: Vec<&&str> = changed
            .iter()
            .filter(|c| sy_model::layout::full_match(c, &fenced.glob))
            .collect();
        let only_inside =
            code.contains(&fenced.glob.as_str()) && matching.iter().all(|c| inside(c));
        let consented = !matching.is_empty()
            && matching
                .iter()
                .all(|c| p.consented.iter().any(|x| x == **c));
        !(only_inside || consented)
    });
    f.by = "The adopt gate".to_owned();
    Ok(f)
}

/// `holding_promote`: one saved proposal for the batch, if the digest is still the one the person
/// saw and every item clears its gate.
pub fn promote(root: &Path, store: &Store, id: &str, params: &Value) -> Result<Value, String> {
    let digest = str_param(params, "digest")?;
    let (b, _, picks) = previewed(root, id, params)?;
    let now_d = holding::digest(&picks);
    if digest != now_d {
        return Err("The batch changed since you saw it. Look at it again.".to_owned());
    }
    let cx = context(root)?;
    let now = now();
    let title = format!("Promote batch {}: {} from {id}", b.n, b.title);
    let p = holding::promote(
        root,
        &cx,
        &lock(root)?,
        id,
        &title,
        &picks,
        now.get(..10).unwrap_or(&now),
    )?;
    let layout = layout_of(root)?;
    let mut record = crate::reviewed::own_record(
        "adopt",
        "other",
        &format!(
            "{title}: the items do their jobs here, and routing still finds them after the batch."
        ),
        14,
    );
    record.note = Some(format!(
        "Promoted from the holding area through the adopt gate (L6.9): {} items.",
        p.entries.len()
    ));
    let meta = Meta {
        fence: Some(fence(root, &layout, &p, &now)?),
        review: Some(crate::reviewed::review(
            root,
            &layout,
            None,
            &p.proposal,
            &now,
        )),
        record: Some(record),
        notice: None,
        asked: None,
    };
    if let Some(f) = &meta.fence {
        f.check(p.proposal.effective().map(|c| c.path.as_str()))?;
    }
    let saved = store.save_with(&p.proposal, &now, &meta)?;
    Ok(json!({ "proposal": crate::api::saved_json(&saved, true), "promoted": p.entries.len() }))
}

/// The `holding_*` methods.
pub fn api(
    method: &str,
    params: &Value,
    root: &Path,
    store: Option<&Store>,
) -> Result<Value, String> {
    let id = || str_param(params, "id");
    match method {
        "holding_look" => look(Path::new(str_param(params, "folder")?)),
        "holding_start" => start(Path::new(str_param(params, "folder")?)),
        "holding_list" => list(),
        "holding_get" => get(root, id()?),
        "holding_overrule" => overrule(
            id()?,
            str_param(params, "item")?,
            str_param(params, "verdict")?,
        ),
        "holding_layout" => layout(id()?, params),
        "holding_connect" => connect(root, store.ok_or("this service keeps no proposals")?, id()?),
        "holding_preview" => preview(root, id()?, params),
        "holding_promote" => promote(
            root,
            store.ok_or("this service keeps no proposals")?,
            id()?,
            params,
        ),
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_look_reads_the_folder_and_writes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        std::fs::write(root.join("AGENTS.md"), "# Contract\n").unwrap();
        std::fs::create_dir_all(root.join(".cursor/rules")).unwrap();
        std::fs::write(root.join(".cursor/rules/a.mdc"), "x\n").unwrap();
        std::fs::create_dir_all(root.join("03-skills/a")).unwrap();
        std::fs::write(root.join("03-skills/a/SKILL.md"), "---\nname: a\n---\n").unwrap();
        let before = sy_plan::holding::fingerprints(root);
        let l = look(root).unwrap();
        assert_eq!(l["files"], 3);
        assert_eq!(l["contract"], json!(["AGENTS.md"]));
        assert_eq!(l["apps"], json!(["Cursor"]));
        assert!(l["git"].is_null());
        assert_eq!(sy_plan::holding::fingerprints(root), before);
        assert!(look(&root.join("nope")).is_err());
    }

    #[test]
    fn an_import_id_is_a_plain_name() {
        for bad in ["", "../x", "a/b", "a b"] {
            assert!(info_path(bad).is_err(), "{bad:?}");
        }
    }
}
