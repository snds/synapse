//! L8.12: Warpcore's Linear mirror route, with Linear answered by hand.

use crate::daemon::{Ctx, Held, Role, Session, handle_line, linear_mirror, policy_path};
use crate::linear_mirror::{Call, GraphQl, marker_ok, run};
use crate::signin::Secret;
use serde_json::{Value, json};
use std::cell::RefCell;

const TASK: &str = "Warpcore task: 0b8a6f1e-1c2d-4e5f-8a9b-0c1d2e3f4a5b";

/// Answers by what the query asks for, and keeps every request it was sent.
struct Linear {
    seen: RefCell<Vec<Value>>,
    existing: Option<&'static str>,
    marked: bool,
    team: &'static str,
}

impl Linear {
    fn new() -> Self {
        Self {
            seen: RefCell::default(),
            existing: None,
            marked: true,
            team: "SEA",
        }
    }
    fn queries(&self) -> Vec<String> {
        self.seen
            .borrow()
            .iter()
            .map(|b| b["query"].as_str().unwrap().to_owned())
            .collect()
    }
}

impl GraphQl for Linear {
    fn post(&self, _url: &str, token: &Secret, body: &Value) -> Result<(u16, Value), String> {
        assert_eq!(token.expose(), "lin_app_1");
        self.seen.borrow_mut().push(body.clone());
        let q = body["query"].as_str().unwrap();
        let issue = json!({"description": if self.marked { format!("{TASK}\n\n[Open]") } else { "someone's issue".into() }, "team": {"key": self.team}});
        let data = if q.contains("issues(") {
            json!({"issues": {"nodes": self.existing.map_or(vec![], |id| vec![json!({"id": id, "url": "https://linear.app/x"})])}})
        } else if q.contains("teams(") {
            let names = [
                "Agent Todo",
                "Agent Working",
                "Agent Needs Input",
                "Agent Review",
                "Agent Done",
            ];
            json!({"teams": {"nodes": [{"id": "team-1", "states": {"nodes": names.iter().enumerate().map(|(i, n)| json!({"id": format!("st-{i}"), "name": n, "type": if i == 4 { "completed" } else { "started" }})).collect::<Vec<_>>()}}]}})
        } else if q.contains("issueCreate") {
            json!({"issueCreate": {"success": true, "issue": {"id": "iss-1", "url": "https://linear.app/sea/issue/SEA-1"}}})
        } else if q.contains("agentSession(id") {
            json!({"agentSession": {"issue": issue}})
        } else if q.contains("issue(id") {
            json!({"issue": issue})
        } else if q.contains("agentSessionCreateOnIssue") {
            json!({"agentSessionCreateOnIssue": {"success": true, "agentSession": {"id": "as-1"}}})
        } else {
            json!({"ok": {"success": true}})
        };
        Ok((200, json!({"data": data})))
    }
}

fn token() -> Secret {
    Secret::new(b"lin_app_1".to_vec())
}

fn parse(name: &str, p: Value) -> Call {
    Call::parse(name, &p).unwrap()
}

#[test]
fn files_an_issue_once_and_finds_it_again_by_its_marker() {
    let l = Linear::new();
    let call = parse(
        "ensure_issue",
        json!({"marker": TASK, "title": "Fix the build", "description": format!("{TASK}\n\n[Open in Warpcore](https://w/tasks/1)"), "status": "todo"}),
    );
    let a = run(&l, "https://linear.test/graphql", &token(), "SEA", &call).unwrap();
    assert_eq!(a["issue_id"], "iss-1");
    let created = l.seen.borrow().last().cloned().unwrap();
    assert_eq!(created["variables"]["i"]["teamId"], "team-1");
    assert_eq!(created["variables"]["i"]["stateId"], "st-0");

    let again = Linear {
        existing: Some("iss-1"),
        ..Linear::new()
    };
    assert_eq!(
        run(&again, "u", &token(), "SEA", &call).unwrap()["issue_id"],
        "iss-1"
    );
    assert!(
        !again.queries().iter().any(|q| q.contains("issueCreate")),
        "a found issue is never filed again"
    );
}

