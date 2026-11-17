//! The phone's side of the hub (Stage L item L5.14; plan 18 §6.5 "The phone surface"; security
//! review LS12, LS14, LS15). The phone is a viewer and an approver, never a copy of the workspace.
//!
//! - **What a phone gets** ([`Down`]): one frame from each desktop, sealed for the phone's own
//!   X25519 key ([`crate::seal`]) and sent only through the relay. It holds this hub's signed event
//!   batch ([`stream::outbound`], persona walls first), its live sessions as plain lines, what it
//!   asks the phone to decide, and the devices it knows. No file content, prompt or transcript;
//!   a diff only inside an approval the person must judge (LS12: sealed, never in the clear).
//!   An unchanged view isn't sent again.
//! - **Asks** ([`offer`]): each thing waiting on the person carries a one-time value and a
//!   deadline. A new one goes with a push that says only "approval" and a count; the details are
//!   opened on the phone.
//! - **Decisions** ([`decide`], LS15): the phone signs each answer with its own ed25519 key. The
//!   hub that asked counts it only when the key is trusted for that device with the `phone` scope
//!   (`roster::allows(.., Ability::Approve)`), the signature matches, the one-time value is the
//!   ask's, the ask still waits, and the deadline hasn't passed. Late, reused, unsigned, forged or
//!   over-scoped answers are refused, and nothing changes.
//! - **Undo a join from the phone** (SY-P7): each join this hub knows within its 24 hours is an
//!   ask of kind `undo-join`. Approving it is [`roster::undo`], so the phone never holds a key
//!   that may add or remove devices; it answers the desktop's question.
//! - **What a phone sends** ([`Up`]): how far it has read this hub's stream, and its decisions,
//!   sealed for this hub. A phone's key never sends a stream or holds a lease (LS14).

use std::collections::BTreeMap;

use base64::Engine;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::device_key::DeviceKey;
use crate::registry::now;
use crate::roster::{self, Ability, Scope};
use crate::seal::{self, LinkKey};
use crate::store::{Store, err};
use crate::stream::{self, SENDABLE, Sealed, Signer, Walls};

/// The phone frames' version.
pub const VERSION: u32 = 1;
/// What a decision's signature covers starts with this, so it can't be taken for anything else.
const DECISION_DOMAIN: &str = "sy-phone-decision-v1";
/// The kind of an ask for a change or a call that waits on the person.
pub const APPROVAL: &str = "approval";
/// The kind of an ask to undo a device's join within its 24 hours.
pub const UNDO_JOIN: &str = "undo-join";
/// The push kind a new ask sends (the relay's `?notify=`).
pub const PUSH_KIND: &str = "approval";
/// The longest an ask may wait, in seconds.
pub const DEADLINE_MAX_S: u64 = 24 * 60 * 60;
/// How long a decided ask still shows on the phone, in seconds.
pub const DECIDED_SHOWN_S: u64 = 24 * 60 * 60;
/// An unchanged view is sent again after this long, so the phone knows the hub is up.
pub const RESEND_S: u64 = 10 * 60;
/// The longest title, in characters.
pub const TITLE_MAX: usize = 200;
/// The longest summary, in characters.
pub const SUMMARY_MAX: usize = 1_000;
/// The longest diff an ask carries, in bytes.
pub const DIFF_MAX: usize = 64 * 1024;
/// The most sessions a frame lists.
pub const SESSIONS_MAX: usize = 100;
/// The most decisions one frame from the phone may carry.
pub const DECISIONS_MAX: usize = 32;

/// Something this hub asks the phone to decide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PhoneAsk {
    pub id: String,
    /// The one-time value: 16 random bytes, base64url. A decision must carry it.
    pub nonce: String,
    /// [`APPROVAL`] or [`UNDO_JOIN`].
    pub kind: String,
    /// What waits, in a few words ("Change the figma-use skill").
    pub title: String,
    /// What it does, in plain words.
    pub summary: String,
    /// The change as a unified diff, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    /// The session that asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The app it runs in ("Claude Code").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// The project it is in ("26-synapse").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// For an [`UNDO_JOIN`]: the device that joined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// When it was asked, in seconds since 1970.
    #[ts(type = "number")]
    pub asked: u64,
    /// When it runs out, in seconds since 1970. An answer after this is refused.
    #[ts(type = "number")]
    pub deadline: u64,
    /// `waiting`, `approved`, `declined` or `expired`.
    pub state: String,
}

