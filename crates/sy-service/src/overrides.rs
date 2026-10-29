//! Sean's gate overrides, for the History place: the workspace's signed ledger
//! (`02-shared-references/gate-overrides.jsonl`, written by `09-tools/gate_override.py`) and the
//! local receipts of overrides refused or used. Read-only. Each ledger line is checked against the
//! tracked signers with `ssh-keygen -Y verify`, the same check the workspace's CI runs.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Map, Value};

pub const LEDGER: &str = "02-shared-references/gate-overrides.jsonl";
pub const SIGNERS: &str = "02-shared-references/override-signers";
pub const RECEIPTS: &str = ".workspace/state/receipts.jsonl";
const NAMESPACE: &str = "ws-gate-override";

/// One file an override let through: the H25 rule and how many hits above what was allowed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OverrideItem {
    pub path: String,
    pub rule: String,
    pub count: u32,
}

/// The commit that added an override's line, and its address on the web when the workspace has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OverrideCommit {
    pub sha: String,
    pub at: String,
    pub subject: String,
    pub url: Option<String>,
}

/// One override Sean authorised: what, why (his words), who and when, and whether its line verifies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Override {
    pub id: String,
    /// The gate: `H25` (the employer-substance scan) or `GATE` (the pre-push hold).
    pub gate: String,
    pub items: Vec<OverrideItem>,
    /// Sean's words, with any employer reference masked.
    pub reason: String,
    pub reason_masked: bool,
    pub at: String,
    pub device: String,
    pub surface: String,
    pub session: Option<String>,
    /// `prompt-hook` (typed in chat, confirmed in the app) or `terminal`.
    pub via: String,
    /// True when the line's signature checks out against the tracked signers.
    pub verified: bool,
    pub verify_note: String,
    pub commit: Option<OverrideCommit>,
}

/// A local receipt: an override applied, used at a push, or refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OverrideEvent {
    pub at: String,
    pub gate: Option<String>,
    /// `override-applied`, `override`, `refused`, `bypass` or `bypass-refused`.
    pub result: String,
    pub reason: Option<String>,
    pub session: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Overrides {
    /// Newest first.
    pub overrides: Vec<Override>,
    /// This device's receipts, newest first (never synced).
    pub events: Vec<OverrideEvent>,
}

fn s(v: &Map<String, Value>, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_owned()
}

fn opt(v: &Map<String, Value>, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_owned)
}

/// The bytes the line was signed over: the object without `sig`, keys sorted, no spaces, UTF-8
/// as written (Python's `json.dumps(sort_keys=True, separators=(",", ":"), ensure_ascii=False)`).
pub fn canonical(line: &Map<String, Value>) -> String {
    let mut m = line.clone();
    m.remove("sig");
    // serde_json's map is ordered by key, so this matches sort_keys.
    serde_json::to_string(&Value::Object(m)).unwrap_or_default()
}

