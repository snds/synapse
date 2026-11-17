//! The Coordination place in the service (Stage L item L5.19; plan 18 §6; screens SY-60 to SY-64).
//! Read-only views over the hub, plus the two changes a person makes there: handing a session off
//! and cancelling a handoff. Putting a session first is the existing `session_pin`.
//!
//! - **`coord_sessions`** (SY-60): every live session, grouped by machine. This machine's come from
//!   the registry; another desktop's from its event stream as this hub has read it (begin, then end
//!   or lost). Each says whether Synapse can stop its writes (enforced) or only warns (advised,
//!   D266), and every paused write is listed with who continues.
//! - **`coord_claims`** (SY-61): every live lease and every live session's claim, with the time left
//!   and who may write, and the contested pairs (two hubs granted the same item while cut off).
//! - **`coord_collision`** (SY-62): one paused write: both sessions' scores, factor by factor, the
//!   verdict, and the exact words the paused agent hears.
//! - **`coord_handoffs`**, **`handoff_offer`**, **`handoff_cancel`** (SY-63): the hub's handoffs; a
//!   new one from a live session here (the baton's change comes back as a proposal, saved by the
//!   caller); cancelling one still offered.
//! - **`coord_family`** (SY-64): the family tree of one project, or of all.
//!
//! The hub is advisory (D239): a hub that can't be read gives empty lists, never an error page.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};
use sy_session::family;
use sy_session::handoff::{self, Ask, Handoff};
use sy_session::lease::{self, LeaseState, LeaseView};
use sy_session::registry::{Paused, Registry, Store, now};
use sy_session::roster;
use sy_session::score::{self, Score};
use sy_session::transport;

/// A session that has not been heard from for this long is "idle" on screen.
pub const IDLE_S: u64 = 5 * 60;
/// How many events of another device's stream are read to find its live sessions.
const VIEW_MAX: usize = 2000;

/// One live session, as SY-60 lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordSession")]
pub struct LiveSession {
    pub id: String,
    /// `claude-code`, `codex`, `cursor`…
    pub surface: String,
    /// The project: its repository's folder name.
    pub project: String,
    /// Its item's title, else its item, else its branch.
    pub title: Option<String>,
    pub branch: Option<String>,
    /// Its claims and live leases.
    pub claims: u32,
    #[ts(type = "number")]
    pub started: u64,
    /// `enforced` or `advised` (D266).
    pub control: String,
    /// `working`, `idle`, `paused` (a write of its waits) or `live` (on another device: only its
    /// start is known here).
    pub state: String,
    /// Seconds since it was last heard from, on this machine.
    #[ts(type = "number | null")]
    pub idle_s: Option<u64>,
    /// A person put it first.
    pub pinned: bool,
}

/// One machine and its live sessions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordMachine")]
pub struct Machine {
    pub device: String,
    pub name: Option<String>,
    pub this: bool,
    pub sessions: Vec<LiveSession>,
}

/// A paused write, with who continues.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordPause")]
pub struct Pause {
    /// The session that waits.
    pub session: String,
    pub surface: String,
    pub control: String,
    /// The file, relative to its repository.
    pub path: String,
    /// The session or place that continues.
    pub holder: String,
    pub holder_surface: Option<String>,
    /// Why, in a sentence: the deciding factor.
    pub why: String,
    /// Seconds the holder's lease on it still runs, when it holds one.
    #[ts(type = "number | null")]
    pub held_s: Option<u64>,
}

/// SY-60's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordSessions")]
pub struct Sessions {
    pub machines: Vec<Machine>,
    pub paused: Vec<Pause>,
}

