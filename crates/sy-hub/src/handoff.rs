//! Handoffs (plan 18 §6.2, plan 13 §6.5; Stage L item L5.7): one session passes its work to the
//! next, in any app, with nothing lost on the way. Screen SY-63 shows one before it is sent.
//!
//! A handoff writes three things, in the order the next agent needs them:
//!
//! - **The baton.** The project's `SESSION-STATE.md` Live handoff fields (Next action and the
//!   rest) are set through the writer as a proposal ([`sy_write::baton`]): compare-and-swap, a
//!   diff to review, exact undo. The hub never writes the workspace itself.
//! - **A ready prompt** for the next session: accept the handoff, read the baton, then the next
//!   action. It is built from typed fields only, never pasted text.
//! - **A notice** for every other live session in the repository: who hands what to which app,
//!   and which leases move or are let go.
//!
//! **Leases move without a gap.** The leases a handoff names are kept for the next session: the
//! sweep doesn't release them when the old session ends, and the old holder may no longer act on
//! them ([`crate::lease::holds`]). Their time still runs; a handoff never stretches a lease, so a
//! dead thread still lets go on time (X14). When the next session accepts, each lease still live
//! is passed in one step: a new grant on the same target, the next grant number, signed by this
//! machine's key, and the old grant released (so a late commit on the old trailer is stale). A
//! lease that ran out is reported, never revived. Leases the old session lets go are released at
//! once.
//!
//! **This machine only, for now.** The next session accepts on this hub, so leases pass between
//! sessions here. Handing to another machine needs the event stream and the transport (L5.8, L5.9).
//!
//! The accepting session joins the family tree as having **taken over** from the one that handed
//! off ([`crate::family`]). Every step is logged to the ledger: `handoff`, `handoff-accepted`,
//! `handoff-cancelled`, `handoff-lapsed` and `lease-passed`.

use std::path::Path;

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::lease::LeaseView;
use crate::registry::{Session, now};
use crate::steady::{self, Tick};
use crate::store::{Store, err};

/// An offered handoff no session took in this long lapses; its kept leases go back as on cancel.
pub const LAPSE_S: u64 = 7 * 24 * 60 * 60;
/// Ended handoffs stay listed this long.
const KEEP_S: u64 = 30 * 24 * 60 * 60;
/// The fields a handoff may set in the baton's Live handoff (D57's standing fields).
pub const FIELDS: [&str; 8] = [
    "Next action",
    "Last action",
    "Current focus",
    "Working set",
    "Open decisions",
    "Blocked on",
    "In-flight",
    "Agent thread",
];

/// What a session asks for when it hands off.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    /// The session handing off.
    pub from: String,
    /// The app the work goes to: `codex`, `claude-code`, `cursor`… (a surface name).
    pub to_surface: String,
    /// The next session, when it is already running here; otherwise whichever session of
    /// `to_surface` accepts first.
    pub to_session: Option<String>,
    /// The project's name, for people.
    pub project: Option<String>,
    /// The baton, relative to the workspace root, and the root.
    pub baton: Option<String>,
    pub root: Option<std::path::PathBuf>,
    /// Live handoff fields to set, by label. `Next action` is required.
    pub fields: Vec<(String, String)>,
    /// Leases to pass to the next session.
    pub pass: Vec<String>,
    /// Leases to let go now.
    pub let_go: Vec<String>,
}

/// One end of a handoff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct HandoffFrom {
    pub session: String,
    pub surface: String,
    pub agent: String,
    pub device: String,
}

/// Where it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct HandoffTo {
    pub surface: String,
    /// The session that took it (or the one it was offered to).
    pub session: Option<String>,
}

/// A lease named in a handoff, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct HandoffLease {
    /// The lease as the old session held it.
    pub lease: String,
    /// What it holds, for people.
    pub target: String,
    /// `kept` (waiting for the next session), `passed`, `ran-out`, `let-go`, or `returned` (the
    /// handoff was cancelled and the old session keeps it).
    pub state: String,
    /// The next session's lease, once passed, and its grant number for the commit trailer.
    pub new_lease: Option<String>,
    #[ts(type = "number | null")]
    pub grant: Option<u64>,
}

/// A field set in the baton.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct HandoffField {
    pub label: String,
    pub value: String,
}

