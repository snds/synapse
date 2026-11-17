//! L5.7: handoffs and the family tree. Leases pass to the next session with no gap, a new grant
//! number and a valid signature; a kept lease still runs out on time; the baton changes only
//! through a proposal; other live sessions are told once; the tree records who took over, forked
//! or opened a side chat, and refuses loops.

use std::path::Path;

use super::{repo, session};
use crate::family::{self, FamilyHow as How};
use crate::handoff::{self, Ask};
use crate::lease::{self, LeaseMode, LeaseState, LeaseTarget, Received, others_ms};
use crate::registry::{self, Begin, Store};
use crate::steady::Tick;

fn t0() -> Tick {
    Tick {
        mono_ms: 5_000_000,
        boot_ms: 1_700_000_000_000,
    }
}

fn skill() -> LeaseTarget {
    LeaseTarget::item("skill", "03-skills/figma-use/SKILL.md")
}

fn begin(store: &Store, dir: &Path, id: &str, surface: &str) -> String {
    registry::begin(
        store,
        &Begin {
            id: Some(id.to_owned()),
            dir: dir.to_path_buf(),
            surface: surface.to_owned(),
            agent: "t".to_owned(),
            ..Begin::default()
        },
    )
    .unwrap()
    .id
}

fn leased(store: &Store, s: &str, target: &LeaseTarget, d: u64) -> lease::Lease {
    lease::grant_at(store, s, target, LeaseMode::Exclusive, d, t0())
        .unwrap()
        .lease
        .expect("granted")
        .lease
}

fn ask(from: &str, pass: &[&str], let_go: &[&str]) -> Ask {
    Ask {
        from: from.to_owned(),
        to_surface: "codex".to_owned(),
        project: Some("26-synapse".to_owned()),
        fields: vec![(
            "Next action".to_owned(),
            "build the tray fallback".to_owned(),
        )],
        pass: pass.iter().map(|s| (*s).to_owned()).collect(),
        let_go: let_go.iter().map(|s| (*s).to_owned()).collect(),
        ..Ask::default()
    }
}

fn ledger_kinds(store: &Store) -> Vec<String> {
    crate::ledger::read(store)
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect()
}

#[test]
fn a_lease_passes_to_the_next_session_with_no_gap_and_a_new_grant() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = begin(&store, &clone, "cc-a", "claude-code");
    let old = leased(&store, &a, &skill(), 600);
    let msg_old = format!("work\n\n{}", lease::trailer(&old));

    let offered = handoff::offer_at(&store, &ask(&a, &[&old.id], &[]), t0().plus(1_000)).unwrap();
    let h = offered.handoff;
    assert_eq!(h.state, "offered");
    assert!(
        !lease::holds_at(&store, &old.id, t0().plus(2_000)).unwrap(),
        "the old holder has let it go"
    );

    // The old session ends before anyone takes over: the lease is kept, not released.
    registry::end(&store, &a).unwrap();
    let v = lease::list_at(&store, t0().plus(3_000)).unwrap();
    let kept = v.iter().find(|v| v.lease.id == old.id).unwrap();
    assert_eq!(kept.state, LeaseState::Held, "kept for the next session");

    // Another session can't take it meanwhile.
    let other = begin(&store, &clone, "cursor-x", "cursor");
    let tried = lease::grant_at(
        &store,
        &other,
        &skill(),
        LeaseMode::Exclusive,
        60,
        t0().plus(4_000),
    )
    .unwrap();
    assert!(tried.lease.is_none(), "still held while the handoff waits");

    let b = begin(&store, &clone, "codex-b", "codex");
    let done = handoff::accept_at(&store, &h.id, &b, t0().plus(5_000)).unwrap();
    assert_eq!(done.handoff.state, "accepted");
    assert_eq!(done.passed.len(), 1);
    let new = &done.passed[0].lease;
    assert_eq!(new.holder.session, b);
    assert_eq!(new.grant, old.grant + 1, "the next grant number");
    assert_eq!(new.target, old.target);
    assert_eq!(new.mode, old.mode);
    assert_eq!(new.duration_s, old.duration_s);
    assert_eq!(done.handoff.leases[0].state, "passed");
    assert_eq!(done.handoff.leases[0].grant, Some(new.grant));
    assert!(lease::holds_at(&store, &new.id, t0().plus(6_000)).unwrap());

    // Fencing: a late commit on the old trailer is stale, the new one is current.
    let f = lease::fence_at(&store, &msg_old, t0().plus(6_000)).unwrap();
    assert_eq!(f[0].verdict, "stale", "{}", f[0].what);
    let f = lease::fence_at(
        &store,
        &format!("x\n\n{}", lease::trailer(new)),
        t0().plus(6_000),
    )
    .unwrap();
    assert_eq!(f[0].verdict, "current", "{}", f[0].what);

    let kinds = ledger_kinds(&store);
    for k in ["handoff", "handoff-accepted", "lease-passed", "family"] {
        assert!(kinds.iter().any(|x| x == k), "{k} in {kinds:?}");
    }
}

