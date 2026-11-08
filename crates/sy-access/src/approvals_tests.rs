//! "Ask first" in the app (item 12): the watch the app's window waits on, the Mac's dialog
//! stepping aside for a watching app, where an answer came from, and that only people's roles
//! (never a helper) can watch or answer.

use crate::approvals::{Approvals, GRACE, Outcome, Request};
use crate::daemon::{Ctx, Role, Session, handle_line};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn req(tool: &str) -> Request {
    Request::new(
        "linear",
        "linear-personal",
        tool,
        &json!({"title": "Ship it"}),
    )
}

#[test]
fn a_watch_returns_when_the_list_changes_and_not_before() {
    let a = Arc::new(Approvals::default());
    let (v0, w0) = a.snapshot();
    assert!(w0.is_empty());
    // Nothing new: the watch waits its whole time, then answers with the same version.
    let t = Instant::now();
    let (v, w) = a.watch(v0, Duration::from_millis(150));
    assert!(t.elapsed() >= Duration::from_millis(150));
    assert_eq!((v, w.len()), (v0, 0));
    // A call added while the app watches ends the watch at once, with the call in it.
    let b = a.clone();
    let adder = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        b.add(req("create_issue"), Duration::from_secs(5))
    });
    let t = Instant::now();
    let (v1, w) = a.watch(v0, Duration::from_secs(10));
    let n = adder.join().unwrap();
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "the watch ended on the change"
    );
    assert!(v1 > v0);
    assert_eq!(w[0].n, n);
    assert_eq!(w[0].request.tool, "create_issue");
    assert!(w[0].refused_in <= 5);
    // A version the app hasn't seen answers at once.
    let t = Instant::now();
    assert_eq!(a.watch(v0, Duration::from_secs(10)).0, v1);
    assert!(t.elapsed() < Duration::from_secs(1));
    // An answer, and then the call coming off the list, each move the version on.
    let b = a.clone();
    let waiter = std::thread::spawn(move || b.wait_for(n));
    assert!(a.answer(n, false, "in the app"));
    assert!(!a.answer(n, true, "in the app"), "an answer counts once");
    assert_eq!(
        waiter.join().unwrap(),
        (Outcome::Denied, "in the app".to_owned())
    );
    let (v2, w) = a.watch(v1, Duration::from_secs(1));
    assert!(v2 > v1 && w.is_empty(), "the finished call is gone");
}

#[test]
fn a_call_past_its_time_cant_be_answered() {
    let a = Approvals::default();
    let n = a.add(req("create_issue"), Duration::from_millis(20));
    std::thread::sleep(Duration::from_millis(40));
    assert!(!a.answer(n, true, "in the app"), "too late to allow");
    assert_eq!(a.wait(n), Outcome::TimedOut);
}

#[test]
fn the_dialog_steps_aside_only_for_an_app_that_picks_the_call_up() {
    let a = Arc::new(Approvals::default());
    // No app watching: the dialog shows.
    let n = a.add(req("create_issue"), Duration::from_secs(5));
    assert!(!a.app_watching());
    assert!(!a.handed_to_app(n, Duration::from_millis(100)));
    // An app watching picks the call up: no dialog.
    let b = a.clone();
    let app = std::thread::spawn(move || {
        let (v, _) = b.snapshot();
        b.watch(v, Duration::from_secs(2))
    });
    std::thread::sleep(Duration::from_millis(50));
    assert!(a.app_watching());
    let m = a.add(req("update_issue"), Duration::from_secs(5));
    assert!(a.handed_to_app(m, Duration::from_secs(1)));
    assert!(app.join().unwrap().1.iter().any(|w| w.n == m));
    // It still counts as watching for a moment after, as it asks again straight away.
    assert!(a.app_watching());
    // An app that stopped watching doesn't take a new call: the dialog shows.
    std::thread::sleep(GRACE + Duration::from_millis(100));
    let k = a.add(req("delete_issue"), Duration::from_secs(5));
    assert!(!a.handed_to_app(k, Duration::from_millis(100)));
    assert!(!a.in_the_app(k));
}

fn ctx() -> (tempfile::TempDir, Ctx) {
    let d = tempfile::tempdir().unwrap();
    let ctx = Ctx {
        data: d.path().to_path_buf(),
        device: None,
        hostname: String::new(),
        gh: "gh".into(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    (d, ctx)
}

fn call(ctx: &Ctx, role: Role, m: &str, p: Value) -> Value {
    let mut s = Session::new(role);
    s.greeted = true;
    serde_json::from_str(
        &handle_line(
            ctx,
            &mut s,
            &json!({"jsonrpc":"2.0","id":1,"method":m,"params":p}).to_string(),
        )
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn the_app_watches_and_answers_as_the_ui_role_and_a_helper_never_can() {
    let (_d, ctx) = ctx();
    let n = ctx
        .approvals
        .add(req("create_issue"), Duration::from_secs(5));
    // A helper (an agent's `sy`) can neither watch, list nor answer.
    for p in [json!({}), json!({"after": 0, "wait_s": 1})] {
        assert_eq!(
            call(&ctx, Role::Helper, "approvals.list", p)["error"]["code"],
            -32003
        );
    }
    assert_eq!(
        call(
            &ctx,
            Role::Helper,
            "approvals.answer",
            json!({"n": n, "allow": true})
        )["error"]["code"],
        -32003
    );
    assert!(!ctx.approvals.in_the_app(n) && !ctx.approvals.app_watching());
    // The app: a plain list carries the version; a watch from an older one answers at once.
    let now = call(&ctx, Role::Ui, "approvals.list", json!({}));
    let v = now["result"]["version"].as_u64().unwrap();
    assert_eq!(now["result"]["waiting"][0]["n"], n);
    let watched = call(
        &ctx,
        Role::Ui,
        "approvals.list",
        json!({"after": v - 1, "wait_s": 60}),
    );
    assert_eq!(watched["result"]["version"], v);
    assert!(ctx.approvals.in_the_app(n), "the app has it");
    assert_eq!(
        call(&ctx, Role::Ui, "approvals.list", json!({"after": "x"}))["error"]["code"],
        -32602
    );
    // Its answer is recorded as given in the app.
    let a = ctx.approvals.clone();
    let waiter = std::thread::spawn(move || a.wait_for(n));
    let r = call(
        &ctx,
        Role::Ui,
        "approvals.answer",
        json!({"n": n, "allow": true}),
    );
    assert_eq!(r["result"]["answered"], true);
    assert_eq!(
        waiter.join().unwrap(),
        (Outcome::Allowed, "in the app".to_owned())
    );
}