/// A handoff as the hub keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Handoff {
    /// `h-` and 16 hex digits.
    pub id: String,
    pub repo: String,
    pub from: HandoffFrom,
    pub to: HandoffTo,
    pub project: Option<String>,
    /// The baton, relative to the workspace root.
    pub baton: Option<String>,
    pub fields: Vec<HandoffField>,
    pub leases: Vec<HandoffLease>,
    /// The ready prompt for the next session.
    pub prompt: String,
    /// What every other live session in the repository is told.
    pub notice: String,
    /// The sessions told, and those that have seen it.
    pub told: Vec<String>,
    pub seen: Vec<String>,
    /// `offered`, `accepted`, `cancelled` or `lapsed`.
    pub state: String,
    #[ts(type = "number")]
    pub at: u64,
    pub created: String,
    #[ts(type = "number | null")]
    pub ended_at: Option<u64>,
}

impl Handoff {
    /// What passes along it, for the tree's edge: `baton <path> · <targets>`.
    pub fn via(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(b) = &self.baton {
            parts.push(format!("baton {b}"));
        }
        parts.extend(
            self.leases
                .iter()
                .filter(|m| m.state != "let-go")
                .map(|m| m.target.clone()),
        );
        if parts.is_empty() {
            "handoff".to_owned()
        } else {
            parts.join(" · ")
        }
    }
}

/// The answer to [`offer`]: the handoff, and the baton's proposal for review.
#[derive(Debug, Clone)]
pub struct Offered {
    pub handoff: Handoff,
    /// The baton's change, to be applied or saved for review by the caller; none when there's no
    /// baton or it already reads so.
    pub proposal: Option<sy_write::Proposal>,
}

/// The answer to [`accept`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct HandoffAccepted {
    pub handoff: Handoff,
    /// The leases now held by the accepting session.
    pub passed: Vec<LeaseView>,
}

/// A notice waiting for a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct HandoffNotice {
    pub handoff: String,
    pub notice: String,
}

/// Offers a handoff. Checks everything first, then in one step: lets go of `let_go`, keeps `pass`
/// for the next session, tells the other live sessions, and logs it. The baton's change comes back
/// as a proposal; nothing is written to the workspace here.
pub fn offer(store: &Store, ask: &Ask) -> Result<Offered, String> {
    offer_at(store, ask, steady::now())
}

/// Accepts a handoff for `session`, a live session on this machine: passes each kept lease still
/// live, and records that `session` took over.
pub fn accept(store: &Store, id: &str, session: &str) -> Result<HandoffAccepted, String> {
    accept_at(store, id, session, steady::now())
}

/// Cancels an offered handoff. Its kept leases go back to the old session if it is still live,
/// and are released otherwise at the next look.
pub fn cancel(store: &Store, id: &str, why: &str) -> Result<Handoff, String> {
    cancel_at(store, id, why, steady::now())
}

pub(crate) fn cancel_at(store: &Store, id: &str, why: &str, t: Tick) -> Result<Handoff, String> {
    change(store, t, |tx, at, _| {
        let mut h = get(tx, id)?.ok_or_else(|| format!("{id}: no such handoff"))?;
        if h.state != "offered" {
            return Err(format!(
                "{id} is {}; only an offered handoff cancels",
                h.state
            ));
        }
        h.state = "cancelled".to_owned();
        h.ended_at = Some(at);
        for m in h.leases.iter_mut().filter(|m| m.state == "kept") {
            m.state = "returned".to_owned();
        }
        put(tx, &h)?;
        tx.execute("DELETE FROM handoff_leases WHERE handoff = ?1", [id])
            .map_err(err)?;
        note(
            tx,
            at,
            &h.repo,
            "handoff-cancelled",
            Some(&h.from.session),
            format!("{id} was cancelled: {}", one_line(why, 200)),
        )?;
        Ok(h)
    })
}

/// Every handoff this hub keeps, newest first.
pub fn list(store: &Store) -> Result<Vec<Handoff>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    change(store, steady::now(), |tx, _, _| all(tx))
}

