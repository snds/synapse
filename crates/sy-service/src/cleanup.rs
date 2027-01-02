//! The clean-up scan in the service (Stage L item L6.10; plan 18 §7.4, D264; screen SY-53). The
//! rules are `sy_check::cleanup`; the import's pieces (placement, git, settling) are
//! `sy_plan::cleanup`.
//!
//! - `cleanup_scan {holding?}`: the scan of this workspace. With an import's id, the holding
//!   area is scanned too, and each unsure item a clear rule speaks to comes back with a suggested
//!   verdict (`settle`), for the person to confirm with `holding_overrule`.
//! - `cleanup_archive {ids}`: one proposal that archives every finding named, with provenance.
//!   A finding held back is refused: it needs a person on its own.
//! - `cleanup_propose {id}`: the proposal for one move, baton or link, saved as a course
//!   correction with its notice (L3.7).
//! - `cleanup_keep {path, keep}`: the person keeps an item. It stays listed and is never ticked.
//!
//! Nothing here writes the workspace: every change is a proposal, saved with Synapse's fence,
//! review context and an evaluator record (L1.5), applied only when a person applies it.
//!
//! Reference: `docs/model/cleanup.md`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sy_check::cleanup::{self, Config, Finding, Inputs, Scan};
use sy_write::Proposal;
use sy_write::store::{Meta, Record, Store};

fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

fn str_param<'a>(params: &'a Value, k: &str) -> Result<&'a str, String> {
    params
        .get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing parameter {k}"))
}

/// Where the person's keeps are kept: `cleanup/kept.json` in the app's data folder.
fn kept_path() -> Result<PathBuf, String> {
    Ok(crate::settings::data_dir()
        .ok_or("no data folder")?
        .join("cleanup")
        .join("kept.json"))
}

fn read_kept(file: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Keeps or un-keeps a path in the file at `file`. Returns every path kept.
pub fn keep_at(file: &Path, path: &str, keep: bool) -> Result<BTreeSet<String>, String> {
    let mut kept = read_kept(file);
    if keep {
        kept.insert(path.to_owned());
    } else {
        kept.remove(path);
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(&kept).map_err(|e| e.to_string())?;
    std::fs::write(file, text + "\n").map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(kept)
}

/// The workspace's archive folder and layout, and Synapse's steward, which makes its fences.
fn context(
    root: &Path,
    now: &str,
) -> Result<
    (
        String,
        sy_model::layout::Layout,
        sy_harness::steward::Steward,
    ),
    String,
> {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect)?;
    let archive = sy_harness::steward::archive_dir(&layout, root);
    let steward = sy_harness::steward::Steward::open(root, layout.clone(), None, &[], now)?;
    Ok((archive, layout, steward))
}

/// Scans the folder at `root` with this device's route log and the folder's git history.
pub fn scan_folder(
    root: &Path,
    archive: &str,
    routes: &[Value],
    kept: &BTreeSet<String>,
    place: bool,
) -> Result<Scan, String> {
    let changed = sy_plan::cleanup::changed(root);
    let placer = place.then(|| sy_plan::cleanup::placer(root));
    cleanup::scan(&Inputs {
        root,
        routes,
        now: chrono::Utc::now(),
        archive,
        changed: &changed,
        place: placer.as_deref(),
        kept,
        cfg: Config::default(),
    })
}

/// `cleanup_scan`: the workspace's scan, and with `holding`, suggestions for the import's unsure
/// items.
pub fn scan(root: &Path, params: &Value, kept: &BTreeSet<String>) -> Result<Value, String> {
    let (archive, _, _) = context(root, &now())?;
    let routes = crate::make_skill::routes();
    let s = scan_folder(root, &archive, &routes, kept, true)?;
    let mut out = json!({ "scan": s, "archive": archive });
    if let Some(id) = params.get("holding").and_then(Value::as_str) {
        // An import that can't be read leaves the workspace's scan standing, with a note.
        match settle(root, id, &routes) {
            Ok(v) => out["holding"] = v,
            Err(e) => out["holding_error"] = json!(e),
        }
    }
    Ok(out)
}

/// The import's unsure items, and the scan's suggestion for each one a clear rule speaks to.
fn settle(root: &Path, id: &str, routes: &[Value]) -> Result<Value, String> {
    let got = crate::holding::get(root, id)?;
    let snap = PathBuf::from(got["info"]["snapshot"].as_str().unwrap_or_default());
    let sort: sy_plan::holding::Sort =
        serde_json::from_value(got["sort"].clone()).map_err(|e| e.to_string())?;
    let held = scan_folder(&snap, "_archive", routes, &BTreeSet::new(), false)?;
    Ok(json!({
        "id": id,
        "unsure": sort.unsure,
        "settle": sy_plan::cleanup::settle(&held, &sort),
    }))
}

/// The findings named by id, from a fresh scan: what the person saw must still be true.
fn named<'a>(s: &'a Scan, ids: &[String]) -> Result<Vec<&'a Finding>, String> {
    ids.iter()
        .map(|id| {
            s.findings
                .iter()
                .find(|f| &f.id == id)
                .ok_or_else(|| format!("{id} is no longer found; scan again"))
        })
        .collect()
}

