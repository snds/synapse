//! Sign-ins that are about to run out (tray design G5). The Linear app token has no refresh token,
//! so the mirror stops on the day it ends unless someone signs in again. A week ahead, and again
//! once it has ended, the service says so once, in a notification that opens Settings. It reads only
//! the access process's own record (`linear.signin`): no token, no scope, nothing sent to Linear.

use serde_json::Value;

/// How far ahead to warn.
pub const WARN_DAYS: i64 = 7;
/// Where the warnings already given are kept, in the service's data folder.
const FILE: &str = "signin-warned.json";

/// A sign-in that ends soon, or has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ending {
    /// Which sign-in: `linear`.
    pub service: &'static str,
    /// When it ends (seconds since 1970).
    pub expires_at: i64,
    /// It has already ended.
    pub ended: bool,
}

impl Ending {
    /// One warning per stage: the week before, and after it ends. A new sign-in has a new date,
    /// so it warns again in its own time.
    pub fn key(&self) -> String {
        let stage = if self.ended { "ended" } else { "soon" };
        format!("{}:{}:{stage}", self.service, self.expires_at)
    }

    /// The event the service sends and notifies on.
    pub fn data(&self) -> Value {
        serde_json::json!({"service": self.service, "expires_at": self.expires_at, "ended": self.ended})
    }
}

/// What `linear.signin` said, read at `now` (seconds). Not signed in, or a token with no end,
/// says nothing: someone who never set up the mirror isn't asked to.
pub fn ending(service: &'static str, signin: &Value, now: i64) -> Option<Ending> {
    if signin["signed_in"].as_bool() != Some(true) {
        return None;
    }
    let expires_at = signin["expires_at"].as_i64()?;
    (expires_at - now <= WARN_DAYS * 86_400).then_some(Ending {
        service,
        expires_at,
        ended: expires_at <= now,
    })
}

/// The warnings already given.
fn warned(dir: &std::path::Path) -> Vec<String> {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Whether `e` is new, remembering it if so. Only the newest few keys are kept.
pub fn first_time(dir: &std::path::Path, e: &Ending) -> bool {
    let mut seen = warned(dir);
    let key = e.key();
    if seen.contains(&key) {
        return false;
    }
    seen.push(key);
    let keep = seen.len().saturating_sub(8);
    let seen = &seen[keep..];
    if let Ok(b) = serde_json::to_vec(seen) {
        let _ = std::fs::write(dir.join(FILE), b);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DAY: i64 = 86_400;

    #[test]
    fn warns_a_week_ahead_and_once_it_ends_but_not_before_or_unsigned() {
        let at = 100 * DAY;
        let s = json!({"signed_in": true, "expires_at": at});
        assert_eq!(ending("linear", &s, at - 8 * DAY), None);
        let soon = ending("linear", &s, at - 7 * DAY).unwrap();
        assert!(!soon.ended);
        assert!(ending("linear", &s, at).unwrap().ended);
        assert_eq!(
            ending(
                "linear",
                &json!({"signed_in": false, "expires_at": null}),
                at
            ),
            None
        );
        assert_eq!(
            ending(
                "linear",
                &json!({"signed_in": true, "expires_at": null}),
                at
            ),
            None
        );
    }

    #[test]
    fn each_stage_warns_once() {
        let d = tempfile::tempdir().unwrap();
        let s = json!({"signed_in": true, "expires_at": 100 * DAY});
        let soon = ending("linear", &s, 95 * DAY).unwrap();
        assert!(first_time(d.path(), &soon));
        assert!(!first_time(d.path(), &soon));
        let ended = ending("linear", &s, 101 * DAY).unwrap();
        assert!(first_time(d.path(), &ended));
        // A new sign-in, a new date: it warns again when its week comes.
        let renewed = ending(
            "linear",
            &json!({"signed_in": true, "expires_at": 190 * DAY}),
            185 * DAY,
        )
        .unwrap();
        assert!(first_time(d.path(), &renewed));
    }
}