/// The offered handoffs in `repo` waiting for an app: what a new session there should be shown
/// first (the session-start hook, L5.2).
pub fn pending_for(store: &Store, repo: &str, surface: &str) -> Result<Vec<Handoff>, String> {
    Ok(list(store)?
        .into_iter()
        .filter(|h| h.state == "offered" && h.repo == repo && h.to.surface == surface)
        .collect())
}

/// The handoff notices `session` hasn't seen, now marked seen.
pub fn take_notices(store: &Store, session: &str) -> Result<Vec<HandoffNotice>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    change(store, steady::now(), |tx, _, _| {
        let mut out = Vec::new();
        for mut h in all(tx)? {
            if h.told.iter().any(|s| s == session) && !h.seen.iter().any(|s| s == session) {
                h.seen.push(session.to_owned());
                put(tx, &h)?;
                out.push(HandoffNotice {
                    handoff: h.id.clone(),
                    notice: h.notice.clone(),
                });
            }
        }
        Ok(out)
    })
}

/// Whether a lease is kept in an offered handoff (the lease sweep and `holds` ask this).
pub(crate) fn in_open_handoff(conn: &rusqlite::Connection, lease: &str) -> Result<bool, String> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM handoff_leases l JOIN handoffs h ON h.id = l.handoff
             WHERE l.lease = ?1 AND h.state = 'offered'",
            [lease],
            |_| Ok(()),
        )
        .optional()
        .map_err(err)?
        .is_some())
}

// ---- At a given reading of the steady clock (tests use these).

pub(crate) fn offer_at(store: &Store, ask: &Ask, t: Tick) -> Result<Offered, String> {
    let to_surface = ask.to_surface.trim();
    if to_surface.is_empty()
        || to_surface.len() > 40
        || !to_surface
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(format!(
            "{:?} isn't an app name such as codex",
            ask.to_surface
        ));
    }
    if let Some(s) = &ask.to_session
        && !crate::family::id_ok(s)
    {
        return Err(format!("{s:?} isn't a session id"));
    }
    if ask.to_session.as_deref() == Some(ask.from.as_str()) {
        return Err("a session can't hand off to itself".to_owned());
    }
    let fields = fields(&ask.fields)?;
    if !fields.iter().any(|f| f.label == "Next action") {
        return Err("a handoff names the next action".to_owned());
    }
    for id in ask.pass.iter().chain(&ask.let_go) {
        if ask.pass.contains(id) && ask.let_go.contains(id) {
            return Err(format!("{id} can't be both passed on and let go"));
        }
    }
    let project = ask.project.as_deref().map(|p| one_line(p, 80));
    // The baton's proposal first: a field the writer can't write stops the handoff before
    // anything changes.
    let proposal = match (&ask.baton, &ask.root) {
        (Some(rel), Some(root)) => {
            let pairs: Vec<(String, String)> = fields
                .iter()
                .map(|f| (f.label.clone(), f.value.clone()))
                .collect();
            sy_write::baton::set_fields(root, rel, &pairs)?.map(|c| sy_write::Proposal {
                title: format!("Hand {} to {to_surface}", project.as_deref().unwrap_or(rel)),
                why: format!(
                    "{} hands off (plan 18 §6.2): the next session reads the baton first",
                    ask.from
                ),
                changes: vec![c],
            })
        }
        (Some(_), None) => return Err("name the workspace root the baton is in".to_owned()),
        _ => None,
    };
    let handoff = change(store, t, |tx, at, device| {
        let from =
            session(tx, &ask.from)?.ok_or_else(|| format!("{}: no such session", ask.from))?;
        if !from.live(at) {
            return Err(format!("{} isn't live; begin it again", ask.from));
        }
        if let Some(to) = &ask.to_session
            && let Some(s) = session(tx, to)?
            && s.repo != from.repo
        {
            return Err(format!("{to} works in another repository"));
        }
        let mut leases = Vec::new();
        for id in &ask.pass {
            let v = crate::lease::held_in(tx, id, &from.id, t)?;
            if in_open_handoff(tx, id)? {
                return Err(format!("{id} is already in another handoff"));
            }
            leases.push(HandoffLease {
                lease: id.clone(),
                target: v.lease.target.words(),
                state: "kept".to_owned(),
                new_lease: None,
                grant: None,
            });
        }
        let mut gone = Vec::new();
        for id in &ask.let_go {
            let v = crate::lease::held_in(tx, id, &from.id, t)?;
            gone.push(HandoffLease {
                lease: id.clone(),
                target: v.lease.target.words(),
                state: "let-go".to_owned(),
                new_lease: None,
                grant: None,
            });
        }
        let told: Vec<String> = live_sessions(tx, at)?
            .into_iter()
            .filter(|s| s.repo == from.repo && s.id != from.id)
            .filter(|s| ask.to_session.as_deref() != Some(s.id.as_str()))
            .map(|s| s.id)
            .collect();
        let id = new_id()?;
        let created = crate::ledger::iso(at);
        let name = project
            .clone()
            .or_else(|| ask.baton.clone())
            .unwrap_or_else(|| repo_name(&from.repo));
        let mut h = Handoff {
            id: id.clone(),
            repo: from.repo.clone(),
            from: HandoffFrom {
                session: from.id.clone(),
                surface: from.surface.clone(),
                agent: from.agent.clone(),
                device: device.to_owned(),
            },
            to: HandoffTo {
                surface: to_surface.to_owned(),
                session: ask.to_session.clone(),
            },
            project: project.clone(),
            baton: ask.baton.clone(),
            fields: fields.clone(),
            leases: leases.into_iter().chain(gone).collect(),
            prompt: String::new(),
            notice: String::new(),
            told,
            seen: Vec::new(),
            state: "offered".to_owned(),
            at,
            created,
            ended_at: None,
        };
        h.prompt = prompt(&h, &name);
        h.notice = notice(&h, &name);
        for m in &h.leases {
            if m.state == "let-go" {
                crate::lease::let_go_in(tx, &m.lease, &format!("handed off in {id}"), at)?;
            } else {
                tx.execute(
                    "INSERT INTO handoff_leases (lease, handoff) VALUES (?1, ?2)",
                    params![m.lease, id],
                )
                .map_err(err)?;
            }
        }
        put(tx, &h)?;
        note(
            tx,
            at,
            &h.repo,
            "handoff",
            Some(&h.from.session),
            format!(
                "{} offered {} to {}{}: {}",
                h.from.session,
                name,
                h.to.surface,
                h.to.session
                    .as_ref()
                    .map(|s| format!(" ({s})"))
                    .unwrap_or_default(),
                id
            ),
        )?;
        Ok(h)
    })?;
    Ok(Offered { handoff, proposal })
}