/// One row of SY-61: a lease or a claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordClaim")]
pub struct ClaimRow {
    /// The lease's id, or `claim:<session>:<kind>:<value>`.
    pub id: String,
    /// What is held, as written (`skills/figma-use`, `crates/**`, `codex/tray`).
    pub item: String,
    /// `skill`, `rule`… for an item lease; `file`, `files`, `branch`, `baton`, `plan-item` or `main`.
    pub kind: String,
    pub session: String,
    pub surface: String,
    pub device: String,
    /// `holder` (exclusive) or `shared`.
    pub write: String,
    /// Seconds left; none for a claim, which lasts while its session does.
    #[ts(type = "number | null")]
    pub left_s: Option<u64>,
    /// `held`, `contested`, or `waiting` (another session's write to it is paused).
    pub state: String,
    /// For `waiting`: the app whose write waits.
    pub waiting: Option<String>,
    /// The project.
    pub project: String,
}

/// Two leases on one item from hubs that were cut off, and who the score has carry on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordContest")]
pub struct Contest {
    pub item: String,
    pub a: ClaimRow,
    pub b: ClaimRow,
    /// The session that continues on the score.
    pub continues: String,
    pub verdict: String,
}

/// SY-61's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordClaims")]
pub struct Claims {
    pub rows: Vec<ClaimRow>,
    pub contested: Vec<Contest>,
}

/// One side of a collision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordSide")]
pub struct Side {
    /// The session, or the place that continues when no session is registered there.
    pub session: String,
    pub surface: Option<String>,
    pub device: Option<String>,
    pub control: String,
    pub score: Score,
    pub pinned: bool,
    /// It is a session on this machine, so a person can put it first here.
    pub here: bool,
}

/// SY-62's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CoordCollision")]
pub struct Collision {
    pub path: String,
    pub project: String,
    /// The side that carries on.
    pub continues: Side,
    /// The side whose write waits.
    pub waits: Side,
    pub why: String,
    /// The exact words the waiting agent hears: its hook's stop (enforced) or its next prompt's
    /// warning (advised).
    pub told: String,
    #[ts(type = "number | null")]
    pub held_s: Option<u64>,
}

fn hub() -> Result<Store, String> {
    Store::default_dir()
        .map(Store::at)
        .ok_or_else(|| "no data folder for the hub".to_owned())
}

/// The project a repository's shared git folder belongs to: its folder name.
pub fn project_of(repo: &str) -> String {
    let p = Path::new(repo);
    let p = if p.file_name().is_some_and(|n| n == ".git") {
        p.parent().unwrap_or(p)
    } else {
        p
    };
    p.file_name()
        .map(|n| n.to_string_lossy().trim_end_matches(".git").to_owned())
        .unwrap_or_default()
}

fn control(surface: &str) -> String {
    sy_surface::connect::coordination(surface).to_owned()
}

/// The live sessions another device's stream shows: begun, and not ended or lost since.
fn remote_sessions(store: &Store, device: &str) -> Result<Vec<LiveSession>, String> {
    let mut live: BTreeMap<String, LiveSession> = BTreeMap::new();
    let mut after = 0;
    loop {
        let page = transport::view(store, device, after, VIEW_MAX)?;
        let Some(last) = page.last() else { break };
        after = last.seq;
        for e in &page {
            let Some(id) = e.session.clone() else {
                continue;
            };
            match e.kind.as_str() {
                "begin" => {
                    // "<id> (<surface>) began on <branch>": the registry's own words.
                    let surface = e
                        .what
                        .split_once(" (")
                        .and_then(|(_, r)| r.split_once(')'))
                        .map_or("agent", |(s, _)| s)
                        .to_owned();
                    let branch = e
                        .what
                        .rsplit_once(" began on ")
                        .map(|(_, b)| b.to_owned())
                        .filter(|b| b != "a detached HEAD");
                    live.insert(
                        id.clone(),
                        LiveSession {
                            id,
                            control: control(&surface),
                            surface,
                            project: project_of(&e.repo),
                            title: branch.clone(),
                            branch,
                            claims: 0,
                            started: e.at,
                            state: "live".to_owned(),
                            idle_s: None,
                            pinned: false,
                        },
                    );
                }
                "end" | "lost" => {
                    live.remove(&id);
                }
                _ => {}
            }
        }
        if page.len() < VIEW_MAX {
            break;
        }
    }
    Ok(live.into_values().collect())
}

