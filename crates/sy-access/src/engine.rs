//! The rule engine (Stage 4, item 3): one request in, one decision out, with every step written
//! down so `sy access explain` and the Rule tester can show the reasoning. No OS code and no
//! secret: it decides *which* identity, never hands over a credential (that's item 4's job).
//!
//! The order, from [how a request is matched](../../../docs/plan/access/03-how-it-works.md#how-a-request-is-matched):
//! find the context, classify the repo by **all** its remotes, pick the most specific rule,
//! check walls and limits, then release or refuse. Anything unmatched, unknown or ambiguous is
//! refused: the engine fails closed.

use crate::policy::{
    OPEN_CLASS, Pattern, Policy, Remote, RepoRef, WallKind, parse_remote, parse_within,
    presence_window,
};
use serde::Serialize;
use std::collections::BTreeSet;

/// What a tool is asking for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "kind", content = "value")]
pub enum Target {
    /// A credential for a repo URL (git's helper, `gh -R`, `sy ssh`).
    Repo(String),
    /// A service by name (`linear`, `jira`), for the gateway or `sy run`.
    Service(String),
    /// No repo and no service: the device's default identity (`gh api user` outside a repo).
    Default,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Request {
    pub target: Target,
    /// Every remote of the repo the request comes from (fetch and push URLs). Empty: not in a repo.
    pub remotes: Vec<String>,
    pub device: String,
    /// The calling surface, such as `claude-code` or `claude-desktop@work`. None: unknown.
    pub surface: Option<String>,
    /// `sy as <identity>`: an override, which still never crosses a wall and always needs presence.
    pub as_identity: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "outcome")]