pub(crate) fn accept_at(
    store: &Store,
    id: &str,
    session: &str,
    t: Tick,
) -> Result<HandoffAccepted, String> {
    change(store, t, |tx, at, _| {
        let mut h = get(tx, id)?.ok_or_else(|| format!("{id}: no such handoff"))?;
        if h.state != "offered" {
            return Err(format!("{id} is {}; it can't be accepted", h.state));
        }
        let me = self::session(tx, session)?
            .ok_or_else(|| format!("{session}: no such session on this machine"))?;
        if !me.live(at) {
            return Err(format!("{session} isn't live; begin it again"));
        }
        if me.id == h.from.session {
            return Err("a session can't take over from itself".to_owned());
        }
        if me.repo != h.repo {
            return Err(format!("{session} works in another repository than {id}"));
        }
        if let Some(to) = &h.to.session
            && to != session
        {
            return Err(format!("{id} is offered to {to}, not {session}"));
        }
        if me.surface != h.to.surface {
            return Err(format!(
                "{id} goes to {}, and {session} runs in {}",
                h.to.surface, me.surface
            ));
        }
        let mut passed = Vec::new();
        for m in h.leases.iter_mut().filter(|m| m.state == "kept") {
            match crate::lease::pass_in(store, tx, &m.lease, session, t, at)? {
                Some(v) => {
                    m.state = "passed".to_owned();
                    m.new_lease = Some(v.lease.id.clone());
                    m.grant = Some(v.lease.grant);
                    passed.push(v);
                }
                None => m.state = "ran-out".to_owned(),
            }
        }
        tx.execute("DELETE FROM handoff_leases WHERE handoff = ?1", [id])
            .map_err(err)?;
        h.state = "accepted".to_owned();
        h.to.session = Some(session.to_owned());
        h.ended_at = Some(at);
        put(tx, &h)?;
        // The family tree: it took over, unless it already began from somewhere.
        if crate::family::member(tx, session)?.is_none() {
            crate::family::link_in(
                tx,
                session,
                &h.from.session,
                crate::family::FamilyHow::TookOver,
                Some(&h.via()),
                at,
            )?;
        }
        let lapsed: Vec<&str> = h
            .leases
            .iter()
            .filter(|m| m.state == "ran-out")
            .map(|m| m.target.as_str())
            .collect();
        note(
            tx,
            at,
            &h.repo,
            "handoff-accepted",
            Some(session),
            format!(
                "{session} ({}) took over from {} in {id}; {} lease(s) passed{}",
                me.surface,
                h.from.session,
                passed.len(),
                if lapsed.is_empty() {
                    String::new()
                } else {
                    format!("; ran out first: {}", lapsed.join(", "))
                }
            ),
        )?;
        Ok(HandoffAccepted { handoff: h, passed })
    })
}

