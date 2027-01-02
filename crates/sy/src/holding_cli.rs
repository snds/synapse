//! `sy import sort|layout|hold|batches|promote` (Stage L item L6.9): import through the holding
//! area. The engine is `sy_plan::holding`; the screens are SY-100 to SY-104.
//!
//! - `sort` reads a snapshot and says what is live, dead or unsure, with evidence. With
//!   `--record` it writes the record beside the snapshot (never the workspace).
//! - `layout` maps the snapshot's folders to kinds.
//! - `hold` saves a proposal that connects the snapshot as a holding area (muted, dead items off).
//! - `batches` shows the live items in the batches they'd be promoted in.
//! - `promote` shows a batch through the adopt gate; with `--confirm <digest>` it saves one
//!   proposal for it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sy_plan::holding::{self, Config, Inputs, Pick, Verdict};

use super::{flag, now, open_store, review_of, saved_json};

/// The holding-area subcommands, or none for the rest of `sy import`.
pub(crate) fn dispatch(args: &[String]) -> Option<(u8, String)> {
    let json = args.iter().any(|a| a == "--json");
    let pos = super::positionals(
        args,
        &[
            "--original",
            "--routes",
            "--window",
            "--id",
            "--batch",
            "--hold",
            "--yes",
            "--confirm",
            "--cache",
            "--kind",
            "--db",
            "--device",
        ],
    );
    Some(match pos.as_slice() {
        ["sort", snapshot] => sort(args, Path::new(snapshot), json),
        ["layout", snapshot] => layout(args, Path::new(snapshot), json),
        ["hold", workspace, snapshot] => {
            hold(args, Path::new(workspace), Path::new(snapshot), json)
        }
        ["batches", workspace, id] => batches(Path::new(workspace), id, json),
        ["promote", workspace, id] => promote(args, Path::new(workspace), id, json),
        _ => return None,
    })
}

fn all(args: &[String], name: &str) -> Vec<String> {
    args.windows(2)
        .filter(|w| w[0] == name)
        .map(|w| w[1].clone())
        .collect()
}

fn routes(args: &[String]) -> Vec<serde_json::Value> {
    let dir = flag(args, "--routes").map(PathBuf::from).or_else(|| {
        std::env::var_os("HOME").map(|h| sy_harness::changes::route_log_dir(Path::new(&h)))
    });
    dir.map(|d| sy_harness::changes::read_routes(&d))
        .unwrap_or_default()
}

fn sort(args: &[String], snapshot: &Path, json: bool) -> (u8, String) {
    let mut cfg = Config::default();
    if let Some(w) = flag(args, "--window") {
        match w.parse() {
            Ok(n) => cfg.window_days = n,
            Err(_) => {
                return (
                    2,
                    "sy import sort: --window takes a number of days".to_owned(),
                );
            }
        }
    }
    let original = flag(args, "--original").map(PathBuf::from);
    let routes = routes(args);
    let s = match holding::sort(
        &Inputs {
            snapshot,
            original: original.as_deref(),
            routes: &routes,
            now: chrono::Utc::now(),
        },
        cfg,
    ) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy import sort: {e}")),
    };
    let mut wrote = None;
    if args.iter().any(|a| a == "--record") {
        let id = flag(args, "--id").unwrap_or("holding");
        let r = holding::record(id, snapshot, original.as_deref(), &s, &now());
        match holding::write_record(snapshot, &r) {
            Ok(p) => wrote = Some(p),
            Err(e) => return (1, format!("sy import sort: {e}")),
        }
    }
    if json {
        return (0, serde_json::to_string_pretty(&s).unwrap_or_default());
    }
    let mut out = format!(
        "{} items in the {} dialect: {} live, {} dead, {} unsure\nroute log: {}; git history: {}\n",
        s.items.len(),
        s.dialect,
        s.live,
        s.dead,
        s.unsure,
        match (&s.route_log_from, s.route_log_covers) {
            (None, _) => "none on this device".to_owned(),
            (Some(f), true) => format!("from {f}"),
            (Some(f), false) => format!("from {f}, too short to call anything dead"),
        },
        if s.history { "read" } else { "none" }
    );
    for v in [Verdict::Live, Verdict::Dead, Verdict::Unsure] {
        for i in s.items.iter().filter(|i| i.verdict == v) {
            out.push_str(&format!(
                "  {:<6} {:<10} {}  ({})\n",
                v.word(),
                i.kind.as_str(),
                i.path,
                i.headline
            ));
        }
    }
    if let Some(p) = wrote {
        out.push_str(&format!("record: {}\n", p.display()));
    }
    (0, out.trim_end().to_owned())
}