fn live_leases(store: &Store) -> Vec<LeaseView> {
    lease::list(store)
        .unwrap_or_default()
        .into_iter()
        .filter(|l| lease::is_live(l.state))
        .collect()
}

/// SY-60: every live session, by machine, this one first.
pub fn sessions(store: &Store) -> Result<Sessions, String> {
    let at = now();
    let r = store.read().unwrap_or_default();
    let me = store.device().unwrap_or_default();
    let names: BTreeMap<String, Option<String>> = roster::devices(store)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| !d.removed)
        .map(|d| (d.device, d.name))
        .collect();
    let leases = live_leases(store);
    let held = |id: &str| {
        leases
            .iter()
            .filter(|l| l.lease.holder.session == id)
            .count() as u32
    };
    let mut here: Vec<LiveSession> = r
        .sessions
        .iter()
        .filter(|s| s.live(at))
        .map(|s| {
            let idle = at.saturating_sub(s.heartbeat);
            let paused = r.paused.iter().any(|p| p.session == s.id);
            LiveSession {
                id: s.id.clone(),
                surface: s.surface.clone(),
                project: project_of(&s.repo),
                title: s
                    .rank
                    .as_ref()
                    .and_then(|k| k.title.clone())
                    .or_else(|| s.item.clone())
                    .or_else(|| s.branch.clone()),
                branch: s.branch.clone(),
                claims: r.claims_of(&s.id).count() as u32 + held(&s.id),
                started: s.started,
                control: control(&s.surface),
                state: if paused {
                    "paused"
                } else if idle > IDLE_S {
                    "idle"
                } else {
                    "working"
                }
                .to_owned(),
                idle_s: Some(idle),
                pinned: s.pinned,
            }
        })
        .collect();
    here.sort_by_key(|s| s.started);
    let mut machines = vec![Machine {
        name: names.get(&me).cloned().flatten(),
        device: me.clone(),
        this: true,
        sessions: here,
    }];
    for p in transport::peers(store).unwrap_or_default() {
        if p.device == me || !names.contains_key(&p.device) {
            continue;
        }
        let mut s = remote_sessions(store, &p.device).unwrap_or_default();
        for x in &mut s {
            x.claims = held(&x.id);
        }
        s.sort_by_key(|x| x.started);
        machines.push(Machine {
            name: names.get(&p.device).cloned().flatten(),
            device: p.device,
            this: false,
            sessions: s,
        });
    }
    let surface_of = |id: &str| -> Option<String> {
        r.session(id).map(|s| s.surface.clone()).or_else(|| {
            leases
                .iter()
                .find(|l| l.lease.holder.session == id)
                .map(|l| l.lease.holder.surface.clone())
        })
    };
    let paused = r
        .paused
        .iter()
        .map(|p| {
            let surface = surface_of(&p.session).unwrap_or_else(|| "agent".to_owned());
            Pause {
                control: control(&surface),
                surface,
                session: p.session.clone(),
                path: p.path.clone(),
                holder_surface: surface_of(&p.holder),
                holder: p.holder.clone(),
                why: p.why.clone(),
                held_s: held_for(&leases, &p.holder, &p.path),
            }
        })
        .collect();
    Ok(Sessions { machines, paused })
}

/// How long `holder`'s lease covering `path` still runs for everyone else.
fn held_for(leases: &[LeaseView], holder: &str, path: &str) -> Option<u64> {
    leases
        .iter()
        .filter(|l| l.lease.holder.session == holder && l.lease.target.covers(path))
        .map(|l| l.others_left_s)
        .max()
}

fn lease_kind(l: &LeaseView) -> (String, String) {
    let t = &l.lease.target;
    if let Some(i) = &t.item {
        (i.path.clone(), i.kind.clone())
    } else if let Some(b) = &t.branch {
        (b.clone(), "branch".to_owned())
    } else {
        let p = t.pattern.clone().unwrap_or_default();
        let kind = if p.contains('*') { "files" } else { "file" };
        (p, kind.to_owned())
    }
}

