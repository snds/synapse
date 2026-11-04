//! Item 10's data: each screen from a made-up access folder, read-only.
use crate::screens::*;

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

fn folder(policy: Option<&str>) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    if let Some(p) = policy {
        std::fs::write(crate::daemon::policy_path(d.path()), p).unwrap();
    }
    d
}

#[test]
fn identities_show_status_last_use_and_what_this_device_holds() {
    let d = folder(Some(POLICY));
    crate::audit::append(
        d.path(),
        crate::audit::Decision {
            at: 100,
            kind: "credential".into(),
            target: "https://github.com/snds/app".into(),
            granted: true,
            identity: Some("gh-personal".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let watch = crate::watch::Report {
        at: 0,
        findings: vec![crate::watch::Finding {
            key: "watch.gh-token/github.com/sean-acme".into(),
            check: "watch.gh-token".into(),
            level: crate::watch::Level::High,
            summary: "gh can't sign in to github.com as sean-acme".into(),
            fix: String::new(),
        }],
        ran: vec!["watch.gh-token".into()],
        skipped: vec![],
    };
    let v = identities(d.path(), "personal-mbp.local", Some(&watch));
    assert_eq!(v.device.as_deref(), Some("personal-mbp"));
    let row = |id: &str| v.identities.iter().find(|i| i.id == id).unwrap();
    let me = row("gh-personal");
    assert_eq!(
        (
            me.status.as_str(),
            me.allowed_here,
            me.brokered,
            me.last_used
        ),
        ("ok", true, true, Some(100))
    );
    let work = row("gh-employer");
    assert_eq!(work.status, "problem");
    assert!(
        !work.allowed_here,
        "the Personal MBP holds no employer identity"
    );
    assert!(!work.brokered, "D110");
    assert_eq!(
        row("linear-personal").status,
        "unchecked",
        "Watch doesn't check Linear yet"
    );
}

#[test]
fn rules_read_as_sentences_most_specific_first() {
    let v = rules(folder(Some(POLICY)).path(), "work-mbp.local");
    let s: Vec<&str> = v.rules.iter().map(|r| r.sentence.as_str()).collect();
    assert!(
        s.contains(&"Repos owned by snds on github.com → gh-personal"),
        "{s:?}"
    );
    assert!(
        s.contains(&"Jira in repos owned by acme-employer on github.com → jira-employer"),
        "{s:?}"
    );
    assert!(v.problems.is_empty());
    assert_eq!(v.walls.len(), 3);
    assert!(
        v.devices
            .iter()
            .any(|d| d.id == "work-mbp" && d.this_device)
    );
}

#[test]
fn no_policy_and_a_broken_one_are_said_plainly() {
    let none = folder(None);
    assert!(matches!(
        rules(none.path(), "x").policy,
        PolicyState::Missing
    ));
    assert!(matches!(
        identities(none.path(), "x", None).policy,
        PolicyState::Missing
    ));
    let bad = folder(Some("schema = 1\nnot toml at all ["));
    assert!(matches!(
        rules(bad.path(), "x").policy,
        PolicyState::Unreadable(_)
    ));
    assert!(
        explain(
            none.path(),
            "x",
            crate::engine::Target::Default,
            vec![],
            None
        )
        .unwrap_err()
        .contains("no access policy")
    );
}

#[test]
fn the_tester_decides_without_handing_anything_out() {
    let d = folder(Some(POLICY));
    let dec = explain(
        d.path(),
        "personal-mbp.local",
        crate::engine::Target::Repo("https://github.com/snds/app.git".into()),
        vec!["https://github.com/snds/app.git".into()],
        None,
    )
    .unwrap();
    assert_eq!(dec.released(), Some("gh-personal"));
    assert!(
        !crate::audit::log_path(d.path()).exists(),
        "a test isn't a decision, so nothing is logged"
    );
    let e = explain(
        d.path(),
        "unknown-host",
        crate::engine::Target::Default,
        vec![],
        None,
    )
    .unwrap_err();
    assert!(e.contains("pick one"), "{e}");
}

#[test]
fn activity_says_whether_the_chain_holds() {
    let d = folder(Some(POLICY));
    assert!(activity(d.path(), 10).chain_ok);
    crate::audit::append(
        d.path(),
        crate::audit::Decision {
            kind: "decide".into(),
            target: "x".into(),
            ..Default::default()
        },
    )
    .unwrap();
    std::fs::write(crate::audit::log_path(d.path()), "").unwrap();
    let a = activity(d.path(), 10);
    assert!(!a.chain_ok && a.chain.contains("cut short"), "{}", a.chain);
}
