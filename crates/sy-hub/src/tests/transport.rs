//! L5.9: the transport. Two or three hubs in one process, over in-memory links, loopback TCP and a
//! git remote on disk: no internet and no real relay. The order of routes, the read view per
//! device, leases granted and released on one hub reaching the others, the persona walls, frames
//! sealed end to end (LS12), and claims surviving through git with the relay down (LS11, X15).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use super::{git, repo, session};
use crate::gitdrop::GitDrop;
use crate::lease::{self, LeaseMode, LeaseState, LeaseTarget};
use crate::links::{Direct, MemoryNet, RelayKind, RelayLink};
use crate::registry::{self, Store};
use crate::seal::{self, LinkKey};
use crate::stream::{self, ByRemotes, InterimKey, SENDABLE};
use crate::transport::{self, Link, Route, Transport};

const CANARY: &str = "canary-7f3a-never-in-the-clear";

/// Personal unless a remote names the employer's org: the shape of `sy_access`'s classify.
fn by_org(urls: &[String]) -> Option<String> {
    if urls.iter().any(|u| u.contains("employer-org")) {
        Some("employer".to_owned())
    } else {
        Some(SENDABLE.to_owned())
    }
}

fn hub() -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let s = Store::at(d.path());
    s.device().unwrap();
    (d, s)
}

/// Every hub trusts every other's key, as pairing will (L5.13).
fn pair(hubs: &[&Store]) {
    for a in hubs {
        let (key, public) = lease::device_key(a).unwrap();
        for b in hubs {
            if a.device().unwrap() != b.device().unwrap() {
                lease::trust(b, &a.device().unwrap(), &key, &public).unwrap();
            }
        }
    }
}

/// Another clone of the test repository's origin: the same repository on another machine.
fn clone_of(d: &Path, name: &str) -> PathBuf {
    let to = d.join(name);
    git(
        d,
        &[
            "clone",
            "-q",
            d.join("origin.git").to_str().unwrap(),
            to.to_str().unwrap(),
        ],
    );
    to
}

fn shared(dir: &Path) -> String {
    registry::locate(dir).unwrap().0
}

fn transport(store: &Store) -> Transport {
    Transport::new(
        store,
        Box::new(ByRemotes::new(by_org)),
        Box::new(InterimKey::load(store).unwrap()),
    )
    .unwrap()
}

fn held(store: &Store, id: &str) -> Option<LeaseState> {
    lease::list(store)
        .unwrap()
        .into_iter()
        .find(|v| v.lease.id == id)
        .map(|v| v.state)
}

