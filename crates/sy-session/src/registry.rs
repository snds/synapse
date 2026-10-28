//! The session registry, phase W1 (plan 13 §3, §6): who is working where, what each holds, and the
//! numbers handed out. One JSON file in the app's data folder, changed under a lock, so the CLI,
//! the hooks and the service see the same thing whether or not the service runs. It is live state:
//! delete it and nothing durable is lost, only who holds what right now.
//!
//! - **Sessions** go `active` → `quiet` (no heartbeat for [`QUIET_S`]) → `lost` (none for
//!   [`LOST_S`]). A lost session's claims are released, and the release is logged.
//! - **Claims** are advisory: a claim that conflicts with a live session's is refused and the
//!   conflict returned, never recorded over it (§6.1, P4).
//! - **Reserved numbers** (§6.4, P11): the next free ID of a kind in a file, counting the base, every
//!   place's additions and what's already reserved. Spent once the base has it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{Options, git, ids_in, places};

/// No heartbeat for this long: quiet.
pub const QUIET_S: u64 = 10 * 60;
/// No heartbeat for this long: lost, and its claims are released.
pub const LOST_S: u64 = 60 * 60;
/// Ended sessions stay listed this long.
const KEEP_ENDED_S: u64 = 24 * 60 * 60;
/// Reservations not spent within this long lapse.
const KEEP_RESERVED_S: u64 = 7 * 24 * 60 * 60;
/// The log keeps this many entries.
const LOG_MAX: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Session {
    pub id: String,
    /// The repository, as its shared git folder: the same for all of its worktrees.
    pub repo: String,
    pub worktree: String,
    pub branch: Option<String>,
    /// Where it runs: `claude-code`, `cursor`, `codex`, `cli`…
    pub surface: String,
    pub agent: String,
    pub model: Option<String>,
    /// The work-list item it's on.
    pub item: Option<String>,
    /// Its open pull request, when it has one.
    pub pr: Option<String>,
    #[ts(type = "number")]
    pub started: u64,
    #[ts(type = "number")]
    pub heartbeat: u64,
    /// When a person last sent it a prompt.
    #[ts(type = "number | null")]
    pub attended: Option<u64>,
    /// A person put it first (§6.3: your word).
    pub pinned: bool,
    /// Where its item lives: `checklist:<file>` or `github:<owner/repo>`.
    #[serde(default)]
    pub work: Option<String>,
    /// Its item's place in the work list when last read (§6.3: critical path, goal order).
    #[serde(default)]
    pub rank: Option<Rank>,
    #[ts(type = "number | null")]
    pub ended: Option<u64>,
}

impl Session {
    /// `active`, `quiet`, `lost` or `ended`.
    pub fn state(&self, now: u64) -> &'static str {
        let idle = now.saturating_sub(self.heartbeat);
        if self.ended.is_some() {
            "ended"
        } else if idle > LOST_S {
            "lost"
        } else if idle > QUIET_S {
            "quiet"
        } else {
            "active"
        }
    }

    /// Whether it still holds what it claimed.
    pub fn live(&self, now: u64) -> bool {
        matches!(self.state(now), "active" | "quiet")
    }
}

/// A session's item in its work list, for the score: how many open items wait on it, and which
/// goal it serves, counted among the goals that still have open work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Rank {
    pub item: String,
    /// The item's title; none when the work list doesn't have it.
    pub title: Option<String>,
    /// The item's status, or `missing`.
    pub status: String,
    /// Open items that wait on it, directly or through others; zero once it's done.
    pub critical: u32,
    pub goal: Option<String>,
    pub goal_title: Option<String>,
    /// Its goal's place among the goals with open work, from 0: the current goal.
    pub goal_index: Option<u32>,
    /// How many goals still have open work.
    pub goals_open: u32,
    #[ts(type = "number")]
    pub at: u64,
}

/// Reads a work list named the way a session stores it.
pub fn read_work(work: &str) -> Result<crate::work::WorkList, String> {
    if let Some(file) = work.strip_prefix("checklist:") {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
        Ok(crate::work::parse(&text, file))
    } else if let Some(repo) = work.strip_prefix("github:") {
        crate::work::github(repo)
    } else {
        Err(format!(
            "{work}: a work list is checklist:<file> or github:<owner/repo>"
        ))
    }
}

