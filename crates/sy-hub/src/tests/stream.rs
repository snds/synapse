//! L5.8: the event stream. Per-device order, every family (leases included), the local
//! subscription, typed gates, the persona walls (D15) before anything leaves, signed batches, and
//! §6.5's never-in-the-clear list (LS12's source side).

use std::path::Path;
use std::time::Duration;

use super::{git, repo, session};
use crate::lease::{self, LeaseMode, LeaseTarget};
use crate::registry::{self, Store};
use crate::stream::{
    self, ByRemotes, Closed, Filter, Gate, GateOutcome, InterimKey, SENDABLE, Sealed, Subscription,
};
use crate::{ledger, store};

const CANARY: &str = "CANARY-7f3a-never-leaves";

fn hub() -> (tempfile::TempDir, Store) {
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    (reg, store)
}

/// Personal unless a remote names the employer's org: the shape of `sy_access`'s classify.
fn by_org(urls: &[String]) -> Option<String> {
    if urls.iter().any(|u| u.contains("employer-org")) {
        Some("employer".to_owned())
    } else {
        Some(SENDABLE.to_owned())
    }
}

/// B trusts A's key, as pairing will (L5.13).
fn pair(a: &Store, b: &Store) {
    let (key, public) = lease::device_key(a).unwrap();
    lease::trust(b, &a.device().unwrap(), &key, &public).unwrap();
}

fn everything(dir: &Path) -> String {
    let mut s = String::new();
    for e in walkdir(dir) {
        if let Ok(b) = std::fs::read(&e) {
            s.push_str(&String::from_utf8_lossy(&b));
        }
    }
    s
}

