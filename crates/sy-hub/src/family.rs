//! The session family tree (plan 18 §6.2, from Agor; Stage L item L5.7): which session started
//! which, across apps. A session is **started** by a person, **forked** from another (a new
//! worktree or branch), opened as a **side chat** beside one, or **took over** from one in a
//! handoff ([`crate::handoff`]). Screen SY-64 draws it.
//!
//! - **One parent each, set once.** A session's parent never changes after it is recorded, and a
//!   link that would make a loop is refused. History doesn't change. A session with no parent yet
//!   can still learn one (sync may bring it later).
//! - **Across apps.** A parent may run in any app: a Claude Code session can fork a Codex one. A
//!   parent this machine has never seen (another device's, until sync, L5.9) is kept by its id
//!   and drawn as `elsewhere`.
//! - **Kept a month.** Sessions leave the registry a day after they end; their family rows stay
//!   for [`KEEP_S`], so a thread can be traced back past yesterday. The ledger keeps every link
//!   for good, as entries of kind `family`.
//!
//! Rows live in the hub's SQLite (schema step 5): one per session, with its parent.

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::registry::{Session, now};
use crate::store::{Store, err};

/// Family rows are kept this long after they were made.
pub const KEEP_S: u64 = 30 * 24 * 60 * 60;
/// The longest `via` text.
const MAX_VIA: usize = 200;

/// How a session began.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum FamilyHow {
    /// A person started it; it has no parent.
    Started,
    /// Forked from its parent: a new worktree or branch from the same work.
    Forked,
    /// A side chat opened beside its parent; its outcome goes back to the parent.
    SideChat,
    /// Took over from its parent in a handoff.
    TookOver,
}

impl FamilyHow {
    pub fn parse(s: &str) -> Option<FamilyHow> {
        match s {
            "started" => Some(FamilyHow::Started),
            "forked" | "fork" => Some(FamilyHow::Forked),
            "side-chat" | "side" => Some(FamilyHow::SideChat),
            "took-over" | "handoff" => Some(FamilyHow::TookOver),
            _ => None,
        }
    }

    /// For people: `started`, `forked`, `side chat`, `took over`.
    pub fn words(self) -> &'static str {
        match self {
            FamilyHow::Started => "started",
            FamilyHow::Forked => "forked",
            FamilyHow::SideChat => "side chat",
            FamilyHow::TookOver => "took over",
        }
    }
}

/// One session's place in the tree, as recorded when it was linked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct FamilyMember {
    pub session: String,
    pub parent: Option<String>,
    pub how: FamilyHow,
    /// What passed along the link, in a few words: `baton 07-projects/x/SESSION-STATE.md`,
    /// `worktree claude/tray-popover`, `branch codex/tray-fallback`.
    pub via: Option<String>,
    pub repo: String,
    pub surface: String,
    pub agent: String,
    pub model: Option<String>,
    pub branch: Option<String>,
    /// This hub's device id.
    pub device: String,
    /// When the session began, in seconds since 1970.
    #[ts(type = "number")]
    pub began: u64,
}

/// Records that `child` began from `parent`, how, and what passed along the link. The child must
/// be a session on this machine; the parent may be anywhere. Linking the same way again changes
/// nothing; another parent, or a loop, is refused.
pub fn link(
    store: &Store,
    child: &str,
    parent: &str,
    how: FamilyHow,
    via: Option<&str>,
) -> Result<FamilyMember, String> {
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let (m, logged) = link_in(&tx, child, parent, how, via, now())?;
    tx.commit().map_err(err)?;
    drop(conn);
    if logged {
        let _ = crate::ledger::flush(store);
    }
    Ok(m)
}

