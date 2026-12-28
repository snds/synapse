//! The Personas & access screens' data (Stage 4, item 10), read-only: Identities, Rules with the
//! rule tester, and Activity. Each reads the access process's own files (the policy, the audit
//! log) and Watch's last report. None reads a secret, and none writes anything: the policy is
//! edited as text, with `sy access check` catching mistakes, until a later item adds editing.

use crate::audit;
use crate::engine::{Decision, Request, Target, decide_in};
use crate::policy::{OPEN_CLASS, Pattern, Policy, Problem, WallKind, parse_within};
use crate::watch::{Finding, Report};
use serde::Serialize;
use std::path::Path;

/// Whether there's a policy to show, and if not, why.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state", content = "detail")]
pub enum PolicyState {
    /// Read; its problems (if any) are listed with the rules.
    Ok,
    /// No policy on this device yet.
    Missing,
    /// There's a file, but it doesn't read as a v1 policy.
    Unreadable(String),
}

fn load(access: &Path) -> (PolicyState, Option<Policy>) {
    let p = crate::daemon::policy_path(access);
    match std::fs::read_to_string(&p) {
        Err(_) => (PolicyState::Missing, None),
        Ok(text) => match Policy::parse(&text) {
            Ok(pol) => (PolicyState::Ok, Some(pol)),
            Err(e) => (PolicyState::Unreadable(e), None),
        },
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct IdentityRow {
    pub id: String,
    pub provider: String,
    pub class: String,
    /// The login, workspace or site the identity is pinned to.
    pub account: Option<String>,
    /// This device allows the identity's class.
    pub allowed_here: bool,
    /// The identity is personal, so it's served now; anything else waits for signed builds (D110).
    pub brokered: bool,
    /// `ok`, `problem` (Watch found one) or `unchecked` (Watch has nothing on it).
    pub status: String,
    /// Watch's sentence about it, when there's a problem.
    pub status_detail: Option<String>,
    /// When it was last handed out, from the audit log (seconds since 1970), and for what.
    pub last_used: Option<i64>,
    pub last_target: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IdentitiesView {
    pub policy: PolicyState,
    /// This device's id in the policy, when its hostname is there.
    pub device: Option<String>,
    pub identities: Vec<IdentityRow>,
}

fn status_of(i: &crate::policy::Identity, watch: Option<&Report>) -> (String, Option<String>) {
    let Some(r) = watch else {
        return ("unchecked".into(), None);
    };
    let Some(account) = i.account.as_deref() else {
        return ("unchecked".into(), None);
    };
    let mine = |f: &&Finding| {
        matches!(
            f.check.as_str(),
            "watch.gh-token" | "watch.token-expiry" | "watch.gh-account"
        ) && f
            .key
            .split('/')
            .any(|part| part.eq_ignore_ascii_case(account))
    };
    match r.findings.iter().find(mine) {
        Some(f) => ("problem".into(), Some(f.summary.clone())),
        None if i.provider == "github" && r.ran.iter().any(|c| c == "watch.gh-token") => {
            ("ok".into(), None)
        }
        None => ("unchecked".into(), None),
    }
}

/// Every identity, with what Watch and the audit log say about it.
pub fn identities(access: &Path, hostname: &str, watch: Option<&Report>) -> IdentitiesView {
    let (state, policy) = load(access);
    let Some(policy) = policy else {
        return IdentitiesView {
            policy: state,
            device: None,
            identities: vec![],
        };
    };
    let device = crate::watch::device_id(&policy, hostname);
    let classes: Vec<String> = device
        .as_deref()
        .and_then(|d| policy.device(d))
        .map(|d| d.classes.clone())
        .unwrap_or_default();
    // The newest grant for each identity.
    let log = audit::recent(access, 5_000);
    let rows = policy
        .identities
        .iter()
        .map(|i| {
            let (status, status_detail) = status_of(i, watch);
            let last = log
                .iter()
                .filter(|e| e.outcome == "granted" && e.identity.as_deref() == Some(&i.id))
                .max_by_key(|e| e.n);
            IdentityRow {
                id: i.id.clone(),
                provider: i.provider.clone(),
                class: i.class.clone(),
                account: i
                    .account
                    .clone()
                    .or_else(|| i.workspace.clone())
                    .or_else(|| i.site.clone()),
                allowed_here: classes.contains(&i.class),
                brokered: i.class == OPEN_CLASS,
                status,
                status_detail,
                last_used: last.map(|e| e.at),
                last_target: last.map(|e| e.target.clone()),
            }
        })
        .collect();
    IdentitiesView {
        policy: state,
        device,
        identities: rows,
    }
}

/// One rule, in a plain sentence.
#[derive(Debug, Clone, Serialize)]
pub struct RuleRow {
    /// `repo` or `service`.
    pub kind: String,
    pub sentence: String,
    pub identity: String,
    pub class: Option<String>,
    /// 3 a repo, 2 an owner, 1 a host, 0 anywhere: the most specific rule wins.
    pub specificity: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceRow {
    pub id: String,
    pub classes: Vec<String>,
    pub default: Option<String>,
    pub this_device: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RulesView {
    pub policy: PolicyState,
    pub problems: Vec<Problem>,
    pub rules: Vec<RuleRow>,
    /// The walls, always on, in sentences.
    pub walls: Vec<String>,
    pub devices: Vec<DeviceRow>,
}

fn place(p: &Pattern) -> String {
    match (&p.owner, &p.name) {
        (Some(o), Some(n)) => format!("the repo {}/{o}/{n}", p.host),
        (Some(o), None) => format!("repos owned by {o} on {}", p.host),
        _ => format!("every repo on {}", p.host),
    }
}

/// The policy as sentences, most specific rule first, with the checker's problems and the walls.
pub fn rules(access: &Path, hostname: &str) -> RulesView {
    let walls = vec![
        format!("Never: {}.", WallKind::CrossClass.sentence()),
        format!("Never: {}.", WallKind::OffDevice.sentence()),
        format!(
            "A repo with any remote of a class other than {OPEN_CLASS} belongs to that class, all of it."
        ),
    ];
    let (state, policy) = load(access);
    let Some(policy) = policy else {
        return RulesView {
            policy: state,
            problems: vec![],
            rules: vec![],
            walls,
            devices: vec![],
        };
    };
    let class_of = |id: &str| policy.identity(id).map(|i| i.class.clone());
    let mut rows: Vec<RuleRow> = policy
        .routes
        .iter()
        .filter_map(|r| {
            if let Some(m) = &r.repos {
                let p = Pattern::parse(m).ok()?;
                Some(RuleRow {
                    kind: "repo".into(),
                    sentence: format!("{} → {}", capitalise(&place(&p)), r.identity),
                    identity: r.identity.clone(),
                    class: class_of(&r.identity),
                    specificity: p.specificity(),
                })
            } else {
                let s = r.service.as_deref()?;
                let w = r.within.as_deref().and_then(|w| parse_within(w).ok());
                Some(RuleRow {
                    kind: "service".into(),
                    sentence: match &w {
                        Some(p) => format!("{} in {} → {}", capitalise(s), place(p), r.identity),
                        None => format!("{} anywhere → {}", capitalise(s), r.identity),
                    },
                    identity: r.identity.clone(),
                    class: class_of(&r.identity),
                    specificity: w.as_ref().map_or(0, Pattern::specificity),
                })
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then(b.specificity.cmp(&a.specificity))
            .then(a.sentence.cmp(&b.sentence))
    });
    let here = crate::watch::device_id(&policy, hostname);
    let devices = policy
        .devices
        .iter()
        .map(|d| DeviceRow {
            id: d.id.clone(),
            classes: d.classes.clone(),
            default: d.default.clone(),
            this_device: here.as_deref() == Some(d.id.as_str()),
        })
        .collect();
    RulesView {
        policy: state,
        problems: policy.check(),
        rules: rows,
        walls,
        devices,
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// The rule tester: what the rules decide for a repo URL, a service or a default request, from a
/// folder's remotes (or none), on this device unless another is named. Hands out nothing.
pub fn explain(
    access: &Path,
    hostname: &str,
    target: Target,
    remotes: Vec<String>,
    folder: Option<&Path>,
    device: Option<String>,
) -> Result<Decision, String> {
    let (state, policy) = load(access);
    let Some(policy) = policy else {
        return Err(match state {
            PolicyState::Unreadable(e) => format!("the policy doesn't read: {e}"),
            _ => "there's no access policy on this device yet".into(),
        });
    };
    let device = device
        .or_else(|| crate::watch::device_id(&policy, hostname))
        .ok_or_else(|| {
            format!("no device in the policy has this machine's hostname ({hostname}); pick one")
        })?;
    let workspace = match folder {
        Some(f) => crate::workspaces::class_of(access, f)?,
        None => None,
    };
    Ok(decide_in(
        &policy,
        &Request {
            target,
            remotes,
            device,
            surface: Some("terminal".into()),
            as_identity: None,
        },
        workspace.as_deref(),
    ))
}

#[derive(Debug, Clone, Serialize)]
pub struct ActivityView {
    pub entries: Vec<audit::Entry>,
    /// Ok(how many entries), or where the chain breaks.
    pub chain_ok: bool,
    pub chain: String,
}

/// The audit log, refusals first, with whether its chain holds.
pub fn activity(access: &Path, limit: usize) -> ActivityView {
    let (chain_ok, chain) = match audit::verify(access) {
        Ok(n) => (
            true,
            format!("The chain holds: {n} entries, none changed or removed."),
        ),
        Err(e) => (false, e),
    };
    ActivityView {
        entries: audit::recent(access, limit),
        chain_ok,
        chain,
    }
}

// ---- Integrations (item 16, D113): one list per persona ----

/// One connection: an MCP server through the gateway, or a CLI through the doors.
#[derive(Debug, Clone, Serialize)]
pub struct IntegrationRow {
    /// `mcp` or `cli`.
    pub kind: String,
    /// What it's called in an agent app (`linear-sy`) or a shell (`gh`).
    pub name: String,
    /// The service (`linear`), or the CLI's provider.
    pub service: String,
    pub identity: String,
    pub account: Option<String>,
    /// `ok`, `problem` or `unchecked`, as on Identities.
    pub status: String,
    pub status_detail: Option<String>,
    /// For an MCP server: the gateway's tool policy for this identity, in words.
    pub tool_policy: Vec<String>,
    /// For an MCP server: the agent apps whose config holds its entry, and whether each is as placed.
    pub placed_in: Vec<String>,
    pub endpoint: Option<String>,
}

/// One persona's connections.
#[derive(Debug, Clone, Serialize)]
pub struct PersonaIntegrations {
    /// The policy's class: `personal`, `employer`…
    pub class: String,
    pub rows: Vec<IntegrationRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrationsView {
    pub policy: PolicyState,
    pub device: Option<String>,
    pub personas: Vec<PersonaIntegrations>,
    /// Classes this device doesn't allow, whose entries aren't listed here (D113): employer
    /// connections show on the Work MBP only.
    pub not_on_this_device: Vec<String>,
}

fn tool_policy(t: &crate::policy::Thresholds) -> Vec<String> {
    let mut out = vec![match t.mcp_writes {
        Some(crate::policy::McpWrites::Deny) => "Writes refused; reads allowed".to_owned(),
        Some(crate::policy::McpWrites::Ask) => "Writes wait for your OK; reads allowed".to_owned(),
        _ => "Reads and writes allowed".to_owned(),
    }];
    if let Some(d) = &t.mcp_deny
        && !d.is_empty()
    {
        out.push(format!("Never: {}", d.join(", ")));
    }
    out
}

/// Every MCP server the gateway routes and every CLI the doors serve, grouped by persona, with
/// each one's account, status and tool policy. Read-only; nothing here holds or shows a secret.
pub fn integrations(access: &Path, hostname: &str, watch: Option<&Report>) -> IntegrationsView {
    let (state, policy) = load(access);
    let Some(policy) = policy else {
        return IntegrationsView {
            policy: state,
            device: None,
            personas: vec![],
            not_on_this_device: vec![],
        };
    };
    let device = crate::watch::device_id(&policy, hostname);
    // A device the policy doesn't name allows only the open class, like the off-device wall.
    let allowed: Vec<String> = device
        .as_deref()
        .and_then(|d| policy.device(d))
        .map(|d| d.classes.clone())
        .unwrap_or_else(|| vec![OPEN_CLASS.to_owned()]);
    let records = crate::surfaces::load_records(access);
    let drift = crate::surfaces::drift(access);
    let mut personas: Vec<PersonaIntegrations> = vec![];
    let mut hidden: Vec<String> = vec![];
    let mut push = |class: &str, row: IntegrationRow| {
        if !allowed.iter().any(|c| c == class) {
            if !hidden.iter().any(|h| h == class) {
                hidden.push(class.to_owned());
            }
            return;
        }
        match personas.iter_mut().find(|p| p.class == class) {
            Some(p) => p.rows.push(row),
            None => personas.push(PersonaIntegrations {
                class: class.to_owned(),
                rows: vec![row],
            }),
        }
    };
    let account = |i: &crate::policy::Identity| {
        i.account
            .clone()
            .or_else(|| i.workspace.clone())
            .or_else(|| i.site.clone())
    };
    for r in &policy.routes {
        let (Some(svc), Some(i)) = (&r.service, policy.identity(&r.identity)) else {
            continue;
        };
        let name = crate::surfaces::name(svc);
        let placed_in = records
            .iter()
            .filter(|rec| rec.entries.contains_key(&name))
            .map(|rec| {
                let how = drift
                    .iter()
                    .find(|d| d.path == rec.path && d.entry == name)
                    .map_or("in place", |d| d.how.as_str());
                let who = rec
                    .placement
                    .as_ref()
                    .map_or_else(|| rec.apps.join(", "), |p| p.instance.clone());
                format!("{who} ({how})")
            })
            .collect();
        let (status, status_detail) = status_of(i, watch);
        push(
            &i.class,
            IntegrationRow {
                kind: "mcp".into(),
                name,
                service: svc.clone(),
                identity: i.id.clone(),
                account: account(i),
                status,
                status_detail,
                tool_policy: tool_policy(&policy.thresholds_for(&i.id)),
                placed_in,
                endpoint: crate::gateway::endpoint(access, svc),
            },
        );
    }
    // git and gh reach GitHub through the doors, with the identity each repo's route picks.
    for i in policy.identities.iter().filter(|i| i.provider == "github") {
        let (status, status_detail) = status_of(i, watch);
        for cli in ["gh", "git"] {
            push(
                &i.class,
                IntegrationRow {
                    kind: "cli".into(),
                    name: cli.into(),
                    service: "github".into(),
                    identity: i.id.clone(),
                    account: account(i),
                    status: status.clone(),
                    status_detail: status_detail.clone(),
                    tool_policy: vec![],
                    placed_in: vec![],
                    endpoint: None,
                },
            );
        }
    }
    personas.sort_by_key(|p| (p.class != OPEN_CLASS, p.class.clone()));
    IntegrationsView {
        policy: state,
        device,
        personas,
        not_on_this_device: hidden,
    }
}