/// Where `item` stands in `list`.
pub fn rank_of(list: &crate::work::WorkList, item: &str, at: u64) -> Rank {
    let found = list.items.iter().find(|i| i.id.as_deref() == Some(item));
    let open_goals: Vec<&crate::work::Goal> = list
        .goals
        .iter()
        .filter(|g| {
            list.items
                .iter()
                .any(|i| i.open() && i.goal.as_ref() == Some(&g.id))
        })
        .collect();
    let goal = found.and_then(|i| i.goal.clone());
    let goal_index = goal
        .as_ref()
        .and_then(|g| open_goals.iter().position(|x| &x.id == g))
        .map(|n| n as u32);
    Rank {
        item: item.to_owned(),
        title: found.map(|i| i.title.clone()),
        status: found.map_or_else(|| "missing".to_owned(), |i| i.status.clone()),
        critical: found.filter(|i| i.open()).map_or(0, |i| i.dependents),
        goal_title: goal
            .as_ref()
            .and_then(|g| list.goals.iter().find(|x| &x.id == g))
            .map(|g| g.title.clone()),
        goal,
        goal_index,
        goals_open: open_goals.len() as u32,
        at,
    }
}

/// Names the item a session is on and where it lives, and ranks it there. A GitHub list is read
/// now, once, so a write check never waits on the network; a checklist is read again each time the
/// score is worked out.
pub fn set_item(store: &Store, id: &str, item: &str, work: &str) -> Result<Session, String> {
    let work = normalize_work(work)?;
    let list = read_work(&work)?;
    let rank = rank_of(&list, item, now());
    if rank.status == "missing" {
        return Err(format!("{item} isn't an item in {}", list.from));
    }
    store.change(|r, at| {
        let s = r.session_mut(id)?;
        s.item = Some(item.to_owned());
        s.work = Some(work.clone());
        s.rank = Some(rank.clone());
        let repo = s.repo.clone();
        r.note(
            at,
            &repo,
            "item",
            Some(id),
            format!(
                "{id} is on {item}{}",
                rank.title
                    .as_ref()
                    .map(|t| format!(" ({t})"))
                    .unwrap_or_default()
            ),
        );
        r.session(id)
            .cloned()
            .ok_or_else(|| format!("{id}: no such session"))
    })
}

/// `checklist:<file>` with the file made absolute, or `github:<owner/repo>` as given.
fn normalize_work(work: &str) -> Result<String, String> {
    if let Some(file) = work.strip_prefix("checklist:") {
        let abs = std::fs::canonicalize(file).map_err(|e| format!("{file}: {e}"))?;
        Ok(format!("checklist:{}", abs.display()))
    } else if work.starts_with("github:") {
        Ok(work.to_owned())
    } else {
        Err(format!(
            "{work}: a work list is checklist:<file> or github:<owner/repo>"
        ))
    }
}

/// What a session holds (§6.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Claim {
    pub session: String,
    /// `item`, `paths`, `branch`, `main` or `baton`.
    pub kind: String,
    /// Item ids, path patterns (`*` within a folder, `**` across), branch names or baton fields.
    pub values: Vec<String>,
    #[ts(type = "number")]
    pub at: u64,
}