#[test]
fn each_status_moves_to_its_agent_state() {
    for (i, status) in ["todo", "working", "needs_input", "review", "done"]
        .iter()
        .enumerate()
    {
        let l = Linear::new();
        run(
            &l,
            "u",
            &token(),
            "SEA",
            &parse("status", json!({"issue_id": "iss-1", "status": status})),
        )
        .unwrap();
        let sent = l.seen.borrow().last().cloned().unwrap();
        assert!(sent["query"].as_str().unwrap().contains("issueUpdate"));
        assert_eq!(sent["variables"]["i"]["stateId"], format!("st-{i}"));
    }
}

#[test]
fn opens_a_session_posts_activities_and_sets_the_plan() {
    let l = Linear::new();
    let a = run(&l, "u", &token(), "SEA", &parse("open_session", json!({"issue_id": "iss-1", "links": [{"label": "Warpcore", "url": "https://w/tasks/1"}]}))).unwrap();
    assert_eq!(a["agent_session_id"], "as-1");
    run(&l, "u", &token(), "SEA", &parse("activity", json!({"agent_session_id": "as-1", "kind": "elicitation", "body": "Answer: Which branch?", "ephemeral": false}))).unwrap();
    run(&l, "u", &token(), "SEA", &parse("plan", json!({"agent_session_id": "as-1", "steps": [{"content": "Read the logs", "status": "completed"}]}))).unwrap();
    let seen = l.seen.borrow();
    let activity = seen
        .iter()
        .find(|b| b["query"].as_str().unwrap().contains("agentActivityCreate"))
        .unwrap();
    assert_eq!(
        activity["variables"]["i"]["content"],
        json!({"type": "elicitation", "body": "Answer: Which branch?"})
    );
    let links = seen
        .iter()
        .find(|b| b["variables"]["i"]["externalUrls"].is_array())
        .unwrap();
    assert_eq!(
        links["variables"]["i"]["externalUrls"][0]["url"],
        "https://w/tasks/1"
    );
}

#[test]
fn refuses_issues_and_sessions_the_mirror_did_not_file() {
    for team in ["SEA", "OPS"] {
        let l = Linear {
            marked: team != "SEA",
            team,
            ..Linear::new()
        };
        let e = run(
            &l,
            "u",
            &token(),
            "SEA",
            &parse("status", json!({"issue_id": "iss-9", "status": "done"})),
        )
        .unwrap_err();
        assert!(e.contains("isn't one the mirror filed"), "{e}");
        let e = run(
            &l,
            "u",
            &token(),
            "SEA",
            &parse(
                "activity",
                json!({"agent_session_id": "as-9", "kind": "thought", "body": "x"}),
            ),
        )
        .unwrap_err();
        assert!(e.contains("isn't one the mirror filed"), "{e}");
        assert!(
            !l.queries().iter().any(|q| q.contains("mutation")),
            "nothing was written"
        );
    }
}

#[test]
fn refuses_calls_outside_the_five_and_fields_outside_each() {
    assert!(Call::parse("query", &json!({"query": "{viewer{id}}"})).is_err());
    assert!(
        Call::parse(
            "status",
            &json!({"issue_id": "iss-1", "status": "canceled"})
        )
        .is_err()
    );
    assert!(
        Call::parse(
            "status",
            &json!({"issue_id": "iss-1", "status": "done", "stateId": "x"})
        )
        .is_err()
    );
    assert!(
        Call::parse(
            "activity",
            &json!({"agent_session_id": "as-1", "kind": "action", "body": "x"})
        )
        .is_err()
    );
    assert!(Call::parse("ensure_issue", &json!({"marker": "Warpcore task: nope", "title": "t", "description": "Warpcore task: nope", "status": "todo"})).is_err());
    assert!(
        Call::parse(
            "ensure_issue",
            &json!({"marker": TASK, "title": "t", "description": "no marker", "status": "todo"})
        )
        .is_err()
    );
    assert!(
        Call::parse(
            "open_session",
            &json!({"issue_id": "iss-1", "links": [{"label": "x", "url": "http://plain"}]})
        )
        .is_err()
    );
    assert!(
        Call::parse(
            "status",
            &json!({"issue_id": "iss 1; drop", "status": "done"})
        )
        .is_err()
    );
    assert!(marker_ok(TASK));
}

#[test]
fn says_plainly_when_linear_refuses_the_token() {
    struct Refuses;
    impl GraphQl for Refuses {
        fn post(&self, _: &str, _: &Secret, _: &Value) -> Result<(u16, Value), String> {
            Ok((401, json!({})))
        }
    }
    let e = run(
        &Refuses,
        "u",
        &token(),
        "SEA",
        &parse("status", json!({"issue_id": "iss-1", "status": "done"})),
    )
    .unwrap_err();
    assert!(e.contains("sign in again"), "{e}");
}