fn lease_row(l: &LeaseView, r: &Registry) -> ClaimRow {
    let (item, kind) = lease_kind(l);
    let waiter = r
        .paused
        .iter()
        .find(|p| p.holder == l.lease.holder.session && l.lease.target.covers(&p.path))
        .and_then(|p| r.session(&p.session).map(|s| s.surface.clone()));
    let state = match (l.state, &waiter) {
        (LeaseState::Contested, _) => "contested",
        (_, Some(_)) => "waiting",
        _ => "held",
    };
    ClaimRow {
        id: l.lease.id.clone(),
        item,
        kind,
        session: l.lease.holder.session.clone(),
        surface: l.lease.holder.surface.clone(),
        device: l.lease.holder.device.clone(),
        write: match l.lease.mode {
            lease::LeaseMode::Exclusive => "holder",
            lease::LeaseMode::Shared => "shared",
        }
        .to_owned(),
        left_s: Some(if l.local {
            l.holder_left_s
        } else {
            l.others_left_s
        }),
        state: state.to_owned(),
        waiting: waiter,
        project: project_of(&l.repo),
    }
}

/// SY-61: every live lease and claim, and the contested pairs.
pub fn claims(store: &Store) -> Result<Claims, String> {
    let at = now();
    let r = store.read().unwrap_or_default();
    let me = store.device().unwrap_or_default();
    let mut rows: Vec<ClaimRow> = live_leases(store)
        .iter()
        .map(|l| lease_row(l, &r))
        .collect();
    for c in &r.claims {
        let Some(s) = r.session(&c.session).filter(|s| s.live(at)) else {
            continue;
        };
        for v in &c.values {
            let kind = match c.kind.as_str() {
                "item" => "plan-item",
                "paths" if v.contains('*') => "files",
                "paths" => "file",
                k => k,
            };
            let waiter = (c.kind == "paths")
                .then(|| {
                    r.paused
                        .iter()
                        .find(|p| p.holder == s.id && sy_session::registry::overlaps(v, &p.path))
                })
                .flatten()
                .and_then(|p| r.session(&p.session).map(|w| w.surface.clone()));
            rows.push(ClaimRow {
                id: format!("claim:{}:{}:{v}", s.id, c.kind),
                item: v.clone(),
                kind: kind.to_owned(),
                session: s.id.clone(),
                surface: s.surface.clone(),
                device: me.clone(),
                write: "holder".to_owned(),
                left_s: None,
                state: if waiter.is_some() { "waiting" } else { "held" }.to_owned(),
                waiting: waiter,
                project: project_of(&s.repo),
            });
        }
    }
    let contested = sy_session::contend::contested(store)
        .unwrap_or_default()
        .into_iter()
        .map(|p| Contest {
            item: lease_kind(&p.a).0,
            a: lease_row(&p.a, &r),
            b: lease_row(&p.b, &r),
            continues: p.continues,
            verdict: p.verdict,
        })
        .collect();
    Ok(Claims { rows, contested })
}

/// SY-62: the paused write of `session` on `path` (its first one, when `path` is none).
pub fn collision(store: &Store, session: &str, path: Option<&str>) -> Result<Collision, String> {
    let at = now();
    let r = store.read()?;
    let p: Paused = r
        .paused
        .iter()
        .find(|p| p.session == session && path.is_none_or(|x| x == p.path))
        .cloned()
        .ok_or("That write isn't paused any more.")?;
    let leases = live_leases(store);
    let me = store.device().unwrap_or_default();
    let side = |id: &str| -> Side {
        if let Some(s) = r.session(id) {
            return Side {
                session: id.to_owned(),
                surface: Some(s.surface.clone()),
                device: Some(me.clone()),
                control: control(&s.surface),
                score: score::of_session(s, &r, at, std::slice::from_ref(&p.path)),
                pinned: s.pinned,
                here: true,
            };
        }
        if let Some(l) = leases.iter().find(|l| l.lease.holder.session == id) {
            let h = &l.lease.holder;
            return Side {
                session: id.to_owned(),
                surface: Some(h.surface.clone()),
                device: Some(h.device.clone()),
                control: control(&h.surface),
                score: score::of_remote(&h.device, &h.surface),
                pinned: false,
                here: false,
            };
        }
        // A place with no session registered (plan 13): a worktree that changed the file.
        Side {
            session: id.to_owned(),
            surface: None,
            device: None,
            control: "advised".to_owned(),
            score: Score {
                factors: Vec::new(),
            },
            pinned: false,
            here: false,
        }
    };
    let waits = side(&p.session);
    let told = if waits.control == "enforced" {
        sy_session::contend::enforced_stop(&p)
    } else {
        sy_session::contend::advised_warning(std::slice::from_ref(&p))
    };
    let project = r
        .session(&p.session)
        .map(|s| project_of(&s.repo))
        .unwrap_or_default();
    Ok(Collision {
        held_s: held_for(&leases, &p.holder, &p.path),
        continues: side(&p.holder),
        waits,
        path: p.path,
        project,
        why: p.why,
        told,
    })
}