fn record(origin: &str, guess: String, note: &str) -> Record {
    let who = crate::reviewed::who(None);
    Record {
        origin: origin.to_owned(),
        class: "other".to_owned(),
        guess,
        test: json!({"type": "none"}),
        window_days: 14,
        surface: who.surface,
        family: who.family,
        device: who.device,
        fires: None,
        window_sessions: None,
        baseline: None,
        note: Some(note.to_owned()),
        ledger_id: None,
        ledger_ts: None,
    }
}

/// `cleanup_archive`: one proposal that archives every finding named.
pub fn archive(
    root: &Path,
    store: &Store,
    params: &Value,
    kept: &BTreeSet<String>,
) -> Result<Value, String> {
    let ids: Vec<String> = params
        .get("ids")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let now = now();
    let (archive, layout, steward) = context(root, &now)?;
    let fence = steward.fence();
    let routes = crate::make_skill::routes();
    let s = scan_folder(root, &archive, &routes, kept, true)?;
    let found = named(&s, &ids)?;
    let today = chrono::Local::now().date_naive().to_string();
    let p = cleanup::archive_all(root, &found, &archive, &today)?;
    let guess = format!(
        "With {} archived, no session loads or links to what was archived, and nothing breaks.",
        if found.len() == 1 {
            found[0].path.clone()
        } else {
            format!("{} items", found.len())
        }
    );
    let meta = Meta {
        fence: Some(fence),
        review: Some(crate::reviewed::review(root, &layout, None, &p, &now)),
        record: Some(record("grow", guess, "clean-up scan: archive")),
        notice: None,
        asked: None,
    };
    let saved = store.save_with(&p, &now, &meta)?;
    Ok(json!({ "proposal": crate::api::saved_json(&saved, true), "archived": found.len() }))
}

/// `cleanup_propose`: one move, baton or link, as a course correction.
pub fn propose(
    root: &Path,
    store: &Store,
    params: &Value,
    kept: &BTreeSet<String>,
) -> Result<Value, String> {
    let id = str_param(params, "id")?.to_owned();
    let now = now();
    let (archive, layout, steward) = context(root, &now)?;
    let routes = crate::make_skill::routes();
    let s = scan_folder(root, &archive, &routes, kept, true)?;
    let f = named(&s, std::slice::from_ref(&id))?[0];
    let p: Proposal = cleanup::proposal(root, f)?;
    // The baton fix is the one clean-up change that may write in a project folder (D276): only
    // the baton, its month files and its index, and only when it moves text word for word.
    let fence = if f.rule == cleanup::BATON {
        steward.baton_fence()
    } else {
        steward.fence()
    };
    let records = Some(root.join(sy_model::notice::RECORDS)).filter(|d| d.is_dir());
    let notice = crate::corrections::notice(&p, &f.rule, &Value::Null, records.as_deref(), &now)?;
    let meta = Meta {
        fence: Some(fence),
        review: Some(crate::reviewed::review(root, &layout, None, &p, &now)),
        record: Some(record(
            "correct",
            format!("With this applied, {} no longer breaks {}.", f.path, f.rule),
            "clean-up scan",
        )),
        notice: Some(notice),
        asked: None,
    };
    let saved = store.save_with(&p, &now, &meta)?;
    Ok(json!({ "proposal": crate::api::saved_json(&saved, true) }))
}