/// The same, inside the caller's transaction. Returns the member and whether it logged.
pub(crate) fn link_in(
    tx: &Transaction,
    child: &str,
    parent: &str,
    how: FamilyHow,
    via: Option<&str>,
    at: u64,
) -> Result<(FamilyMember, bool), String> {
    if how == FamilyHow::Started {
        return Err("a started session has no parent; link a fork, side chat or takeover".into());
    }
    if !id_ok(parent) {
        return Err(format!("{parent:?} isn't a session id"));
    }
    if child == parent {
        return Err(format!("{child} can't be its own parent"));
    }
    if let Some(v) = via
        && (v.trim().is_empty() || v.contains(['\n', '\r']) || v.chars().count() > MAX_VIA)
    {
        return Err(format!(
            "what passed along the link is one line of up to {MAX_VIA} characters"
        ));
    }
    let s = session(tx, child)?.ok_or_else(|| format!("{child}: no such session here"))?;
    prune(tx, at)?;
    // A row with no parent only says nothing was known yet; a parent, once set, stays.
    if let Some(m) = member(tx, child)?
        && let Some(p) = &m.parent
    {
        return if p == parent && m.how == how {
            Ok((m, false))
        } else {
            Err(format!(
                "{child} already began from {p}; a parent is set once"
            ))
        };
    }
    // A loop: the parent descends from the child.
    let mut up = Some(parent.to_owned());
    let mut steps = 0;
    while let Some(p) = up {
        if p == child {
            return Err(format!(
                "{parent} descends from {child}; that would make a loop"
            ));
        }
        steps += 1;
        if steps > 10_000 {
            break;
        }
        up = member(tx, &p)?.and_then(|m| m.parent);
    }
    let device = device(tx)?;
    // The parent gets a row of its own when this machine knows it, so the thread keeps its start
    // after the registry lets the parent go.
    if member(tx, parent)?.is_none()
        && let Some(ps) = session(tx, parent)?
    {
        put(
            tx,
            &of_session(&ps, None, FamilyHow::Started, None, &device),
            ps.started,
        )?;
    }
    let m = of_session(&s, Some(parent), how, via, &device);
    put(tx, &m, at)?;
    let what = format!(
        "{child} ({}) {} from {parent}{}",
        s.surface,
        match how {
            FamilyHow::Forked => "forked",
            FamilyHow::SideChat => "opened as a side chat",
            FamilyHow::TookOver => "took over",
            FamilyHow::Started => "began",
        },
        via.map(|v| format!(" · {v}")).unwrap_or_default()
    );
    tx.execute(
        "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, ?2, 'family', ?3, ?4)",
        params![at as i64, s.repo, child, what],
    )
    .map_err(err)?;
    Ok((m, true))
}

/// One node of the tree as it stands now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FamilyNode {
    pub member: FamilyMember,
    /// `live`, `waiting` (live, with a handoff it offered not yet taken, or paused writes),
    /// `ended`, or `elsewhere` (a parent this machine never saw).
    pub state: String,
    /// When it began, as an ISO 8601 time in UTC.
    pub began: String,
}

/// One link in the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FamilyEdge {
    pub from: String,
    /// The child; none for a handoff no session has taken yet.
    pub to: Option<String>,
    pub how: FamilyHow,
    /// What passed along it.
    pub via: Option<String>,
    /// For a handoff: its id.
    pub handoff: Option<String>,
    /// For a handoff not taken yet: the app it goes to.
    pub to_surface: Option<String>,
    /// A handoff offered and not taken yet.
    pub pending: bool,
}

/// The family tree of one repository, or of every one: nodes oldest first, and their links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FamilyTree {
    pub nodes: Vec<FamilyNode>,
    pub edges: Vec<FamilyEdge>,
}

