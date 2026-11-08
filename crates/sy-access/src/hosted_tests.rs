//! Item 13's hosted surfaces checklist (D200): one item per vendor connector and per cloud
//! environment, each repo's persona and GitHub connection, and reminder dates.
use crate::hosted::*;
use crate::policy::Policy;
use std::collections::BTreeMap;

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");
const ENVS: &str = r#"
[[environment]]
name = "Default"
vendor = "claude-code"
repos = ["github.com/snds/synapse", "github.com/acme-employer/app", "git@github.com:other/thing.git"]
github = ["snds", "Acme-Employer"]
"#;

fn policy() -> Policy {
    Policy::parse(POLICY).unwrap()
}

fn svc() -> Vec<String> {
    vec!["linear".into()]
}

#[test]
fn dates_go_both_ways() {
    for d in [
        "1970-01-01",
        "2026-02-28",
        "2026-03-01",
        "2028-02-29",
        "2026-11-08",
    ] {
        assert_eq!(date(day(d).unwrap()), d);
    }
    assert_eq!(day("2026-11-08").unwrap() - day("2026-10-09").unwrap(), 30);
    assert_eq!(day("2026-13-01"), None);
    assert_eq!(day("soon"), None);
}

#[test]
fn every_vendor_connector_for_every_routed_service_is_due_until_checked() {
    let today = day("2026-11-08").unwrap();
    let items = checklist(
        Some(&policy()),
        &Hosted::default(),
        &BTreeMap::new(),
        &svc(),
        today,
    );
    let keys: Vec<&str> = items.iter().map(|i| i.key.as_str()).collect();
    assert_eq!(
        keys,
        ["connector:claude.ai:linear", "connector:chatgpt:linear"]
    );
    assert!(
        items
            .iter()
            .all(|i| i.state == State::Due && i.due == "2026-11-08")
    );
}

#[test]
fn a_check_holds_for_its_window_and_a_connector_left_on_is_a_problem() {
    let today = day("2026-11-08").unwrap();
    let mut checks = BTreeMap::new();
    let c = |d: &str, s: &str| Check {
        date: d.into(),
        state: Some(s.into()),
    };
    checks.insert(
        "connector:claude.ai:linear".to_owned(),
        c("2026-10-20", "off"),
    );
    checks.insert("connector:chatgpt:linear".to_owned(), c("2026-11-01", "on"));
    let items = checklist(None, &Hosted::default(), &checks, &svc(), today);
    assert_eq!(items[0].state, State::Ok);
    assert_eq!(items[0].due, "2026-11-19", "30 days after the check");
    assert_eq!(items[1].state, State::Problem);
    assert!(
        items[1].problems[0].contains("without the gateway"),
        "{:?}",
        items[1]
    );
    // Past the window it's due again; a shorter window says so sooner.
    let late = checklist(
        None,
        &Hosted::default(),
        &checks,
        &svc(),
        day("2026-11-19").unwrap(),
    );
    assert_eq!(late[0].state, State::Due);
    let short = Hosted {
        every_days: Some(7),
        ..Hosted::default()
    };
    assert_eq!(
        checklist(None, &short, &checks, &svc(), today)[0].state,
        State::Due
    );
}

#[test]
fn an_environment_names_each_repos_persona_identity_and_github_connection() {
    let h = parse(ENVS).unwrap();
    let items = checklist(
        Some(&policy()),
        &h,
        &BTreeMap::new(),
        &[],
        day("2026-11-08").unwrap(),
    );
    let env = &items[0];
    assert_eq!(env.key, "environment:Default");
    let lines: Vec<(&str, &str, Option<&str>, Option<bool>)> = env
        .repos
        .iter()
        .map(|r| {
            (
                r.repo.as_str(),
                r.persona.as_str(),
                r.identity.as_deref(),
                r.reached,
            )
        })
        .collect();
    assert_eq!(
        lines,
        [
            (
                "github.com/snds/synapse",
                "personal",
                Some("gh-personal"),
                Some(true)
            ),
            (
                "github.com/acme-employer/app",
                "employer",
                Some("gh-employer"),
                Some(true)
            ),
            ("github.com/other/thing", "personal", None, Some(false)),
        ]
    );
    assert_eq!(
        env.repos[1].needs,
        "a GitHub connection that reaches acme-employer"
    );
    assert_eq!(env.repos[1].account.as_deref(), Some("sean-acme"));
    assert_eq!(env.state, State::Problem, "other/thing isn't reached");
    assert_eq!(env.problems.len(), 1, "{:?}", env.problems);
}

#[test]
fn an_environment_that_doesnt_say_what_its_github_connection_reaches_is_asked() {
    let h = parse("[[environment]]\nname = \"x\"\nrepos = [\"github.com/snds/a\"]\n").unwrap();
    let items = checklist(Some(&policy()), &h, &BTreeMap::new(), &[], 0);
    assert_eq!(items[0].repos[0].reached, None);
    assert!(
        items[0].problems[0].contains("github = "),
        "{:?}",
        items[0].problems
    );
}

#[test]
fn a_more_specific_employer_route_takes_the_repo_and_a_typo_in_the_file_is_refused() {
    let p = Policy::parse(&POLICY.replace("github.com/acme-employer/*", "github.com/snds/app"))
        .unwrap();
    let h = parse("[[environment]]\nname = \"x\"\nrepos = [\"github.com/snds/app\", \"not a repo\"]\ngithub = [\"snds\"]\n").unwrap();
    let items = checklist(Some(&p), &h, &BTreeMap::new(), &[], 0);
    assert_eq!(items[0].repos[0].persona, "employer");
    assert!(
        items[0].problems.iter().any(|p| p.contains("not a repo")),
        "{:?}",
        items[0].problems
    );
    assert!(parse("[[environment]]\nname = \"x\"\nrepoz = []\n").is_err());
}

#[test]
fn checks_are_recorded_beside_the_file_without_rewriting_it() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(file(d.path()), ENVS).unwrap();
    record(d.path(), "environment:Default", "2026-11-08", None).unwrap();
    record(
        d.path(),
        "connector:claude.ai:linear",
        "2026-11-08",
        Some("off"),
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(file(d.path())).unwrap(), ENVS);
    let c = load_checks(d.path());
    assert_eq!(c["environment:Default"].date, "2026-11-08");
    assert_eq!(
        c["connector:claude.ai:linear"].state.as_deref(),
        Some("off")
    );
    assert!(record(d.path(), "anything", "2026-11-08", None).is_err());
    assert!(record(d.path(), "connector:x:y", "2026-11-08", Some("maybe")).is_err());
}

#[test]
fn the_documented_example_reads() {
    let h = parse(include_str!("../../../docs/stage-4/hosted.example.toml")).unwrap();
    assert_eq!(h.environments.len(), 2);
    let items = checklist(Some(&policy()), &h, &BTreeMap::new(), &[], 0);
    assert!(items.iter().all(|i| i.problems.is_empty()), "{items:?}");
}