// ---- Inside.

/// Runs `f` in one write transaction after ending leases that ran out and lapsing old handoffs,
/// then writes the ledger.
fn change<T>(
    store: &Store,
    t: Tick,
    f: impl FnOnce(&Transaction, u64, &str) -> Result<T, String>,
) -> Result<T, String> {
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let at = now();
    let device: String = tx
        .query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    lapse(&tx, at)?;
    crate::lease::sweep_in(&tx, t, at)?;
    let out = f(&tx, at, &device)?;
    tx.commit().map_err(err)?;
    drop(conn);
    let _ = crate::ledger::flush(store);
    Ok(out)
}

/// Lapses offered handoffs older than [`LAPSE_S`] and drops old ended ones.
fn lapse(tx: &Transaction, at: u64) -> Result<(), String> {
    for mut h in all(tx)? {
        if h.state == "offered" && at.saturating_sub(h.at) > LAPSE_S {
            h.state = "lapsed".to_owned();
            h.ended_at = Some(at);
            put(tx, &h)?;
            tx.execute("DELETE FROM handoff_leases WHERE handoff = ?1", [&h.id])
                .map_err(err)?;
            note(
                tx,
                at,
                &h.repo,
                "handoff-lapsed",
                Some(&h.from.session),
                format!("{} lapsed: no session took it in a week", h.id),
            )?;
        }
    }
    tx.execute(
        "DELETE FROM handoffs WHERE state != 'offered' AND at < ?1",
        [at.saturating_sub(KEEP_S) as i64],
    )
    .map_err(err)?;
    Ok(())
}

fn all(conn: &rusqlite::Connection) -> Result<Vec<Handoff>, String> {
    let mut stmt = conn
        .prepare("SELECT json FROM handoffs ORDER BY at DESC, rowid DESC")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.iter()
        .map(|j| serde_json::from_str(j).map_err(|e| format!("the hub's state: {e}")))
        .collect()
}