/// The tree for `repo` (its shared git folder, as the registry names it), or for every
/// repository when none. Live sessions with no family row are roots.
pub fn tree(store: &Store, repo: Option<&str>) -> Result<FamilyTree, String> {
    if !store.db().exists() {
        return Ok(FamilyTree {
            nodes: Vec::new(),
            edges: Vec::new(),
        });
    }
    let reg = store.read()?;
    let conn = store.open()?;
    let at = now();
    let device = device(&conn)?;
    let mut members: Vec<FamilyMember> = {
        let mut stmt = conn
            .prepare("SELECT json FROM family WHERE ?1 IS NULL OR repo = ?1 ORDER BY at, rowid")
            .map_err(err)?;
        let rows = stmt
            .query_map([repo], |r| r.get::<_, String>(0))
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        rows.iter()
            .map(|j| serde_json::from_str(j).map_err(|e| format!("the hub's state: {e}")))
            .collect::<Result<_, String>>()?
    };
    for s in reg
        .sessions
        .iter()
        .filter(|s| repo.is_none_or(|r| s.repo == r))
    {
        if !members.iter().any(|m| m.session == s.id) {
            members.push(of_session(s, None, FamilyHow::Started, None, &device));
        }
    }
    let handoffs = crate::handoff::list(store)?;
    let open_from: Vec<&str> = handoffs
        .iter()
        .filter(|h| h.state == "offered")
        .map(|h| h.from.session.as_str())
        .collect();
    // Parents named but never seen here.
    let mut elsewhere: Vec<FamilyMember> = Vec::new();
    for m in &members {
        if let Some(p) = &m.parent
            && !members.iter().any(|x| &x.session == p)
            && !elsewhere.iter().any(|x| &x.session == p)
        {
            elsewhere.push(FamilyMember {
                session: p.clone(),
                parent: None,
                how: FamilyHow::Started,
                via: None,
                repo: m.repo.clone(),
                surface: String::new(),
                agent: String::new(),
                model: None,
                branch: None,
                device: String::new(),
                began: m.began,
            });
        }
    }
    let mut nodes: Vec<FamilyNode> = members
        .into_iter()
        .map(|m| {
            let s = reg.session(&m.session);
            let state = match s {
                Some(s) if s.live(at) => {
                    let paused = reg.paused.iter().any(|p| p.session == s.id);
                    if paused || open_from.contains(&s.id.as_str()) {
                        "waiting"
                    } else {
                        "live"
                    }
                }
                _ => "ended",
            };
            FamilyNode {
                began: crate::ledger::iso(m.began),
                member: m,
                state: state.to_owned(),
            }
        })
        .chain(elsewhere.into_iter().map(|m| FamilyNode {
            began: crate::ledger::iso(m.began),
            member: m,
            state: "elsewhere".to_owned(),
        }))
        .collect();
    nodes.sort_by(|a, b| {
        a.member
            .began
            .cmp(&b.member.began)
            .then(a.member.session.cmp(&b.member.session))
    });
    let mut edges: Vec<FamilyEdge> = nodes
        .iter()
        .filter_map(|n| {
            let p = n.member.parent.clone()?;
            Some(FamilyEdge {
                from: p,
                to: Some(n.member.session.clone()),
                how: n.member.how,
                via: n.member.via.clone(),
                handoff: None,
                to_surface: None,
                pending: false,
            })
        })
        .collect();
    for h in handoffs.iter().filter(|h| repo.is_none_or(|r| h.repo == r)) {
        match (h.state.as_str(), &h.to.session) {
            ("offered", _) => edges.push(FamilyEdge {
                from: h.from.session.clone(),
                to: None,
                how: FamilyHow::TookOver,
                via: Some(h.via()),
                handoff: Some(h.id.clone()),
                to_surface: Some(h.to.surface.clone()),
                pending: true,
            }),
            ("accepted", Some(to)) => {
                if let Some(e) = edges
                    .iter_mut()
                    .find(|e| e.to.as_deref() == Some(to) && e.from == h.from.session)
                {
                    e.handoff = Some(h.id.clone());
                } else {
                    // The successor already had a parent; the takeover still shows.
                    edges.push(FamilyEdge {
                        from: h.from.session.clone(),
                        to: Some(to.clone()),
                        how: FamilyHow::TookOver,
                        via: Some(h.via()),
                        handoff: Some(h.id.clone()),
                        to_surface: None,
                        pending: false,
                    });
                }
            }
            _ => {}
        }
    }
    Ok(FamilyTree { nodes, edges })
}

/// The chain from `session` up to its first ancestor: itself first.
pub fn ancestors(store: &Store, session: &str) -> Result<Vec<String>, String> {
    let conn = store.open()?;
    let mut out = vec![session.to_owned()];
    let mut up = member(&conn, session)?.and_then(|m| m.parent);
    while let Some(p) = up {
        if out.contains(&p) {
            break;
        }
        out.push(p.clone());
        up = member(&conn, &p)?.and_then(|m| m.parent);
    }
    Ok(out)
}

fn of_session(
    s: &Session,
    parent: Option<&str>,
    how: FamilyHow,
    via: Option<&str>,
    device: &str,
) -> FamilyMember {
    FamilyMember {
        session: s.id.clone(),
        parent: parent.map(str::to_owned),
        how,
        via: via.map(|v| v.trim().to_owned()),
        repo: s.repo.clone(),
        surface: s.surface.clone(),
        agent: s.agent.clone(),
        model: s.model.clone(),
        branch: s.branch.clone(),
        device: device.to_owned(),
        began: s.started,
    }
}

fn put(tx: &Transaction, m: &FamilyMember, at: u64) -> Result<(), String> {
    let json = serde_json::to_string(m).map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT OR REPLACE INTO family (session, parent, repo, at, json) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![m.session, m.parent, m.repo, at as i64, json],
    )
    .map_err(err)?;
    Ok(())
}

pub(crate) fn member(
    conn: &rusqlite::Connection,
    id: &str,
) -> Result<Option<FamilyMember>, String> {
    conn.query_row("SELECT json FROM family WHERE session = ?1", [id], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .map_err(err)?
    .map(|j| serde_json::from_str(&j).map_err(|e| format!("the hub's state: {e}")))
    .transpose()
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

fn device(conn: &rusqlite::Connection) -> Result<String, String> {
    conn.query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
        r.get(0)
    })
    .map_err(err)
}

fn prune(tx: &Transaction, at: u64) -> Result<(), String> {
    tx.execute(
        "DELETE FROM family WHERE at < ?1",
        [at.saturating_sub(KEEP_S) as i64],
    )
    .map_err(err)?;
    Ok(())
}

/// A session id as the apps make them: letters, digits, dashes, dots and underscores, up to 128.
pub(crate) fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}
