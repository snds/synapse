//! Scoring and pausing between sessions that want the same thing (Stage L item L5.6, plan 18
//! §6.2–§6.3, D239, D266).
//!
//! A lease gives a session the right to an item (L5.4). The score decides who yields when two want
//! it (plan 13's [`crate::score`], first differing factor wins). This module puts the two together:
//!
//! - [`take`]: ask for a lease. A clash is still refused, as L5.4 does, and now each clash comes back
//!   scored: who would continue, and why.
//! - [`contested`]: leases two hubs granted while cut off from each other, paired and scored. Both
//!   carry on; git's merge stays the judge.
//! - [`review`]: what a session wants right now (its exclusive item leases and its uncommitted
//!   files), checked with [`crate::score::check_paths`]. Apps whose hooks can't stop a write
//!   (advised, D266) hear the result as a warning at their next prompt.
//! - [`guard`]: the git pre-commit guard. The committing session's staged files are checked the same
//!   way; a paused one stops the commit. It is the hard stop for advised apps, and a second one for
//!   enforced apps. [`fence`] checks a commit message's lease trailers for the commit-msg hook.
//!
//! Whether a pause is enforced or advised is the app's to say (`sy_surface::connect`), not the
//! hub's: the hub records the same pause either way. Everything fails open (LS11).

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::lease::{self, Fence, LeaseMode, LeaseState, LeaseTarget, LeaseView};
use crate::registry::{Registry, Session, Store, locate, now};
use crate::score::{self, Score, Verdict};

/// One live lease that stopped a grant, scored against the asker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LeaseContest {
    /// The lease in the way.
    pub lease: LeaseView,
    /// Its holder's session.
    pub holder: String,
    /// Whether the asker continues over the holder on the score.
    pub asker_continues: bool,
    /// Who continues and why, in a sentence: the deciding factor.
    pub verdict: String,
}

/// The answer to [`take`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LeaseTaken {
    /// The new lease; none when another session's lease clashes.
    pub lease: Option<LeaseView>,
    /// Each clashing lease, scored.
    pub contests: Vec<LeaseContest>,
}

/// Two leases on one target, granted on two hubs cut off from each other, and which session the
/// score would have continue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ContestedPair {
    pub a: LeaseView,
    pub b: LeaseView,
    /// The session that continues on the score.
    pub continues: String,
    pub verdict: String,
}

/// Asks for a lease. Granted when nothing clashes. Otherwise refused, as [`lease::grant`] is, with
/// each clash scored: the asker learns whether it would continue on the score, and why. Nothing is
/// paused here; a pause is recorded when a write is checked.
pub fn take(
    store: &Store,
    session: &str,
    target: &LeaseTarget,
    mode: LeaseMode,
    duration_s: u64,
) -> Result<LeaseTaken, String> {
    let g = lease::grant(store, session, target, mode, duration_s)?;
    if g.lease.is_some() {
        return Ok(LeaseTaken {
            lease: g.lease,
            contests: Vec::new(),
        });
    }
    let r = store.read()?;
    let at = now();
    let me = r
        .session(session)
        .ok_or_else(|| format!("{session}: no such session"))?;
    let paths = paths_of(target);
    let mut mine = score::of_session(me, &r, at, &paths);
    set_first(&mut mine, at, "asking now");
    let contests = g
        .conflicts
        .into_iter()
        .map(|v| {
            let (holder, theirs) = holder_score(&r, at, &v, &paths);
            let (asker_continues, verdict) = score::decide(&me.id, &mine, &holder, &theirs);
            LeaseContest {
                lease: v,
                holder,
                asker_continues,
                verdict,
            }
        })
        .collect();
    Ok(LeaseTaken {
        lease: None,
        contests,
    })
}

/// Every pair of contested live leases on overlapping targets, each scored.
pub fn contested(store: &Store) -> Result<Vec<ContestedPair>, String> {
    let views: Vec<LeaseView> = lease::list(store)?
        .into_iter()
        .filter(|v| v.state == LeaseState::Contested)
        .collect();
    if views.is_empty() {
        return Ok(Vec::new());
    }
    let r = store.read()?;
    let at = now();
    let mut out = Vec::new();
    for (i, a) in views.iter().enumerate() {
        for b in &views[i + 1..] {
            if a.repo != b.repo
                || a.lease.holder.session == b.lease.holder.session
                || !a.lease.target.overlaps(&b.lease.target)
                || !a.lease.mode.clashes(b.lease.mode)
            {
                continue;
            }
            let paths = paths_of(&a.lease.target);
            let (na, sa) = holder_score(&r, at, a, &paths);
            let (nb, sb) = holder_score(&r, at, b, &paths);
            let (a_wins, verdict) = score::decide(&na, &sa, &nb, &sb);
            out.push(ContestedPair {
                a: a.clone(),
                b: b.clone(),
                continues: if a_wins { na } else { nb },
                verdict,
            });
        }
    }
    Ok(out)
}

/// What a session wants now, checked: the paths of its own live exclusive item leases, and the
/// files it has changed and not committed. Records the pauses, as any write check does. An empty
/// verdict when it wants nothing.
pub fn review(store: &Store, session: &str) -> Result<Verdict, String> {
    let r = store.read()?;
    let me = r
        .session(session)
        .ok_or_else(|| format!("{session}: no such session"))?;
    let mut wanted: Vec<String> = lease::list(store)
        .unwrap_or_default()
        .into_iter()
        .filter(|v| v.local && v.lease.holder.session == me.id && v.holder_left_s > 0)
        .filter(|v| matches!(v.state, LeaseState::Held | LeaseState::Contested))
        .filter(|v| v.lease.mode == LeaseMode::Exclusive)
        .filter_map(|v| v.lease.target.item.map(|i| i.path))
        .collect();
    wanted.extend(crate::dirty(Path::new(&me.worktree)).unwrap_or_default());
    wanted.sort();
    wanted.dedup();
    if wanted.is_empty() {
        return Ok(Verdict {
            session: session.to_owned(),
            allowed: Vec::new(),
            paused: Vec::new(),
            notices: Vec::new(),
        });
    }
    score::check_paths(store, session, &wanted)
}