pub const CLAIM_KINDS: [&str; 5] = ["item", "paths", "branch", "main", "baton"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Reservation {
    pub repo: String,
    /// The file the ID goes in, relative to the repository.
    pub file: String,
    pub id: String,
    pub session: Option<String>,
    #[ts(type = "number")]
    pub at: u64,
}

/// Something that happened, for the project's history (§6.3: every pause is logged).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Event {
    #[ts(type = "number")]
    pub at: u64,
    pub repo: String,
    /// `begin`, `end`, `lost`, `item`, `claim`, `release`, `pin`, `reserve`, `paused` or `cleared`.
    pub kind: String,
    pub session: Option<String>,
    pub what: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Registry {
    pub sessions: Vec<Session>,
    pub claims: Vec<Claim>,
    pub reserved: Vec<Reservation>,
    /// Paths whose writes are paused now: (session, path, the session or place that continues).
    pub paused: Vec<Paused>,
    pub log: Vec<Event>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Paused {
    pub session: String,
    pub path: String,
    pub holder: String,
    /// Why, in a sentence: the deciding factor.
    pub why: String,
}

impl Registry {
    pub fn session(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }

    fn session_mut(&mut self, id: &str) -> Result<&mut Session, String> {
        self.sessions
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("{id}: no such session"))
    }

    pub fn claims_of<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Claim> + 'a {
        self.claims.iter().filter(move |c| c.session == id)
    }

    fn note(&mut self, at: u64, repo: &str, kind: &str, session: Option<&str>, what: String) {
        self.log.push(Event {
            at,
            repo: repo.to_owned(),
            kind: kind.to_owned(),
            session: session.map(str::to_owned),
            what,
        });
        if self.log.len() > LOG_MAX {
            let extra = self.log.len() - LOG_MAX;
            self.log.drain(..extra);
        }
    }

    /// Releases lost sessions' claims, drops old ended sessions and lapsed reservations.
    pub fn expire(&mut self, now: u64) {
        let lost: Vec<(String, String)> = self
            .sessions
            .iter()
            .filter(|s| s.state(now) == "lost")
            .filter(|s| self.claims.iter().any(|c| c.session == s.id))
            .map(|s| (s.id.clone(), s.repo.clone()))
            .collect();
        for (id, repo) in lost {
            self.claims.retain(|c| c.session != id);
            self.paused.retain(|p| p.session != id);
            self.note(
                now,
                &repo,
                "lost",
                Some(&id),
                format!("{id} went quiet for over an hour; its claims were released"),
            );
        }
        self.sessions
            .retain(|s| s.ended.is_none_or(|e| now.saturating_sub(e) < KEEP_ENDED_S));
        self.reserved
            .retain(|r| now.saturating_sub(r.at) < KEEP_RESERVED_S);
    }
}

/// Where the registry lives.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn at(dir: impl Into<PathBuf>) -> Store {
        Store { dir: dir.into() }
    }

    /// The app's own data folder: `…/sy/sessions`.
    pub fn default_dir() -> Option<PathBuf> {
        Some(
            directories::ProjectDirs::from("design", "snds", "sy")?
                .data_local_dir()
                .join("sessions"),
        )
    }

    fn file(&self) -> PathBuf {
        self.dir.join("registry.json")
    }

    /// The registry as it stands, expired to now (not saved).
    pub fn read(&self) -> Result<Registry, String> {
        let mut r = self.load()?;
        r.expire(now());
        Ok(r)
    }

    fn load(&self) -> Result<Registry, String> {
        match std::fs::read_to_string(self.file()) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("the session registry: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
            Err(e) => Err(format!("the session registry: {e}")),
        }
    }

    /// Changes the registry under its lock: load, expire, change, save atomically.
    pub fn change<T>(
        &self,
        f: impl FnOnce(&mut Registry, u64) -> Result<T, String>,
    ) -> Result<T, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let _lock = Lock::take(&self.dir.join("registry.lock"))?;
        let at = now();
        let mut r = self.load()?;
        r.expire(at);
        let out = f(&mut r, at)?;
        let tmp = self
            .dir
            .join(format!("registry.{}.tmp", std::process::id()));
        let text = serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, self.file()).map_err(|e| e.to_string())?;
        Ok(out)
    }
}

/// A lock file made with create-new; a lock older than [`Lock::STALE`] is taken over.
struct Lock(PathBuf);

impl Lock {
    const STALE: Duration = Duration::from_secs(10);