#[test]
fn a_passed_lease_carries_a_valid_signature_another_machine_accepts() {
    let (_d, clone) = repo();
    let ra = tempfile::tempdir().unwrap();
    let rb = tempfile::tempdir().unwrap();
    let (sa, sb) = (Store::at(ra.path()), Store::at(rb.path()));
    let a = begin(&sa, &clone, "cc-a", "claude-code");
    let old = leased(&sa, &a, &skill(), 300);
    let h = handoff::offer_at(&sa, &ask(&a, &[&old.id], &[]), t0())
        .unwrap()
        .handoff;
    let b = begin(&sa, &clone, "codex-b", "codex");
    let new = handoff::accept_at(&sa, &h.id, &b, t0().plus(1_000))
        .unwrap()
        .passed
        .remove(0)
        .lease;
    // B trusts A's key, as pairing will (L5.13), and has seen the old grant.
    let _ = begin(&sb, &clone, "other", "test");
    let (key, public) = lease::device_key(&sa).unwrap();
    lease::trust(&sb, &sa.device().unwrap(), &key, &public).unwrap();
    let repo = sb.read().unwrap().session("other").unwrap().repo.clone();
    assert!(matches!(
        lease::receive_at(&sb, &old, &repo, t0()).unwrap(),
        Received::Accepted { .. }
    ));
    let got = lease::receive_at(&sb, &new, &repo, t0().plus(10)).unwrap();
    assert!(
        matches!(got, Received::Accepted { .. }),
        "the passed lease verifies: {got:?}"
    );
    // A copy with its holder changed doesn't.
    let mut forged = new.clone();
    forged.holder.session = "intruder".to_owned();
    forged.id = "lease-0000000000000001".to_owned();
    assert!(matches!(
        lease::receive_at(&sb, &forged, &repo, t0().plus(20)).unwrap(),
        Received::Refused(_)
    ));
}

#[test]
fn a_kept_lease_still_runs_out_on_time() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = begin(&store, &clone, "cc-a", "claude-code");
    let old = leased(&store, &a, &skill(), 60);
    let h = handoff::offer_at(&store, &ask(&a, &[&old.id], &[]), t0())
        .unwrap()
        .handoff;
    registry::end(&store, &a).unwrap();
    let late = t0().plus(others_ms(60));
    let v = lease::list_at(&store, late).unwrap();
    assert_eq!(
        v.iter().find(|v| v.lease.id == old.id).unwrap().state,
        LeaseState::Expired,
        "a handoff never stretches a lease (X14)"
    );
    let b = begin(&store, &clone, "codex-b", "codex");
    let done = handoff::accept_at(&store, &h.id, &b, late.plus(1)).unwrap();
    assert!(done.passed.is_empty(), "never revived");
    assert_eq!(done.handoff.leases[0].state, "ran-out");
}