/// SY-64: the family tree, of one project (by its folder name) or of every one.
pub fn family_tree(store: &Store, project: Option<&str>) -> Result<Value, String> {
    let tree = family::tree(store, None)?;
    let projects: BTreeSet<String> = tree
        .nodes
        .iter()
        .map(|n| project_of(&n.member.repo))
        .collect();
    let keep: BTreeSet<String> = tree
        .nodes
        .iter()
        .filter(|n| project.is_none_or(|p| project_of(&n.member.repo) == p))
        .map(|n| n.member.session.clone())
        .collect();
    let nodes: Vec<_> = tree
        .nodes
        .iter()
        .filter(|n| keep.contains(&n.member.session))
        .collect();
    let edges: Vec<_> = tree
        .edges
        .iter()
        .filter(|e| keep.contains(&e.from))
        .collect();
    let names: BTreeMap<String, Option<String>> = roster::devices(store)
        .unwrap_or_default()
        .into_iter()
        .map(|d| (d.device, d.name))
        .collect();
    let leases = live_leases(store);
    let r = store.read().unwrap_or_default();
    let holds: BTreeMap<String, Vec<String>> = keep
        .iter()
        .map(|s| {
            let mut v: Vec<String> = leases
                .iter()
                .filter(|l| &l.lease.holder.session == s)
                .map(|l| lease_kind(l).0)
                .collect();
            v.extend(r.claims_of(s).flat_map(|c| c.values.iter().cloned()));
            (s.clone(), v)
        })
        .collect();
    Ok(json!({
        "projects": projects,
        "nodes": nodes,
        "edges": edges,
        "names": names,
        "holds": holds,
    }))
}

/// SY-63's chips: the live sessions a handoff may go to, on any machine.
pub fn targets(store: &Store) -> Vec<Value> {
    let Ok(s) = sessions(store) else {
        return Vec::new();
    };
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for m in &s.machines {
        for x in &m.sessions {
            if seen.insert((x.surface.clone(), m.device.clone())) {
                out.push(json!({
                    "surface": x.surface,
                    "device": m.device,
                    "name": m.name,
                    "this": m.this,
                    "session": m.this.then(|| x.id.clone()),
                }));
            }
        }
    }
    out
}

/// SY-63's list: the hub's handoffs, newest first, and the chips.
pub fn handoffs(store: &Store) -> Result<Value, String> {
    Ok(json!({
        "handoffs": handoff::list(store).unwrap_or_default(),
        "targets": targets(store),
    }))
}

/// The baton of a project in the workspace: `<…>/<project>/SESSION-STATE.md`, at most three folders
/// down, relative to the root.
pub fn baton_of(root: &Path, project: &str) -> Option<String> {
    fn walk(dir: &Path, project: &str, depth: u32) -> Option<PathBuf> {
        let entries = std::fs::read_dir(dir).ok()?;
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
            })
            .collect();
        dirs.sort();
        for d in &dirs {
            if d.file_name().is_some_and(|n| n == project) && d.join("SESSION-STATE.md").is_file() {
                return Some(d.join("SESSION-STATE.md"));
            }
        }
        if depth == 0 {
            return None;
        }
        dirs.iter().find_map(|d| walk(d, project, depth - 1))
    }
    let found = walk(root, project, 2)?;
    found
        .strip_prefix(root)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
}

