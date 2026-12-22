//! "Ask first" in the window (Stage 4 item 12, D199): the gateway's calls that wait for a person,
//! listed and answered by the app's shell itself.
//!
//! - **Who asks the access process:** this shell, as the access process's `ui` role. Its caller
//!   check knows the app by its path and SHA-256 (D110), so an agent's `sy`, registered as a
//!   helper, still can't list or answer, and neither can any other program running as you. The
//!   background service never relays these: any program running as you can call it.
//! - **Live:** one watch at a time (`approvals.list` with `after` and `wait_s`). The access process
//!   answers it when the list changes, or after [`WATCH_S`] seconds with nothing new, so the
//!   window learns of a new or finished call at once without asking over and over.
//! - **Refused or stopped:** a refused caller is written to the access process's audit log each
//!   time, so a refused app tries again only hourly, or when the window looks and gets through.
//! - **What the window gets:** the calls (service, identity, tool, the agent's arguments cut to
//!   400 characters, and the seconds left), or why the app can't see them and how to fix it.
//!   Nothing here holds a secret: the access process's `ui` role reads none.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use sy_access::client;

/// The event every change in the list is sent to the window on (like `sy:event`).
pub const EVENT: &str = "sy:approvals";

/// The event that opens the window's list (a click on the notification).
pub const OPEN_EVENT: &str = "sy:approvals-open";

/// The link a notification opens: not a place, so the shell opens the list instead of navigating.
pub const LINK: &str = "sy-app://approvals";

/// The event that opens the Reconnect dialog (a click on its notification).
pub const RECONNECT_EVENT: &str = "sy:reconnect-open";

/// The link a sign-in notification opens: the Reconnect dialog, over the page you're on.
pub const RECONNECT_LINK: &str = "sy-app://reconnect";

/// How long one watch waits for news.
pub const WATCH_S: u64 = sy_access::daemon::WATCH_MAX_S;

/// Where the app stands with the access process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Listing and answering.
    Ready,
    /// The access process isn't running (or didn't answer).
    Off,
    /// The access process doesn't know this app as its `ui` role: never registered, or a build the
    /// Mac's rebuild didn't carry forward (D202).
    NotRegistered,
    /// A sandbox keeps this app from the access process's socket.
    Blocked,
}

impl Reach {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Off => "off",
            Self::NotRegistered => "not_registered",
            Self::Blocked => "blocked",
        }
    }

    /// How long before the next try. A refused caller is written to the audit log each time, so
    /// a refused or blocked app tries rarely.
    pub fn retry(self) -> Duration {
        match self {
            Self::Ready => Duration::from_secs(1),
            Self::Off => Duration::from_secs(15),
            Self::NotRegistered | Self::Blocked => Duration::from_secs(3600),
        }
    }
}

/// What a refusal means for the app.
pub fn reach_of(reason: &str) -> Reach {
    if reason.starts_with(client::BLOCKED) {
        Reach::Blocked
    } else if reason.contains("isn't a registered helper")
        || reason.contains("has changed since it was registered")
        || reason.contains("isn't for the")
        || reason.contains("can't be found")
    {
        Reach::NotRegistered
    } else {
        Reach::Off
    }
}

/// How to fix it, in a sentence the window shows. `exe` is this app's program.
pub fn fix_for(reach: Reach, reason: &str, exe: &Path) -> Option<String> {
    match reach {
        Reach::Ready => None,
        Reach::Off => Some(
            "Start it with `sy-access serve`, or turn on starting at login with `sy-access autostart on`."
                .into(),
        ),
        Reach::NotRegistered => Some(format!(
            "From your own terminal, not an agent's: `sy-access register ui \"{}\"`. Once it's registered, each update from your Mac's rebuild carries over by itself.",
            exe.display()
        )),
        Reach::Blocked => Some(client::fix_for(reason)),
    }
}

/// What the window gets: where the app stands, and what's waiting.
pub fn view(reach: Reach, reason: Option<&str>, exe: &Path, version: u64, waiting: Value) -> Value {
    json!({
        "reach": reach.name(),
        "reason": reason,
        "fix": reason.and_then(|r| fix_for(reach, r, exe)),
        "version": version,
        "waiting": if waiting.is_array() { waiting } else { json!([]) },
        "signins": [],
    })
}

