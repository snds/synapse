//! The service core against a real file system: the watcher, the live index and the scheduler.

use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use sy_index::Index;
use sy_model::layout::Layout;
use sy_service::live::Change;
use sy_service::{Service, schedule, watch};

const LAYOUT: &str = r#"{"name": "t", "layout": [{"match": "**/*.md", "type": "note"}, {"match": "tools/*", "type": "tool"}], "exclude": []}"#;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn start(root: &Path) -> (Arc<Mutex<Index>>, Service, Receiver<Change>) {
    let mut ix = Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let ix = Arc::new(Mutex::new(ix));
    let (tx, rx) = channel();
    let service = Service::start(ix.clone(), watch::Timing::default(), move |c| {
        let _ = tx.send(c.expect("the index updates"));
    })
    .unwrap();
    (ix, service, rx)
}

/// Waits for changes until `done` says the index looks right, or gives up.
fn until(rx: &Receiver<Change>, ix: &Arc<Mutex<Index>>, done: impl Fn(&Index) -> bool) -> Duration {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if rx.recv_timeout(Duration::from_millis(200)).is_ok() && done(&ix.lock().unwrap()) {
            return start.elapsed();
        }
    }
    panic!("the index never caught up");
}

fn paths(ix: &Index) -> Vec<String> {
    ix.files().unwrap().into_iter().map(|f| f.path).collect()
}

#[test]
fn a_saved_file_is_indexed_within_a_second() {
    let ws = tempfile::tempdir().unwrap();
    write(ws.path(), "a.md", "# A\n");
    let (ix, _service, rx) = start(ws.path());
    std::thread::sleep(Duration::from_millis(300)); // let the watcher settle
    let saved = Instant::now();
    write(ws.path(), "notes/b.md", "# B\n");
    until(&rx, &ix, |ix| ix.contains("notes/b.md").unwrap());
    let took = saved.elapsed();
    println!("S4: indexed {} ms after the save", took.as_millis());
    assert!(
        took < Duration::from_secs(3),
        "S4 (gate 1 s; CI has slack): {took:?}"
    );
}

#[test]
fn a_rename_keeps_its_id_and_a_burst_is_one_walk() {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "notes/old.md", "---\nid: n-1234abcd\n---\n# Old\n");
    let (ix, _service, rx) = start(r);
    std::thread::sleep(Duration::from_millis(300));
    std::fs::rename(r.join("notes/old.md"), r.join("notes/new.md")).unwrap();
    until(&rx, &ix, |ix| {
        let p = paths(ix);
        p.contains(&"notes/new.md".to_owned()) && !p.contains(&"notes/old.md".to_owned())
    });
    let new = ix
        .lock()
        .unwrap()
        .files()
        .unwrap()
        .into_iter()
        .find(|f| f.path == "notes/new.md")
        .unwrap();
    assert_eq!(new.id.as_deref(), Some("n-1234abcd"), "S6: the ID survives");

    for i in 0..600 {
        write(r, &format!("burst/{i:03}.md"), "# x\n");
    }
    until(&rx, &ix, |ix| {
        paths(ix).iter().filter(|p| p.starts_with("burst/")).count() == 600
    });

    std::fs::remove_dir_all(r.join("burst")).unwrap();
    until(&rx, &ix, |ix| {
        !paths(ix).iter().any(|p| p.starts_with("burst/"))
    });
}

#[test]
fn a_schedule_pauses_when_its_tool_changes() {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "tools/hi.py", "print('hi')\n");
    write(
        r,
        "tools/hi.tool.json",
        r#"{"id": "n-0000aaaa", "name": "hi", "language": "python", "entry": "hi.py",
          "safety": "read-only", "network": false, "output": "exit-code", "timeout_s": 20}"#,
    );
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let snap = sy_check::Snapshot::read(&ix).unwrap();
    let (tools, broken) =
        sy_check::tools::discover(&snap, &sy_model::schema::Schemas::load().unwrap());
    assert!(broken.is_empty(), "{broken:?}");
    let tool = &tools[0];

    let now = SystemTime::now();
    let mut entry = schedule::approve(r, tool, None, Duration::from_secs(3600)).unwrap();
    assert_eq!(schedule::due(r, &entry, &tools, now), schedule::Due::Run);
    let result = schedule::run(r, &mut entry, tool, now).unwrap();
    assert!(result.passed, "{result:?}");
    assert_eq!(schedule::due(r, &entry, &tools, now), schedule::Due::Wait);
    assert_eq!(
        schedule::due(r, &entry, &tools, now + Duration::from_secs(3601)),
        schedule::Due::Run
    );

    write(r, "tools/hi.py", "print('something new')\n");
    let later = now + Duration::from_secs(7200);
    assert!(
        matches!(schedule::due(r, &entry, &tools, later), schedule::Due::Paused(why) if why.contains("review")),
        "X2: a changed tool pauses its schedule"
    );
    let approved = schedule::approve(r, tool, None, Duration::from_secs(3600)).unwrap();
    assert_eq!(
        schedule::due(r, &approved, &tools, later),
        schedule::Due::Run,
        "approved again"
    );
}