/// What a source of asks gives [`offer`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewAsk {
    pub title: String,
    pub summary: String,
    pub diff: Option<String>,
    pub session: Option<String>,
    pub app: Option<String>,
    pub project: Option<String>,
    /// How long it may wait, in seconds; at most [`DEADLINE_MAX_S`].
    pub wait_s: u64,
}

/// A phone's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "PhoneVerdict")]
pub enum Verdict {
    Approve,
    Decline,
}

impl Verdict {
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Approve => "approve",
            Verdict::Decline => "decline",
        }
    }
}

/// A phone's signed answer to one ask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PhoneDecision")]
pub struct Decision {
    pub v: u32,
    /// The hub that asked: only it may count the answer.
    pub hub: String,
    /// The ask's id.
    pub ask: String,
    /// The ask's one-time value.
    pub nonce: String,
    pub verdict: Verdict,
    /// The phone's device id and key id, as the roster names them.
    pub device: String,
    pub key: String,
    /// When the phone signed it, by the phone's clock (shown only; the hub's clock decides).
    #[ts(type = "number")]
    pub at: u64,
    /// The phone's ed25519 signature over [`Decision::signed_bytes`], base64.
    pub sig: String,
}

impl Decision {
    /// The bytes the signature covers: a JSON array in a fixed order, so the phone's web app makes
    /// the same bytes (`pwa/src/phone/decide.ts`).
    pub fn signed_bytes(&self) -> Vec<u8> {
        serde_json::json!([
            DECISION_DOMAIN,
            self.v,
            self.hub,
            self.ask,
            self.nonce,
            self.verdict.word(),
            self.device,
            self.key,
            self.at
        ])
        .to_string()
        .into_bytes()
    }
}

/// A live or recent session, as the phone lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PhoneSessionLine")]
pub struct SessionLine {
    pub id: String,
    /// Where it runs: `claude-code`, `cursor`, `codex`…
    pub surface: String,
    /// What it is working on: its item's title, else its item or branch.
    pub title: Option<String>,
    /// The project: the repository's folder name.
    pub project: String,
    /// `active`, `quiet`, `lost` or `ended`.
    pub state: String,
    /// It holds a write that a pin or a score paused.
    pub paused: bool,
    /// What it claimed, as written ("skills/figma-use/SKILL.md").
    pub claimed: Vec<String>,
    #[ts(type = "number")]
    pub started: u64,
    #[ts(type = "number | null")]
    pub ended: Option<u64>,
}

/// A device in the roster, as the phone lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PhoneDeviceLine")]
pub struct DeviceLine {
    pub device: String,
    pub name: Option<String>,
    pub scope: Scope,
    /// The hub that sent this frame.
    pub this: bool,
    /// When this hub last heard from it, in seconds since 1970.
    #[ts(type = "number | null")]
    pub seen_at: Option<u64>,
}

/// A hub's frame for a phone, once opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PhoneDown")]
pub struct Down {
    pub v: u32,
    pub from: String,
    pub to: String,
    /// This frame's number, rising.
    #[ts(type = "number")]
    pub n: u64,
    /// The hub's name ("Voyager-2").
    pub name: String,
    /// When it was made, by the hub's clock.
    #[ts(type = "number")]
    pub at: u64,
    /// The highest frame number read from this phone.
    #[ts(type = "number")]
    pub ack: u64,
    /// This hub's events after what the phone has read, signed; checked on the phone as
    /// `stream::accept` checks them.
    pub batch: Sealed,
    pub sessions: Vec<SessionLine>,
    pub asks: Vec<PhoneAsk>,
    pub devices: Vec<DeviceLine>,
    /// Every trusted device's roster entry, vouched for by this hub, so the phone can check
    /// batches from desktops that joined after it did. The phone counts an entry only when its
    /// signer is a desktop it already trusts.
    #[ts(type = "Array<unknown>")]
    pub roster: Vec<roster::Entry>,
}