fn walkdir(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walkdir(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

#[test]
fn events_are_numbered_per_device_in_order_with_their_family() {
    let (_d, clone) = repo();
    let (_r, store) = hub();
    let a = session(&store, &clone, "a");
    registry::claim(&store, &a, "paths", &["a.txt".to_owned()]).unwrap();
    lease::grant(
        &store,
        &a,
        &LeaseTarget::pattern("docs/**"),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap();
    lease::release_session(&store, &a).unwrap();
    registry::end(&store, &a).unwrap();

    let b = stream::since(&store, 0, 100).unwrap();
    assert_eq!(b.device, store.device().unwrap());
    let seqs: Vec<u64> = b.events.iter().map(|e| e.seq).collect();
    assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1), "{seqs:?}");
    assert_eq!(b.through, *seqs.last().unwrap());
    assert_eq!(stream::head(&store).unwrap(), b.through);
    let fam: Vec<(&str, &str)> = b
        .events
        .iter()
        .map(|e| (e.kind.as_str(), e.family.as_str()))
        .collect();
    assert!(fam.contains(&("begin", "session")), "{fam:?}");
    assert!(fam.contains(&("claim", "claim")), "{fam:?}");
    assert!(fam.contains(&("lease", "lease")), "{fam:?}");
    assert!(fam.contains(&("lease-released", "lease")), "{fam:?}");
    assert!(fam.contains(&("end", "session")), "{fam:?}");
    assert!(b.events.iter().all(|e| e.device == b.device));

    // Reading on from the cursor gives only what's new.
    let again = stream::since(&store, b.through, 100).unwrap();
    assert!(again.events.is_empty());
    assert_eq!(again.through, b.through);
}

#[test]
fn family_names_every_kind_and_new_kinds_fall_through() {
    for (k, f) in [
        ("begin", "session"),
        ("lost", "session"),
        ("paused", "claim"),
        ("cleared", "claim"),
        ("lease-contested", "lease"),
        ("lease-refused", "lease"),
        ("device-removed", "lease"),
        ("gate", "gate"),
        ("handoff", "handoff"),
        ("handoff-accepted", "handoff"),
        ("handoff-cancelled", "handoff"),
        ("handoff-lapsed", "handoff"),
        ("lease-passed", "handoff"),
        ("family", "handoff"),
        ("something-new", "other"),
    ] {
        assert_eq!(stream::family(k), f, "{k}");
    }
}

#[test]
fn a_reader_behind_the_trimmed_view_is_filled_from_the_ledger() {
    let (_d, clone) = repo();
    let (_r, store) = hub();
    let a = session(&store, &clone, "a");
    // Many entries at once (one ledger commit, not hundreds), then a change that trims the view.
    let c = rusqlite::Connection::open(store.db()).unwrap();
    for i in 0..(registry::LOG_MAX + 20) {
        c.execute(
            "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, 'r', 'claim', ?2, ?3)",
            rusqlite::params![
                registry::now() as i64,
                a,
                format!("{a} claimed paths: f{i}.txt")
            ],
        )
        .unwrap();
    }
    drop(c);
    ledger::flush(&store).unwrap();
    registry::claim(&store, &a, "paths", &["last.txt".to_owned()]).unwrap();
    assert_eq!(ledger::pending(&store).unwrap(), 0, "git writes the ledger");
    let c = rusqlite::Connection::open(store.db()).unwrap();
    let oldest: i64 = c
        .query_row("SELECT min(seq) FROM events", [], |r| r.get(0))
        .unwrap();
    assert!(oldest > 1, "the view was trimmed");
    drop(c);
    let mut all = vec![];
    let mut cursor = 0;
    loop {
        let b = stream::since(&store, cursor, stream::PAGE).unwrap();
        assert!(!b.missed);
        if b.events.is_empty() {
            break;
        }
        cursor = b.through;
        all.extend(b.events);
    }
    let seqs: Vec<u64> = all.iter().map(|e| e.seq).collect();
    assert_eq!(seqs, (1..=seqs.len() as u64).collect::<Vec<_>>());
    assert_eq!(seqs.len(), registry::LOG_MAX + 22);
}

#[test]
fn a_subscription_follows_new_events_from_any_writer_with_its_filter() {
    let (_d, clone) = repo();
    let (_r, store) = hub();
    let a = session(&store, &clone, "a");
    let mut sub = Subscription::from_now(
        &store,
        Filter {
            families: vec!["claim".to_owned()],
            ..Filter::default()
        },
    )
    .unwrap();
    assert!(sub.poll().unwrap().events.is_empty());

    // Another writer (another thread here; the CLI or a hook in life) changes the hub.
    let s2 = store.clone();
    let a2 = a.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        registry::pin(&s2, &a2, true).unwrap();
        registry::claim(&s2, &a2, "paths", &["b.txt".to_owned()]).unwrap();
    });
    let got = sub.wait(Duration::from_secs(10)).unwrap();
    t.join().unwrap();
    let mut events = got.events;
    if events.is_empty() {
        events = sub.wait(Duration::from_secs(5)).unwrap().events;
    }
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].kind, "claim");
    assert_eq!(sub.cursor(), stream::head(&store).unwrap());

    // Nothing new: waiting returns empty when the time is up.
    let none = sub.wait(Duration::from_millis(250)).unwrap();
    assert!(none.events.is_empty());

    // Replay from the start (the last-run view's replay, L4.4), for one session.
    let mut replay = Subscription::after(
        &store,
        0,
        Filter {
            session: Some(a.clone()),
            ..Filter::default()
        },
    );
    let kinds: Vec<String> = replay
        .poll()
        .unwrap()
        .events
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds, ["begin", "pin", "claim"]);
}

#[test]
fn a_gate_is_typed_and_reaches_the_stream_and_the_ledger() {
    let (_d, clone) = repo();
    let (_r, store) = hub();
    let id = session(&store, &clone, "cc-1234");
    let worktree = std::fs::canonicalize(&clone).unwrap();
    let seq = stream::record_gate(
        &store,
        &Gate {
            session: id.clone(),
            hook: "PreToolUse".to_owned(),
            tool: "Edit".to_owned(),
            outcome: GateOutcome::Block,
            gate: Some("paths.claimed".to_owned()),
            path: Some(format!("{}/docs/decisions.md", worktree.display())),
            ms: Some(12),
        },
    )
    .unwrap();
    let b = stream::since(&store, seq - 1, 10).unwrap();
    let e = &b.events[0];
    assert_eq!((e.kind.as_str(), e.family.as_str()), ("gate", "gate"));
    let d = e.data.as_ref().unwrap();
    assert_eq!(d["outcome"], "block");
    assert_eq!(d["gate"], "paths.claimed");
    assert_eq!(d["path"], "docs/decisions.md", "relative to the worktree");
    assert!(
        e.what
            .contains("PreToolUse Edit on docs/decisions.md: block"),
        "{}",
        e.what
    );
    let l = ledger::read(&store).unwrap();
    assert_eq!(l.last().unwrap().data.as_ref().unwrap()["tool"], "Edit");

    // A gate for an unknown session, or with free text where a name goes, is refused.
    let mut bad = Gate {
        session: "nobody".to_owned(),
        hook: "PreToolUse".to_owned(),
        tool: "Edit".to_owned(),
        outcome: GateOutcome::Allow,
        gate: None,
        path: None,
        ms: None,
    };
    assert!(stream::record_gate(&store, &bad).is_err());
    bad.session = id;
    bad.tool = "Bash rm -rf /".to_owned();
    assert!(stream::record_gate(&store, &bad).is_err());
}

