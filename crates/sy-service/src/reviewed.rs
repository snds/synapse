//! Every write as a proposal with review context and an evaluator record (Stage L item L1.5, X3).
//!
//! The pieces the service's proposal makers share: Synapse's MCP tools, the agent-fix runs, the
//! sources' listener. Each saves its proposal with [`sy_write::store::Meta`]:
//!
//! - **Review context** ([`review`]): plan 12's, built when the proposal is made: the router's
//!   parts for any change, and a harness's own parts (what changes, where it relaxes the gate,
//!   which runs it would change) when it writes a harness.
//! - **An evaluator record** ([`record`]): plan 16's guess, test and window, with the change's
//!   origin (`adopt`, `combine`, `correct`, `drift` or `grow`) and who made it. It becomes a
//!   change-ledger row when the proposal is applied ([`sy_write::ledger`]).
//!
//! Applying and undoing go through [`apply`] and [`undo`], which write and close that row.

use std::path::Path;

use serde_json::Value;
use sy_model::layout::Layout;
use sy_write::store::{Record, Review, Saved};
use sy_write::{Applied, Proposal, Refused};

/// The surface every row Synapse records names.
pub const SURFACE: &str = "synapse";

/// This machine, as a ledger row names it.
pub fn device() -> String {
    #[cfg(unix)]
    let host = nix::unistd::gethostname()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    #[cfg(not(unix))]
    let host = std::env::var("COMPUTERNAME").unwrap_or_default();
    let host = host.trim().trim_end_matches(".local").to_owned();
    if host.is_empty() {
        "this-device".to_owned()
    } else {
        host
    }
}

/// Who made a proposal, as a ledger row names it: Synapse, the agent app's family (its name from
/// the MCP handshake, or `synapse` for Synapse's own work), and this device.
pub fn who(agent: Option<&str>) -> sy_harness::steward::Who {
    let family: String = agent
        .unwrap_or(SURFACE)
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let family = family.trim_matches('-');
    sy_harness::steward::Who {
        surface: SURFACE.to_owned(),
        family: if family.is_empty() {
            SURFACE.to_owned()
        } else {
            family.to_owned()
        },
        device: device(),
    }
}

/// A record for a proposal Synapse makes itself, with no agent's guess: its test is `none`, so
/// only the owner can close its row (plan 16 §3).
pub fn own_record(origin: &str, class: &str, guess: &str, window_days: u32) -> Record {
    let w = who(None);
    Record {
        origin: origin.to_owned(),
        class: class.to_owned(),
        guess: guess.to_owned(),
        test: serde_json::json!({"type": "none"}),
        window_days,
        surface: w.surface,
        family: w.family,
        device: w.device,
        fires: None,
        window_sessions: None,
        baseline: None,
        note: None,
        ledger_id: None,
        ledger_ts: None,
    }
}

/// Plan 12's review context for a proposal, against the workspace as it is now. A proposal that
/// writes a harness gets the harness's own parts too. `runs` is where harness runs are kept.
pub fn review(
    root: &Path,
    layout: &Layout,
    runs: Option<&Path>,
    p: &Proposal,
    now: &str,
) -> Review {
    let edits: Vec<sy_route::review::Edit> = p
        .effective()
        .map(|c| sy_route::review::Edit {
            path: &c.path,
            before: &c.before,
            after: &c.after,
        })
        .collect();
    let mut context = sy_route::review::context(root, &edits);
    if sy_harness::review::touches_harness(&edits)
        && let Some(runs) = runs
        && let Ok(ws) = sy_harness::Workspace::open(root, layout.clone())
    {
        let runs = sy_harness::gate::Runs::at(runs);
        context = sy_harness::review::merge(
            context,
            sy_harness::review::context(&ws, &runs, &edits, now),
        );
    }
    let v = serde_json::to_value(&context).unwrap_or(Value::Null);
    Review::from_value(v).unwrap_or(Review {
        needed: context.needed,
        reason: context.reason,
        parts: Value::Array(vec![]),
    })
}

/// Now, in the change ledger's form: `YYYY-MM-DDTHH:MM:SSZ`.
pub fn ledger_now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Applies a saved proposal and writes its change-ledger row in the same write.
pub fn apply(
    root: &Path,
    saved: &mut Saved,
    quiet: std::time::Duration,
) -> Result<Applied, Refused> {
    sy_write::ledger::apply(root, saved, quiet, &ledger_now())
}

/// Undoes an applied proposal; its ledger row gets a closing verdict, never an edit.
pub fn undo(root: &Path, saved: &Saved) -> Result<(), Refused> {
    sy_write::ledger::undo(root, saved, &ledger_now())
}