/// What the screen sends to hand a session off.
pub struct Offer<'a> {
    pub session: &'a str,
    pub to_surface: &'a str,
    pub to_session: Option<&'a str>,
    pub next: &'a str,
    pub pass: Vec<String>,
    pub let_go: Vec<String>,
}

/// Hands a live session on this machine off. Every live lease it holds that isn't let go passes.
/// The baton's change comes back as a proposal for the caller to save.
pub fn offer(
    store: &Store,
    root: &Path,
    o: &Offer,
) -> Result<(Handoff, Option<sy_write::Proposal>), String> {
    let r = store.read()?;
    let s = r
        .session(o.session)
        .filter(|s| s.live(now()))
        .ok_or("Only a live session on this machine can hand off.")?;
    if o.next.trim().is_empty() {
        return Err("Say what the next session should do first.".to_owned());
    }
    let project = project_of(&s.repo);
    let baton = baton_of(root, &project);
    let pass = if o.pass.is_empty() {
        live_leases(store)
            .into_iter()
            .filter(|l| l.local && l.lease.holder.session == s.id)
            .map(|l| l.lease.id)
            .filter(|id| !o.let_go.contains(id))
            .collect()
    } else {
        o.pass.clone()
    };
    let ask = Ask {
        from: s.id.clone(),
        to_surface: o.to_surface.to_owned(),
        to_session: o.to_session.map(str::to_owned),
        project: Some(project),
        root: baton.as_ref().map(|_| root.to_path_buf()),
        baton,
        fields: vec![("Next action".to_owned(), o.next.trim().to_owned())],
        pass,
        let_go: o.let_go.clone(),
    };
    let done = handoff::offer(store, &ask)?;
    Ok((done.handoff, done.proposal))
}

fn strs(v: &Value, k: &str) -> Vec<String> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The read methods, on the hub's own store. `handoff_offer` is in `api.rs`, which saves the
/// baton's proposal.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
    let s = |k: &str| params.get(k).and_then(Value::as_str);
    let store = hub()?;
    let v = match method {
        "coord_sessions" => serde_json::to_value(sessions(&store)?),
        "coord_claims" => serde_json::to_value(claims(&store)?),
        "coord_collision" => serde_json::to_value(collision(
            &store,
            s("session").ok_or("name the session")?,
            s("path"),
        )?),
        "coord_handoffs" => return handoffs(&store),
        "coord_family" => return family_tree(&store, s("project").filter(|p| !p.is_empty())),
        "handoff_cancel" => serde_json::to_value(handoff::cancel(
            &store,
            s("id").ok_or("name the handoff")?,
            s("why").unwrap_or("cancelled in the app"),
        )?),
        _ => return Err(format!("{method}: not a coordination method")),
    };
    v.map_err(|e| e.to_string())
}

/// `handoff_offer`'s parameters.
pub fn offer_params(params: &Value) -> Result<Offer<'_>, String> {
    let s = |k: &str| params.get(k).and_then(Value::as_str);
    Ok(Offer {
        session: s("session").ok_or("name the session")?,
        to_surface: s("to_surface").ok_or("name the app it goes to")?,
        to_session: s("to_session"),
        next: s("next").unwrap_or(""),
        pass: strs(params, "pass"),
        let_go: strs(params, "let_go"),
    })
}