#[test]
fn a_canary_in_a_hook_never_reaches_the_hub_the_ledger_or_a_batch() {
    let (_d, clone) = repo();
    let (r, store) = hub();
    let id = session(&store, &clone, "cc-5678");
    // Everything §6.5 never sends in the clear, planted in a hook's input.
    let input = serde_json::json!({
        "session_id": "5678",
        "hook_event_name": "PreToolUse",
        "tool_name": "Edit",
        "prompt": CANARY,
        "transcript_path": format!("/tmp/{CANARY}.jsonl"),
        "tool_input": {
            "file_path": "a.txt",
            "old_string": CANARY,
            "new_string": CANARY,
            "content": CANARY,
            "command": CANARY,
            "diff": CANARY,
        },
        "tool_response": { "output": CANARY },
    });
    let g = Gate::from_claude_hook(&input, GateOutcome::Allow, None).unwrap();
    assert_eq!(g.session, id);
    stream::record_gate(&store, &g).unwrap();

    let key = InterimKey::load(&store).unwrap();
    let personal = |_: &str| Some(SENDABLE.to_owned());
    let sealed = stream::outbound(&store, &personal, &key, 0, 100).unwrap();
    assert!(sealed.events.iter().any(|e| e.kind == "gate"));
    let wire = serde_json::to_string(&sealed).unwrap();
    assert!(!wire.contains(CANARY));
    assert!(!everything(r.path()).contains(CANARY), "hub folder");
    let log = std::process::Command::new("git")
        .arg(format!("--git-dir={}", ledger::dir(&store).display()))
        .args(["log", "--all", "-p"])
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&log.stdout).contains(CANARY));
}

#[test]
fn employer_walled_events_never_leave_the_machine() {
    let (d, clone) = repo();
    // A second checkout whose remotes name the employer: walled (D15).
    let work = d.path().join("work");
    git(
        d.path(),
        &[
            "clone",
            "-q",
            clone.to_str().unwrap(),
            work.to_str().unwrap(),
        ],
    );
    git(
        &work,
        &[
            "remote",
            "add",
            "upstream",
            "https://github.com/employer-org/secret-product.git",
        ],
    );
    let (_r, store) = hub();
    let mine = session(&store, &clone, "mine");
    let theirs = session(&store, &work, "theirs-work");
    registry::claim(&store, &mine, "paths", &["a.txt".to_owned()]).unwrap();
    registry::claim(&store, &theirs, "paths", &["roadmap.md".to_owned()]).unwrap();
    stream::record_gate(
        &store,
        &Gate {
            session: theirs.clone(),
            hook: "PreToolUse".to_owned(),
            tool: "Write".to_owned(),
            outcome: GateOutcome::Allow,
            gate: None,
            path: Some("roadmap.md".to_owned()),
            ms: None,
        },
    )
    .unwrap();
    let work_repo = store
        .read()
        .unwrap()
        .sessions
        .into_iter()
        .find(|s| s.id == theirs)
        .unwrap()
        .repo;

    // Locally, every repository is in the stream.
    let local = stream::since(&store, 0, 100).unwrap();
    assert!(local.events.iter().any(|e| e.repo == work_repo));

    let key = InterimKey::load(&store).unwrap();
    let walls = ByRemotes::new(by_org);
    let sealed = stream::outbound(&store, &walls, &key, 0, 100).unwrap();
    assert!(
        sealed
            .events
            .iter()
            .any(|e| e.session.as_deref() == Some(&mine))
    );
    assert_eq!(sealed.through, local.through, "the batch covers the range");
    let wire = serde_json::to_string(&sealed).unwrap();
    for walled in [theirs.as_str(), &work_repo, "roadmap.md", "employer-org"] {
        assert!(!wire.contains(walled), "{walled} left the machine");
    }

    // No policy, or a class that can't be told: nothing leaves.
    let closed = stream::outbound(&store, &Closed, &key, 0, 100).unwrap();
    assert!(closed.events.is_empty());
    let unknown = ByRemotes::new(|_: &[String]| None);
    assert!(
        stream::outbound(&store, &unknown, &key, 0, 100)
            .unwrap()
            .events
            .is_empty()
    );
    // Any walled class, not only `employer`, stays.
    let client = |_: &str| Some("client".to_owned());
    assert!(
        stream::outbound(&store, &client, &key, 0, 100)
            .unwrap()
            .events
            .is_empty()
    );
}