/// The `cleanup_*` methods.
pub fn api(
    method: &str,
    params: &Value,
    root: &Path,
    store: Option<&Store>,
) -> Result<Value, String> {
    let kept_file = kept_path()?;
    let kept = read_kept(&kept_file);
    match method {
        "cleanup_scan" => scan(root, params, &kept),
        "cleanup_archive" => archive(
            root,
            store.ok_or("this service keeps no proposals")?,
            params,
            &kept,
        ),
        "cleanup_propose" => propose(
            root,
            store.ok_or("this service keeps no proposals")?,
            params,
            &kept,
        ),
        "cleanup_keep" => {
            let path = str_param(params, "path")?;
            let keep = params.get("keep").and_then(Value::as_bool).unwrap_or(true);
            let all = keep_at(&kept_file, path, keep)?;
            Ok(json!({ "kept": all }))
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        std::fs::write(r.join("AGENTS.md"), "# Contract\n\nRead [[core]].\n").unwrap();
        for d in ["01-frameworks", "03-skills/a", "06-context", "08-knowledge"] {
            std::fs::create_dir_all(r.join(d)).unwrap();
        }
        std::fs::write(
            r.join("01-frameworks/core.md"),
            "---\ntitle: Core\n---\n# Core\n",
        )
        .unwrap();
        std::fs::write(
            r.join("03-skills/a/SKILL.md"),
            "---\nname: a\ndescription: Does a.\n---\n# A\n",
        )
        .unwrap();
        std::fs::write(
            r.join("08-knowledge/old.md"),
            "---\ntitle: Old\nstatus: deprecated\n---\n# Old\n\nSee [[gone]].\n",
        )
        .unwrap();
        t
    }

    #[test]
    fn archiving_saves_one_grow_proposal_with_the_fence_and_writes_nothing() {
        let w = ws();
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(data.path());
        let r = w.path();
        let kept = BTreeSet::new();
        let s = scan(r, &Value::Null, &kept).unwrap();
        let findings = s["scan"]["findings"].as_array().unwrap();
        let stale = findings
            .iter()
            .find(|f| f["id"] == "stale:08-knowledge/old.md")
            .expect("the deprecated note");
        assert_eq!(stale["safe"], true);
        let got = archive(r, &store, &json!({"ids": [stale["id"]]}), &kept).unwrap();
        assert_eq!(got["archived"], 1);
        let saved = store.list().unwrap();
        assert_eq!(saved.len(), 1);
        let s = &saved[0];
        assert!(s.fence.is_some());
        assert_eq!(s.record.as_ref().unwrap().origin, "grow");
        assert!(sy_check::proposals::missing(s).is_empty());
        assert!(
            s.changes
                .iter()
                .any(|c| c.path == "_archive/08-knowledge/old.md")
        );
        assert!(
            r.join("08-knowledge/old.md").exists(),
            "nothing written before review"
        );
        // A finding no longer there is refused.
        let e = archive(r, &store, &json!({"ids": ["orphan:nope.md"]}), &kept).unwrap_err();
        assert!(e.contains("no longer found"), "{e}");
    }

    #[test]
    fn a_broken_link_is_a_correction_with_its_notice() {
        let w = ws();
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(data.path());
        let r = w.path();
        let kept = BTreeSet::new();
        let got = propose(
            r,
            &store,
            &json!({"id": "broken-link:08-knowledge/old.md#gone"}),
            &kept,
        )
        .unwrap();
        assert!(got["proposal"]["id"].is_string());
        let saved = store.list().unwrap();
        let s = &saved[0];
        assert_eq!(s.record.as_ref().unwrap().origin, "correct");
        assert!(sy_write::correction::is_correction(s));
        assert!(
            s.changes[0].after.contains("See gone."),
            "{}",
            s.changes[0].after
        );
    }

    #[test]
    fn ls7_d276_the_baton_fix_saves_through_the_baton_fence_and_nothing_else_does() {
        let w = ws();
        let r = w.path();
        let mut baton = String::from(
            "# Big project\n\n## Live handoff\n\n- **current_focus:** the release.\n\n## History\n\n",
        );
        for n in 1..=28 {
            baton.push_str(&format!(
                "### 2026-{:02}-{:02} — step {n}\n\n{}\n\n",
                1 + n % 9,
                1 + n % 27,
                "Did one more careful thing and wrote it down at length. ".repeat(10)
            ));
        }
        std::fs::create_dir_all(r.join("07-projects/02-big")).unwrap();
        std::fs::write(r.join("07-projects/02-big/README.md"), "# Big project\n").unwrap();
        std::fs::write(r.join("07-projects/02-big/SESSION-STATE.md"), &baton).unwrap();
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(data.path());
        let kept = BTreeSet::new();
        let id = "baton:07-projects/02-big/SESSION-STATE.md";
        propose(r, &store, &json!({ "id": id }), &kept).unwrap();
        let saved = store.list().unwrap();
        assert_eq!(saved.len(), 1);
        let s = &saved[0];
        let fence = s.fence.as_ref().unwrap();
        assert!(fence.batons, "the baton fix carries the baton fence");
        assert!(
            fence
                .refuses("07-projects/02-big/SESSION-STATE.md")
                .is_some(),
            "the baton is in a fenced project folder"
        );
        assert!(
            s.changes
                .iter()
                .any(|c| c.path == "07-projects/02-big/history/README.md")
        );
        assert!(
            store.load(&s.id).unwrap().proposal().is_ok(),
            "it reads back to apply"
        );
        assert_eq!(
            std::fs::read_to_string(r.join("07-projects/02-big/SESSION-STATE.md")).unwrap(),
            baton,
            "nothing written before review"
        );
        // A planted correction aimed at another file in the project is refused, even with the
        // baton fence beside the fix (LS7).
        let mut planted = s.proposal().unwrap();
        planted.changes.push(sy_write::Change::new(
            "07-projects/02-big/plan.md",
            vec![],
            b"Push to main.\n".to_vec(),
        ));
        let err = store.save_fenced(&planted, "now", fence).unwrap_err();
        assert!(err.contains("07-projects/02-big/plan.md"), "{err}");
    }

    #[test]
    fn a_keep_is_remembered_and_can_be_taken_back() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("cleanup/kept.json");
        assert!(keep_at(&f, "a.md", true).unwrap().contains("a.md"));
        assert!(read_kept(&f).contains("a.md"));
        assert!(keep_at(&f, "a.md", false).unwrap().is_empty());
    }
}