/// A phone's frame for a hub, once opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PhoneUp")]
pub struct Up {
    pub v: u32,
    pub from: String,
    pub to: String,
    /// This frame's number from the phone, rising.
    #[ts(type = "number")]
    pub n: u64,
    /// How far the phone has read this hub's stream.
    #[ts(type = "number")]
    pub read: u64,
    pub decisions: Vec<Decision>,
}

/// A paired phone: its device id, key id and X25519 link key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phone {
    pub device: String,
    pub key: String,
    pub link: [u8; 32],
}

/// How one decision ended on this hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decided {
    pub ask: String,
    pub kind: String,
    pub verdict: Verdict,
    pub device: String,
}

fn b64u() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
}

fn random16() -> Result<[u8; 16], String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| format!("a one-time value: {e}"))?;
    Ok(b)
}

fn plain(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}

/// Asks the phone to decide something. Returns the ask, with its one-time value and deadline.
pub fn offer(store: &Store, a: &NewAsk) -> Result<PhoneAsk, String> {
    if !plain(&a.title, TITLE_MAX) {
        return Err(format!(
            "an ask's title is 1 to {TITLE_MAX} plain characters"
        ));
    }
    if !plain(&a.summary, SUMMARY_MAX) {
        return Err(format!(
            "an ask's summary is 1 to {SUMMARY_MAX} plain characters"
        ));
    }
    if a.diff.as_ref().is_some_and(|d| d.len() > DIFF_MAX) {
        return Err(format!("an ask's diff is at most {DIFF_MAX} bytes"));
    }
    for v in [&a.session, &a.app, &a.project].into_iter().flatten() {
        if !plain(v, 120) {
            return Err("an ask's session, app and project are short plain words".to_owned());
        }
    }
    if a.wait_s == 0 || a.wait_s > DEADLINE_MAX_S {
        return Err(format!("an ask waits 1 to {DEADLINE_MAX_S} seconds"));
    }
    let at = now();
    let ask = PhoneAsk {
        id: format!("pa-{}", crate::device_key::hex(&random16()?[..8])),
        nonce: b64u().encode(random16()?),
        kind: APPROVAL.to_owned(),
        title: a.title.clone(),
        summary: a.summary.clone(),
        diff: a.diff.clone(),
        session: a.session.clone(),
        app: a.app.clone(),
        project: a.project.clone(),
        device: None,
        asked: at,
        deadline: at + a.wait_s,
        state: "waiting".to_owned(),
    };
    insert(store, &ask)?;
    Ok(ask)
}

fn insert(store: &Store, a: &PhoneAsk) -> Result<bool, String> {
    let conn = store.open()?;
    let n = conn
        .execute(
            "INSERT OR IGNORE INTO phone_asks (id, nonce, deadline, state, json) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                a.id,
                a.nonce,
                a.deadline as i64,
                a.state,
                serde_json::to_string(a).map_err(|e| e.to_string())?
            ],
        )
        .map_err(err)?;
    Ok(n == 1)
}

/// Each join this hub knows that can still be undone, as an ask. Made once per join.
fn join_asks(store: &Store, at: u64) -> Result<(), String> {
    for j in roster::joins(store)? {
        if j.state != "live" || j.undo_until < at {
            continue;
        }
        let ask = PhoneAsk {
            id: format!("join-{}", j.device),
            nonce: b64u().encode(random16()?),
            kind: UNDO_JOIN.to_owned(),
            title: format!("{} joined", j.name),
            summary: format!(
                "Not you? Undo it until {}.",
                crate::ledger::iso(j.undo_until)
            ),
            diff: None,
            session: None,
            app: None,
            project: None,
            device: Some(j.device.clone()),
            asked: j.at,
            deadline: j.undo_until,
            state: "waiting".to_owned(),
        };
        insert(store, &ask)?;
    }
    Ok(())
}