#[test]
fn a_signed_batch_is_accepted_only_by_a_paired_hub_in_order() {
    let (_d, clone) = repo();
    let (_ra, a) = hub();
    let (_rb, b) = hub();
    let s = session(&a, &clone, "s");
    registry::claim(&a, &s, "paths", &["a.txt".to_owned()]).unwrap();
    let key = InterimKey::load(&a).unwrap();
    let personal = |_: &str| Some(SENDABLE.to_owned());
    let first = stream::outbound(&a, &personal, &key, 0, 100).unwrap();
    assert_eq!(first.signature.alg, "ed25519");
    // Signed with the device key, named by device and fingerprint (L5.13).
    assert!(
        first
            .signature
            .key
            .starts_with(&format!("{}-", a.device().unwrap()))
    );
    assert!(!first.signature.key.ends_with("-interim"));

    // Not paired yet: refused.
    let e = stream::accept(&b, &first, 0).unwrap_err();
    assert!(e.contains("isn't trusted"), "{e}");
    pair(&a, &b);
    let got = stream::accept(&b, &first, 0).unwrap();
    assert_eq!(got.len(), first.events.len());

    // A replay, or a batch past a gap, is refused.
    let e = stream::accept(&b, &first, first.through).unwrap_err();
    assert!(e.contains("replay"), "{e}");
    registry::end(&a, &s).unwrap();
    let next = stream::outbound(&a, &personal, &key, first.through, 100).unwrap();
    let e = stream::accept(&b, &next, 0).unwrap_err();
    assert!(e.contains("gap"), "{e}");
    assert_eq!(
        stream::accept(&b, &next, first.through).unwrap()[0].kind,
        "end"
    );

    // Any change after signing breaks the signature.
    let mut forged: Sealed = first.clone();
    forged.events[0].what = format!("{} {CANARY}", forged.events[0].what);
    let e = stream::accept(&b, &forged, 0).unwrap_err();
    assert!(e.contains("signature"), "{e}");
    let mut dropped = first.clone();
    dropped.events.pop();
    assert!(stream::accept(&b, &dropped, 0).is_err());

    // A hub never accepts its own batch; a removed device's batches are refused.
    assert!(stream::accept(&a, &first, 0).is_err());
    lease::remove_device(&b, &a.device().unwrap()).unwrap();
    let e = stream::accept(&b, &first, 0).unwrap_err();
    assert!(e.contains("isn't trusted"), "{e}");
}

#[test]
fn a_hub_from_before_the_stream_steps_up_and_keeps_its_log() {
    let (_d, clone) = repo();
    let (_r, store) = hub();
    // A file an older Synapse left: every step before L5.8's, and one entry in its log.
    let mine = store::STEPS
        .iter()
        .position(|s| s.contains("ADD COLUMN data"))
        .unwrap();
    let c = rusqlite::Connection::open(store.db()).unwrap();
    for step in &store::STEPS[..mine] {
        c.execute_batch(step).unwrap();
    }
    c.execute_batch(&format!(
        "PRAGMA user_version = {mine};
         INSERT INTO meta (key, value) VALUES ('device', 'd-old');
         INSERT INTO events (at, repo, kind, session, what) VALUES (1, 'r', 'end', 'x', 'x ended');"
    ))
    .unwrap();
    drop(c);
    let a = session(&store, &clone, "a");
    let b = stream::since(&store, 0, 10).unwrap();
    let kinds: Vec<&str> = b.events.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["end", "begin"]);
    assert_eq!(b.events[0].data, None);
    assert_eq!(b.events[1].session.as_deref(), Some(a.as_str()));
}

