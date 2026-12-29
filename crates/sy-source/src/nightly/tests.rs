//! The nightly scan and approvals, offline: which repository comes next, what a scan keeps, and
//! that an approval holds for one version only.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use super::*;
use crate::approved;
use crate::gallery::{From, Out};

struct NoNet;

impl crate::Http for NoNet {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        Err(format!("{url} answered 404"))
    }
}

struct Repo {
    _d: tempfile::TempDir,
    at: PathBuf,
    ws: PathBuf,
    cx: Context,
}

fn git(at: &Path, args: &[&str]) -> String {
    let id = [
        "-c",
        "user.name=T",
        "-c",
        "user.email=t@example.com",
        "-c",
        "commit.gpgsign=false",
    ];
    let mut c = Command::new("git");
    let out = c.arg("-C").arg(at).args(id).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

impl Repo {
    fn new() -> Repo {
        let d = tempfile::tempdir().unwrap();
        let (at, ws) = (d.path().join("kit"), d.path().join("ws"));
        std::fs::create_dir_all(&at).unwrap();
        std::fs::create_dir_all(&ws).unwrap();
        git(&at, &["init", "--quiet"]);
        let cx = Context {
            http: Arc::new(NoNet),
            ..Context::new(&ws, d.path().join("cache"))
        };
        Repo { _d: d, at, ws, cx }
    }

    fn commit(&self, files: &[(&str, &str)]) -> String {
        for (rel, text) in files {
            let p = self.at.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        git(&self.at, &["add", "-A"]);
        git(&self.at, &["commit", "--quiet", "-m", "x"]);
        git(&self.at, &["rev-parse", "HEAD"])
    }

    fn listing(&self) -> Listing {
        Listing {
            location: self.at.to_string_lossy().into_owned(),
            ..listing("acme/kit", 50)
        }
    }

    fn scan(&self, a: &Approvals, now: DateTime<Utc>) -> Scan {
        let mut s = Scans::default();
        s.scan(&self.listing(), a, &self.cx, now);
        s.by["acme/kit"].clone()
    }

    fn decide(&self, s: &Scan, approve: bool) -> Approvals {
        let p = approved::decide(&self.ws, s, approve, "2026-12-28").unwrap();
        std::fs::write(self.ws.join(approved::FILE), &p.changes[0].after).unwrap();
        Approvals::read(&self.ws).unwrap()
    }
}

fn listing(id: &str, stars: u64) -> Listing {
    Listing {
        id: id.to_owned(),
        name: id.to_owned(),
        location: format!("https://github.com/{id}"),
        description: None,
        kinds: BTreeSet::from([Kind::Skill]),
        from: BTreeSet::from([From::Github]),
        topics: BTreeSet::new(),
        stars: Some(stars),
        downloads: None,
        created: None,
        pushed: None,
        licence: None,
        archived: false,
        out: None,
    }
}

fn now() -> DateTime<Utc> {
    let t = DateTime::parse_from_rfc3339("2026-12-28T04:00:00Z");
    t.unwrap().to_utc()
}

/// A scan as if it had been read then.
fn kept(id: &str, at: DateTime<Utc>, not: Option<Not>) -> Scan {
    let l = listing(id, 1);
    Scan {
        id: l.id,
        name: l.name,
        location: l.location,
        description: None,
        kinds: l.kinds,
        licence: None,
        commit: "a".repeat(40),
        version: None,
        at,
        parts: Vec::new(),
        changes: Vec::new(),
        not,
    }
}

fn scans(all: Vec<Scan>) -> Scans {
    Scans {
        by: all.into_iter().map(|s| (s.id.clone(), s)).collect(),
    }
}

const TDD: &str = "---\nname: tdd\ndescription: Test first.\nversion: 1.0.0\n---\nTest first.\n";

#[test]
fn an_approval_holds_for_one_version() {
    let r = Repo::new();
    let one = r.commit(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/old/SKILL.md", "---\nname: old\n---\nOld.\n"),
    ]);
    let none = Approvals::default();
    let first = r.scan(&none, now());
    assert_eq!((first.not.as_ref(), first.commit.as_str()), (None, &*one));
    assert_eq!(first.parts.len(), 2);
    assert!(first.waits(&none) && first.changes.is_empty());

    let a = r.decide(&first, true);
    assert_eq!(a.get("acme/kit").unwrap().pin.commit, one);
    assert!(!r.scan(&a, now()).waits(&a), "nothing new");

    std::fs::remove_dir_all(r.at.join("skills/old")).unwrap();
    let two = r.commit(&[
        (
            "skills/tdd/SKILL.md",
            &TDD.replace("Test first.\n", "Now.\n"),
        ),
        ("skills/fresh/SKILL.md", "---\nname: fresh\n---\nNew.\n"),
    ]);
    let next = r.scan(&a, now());
    assert!(next.waits(&a));
    let what: Vec<(&str, What)> = next
        .changes
        .iter()
        .map(|c| (c.name.as_str(), c.what))
        .collect();
    assert_eq!(
        what,
        [
            ("fresh", What::New),
            ("tdd", What::Changed),
            ("old", What::Gone)
        ]
    );
    // Skipping leaves the approved one as it is, until there is another.
    let skipped = r.decide(&next, false);
    assert!(!next.waits(&skipped));
    assert_eq!(skipped.get("acme/kit").unwrap().pin.commit, one);

    let b = r.decide(&next, true);
    let x = b.get("acme/kit").unwrap();
    assert_eq!(x.pin.commit, two);
    assert_eq!(x.before.as_ref().unwrap().commit, one);
    assert!(b.skipped.is_empty());
    // Its files don't stay on this device.
    let cache = r.cx.cache.join("git");
    let left = std::fs::read_dir(cache).unwrap().filter_map(Result::ok);
    assert_eq!(left.filter(|e| e.path().is_dir()).count(), 0);
}

#[test]
fn one_with_nothing_to_add_or_that_does_not_read_is_kept_and_never_offered() {
    let r = Repo::new();
    r.commit(&[("README.md", "Hello.")]);
    let a = Approvals::default();
    let s = r.scan(&a, now());
    assert!(matches!(s.not, Some(Not::Stopped(_))), "{:?}", s.not);
    assert!(!s.waits(&a));

    std::fs::remove_dir_all(&r.at).unwrap();
    let s = r.scan(&a, now());
    assert!(matches!(s.not, Some(Not::Failed(_))), "{:?}", s.not);
}

#[test]
fn approved_ones_come_first_then_new_ones_and_it_stops_when_enough_wait() {
    let all = [listing("a/known", 900), listing("b/mine", 500), {
        let mut l = listing("c/bad", 400);
        l.out = Some(Out::LeftAlone);
        l
    }];
    let r = Repo::new();
    let none = Approvals::default();
    let ids = |s: &Scans, a: &Approvals, used: &[&str]| {
        let used = used.iter().map(|u| (*u).to_owned()).collect();
        next(s, a, &all, &used, now()).map(|l| l.id.clone())
    };
    assert_eq!(ids(&Scans::default(), &none, &[]).unwrap(), "a/known");
    assert_eq!(
        ids(&Scans::default(), &none, &["a/known"]).unwrap(),
        "b/mine",
        "one added by hand needs no approval"
    );

    let old = now() - Duration::days(1);
    let mine = kept("b/mine", old, None);
    let a = r.decide(&mine, true);
    let s = scans(vec![mine]);
    assert_eq!(ids(&s, &a, &["b/mine"]).unwrap(), "b/mine", "once a day");
    let s = scans(vec![kept("b/mine", now(), None)]);
    assert_eq!(ids(&s, &a, &[]).unwrap(), "a/known");

    let many = |at, not: Option<Not>| {
        let n = 0..WAITING;
        scans(
            n.map(|n| kept(&format!("x/{n}"), at, not.clone()))
                .collect(),
        )
    };
    assert_eq!(ids(&many(old, None), &none, &[]), None, "enough wait");
    let failed = Some(Not::Failed("busy".into()));
    assert_eq!(
        ids(&many(now(), failed.clone()), &none, &[]),
        None,
        "a day's worth"
    );
    assert!(ids(&many(old, failed.clone()), &none, &[]).is_some());

    let both = |at| {
        scans(vec![
            kept("a/known", at, failed.clone()),
            kept("b/mine", at, None),
        ])
    };
    assert_eq!(ids(&both(old), &none, &[]), None);
    let again = both(now() - Duration::days(3));
    assert_eq!(ids(&again, &none, &[]).unwrap(), "a/known", "tried again");
}

#[test]
fn a_list_that_does_not_read_is_never_written_over() {
    let r = Repo::new();
    for text in ["{", r#"{"version":9}"#] {
        std::fs::write(r.ws.join(approved::FILE), text).unwrap();
        assert!(approved::decide(&r.ws, &kept("a/b", now(), None), true, "2026-12-28").is_err());
    }
}