fn verify(line: &Map<String, Value>, signers: &str) -> (bool, String) {
    let (Some(sig), Some(dev)) = (opt(line, "sig"), opt(line, "device")) else {
        return (false, "unsigned".into());
    };
    if sig.trim().is_empty() {
        return (false, "unsigned".into());
    }
    if signers
        .lines()
        .all(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
    {
        return (false, "no signers declared".into());
    }
    let dir = std::env::temp_dir().join(format!("sy-override-{}", std::process::id()));
    if std::fs::create_dir_all(&dir).is_err() {
        return (false, "could not check".into());
    }
    let (sf, af) = (dir.join("sig"), dir.join("allowed"));
    if std::fs::write(&sf, &sig).is_err() || std::fs::write(&af, signers).is_err() {
        return (false, "could not check".into());
    }
    let child = Command::new("ssh-keygen")
        .args(["-Y", "verify", "-f"])
        .arg(&af)
        .args(["-I", &dev, "-n", NAMESPACE, "-s"])
        .arg(&sf)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let ok = match child {
        Ok(mut c) => {
            if let Some(mut i) = c.stdin.take() {
                let _ = i.write_all(canonical(line).as_bytes());
            }
            c.wait().map(|st| st.success()).unwrap_or(false)
        }
        Err(_) => return (false, "ssh-keygen not found".into()),
    };
    let _ = std::fs::remove_dir_all(&dir);
    if ok {
        (true, "ok".into())
    } else {
        (false, format!("signature does not verify for {dev}"))
    }
}

fn commit_of(root: &Path, id: &str, web: Option<&str>) -> Option<OverrideCommit> {
    let out = crate::project::run(
        Command::new("git").arg("-C").arg(root).args([
            "log",
            "-n1",
            "--format=%H%x09%cI%x09%s",
            "-S",
            id,
            "--",
            LEDGER,
        ]),
        Duration::from_secs(5),
    )
    .ok()?;
    let mut parts = out.trim().splitn(3, '\t');
    let sha = parts.next().filter(|x| !x.is_empty())?.to_owned();
    let at = parts.next().unwrap_or("").to_owned();
    let subject = parts.next().unwrap_or("").to_owned();
    let url = web.map(|b| format!("{}{sha}", b.replace("/blob/", "/commit/")));
    Some(OverrideCommit {
        sha,
        at,
        subject,
        url,
    })
}

/// The ledger lines as overrides, verified, newest first. `signers` is the tracked signers file.
pub fn parse_ledger(text: &str, signers: &str) -> Vec<(Override, Map<String, Value>)> {
    let mut out = Vec::new();
    for ln in text.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(Value::Object(m)) = serde_json::from_str::<Value>(ln) else {
            continue;
        };
        let items = m
            .get("items")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_object)
                    .map(|i| OverrideItem {
                        path: s(i, "path"),
                        rule: s(i, "rule"),
                        count: i.get("count").and_then(Value::as_u64).unwrap_or(0) as u32,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (verified, verify_note) = verify(&m, signers);
        out.push((
            Override {
                id: s(&m, "id"),
                gate: s(&m, "gate"),
                items,
                reason: s(&m, "reason"),
                reason_masked: m
                    .get("reason_masked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                at: s(&m, "at"),
                device: s(&m, "device"),
                surface: s(&m, "surface"),
                session: opt(&m, "session"),
                via: opt(&m, "via").unwrap_or_else(|| "prompt-hook".into()),
                verified,
                verify_note,
                commit: None,
            },
            m,
        ));
    }
    out.sort_by(|a, b| b.0.at.cmp(&a.0.at));
    out
}

/// This device's override receipts (gate overrides and pre-push bypasses), newest first.
pub fn parse_receipts(text: &str) -> Vec<OverrideEvent> {
    let mut out: Vec<OverrideEvent> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|v| v.as_object().cloned())
        .filter(|m| {
            matches!(
                m.get("action_class").and_then(Value::as_str),
                Some("gate-override" | "gate-bypass")
            )
        })
        .map(|m| {
            let verdict = m.get("verdict").and_then(Value::as_object);
            OverrideEvent {
                at: s(&m, "ts"),
                gate: opt(&m, "gate").or_else(|| {
                    (m.get("action_class").and_then(Value::as_str) == Some("gate-bypass"))
                        .then(|| "GATE".to_owned())
                }),
                result: verdict
                    .and_then(|v| v.get("result"))
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_owned(),
                reason: opt(&m, "reason").or_else(|| verdict.and_then(|v| opt(v, "reason"))),
                session: opt(&m, "session"),
            }
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

/// Everything the History place shows about overrides in the workspace at `root`.
pub fn list(root: &Path) -> Overrides {
    let read = |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap_or_default();
    let web = crate::project::web_base(root).map(|w| w.blob);
    let overrides = parse_ledger(&read(LEDGER), &read(SIGNERS))
        .into_iter()
        .map(|(mut o, _)| {
            o.commit = commit_of(root, &o.id, web.as_deref());
            o
        })
        .collect();
    Overrides {
        overrides,
        events: parse_receipts(&read(RECEIPTS)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_matches_python_sort_keys_and_drops_the_signature() {
        let m: Map<String, Value> = serde_json::from_str(
            r#"{"sig":"x","gate":"H25","at":"t","items":[{"rule":"emp-slug","path":"a.md","count":1}],"reason":"Unicron é"}"#,
        )
        .unwrap();
        assert_eq!(
            canonical(&m),
            r#"{"at":"t","gate":"H25","items":[{"count":1,"path":"a.md","rule":"emp-slug"}],"reason":"Unicron é"}"#
        );
    }

    #[test]
    fn an_unsigned_line_is_listed_but_never_verified() {
        let rows = parse_ledger(
            r#"{"id":"ovr-1","gate":"H25","items":[{"path":"a.md","rule":"emp-slug","count":2}],"reason":"mine","at":"2026-10-29T15:00:00Z","device":"d","surface":"claude-code","sig":""}"#,
            "d namespaces=\"ws-gate-override\" ssh-ed25519 AAAA\n",
        );
        assert_eq!(rows.len(), 1);
        let o = &rows[0].0;
        assert_eq!((o.gate.as_str(), o.items[0].count), ("H25", 2));
        assert!(!o.verified);
        assert_eq!(o.verify_note, "unsigned");
    }

    #[test]
    fn receipts_keep_only_override_rows_newest_first() {
        let ev = parse_receipts(concat!(
            r#"{"ts":"2026-10-29T10:00:00Z","action_class":"gate-override","gate":"H25","verdict":{"result":"refused","reason":"no live grant"}}"#,
            "\n",
            r#"{"ts":"2026-10-29T11:00:00Z","action_class":"close-out","verdict":{"result":"ok"}}"#,
            "\n",
            r#"{"ts":"2026-10-29T12:00:00Z","action_class":"gate-bypass","verdict":{"result":"bypass","reason":"CI down"}}"#,
        ));
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].gate.as_deref(), Some("GATE"));
        assert_eq!(ev[1].reason.as_deref(), Some("no live grant"));
    }
}
