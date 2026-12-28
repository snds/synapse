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
    let began = Instant::now();
    let service = Service::start(ix.clone(), watch::Timing::default(), move |c| {
        let c = c.expect("the index updates");
        eprintln!(
            "[{:>6} ms] batch: {} paths, full walk {}, {} read in {} ms",
            began.elapsed().as_millis(),
            c.paths.len(),
            c.full,
            c.report.parsed,
            c.report.millis
        );
        let _ = tx.send(c);
    })
    .unwrap();
    (ix, service, rx)
}

/// Waits for changes until `done` says the index looks right, or gives up.
/// Waits for changes until `done` says the index looks right, or gives up. The index lock is taken
/// with a deadline too, so a stuck update fails the test instead of hanging it.
fn until(rx: &Receiver<Change>, ix: &Arc<Mutex<Index>>, done: impl Fn(&Index) -> bool) -> Duration {
    let start = Instant::now();
    let limit = Duration::from_secs(10);
    while start.elapsed() < limit {
        if rx.recv_timeout(Duration::from_millis(200)).is_err() {
            continue;
        }
        let guard = loop {
            match ix.try_lock() {
                Ok(g) => break g,
                Err(_) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(20)),
                Err(_) => {
                    panic!("the index lock is still held after {limit:?}: an update is stuck")
                }
            }
        };
        if done(&guard) {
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

#[test]
fn a_run_that_reaches_the_network_is_not_scheduled_here() {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "tools/ask.py", "print('asks a model')\n");
    write(
        r,
        "tools/ask.tool.json",
        r#"{"id": "n-0000bbbb", "name": "ask", "language": "python", "entry": "ask.py",
          "safety": "read-only", "network": true, "output": "exit-code", "timeout_s": 20,
          "run": {"offline": {"args": [], "network": false}}}"#,
    );
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let snap = sy_check::Snapshot::read(&ix).unwrap();
    let (tools, broken) =
        sy_check::tools::discover(&snap, &sy_model::schema::Schemas::load().unwrap());
    assert!(broken.is_empty(), "{broken:?}");
    let tool = &tools[0];
    let why = schedule::approve(r, tool, None, Duration::from_secs(3600)).unwrap_err();
    assert!(why.contains("Automations"), "{why}");
    let entry = schedule::approve(r, tool, Some("offline"), Duration::from_secs(3600)).unwrap();
    assert_eq!(
        schedule::due(r, &entry, &tools, SystemTime::now()),
        schedule::Due::Run
    );
}