/// The view for a refusal.
pub fn refused(reason: &str, exe: &Path) -> Value {
    view(reach_of(reason), Some(reason), exe, 0, json!([]))
}

/// The view for an answer from `approvals.list`.
pub fn listed(answer: &Value, exe: &Path) -> Value {
    let mut v = view(
        Reach::Ready,
        None,
        exe,
        answer["version"].as_u64().unwrap_or(0),
        answer["waiting"].clone(),
    );
    // Identities a gateway couldn't use until you sign in again: the window offers Reconnect.
    if answer["signins"].is_array() {
        v["signins"] = answer["signins"].clone();
    }
    v
}

/// The identities in `view` needing a sign-in that weren't in `seen`, then `seen` updated.
pub fn new_signins(seen: &mut BTreeSet<String>, view: &Value) -> Vec<Value> {
    let needs = view["signins"].as_array().cloned().unwrap_or_default();
    let now: BTreeSet<String> = needs
        .iter()
        .filter_map(|n| n["identity"].as_str().map(str::to_owned))
        .collect();
    let fresh = needs
        .into_iter()
        .filter(|n| n["identity"].as_str().is_some_and(|i| !seen.contains(i)))
        .collect();
    *seen = now;
    fresh
}

/// A sign-in notification's words: the service, and that Reconnect is one click.
pub fn signin_notice(n: &Value) -> (String, String) {
    let service = n["service"].as_str().unwrap_or("A service");
    let mut name = service.to_owned();
    if let Some(first) = name.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    (
        format!("Reconnect {name}"),
        "Agents can't use it until you sign in again. Click to reconnect.".to_owned(),
    )
}

/// The calls in `view` whose numbers aren't in `seen`, then `seen` updated to the calls now waiting.
pub fn new_since(seen: &mut BTreeSet<u64>, view: &Value) -> Vec<Value> {
    let waiting = view["waiting"].as_array().cloned().unwrap_or_default();
    let now: BTreeSet<u64> = waiting.iter().filter_map(|w| w["n"].as_u64()).collect();
    let fresh = waiting
        .into_iter()
        .filter(|w| w["n"].as_u64().is_some_and(|n| !seen.contains(&n)))
        .collect();
    *seen = now;
    fresh
}

/// A notification's words for a new call: the tool and the service, never the agent's arguments
/// (a notification can show on a locked screen, T3).
pub fn notice(w: &Value) -> (String, String) {
    let tool = w["tool"].as_str().unwrap_or("a tool");
    let service = w["service"].as_str().unwrap_or("a service");
    (
        "An agent is waiting for your answer".to_owned(),
        format!(
            "It wants to run {tool} on {service}. Open the app to allow it once or deny it. No answer in 2 minutes is a no."
        ),
    )
}