fn layout(args: &[String], snapshot: &Path, json: bool) -> (u8, String) {
    let mut chosen = BTreeMap::new();
    for k in all(args, "--kind") {
        let Some((folder, t)) = k.split_once('=') else {
            return (
                2,
                "sy import layout: --kind takes <folder>=<kind>".to_owned(),
            );
        };
        let Ok(t) = t.parse::<sy_model::node::NodeType>() else {
            return (2, format!("sy import layout: {t} isn't a kind"));
        };
        let f = if folder.ends_with('/') || folder == holding::TOP {
            folder.to_owned()
        } else {
            format!("{folder}/")
        };
        chosen.insert(f, t);
    }
    let m = holding::layout_map(snapshot, &chosen);
    if json {
        return (0, serde_json::to_string_pretty(&m).unwrap_or_default());
    }
    let mut out = format!(
        "{} dialect; {} of {} files accounted for\n",
        m.dialect, m.accounted, m.files
    );
    for f in &m.folders {
        out.push_str(&format!(
            "  {:<28} {:<12} {:<12} {}\n",
            f.folder,
            f.kind.map_or("not mapped", |k| k.as_str()),
            format!("{:?}", f.sure),
            f.why
        ));
    }
    (0, out.trim_end().to_owned())
}

fn lock_of(root: &Path) -> Result<sy_model::sources::SourcesLock, String> {
    Ok(sy_write::sources::read(root)?.unwrap_or_default())
}

