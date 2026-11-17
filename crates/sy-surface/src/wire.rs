//! Detect agent apps and wire them (Stage L item L6.1, plan 18 §7.2 steps 1 and 4): the guided
//! start's first step finds the agent apps on this computer, and its wiring step connects the ones
//! the person keeps, all in one plan they apply once.
//!
//! - **Detection is read-only and fast.** It runs the surface catalog's detection rules and nothing
//!   else: whether a path exists, whether a command is on PATH, an app bundle's version, and which
//!   editors hold an extension. It opens no config file and never tries a network port.
//! - **Each app found says how it was found** (the rules that matched) and whether it is
//!   **enforced** or **advised** (D266), from its connector ([`crate::connect::DIALECTS`]).
//! - **One plan for every app kept.** Each app's part is L5.2's plan ([`crate::connect::plan`]):
//!   its hooks and its rules block. The plan has one id, a hash of every write, so what a person
//!   reviewed is what gets applied.
//! - **A person applies it once.** [`apply`] checks every file first and writes nothing if any
//!   changed since the review. It refuses an agent's shell: an agent can only ask, by showing the
//!   plan to the person.

use std::path::Path;
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::connect::{self, Setup};
use crate::install::{self, Record, Skipped};
use crate::{Catalog, Detection, Env};

/// Kinds in the catalog that aren't agent apps to wire: model runners and people's own apps.
const NOT_AGENTS: [&str; 2] = ["local-llm", "human"];

/// Whether an app's hooks can stop a write (D266).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Coordination {
    /// A hook can pause a write (Claude Code's `PreToolUse`).
    Enforced,
    /// A collision is a warning; the git pre-commit hook is the hard stop.
    Advised,
}

/// One agent app found on this computer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    pub id: String,
    pub label: String,
    /// The catalog's kind: `cli`, `ide`, `desktop`…
    pub kind: String,
    /// How it was found, one plain line per rule that matched.
    pub how: Vec<String>,
    /// The rules that matched, as data.
    pub hits: Vec<Detection>,
    /// The app bundle's version, when one was found.
    pub version: Option<String>,
    pub coordination: Coordination,
    /// Synapse has hooks for this app (L5.2). Without, it joins through its rules alone.
    pub connector: bool,
    /// The connector's hook format was checked on a device.
    pub verified: bool,
}

/// What detection found.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Detected {
    pub apps: Vec<Found>,
    /// How many agent apps the catalog lists for this system.
    pub checked: usize,
    /// How long it took, in milliseconds.
    pub elapsed_ms: u64,
}

/// One rule's hit in plain words.
fn how(d: &Detection) -> String {
    match d.kind.as_str() {
        "app" => match &d.version {
            Some(v) => format!("the app {} ({v})", d.value),
            None => format!("the app {}", d.value),
        },
        "command" => format!("the command `{}` on PATH", d.value),
        "extension" => format!("the extension {} in {}", d.value, d.hosts.join(", ")),
        "endpoint" => format!("a server answering at {}", d.value),
        _ => format!("the folder or file {}", d.value),
    }
}

/// Finds the agent apps on this computer. Read-only: no config file is opened, and no port is
/// tried, whatever `env.endpoints` says (endpoint rules are left out).
pub fn detect(catalog: &Catalog, env: &Env) -> Detected {
    let start = Instant::now();
    let mut checked = 0;
    let mut apps = vec![];
    for s in &catalog.surfaces {
        if NOT_AGENTS.contains(&s.kind.as_str()) {
            continue;
        }
        let rules: Vec<_> = s
            .detect
            .iter()
            .filter(|r| crate::here(r.get("os").and_then(Value::as_str).unwrap_or("any")))
            // Never a network port: a model server's endpoint isn't how an agent app is found.
            .filter(|r| !r.contains_key("endpoint"))
            .collect();
        if rules.is_empty() {
            continue;
        }
        checked += 1;
        let hits: Vec<Detection> = rules
            .into_iter()
            .map(|r| crate::detect(r, env))
            .filter(|d| d.found == Some(true))
            .collect();
        if hits.is_empty() {
            continue;
        }
        let d = connect::dialect(&s.id);
        apps.push(Found {
            id: s.id.clone(),
            label: s.label.clone(),
            kind: s.kind.clone(),
            how: hits.iter().map(how).collect(),
            version: hits.iter().find_map(|h| h.version.clone()),
            hits,
            coordination: if d.is_some_and(|d| d.enforced) {
                Coordination::Enforced
            } else {
                Coordination::Advised
            },
            connector: d.is_some(),
            verified: d.is_some_and(|d| d.verified),
        });
    }
    Detected {
        apps,
        checked,
        elapsed_ms: u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
    }
}

/// One app's part of the plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub id: String,
    pub label: String,
    pub coordination: Coordination,
    /// L5.2's plan for the app: its writes, what's skipped and why, its events.
    pub setup: Setup,
}

/// The one plan that wires every app kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WirePlan {
    pub workspace: String,
    pub parts: Vec<Part>,
    /// Apps found but not wired, or asked for but not found, and why.
    pub left_out: Vec<Skipped>,
    /// A hash of every write (path, before, after). Apply refuses a plan whose id changed.
    pub id: String,
}

impl WirePlan {
    /// Whether applying it writes anything.
    pub fn writes(&self) -> usize {
        self.parts.iter().map(|p| p.setup.plan.writes.len()).sum()
    }
}

fn hex_of(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex(bytes: &[u8]) -> String {
    hex_of(&Sha256::digest(bytes))
}

fn plan_id(parts: &[Part]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p.id.as_bytes());
        h.update([0]);
        for w in &p.setup.plan.writes {
            h.update(w.path.as_bytes());
            h.update([0]);
            h.update(w.before.as_deref().map(hex).unwrap_or_default().as_bytes());
            h.update([0]);
            h.update(hex(&w.after).as_bytes());
            h.update([0]);
        }
    }
    format!("sha256:{}", hex_of(&h.finalize()))
}