#[test]
fn the_local_api_answers_only_after_hello_and_pushes_events() {
    use sy_service::api::Shared;
    use sy_service::server::{self, Client};

    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    write(ws.path(), "a.md", "# A\n");
    let mut ix = Index::open_in_memory(ws.path(), Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let shared = Arc::new(Shared::new(Arc::new(Mutex::new(ix))));
    let path = server::socket_path(data.path());
    let api = server::start(shared, &path).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            mode(path.parent().unwrap()),
            0o700,
            "only you can open the folder"
        );
        assert_eq!(mode(&path), 0o600, "or the socket");
    }

    let mut client = Client::connect(&path, "test").unwrap();
    let overview = client.call("overview", serde_json::Value::Null).unwrap();
    assert_eq!(overview["coverage"]["files"], 1, "{overview}");
    let route = client
        .call("route", serde_json::json!({"request": "anything"}))
        .unwrap();
    assert!(route.get("load_set").is_some(), "{route}");
    assert!(client.call("frobnicate", serde_json::Value::Null).is_err());

    // A second client subscribes; an event reaches it.
    let (tx, rx) = channel();
    let listener = Client::connect(&path, "events").unwrap();
    std::thread::spawn(move || {
        let _ = listener.events(|kind, data| {
            let _ = tx.send((kind.to_owned(), data.clone()));
        });
    });
    // Wait for the subscription to land before pushing.
    let start = Instant::now();
    loop {
        api.broadcast("status", serde_json::json!({"words": "No issues"}));
        if let Ok((kind, data)) = rx.recv_timeout(Duration::from_millis(100)) {
            assert_eq!(
                (kind.as_str(), data["words"].as_str()),
                ("status", Some("No issues"))
            );
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "no event arrived");
    }

    // Raw: a request before hello is refused.
    #[cfg(unix)]
    {
        use std::io::{BufRead, BufReader, Write};
        let mut raw = std::os::unix::net::UnixStream::connect(&path).unwrap();
        writeln!(raw, r#"{{"jsonrpc":"2.0","id":1,"method":"overview"}}"#).unwrap();
        let mut line = String::new();
        BufReader::new(raw.try_clone().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert!(line.contains("say hello first"), "{line}");
    }
}

#[test]
fn automatic_fixes_are_drafted_on_request_once() {
    // F22: draft_fixes drafts every automatic fix not already waiting, as one proposal; asked
    // again, it drafts nothing more. Nothing is written until the proposal is accepted.
    use sy_service::api::{Session, Shared, handle_line};
    use sy_write::store::Store;

    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let r = ws.path();
    let broken = "---\ndraft: yes\n---\n# Note\n";
    write(r, "notes/a.md", broken);
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), Store::at(data.path()));
    let mut session = Session::default();
    let mut call = |line: &str| -> serde_json::Value {
        serde_json::from_str(&handle_line(&shared, &mut session, line).unwrap()).unwrap()
    };
    call(r#"{"jsonrpc":"2.0","id":0,"method":"hello","params":{"api":1}}"#);
    let first = call(r#"{"jsonrpc":"2.0","id":1,"method":"draft_fixes"}"#);
    let drafted = &first["result"];
    assert_eq!(drafted["fixed"], 1, "{first}");
    assert_eq!(drafted["proposal"]["files"][0], "notes/a.md");
    assert_eq!(
        std::fs::read_to_string(r.join("notes/a.md")).unwrap(),
        broken,
        "nothing written yet"
    );
    let again = call(r#"{"jsonrpc":"2.0","id":2,"method":"draft_fixes"}"#);
    assert!(
        again["result"]["proposal"].is_null(),
        "not drafted twice while it waits: {again}"
    );
    let other = call(
        r#"{"jsonrpc":"2.0","id":3,"method":"draft_fixes","params":{"checks":["skills.spec"]}}"#,
    );
    assert!(
        other["result"]["proposal"].is_null(),
        "only the checks asked for: {other}"
    );
}

#[test]
fn conformance_drafts_fixes_and_never_fights() {
    use std::collections::BTreeSet;
    use sy_service::api::{Session, Shared, handle_line};
    use sy_service::conform::after_check;
    use sy_write::store::Store;

    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let r = ws.path();
    let broken = "---\ndraft: yes\n---\n# Note\n";
    write(r, "notes/a.md", broken);
    // Past the writer's quiet period, however fresh the file.
    let settle = || {
        let then = SystemTime::now() - Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(r.join("notes/a.md"))
            .unwrap()
            .set_modified(then)
            .unwrap();
    };
    settle();
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), Store::at(data.path()));
    let changed: BTreeSet<String> = ["notes/a.md".to_owned()].into();
    let check = |shared: &Shared| {
        let mut ix = shared.index.lock().unwrap();
        ix.update_paths(&["notes/a.md"]).unwrap();
        sy_check::run(&ix).unwrap()
    };
    let mut session = Session::default();
    let mut call = |line: String| -> serde_json::Value {
        serde_json::from_str(&handle_line(&shared, &mut session, &line).unwrap()).unwrap()
    };
    call(r#"{"jsonrpc":"2.0","id":0,"method":"hello","params":{"api":1}}"#.into());

    // A changed file with a mechanical fix: one proposal, announced.
    let events = after_check(&shared, &check(&shared), &changed, "t0").events;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].0, "proposal");
    let id = events[0].1["id"].as_str().unwrap().to_owned();
    assert!(
        after_check(&shared, &check(&shared), &changed, "t1")
            .events
            .is_empty(),
        "not drafted twice while it waits"
    );

    let shown = call(format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"proposal","params":{{"id":"{id}"}}}}"#
    ));
    assert!(
        shown["result"]["diff"]
            .as_str()
            .unwrap()
            .contains("+draft: \"yes\""),
        "{shown}"
    );
    let applied = call(format!(
        r#"{{"jsonrpc":"2.0","id":2,"method":"apply","params":{{"id":"{id}"}}}}"#
    ));
    assert_eq!(applied["result"]["state"], "applied", "{applied}");
    assert!(
        std::fs::read_to_string(r.join("notes/a.md"))
            .unwrap()
            .contains("draft: \"yes\"")
    );
    let undone = call(r#"{"jsonrpc":"2.0","id":3,"method":"undo"}"#.into());
    assert_eq!(undone["result"]["state"], "undone", "{undone}");
    assert_eq!(
        std::fs::read_to_string(r.join("notes/a.md")).unwrap(),
        broken
    );

    // A plugin undoes the fix: once may be chance, twice is a fight. (Your own undo above
    // doesn't count.)
    let fight = |round: u32| -> Vec<(&'static str, serde_json::Value)> {
        settle();
        let events = after_check(&shared, &check(&shared), &changed, "t").events;
        let Some((_, p)) = events.iter().find(|(k, _)| *k == "proposal") else {
            return events;
        };
        let id = p["id"].as_str().unwrap().to_owned();
        let line = format!(
            r#"{{"jsonrpc":"2.0","id":{round},"method":"apply","params":{{"id":"{id}"}}}}"#
        );
        let a: serde_json::Value = serde_json::from_str(
            &handle_line(
                &shared,
                &mut Session {
                    greeted: true,
                    subscribed: false,
                    ..Session::default()
                },
                &line,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(a["result"]["state"], "applied", "{a}");
        std::fs::write(r.join("notes/a.md"), broken).unwrap(); // the plugin changes it back
        events
    };
    fight(10);
    fight(11);
    settle();
    let events = after_check(&shared, &check(&shared), &changed, "t").events;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(
        events[0].0, "contested",
        "set aside, and nothing drafted for it"
    );
    assert!(
        shared
            .conformance
            .lock()
            .unwrap()
            .contested
            .contains("notes/a.md")
    );

    // Released, it's fixed again.
    let released = call(
        r#"{"jsonrpc":"2.0","id":20,"method":"release","params":{"path":"notes/a.md"}}"#.into(),
    );
    assert_eq!(released["result"], true);
    let events = after_check(&shared, &check(&shared), &changed, "t").events;
    assert!(events.iter().any(|(k, _)| *k == "proposal"), "{events:?}");
}

#[test]
fn a_baton_fixes_itself_once_still_and_can_be_undone() {
    use std::collections::BTreeSet;
    use sy_service::api::{Session, Shared, handle_line};
    use sy_service::conform::{SETTLE, after_check};
    use sy_write::store::Store;

    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let r = ws.path();
    let baton_path = "07-projects/x/SESSION-STATE.md";
    // A baton over 12 KB: a short Live handoff and eight long history entries.
    let mut text = "# SESSION-STATE — X\n\n## Current state\n\n### Live handoff\n\n- **Next action**: keep going\n- **Blocked on**: nothing\n\n## Session history\n\n".to_owned();
    for d in (1..=8).rev() {
        text.push_str(&format!(
            "### 2026-09-{d:02} — entry {d}\n\n{}\n\n",
            format!("word{d} ").repeat(400)
        ));
    }
    write(r, baton_path, &text);
    let age = |secs: u64| {
        std::fs::File::options()
            .write(true)
            .open(r.join(baton_path))
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(secs))
            .unwrap();
    };
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), Store::at(data.path()));
    let changed: BTreeSet<String> = [baton_path.to_owned()].into();
    let check = |shared: &Shared| {
        let mut ix = shared.index.lock().unwrap();
        ix.update_paths(&[baton_path]).unwrap();
        sy_check::run(&ix).unwrap()
    };

    // Just written: an agent may still be at it, so it waits, and is asked about once.
    let after = after_check(&shared, &check(&shared), &changed, "t0");
    assert!(after.events.is_empty(), "{:?}", after.events);
    assert_eq!(after.settle, vec![baton_path.to_owned()]);
    assert!(
        after_check(&shared, &check(&shared), &changed, "t1")
            .settle
            .is_empty(),
        "already waiting"
    );
    assert_eq!(
        std::fs::read_to_string(r.join(baton_path)).unwrap(),
        text,
        "nothing written yet"
    );

    // Still for longer than SETTLE: the fix is written by itself, with nothing lost.
    sy_service::conform::settled(&shared, baton_path);
    age(SETTLE.as_secs() + 5);
    let after = after_check(&shared, &check(&shared), &changed, "t2");
    assert_eq!(after.events.len(), 1, "{:?}", after.events);
    assert_eq!(after.events[0].0, "applied");
    assert_eq!(after.events[0].1["state"], "applied");
    let baton = std::fs::read_to_string(r.join(baton_path)).unwrap();
    assert!(baton.len() < text.len());
    assert!(
        baton.contains("- **Next action**: keep going"),
        "standing fields stay"
    );
    assert!(
        baton.contains("history/README.md"),
        "the baton points to the index"
    );
    let month = std::fs::read_to_string(r.join("07-projects/x/history/2026-09.md")).unwrap();
    assert!(month.contains("### 2026-09-03 — entry 3") && month.contains("../SESSION-STATE.md"));
    let index = std::fs::read_to_string(r.join("07-projects/x/history/README.md")).unwrap();
    assert!(
        index.contains("[2026-09](2026-09.md) — 3 entries"),
        "{index}"
    );
    for d in 1..=8 {
        assert!(
            baton.contains(&format!("word{d} ")) || month.contains(&format!("word{d} ")),
            "entry {d} is somewhere"
        );
    }

    // Kept as an applied proposal: undo puts the baton back and removes the files it made.
    let mut session = Session::default();
    let mut call = |line: &str| -> serde_json::Value {
        serde_json::from_str(&handle_line(&shared, &mut session, line).unwrap()).unwrap()
    };
    call(r#"{"jsonrpc":"2.0","id":0,"method":"hello","params":{"api":1}}"#);
    let undone = call(r#"{"jsonrpc":"2.0","id":1,"method":"undo"}"#);
    assert_eq!(undone["result"]["state"], "undone", "{undone}");
    assert_eq!(std::fs::read_to_string(r.join(baton_path)).unwrap(), text);
    assert!(!r.join("07-projects/x/history/2026-09.md").exists());
    assert!(!r.join("07-projects/x/history/README.md").exists());
}

#[test]
fn a_tool_runs_from_health_in_the_background() {
    use sy_service::api::{Session, Shared, handle_line};

    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(
        r,
        "tools/fail.py",
        "import sys\nprint('report line')\nprint('boom: 2 checks failed', file=sys.stderr)\nsys.exit(1)\n",
    );
    write(
        r,
        "tools/fail.tool.json",
        r#"{"id": "n-aaaaaaa1", "name": "fail", "language": "python", "entry": "fail.py", "safety": "read-only", "network": false, "implements": ["tokens.budget"], "run": {"check": ["--check"], "fix": {"args": [], "safety": "writes-workspace"}}, "output": "text-report", "timeout_s": 30}"#,
    );
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let shared = Shared::new(Arc::new(Mutex::new(ix)));
    let heard = Arc::new(Mutex::new(Vec::<serde_json::Value>::new()));
    let h2 = heard.clone();
    shared.runs.on_done(move |kind, data| {
        assert_eq!(kind, "tool");
        h2.lock().unwrap().push(data);
    });
    let mut session = Session::default();
    let mut call = |line: &str| -> serde_json::Value {
        serde_json::from_str(&handle_line(&shared, &mut session, line).unwrap()).unwrap()
    };
    call(r#"{"jsonrpc":"2.0","id":0,"method":"hello","params":{"api":1}}"#);

    let tools = call(r#"{"jsonrpc":"2.0","id":1,"method":"tools"}"#);
    let fail = tools["result"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "fail")
        .unwrap()
        .clone();
    let runs: Vec<&str> = fail["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(runs, ["check", "fix"], "{fail}");

    // A run that writes needs the app to have asked.
    let refused = call(
        r#"{"jsonrpc":"2.0","id":2,"method":"tool_run","params":{"tool":"fail","run":"fix"}}"#,
    );
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("asks before"),
        "{refused}"
    );

    // A read-only run answers at once, running; its end is announced, with its failure as issues.
    let started = call(
        r#"{"jsonrpc":"2.0","id":3,"method":"tool_run","params":{"tool":"fail","run":"check"}}"#,
    );
    assert_eq!(started["result"]["state"], "running", "{started}");
    let t0 = Instant::now();
    while heard.lock().unwrap().is_empty() {
        assert!(
            t0.elapsed() < Duration::from_secs(20),
            "the run never ended"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let done = heard.lock().unwrap()[0].clone();
    assert_eq!(done["state"], "done");
    assert_eq!(done["passed"], false);
    assert_eq!(done["exit_code"], 1);
    assert!(done["stdout"].as_str().unwrap().contains("report line"));
    assert_eq!(done["issues"][0]["check"], "tokens.budget");
    assert!(
        done["issues"][0]["summary"]
            .as_str()
            .unwrap()
            .contains("boom: 2 checks failed"),
        "{done}"
    );

    let jobs = call(r#"{"jsonrpc":"2.0","id":4,"method":"tool_jobs"}"#);
    assert_eq!(jobs["result"][0]["state"], "done");
    let overview = call(r#"{"jsonrpc":"2.0","id":5,"method":"overview"}"#);
    assert!(
        overview["result"]["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["summary"].as_str().unwrap_or("").contains("boom")),
        "the run's issue joins Health's list"
    );
}

#[test]
fn locked_means_locked() {
    use std::collections::BTreeSet;
    use sy_service::api::{RpcError, Session, Shared, handle_line};
    use sy_service::conform::after_check;
    use sy_service::lock::{Lock, UncheckedKey};
    use sy_write::store::Store;

    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "notes/a.md", "---\ndraft: yes\n---\n# A private note\n");
    let then = SystemTime::now() - Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(r.join("notes/a.md"))
        .unwrap()
        .set_modified(then)
        .unwrap();
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let key = UncheckedKey(sy_write::keys::generate());
    let store = Store::sealed(data.path(), &key.0.to_public().to_string()).unwrap();
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), store).with_lock(Lock::new(
        Some(Box::new(key)),
        sy_service::lock::IDLE_DEFAULT,
        Instant::now(),
    ));
    let mut s = Session::default();
    let mut call = |method: &str, params: &str| -> serde_json::Value {
        let line = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
        serde_json::from_str(&handle_line(&shared, &mut s, &line).unwrap()).unwrap()
    };
    call("hello", r#"{"api":1}"#);

    // Locked from the start: only the lock and the status words answer.
    assert_eq!(call("overview", "null")["error"]["code"], RpcError::LOCKED);
    assert!(call("status", "null")["result"].is_object());
    assert_eq!(call("lock_state", "null")["result"]["locked"], true);

    // Unlocked: a fix is drafted, and its text is sealed on disk.
    assert_eq!(call("unlock", "null")["result"]["locked"], false);
    assert!(call("overview", "null")["result"].is_object());
    let report = {
        let ix = shared.index.lock().unwrap();
        sy_check::run(&ix).unwrap()
    };
    let changed: BTreeSet<String> = ["notes/a.md".to_owned()].into();
    let events = after_check(&shared, &report, &changed, "t").events;
    let id = events[0].1["id"].as_str().unwrap().to_owned();
    let on_disk = std::fs::read_to_string(data.path().join(format!("{id}.json"))).unwrap();
    assert!(
        !on_disk.contains("private note"),
        "the text is sealed: {on_disk}"
    );
    let shown = call("proposal", &format!(r#"{{"id":"{id}"}}"#));
    assert!(
        shown["result"]["diff"]
            .as_str()
            .unwrap()
            .contains("+draft: \"yes\""),
        "{shown}"
    );

    // Locked again: the text and the details are out of reach.
    call("lock", "null");
    assert_eq!(
        call("proposal", &format!(r#"{{"id":"{id}"}}"#))["error"]["code"],
        RpcError::LOCKED
    );
    assert!(
        shared
            .event_data("change", serde_json::json!({"paths": ["notes/a.md"]}))
            .is_null()
    );
    assert!(
        !shared
            .event_data("lock", serde_json::json!({"locked": true}))
            .is_null()
    );

    // Unlocked: it applies.
    call("unlock", "null");
    assert_eq!(
        call("apply", &format!(r#"{{"id":"{id}"}}"#))["result"]["state"],
        "applied"
    );
    assert!(
        std::fs::read_to_string(r.join("notes/a.md"))
            .unwrap()
            .contains("draft: \"yes\"")
    );
}

#[test]
fn the_library_opens_saves_and_merges() {
    use serde_json::{Value, json};
    use sy_service::api::{RpcError, Session, Shared, handle_line};
    use sy_service::lock::{Lock, UncheckedKey};

    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "notes/a.md", "---\r\ntitle: A\r\n---\r\none\r\ntwo\r\n");
    write(r, "notes/b.md", "See [[a]].\n");
    // Older than the quiet period, as a file nobody is typing in.
    let then = SystemTime::now() - Duration::from_secs(60);
    for f in ["notes/a.md", "notes/b.md"] {
        std::fs::File::options()
            .write(true)
            .open(r.join(f))
            .unwrap()
            .set_modified(then)
            .unwrap();
    }
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let key = UncheckedKey(sy_write::keys::generate());
    let data = tempfile::tempdir().unwrap();
    let store = sy_write::store::Store::at(data.path());
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), store).with_lock(Lock::new(
        Some(Box::new(key)),
        sy_service::lock::IDLE_DEFAULT,
        Instant::now(),
    ));
    let mut s = Session::default();
    let mut call = |method: &str, params: Value| -> Value {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        serde_json::from_str(&handle_line(&shared, &mut s, &line.to_string()).unwrap()).unwrap()
    };
    call("hello", json!({"api": 1}));
    assert_eq!(
        call("file", json!({"path": "notes/a.md"}))["error"]["code"],
        RpcError::LOCKED,
        "locked: no file content"
    );
    call("unlock", Value::Null);

    let files = call("files", Value::Null)["result"].clone();
    assert!(
        files
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "notes/a.md")
    );
    let opened = call("file", json!({"path": "notes/a.md"}))["result"].clone();
    let file = &opened["file"];
    assert_eq!(file["ending"], "\r\n");
    let (text, base) = (
        file["text"].as_str().unwrap().to_owned(),
        file["hash"].as_str().unwrap().to_owned(),
    );
    assert_eq!(
        call("backlinks", json!({"path": "notes/a.md"}))["result"][0]["source"],
        "notes/b.md"
    );
    // Renaming it is a proposal that takes the link along; nothing is written until it's applied.
    let moved = call("rename", json!({"path": "notes/a.md", "to": "notes/c.md"}))["result"].clone();
    assert_eq!(
        (&moved["links"], &moved["files"]),
        (&json!(1), &json!(1)),
        "{moved}"
    );
    assert_eq!(moved["proposal"]["removes"], json!(["notes/a.md"]));
    let taken = call("rename", json!({"path": "notes/a.md", "to": "notes/b.md"}));
    assert_eq!(taken["error"]["message"], "There's already a notes/b.md.");
    // An issue nobody has can't be decided.
    for m in ["issue_question", "issue_decide"] {
        let none = call(
            m,
            json!({"id": "links.resolve:none.md", "choice": "remove"}),
        );
        assert_eq!(
            none["error"]["message"], "no open issue links.resolve:none.md",
            "{none}"
        );
    }
    // Today's note, from the built-in template: a proposal until it's applied.
    let note = call("scaffold", json!({"kind": "daily"}))["result"].clone();
    assert_eq!(note["proposal"]["files"], json!([note["path"]]), "{note}");
    let bad = call("scaffold", json!({"kind": "project", "title": ""}));
    assert_eq!(bad["error"]["message"], "name: Give the project a name.");

    // The editor guard answers with nothing waiting, and says so for an editor it doesn't know.
    let guard = call("editors", Value::Null)["result"].clone();
    assert_eq!(
        (&guard["changes"], &guard["allow"]),
        (&json!([]), &json!([]))
    );
    let none = call("editor_revert", json!({"editor": "Someone"}));
    assert_eq!(none["error"]["message"], "nothing from Someone is waiting");

    // Unchanged: nothing is written.
    let same = call(
        "save",
        json!({"path": "notes/a.md", "base": base, "text": text}),
    );
    assert_eq!(same["result"]["outcome"], "unchanged", "{same}");

    let values = call("frontmatter", json!({"text": text}))["result"].clone();
    assert_eq!(values["values"]["title"], "A");
    // A frontmatter field through the form, then a save. The second save follows at once: the
    // file's latest change was this editor's own save, so there's no quiet period to wait out.
    let edited = call(
        "frontmatter",
        json!({"text": text, "key": "title", "value": "A: new", "ending": "\r\n"}),
    )["result"]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let saved = call(
        "save",
        json!({"path": "notes/a.md", "base": base, "text": edited}),
    );
    assert_eq!(saved["result"]["outcome"], "written", "{saved}");
    let base2 = saved["result"]["hash"].as_str().unwrap().to_owned();
    let again = edited.replace("two", "TWO");
    let saved = call(
        "save",
        json!({"path": "notes/a.md", "base": base2, "text": again}),
    );
    assert_eq!(saved["result"]["outcome"], "written", "{saved}");
    assert_eq!(
        std::fs::read(r.join("notes/a.md")).unwrap(),
        b"---\r\ntitle: \"A: new\"\r\n---\r\none\r\nTWO\r\n"
    );

    // Changed on disk meanwhile: nothing written, and a merge comes back.
    let base3 = saved["result"]["hash"].as_str().unwrap().to_owned();
    std::fs::write(r.join("notes/a.md"), format!("{again}three\r\n")).unwrap();
    let mine = again.replace("one", "ONE");
    let moved = call(
        "save",
        json!({"path": "notes/a.md", "base": base3, "base_text": again, "text": mine}),
    );
    assert_eq!(moved["result"]["outcome"], "moved", "{moved}");
    let chunks = moved["result"]["merge"]["chunks"].as_array().unwrap();
    assert!(chunks.iter().all(|c| c["kind"] == "same"), "{moved}");
    assert!(
        std::fs::read_to_string(r.join("notes/a.md"))
            .unwrap()
            .contains("one\r\n"),
        "not overwritten"
    );
}

/// S3's engine half: every editor edge case opens and saves back with no byte changed, and the
/// file that isn't UTF-8 opens read-only.
#[test]
fn s3_the_edge_cases_round_trip() {
    use serde_json::{Value, json};
    use sy_service::api::{Session, Shared, handle_line};

    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spikes/editor-roundtrip/fixtures");
    let mut ix = Index::open_in_memory(&fixtures, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let shared = Shared::new(Arc::new(Mutex::new(ix)));
    let mut s = Session::default();
    let mut call = |method: &str, params: Value| -> Value {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        serde_json::from_str(&handle_line(&shared, &mut s, &line.to_string()).unwrap()).unwrap()
    };
    call("hello", json!({"api": 1}));
    let (mut same, mut readonly) = (0, 0);
    for entry in std::fs::read_dir(&fixtures).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        let before = std::fs::read(fixtures.join(&name)).unwrap();
        let opened = call("file", json!({"path": name}))["result"].clone();
        if opened["readonly"].is_string() {
            readonly += 1;
            continue;
        }
        let f = &opened["file"];
        let saved = call(
            "save",
            json!({"path": name, "base": f["hash"], "text": f["text"]}),
        );
        assert_eq!(saved["result"]["outcome"], "unchanged", "{name}: {saved}");
        assert_eq!(
            std::fs::read(fixtures.join(&name)).unwrap(),
            before,
            "{name}"
        );
        same += 1;
    }
    assert_eq!(
        (same, readonly),
        (14, 1),
        "14 round trip, the invalid one is read-only"
    );
}

/// S5, fact consistency (metric 14): after an impact review is applied through the API, no slot or
/// view disagrees with its home.
#[test]
fn s5_an_applied_review_leaves_no_drift() {
    use serde_json::{Value, json};
    use sy_service::api::{Session, Shared, handle_line};
    use sy_write::store::Store;

    const FACTS_LAYOUT: &str = r#"{"name": "t", "layout": [
        {"match": "brand/*.json", "type": "data"},
        {"match": "07-projects/*/README.md", "type": "project"},
        {"match": "**/SESSION-STATE.md", "type": "project", "subtype": "baton"},
        {"match": "**/*.md", "type": "note"}], "exclude": []}"#;
    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(
        r,
        "brand/brand.json",
        "{\"id\": \"n-22222222\", \"name\": \"Quokka\"}\n",
    );
    write(
        r,
        "07-projects/26-quokka/README.md",
        "---\nid: n-33333333\ntype: project\ntitle: Quokka\nstatus: active\n---\n# Quokka\n",
    );
    write(
        r,
        "07-projects/26-quokka/SESSION-STATE.md",
        "# Quokka\n\n### Live handoff\n\n- **Next action**: ship the router.\n",
    );
    write(
        r,
        "views.json",
        r#"{"views": [{"id": "projects-active", "source": {"type": "project", "where": {"status": "active"}}, "sort": ["title"], "template": "- **{title}:** {baton.next_action}"}]}"#,
    );
    write(
        r,
        "notes/overview.md",
        concat!(
            "The app is <!-- sy:fact n-22222222.name -->Quokka<!-- /sy:fact -->.\n",
            "Next: <!-- sy:fact n-33333333.next_action -->ship the router.<!-- /sy:fact -->\n\n",
            "<!-- sy:view projects-active -->\n- **Quokka:** ship the router.\n<!-- /sy:view -->\n",
        ),
    );
    let then = SystemTime::now() - Duration::from_secs(60);
    for f in [
        "brand/brand.json",
        "07-projects/26-quokka/README.md",
        "07-projects/26-quokka/SESSION-STATE.md",
        "notes/overview.md",
    ] {
        std::fs::File::options()
            .write(true)
            .open(r.join(f))
            .unwrap()
            .set_modified(then)
            .unwrap();
    }
    let mut ix = Index::open_in_memory(r, Layout::from_json(FACTS_LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let store = Store::at(data.path());
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), store);
    let mut s = Session::default();
    let mut call = |method: &str, params: Value| -> Value {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        serde_json::from_str(&handle_line(&shared, &mut s, &line.to_string()).unwrap()).unwrap()
    };
    call("hello", json!({"api": 1}));
    let drift = |shared: &Shared| -> Vec<String> {
        let mut ix = shared.index.lock().unwrap();
        ix.refresh().unwrap();
        sy_check::run(&ix)
            .unwrap()
            .issues
            .into_iter()
            .filter(|i| i.check == "facts.drift" || i.check == "facts.view-current")
            .map(|i| i.summary)
            .collect()
    };
    assert!(
        drift(&shared).is_empty(),
        "consistent before: {:?}",
        drift(&shared)
    );

    for (fact, value) in [
        ("n-22222222.name", "Wombat"),
        ("n-33333333.next_action", "ship the editor."),
    ] {
        let review = call("impact", json!({"fact": fact}))["result"].clone();
        assert!(review["proposal"].is_null(), "a review alone saves nothing");
        let saved = call("impact", json!({"fact": fact, "value": value}))["result"].clone();
        let id = saved["proposal"]["id"]
            .as_str()
            .unwrap_or_else(|| panic!("{saved}"))
            .to_owned();
        let applied = call("apply", json!({"id": id}));
        assert_eq!(applied["result"]["state"], "applied", "{applied}");
        let left = drift(&shared);
        assert!(left.is_empty(), "{fact}: {left:?}");
        // The next review starts from files older than the quiet period, as if time passed.
        for entry in [
            "brand/brand.json",
            "07-projects/26-quokka/SESSION-STATE.md",
            "notes/overview.md",
        ] {
            std::fs::File::options()
                .write(true)
                .open(r.join(entry))
                .unwrap()
                .set_modified(then)
                .unwrap();
        }
    }
    let overview = std::fs::read_to_string(r.join("notes/overview.md")).unwrap();
    assert!(
        overview.contains("-->Wombat<") && overview.contains("- **Quokka:** ship the editor."),
        "{overview}"
    );
}

/// The graph over a real workspace, when SY_LIVE_ROOT names one: counts and time only.
#[test]
#[ignore = "needs SY_LIVE_ROOT"]
fn live_graph_size() {
    let Ok(root) = std::env::var("SY_LIVE_ROOT") else {
        return;
    };
    let layout = Layout::from_json(sy_service::settings::DEFAULT_LAYOUT).unwrap();
    let mut ix = Index::open_in_memory(Path::new(&root), layout).unwrap();
    ix.refresh().unwrap();
    let t = Instant::now();
    let g = sy_service::views::graph(&ix, &[]).unwrap();
    let mut kinds = std::collections::BTreeMap::<&str, usize>::new();
    for e in &g.edges {
        *kinds.entry(e.kind.as_str()).or_default() += 1;
    }
    eprintln!(
        "graph: {} nodes, {} edges, {} unresolved, {} ms; kinds {kinds:?}",
        g.nodes.len(),
        g.edges.len(),
        g.unresolved,
        t.elapsed().as_millis()
    );
    // For timing the app's layout on real data; the file stays on this machine.
    if let Ok(out) = std::env::var("SY_GRAPH_OUT") {
        std::fs::write(out, serde_json::to_string(&g).unwrap()).unwrap();
    }
}

/// Import into this workspace (Stage 3 item 11, D99): the plan, one proposal applied whole, and
/// undo putting every byte back.
#[test]
fn a_merge_is_one_proposal_applied_whole_and_undone_whole() {
    use sy_service::api::{Session, Shared, handle_line};
    use sy_service::merges::Merges;
    use sy_write::store::Store;
    let ws = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let (r, o) = (ws.path(), other.path());
    write(r, "AGENTS.md", "# Mine\n");
    write(
        r,
        "03-skills/research/SKILL.md",
        "---\nname: research\ndescription: Mine.\ntriggers: [study plan]\n---\n# Mine\n",
    );
    write(
        o,
        "skills/research/SKILL.md",
        "---\nname: research\ndescription: Theirs.\ntriggers: [research plan]\n---\n# Theirs\n",
    );
    write(o, "knowledge/a.md", "# A\n\nSee [b](b.md).\n");
    write(o, "knowledge/b.md", "# B\n");
    write(o, "notes/idea.md", "# Idea\n");
    // A flat wsx workspace: skills, context and knowledge.
    write(o, "context/profile.md", "# Them\n");
    // Older than the writer's quiet period, so the union may edit it.
    std::fs::File::options()
        .write(true)
        .open(r.join("03-skills/research/SKILL.md"))
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(60))
        .unwrap();
    let before = std::fs::read(r.join("03-skills/research/SKILL.md")).unwrap();
    let layout = Layout::from_json(sy_service::settings::DEFAULT_LAYOUT).unwrap();
    let mut ix = Index::open_in_memory(r, layout).unwrap();
    ix.refresh().unwrap();
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), Store::at(data.path()))
        .with_merges(Merges::new(data.path().join("merges")));
    let mut session = Session::default();
    let mut call = |line: String| -> serde_json::Value {
        serde_json::from_str(&handle_line(&shared, &mut session, &line).unwrap()).unwrap()
    };
    call(r#"{"jsonrpc":"2.0","id":0,"method":"hello","params":{"api":1}}"#.into());

    let refused = call(
        // Built as JSON, so a Windows path's backslashes are escaped.
        serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "merge_plan",
            "params": {"source": r.join("03-skills")}
        })
        .to_string(),
    );
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("isn't this workspace"),
        "{refused}"
    );
    let planned = call(
        serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "merge_plan",
            "params": {"source": o}
        })
        .to_string(),
    );
    let id = planned["result"]["id"].as_str().unwrap().to_owned();
    let items = planned["result"]["plan"]["items"].as_array().unwrap();
    let action = |from: &str| {
        items.iter().find(|i| i["from"] == from).unwrap()["action"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(action("skills/research/SKILL.md"), "union");
    assert_eq!(action("knowledge/a.md"), "add");

    let applied = call(format!(
        r#"{{"jsonrpc":"2.0","id":3,"method":"merge_apply","params":{{"id":"{id}"}}}}"#
    ));
    assert_eq!(applied["result"]["state"], "applied", "{applied}");
    let pid = applied["result"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        std::fs::read_to_string(r.join("08-knowledge/a.md")).unwrap(),
        "# A\n\nSee [b](b.md).\n"
    );
    let skill = std::fs::read_to_string(r.join("03-skills/research/SKILL.md")).unwrap();
    assert!(
        skill.contains("research plan") && skill.contains("# Mine"),
        "{skill}"
    );
    let notes = r.join(format!(
        "07-projects/{}/notes/notes/idea.md",
        sy_plan::merge::slug(&o.file_name().unwrap().to_string_lossy())
    ));
    assert!(notes.is_file(), "loose notes become a project");

    let undone = call(format!(
        r#"{{"jsonrpc":"2.0","id":4,"method":"undo","params":{{"id":"{pid}"}}}}"#
    ));
    assert_eq!(undone["result"]["state"], "undone", "{undone}");
    assert_eq!(
        std::fs::read(r.join("03-skills/research/SKILL.md")).unwrap(),
        before
    );
    assert!(
        !r.join("08-knowledge/a.md").exists() && !notes.exists(),
        "added files go"
    );
    assert!(o.join("knowledge/a.md").exists(), "the source is only read");
}

#[test]
fn a_fix_that_goes_stale_gives_way_to_a_fresh_one() {
    // Found by the scripted S2 run: you type in a note while its fix waits, the fix no longer
    // applies, and it used to stay waiting and stop any new fix for that note.
    use std::collections::BTreeSet;
    use sy_service::api::Shared;
    use sy_service::conform::after_check;
    use sy_write::store::{State, Store};

    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "notes/a.md", "---\ndraft: yes\n---\n# Note\n");
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), Store::at(data.path()));
    let changed: BTreeSet<String> = ["notes/a.md".to_owned()].into();
    let check = |shared: &Shared| {
        let mut ix = shared.index.lock().unwrap();
        ix.update_paths(&["notes/a.md"]).unwrap();
        sy_check::run(&ix).unwrap()
    };

    let first = after_check(&shared, &check(&shared), &changed, "t0").events;
    assert_eq!(first.len(), 1, "{first:?}");
    let old = first[0].1["id"].as_str().unwrap().to_owned();

    // Typing lands while the fix waits: the note still needs the fix, but not that one.
    write(
        r,
        "notes/a.md",
        "---\ndraft: yes\n---\n# Note\n\nTyped while the fix waited.\n",
    );
    let events = after_check(&shared, &check(&shared), &changed, "t1").events;
    let kinds: Vec<&str> = events.iter().map(|(k, _)| *k).collect();
    assert_eq!(kinds, ["superseded", "proposal"], "{events:?}");
    assert_eq!(events[0].1["id"], old.as_str());
    let store = shared.store.as_ref().unwrap();
    assert_eq!(store.load(&old).unwrap().state, State::Superseded);
    let fresh = store.load(events[1].1["id"].as_str().unwrap()).unwrap();
    assert_eq!(fresh.state, State::Proposed);
    let p = fresh.proposal().unwrap();
    let after = String::from_utf8_lossy(&p.changes[0].after).into_owned();
    assert!(
        after.contains("draft: \"yes\"") && after.contains("Typed while the fix waited."),
        "{after}"
    );

    // Nothing moved: the fresh fix keeps waiting, and nothing is drafted twice.
    assert!(
        after_check(&shared, &check(&shared), &changed, "t2")
            .events
            .is_empty()
    );
}