#[test]
fn leases_let_go_are_released_and_others_are_told_once() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = begin(&store, &clone, "cc-a", "claude-code");
    let watcher = begin(&store, &clone, "cursor-w", "cursor");
    let keep = leased(
        &store,
        &a,
        &LeaseTarget::pattern("crates/sy-service/src/main.rs"),
        600,
    );
    let drop = leased(&store, &a, &skill(), 600);
    let h = handoff::offer_at(&store, &ask(&a, &[&keep.id], &[&drop.id]), t0())
        .unwrap()
        .handoff;
    let v = lease::list_at(&store, t0().plus(1)).unwrap();
    assert_eq!(
        v.iter().find(|v| v.lease.id == drop.id).unwrap().state,
        LeaseState::Released
    );
    assert_eq!(h.told, vec![watcher.clone()]);
    assert!(
        h.notice
            .contains("26-synapse passes from claude-code to codex"),
        "{}",
        h.notice
    );
    assert!(
        h.notice
            .contains("crates/sy-service/src/main.rs move with it"),
        "{}",
        h.notice
    );
    assert!(
        h.notice
            .contains("skill 03-skills/figma-use/SKILL.md are let go"),
        "{}",
        h.notice
    );
    let n = handoff::take_notices(&store, &watcher).unwrap();
    assert_eq!(n.len(), 1);
    assert_eq!(n[0].handoff, h.id);
    assert!(
        handoff::take_notices(&store, &watcher).unwrap().is_empty(),
        "once"
    );
    assert!(
        handoff::take_notices(&store, &a).unwrap().is_empty(),
        "not the sender"
    );

    assert!(
        h.prompt
            .contains(&format!("sy sessions handoff accept {}", h.id))
    );
    assert!(h.prompt.contains("build the tray fallback"));
    let repo = store.read().unwrap().session(&a).unwrap().repo.clone();
    assert_eq!(
        handoff::pending_for(&store, &repo, "codex").unwrap().len(),
        1
    );
    assert!(
        handoff::pending_for(&store, &repo, "cursor")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_baton_changes_only_through_a_proposal() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let ws = tempfile::tempdir().unwrap();
    let baton = "07-projects/26-synapse/SESSION-STATE.md";
    let before = "# SESSION-STATE\n\n### Live handoff\n\n- **Next action**: old\n- **Blocked on**: nothing\n";
    std::fs::create_dir_all(ws.path().join("07-projects/26-synapse")).unwrap();
    std::fs::write(ws.path().join(baton), before).unwrap();
    let a = begin(&store, &clone, "cc-a", "claude-code");
    let mut x = ask(&a, &[], &[]);
    x.baton = Some(baton.to_owned());
    x.root = Some(ws.path().to_path_buf());
    x.fields
        .push(("last action".to_owned(), "handed to Codex".to_owned()));
    let o = handoff::offer_at(&store, &x, t0()).unwrap();
    assert_eq!(
        std::fs::read_to_string(ws.path().join(baton)).unwrap(),
        before,
        "the hub writes nothing in the workspace"
    );
    let p = o.proposal.expect("a proposal");
    assert_eq!(p.changes.len(), 1);
    assert_eq!(
        o.handoff.fields[1].label, "Last action",
        "known labels, usual spelling"
    );
    let done = sy_write::apply(ws.path(), &p, std::time::Duration::ZERO).unwrap();
    let after = std::fs::read_to_string(ws.path().join(baton)).unwrap();
    assert!(after.contains("- **Next action**: build the tray fallback\n"));
    assert!(after.contains("- **Last action**: handed to Codex\n"));
    sy_write::undo(ws.path(), &done).unwrap();
    assert_eq!(
        std::fs::read_to_string(ws.path().join(baton)).unwrap(),
        before
    );

    // Someone else wrote the baton meanwhile: compare-and-swap refuses, nothing is lost.
    let o = handoff::offer_at(&store, &x, t0()).unwrap();
    std::fs::write(
        ws.path().join(baton),
        format!("{before}- **In-flight**: mine\n"),
    )
    .unwrap();
    let e =
        sy_write::apply(ws.path(), &o.proposal.unwrap(), std::time::Duration::ZERO).unwrap_err();
    assert!(matches!(e, sy_write::Refused::Moved(_)), "{e}");

    // A field the handoff doesn't set, or a pasted block, stops it before anything changes.
    let mut bad = ask(&a, &[], &[]);
    bad.fields.push(("Naming rule".to_owned(), "x".to_owned()));
    assert!(handoff::offer_at(&store, &bad, t0()).is_err());
    let mut bad = ask(&a, &[], &[]);
    bad.fields[0].1 = "line one\n## injected".to_owned();
    assert!(handoff::offer_at(&store, &bad, t0()).is_err());
    let mut bad = ask(&a, &[], &[]);
    bad.fields.clear();
    assert!(
        handoff::offer_at(&store, &bad, t0())
            .unwrap_err()
            .contains("next action")
    );
}

#[test]
fn only_the_right_session_accepts_once_and_a_cancel_gives_leases_back() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = begin(&store, &clone, "cc-a", "claude-code");
    let l = leased(&store, &a, &skill(), 600);
    // A lease the session doesn't hold can't be passed.
    let other = begin(&store, &clone, "cursor-x", "cursor");
    let theirs = leased(&store, &other, &LeaseTarget::branch("x"), 600);
    assert!(handoff::offer_at(&store, &ask(&a, &[&theirs.id], &[]), t0()).is_err());

    let h = handoff::offer_at(&store, &ask(&a, &[&l.id], &[]), t0())
        .unwrap()
        .handoff;
    assert!(
        handoff::offer_at(&store, &ask(&a, &[&l.id], &[]), t0())
            .unwrap_err()
            .contains("another handoff")
    );
    assert!(
        handoff::accept_at(&store, &h.id, &a, t0()).is_err(),
        "not itself"
    );
    assert!(
        handoff::accept_at(&store, &h.id, &other, t0())
            .unwrap_err()
            .contains("goes to codex"),
        "another app"
    );
    let c = handoff::cancel_at(&store, &h.id, "changed my mind", t0()).unwrap();
    assert_eq!(c.state, "cancelled");
    assert!(
        lease::holds_at(&store, &l.id, t0().plus(1)).unwrap(),
        "back with its holder"
    );
    let b = begin(&store, &clone, "codex-b", "codex");
    assert!(
        handoff::accept_at(&store, &h.id, &b, t0()).is_err(),
        "cancelled"
    );

    let h2 = handoff::offer_at(&store, &ask(&a, &[&l.id], &[]), t0().plus(2))
        .unwrap()
        .handoff;
    handoff::accept_at(&store, &h2.id, &b, t0().plus(3)).unwrap();
    assert!(
        handoff::accept_at(&store, &h2.id, &b, t0().plus(4)).is_err(),
        "once"
    );
    assert!(handoff::cancel_at(&store, &h2.id, "late", t0().plus(5)).is_err());
}

