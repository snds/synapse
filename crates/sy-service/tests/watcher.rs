//! The live parser on a real file system (Stage L L3.1): the watcher's batches, re-reading only
//! what changed. These use the system's file events, so they fail inside a sandbox that blocks
//! them; run them outside it.

use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sy_index::Index;
use sy_model::layout::Layout;
use sy_service::parser::{Parser, Update};
use sy_service::{Service, watch};

const LAYOUT: &str =
    r#"{"name": "t", "layout": [{"match": "**/*.md", "type": "note"}], "exclude": []}"#;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A git workspace (so `.gitignore` counts) with an ignored build folder.
fn workspace() -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(ws.path().join(".git")).unwrap();
    write(ws.path(), ".gitignore", "build/\n");
    write(ws.path(), "a/one.md", "# One\n");
    write(ws.path(), "a/two.md", "# Two\n");
    write(ws.path(), "a/x/.gitkeep", "");
    ws
}

fn start(root: &Path, timing: watch::Timing) -> (Arc<Mutex<Index>>, Service, Receiver<Update>) {
    let mut ix = Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let ix = Arc::new(Mutex::new(ix));
    let (tx, rx) = channel();
    let service = Service::start_parser(ix.clone(), timing, Parser::default(), move |u| {
        let u = u.expect("the index updates");
        eprintln!(
            "batch: {} paths, full {}, {} read, {} moved",
            u.change.paths.len(),
            u.change.full,
            u.change.report.parsed,
            u.delta.moved.len()
        );
        let _ = tx.send(u);
    })
    .unwrap();
    // Let the watcher settle, and drop anything the set-up itself stirred.
    std::thread::sleep(Duration::from_millis(400));
    while rx.try_recv().is_ok() {}
    (ix, service, rx)
}

/// Updates until `done` holds for the ones seen so far, or gives up.
fn until(rx: &Receiver<Update>, done: impl Fn(&[Update]) -> bool) -> Vec<Update> {
    let start = Instant::now();
    let mut seen = Vec::new();
    while start.elapsed() < Duration::from_secs(10) {
        if let Ok(u) = rx.recv_timeout(Duration::from_millis(100)) {
            seen.push(u);
            if done(&seen) {
                return seen;
            }
        }
    }
    panic!("never caught up; saw {seen:#?}");
}

#[test]
fn a_moved_folder_is_seen_as_moves_within_one_parse() {
    let ws = workspace();
    let (ix, _service, rx) = start(ws.path(), watch::Timing::default());
    std::fs::rename(ws.path().join("a"), ws.path().join("b")).unwrap();
    let seen = until(&rx, |s| s.iter().any(|u| u.delta.moved.len() == 3));
    let u = seen.iter().find(|u| u.delta.moved.len() == 3).unwrap();
    assert!(!u.change.full, "a folder move doesn't walk everything");
    assert!(u.delta.added.is_empty() && u.delta.removed.is_empty());
    // A moved file is parsed again at its new path: its links and its type depend on where it is.
    assert_eq!(u.change.report.parsed, 3);
    let ix = ix.lock().unwrap();
    assert!(ix.contains("b/one.md").unwrap() && !ix.contains("a/one.md").unwrap());
}

#[test]
fn a_checkout_is_one_batch_while_git_holds_its_lock() {
    let ws = workspace();
    let timing = watch::Timing {
        settle: Duration::from_secs(8),
        ..watch::Timing::default()
    };
    let (ix, _service, rx) = start(ws.path(), timing);
    let lock = ws.path().join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    // Longer than a batch's usual longest run, with quiet gaps longer than its quiet spell.
    for i in 0..6 {
        write(ws.path(), &format!("co/{i}.md"), "# x\n");
        std::thread::sleep(Duration::from_millis(300));
    }
    assert!(
        rx.try_recv().is_err(),
        "nothing is applied while git writes"
    );
    std::fs::remove_file(&lock).unwrap();
    let seen = until(&rx, |s| {
        s.iter()
            .flat_map(|u| &u.delta.added)
            .filter(|f| f.path.starts_with("co/"))
            .count()
            == 6
    });
    assert_eq!(seen.len(), 1, "one checkout, one batch: {seen:#?}");
    assert_eq!(
        ix.lock()
            .unwrap()
            .paths()
            .unwrap()
            .iter()
            .filter(|p| p.starts_with("co/"))
            .count(),
        6
    );
}

#[test]
fn ignored_churn_and_editor_saves_never_walk_everything() {
    let ws = workspace();
    let (_ix, _service, rx) = start(ws.path(), watch::Timing::default());
    // A build writing hundreds of ignored files.
    for i in 0..300 {
        write(ws.path(), &format!("build/out/{i}.md"), "# built\n");
    }
    // An editor's atomic save: a temporary file renamed over the original.
    write(ws.path(), "a/.one.md.swp", "# One, saved\n");
    std::fs::rename(ws.path().join("a/.one.md.swp"), ws.path().join("a/one.md")).unwrap();
    let seen = until(&rx, |s| {
        s.iter()
            .any(|u| u.delta.changed.contains(&"a/one.md".to_owned()))
    });
    for u in &seen {
        assert!(!u.change.full, "no full walk: {u:#?}");
        assert!(u.delta.added.is_empty() && u.delta.removed.is_empty());
    }
    assert_eq!(
        seen.iter().map(|u| u.change.report.parsed).sum::<usize>(),
        1,
        "only the saved file is read"
    );
}

#[test]
fn idle_means_no_work() {
    let ws = workspace();
    let (_ix, _service, rx) = start(ws.path(), watch::Timing::default());
    assert!(rx.recv_timeout(Duration::from_millis(1500)).is_err());
}