    fn take(path: &Path) -> Result<Lock, String> {
        for _ in 0..250 {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
            {
                Ok(_) => return Ok(Lock(path.to_owned())),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let old = std::fs::metadata(path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|m| m.elapsed().ok())
                        .is_some_and(|age| age > Self::STALE);
                    if old {
                        let _ = std::fs::remove_file(path);
                    } else {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
                Err(e) => return Err(format!("the session registry's lock: {e}")),
            }
        }
        Err("the session registry is busy; try again".to_owned())
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The repository a folder is in, as its shared git folder, and the worktree's top and branch.
pub fn locate(dir: &Path) -> Result<(String, String, Option<String>), String> {
    let common = git(dir, &["rev-parse", "--git-common-dir"])?;
    let common = Path::new(common.trim());
    let common = if common.is_absolute() {
        common.to_path_buf()
    } else {
        dir.join(common)
    };
    let common =
        std::fs::canonicalize(&common).map_err(|e| format!("{}: {e}", common.display()))?;
    let top = git(dir, &["rev-parse", "--show-toplevel"])?;
    let branch = git(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .ok()
        .map(|b| b.trim().to_owned())
        .filter(|b| !b.is_empty());
    Ok((common.display().to_string(), top.trim().to_owned(), branch))
}

/// Who a session is when it starts.
#[derive(Debug, Clone, Default)]
pub struct Begin {
    /// The agent app's own session id, when it has one, so a resumed session keeps its record.
    pub id: Option<String>,
    pub dir: PathBuf,
    pub surface: String,
    pub agent: String,
    pub model: Option<String>,
    pub item: Option<String>,
    /// Where the item lives: `checklist:<file>` or `github:<owner/repo>`.
    pub work: Option<String>,
    pub pr: Option<String>,
}

/// Registers a session, or brings a known one back to life.
pub fn begin(store: &Store, b: &Begin) -> Result<Session, String> {
    let (repo, worktree, branch) = locate(&b.dir)?;
    let session = begin_inner(store, b, repo, worktree, branch)?;
    match (&b.item, &b.work) {
        (Some(item), Some(work)) => set_item(store, &session.id, item, work),
        _ => Ok(session),
    }
}

fn begin_inner(
    store: &Store,
    b: &Begin,
    repo: String,
    worktree: String,
    branch: Option<String>,
) -> Result<Session, String> {
    store.change(|r, at| {
        let id = b.id.clone().unwrap_or_else(|| new_id(&b.surface));
        if let Some(s) = r.sessions.iter_mut().find(|s| s.id == id) {
            s.heartbeat = at;
            s.ended = None;
            s.worktree.clone_from(&worktree);
            s.branch.clone_from(&branch);
            if b.item.is_some() {
                s.item.clone_from(&b.item);
            }
            if b.pr.is_some() {
                s.pr.clone_from(&b.pr);
            }
            return Ok(s.clone());
        }
        let s = Session {
            id: id.clone(),
            repo: repo.clone(),
            worktree: worktree.clone(),
            branch: branch.clone(),
            surface: b.surface.clone(),
            agent: b.agent.clone(),
            model: b.model.clone(),
            item: b.item.clone(),
            pr: b.pr.clone(),
            started: at,
            heartbeat: at,
            attended: None,
            pinned: false,
            work: None,
            rank: None,
            ended: None,
        };
        r.sessions.push(s.clone());
        r.note(
            at,
            &repo,
            "begin",
            Some(&id),
            format!(
                "{} ({}) began on {}",
                id,
                b.surface,
                branch.as_deref().unwrap_or("a detached HEAD")
            ),
        );
        Ok(s)
    })
}

/// Renews a session's claims; `attended` when a person just sent it a prompt.
pub fn heartbeat(store: &Store, id: &str, attended: bool) -> Result<Session, String> {
    store.change(|r, at| {
        let s = r.session_mut(id)?;
        if s.ended.is_some() {
            return Err(format!("{id} has ended; begin it again"));
        }
        s.heartbeat = at;
        if attended {
            s.attended = Some(at);
        }
        Ok(s.clone())
    })
}

/// Ends a session and releases its claims.
pub fn end(store: &Store, id: &str) -> Result<(), String> {
    store.change(|r, at| {
        let s = r.session_mut(id)?;
        s.ended = Some(at);
        let repo = s.repo.clone();
        r.claims.retain(|c| c.session != id);
        r.paused.retain(|p| p.session != id);
        r.note(
            at,
            &repo,
            "end",
            Some(id),
            format!("{id} ended and released its claims"),
        );
        Ok(())
    })
}

/// A person puts a session first, or takes that back (§6.3: your word). Never an agent's call: the
/// CLI asks at a terminal, the app on a click.
pub fn pin(store: &Store, id: &str, on: bool) -> Result<(), String> {
    store.change(|r, at| {
        let s = r.session_mut(id)?;
        s.pinned = on;
        let repo = s.repo.clone();
        r.note(
            at,
            &repo,
            "pin",
            Some(id),
            if on {
                format!("{id} was put first by a person")
            } else {
                format!("{id} is no longer first")
            },
        );
        Ok(())
    })
}

/// A claim that overlaps a live session's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Conflict {
    pub holder: String,
    pub kind: String,
    pub values: Vec<String>,
    /// Whether the asker continues over the holder on the score.
    pub asker_continues: bool,
    /// Who continues on it and why (§6.3).
    pub verdict: String,
}

/// The answer to a claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Claimed {
    /// Recorded: nothing overlapped, or the asker continues over every holder on the score.
    pub claimed: bool,
    pub conflicts: Vec<Conflict>,
}

/// Claims something for a session. Where it overlaps a live session's claim, the score decides, the
/// same way it decides writes: the claim is recorded only if the asker continues over every holder.
/// Either way the conflicts come back, each with the verdict.
pub fn claim(store: &Store, id: &str, kind: &str, values: &[String]) -> Result<Claimed, String> {
    if !CLAIM_KINDS.contains(&kind) {
        return Err(format!(
            "{kind}: a claim is one of {}",
            CLAIM_KINDS.join(", ")
        ));
    }
    if kind != "main" && values.is_empty() {
        return Err(format!("a {kind} claim names what it holds"));
    }
    store.change(|r, at| {
        let me = r
            .session(id)
            .ok_or_else(|| format!("{id}: no such session"))?
            .clone();
        if !me.live(at) {
            return Err(format!("{id} isn't live; begin it again"));
        }
        let mut conflicts = Vec::new();
        for c in &r.claims {
            let Some(other) = r.session(&c.session) else {
                continue;
            };
            if other.id == me.id || other.repo != me.repo || !other.live(at) || c.kind != kind {
                continue;
            }
            let shared: Vec<String> = match kind {
                "main" => vec!["main".to_owned()],
                "paths" => values
                    .iter()
                    .filter(|v| c.values.iter().any(|w| overlaps(v, w)))
                    .cloned()
                    .collect(),
                _ => values
                    .iter()
                    .filter(|v| c.values.contains(v))
                    .cloned()
                    .collect(),
            };
            if !shared.is_empty() {
                // The asker's first claim is now, after the holder's, which is when it claimed.
                let mut mine = crate::score::of_session(&me, r, at, &shared);
                if let Some(first) = mine.factors.iter_mut().find(|x| x.key == "first") {
                    first.value = at.max(c.at + 1);
                    first.words = "claiming now".to_owned();
                }
                let mut theirs = crate::score::of_session(other, r, at, &shared);
                if let Some(first) = theirs.factors.iter_mut().find(|x| x.key == "first") {
                    first.value = c.at;
                    first.words = "already holds it".to_owned();
                }
                conflicts.push(Conflict {
                    holder: other.id.clone(),
                    kind: kind.to_owned(),
                    values: shared,
                    asker_continues: crate::score::decide(&me.id, &mine, &other.id, &theirs).0,
                    verdict: crate::score::verdict(&me.id, &mine, &other.id, &theirs),
                });
            }
        }
        let claimed = conflicts.iter().all(|c| c.asker_continues);
        if claimed {
            r.claims.push(Claim {
                session: id.to_owned(),
                kind: kind.to_owned(),
                values: values.to_vec(),
                at,
            });
            let what = if kind == "main" {
                format!("{id} claimed main")
            } else {
                format!("{id} claimed {kind}: {}", values.join(", "))
            };
            r.note(at, &me.repo, "claim", Some(id), what);
        }
        Ok(Claimed { claimed, conflicts })
    })
}

/// Releases a session's claims of a kind, or all of them.
pub fn release(store: &Store, id: &str, kind: Option<&str>) -> Result<usize, String> {
    store.change(|r, at| {
        let repo = r.session(id).map(|s| s.repo.clone()).unwrap_or_default();
        let before = r.claims.len();
        r.claims
            .retain(|c| !(c.session == id && kind.is_none_or(|k| c.kind == k)));
        let n = before - r.claims.len();
        if n > 0 {
            r.note(
                at,
                &repo,
                "release",
                Some(id),
                format!("{id} released {n} claim(s)"),
            );
        }
        Ok(n)
    })
}

/// Whether two path patterns can name the same file: either matches the other, or one is a folder
/// prefix of the other.
pub fn overlaps(a: &str, b: &str) -> bool {
    glob(a, b) || glob(b, a) || under(a, b) || under(b, a)
}

fn under(pattern: &str, path: &str) -> bool {
    let dir = pattern.trim_end_matches("/**").trim_end_matches('/');
    !dir.contains('*') && path.starts_with(&format!("{dir}/"))
}

/// `*` matches within one folder, `**` across folders.
pub fn glob(pattern: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p {
            [] => s.is_empty(),
            [b'*', b'*', rest @ ..] => {
                let rest = rest.strip_prefix(b"/").unwrap_or(rest);
                (0..=s.len()).any(|i| go(rest, &s[i..]))
            }
            [b'*', rest @ ..] => (0..=s.len())
                .take_while(|i| !s[..*i].contains(&b'/'))
                .any(|i| go(rest, &s[i..])),
            [c, rest @ ..] => s.first() == Some(c) && go(rest, &s[1..]),
        }
    }
    go(pattern.as_bytes(), path.as_bytes())
}

/// The next free ID with `prefix` in `file`, reserved for `session`. Counts the base's file, every
/// place's additions (committed or not), and IDs already reserved there.
pub fn reserve(
    store: &Store,
    dir: &Path,
    file: &str,
    prefix: &str,
    session: Option<&str>,
) -> Result<String, String> {
    if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_uppercase()) || prefix.len() > 3 {
        return Err(format!(
            "{prefix}: a prefix is one to three capital letters, such as D"
        ));
    }
    let (repo, _, _) = locate(dir)?;
    let used = used_ids(dir, file)?;
    store.change(|r, at| {
        // Spent: the base has it now.
        r.reserved
            .retain(|x| !(x.repo == repo && x.file == file && used.base.contains(&x.id)));
        let held: BTreeSet<String> = r
            .reserved
            .iter()
            .filter(|x| x.repo == repo && x.file == file)
            .map(|x| x.id.clone())
            .collect();
        let top = used
            .all
            .iter()
            .chain(held.iter())
            .filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        let id = format!("{prefix}{}", top + 1);
        r.reserved.push(Reservation {
            repo: repo.clone(),
            file: file.to_owned(),
            id: id.clone(),
            session: session.map(str::to_owned),
            at,
        });
        r.note(
            at,
            &repo,
            "reserve",
            session,
            format!("{id} reserved in {file}"),
        );
        Ok(id)
    })
}