/// The pre-commit guard's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct CommitGuard {
    /// The session committing: the live session registered in this worktree that was heard from
    /// last. None when no session is registered here (a person, or an app Synapse doesn't see).
    pub session: Option<String>,
    /// The staged files checked, relative to the repository.
    pub staged: Vec<String>,
    /// The staged files whose writes are paused for that session: the commit stops.
    pub paused: Vec<crate::registry::Paused>,
    /// Things to say that don't stop the commit.
    pub notices: Vec<String>,
}

impl CommitGuard {
    /// Whether the commit stops.
    pub fn blocks(&self) -> bool {
        !self.paused.is_empty()
    }
}

/// The pre-commit guard for a commit in the worktree at `dir` of `staged` (paths relative to the
/// repository). The committing session's staged files are checked as writes; a paused one stops
/// the commit. With no session registered here, nothing stops: another session's lease on a
/// staged file is said, as a notice (D239: advisory unless an agent's own session is paused).
pub fn guard(store: &Store, dir: &Path, staged: &[String]) -> Result<CommitGuard, String> {
    let (repo, top, _) = locate(dir)?;
    let mut g = CommitGuard {
        session: None,
        staged: staged.to_vec(),
        paused: Vec::new(),
        notices: Vec::new(),
    };
    if staged.is_empty() {
        return Ok(g);
    }
    let r = store.read()?;
    let at = now();
    let Some(me) = committer(&r, &top, at) else {
        for v in lease::list(store)
            .unwrap_or_default()
            .into_iter()
            .filter(|v| {
                v.repo == repo
                    && v.lease.mode == LeaseMode::Exclusive
                    && matches!(v.state, LeaseState::Held | LeaseState::Contested)
            })
        {
            for p in staged.iter().filter(|p| v.lease.target.covers(p)) {
                g.notices.push(format!(
                    "{p}: {} holds a lease on it ({}). No session is registered in this worktree, so the commit goes on.",
                    v.lease.holder.session,
                    v.lease.target.words()
                ));
            }
        }
        return Ok(g);
    };
    g.session = Some(me.id.clone());
    let v = score::check_paths(store, &me.id, staged)?;
    g.paused = v.paused;
    g.notices = v.notices;
    Ok(g)
}

/// What an advised session (D266) is told at its next prompt when what it wants is paused: the
/// exact words, so the Coordination place (SY-62) shows what the agent hears.
pub fn advised_warning(paused: &[crate::registry::Paused]) -> String {
    let lines: Vec<String> = paused
        .iter()
        .map(|p| format!("- {}: {}", p.path, p.why))
        .collect();
    format!(
        "Synapse: another session continues on files you want. Don't write them for now:\n{}\nYour app can't be paused, so this is a warning. A commit that touches them will be stopped. Take other work, wait, or write a handoff and stop. A person can put this session first in the app.",
        lines.join("\n")
    )
}

/// What an enforced session's hook says when it stops a write (D266): the exact words.
pub fn enforced_stop(p: &crate::registry::Paused) -> String {
    format!(
        "Synapse paused writes to {} for this session. {} Wait for it to merge, take other work that doesn't touch this file, or write a handoff and stop. A person can put this session first in the app.",
        p.path, p.why
    )
}

/// The commit-msg check: each lease trailer's verdict. A `stale` one means a late commit from an old
/// holder, which the hook stops; `contested` and `unknown` don't stop it.
pub fn fence(store: &Store, message: &str) -> Result<Vec<Fence>, String> {
    lease::fence(store, message)
}

/// The live session registered in the worktree at `top` that was heard from last.
fn committer<'a>(r: &'a Registry, top: &str, at: u64) -> Option<&'a Session> {
    let top = canon(top);
    r.sessions
        .iter()
        .filter(|s| s.live(at) && canon(&s.worktree) == top)
        .max_by_key(|s| s.heartbeat)
}

/// A lease holder's name and score: a registered session here by its own score, anyone else as out
/// of reach.
fn holder_score(r: &Registry, at: u64, v: &LeaseView, paths: &[String]) -> (String, Score) {
    let h = &v.lease.holder;
    match r.session(&h.session).filter(|s| v.local && s.live(at)) {
        Some(s) => {
            let mut sc = score::of_session(s, r, at, paths);
            set_first(&mut sc, s.started, "already holds it");
            (s.id.clone(), sc)
        }
        None => (h.session.clone(), score::of_remote(&h.device, &h.surface)),
    }
}

/// The paths a target names, for the work-at-risk factor: an item's path; none for a pattern or a
/// branch.
fn paths_of(t: &LeaseTarget) -> Vec<String> {
    t.item.iter().map(|i| i.path.clone()).collect()
}

fn set_first(s: &mut Score, at: u64, words: &str) {
    if let Some(x) = s.factors.iter_mut().find(|x| x.key == "first") {
        x.value = at;
        words.clone_into(&mut x.words);
    }
}

fn canon(p: &str) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p))
}