/// One look at the list, now.
pub fn list(data: &Path, exe: &Path) -> Value {
    #[cfg(unix)]
    {
        match client::Client::connect(data, "app")
            .and_then(|mut c| c.call("approvals.list", json!({})))
        {
            Ok(a) => listed(&a, exe),
            Err(e) => refused(&e, exe),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = data;
        refused(
            "the access process isn't built for Windows yet (item 17)",
            exe,
        )
    }
}

/// Answers call `n`. Ok(false) when it's no longer waiting (answered elsewhere, or out of time).
pub fn answer(data: &Path, n: u64, allow: bool) -> Result<bool, String> {
    #[cfg(unix)]
    {
        let a = client::Client::connect(data, "app")?
            .call("approvals.answer", json!({"n": n, "allow": allow}))?;
        Ok(a["answered"].as_bool().unwrap_or(false))
    }
    #[cfg(not(unix))]
    {
        let _ = (data, n, allow);
        Err("the access process isn't built for Windows yet (item 17)".into())
    }
}

/// Follows the list for the window: `send` gets every view that differs from the last one sent.
/// Between tries it waits with `pause` (which may return early, when the window got through).
/// Returns only when `stop` says so.
pub fn follow(
    data: &Path,
    exe: &Path,
    mut send: impl FnMut(&Value),
    pause: impl Fn(Duration),
    stop: impl Fn() -> bool,
) {
    let mut last = Value::Null;
    let mut put = |v: Value| {
        if v != last {
            send(&v);
            last = v;
        }
    };
    while !stop() {
        let reach = watch(data, exe, &mut put, &stop);
        if !stop() {
            pause(reach.retry());
        }
    }
}

/// One connection's watches, until it fails. Returns where the app stands then.
fn watch(data: &Path, exe: &Path, put: &mut impl FnMut(Value), stop: &impl Fn() -> bool) -> Reach {
    #[cfg(unix)]
    {
        let mut c = match client::Client::connect(data, "app") {
            Ok(c) => c,
            Err(e) => {
                put(refused(&e, exe));
                return reach_of(&e);
            }
        };
        if c.set_wait(Duration::from_secs(WATCH_S + 10)).is_err() {
            return Reach::Off;
        }
        // The first watch answers at once (no version is 0 after a call was added).
        let mut after = u64::MAX;
        while !stop() {
            match c.call("approvals.list", json!({"after": after, "wait_s": WATCH_S})) {
                Ok(a) => {
                    after = a["version"].as_u64().unwrap_or(0);
                    put(listed(&a, exe));
                }
                Err(e) => {
                    put(refused(&e, exe));
                    return reach_of(&e);
                }
            }
        }
        Reach::Ready
    }
    #[cfg(not(unix))]
    {
        let _ = (data, stop);
        put(refused(
            "the access process isn't built for Windows yet (item 17)",
            exe,
        ));
        Reach::NotRegistered
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use sy_access::approvals::{Approvals, Outcome, Request};
    use sy_access::daemon::{Ctx, Registry, Role};

    fn me() -> std::path::PathBuf {
        std::env::current_exe().unwrap().canonicalize().unwrap()
    }

    /// A real access process in a folder of its own; its list is returned to add calls to.
    fn access(data: &Path) -> Arc<Approvals> {
        let approvals: Arc<Approvals> = Default::default();
        let ctx = Ctx {
            data: data.to_path_buf(),
            device: None,
            hostname: String::new(),
            gh: "gh".into(),
            tokens: Default::default(),
            approvals: approvals.clone(),
            prompt: sy_access::daemon::no_prompt,
        };
        sy_access::daemon::transport::start(ctx).unwrap();
        approvals
    }

    fn ask(a: &Approvals, tool: &str) -> u64 {
        a.add(
            Request::new(
                "linear",
                "linear-personal",
                tool,
                &json!({"title": "Ship it"}),
            ),
            Duration::from_secs(30),
        )
    }

    #[test]
    fn a_stopped_access_process_reads_as_off_with_its_fix() {
        let d = tempfile::tempdir().unwrap();
        let v = list(d.path(), &me());
        assert_eq!(v["reach"], "off");
        assert!(
            v["fix"].as_str().unwrap().contains("sy-access serve"),
            "{v}"
        );
        assert_eq!(v["waiting"], json!([]));
    }

    #[test]
    fn a_helper_caller_still_cant_list_or_answer() {
        // The test program stands in for an agent's `sy`: registered as a helper.
        let d = tempfile::tempdir().unwrap();
        Registry::register(d.path(), &me(), Role::Helper).unwrap();
        let a = access(d.path());
        let n = ask(&a, "create_issue");
        let v = list(d.path(), &me());
        assert_eq!(v["reach"], "not_registered", "{v}");
        assert!(
            v["reason"]
                .as_str()
                .unwrap()
                .contains("isn't for the helper role")
        );
        assert!(
            v["fix"].as_str().unwrap().contains("sy-access register ui"),
            "{v}"
        );
        assert_eq!(v["waiting"], json!([]), "nothing leaks to a helper");
        let e = answer(d.path(), n, true).unwrap_err();
        assert!(e.contains("isn't for the helper role"), "{e}");
        assert!(!a.in_the_app(n), "the call is still waiting, unanswered");
    }

    #[test]
    fn an_unregistered_app_is_told_how_to_register() {
        let d = tempfile::tempdir().unwrap();
        let _a = access(d.path());
        let v = list(d.path(), &me());
        assert_eq!(v["reach"], "not_registered", "{v}");
        assert!(
            v["fix"]
                .as_str()
                .unwrap()
                .contains(&me().display().to_string())
        );
    }

    #[test]
    fn the_app_as_the_ui_role_follows_the_list_and_answers() {
        let d = tempfile::tempdir().unwrap();
        Registry::register(d.path(), &me(), Role::Ui).unwrap();
        let a = access(d.path());
        assert_eq!(list(d.path(), &me())["reach"], "ready");
        // The watch: the first view is empty, the next one has the new call in it.
        let (tx, rx) = std::sync::mpsc::channel::<Value>();
        let stop = Arc::new(AtomicBool::new(false));
        let (data, s) = (d.path().to_path_buf(), stop.clone());
        let follower = std::thread::spawn(move || {
            follow(
                &data,
                &me(),
                |v| tx.send(v.clone()).unwrap(),
                std::thread::sleep,
                || s.load(Ordering::SeqCst),
            );
        });
        let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            (
                first["reach"].as_str(),
                first["waiting"].as_array().map(Vec::len)
            ),
            (Some("ready"), Some(0))
        );
        let n = ask(&a, "create_issue");
        let next = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let w = &next["waiting"][0];
        assert_eq!(w["n"], n);
        assert_eq!(
            (
                w["tool"].as_str(),
                w["service"].as_str(),
                w["identity"].as_str()
            ),
            (
                Some("create_issue"),
                Some("linear"),
                Some("linear-personal")
            )
        );
        assert!(w["arguments"].as_str().unwrap().contains("Ship it"));
        assert!(w["refused_in"].as_u64().unwrap() <= 30);
        assert!(a.in_the_app(n), "the access process knows the app has it");
        // A new call shows once; the notification names the tool, never the arguments.
        let mut seen = BTreeSet::new();
        let fresh = new_since(&mut seen, &next);
        assert_eq!(fresh.len(), 1);
        assert!(new_since(&mut seen, &next).is_empty());
        let (_, body) = notice(&fresh[0]);
        assert!(
            body.contains("create_issue on linear") && !body.contains("Ship it"),
            "{body}"
        );
        // The answer goes through the access process, which records where it came from.
        let b = a.clone();
        let waiter = std::thread::spawn(move || b.wait_for(n));
        assert!(answer(d.path(), n, false).unwrap());
        assert_eq!(
            waiter.join().unwrap(),
            (Outcome::Denied, "in the app".to_owned())
        );
        assert!(!answer(d.path(), n, true).unwrap(), "an answer counts once");
        // The finished call leaves the window's list.
        let done = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(done["waiting"], json!([]));
        stop.store(true, Ordering::SeqCst);
        ask(&a, "wake_the_watch");
        follower.join().unwrap();
    }

    #[test]
    fn refusals_read_as_where_the_app_stands() {
        assert_eq!(reach_of(client::NOT_RUNNING), Reach::Off);
        assert_eq!(
            reach_of(&format!("{} (Operation not permitted)", client::BLOCKED)),
            Reach::Blocked
        );
        assert_eq!(
            reach_of("/x/app isn't a registered helper"),
            Reach::NotRegistered
        );
        assert_eq!(
            reach_of("/x/app has changed since it was registered"),
            Reach::NotRegistered
        );
        assert_eq!(
            reach_of("approvals.list isn't for the helper role"),
            Reach::NotRegistered
        );
        assert!(
            Reach::NotRegistered.retry() >= Duration::from_secs(3600),
            "a refused caller is logged each try"
        );
        assert!(Reach::Off.retry() < Reach::NotRegistered.retry());
    }
}

#[cfg(test)]
mod signin_tests {
    use super::*;

    #[test]
    fn a_new_sign_in_need_reaches_the_window_and_notifies_once() {
        let exe = Path::new("/x/sy-app");
        let answer = json!({"version": 3, "waiting": [], "signins": [
            {"identity": "linear-personal", "service": "linear", "reason": "no token", "since": 10}]});
        let v = listed(&answer, exe);
        assert_eq!(v["signins"][0]["identity"], "linear-personal");
        let mut seen = BTreeSet::new();
        assert_eq!(new_signins(&mut seen, &v).len(), 1);
        assert!(new_signins(&mut seen, &v).is_empty(), "once");
        // Signed in: gone from the list, so a later need notifies again.
        let gone = listed(&json!({"version": 4, "waiting": []}), exe);
        assert_eq!(gone["signins"], json!([]));
        assert!(new_signins(&mut seen, &gone).is_empty());
        assert_eq!(new_signins(&mut seen, &v).len(), 1);
        let (title, body) = signin_notice(&v["signins"][0]);
        assert_eq!(title, "Reconnect Linear");
        assert!(body.contains("sign in again"), "{body}");
    }
}