#[test]
fn gate_runs_group_a_harnesss_events_by_run_newest_first() {
    use crate::stream::RunRef;
    let (_d, clone) = repo();
    let (_r, store) = hub();
    let id = session(&store, &clone, "cc-run1");
    let gate = |tool: &str, outcome, gate: Option<&str>| Gate {
        session: id.clone(),
        hook: "Stop".to_owned(),
        tool: tool.to_owned(),
        outcome,
        gate: gate.map(str::to_owned),
        path: None,
        ms: None,
    };
    let r1 = RunRef {
        harness: "research.finding".to_owned(),
        run: "run-aaaa".to_owned(),
    };
    let r2 = RunRef {
        run: "run-bbbb".to_owned(),
        ..r1.clone()
    };
    let other = RunRef {
        harness: "ui.screen".to_owned(),
        run: "run-cccc".to_owned(),
    };
    stream::record_gate_in(
        &store,
        &gate("judge", GateOutcome::Allow, Some("c1")),
        Some(&r1),
    )
    .unwrap();
    stream::record_gate_in(
        &store,
        &gate("x.y", GateOutcome::Allow, Some("c1")),
        Some(&other),
    )
    .unwrap();
    // Outside any run: not part of the view.
    stream::record_gate(&store, &gate("Edit", GateOutcome::Allow, None)).unwrap();
    stream::record_gate_in(
        &store,
        &gate("research.quote-length", GateOutcome::Block, Some("c4")),
        Some(&r2),
    )
    .unwrap();
    stream::record_gate_in(
        &store,
        &gate("judge", GateOutcome::Allow, Some("c1")),
        Some(&r2),
    )
    .unwrap();

    let runs = stream::gate_runs(&store, "research.finding").unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].run, "run-bbbb", "the newest run is the last run");
    assert_eq!(runs[0].events.len(), 2);
    assert_eq!(runs[0].events[0].data.as_ref().unwrap()["gate"], "c4");
    assert_eq!(runs[0].events[0].data.as_ref().unwrap()["outcome"], "block");
    assert_eq!(runs[0].session.as_deref(), Some(id.as_str()));
    assert_eq!(runs[1].run, "run-aaaa");
    assert_eq!(stream::gate_runs(&store, "ui.screen").unwrap().len(), 1);
    assert!(stream::gate_runs(&store, "nothing").unwrap().is_empty());

    // A run's ids are names, never free text.
    let bad = RunRef {
        harness: "research finding; rm".to_owned(),
        run: "run-1".to_owned(),
    };
    assert!(
        stream::record_gate_in(&store, &gate("judge", GateOutcome::Allow, None), Some(&bad))
            .is_err()
    );
}

#[test]
fn a_run_tagged_gate_still_crosses_the_walls_and_is_accepted() {
    use crate::stream::RunRef;
    let (_d, clone) = repo();
    let (_r, a) = hub();
    let (_s, b) = hub();
    let id = session(&a, &clone, "cc-run2");
    stream::record_gate_in(
        &a,
        &Gate {
            session: id,
            hook: "PreToolUse".to_owned(),
            tool: "Edit".to_owned(),
            outcome: GateOutcome::Block,
            gate: Some("sy.pause".to_owned()),
            path: Some("a.txt".to_owned()),
            ms: Some(3),
        },
        Some(&RunRef {
            harness: "research.finding".to_owned(),
            run: "run-dddd".to_owned(),
        }),
    )
    .unwrap();
    pair(&a, &b);
    let key = InterimKey::load(&a).unwrap();
    let walls = |_: &str| Some(SENDABLE.to_owned());
    let batch = stream::outbound(&a, &walls, &key, 0, 100).unwrap();
    let gate = batch.events.iter().find(|e| e.kind == "gate").unwrap();
    assert_eq!(gate.data.as_ref().unwrap()["run"], "run-dddd");
    assert!(stream::accept(&b, &batch, 0).is_ok());
}