fn save(
    cmd: &str,
    root: &Path,
    args: &[String],
    p: &sy_write::Proposal,
    note: &str,
    json: bool,
) -> (u8, String) {
    let mut ws_args = vec![root.to_string_lossy().into_owned()];
    ws_args.extend(args.iter().cloned());
    let (_, store) = match open_store(cmd, &ws_args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let device = flag(args, "--device").unwrap_or("unknown");
    let meta = sy_write::store::Meta {
        fence: None,
        review: Some(review_of(root, p)),
        record: Some(sy_write::store::Record {
            note: Some(note.to_owned()),
            ..sy_source::listen::adopt_record(p, "synapse", device)
        }),
        notice: None,
        asked: None,
    };
    match store.save_with(p, &now(), &meta) {
        Ok(saved) if json => (
            0,
            serde_json::to_string_pretty(&saved_json(&saved)).unwrap_or_default(),
        ),
        Ok(saved) => (
            0,
            format!(
                "{}\n\nSaved as proposal {}. Apply it with: sy apply {} {}",
                p.diff(),
                saved.id,
                root.display(),
                saved.id
            ),
        ),
        Err(e) => (1, format!("sy {cmd}: {e}")),
    }
}

fn hold(args: &[String], root: &Path, snapshot: &Path, json: bool) -> (u8, String) {
    let rec = match holding::read_record(snapshot) {
        Ok(r) => r,
        Err(e) => {
            return (
                1,
                format!("sy import hold: {e}. Sort it first: sy import sort <snapshot> --record"),
            );
        }
    };
    let id = flag(args, "--id").unwrap_or(&rec.source).to_owned();
    let lock = match lock_of(root) {
        Ok(l) => l,
        Err(e) => return (1, format!("sy import hold: {e}")),
    };
    let today = now().get(..10).unwrap_or_default().to_owned();
    let src = holding::source(&id, snapshot, Some(&rec.sort), &today);
    match holding::connect(root, &lock, src) {
        Ok(Some(p)) => save(
            "import",
            root,
            args,
            &p,
            "Connects an import's holding area (L6.9).",
            json,
        ),
        Ok(None) => (0, format!("{id} is connected already, as it is")),
        Err(e) => (1, format!("sy import hold: {e}")),
    }
}

/// The holding area's record, found through the lock.
fn held(
    root: &Path,
    id: &str,
) -> Result<(sy_model::sources::SourcesLock, holding::Record), String> {
    let lock = lock_of(root)?;
    let src = lock
        .source(id)
        .ok_or_else(|| format!("no source {id} in sources.lock; connect it with sy import hold"))?;
    let rec = holding::read_record(Path::new(&src.location))?;
    Ok((lock, rec))
}

fn batches(root: &Path, id: &str, json: bool) -> (u8, String) {
    let (_, rec) = match held(root, id) {
        Ok(x) => x,
        Err(e) => return (1, format!("sy import batches: {e}")),
    };
    let b = holding::batches(&rec.sort, root);
    if json {
        return (0, serde_json::to_string_pretty(&b).unwrap_or_default());
    }
    let mut out = String::new();
    for x in &b {
        out.push_str(&format!(
            "{:02} {} ({} items)\n",
            x.n,
            x.title,
            x.items.len()
        ));
        for p in &x.items {
            out.push_str(&format!(
                "   {} → {}{}\n",
                p.item,
                p.place,
                p.held
                    .as_deref()
                    .map(|h| format!("  held back: {h}"))
                    .unwrap_or_default()
            ));
        }
    }
    if out.is_empty() {
        out = "No live items to promote.".to_owned();
    }
    (0, out.trim_end().to_owned())
}

fn promote(args: &[String], root: &Path, id: &str, json: bool) -> (u8, String) {
    let (lock, rec) = match held(root, id) {
        Ok(x) => x,
        Err(e) => return (1, format!("sy import promote: {e}")),
    };
    let Some(cache) = flag(args, "--cache")
        .map(PathBuf::from)
        .or_else(sy_source::Context::default_cache)
    else {
        return (
            2,
            "sy import promote: no cache folder; pass --cache <dir>".to_owned(),
        );
    };
    let cx = sy_source::Context::new(root, cache);
    let all_batches = holding::batches(&rec.sort, root);
    let n: usize = match flag(args, "--batch").map(str::parse) {
        Some(Ok(n)) => n,
        None => 1,
        Some(Err(_)) => return (2, "sy import promote: --batch takes a number".to_owned()),
    };
    let Some(b) = all_batches.iter().find(|b| b.n == n) else {
        return (1, format!("sy import promote: there is no batch {n}"));
    };
    let hold_back = all(args, "--hold");
    let yes = all(args, "--yes");
    let mut picks = Vec::new();
    let mut lines = vec![format!("Batch {:02}: {}", b.n, b.title)];
    let mut waiting = Vec::new();
    for (item, g) in holding::preview(root, &cx, &lock, id, &b.items) {
        let placed = b.items.iter().find(|p| p.item == item);
        let place = placed.map(|p| p.place.clone()).unwrap_or_default();
        if hold_back.contains(&item) {
            lines.push(format!("  held back by you: {item}"));
            continue;
        }
        if let Some(h) = placed.and_then(|p| p.held.as_deref()) {
            lines.push(format!("  held back: {item}: {h}"));
            continue;
        }
        match g {
            Err(e) => lines.push(format!("  held back: {item}: {e}")),
            Ok(g) if !g.blocked.is_empty() => lines.push(format!(
                "  stopped at the gate: {item}: {}",
                g.blocked.join(" ")
            )),
            Ok(g) => {
                let consent: Vec<String> = g
                    .tools
                    .iter()
                    .filter(|t| yes.contains(&t.id))
                    .map(|t| t.id.clone())
                    .collect();
                for t in g.tools.iter().filter(|t| !yes.contains(&t.id)) {
                    waiting.push(format!(
                        "--yes {} ({} {} in {item})",
                        t.id,
                        t.kind.word(),
                        t.name
                    ));
                }
                lines.push(format!(
                    "  {item} → {place}  {}",
                    sy_source::adopt::short_hash(&g.hash)
                ));
                picks.push(Pick {
                    item,
                    place,
                    hash: g.hash,
                    consent,
                });
            }
        }
    }
    let digest = holding::digest(&picks);
    let Some(confirm) = flag(args, "--confirm") else {
        for w in &waiting {
            lines.push(format!("  needs {w}"));
        }
        lines.push(format!(
            "{} item{} to promote. To save the proposal: --confirm {digest}",
            picks.len(),
            if picks.len() == 1 { "" } else { "s" }
        ));
        return (0, lines.join("\n"));
    };
    if confirm != digest {
        return (
            1,
            format!(
                "sy import promote: the batch changed since you saw it ({confirm} then, {digest} now). Look again."
            ),
        );
    }
    let today = now().get(..10).unwrap_or_default().to_owned();
    let title = format!("Promote batch {}: {} from {id}", b.n, b.title);
    match holding::promote(root, &cx, &lock, id, &title, &picks, &today) {
        Ok(p) => save(
            "import",
            root,
            args,
            &p.proposal,
            "Promoted from the holding area through the adopt gate (L6.9).",
            json,
        ),
        Err(e) => (1, format!("sy import promote: {e}")),
    }
}