fn get(conn: &rusqlite::Connection, id: &str) -> Result<Option<Handoff>, String> {
    conn.query_row("SELECT json FROM handoffs WHERE id = ?1", [id], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .map_err(err)?
    .map(|j| serde_json::from_str(&j).map_err(|e| format!("the hub's state: {e}")))
    .transpose()
}

fn put(tx: &Transaction, h: &Handoff) -> Result<(), String> {
    let json = serde_json::to_string(h).map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT OR REPLACE INTO handoffs (id, repo, state, from_session, at, json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![h.id, h.repo, h.state, h.from.session, h.at as i64, json],
    )
    .map_err(err)?;
    Ok(())
}

fn session(conn: &rusqlite::Connection, id: &str) -> Result<Option<Session>, String> {
    conn.query_row("SELECT json FROM sessions WHERE id = ?1", [id], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .map_err(err)?
    .map(|j| serde_json::from_str(&j).map_err(|e| format!("the hub's state: {e}")))
    .transpose()
}

fn live_sessions(conn: &rusqlite::Connection, at: u64) -> Result<Vec<Session>, String> {
    let mut stmt = conn
        .prepare("SELECT json FROM sessions ORDER BY n")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let all: Vec<Session> = rows
        .iter()
        .map(|j| serde_json::from_str(j).map_err(|e| format!("the hub's state: {e}")))
        .collect::<Result<_, String>>()?;
    Ok(all.into_iter().filter(|s| s.live(at)).collect())
}

fn note(
    tx: &Transaction,
    at: u64,
    repo: &str,
    kind: &str,
    session: Option<&str>,
    what: String,
) -> Result<(), String> {
    tx.execute(
        "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![at as i64, repo, kind, session, what],
    )
    .map_err(err)?;
    Ok(())
}

/// The fields, checked: known labels in their usual spelling, each once, one line each.
fn fields(given: &[(String, String)]) -> Result<Vec<HandoffField>, String> {
    let mut out: Vec<HandoffField> = Vec::new();
    for (label, value) in given {
        let want = label.trim().to_lowercase();
        let Some(known) = FIELDS.iter().find(|f| f.to_lowercase() == want) else {
            return Err(format!(
                "{label:?} isn't a field a handoff sets; it sets {}",
                FIELDS.join(", ")
            ));
        };
        if out.iter().any(|f| f.label == *known) {
            return Err(format!("{known} is named twice"));
        }
        let v = value.trim();
        if v.is_empty() || v.contains(['\n', '\r']) || v.contains("<!--") {
            return Err(format!("{known} is one plain line"));
        }
        if v.chars().count() > sy_write::baton::MAX_VALUE {
            return Err(format!(
                "{known} is over {} characters",
                sy_write::baton::MAX_VALUE
            ));
        }
        out.push(HandoffField {
            label: (*known).to_owned(),
            value: v.to_owned(),
        });
    }
    Ok(out)
}

/// The ready prompt: what the next session does first, from typed fields only.
fn prompt(h: &Handoff, name: &str) -> String {
    let mut out = vec![format!(
        "You are taking over {name} from {} session {}.",
        h.from.surface, h.from.session
    )];
    let kept: Vec<&str> = h
        .leases
        .iter()
        .filter(|m| m.state == "kept")
        .map(|m| m.target.as_str())
        .collect();
    let mut step = 1;
    out.push(format!(
        "{step}. Accept the handoff first: `sy sessions handoff accept {} --id <your session id>`.{}",
        h.id,
        if kept.is_empty() {
            String::new()
        } else {
            format!(
                " It passes you these leases: {}. Put the `Sy-Lease:` trailer it prints on your commits.",
                kept.join("; ")
            )
        }
    ));
    step += 1;
    if let Some(b) = &h.baton {
        out.push(format!(
            "{step}. Read the baton first: {b}, its Live handoff section."
        ));
        step += 1;
    }
    if let Some(next) = h.fields.iter().find(|f| f.label == "Next action") {
        out.push(format!("{step}. Then the next action: {}", next.value));
    }
    for f in h.fields.iter().filter(|f| f.label != "Next action") {
        out.push(format!("- {}: {}", f.label, f.value));
    }
    out.join("\n")
}

/// The notice the other live sessions get.
fn notice(h: &Handoff, name: &str) -> String {
    let words = |state: &str| -> Vec<&str> {
        h.leases
            .iter()
            .filter(|m| m.state == state)
            .map(|m| m.target.as_str())
            .collect()
    };
    let (moving, gone) = (words("kept"), words("let-go"));
    let mut s = format!(
        "{name} passes from {} to {} at {}.",
        h.from.surface, h.to.surface, h.created
    );
    if !moving.is_empty() {
        s.push_str(&format!(" {} move with it.", moving.join(", ")));
    }
    if !gone.is_empty() {
        s.push_str(&format!(" {} are let go.", gone.join(", ")));
    }
    s
}

fn repo_name(repo: &str) -> String {
    let p = Path::new(repo.trim_end_matches('/'));
    let p = if p.file_name().is_some_and(|n| n == ".git") {
        p.parent().unwrap_or(p)
    } else {
        p
    };
    p.file_name().map_or_else(
        || repo.to_owned(),
        |n| n.to_string_lossy().trim_end_matches(".git").to_owned(),
    )
}

fn one_line(s: &str, max: usize) -> String {
    s.split(['\n', '\r'])
        .next()
        .unwrap_or("")
        .trim()
        .chars()
        .take(max)
        .collect()
}

/// `h-` and 16 hex digits, at random.
fn new_id() -> Result<String, String> {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).map_err(|e| format!("a handoff id: {e}"))?;
    Ok(format!(
        "h-{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    ))
}