#[test]
fn the_family_tree_records_forks_side_chats_and_takeovers() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let root = begin(&store, &clone, "cc-root", "claude-code");
    let fork = begin(&store, &clone, "codex-fork", "codex");
    let side = session(&store, &clone, "side");
    family::link(
        &store,
        &fork,
        &root,
        How::Forked,
        Some("branch codex/tray-fallback"),
    )
    .unwrap();
    family::link(&store, &side, &fork, How::SideChat, None).unwrap();
    assert!(
        family::link(
            &store,
            &fork,
            &root,
            How::Forked,
            Some("branch codex/tray-fallback")
        )
        .is_ok(),
        "the same again changes nothing"
    );
    assert!(
        family::link(&store, &fork, &side, How::Forked, None)
            .unwrap_err()
            .contains("set once")
    );
    assert!(
        family::link(&store, &root, &side, How::Forked, None)
            .unwrap_err()
            .contains("loop")
    );
    assert!(family::link(&store, &root, &root, How::Forked, None).is_err());
    assert!(family::link(&store, &root, "no such\nid", How::Forked, None).is_err());

    // A takeover from the fork, to a session in another app.
    let h = handoff::offer_at(&store, &ask(&fork, &[], &[]), t0())
        .unwrap()
        .handoff;
    let tree = family::tree(&store, None).unwrap();
    let pending = tree
        .edges
        .iter()
        .find(|e| e.pending)
        .expect("a pending edge");
    assert_eq!(pending.from, fork);
    assert_eq!(pending.to_surface.as_deref(), Some("codex"));
    assert_eq!(
        tree.nodes
            .iter()
            .find(|n| n.member.session == fork)
            .unwrap()
            .state,
        "waiting"
    );
    let next = begin(&store, &clone, "codex-next", "codex");
    handoff::accept_at(&store, &h.id, &next, t0().plus(1)).unwrap();

    let tree = family::tree(&store, None).unwrap();
    let edge = |to: &str| {
        tree.edges
            .iter()
            .find(|e| e.to.as_deref() == Some(to))
            .unwrap()
    };
    assert_eq!(edge(&fork).how, How::Forked);
    assert_eq!(
        edge(&fork).via.as_deref(),
        Some("branch codex/tray-fallback")
    );
    assert_eq!(edge(&side).how, How::SideChat);
    assert_eq!(edge(&next).how, How::TookOver);
    assert_eq!(edge(&next).handoff.as_deref(), Some(h.id.as_str()));
    assert!(!tree.edges.iter().any(|e| e.pending));
    let r = tree
        .nodes
        .iter()
        .find(|n| n.member.session == root)
        .unwrap();
    assert_eq!(r.member.how, How::Started);
    assert_eq!(r.state, "live");
    assert_eq!(
        family::ancestors(&store, &next).unwrap(),
        vec![next.clone(), fork.clone(), root.clone()]
    );

    // A parent this machine never saw shows as elsewhere.
    let lone = begin(&store, &clone, "cc-lone", "claude-code");
    family::link(&store, &lone, "win-pc-session", How::TookOver, None).unwrap();
    let tree = family::tree(&store, None).unwrap();
    assert_eq!(
        tree.nodes
            .iter()
            .find(|n| n.member.session == "win-pc-session")
            .unwrap()
            .state,
        "elsewhere"
    );
    // An ended session stays in the tree.
    registry::end(&store, &root).unwrap();
    let tree = family::tree(&store, None).unwrap();
    assert_eq!(
        tree.nodes
            .iter()
            .find(|n| n.member.session == root)
            .unwrap()
            .state,
        "ended"
    );
}