/// The editor guard through the API: a plugin's rewrite is reverted and undone, then allowed, with
/// the answer committed to the rules file.
#[test]
fn an_editors_change_is_reverted_undone_and_allowed() {
    use serde_json::{Value, json};
    use sy_service::api::{Session, Shared, handle_line};
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(r)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    git(&["init", "-q", "-b", "main"]);
    for (k, v) in [
        ("user.email", "t@example.com"),
        ("user.name", "T"),
        ("commit.gpgsign", "false"),
    ] {
        git(&["config", k, v]);
    }
    let rules = "02-shared-references/tool-owned-paths.json";
    write(
        r,
        rules,
        "{\n  \"rules\": [\n    {\"tool\": \"Copilot\", \"globs\": [\"copilot/**\"]}\n  ]\n}\n",
    );
    write(r, "copilot/a.md", "one\n");
    git(&["add", "-A"]);
    git(&["commit", "-qm", "first"]);
    write(r, "copilot/a.md", "two\n");
    let still = || {
        let then = SystemTime::now() - Duration::from_secs(60);
        for f in [rules, "copilot/a.md"] {
            std::fs::File::options()
                .write(true)
                .open(r.join(f))
                .unwrap()
                .set_modified(then)
                .unwrap();
        }
    };
    still();
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let data = tempfile::tempdir().unwrap();
    let store = sy_write::store::Store::at(&data.path().join("p.proposals"));
    let shared = Shared::with_store(Arc::new(Mutex::new(ix)), store);
    let look = || {
        let now = chrono::Local::now().fixed_offset();
        shared.editors.lock().unwrap().look(r, &[], now).len()
    };
    let mut s = Session::default();
    let mut call = |method: &str, params: Value| -> Value {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        serde_json::from_str(&handle_line(&shared, &mut s, &line.to_string()).unwrap()).unwrap()
    };
    call("hello", json!({"api": 1}));
    assert_eq!(look(), 1);
    let diff = call("editor_diff", json!({"editor": "Copilot"}));
    assert!(
        diff["result"]["diff"].as_str().unwrap().contains("+two"),
        "{diff}"
    );

    let back = call("editor_revert", json!({"editor": "Copilot"}))["result"].clone();
    assert_eq!(back["files"], 1, "{back}");
    assert_eq!(
        std::fs::read_to_string(r.join("copilot/a.md")).unwrap(),
        "one\n"
    );
    assert_eq!(look(), 0);
    call("undo", json!({"id": back["undo"]}));
    assert_eq!(
        std::fs::read_to_string(r.join("copilot/a.md")).unwrap(),
        "two\n"
    );
    assert_eq!(look(), 1);

    still();
    let yes = call(
        "editor_allow",
        json!({"editor": "Copilot", "always": true, "scope": "folder"}),
    );
    assert!(yes["result"]["commit"].is_string(), "{yes}");
    assert_eq!(
        git(&["status", "--porcelain"]),
        " M copilot/a.md\n",
        "only the answer is committed"
    );
    assert_eq!(look(), 0);
    let now = call("editors", Value::Null)["result"].clone();
    assert_eq!(now["allow"][0]["paths"], json!(["copilot/**"]), "{now}");
    still();
    let end = call(
        "editor_allow_end",
        json!({"editor": "Copilot", "paths": ["copilot/**"]}),
    );
    assert!(end["error"].is_null(), "{end}");
    assert_eq!(look(), 1);
}