/// The hub's store, for `api.rs`.
pub fn store() -> Result<Store, String> {
    hub()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sy_session::registry::{self, Begin};

    fn git(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
    }

    /// A repository with one commit, named `26-synapse`.
    fn repo(d: &Path) -> PathBuf {
        let r = d.join("26-synapse");
        std::fs::create_dir_all(r.join("src")).unwrap();
        git(&r, &["init", "-q", "-b", "main"]);
        git(&r, &["config", "user.email", "t@example.com"]);
        git(&r, &["config", "user.name", "T"]);
        std::fs::write(r.join("src/main.rs"), "fn main() {}\n").unwrap();
        git(&r, &["add", "."]);
        git(&r, &["commit", "-q", "-m", "one"]);
        r
    }

    fn begin(s: &Store, dir: &Path, surface: &str) -> String {
        registry::begin(
            s,
            &Begin {
                dir: dir.to_path_buf(),
                surface: surface.to_owned(),
                agent: surface.to_owned(),
                ..Begin::default()
            },
        )
        .unwrap()
        .id
    }

    #[test]
    fn the_live_sessions_are_grouped_by_machine_and_say_enforced_or_advised() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path().join("hub"));
        let r = repo(d.path());
        let cc = begin(&s, &r, "claude-code");
        let cx = begin(&s, &r, "codex");
        let v = sessions(&s).unwrap();
        assert_eq!(v.machines.len(), 1);
        assert!(v.machines[0].this);
        let rows = &v.machines[0].sessions;
        assert_eq!(rows.len(), 2);
        let by = |id: &str| rows.iter().find(|x| x.id == id).unwrap();
        assert_eq!(by(&cc).control, "enforced");
        assert_eq!(by(&cx).control, "advised");
        assert_eq!(by(&cc).project, "26-synapse");
        assert_eq!(by(&cc).state, "working");
        assert!(v.paused.is_empty());
        // An ended session drops off.
        registry::end(&s, &cx).unwrap();
        assert_eq!(sessions(&s).unwrap().machines[0].sessions.len(), 1);
    }

    #[test]
    fn a_paused_write_shows_both_scores_and_the_exact_words_the_agent_hears() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path().join("hub"));
        let r = repo(d.path());
        let cc = begin(&s, &r, "claude-code");
        let cx = begin(&s, &r, "codex");
        // Claude Code claims the file and a person put it first (so the outcome never rests on two
        // claims made in the same second); Codex then asks to write it.
        registry::claim(&s, &cc, "paths", &["src/main.rs".to_owned()]).unwrap();
        registry::pin(&s, &cc, true).unwrap();
        let v = score::check_paths(&s, &cx, &["src/main.rs".to_owned()]).unwrap();
        assert_eq!(v.paused.len(), 1, "{v:?}");
        let list = sessions(&s).unwrap();
        assert_eq!(list.paused.len(), 1);
        assert_eq!(list.paused[0].session, cx);
        assert_eq!(
            list.paused[0].holder_surface.as_deref(),
            Some("claude-code")
        );
        let row = list.machines[0]
            .sessions
            .iter()
            .find(|x| x.id == cx)
            .unwrap();
        assert_eq!(row.state, "paused");

        let c = collision(&s, &cx, None).unwrap();
        assert_eq!(c.continues.session, cc);
        assert_eq!(c.waits.control, "advised");
        assert!(!c.continues.score.factors.is_empty());
        assert!(
            c.told
                .starts_with("Synapse: another session continues on files you want.")
        );
        assert!(c.told.contains("src/main.rs"));
        assert_eq!(c.told, sy_session::contend::advised_warning(&v.paused));

        // The claim row says Codex waits on it.
        let rows = claims(&s).unwrap().rows;
        let held = rows.iter().find(|x| x.item == "src/main.rs").unwrap();
        assert_eq!(held.state, "waiting");
        assert_eq!(held.waiting.as_deref(), Some("codex"));
        assert_eq!(held.kind, "file");
        assert!(held.left_s.is_none());

        // Putting Codex first instead (the existing `session_pin`) lifts the pause at its next check.
        registry::pin(&s, &cc, false).unwrap();
        registry::pin(&s, &cx, true).unwrap();
        let v = score::check_paths(&s, &cx, &["src/main.rs".to_owned()]).unwrap();
        assert!(v.paused.is_empty());
        assert!(collision(&s, &cx, None).is_err());
    }

    #[test]
    fn leases_show_their_time_left_and_who_may_write() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path().join("hub"));
        let r = repo(d.path());
        let cc = begin(&s, &r, "claude-code");
        let g = lease::grant(
            &s,
            &cc,
            &lease::LeaseTarget::item("skill", "skills/figma-use"),
            lease::LeaseMode::Exclusive,
            600,
        )
        .unwrap();
        assert!(g.lease.is_some());
        let rows = claims(&s).unwrap().rows;
        let row = rows.iter().find(|x| x.item == "skills/figma-use").unwrap();
        assert_eq!(row.kind, "skill");
        assert_eq!(row.write, "holder");
        assert_eq!(row.state, "held");
        assert!(row.left_s.is_some_and(|l| l > 500 && l <= 600));
        assert_eq!(
            sessions(&s).unwrap().machines[0].sessions[0].claims,
            1,
            "a lease counts as a claim"
        );
    }

    #[test]
    fn a_handoff_from_the_screen_moves_the_leases_and_cancels() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path().join("hub"));
        let r = repo(d.path());
        let root = d.path().join("ws");
        std::fs::create_dir_all(root.join("07-projects/26-synapse")).unwrap();
        std::fs::write(
            root.join("07-projects/26-synapse/SESSION-STATE.md"),
            "# 26-synapse\n\n## Live handoff\n\n- **Next action:** build it\n",
        )
        .unwrap();
        assert_eq!(
            baton_of(&root, "26-synapse").as_deref(),
            Some("07-projects/26-synapse/SESSION-STATE.md")
        );
        let cc = begin(&s, &r, "claude-code");
        let g = lease::grant(
            &s,
            &cc,
            &lease::LeaseTarget::pattern("src/main.rs"),
            lease::LeaseMode::Exclusive,
            600,
        )
        .unwrap()
        .lease
        .unwrap();
        let empty = offer(
            &s,
            &root,
            &Offer {
                session: &cc,
                to_surface: "codex",
                to_session: None,
                next: " ",
                pass: vec![],
                let_go: vec![],
            },
        );
        assert!(empty.is_err());
        let (h, _proposal) = offer(
            &s,
            &root,
            &Offer {
                session: &cc,
                to_surface: "codex",
                to_session: None,
                next: "build the live-sessions rows",
                pass: vec![],
                let_go: vec![],
            },
        )
        .unwrap();
        assert_eq!(h.state, "offered");
        assert_eq!(h.to.surface, "codex");
        assert_eq!(h.leases.len(), 1);
        assert_eq!(h.leases[0].lease, g.lease.id);
        assert!(
            h.prompt.contains("build the live-sessions rows"),
            "{}",
            h.prompt
        );
        let v = handoffs(&s).unwrap();
        assert_eq!(v["handoffs"][0]["id"], h.id);
        assert_eq!(v["targets"][0]["surface"], "claude-code");
        let c = handoff::cancel(&s, &h.id, "test").unwrap();
        assert_eq!(c.state, "cancelled");
    }

    #[test]
    fn the_family_tree_is_cut_to_one_project() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path().join("hub"));
        let r = repo(d.path());
        let a = begin(&s, &r, "claude-code");
        let b = begin(&s, &r, "codex");
        family::link(
            &s,
            &b,
            &a,
            family::FamilyHow::Forked,
            Some("branch codex/x"),
        )
        .unwrap();
        let t = family_tree(&s, Some("26-synapse")).unwrap();
        assert_eq!(t["nodes"].as_array().unwrap().len(), 2);
        assert_eq!(t["projects"][0], "26-synapse");
        assert_eq!(t["edges"][0]["how"], "forked");
        let none = family_tree(&s, Some("elsewhere")).unwrap();
        assert!(none["nodes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn another_desktops_sessions_come_from_its_stream() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path().join("hub"));
        s.device().unwrap();
        // No peers: only this machine.
        assert_eq!(sessions(&s).unwrap().machines.len(), 1);
        assert_eq!(project_of("/x/26-synapse/.git"), "26-synapse");
        assert_eq!(project_of("/x/32-warpcore.git"), "32-warpcore");
    }
}