// ---- through the access process ----

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

fn ctx(app: bool) -> (tempfile::TempDir, Ctx) {
    let d = tempfile::tempdir().unwrap();
    let identity = "[[identities]]\nid = \"linear-app\"\nprovider = \"linear\"\nworkspace = \"snds\"\nclass = \"app\"\n\n";
    let policy = if app {
        POLICY.replacen("[[identities]]", &format!("{identity}[[identities]]"), 1)
    } else {
        POLICY.to_owned()
    };
    std::fs::write(policy_path(d.path()), policy).unwrap();
    let ctx = Ctx {
        data: d.path().to_path_buf(),
        device: None,
        hostname: "personal-mbp.local".into(),
        gh: "gh".into(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    (d, ctx)
}

fn helper() -> Session {
    let mut s = Session::new(Role::Helper);
    s.greeted = true;
    s.caller = "/Applications/Synapse.app/Contents/MacOS/sy".into();
    s
}

#[test]
fn the_access_process_uses_the_app_token_and_records_each_call() {
    let (_d, ctx) = ctx(true);
    ctx.tokens
        .keep(
            "linear-app",
            None,
            Held {
                token: token(),
                expires_at: None,
                renewal: None,
            },
        )
        .unwrap();
    let l = Linear::new();
    let call = parse("status", json!({"issue_id": "iss-1", "status": "working"}));
    linear_mirror(&ctx, &helper(), &call, &l).unwrap();
    let log = crate::audit::recent(&ctx.data, 5);
    let last = log.last().unwrap();
    assert_eq!(last.kind, "linear.mirror");
    assert_eq!(last.target, "linear:SEA:status");
    assert_eq!(last.identity.as_deref(), Some("linear-app"));
}

#[test]
fn without_an_app_identity_or_its_token_nothing_reaches_linear() {
    let l = Linear::new();
    let call = parse("status", json!({"issue_id": "iss-1", "status": "working"}));
    let (_d, none) = ctx(false);
    assert!(
        linear_mirror(&none, &helper(), &call, &l)
            .unwrap_err()
            .contains("no Linear app identity")
    );
    let (_d2, unsigned) = ctx(true);
    assert!(linear_mirror(&unsigned, &helper(), &call, &l).is_err());
    assert!(l.seen.borrow().is_empty());
}

#[test]
fn only_helpers_reach_the_route() {
    let (_d, ctx) = ctx(true);
    for role in [Role::Ui, Role::Admin] {
        let mut s = Session::new(role);
        s.greeted = true;
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "linear.mirror", "params": {"call": "status", "params": {"issue_id": "iss-1", "status": "done"}}}).to_string();
        let a: Value = serde_json::from_str(&handle_line(&ctx, &mut s, &line).unwrap()).unwrap();
        assert_eq!(a["error"]["code"], -32003);
    }
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "linear.mirror", "params": {"call": "query", "params": {}}}).to_string();
    let a: Value = serde_json::from_str(&handle_line(&ctx, &mut helper(), &line).unwrap()).unwrap();
    assert_eq!(a["error"]["code"], -32602);
}

#[test]
fn signin_says_when_the_app_token_runs_out_without_asking_linear() {
    let l = Linear::new();
    let call = parse("signin", json!({}));
    assert_eq!(call, Call::SignIn);
    let (_d, unsigned) = ctx(true);
    assert_eq!(
        linear_mirror(&unsigned, &helper(), &call, &l).unwrap(),
        json!({"signed_in": false, "expires_at": null})
    );
    let (_d2, ctx) = ctx(true);
    ctx.tokens
        .keep(
            "linear-app",
            None,
            Held {
                token: token(),
                expires_at: Some(1_766_620_800),
                renewal: None,
            },
        )
        .unwrap();
    let answer = linear_mirror(&ctx, &helper(), &call, &l).unwrap();
    assert_eq!(
        answer,
        json!({"signed_in": true, "expires_at": 1_766_620_800})
    );
    // No token, no scope, and nothing sent to Linear.
    assert!(!answer.to_string().contains("lin_app_1"));
    assert!(l.seen.borrow().is_empty());
    // It takes no fields.
    assert!(Call::parse("signin", &json!({"x": 1})).is_err());
}