/// Every ask still waiting, and those decided in the last day, newest first. An ask past its
/// deadline is marked `expired` here.
pub fn asks(store: &Store) -> Result<Vec<PhoneAsk>, String> {
    let at = now();
    let conn = store.open()?;
    conn.execute(
        "UPDATE phone_asks SET state = 'expired', json = json_set(json, '$.state', 'expired')
         WHERE state = 'waiting' AND deadline < ?1",
        [at as i64],
    )
    .map_err(err)?;
    let mut stmt = conn
        .prepare(
            "SELECT json FROM phone_asks WHERE state = 'waiting' OR COALESCE(decided_at, deadline) >= ?1
             ORDER BY json_extract(json, '$.asked') DESC, id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([at.saturating_sub(DECIDED_SHOWN_S) as i64], |r| {
            r.get::<_, String>(0)
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.iter()
        .map(|j| serde_json::from_str(j).map_err(|e| format!("an ask: {e}")))
        .collect()
}

/// How an ask stands now: `waiting`, `approved`, `declined` or `expired`. For the source that
/// offered it.
pub fn outcome(store: &Store, id: &str) -> Result<Option<String>, String> {
    let _ = asks(store)?;
    let conn = store.open()?;
    conn.query_row("SELECT state FROM phone_asks WHERE id = ?1", [id], |r| {
        r.get(0)
    })
    .optional()
    .map_err(err)
}

/// Counts a phone's decision, or refuses it (LS15). `at` is this hub's clock, in seconds since
/// 1970. Nothing changes when it is refused.
pub fn decide(store: &Store, d: &Decision, at: u64) -> Result<Decided, String> {
    if d.v != VERSION {
        return Err(format!("decision version {} isn't known here", d.v));
    }
    if d.hub != store.device()? {
        return Err(format!("{}: this decision is for another hub", d.ask));
    }
    // Trusted, for this device, not removed, and allowed to approve.
    let row: Option<(String, String)> = {
        let conn = store.open()?;
        conn.query_row(
            "SELECT device, public FROM lease_keys WHERE key = ?1 AND removed = 0",
            [&d.key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?
    };
    let Some((device, public)) = row else {
        return Err(format!("{}: this key isn't trusted", d.key));
    };
    if device != d.device {
        return Err(format!(
            "{}: this key isn't trusted for {}",
            d.key, d.device
        ));
    }
    if !roster::allows(store, &d.key, Ability::Approve)? {
        return Err(format!("{}: this key may not approve", d.key));
    }
    if d.sig.is_empty() {
        return Err(format!("{}: the decision isn't signed", d.ask));
    }
    roster::check_sig(&public, &d.signed_bytes(), &d.sig)
        .map_err(|_| format!("{}: the decision's signature doesn't match", d.ask))?;
    let mut conn = store.open()?;
    let tx = conn.transaction().map_err(err)?;
    let ask: Option<(String, i64, String, String)> = tx
        .query_row(
            "SELECT nonce, deadline, state, json FROM phone_asks WHERE id = ?1",
            [&d.ask],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(err)?;
    let Some((nonce, deadline, state, json)) = ask else {
        return Err(format!("{}: no such ask here", d.ask));
    };
    if nonce != d.nonce {
        return Err(format!("{}: the one-time value doesn't match", d.ask));
    }
    if state != "waiting" {
        return Err(format!("{}: decided already ({state})", d.ask));
    }
    if at > deadline as u64 {
        tx.execute(
            "UPDATE phone_asks SET state = 'expired', json = json_set(json, '$.state', 'expired')
             WHERE id = ?1",
            [&d.ask],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        return Err(format!("{}: too late; it ran out", d.ask));
    }
    let ask: PhoneAsk = serde_json::from_str(&json).map_err(|e| format!("an ask: {e}"))?;
    let word = match d.verdict {
        Verdict::Approve => "approved",
        Verdict::Decline => "declined",
    };
    let n = tx
        .execute(
            "UPDATE phone_asks SET state = ?2, decided_at = ?3, decided_by = ?4,
               json = json_set(json, '$.state', ?2)
             WHERE id = ?1 AND state = 'waiting'",
            params![d.ask, word, at as i64, d.device],
        )
        .map_err(err)?;
    if n != 1 {
        return Err(format!("{}: decided already", d.ask));
    }
    tx.commit().map_err(err)?;
    drop(conn);
    if ask.kind == UNDO_JOIN
        && d.verdict == Verdict::Approve
        && let Some(dev) = &ask.device
    {
        roster::undo(store, &DeviceKey::load(store)?, dev, at)?;
    }
    Ok(Decided {
        ask: d.ask.clone(),
        kind: ask.kind,
        verdict: d.verdict,
        device: d.device.clone(),
    })
}

/// The paired phones this hub trusts, with their link keys.
pub fn phones(store: &Store) -> Result<Vec<Phone>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    let conn = store.open()?;
    let mut stmt = conn
        .prepare(
            "SELECT device, key, link FROM lease_keys
             WHERE removed = 0 AND scope = 'phone' AND link IS NOT NULL ORDER BY rowid",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.into_iter()
        .map(|(device, key, link)| {
            Ok(Phone {
                device,
                key,
                link: roster::key_bytes(&link)?,
            })
        })
        .collect()
}

/// When this hub last sent each phone its view, in seconds since 1970: a phone's last sync, as
/// the Devices list shows it (L5.19).
pub fn last_sent(store: &Store) -> Result<BTreeMap<String, u64>, String> {
    if !store.db().exists() {
        return Ok(BTreeMap::new());
    }
    let conn = store.open()?;
    let mut stmt = conn
        .prepare("SELECT device, at FROM phone_sent")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))
        })
        .map_err(err)?
        .collect::<Result<BTreeMap<_, _>, _>>()
        .map_err(err)?;
    Ok(rows)
}

/// Whether a frame comes from a phone this hub trusts: its sender, when it does.
pub fn from_phone(store: &Store, frame: &[u8]) -> Result<Option<Phone>, String> {
    let Some((from, _)) = seal::peek(frame) else {
        return Ok(None);
    };
    Ok(phones(store)?.into_iter().find(|p| p.device == from))
}

/// The project a repository is: its folder's name.
fn project_of(repo: &str) -> String {
    let p = std::path::Path::new(repo);
    let p = if p.file_name().is_some_and(|n| n == ".git") {
        p.parent().unwrap_or(p)
    } else {
        p
    };
    p.file_name()
        .map(|n| n.to_string_lossy().trim_end_matches(".git").to_owned())
        .unwrap_or_default()
}

/// This hub's sessions a phone may see: those in the open class, live first, then those that ended
/// in the last day.
fn session_lines(store: &Store, walls: &dyn Walls, at: u64) -> Result<Vec<SessionLine>, String> {
    let r = store.read()?;
    let mut out: Vec<SessionLine> = r
        .sessions
        .iter()
        .filter(|s| s.ended.is_none_or(|e| e + DECIDED_SHOWN_S >= at))
        .filter(|s| walls.class_of(&s.repo).as_deref() == Some(SENDABLE))
        .map(|s| SessionLine {
            id: s.id.clone(),
            surface: s.surface.clone(),
            title: s
                .rank
                .as_ref()
                .and_then(|r| r.title.clone())
                .or_else(|| s.item.clone())
                .or_else(|| s.branch.clone()),
            project: project_of(&s.repo),
            state: s.state(at).to_owned(),
            paused: r.paused.iter().any(|p| p.session == s.id),
            claimed: r
                .claims
                .iter()
                .filter(|c| c.session == s.id && matches!(c.kind.as_str(), "item" | "paths"))
                .flat_map(|c| c.values.iter().cloned())
                .take(8)
                .collect(),
            started: s.started,
            ended: s.ended,
        })
        .collect();
    out.sort_by_key(|s| (s.ended.is_some(), std::cmp::Reverse(s.started)));
    out.truncate(SESSIONS_MAX);
    Ok(out)
}

fn device_lines(store: &Store, at: u64) -> Result<Vec<DeviceLine>, String> {
    let seen: BTreeMap<String, Option<u64>> = {
        let conn = store.open()?;
        let mut stmt = conn
            .prepare("SELECT device, seen_at FROM peers")
            .map_err(err)?;
        stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<i64>>(1)?.map(|x| x as u64),
            ))
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?
    };
    Ok(roster::devices(store)?
        .into_iter()
        .filter(|d| !d.removed)
        .map(|d| DeviceLine {
            seen_at: if d.this {
                Some(at)
            } else {
                seen.get(&d.device).copied().flatten()
            },
            device: d.device,
            name: d.name,
            scope: d.scope,
            this: d.this,
        })
        .collect())
}

/// This hub's frame for a phone, sealed for it, and whether it should push: `None` when nothing
/// changed since the last frame and it isn't time to say so again. `Some((frame, true))` when it
/// carries an ask the phone hasn't been told of.
#[allow(clippy::too_many_arguments)]
pub fn down_frame(
    store: &Store,
    key: &LinkKey,
    me: &str,
    phone: &Phone,
    walls: &dyn Walls,
    signer: &dyn Signer,
) -> Result<Option<(Vec<u8>, bool)>, String> {
    let at = now();
    join_asks(store, at)?;
    let (acked, got_n): (i64, i64) = {
        let conn = store.open()?;
        conn.execute(
            "INSERT OR IGNORE INTO peers (device) VALUES (?1)",
            [&phone.device],
        )
        .map_err(err)?;
        conn.query_row(
            "SELECT acked, got_n FROM peers WHERE device = ?1",
            [&phone.device],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(err)?
    };
    let batch = stream::outbound(store, walls, signer, acked as u64, stream::PAGE)?;
    let sessions = session_lines(store, walls, at)?;
    // A phone isn't asked to undo its own join.
    let asks: Vec<PhoneAsk> = asks(store)?
        .into_iter()
        .filter(|a| a.device.as_deref() != Some(phone.device.as_str()))
        .collect();
    let devices = device_lines(store, at)?;
    let name = devices
        .iter()
        .find(|d| d.this)
        .and_then(|d| d.name.clone())
        .unwrap_or_else(|| me.to_owned());
    // Unchanged since the last frame (leaving out what always changes): send nothing, unless it's
    // time to say the hub is still up.
    let digest = {
        let mut h = Sha256::new();
        h.update(
            serde_json::to_vec(&(&batch.after, &batch.through, &sessions, &asks))
                .map_err(|e| e.to_string())?,
        );
        h.update(
            serde_json::to_vec(
                &devices
                    .iter()
                    .map(|d| (&d.device, &d.name))
                    .collect::<Vec<_>>(),
            )
            .map_err(|e| e.to_string())?,
        );
        h.update(got_n.to_le_bytes());
        crate::device_key::hex(&h.finalize()[..16])
    };
    let last: Option<(String, i64)> = {
        let conn = store.open()?;
        conn.query_row(
            "SELECT digest, at FROM phone_sent WHERE device = ?1",
            [&phone.device],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?
    };
    if last
        .as_ref()
        .is_some_and(|(d, t)| *d == digest && (*t as u64) + RESEND_S > at)
    {
        return Ok(None);
    }
    let notify = {
        let conn = store.open()?;
        let mut stmt = conn
            .prepare("SELECT id FROM phone_asks WHERE state = 'waiting' AND notified = 0")
            .map_err(err)?;
        let fresh = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        asks.iter().any(|a| fresh.contains(&a.id))
    };
    let n: i64 = {
        let conn = store.open()?;
        conn.execute(
            "INSERT OR IGNORE INTO meta (key, value) VALUES ('frame_n', '0')",
            [],
        )
        .map_err(err)?;
        conn.query_row(
            "UPDATE meta SET value = CAST(value AS INTEGER) + 1 WHERE key = 'frame_n'
             RETURNING CAST(value AS INTEGER)",
            [],
            |r| r.get(0),
        )
        .map_err(err)?
    };
    let down = Down {
        v: VERSION,
        from: me.to_owned(),
        to: phone.device.clone(),
        n: n as u64,
        name,
        at,
        ack: got_n as u64,
        batch,
        sessions,
        asks,
        devices,
        roster: roster::vouch_all(store, &DeviceKey::load(store)?, at)?,
    };
    let plain = serde_json::to_vec(&down).map_err(|e| e.to_string())?;
    let frame = seal::seal(key, me, &phone.device, &phone.link, &plain)?;
    let conn = store.open()?;
    conn.execute(
        "INSERT INTO phone_sent (device, digest, at) VALUES (?1, ?2, ?3)
         ON CONFLICT (device) DO UPDATE SET digest = ?2, at = ?3",
        params![phone.device, digest, at as i64],
    )
    .map_err(err)?;
    Ok(Some((frame, notify)))
}

/// Marks every waiting ask as told to the phone, once its frame has gone with a push.
pub fn notified(store: &Store) -> Result<(), String> {
    let conn = store.open()?;
    conn.execute(
        "UPDATE phone_asks SET notified = 1 WHERE state = 'waiting'",
        [],
    )
    .map_err(err)?;
    Ok(())
}

/// Forgets what was last sent to a phone, so the next round sends its view again.
pub fn resend(store: &Store, device: &str) -> Result<(), String> {
    let conn = store.open()?;
    conn.execute("DELETE FROM phone_sent WHERE device = ?1", [device])
        .map_err(err)?;
    Ok(())
}

/// Opens a phone's frame and counts what it says: how far it has read, and each decision. Returns
/// the decisions counted and, in a sentence each, those refused.
pub fn receive(
    store: &Store,
    key: &LinkKey,
    me: &str,
    phone: &Phone,
    frame: &[u8],
) -> Result<(Vec<Decided>, Vec<String>), String> {
    let (from, plain) = seal::open(key, me, frame, |d| {
        (d == phone.device).then_some(phone.link)
    })?;
    let up: Up = serde_json::from_slice(&plain).map_err(|e| format!("a frame from {from}: {e}"))?;
    if up.v != VERSION || up.from != from || up.to != me {
        return Err(format!("a frame from {from} doesn't match its envelope"));
    }
    if up.decisions.len() > DECISIONS_MAX {
        return Err(format!("a frame from {from} carries too many decisions"));
    }
    let at = now();
    let (got_n, head) = {
        let conn = store.open()?;
        conn.execute("INSERT OR IGNORE INTO peers (device) VALUES (?1)", [&from])
            .map_err(err)?;
        let g: i64 = conn
            .query_row("SELECT got_n FROM peers WHERE device = ?1", [&from], |r| {
                r.get(0)
            })
            .map_err(err)?;
        (g as u64, stream::head(store)?)
    };
    {
        let conn = store.open()?;
        // A frame older than the last one read changes nothing but the time it was heard.
        if up.n > got_n {
            conn.execute(
                "UPDATE peers SET acked = ?2, got_n = ?3, heard = 'relay', seen_at = ?4 WHERE device = ?1",
                params![from, up.read.min(head) as i64, up.n as i64, at as i64],
            )
            .map_err(err)?;
        } else {
            conn.execute(
                "UPDATE peers SET heard = 'relay', seen_at = ?2 WHERE device = ?1",
                params![from, at as i64],
            )
            .map_err(err)?;
        }
    }
    let mut done = Vec::new();
    let mut refused = Vec::new();
    for d in &up.decisions {
        if d.device != from {
            refused.push(format!("{}: a decision from another device", d.ask));
            continue;
        }
        match decide(store, d, at) {
            Ok(x) => done.push(x),
            Err(e) => refused.push(e),
        }
    }
    if !done.is_empty() || up.n > got_n {
        // The phone's view changed: tell it.
        resend(store, &from)?;
    }
    Ok((done, refused))
}
