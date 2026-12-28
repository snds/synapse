//! `sy run -- <command>` (Stage 4, item 8): other command-line tools get their secret in their
//! own environment, from references like `JIRA_API_TOKEN=sy://jira-employer/token`, the way
//! 1Password's `op run` reads `op://` references.
//!
//! - **The rules still decide.** A reference names the identity you expect; `sy run` asks the
//!   access process for the context the command runs in (this folder's repo, or the service the
//!   identity is routed for), and places the token only if the rules give that same identity
//!   there. A reference can't pick an identity the rules wouldn't.
//! - **All or nothing:** one reference refused, unreadable or without a token here, and the
//!   command doesn't run.
//! - **Only the command's own process** gets the values; `sy run` prints none of them.
//!
//! References live in the environment for now. A per-project file of them (the access plan's
//! `[run.<tool>]`) is for later.

use crate::engine::{Request, Target, decide_in};
use crate::policy::{Policy, is_slug};
use crate::signin::Secret;
use std::path::Path;

pub const SCHEME: &str = "sy://";

/// One variable whose value is a reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub var: String,
    pub identity: String,
}

/// The references among these variables. Err: one that doesn't read.
pub fn references(vars: &[(String, String)]) -> Result<Vec<Reference>, String> {
    let mut out = vec![];
    for (var, value) in vars {
        let Some(rest) = value.strip_prefix(SCHEME) else {
            continue;
        };
        let (identity, field) = rest
            .split_once('/')
            .ok_or_else(|| format!("{var}: {value} isn't sy://<identity>/token"))?;
        if !is_slug(identity) {
            return Err(format!("{var}: {identity:?} isn't an identity's id"));
        }
        if field != "token" {
            return Err(format!(
                "{var}: sy run places an identity's token only (sy://{identity}/token), not {field:?}"
            ));
        }
        out.push(Reference {
            var: var.clone(),
            identity: identity.to_owned(),
        });
    }
    Ok(out)
}

/// The request to make for `identity` here: this repo's remotes first, then each service the
/// identity is routed for, then the device's default. The first the rules answer with
/// `identity` is the one. Err says what the rules give instead.
pub fn target_for(
    policy: &Policy,
    device: &str,
    identity: &str,
    remotes: &[String],
    workspace: Option<&str>,
) -> Result<Target, String> {
    let mut services: Vec<&str> = policy
        .routes
        .iter()
        .filter(|r| r.identity == identity)
        .filter_map(|r| r.service.as_deref())
        .collect();
    services.dedup();
    let candidates = remotes
        .iter()
        .map(|r| Target::Repo(r.clone()))
        .chain(services.iter().map(|s| Target::Service((*s).to_owned())))
        .chain(std::iter::once(Target::Default));
    let mut first_answer = None;
    for target in candidates {
        let d = decide_in(
            policy,
            &Request {
                target: target.clone(),
                remotes: remotes.to_vec(),
                device: device.to_owned(),
                surface: Some("terminal".into()),
                as_identity: None,
            },
            workspace,
        );
        if d.released() == Some(identity) {
            return Ok(target);
        }
        first_answer.get_or_insert(match &d.outcome {
            crate::engine::Outcome::Release { identity, .. } => format!("they give {identity}"),
            crate::engine::Outcome::Refuse { reason, .. } => reason.clone(),
        });
    }
    Err(format!(
        "the rules don't give {identity} here ({})",
        first_answer.unwrap_or_else(|| "nothing matched".into())
    ))
}

/// This machine's name, for the policy's device.
pub fn hostname() -> String {
    #[cfg(unix)]
    {
        nix::unistd::gethostname()
            .ok()
            .and_then(|h| h.into_string().ok())
            .unwrap_or_default()
    }
    #[cfg(not(unix))]
    {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    }
}

/// Each reference's token, from the access process. Err is the refusal; then nothing runs.
pub fn resolve(
    data: &Path,
    hostname: &str,
    cwd: &Path,
    refs: &[Reference],
) -> Result<Vec<(String, Secret)>, String> {
    if refs.is_empty() {
        return Ok(vec![]);
    }
    let policy = crate::daemon::load_policy(data)?;
    let device = crate::watch::device_id(&policy, hostname).ok_or_else(|| {
        format!("no device in the policy has this machine's hostname ({hostname})")
    })?;
    let remotes = crate::policy::remotes_in(cwd).unwrap_or_default();
    let workspace = crate::workspaces::class_of(data, cwd)?;
    let mut out = vec![];
    for r in refs {
        let target = target_for(
            &policy,
            &device,
            &r.identity,
            &remotes,
            workspace.as_deref(),
        )
        .map_err(|e| format!("{}: {e}", r.var))?;
        let params = crate::workspaces::with_folder(
            serde_json::json!({
                "target": target,
                "remotes": remotes,
                "surface": "terminal",
            }),
            data,
            cwd,
        );
        match crate::doors::ask(data, "run", params) {
            crate::doors::Answer::Release {
                identity, token, ..
            } if identity == r.identity => out.push((r.var.clone(), token)),
            crate::doors::Answer::Release { identity, .. } => {
                return Err(format!(
                    "{}: the access process gives {identity} here, not {}",
                    r.var, r.identity
                ));
            }
            crate::doors::Answer::Refuse { reason, fix } => {
                return Err(format!(
                    "{}: {}",
                    r.var,
                    crate::doors::sentence(&reason, &fix)
                ));
            }
        }
    }
    Ok(out)
}