fn lease_on(store: &Store, session: &str, path: &str) -> String {
    lease::grant(
        store,
        session,
        &LeaseTarget::item("skill", path),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap()
    .lease
    .unwrap()
    .lease
    .id
}

fn bare(dir: &Path) -> PathBuf {
    let p = dir.join("drop-origin.git");
    git(dir, &["init", "-q", "--bare", p.to_str().unwrap()]);
    p
}

#[test]
fn three_hubs_keep_a_read_view_of_each_other_and_leases_released_on_one_end_on_all() {
    let (d, clone_a) = repo();
    let clone_b = clone_of(d.path(), "b");
    let clone_c = clone_of(d.path(), "c");
    let (_a, a) = hub();
    let (_b, b) = hub();
    let (_c, c) = hub();
    pair(&[&a, &b, &c]);
    let net = MemoryNet::new();
    let (da, db, dc) = (
        a.device().unwrap(),
        b.device().unwrap(),
        c.device().unwrap(),
    );
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tb = transport(&b)
        .link(Box::new(net.link(&db, Route::Direct)))
        .repos([shared(&clone_b)]);
    let tc = transport(&c)
        .link(Box::new(net.link(&dc, Route::Direct)))
        .repos([shared(&clone_c)]);

    let s = session(&a, &clone_a, "on-a");
    registry::claim(&a, &s, "paths", &["a.txt".to_owned()]).unwrap();
    let id = lease_on(&a, &s, "03-skills/x/SKILL.md");

    let r = ta.sync().unwrap();
    assert_eq!(r.sent.len(), 2, "{r:?}");
    assert!(
        r.sent
            .iter()
            .all(|(_, route)| *route == Some(Route::Direct))
    );
    for (t, store, clone) in [(&tb, &b, &clone_b), (&tc, &c, &clone_c)] {
        let got = t.sync().unwrap();
        // C also hears from B, which synced first.
        let from_a: Vec<_> = got.received.iter().filter(|g| g.device == da).collect();
        assert_eq!(from_a.len(), 1, "{got:?}");
        assert_eq!(from_a[0].leases, 1);
        assert!(got.refused.is_empty(), "{:?}", got.refused);
        // The read view holds A's events, in A's order.
        let view = transport::view(store, &da, 0, 100).unwrap();
        assert!(
            view.iter()
                .any(|e| e.kind == "claim" && e.session.as_deref() == Some(&s))
        );
        assert!(view.windows(2).all(|w| w[0].seq < w[1].seq));
        assert!(view.iter().all(|e| e.device == da));
        // A's lease counts here, on this machine's copy of the repository.
        let v = lease::list(store)
            .unwrap()
            .into_iter()
            .find(|v| v.lease.id == id)
            .unwrap();
        assert!(!v.local);
        assert_eq!(v.state, LeaseState::Held);
        assert_eq!(v.repo, shared(clone));
    }

    // A session on B now finds A's lease in its way: the claim reached another machine.
    let sb = session(&b, &clone_b, "on-b");
    let clash = lease::grant(
        &b,
        &sb,
        &LeaseTarget::item("skill", "03-skills/x/SKILL.md"),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap();
    assert!(clash.lease.is_none());
    assert_eq!(clash.conflicts[0].lease.id, id);

    // Released on A, it ends on B and C.
    assert!(lease::release(&a, &id).unwrap());
    ta.sync().unwrap();
    for (t, store) in [(&tb, &b), (&tc, &c)] {
        let got = t.sync().unwrap();
        let from_a = got.received.iter().find(|g| g.device == da).unwrap();
        assert_eq!(from_a.released, 1, "{got:?}");
        assert_eq!(held(store, &id), Some(LeaseState::Released));
    }

    // Acks flow back: A knows how far B has read.
    tb.sync().unwrap();
    ta.sync().unwrap();
    let st = ta.status().unwrap();
    assert_eq!(st.routes, vec![Route::Direct]);
    let pb = st.peers.iter().find(|p| p.device == db).unwrap();
    assert_eq!(pb.route, Some(Route::Direct));
    assert_eq!(pb.heard, Some(Route::Direct));
    assert!(pb.acked > 0 && pb.acked <= st.head);
}

#[test]
fn routes_are_tried_in_order_direct_then_iroh_then_the_relay() {
    let (_d, clone) = repo();
    let (_a, a) = hub();
    let (_b, b) = hub();
    pair(&[&a, &b]);
    let (da, db) = (a.device().unwrap(), b.device().unwrap());
    let (direct, iroh, relay) = (MemoryNet::new(), MemoryNet::new(), MemoryNet::new());
    // Added out of order: the transport sorts them.
    let ta = transport(&a)
        .link(Box::new(RelayLink::new(
            &da,
            RelayKind::Hosted,
            Box::new(relay.clone()),
        )))
        .link(Box::new(iroh.link(&da, Route::Iroh)))
        .link(Box::new(direct.link(&da, Route::Direct)));
    let tb = transport(&b)
        .link(Box::new(direct.link(&db, Route::Direct)))
        .link(Box::new(iroh.link(&db, Route::Iroh)))
        .link(Box::new(RelayLink::new(
            &db,
            RelayKind::Hosted,
            Box::new(relay.clone()),
        )));
    let st = ta.status().unwrap();
    assert_eq!(st.routes, vec![Route::Direct, Route::Iroh, Route::Relay]);
    assert_eq!(st.relay, Some(RelayKind::Hosted));
    let s = session(&a, &clone, "a");

    for (down, want) in [
        (vec![], Route::Direct),
        (vec![&direct], Route::Iroh),
        (vec![&direct, &iroh], Route::Relay),
    ] {
        for n in [&direct, &iroh, &relay] {
            n.set_down(down.iter().any(|x| std::ptr::eq(*x, n)));
        }
        registry::claim(&a, &s, "paths", &[format!("{}.txt", want.word())]).unwrap();
        let r = ta.sync().unwrap();
        assert_eq!(r.sent, vec![(db.clone(), Some(want))], "{r:?}");
        let got = tb.sync().unwrap();
        assert_eq!(got.received.len(), 1, "{got:?}");
        assert_eq!(got.received[0].route, want);
        assert!(
            transport::view(&b, &da, 0, 500)
                .unwrap()
                .iter()
                .any(|e| e.what.contains(&format!("{}.txt", want.word())))
        );
    }

    // Everything down: nothing reaches, and nothing fails.
    relay.set_down(true);
    let r = ta.sync().unwrap();
    assert_eq!(r.sent, vec![(db, None)]);
    assert!(!r.down.is_empty());
}

/// Exit test X15 (LS11): with the relay down, claims survive through git.
#[test]
fn with_the_relay_down_claims_survive_through_git() {
    let (d, clone_a) = repo();
    let clone_b = clone_of(d.path(), "b");
    let (_a, a) = hub();
    let (_b, b) = hub();
    pair(&[&a, &b]);
    let (da, db) = (a.device().unwrap(), b.device().unwrap());
    let relay = MemoryNet::new();
    let origin = bare(d.path());
    let origin = origin.to_str().unwrap();
    let ta = transport(&a)
        .link(Box::new(RelayLink::new(
            &da,
            RelayKind::Home,
            Box::new(relay.clone()),
        )))
        .link(Box::new(GitDrop::for_store(&a, origin).unwrap()));
    let tb = transport(&b)
        .link(Box::new(RelayLink::new(
            &db,
            RelayKind::Home,
            Box::new(relay.clone()),
        )))
        .link(Box::new(GitDrop::for_store(&b, origin).unwrap()))
        .repos([shared(&clone_b)]);
    assert_eq!(ta.status().unwrap().routes, vec![Route::Relay, Route::Git]);

    // With the relay up, a lease goes by the relay and git isn't touched.
    let s = session(&a, &clone_a, "on-a");
    let first = lease_on(&a, &s, "03-skills/one/SKILL.md");
    assert_eq!(
        ta.sync().unwrap().sent,
        vec![(db.clone(), Some(Route::Relay))]
    );
    tb.sync().unwrap();
    assert_eq!(held(&b, &first), Some(LeaseState::Held));

    // The relay goes down. A claims and leases more; it all goes through git.
    relay.set_down(true);
    registry::claim(&a, &s, "paths", &["b.txt".to_owned()]).unwrap();
    let second = lease_on(&a, &s, "03-skills/two/SKILL.md");
    let r = ta.sync().unwrap();
    assert_eq!(r.sent, vec![(db.clone(), Some(Route::Git))], "{r:?}");
    let got = tb.sync().unwrap();
    let from_git: Vec<_> = got
        .received
        .iter()
        .filter(|g| g.route == Route::Git)
        .collect();
    assert_eq!(from_git.len(), 1, "{got:?}");
    assert_eq!(from_git[0].leases, 1);
    assert_eq!(held(&b, &second), Some(LeaseState::Held));
    assert_eq!(held(&b, &first), Some(LeaseState::Held));
    assert!(
        transport::view(&b, &da, 0, 500)
            .unwrap()
            .iter()
            .any(|e| e.kind == "claim" && e.what.contains("b.txt"))
    );
    // B's answer also goes by git, so A learns how far B has read.
    assert_eq!(got.sent, vec![(da.clone(), Some(Route::Git))]);
    ta.sync().unwrap();
    let pb = ta
        .status()
        .unwrap()
        .peers
        .into_iter()
        .find(|p| p.device == db)
        .unwrap();
    assert_eq!(pb.heard, Some(Route::Git));
    assert!(pb.acked > 0 && pb.acked <= stream::head(&a).unwrap());

    // A release still reaches B through git.
    lease::release(&a, &second).unwrap();
    ta.sync().unwrap();
    tb.sync().unwrap();
    assert_eq!(held(&b, &second), Some(LeaseState::Released));
    assert_eq!(held(&b, &first), Some(LeaseState::Held));

    // Reading the same drop again changes nothing and refuses nothing.
    let again = tb.sync().unwrap();
    assert!(again.refused.is_empty(), "{:?}", again.refused);
    assert!(
        again
            .received
            .iter()
            .all(|g| g.leases == 0 && g.released == 0)
    );
    assert_eq!(held(&b, &second), Some(LeaseState::Released));
}

/// LS12: nothing on §6.5's never-in-the-clear list crosses a link readable: not through the relay,
/// not in the git remote. Only the receiving device can open a frame.
#[test]
fn every_frame_is_sealed_before_any_link_sees_it() {
    let (d, _) = repo();
    let named = clone_of(d.path(), CANARY);
    let (_a, a) = hub();
    let (_b, b) = hub();
    let (_c, c) = hub();
    pair(&[&a, &b, &c]);
    let (da, db) = (a.device().unwrap(), b.device().unwrap());
    let relay = MemoryNet::new();
    let origin = bare(d.path());
    let ta = transport(&a).link(Box::new(RelayLink::new(
        &da,
        RelayKind::Hosted,
        Box::new(relay.clone()),
    )));
    let s = session(&a, &named, &format!("{CANARY}-session"));
    lease_on(&a, &s, &format!("03-skills/{CANARY}/SKILL.md"));
    registry::claim(&a, &s, "paths", &[format!("{CANARY}.md")]).unwrap();
    ta.sync().unwrap();
    // And the same through git.
    let drop = GitDrop::for_store(&a, origin.to_str().unwrap()).unwrap();
    let tg = transport(&a).link(Box::new(drop));
    tg.sync().unwrap();

    let mut seen: Vec<Vec<u8>> = relay.captured();
    assert_eq!(seen.len(), 2, "one frame each for B and C");
    let refs = std::process::Command::new("git")
        .arg(format!("--git-dir={}", origin.display()))
        .args(["for-each-ref", "--format=%(refname)", "refs/sy/drop/"])
        .output()
        .unwrap();
    let refs = String::from_utf8(refs.stdout).unwrap();
    assert_eq!(refs.lines().count(), 2, "{refs}");
    for r in refs.lines() {
        let blob = std::process::Command::new("git")
            .arg(format!("--git-dir={}", origin.display()))
            .args(["cat-file", "blob", &format!("{r}:frame")])
            .output()
            .unwrap();
        seen.push(blob.stdout);
    }
    for f in &seen {
        let text = String::from_utf8_lossy(f);
        for secret in [CANARY, s.as_str(), "SKILL.md", "holder", "claim", "events"] {
            assert!(!text.contains(secret), "{secret} crossed in the clear");
        }
        // Only who talks to whom is readable.
        let (from, _) = seal::peek(f).unwrap();
        assert_eq!(from, da);
    }

    // B opens the frame meant for it; C can't open B's, and nobody can open a changed one.
    let for_b = seen
        .iter()
        .find(|f| seal::peek(f).unwrap().1 == db)
        .unwrap();
    let pubs = |s: &Store| {
        let (_, p) = lease::device_key(s).unwrap();
        seal::peer_public(&p).unwrap()
    };
    let pa = pubs(&a);
    let kb = LinkKey::load(&b).unwrap();
    let kc = LinkKey::load(&c).unwrap();
    let (from, plain) = seal::open(&kb, &db, for_b, |_| Some(pa)).unwrap();
    assert_eq!(from, da);
    assert!(String::from_utf8_lossy(&plain).contains(CANARY));
    assert!(seal::open(&kc, &c.device().unwrap(), for_b, |_| Some(pa)).is_err());
    let mut w: seal::Wire = serde_json::from_slice(for_b).unwrap();
    let mut body = w.body.into_bytes();
    let mid = body.len() / 2;
    body[mid] = if body[mid] == b'A' { b'B' } else { b'A' };
    w.body = String::from_utf8(body).unwrap();
    let changed = serde_json::to_vec(&w).unwrap();
    assert!(seal::open(&kb, &db, &changed, |_| Some(pa)).is_err());
    // A frame that names another sender doesn't open with that sender's key.
    let mut w: seal::Wire = serde_json::from_slice(for_b).unwrap();
    w.from = c.device().unwrap();
    let forged = serde_json::to_vec(&w).unwrap();
    assert!(seal::open(&kb, &db, &forged, |_| Some(pubs(&c))).is_err());
}

/// D15: an employer repository's sessions, claims and leases never leave the machine, and a git
/// drop whose remote is the employer's is never used.
#[test]
fn employer_state_never_leaves_and_an_employer_remote_is_never_a_drop() {
    let (d, clone) = repo();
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
    let clone_b = clone_of(d.path(), "b");
    let (_a, a) = hub();
    let (_b, b) = hub();
    pair(&[&a, &b]);
    let (da, db) = (a.device().unwrap(), b.device().unwrap());
    let net = MemoryNet::new();
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tb = transport(&b)
        .link(Box::new(net.link(&db, Route::Direct)))
        .repos([shared(&clone_b), shared(&work)]);
    let mine = session(&a, &clone, "mine");
    let theirs = session(&a, &work, "theirs-work");
    let personal = lease_on(&a, &mine, "03-skills/p/SKILL.md");
    let walled = lease_on(&a, &theirs, "roadmap/plan.md");
    registry::claim(&a, &theirs, "paths", &["roadmap.md".to_owned()]).unwrap();
    lease::release(&a, &walled).unwrap();
    let walled2 = lease_on(&a, &theirs, "roadmap/next.md");
    ta.sync().unwrap();
    tb.sync().unwrap();

    assert_eq!(held(&b, &personal), Some(LeaseState::Held));
    assert_eq!(held(&b, &walled), None);
    assert_eq!(held(&b, &walled2), None);
    let view = serde_json::to_string(&transport::view(&b, &da, 0, 500).unwrap()).unwrap();
    for w in [theirs.as_str(), "roadmap", "employer-org", &shared(&work)] {
        assert!(!view.contains(w), "{w} reached another machine");
    }
    let all = serde_json::to_string(&lease::list(&b).unwrap()).unwrap();
    assert!(!all.contains("roadmap"));

    // A drop on the employer's remote: left out of the routes, so with the rest down nothing goes.
    let emp = d.path().join("emp-drop.git");
    let drop = GitDrop::open(
        &da,
        &emp,
        "https://github.com/employer-org/secret-product.git",
    )
    .unwrap();
    net.set_down(true);
    let tw = transport(&a)
        .link(Box::new(net.link(&da, Route::Direct)))
        .link(Box::new(drop));
    assert_eq!(tw.routes(), vec![Route::Direct]);
    let r = tw.sync().unwrap();
    assert_eq!(r.sent, vec![(db, None)]);
    let refs = std::process::Command::new("git")
        .arg(format!("--git-dir={}", emp.display()))
        .args(["for-each-ref", "refs/sy/"])
        .output()
        .unwrap();
    assert!(refs.stdout.is_empty());
}

#[test]
fn a_reader_that_lost_its_view_is_filled_again_and_lost_frames_are_sent_again() {
    let (d, clone) = repo();
    let clone_b = clone_of(d.path(), "b");
    let (_a, a) = hub();
    let (_b, b) = hub();
    pair(&[&a, &b]);
    let (da, db) = (a.device().unwrap(), b.device().unwrap());
    let net = MemoryNet::new();
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tb = transport(&b)
        .link(Box::new(net.link(&db, Route::Direct)))
        .repos([shared(&clone_b)]);
    let s = session(&a, &clone, "a");

    // A lost frame: the next one starts from the same place.
    registry::claim(&a, &s, "paths", &["one.txt".to_owned()]).unwrap();
    net.lose_next(1);
    ta.sync().unwrap();
    assert!(tb.sync().unwrap().received.is_empty());
    registry::claim(&a, &s, "paths", &["two.txt".to_owned()]).unwrap();
    ta.sync().unwrap();
    tb.sync().unwrap();
    let whats: Vec<String> = transport::view(&b, &da, 0, 500)
        .unwrap()
        .into_iter()
        .map(|e| e.what)
        .collect();
    assert!(whats.iter().any(|w| w.contains("one.txt")), "{whats:?}");
    assert!(whats.iter().any(|w| w.contains("two.txt")), "{whats:?}");
    ta.sync().unwrap(); // reads B's ack

    // B loses its view. A's next frame starts past it: a gap, and nothing is taken.
    transport::forget(&b, &da).unwrap();
    registry::claim(&a, &s, "paths", &["three.txt".to_owned()]).unwrap();
    ta.sync().unwrap();
    let got = tb.sync().unwrap();
    assert!(got.received[0].gap, "{got:?}");
    assert!(transport::view(&b, &da, 0, 500).unwrap().is_empty());
    // B's frame says it has read nothing; A starts again from the beginning.
    ta.sync().unwrap();
    let got = tb.sync().unwrap();
    assert!(!got.received[0].gap);
    let view = transport::view(&b, &da, 0, 500).unwrap();
    assert_eq!(view.first().map(|e| e.seq), Some(1));
    assert!(view.iter().any(|e| e.what.contains("three.txt")));
    let pa = transport::peers(&b).unwrap();
    assert_eq!(pa[0].read_through, stream::head(&a).unwrap());
}

#[test]
fn a_removed_device_is_neither_sent_to_nor_heard_and_frames_for_others_are_left() {
    let (_d, clone) = repo();
    let (_a, a) = hub();
    let (_b, b) = hub();
    let (_c, c) = hub();
    pair(&[&a, &b, &c]);
    let (da, db, dc) = (
        a.device().unwrap(),
        b.device().unwrap(),
        c.device().unwrap(),
    );
    let net = MemoryNet::new();
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tb = transport(&b).link(Box::new(net.link(&db, Route::Direct)));
    session(&a, &clone, "a");

    // B removes A: A's frames are refused, and B sends A nothing.
    lease::remove_device(&b, &da).unwrap();
    ta.sync().unwrap();
    let r = tb.sync().unwrap();
    assert!(r.received.is_empty());
    assert!(
        r.refused.iter().any(|e| e.contains("not a trusted device")),
        "{:?}",
        r.refused
    );
    assert!(r.sent.iter().all(|(d, _)| *d != da));
    assert!(transport::peers(&b).unwrap().iter().all(|p| p.device != da));

    // A frame for C that lands in B's box is left alone.
    let spare = MemoryNet::new();
    let for_c = {
        let tx = transport(&a).link(Box::new(spare.link(&da, Route::Direct)));
        tx.sync().unwrap();
        spare
            .captured()
            .into_iter()
            .find(|f| seal::peek(f).unwrap().1 == dc)
            .unwrap()
    };
    net.link(&da, Route::Direct).send(&db, &for_c).unwrap();
    let r = tb.sync().unwrap();
    assert!(r.received.is_empty() && r.refused.is_empty(), "{r:?}");
}

#[test]
fn two_hubs_talk_directly_over_loopback_tcp() {
    let (d, clone) = repo();
    let clone_b = clone_of(d.path(), "b");
    let (_a, a) = hub();
    let (_b, b) = hub();
    pair(&[&a, &b]);
    let (da, db) = (a.device().unwrap(), b.device().unwrap());
    let local: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let la = Direct::listen(local).unwrap();
    let lb = Direct::listen(local).unwrap();
    // A dead address first (a laptop off the LAN), then the one that answers (its Tailscale one).
    let dead = {
        let l = std::net::TcpListener::bind(local).unwrap();
        l.local_addr().unwrap()
    };
    la.add_peer(&db, &[dead, lb.address()]);
    lb.add_peer(&da, &[la.address()]);
    let ta = transport(&a).link(Box::new(la));
    let tb = transport(&b).link(Box::new(lb)).repos([shared(&clone_b)]);
    let s = session(&a, &clone, "a");
    let id = lease_on(&a, &s, "03-skills/tcp/SKILL.md");
    assert_eq!(ta.sync().unwrap().sent, vec![(db, Some(Route::Direct))]);
    // The frame lands on B's listener thread; wait for it briefly.
    let mut got = Vec::new();
    for _ in 0..100 {
        got = tb.sync().unwrap().received;
        if !got.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].route, Route::Direct);
    assert_eq!(held(&b, &id), Some(LeaseState::Held));
}