struct Used {
    /// In the base's copy of the file.
    base: BTreeSet<String>,
    /// There, plus every place's additions.
    all: BTreeSet<String>,
}

fn used_ids(dir: &Path, file: &str) -> Result<Used, String> {
    let w = places(dir, &Options::default())?;
    let as_added = |t: &str| -> String { t.lines().map(|l| format!("+{l}\n")).collect() };
    let base = git(&w.top, &["show", &format!("{}:{file}", w.base_sha)])
        .map(|t| ids_in(&as_added(&t)))
        .unwrap_or_default();
    let mut all = base.clone();
    for p in &w.places {
        let head = crate::head_of(&w.top, p)?;
        if let Ok(t) = git(&w.top, &["show", &format!("{head}:{file}")]) {
            all.extend(ids_in(&as_added(&t)));
        }
        if let Some(d) = p.path.as_deref()
            && let Ok(t) = std::fs::read_to_string(Path::new(d).join(file))
        {
            all.extend(ids_in(&as_added(&t)));
        }
    }
    Ok(Used { base, all })
}

fn new_id(surface: &str) -> String {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tag: String = surface
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(12)
        .collect();
    format!(
        "{}-{:x}",
        if tag.is_empty() { "s" } else { &tag },
        n & 0xffff_ffff_ffff
    )
}
