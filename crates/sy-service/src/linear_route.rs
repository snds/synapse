//! Warpcore's Linear mirror route (L8.12, Warpcore T3.2): the service carries each of the five
//! mirror calls to `sy linear-mirror <call>`, the registered `sy` beside it, which asks the access
//! process. The access process holds the Linear app token and makes the request, so neither this
//! service nor Warpcore ever sees it (Warpcore TX16).
//!
//! Two doors, both narrow:
//! - the local API, methods `linear.ensure_issue`, `linear.open_session`, `linear.activity`,
//!   `linear.plan`, `linear.status` and `linear.signin` (when the app's sign-in runs out, read-only),
//!   for a Warpcore beside Synapse;
//! - the remote listener, `POST /v1/linear/<call>`, for a Warpcore on another machine. Off unless
//!   `remote_linear` is `"on"` in settings, on top of everything the listener already checks.
//!
//! The calls' own checks (fields, sizes, and only issues the mirror filed) are the access
//! process's; this side only refuses names that aren't one of the six.

use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const CALLS: [&str; 6] = [
    "ensure_issue",
    "open_session",
    "activity",
    "plan",
    "status",
    "signin",
];

/// How long one call may take: the access process waits up to 10 s on Linear, a few requests per call.
const WAIT: Duration = Duration::from_secs(45);

/// Why a call failed, with the HTTP status the remote door answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub status: u16,
    pub message: String,
}

fn refused(status: u16, message: impl Into<String>) -> Refused {
    Refused {
        status,
        message: message.into(),
    }
}

/// Reads what `sy linear-mirror` said: a field problem is the caller's (400); anything else
/// (no app identity, no token, a refused issue, Linear down) is a refusal to wait out (403).
fn status_of(message: &str) -> u16 {
    let caller = [
        "is needed",
        "isn't a field",
        "must be",
        "is longer than",
        "isn't an id",
        "at most",
        "is https",
        "isn't JSON",
        "the description must",
    ];
    if caller.iter().any(|p| message.contains(p)) {
        400
    } else {
        403
    }
}

/// Runs `sy linear-mirror <call>` with `params` on stdin.
pub fn run_sy(sy: &std::path::Path, call: &str, params: &Value) -> Result<Value, String> {
    let mut child = Command::new(sy)
        .args(["linear-mirror", call])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't start sy ({e})"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(params.to_string().as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let started = Instant::now();
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(_) => break,
            None if started.elapsed() > WAIT => {
                let _ = child.kill();
                return Err("Linear took too long".into());
            }
            None => std::thread::sleep(Duration::from_millis(25)),
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        let said = said.trim().trim_start_matches("sy linear-mirror: ");
        return Err(if said.is_empty() {
            "sy linear-mirror failed".into()
        } else {
            said.to_owned()
        });
    }
    serde_json::from_slice(&out.stdout)
        .map_err(|_| "sy linear-mirror answered with something unreadable".into())
}

/// One mirror call through `run` (the real one is [`run_sy`] with the `sy` beside this service).
pub fn forward(
    call: &str,
    params: &Value,
    run: &dyn Fn(&str, &Value) -> Result<Value, String>,
) -> Result<Value, Refused> {
    if !CALLS.contains(&call) {
        return Err(refused(404, format!("{call} isn't a Linear mirror call")));
    }
    if !params.is_object() {
        return Err(refused(400, "params are an object"));
    }
    run(call, params).map_err(|m| refused(status_of(&m), m))
}

/// The real runner, or why there is none.
pub fn beside() -> Result<impl Fn(&str, &Value) -> Result<Value, String>, Refused> {
    let sy = crate::keeper::sy_beside()
        .ok_or_else(|| refused(503, "there's no sy beside the service"))?;
    Ok(move |call: &str, params: &Value| run_sy(&sy, call, params))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_five_calls_go_through() {
        let ok = |_: &str, _: &Value| Ok(json!({"issue_id": "iss-1"}));
        assert_eq!(
            forward("ensure_issue", &json!({}), &ok).unwrap()["issue_id"],
            "iss-1"
        );
        assert_eq!(forward("query", &json!({}), &ok).unwrap_err().status, 404);
        assert_eq!(forward("status", &json!([]), &ok).unwrap_err().status, 400);
    }

    #[test]
    fn says_whose_problem_a_failure_is() {
        let bad =
            |_: &str, _: &Value| Err::<Value, _>("status must be one of todo, working".to_owned());
        assert_eq!(forward("status", &json!({}), &bad).unwrap_err().status, 400);
        let unsigned =
            |_: &str, _: &Value| Err::<Value, _>("linear-app has no token here yet".to_owned());
        assert_eq!(
            forward("status", &json!({}), &unsigned).unwrap_err().status,
            403
        );
    }

    #[cfg(unix)]
    #[test]
    fn carries_the_call_to_sy_and_back() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let sy = d.path().join("sy");
        // A stand-in sy: echoes its call and stdin back as the answer.
        std::fs::write(
            &sy,
            "#!/bin/sh\nread -r body\nprintf '{\"call\":\"%s\",\"got\":%s}' \"$2\" \"$body\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&sy, std::fs::Permissions::from_mode(0o755)).unwrap();
        let a = run_sy(
            &sy,
            "status",
            &json!({"issue_id": "iss-1", "status": "done"}),
        )
        .unwrap();
        assert_eq!(
            a,
            json!({"call": "status", "got": {"issue_id": "iss-1", "status": "done"}})
        );
        std::fs::write(&sy, "#!/bin/sh\necho 'sy linear-mirror: that issue isn'\\''t one the mirror filed' >&2\nexit 1\n").unwrap();
        assert_eq!(
            run_sy(&sy, "status", &json!({})).unwrap_err(),
            "that issue isn't one the mirror filed"
        );
    }
}