/// Which of the apps found the person keeps.
#[derive(Debug, Clone, Copy, Default)]
pub struct Choice<'a> {
    /// Only these (every app found, when `None`).
    pub only: Option<&'a [String]>,
    /// Not these.
    pub skip: &'a [String],
}

/// Plans the wiring of the apps found that the person keeps. Writes nothing. Each app's earlier install records come from
/// `installs`, as for `sy setup <app>`.
pub fn plan(
    catalog: &Catalog,
    env: &Env,
    found: &Detected,
    choice: Choice,
    workspace: &Path,
    sy: &Path,
    installs: &Path,
) -> Result<WirePlan, String> {
    let Choice { only, skip } = choice;
    let mut left_out = vec![];
    if let Some(only) = only {
        for id in only {
            if !found.apps.iter().any(|a| &a.id == id) {
                left_out.push(Skipped {
                    path: id.clone(),
                    why: "not found on this computer".to_owned(),
                });
            }
        }
    }
    let mut parts: Vec<Part> = vec![];
    for a in &found.apps {
        if skip.contains(&a.id) || only.is_some_and(|o| !o.contains(&a.id)) {
            left_out.push(Skipped {
                path: a.id.clone(),
                why: "left out by you".to_owned(),
            });
            continue;
        }
        let records = install::load_records(installs, &a.id);
        let mut setup = connect::plan(catalog, &a.id, env, workspace, sy, &records)?;
        // Two apps can read one file. The first plans it; the later one is told, so no write is
        // planned twice against the same "before".
        setup.plan.writes.retain(|w| {
            let earlier = parts
                .iter()
                .find(|p| p.setup.plan.writes.iter().any(|x| x.path == w.path));
            if let Some(p) = earlier {
                setup.plan.skipped.push(Skipped {
                    path: w.path.clone(),
                    why: format!(
                        "{} reads it too, and its part of the plan writes it",
                        p.label
                    ),
                });
            }
            earlier.is_none()
        });
        parts.push(Part {
            id: a.id.clone(),
            label: a.label.clone(),
            coordination: if setup.enforced {
                Coordination::Enforced
            } else {
                Coordination::Advised
            },
            setup,
        });
    }
    Ok(WirePlan {
        workspace: workspace.display().to_string(),
        id: plan_id(&parts),
        parts,
        left_out,
    })
}

/// Who is applying, for the checks [`apply`] makes.
#[derive(Debug, Clone, Copy, Default)]
pub struct Applier<'a> {
    /// The environment variable that marks an agent's shell, if one is set
    /// (`sy_access::install::agent_sign`). Set: refused.
    pub agent_sign: Option<&'a str>,
    /// The plan id the person reviewed. Given: refused unless it matches.
    pub expect: Option<&'a str>,
}

/// What applying wrote, per app.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Wired {
    /// Each app and the files written for it.
    pub apps: Vec<(String, Vec<String>)>,
}

/// Writes the plan: every app's files, each with a backup and an install record (so `sy setup
/// <app> --uninstall` and `sy uninstall` undo it). Nothing is written when an agent's shell asks,
/// when the plan isn't the one reviewed, or when any planned file changed since the plan.
pub fn apply(plan: &WirePlan, installs: &Path, now: &str, by: Applier) -> Result<Wired, String> {
    if let Some(sign) = by.agent_sign {
        return Err(format!(
            "{sign} is set, so this looks like an agent's shell. Only a person wires agent apps; an agent shows the plan and asks."
        ));
    }
    if let Some(want) = by.expect
        && want != plan.id
    {
        return Err(format!(
            "the plan changed since the review (it was {want}, it is now {}); review it again",
            plan.id
        ));
    }
    let changed: Vec<&str> = plan
        .parts
        .iter()
        .flat_map(|p| &p.setup.plan.writes)
        .filter(|w| std::fs::read(&w.path).ok() != w.before)
        .map(|w| w.path.as_str())
        .collect();
    if !changed.is_empty() {
        return Err(format!(
            "changed since the review, so nothing was written: {}; review it again",
            changed.join(", ")
        ));
    }
    let backups = installs.join("backups");
    let mut out = Wired::default();
    for p in plan
        .parts
        .iter()
        .filter(|p| !p.setup.plan.writes.is_empty())
    {
        let made = install::apply(&p.setup.plan, &backups, now).map_err(|e| {
            format!(
                "{}: {e}. Written before it: {}",
                p.label,
                written(&out).unwrap_or_else(|| "nothing".to_owned())
            )
        })?;
        let mut records = install::load_records(installs, &p.id);
        out.apps
            .push((p.id.clone(), made.iter().map(|m| m.path.clone()).collect()));
        keep(&mut records, made);
        install::save_records(installs, &p.id, &records)
            .map_err(|e| format!("{}: written, but the records weren't saved: {e}", p.label))?;
    }
    Ok(out)
}

fn written(w: &Wired) -> Option<String> {
    let all: Vec<&str> = w
        .apps
        .iter()
        .flat_map(|(_, f)| f.iter().map(String::as_str))
        .collect();
    (!all.is_empty()).then(|| all.join(", "))
}

/// Adds new records, replacing older ones for the same file but keeping the first backup: the file
/// as it was before Synapse ever wrote it.
fn keep(records: &mut Vec<Record>, made: Vec<Record>) {
    for mut m in made {
        if let Some(earlier) = records.iter().find(|r| r.path == m.path) {
            m.backup = earlier.backup.clone();
        }
        records.retain(|r| r.path != m.path);
        records.push(m);
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