pub enum Outcome {
    Release {
        identity: String,
        /// Touch ID or Hello first: always for an override, otherwise per the identity's `presence`.
        presence: bool,
        /// Minutes a presence check stays good; None when presence isn't needed or is asked every time.
        presence_window_minutes: Option<u32>,
        #[serde(rename = "override")]
        overridden: bool,
    },
    Refuse {
        /// One plain sentence for the tool.
        reason: String,
        /// What you can do about it.
        fix: String,
        /// The wall it would have crossed, if that's why.
        #[serde(skip_serializing_if = "Option::is_none")]
        wall: Option<WallKind>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub step: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decision {
    pub outcome: Outcome,
    pub steps: Vec<Step>,
}

impl Decision {
    pub fn released(&self) -> Option<&str> {
        match &self.outcome {
            Outcome::Release { identity, .. } => Some(identity),
            Outcome::Refuse { .. } => None,
        }
    }
}

struct Trace(Vec<Step>);

impl Trace {
    fn note(&mut self, step: &'static str, detail: impl Into<String>) {
        self.0.push(Step {
            step,
            detail: detail.into(),
        });
    }
    fn refuse(
        mut self,
        reason: impl Into<String>,
        fix: impl Into<String>,
        wall: Option<WallKind>,
    ) -> Decision {
        let reason = reason.into();
        self.note("refuse", reason.clone());
        Decision {
            outcome: Outcome::Refuse {
                reason,
                fix: fix.into(),
                wall,
            },
            steps: self.0,
        }
    }
}

/// The most specific repo route matching `r`. A checked policy has at most one at the top
/// (patterns of equal specificity that match one repo are equal, and the checker refuses
/// duplicates); an unchecked one with two that disagree is an error here, never a coin toss.
pub fn repo_route<'p>(
    policy: &'p Policy,
    r: &RepoRef,
) -> Result<Option<(Pattern, &'p str)>, String> {
    let hits: Vec<(Pattern, &str)> = policy
        .repo_routes()
        .into_iter()
        .filter(|(_, p, _)| p.matches(r))
        .map(|(_, p, id)| (p, id))
        .collect();
    let Some(top) = hits.iter().map(|(p, _)| p.specificity()).max() else {
        return Ok(None);
    };
    let best: Vec<&(Pattern, &str)> = hits
        .iter()
        .filter(|(p, _)| p.specificity() == top)
        .collect();
    let ids: BTreeSet<&str> = best.iter().map(|(_, id)| *id).collect();
    if ids.len() > 1 {
        return Err(format!(
            "two equally specific rules match {r} ({})",
            ids.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(best.first().map(|(p, id)| (p.clone(), *id)))
}

/// Which class a set of repos is in: the class of every route their remotes match, where any
/// class but the open one takes the whole repo. Ok(None): no remote matched a route.
pub fn classify(policy: &Policy, repos: &[RepoRef]) -> Result<Option<String>, String> {
    let mut classes = BTreeSet::new();
    for r in repos {
        if let Some((_, id)) = repo_route(policy, r)? {
            let Some(i) = policy.identity(id) else {
                return Err(format!(
                    "the route for {r} names an identity that isn't defined ({id})"
                ));
            };
            classes.insert(i.class.clone());
        }
    }
    let walled: Vec<&String> = classes.iter().filter(|c| *c != OPEN_CLASS).collect();
    match walled.as_slice() {
        [] => Ok(classes.into_iter().next()),
        [one] => Ok(Some((*one).clone())),
        many => Err(format!(
            "its remotes belong to {} classes ({}), so no identity may serve it",
            many.len(),
            many.iter()
                .map(|c| c.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Decides one request. Pure: the same policy and request always give the same decision.
pub fn decide(policy: &Policy, req: &Request) -> Decision {
    let mut t = Trace(vec![]);

    // 0. The device.
    let Some(device) = policy.device(&req.device) else {
        return t.refuse(
            format!("this device ({}) isn't in the policy", req.device),
            "add it under [[devices]], with the classes it may hold",
            None,
        );
    };
    t.note(
        "device",
        format!("{} allows {}", device.id, device.classes.join(", ")),
    );

    // 1. The context: every remote of the repo the request comes from.
    let mut repos = vec![];
    for url in &req.remotes {
        match parse_remote(url) {
            Ok(Remote::Repo(r)) => repos.push(r),
            Ok(Remote::Local) => t.note(
                "context",
                format!("{url} is a local path; it needs no credential"),
            ),
            Err(e) => {
                return t.refuse(
                    format!("a remote of this repo can't be read: {e}"),
                    "fix the remote's URL, or remove it",
                    None,
                );
            }
        }
    }
    repos.sort();
    repos.dedup();
    let target = match &req.target {
        Target::Repo(url) => match parse_remote(url) {
            Ok(Remote::Repo(r)) => Some(r),
            Ok(Remote::Local) => {
                return t.refuse(
                    format!("{url} is a local path"),
                    "a local path needs no credential",
                    None,
                );
            }
            Err(e) => {
                return t.refuse(
                    format!("the target can't be read: {e}"),
                    "check the URL",
                    None,
                );
            }
        },
        _ => None,
    };
    // Outside a repo (a clone, `gh -R` from anywhere), the target itself is the context.
    let in_repo = !repos.is_empty();
    let context_repos: Vec<RepoRef> = if in_repo {
        repos.clone()
    } else {
        target.iter().cloned().collect()
    };
    if in_repo {
        t.note(
            "context",
            format!(
                "a repo with {}",
                context_repos
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    } else if let Some(r) = &target {
        t.note(
            "context",
            format!("not in a repo; the target {r} is the context"),
        );
    } else {
        t.note("context", "not in a repo");
    }

    // 2. Classify the repo by all its remotes.
    let class = match classify(policy, &context_repos) {
        Ok(c) => c,
        Err(e) => {
            return t.refuse(
                format!("this repo can't be classified: {e}"),
                "remove the remote that doesn't belong",
                None,
            );
        }
    };
    match &class {
        Some(c) => t.note("classify", format!("the repo is {c}")),
        None if !context_repos.is_empty() => {
            t.note("classify", "no route matches any of its remotes")
        }
        None => {}
    }

    // 3. Pick the rule (or take the override).
    let overridden = req.as_identity.is_some();
    let chosen: String = if let Some(id) = &req.as_identity {
        t.note(
            "rule",
            format!("`sy as {id}`: an override, logged, and it needs presence"),
        );
        id.clone()
    } else {
        match &req.target {
            Target::Repo(_) => {
                let r = target.as_ref().expect("a repo target parsed above");
                match repo_route(policy, r) {
                    Err(e) => {
                        return t.refuse(
                            e,
                            "make one rule more specific; `sy access check` names them",
                            None,
                        );
                    }
                    Ok(Some((p, id))) => {
                        t.note("rule", format!("{p} → {id}"));
                        id.to_owned()
                    }
                    Ok(None) => {
                        return t.refuse(
                            format!("no rule covers {r}"),
                            format!("add a route that matches {r}, or use `sy as` for this once"),
                            None,
                        );
                    }
                }
            }
            Target::Service(s) => {
                // Service routes for `s`; one with `where` applies only when a context repo matches it.
                let mut best: Vec<(u8, Option<Pattern>, &str)> = vec![];
                for r in policy
                    .routes
                    .iter()
                    .filter(|r| r.service.as_deref() == Some(s.as_str()))
                {
                    let w = match r.within.as_deref().map(parse_within) {
                        Some(Ok(p)) => Some(p),
                        Some(Err(_)) => continue, // the checker reports it; never matches
                        None => None,
                    };
                    let applies = w
                        .as_ref()
                        .is_none_or(|p| context_repos.iter().any(|c| p.matches(c)));
                    if applies {
                        let spec = w.as_ref().map_or(0, Pattern::specificity);
                        best.push((spec, w, &r.identity));
                    }
                }
                let top = best.iter().map(|b| b.0).max();
                let winners: BTreeSet<&str> = best
                    .iter()
                    .filter(|b| Some(b.0) == top)
                    .map(|b| b.2)
                    .collect();
                match winners.len() {
                    0 => {
                        return t.refuse(
                            format!("no rule says which {s} account to use here"),
                            format!("add a [[routes]] entry for service {s}"),
                            None,
                        );
                    }
                    1 => {
                        let id = winners.into_iter().next().unwrap_or_default();
                        let w = best
                            .iter()
                            .find(|b| Some(b.0) == top)
                            .and_then(|b| b.1.clone());
                        t.note(
                            "rule",
                            format!(
                                "{s}{} → {id}",
                                w.map(|p| format!(" in {p}")).unwrap_or_default()
                            ),
                        );
                        id.to_owned()
                    }
                    _ => {
                        return t.refuse(
                            format!(
                                "two equally specific rules route {s} here ({})",
                                winners.into_iter().collect::<Vec<_>>().join(", ")
                            ),
                            "make one rule more specific",
                            None,
                        );
                    }
                }
            }
            Target::Default => match &device.default {
                Some(id) => {
                    t.note(
                        "rule",
                        format!("outside a repo: {}'s default, {id}", device.id),
                    );
                    id.clone()
                }
                None => {
                    return t.refuse(
                        format!(
                            "{} has no default identity for requests outside a repo",
                            device.id
                        ),
                        "run it inside a repo, or set the device's default",
                        None,
                    );
                }
            },
        }
    };
    let Some(identity) = policy.identity(&chosen) else {
        return t.refuse(
            format!("identity {chosen} isn't defined"),
            "define it under [[identities]]",
            None,
        );
    };

    // 4. Walls, then limits.
    if let Some(c) = &class
        && *c != identity.class
    {
        return t.refuse(
            format!(
                "{} is {}, and this repo is {c}",
                identity.id, identity.class
            ),
            "nothing can cross this wall; work on this repo with one of its own identities",
            Some(WallKind::CrossClass),
        );
    }
    // A walled identity serves only a repo its own class claims. In a repo no route classifies
    // (or for a URL that isn't one of its remotes), only the open class may act; the one
    // exception is a request from outside any repo with no target, the device's own default.
    let outside_with_no_target = req.target == Target::Default && !in_repo;
    if class.is_none() && identity.class != OPEN_CLASS && !outside_with_no_target {
        return t.refuse(
            format!(
                "{} is {}, and no route makes this repo {}",
                identity.id, identity.class, identity.class
            ),
            format!(
                "add a route that makes this repo {}, if it is",
                identity.class
            ),
            Some(WallKind::CrossClass),
        );
    }
    if !device.classes.contains(&identity.class) {
        return t.refuse(
            format!(
                "{} is {}, which {} doesn't hold",
                identity.id, identity.class, device.id
            ),
            format!("use a device that allows {}", identity.class),
            Some(WallKind::OffDevice),
        );
    }
    t.note("walls", "neither wall is crossed");
    let limits = policy.thresholds_for(&identity.id);
    if let Some(allowed) = &limits.surfaces {
        let ok = req.surface.as_ref().is_some_and(|s| {
            let base = s.split_once('@').map_or(s.as_str(), |(b, _)| b);
            allowed.iter().any(|a| a == s || a == base)
        });
        if !ok {
            return t.refuse(
                format!(
                    "{} may only be used from {}; this request came from {}",
                    identity.id,
                    allowed.join(", "),
                    req.surface.as_deref().unwrap_or("an unknown surface")
                ),
                format!("add the surface to thresholds.{}.surfaces", identity.id),
                None,
            );
        }
        t.note(
            "limits",
            format!(
                "{} is an allowed surface",
                req.surface.as_deref().unwrap_or("?")
            ),
        );
    }
    let window = limits.presence.as_deref().map(presence_window);
    let (presence, window) = match window {
        Some(Ok(Some(0))) => (true, None),
        Some(Ok(Some(m))) => (true, Some(m)),
        Some(Ok(None)) | None => (overridden, None),
        Some(Err(_)) => {
            return t.refuse(
                format!(
                    "thresholds for {} have a presence value that can't be read",
                    identity.id
                ),
                "fix it; `sy access check` names it",
                None,
            );
        }
    };
    let presence = presence || overridden;
    if presence {
        t.note("limits", "presence first (Touch ID or Hello)");
    }

    // 5. Release.
    t.note("release", identity.id.clone());
    Decision {
        outcome: Outcome::Release {
            identity: identity.id.clone(),
            presence,
            presence_window_minutes: if overridden { None } else { window },
            overridden,
        },
        steps: t.0,
    }
}
