//! The priority score and the write check, phase W1 (plan 13 §6.3, P5, P6).
//!
//! When two places in one repository would write the same file, the score decides which continues.
//! It compares factor by factor in a fixed order, and the first factor that differs decides, so
//! every verdict has one plain reason. Nothing is summed or weighed out of sight.
//!
//! 1. **Your word:** a person put it first.
//! 2. **Someone is there:** a person sent it a prompt in the last [`ATTENDED_S`].
//! 3. **Critical path:** open items in the work list that wait on its item.
//! 4. **Goal order:** its item is in the current goal (the first with open work), not a later one.
//!    A session with no item ranks below any that has one.
//! 5. **Close to done:** it has an open pull request.
//! 6. **Work at risk:** lines it hasn't committed in the contested files.
//! 7. **Can't be paused:** a place Synapse can't reach (no registered session) keeps going anyway.
//! 8. **First claim:** whoever claimed the file, or began, first.
//!
//! Only a registered session's writes can be paused. It fails open: any error lets the write
//! through, which the hook says in its message.
//!
//! Since L5.6 a live exclusive lease (L5.4) counts as wanting its target: its holder is weighed
//! like a session that changed or claimed the file, and a holder on another device like a place
//! out of reach. A lease is the right to an item; the score decides who yields when two want it.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::lease::{LeaseMode, LeaseState, LeaseView};
use crate::registry::{Paused, Rank, Registry, Session, Store, now, overlaps, rank_of, read_work};
use crate::{Options, Place, git, places};

/// A prompt this recent means someone is there.
pub const ATTENDED_S: u64 = 15 * 60;
/// A place no session is registered for counts only when it has committed this recently, or has
/// uncommitted changes.
pub const UNREGISTERED_RECENT_S: u64 = 2 * 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Factor {
    /// `word`, `attended`, `critical`, `goal`, `done`, `risk`, `unreachable` or `first`.
    pub key: String,
    #[ts(type = "number")]
    pub value: u64,
    /// The value in words.
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Score {
    pub factors: Vec<Factor>,
}

const LABEL: [(&str, &str); 8] = [
    ("word", "your word"),
    ("attended", "someone is there"),
    ("critical", "critical path"),
    ("goal", "goal order"),
    ("done", "close to done"),
    ("risk", "work at risk"),
    ("unreachable", "can't be paused"),
    ("first", "first claim"),
];

fn f(key: &str, value: u64, words: String) -> Factor {
    Factor {
        key: key.to_owned(),
        value,
        words,
    }
}

fn label(key: &str) -> &'static str {
    LABEL
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("a tie", |(_, l)| l)
}

/// A registered session's score on `paths` (none: the score in general).
pub fn of_session(s: &Session, r: &Registry, at: u64, paths: &[String]) -> Score {
    let rank = live_rank(s, at);
    let attended = s
        .attended
        .is_some_and(|t| at.saturating_sub(t) <= ATTENDED_S);
    let risk = if paths.is_empty() {
        0
    } else {
        at_risk(Path::new(&s.worktree), paths)
    };
    let first = r
        .claims_of(&s.id)
        .filter(|c| c.kind == "paths")
        .filter(|c| {
            paths
                .iter()
                .any(|p| c.values.iter().any(|v| overlaps(v, p)))
        })
        .map(|c| c.at)
        .min()
        .unwrap_or(s.started);
    Score {
        factors: vec![
            f(
                "word",
                u64::from(s.pinned),
                if s.pinned {
                    "put first".into()
                } else {
                    "no".into()
                },
            ),
            f(
                "attended",
                u64::from(attended),
                if attended {
                    "a prompt in the last 15 minutes".into()
                } else {
                    "no recent prompt".into()
                },
            ),
            critical(rank.as_ref()),
            goal(rank.as_ref()),
            f(
                "done",
                u64::from(s.pr.is_some()),
                s.pr.as_ref()
                    .map_or_else(|| "no pull request".into(), |p| format!("pull request {p}")),
            ),
            f("risk", risk, lines(risk)),
            f("unreachable", 0, "registered, so it can be paused".into()),
            f("first", first, format!("since {}", clock(first))),
        ],
    }
}

/// The score of a place no session is registered for: Synapse can't reach it.
pub fn of_place(p: &Place, paths: &[String]) -> Score {
    let risk = match &p.path {
        Some(d) if !paths.is_empty() => at_risk(Path::new(d), paths),
        _ => 0,
    };
    Score {
        factors: vec![
            f("word", 0, "no".into()),
            f("attended", 0, "unknown".into()),
            f("critical", 0, "unknown: no registered session".into()),
            f("goal", 0, "unknown: no registered session".into()),
            f("done", 0, "unknown".into()),
            f("risk", risk, lines(risk)),
            f(
                "unreachable",
                1,
                if p.kind == "remote" {
                    "a remote branch, out of reach".into()
                } else {
                    "no registered session".into()
                },
            ),
            f("first", p.when, format!("last commit {}", clock(p.when))),
        ],
    }
}

/// The score of a lease holder on another device (L5.6): Synapse can't pause it from here.
pub fn of_remote(device: &str, surface: &str) -> Score {
    Score {
        factors: vec![
            f("word", 0, "no".into()),
            f("attended", 0, "unknown".into()),
            f("critical", 0, "unknown: a session on another device".into()),
            f("goal", 0, "unknown: a session on another device".into()),
            f("done", 0, "unknown".into()),
            f("risk", 0, "unknown".into()),
            f(
                "unreachable",
                1,
                format!("a {surface} session on {device}, out of reach"),
            ),
            f("first", 0, "unknown".into()),
        ],
    }
}

/// The session's item rank, read again from a checklist so it follows items as they close; a
/// GitHub rank is the one read when the item was set. A list that can't be read keeps the last rank.
fn live_rank(s: &Session, at: u64) -> Option<Rank> {
    let (Some(item), Some(work)) = (&s.item, &s.work) else {
        return s.rank.clone();
    };
    if work.starts_with("checklist:")
        && let Ok(list) = read_work(work)
    {
        return Some(rank_of(&list, item, at));
    }
    s.rank.clone()
}

fn critical(rank: Option<&Rank>) -> Factor {
    match rank {
        None => f("critical", 0, "no item named".into()),
        Some(r) if r.status == "missing" => {
            f("critical", 0, format!("{} isn't in the work list", r.item))
        }
        Some(r) => f(
            "critical",
            u64::from(r.critical),
            match r.critical {
                0 => format!("nothing waits on {}", r.item),
                1 => format!("1 open item waits on {}", r.item),
                n => format!("{n} open items wait on {}", r.item),
            },
        ),
    }
}

/// The current goal ranks highest; a later goal lower; no goal or no item, zero.
fn goal(rank: Option<&Rank>) -> Factor {
    match rank.and_then(|r| r.goal_index.map(|i| (r, i))) {
        None => f(
            "goal",
            0,
            rank.map_or_else(
                || "no item named".into(),
                |r| format!("{} is in no goal with open work", r.item),
            ),
        ),
        Some((r, i)) => {
            let title = r
                .goal_title
                .clone()
                .or_else(|| r.goal.clone())
                .unwrap_or_default();
            f(
                "goal",
                u64::from(r.goals_open.saturating_sub(i)),
                if i == 0 {
                    format!("{} is in the current goal, {title}", r.item)
                } else {
                    format!(
                        "{} is in a later goal, {title} ({} of {})",
                        r.item,
                        i + 1,
                        r.goals_open
                    )
                },
            )
        }
    }
}

/// Which continues: `Greater` means `a`. The first factor that differs decides; an earlier first
/// claim wins.
pub fn compare(a: &Score, b: &Score) -> (Ordering, &'static str) {
    for (x, y) in a.factors.iter().zip(&b.factors) {
        let o = if x.key == "first" {
            y.value.cmp(&x.value)
        } else {
            x.value.cmp(&y.value)
        };
        if o != Ordering::Equal {
            return (o, label(&x.key));
        }
    }
    (Ordering::Equal, "a tie")
}

/// Whether `a` continues over `b`, and why. A full tie goes by name order, so both sides of a tie
/// reach the same answer and neither pauses the other.
pub fn decide(a: &str, sa: &Score, b: &str, sb: &Score) -> (bool, String) {
    let (o, why) = compare(sa, sb);
    let a_wins = match o {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => a <= b,
    };
    let (win, lose, sw, sl) = if a_wins {
        (a, b, sa, sb)
    } else {
        (b, a, sb, sa)
    };
    if o == Ordering::Equal {
        return (
            a_wins,
            format!("{a} and {b} tie on every factor; {win} continues, by name order."),
        );
    }
    let words = |s: &Score| {
        s.factors
            .iter()
            .find(|x| label(&x.key) == why)
            .map_or(String::new(), |x| x.words.clone())
    };
    (
        a_wins,
        format!(
            "{win} continues on {why} ({win}: {}; {lose}: {}).",
            words(sw),
            words(sl)
        ),
    )
}

/// "… continues on …", with both sides' words for the deciding factor.
pub fn verdict(a: &str, sa: &Score, b: &str, sb: &Score) -> String {
    decide(a, sa, b, sb).1
}

/// Lines not committed in `paths`, in the worktree at `dir`: changed lines in tracked files, all
/// lines in new ones.
fn at_risk(dir: &Path, paths: &[String]) -> u64 {
    let mut args = vec!["diff", "--numstat", "HEAD", "--"];
    args.extend(paths.iter().map(String::as_str));
    let tracked: u64 = git(dir, &args)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut n = l.split('\t');
            let add = n.next()?.parse::<u64>().ok()?;
            let del = n.next()?.parse::<u64>().ok()?;
            Some(add + del)
        })
        .sum();
    let mut args = vec!["ls-files", "--others", "--exclude-standard", "--"];
    args.extend(paths.iter().map(String::as_str));
    let new: u64 = git(dir, &args)
        .unwrap_or_default()
        .lines()
        .filter_map(|f| std::fs::read_to_string(dir.join(f)).ok())
        .map(|t| t.lines().count() as u64)
        .sum();
    tracked + new
}

fn lines(n: u64) -> String {
    match n {
        0 => "nothing uncommitted there".to_owned(),
        1 => "1 line not committed".to_owned(),
        n => format!("{n} lines not committed"),
    }
}

/// `HH:MM` UTC on the day, or the date for older times: enough to tell who was first.
fn clock(t: u64) -> String {
    if t == 0 {
        return "unknown".to_owned();
    }
    let days = t / 86_400;
    let (h, m) = ((t % 86_400) / 3600, (t % 3600) / 60);
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02} UTC")
}

/// The answer to "can I write these?".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Verdict {
    pub session: String,
    /// The paths asked about, relative to the repository.
    pub allowed: Vec<String>,
    /// Paths whose writes are paused for this session, each with who continues and why.
    pub paused: Vec<Paused>,
    /// Paths this session continues on over another place, said once so it knows.
    pub notices: Vec<String>,
}

/// Can session `id` write `paths` (absolute, or relative to its worktree)? Records which paths are
/// paused for it now, and logs each pause and each clearing.
pub fn check_paths(store: &Store, id: &str, paths: &[String]) -> Result<Verdict, String> {
    let r = store.read()?;
    let at = now();
    let me = r
        .session(id)
        .ok_or_else(|| format!("{id}: no such session"))?
        .clone();
    if !me.live(at) {
        return Err(format!("{id} isn't live; begin it again"));
    }
    let top = PathBuf::from(&me.worktree);
    let rel: Vec<String> = paths
        .iter()
        .map(|p| relative(&top, p))
        .collect::<Result<_, _>>()?;
    let w = places(&top, &Options::default())?;
    let same = |a: &str, b: &str| canon(a) == canon(b);

    // Everyone else who might write these: live registered sessions in this repo, and places with
    // no registered session that are recent or have uncommitted changes.
    let others: Vec<&Session> = r
        .sessions
        .iter()
        .filter(|s| s.id != me.id && s.repo == me.repo && s.live(at))
        .collect();
    let place_of = |s: &Session| {
        w.places
            .iter()
            .find(|p| p.path.as_deref().is_some_and(|d| same(d, &s.worktree)))
    };
    let strangers: Vec<&Place> = w
        .places
        .iter()
        .filter(|p| !p.path.as_deref().is_some_and(|d| same(d, &me.worktree)))
        .filter(|p| {
            !p.path
                .as_deref()
                .is_some_and(|d| others.iter().any(|s| same(d, &s.worktree)))
        })
        .filter(|p| !p.uncommitted.is_empty() || at.saturating_sub(p.when) <= UNREGISTERED_RECENT_S)
        .collect();
    // Live exclusive leases of others in this repo (L5.6). A hub that can't list them goes on
    // without them (LS11).
    let leases: Vec<LeaseView> = crate::lease::list(store)
        .unwrap_or_default()
        .into_iter()
        .filter(|v| matches!(v.state, LeaseState::Held | LeaseState::Contested))
        .filter(|v| v.lease.mode == LeaseMode::Exclusive)
        .filter(|v| v.repo == me.repo && v.lease.holder.session != me.id)
        .collect();
    let covers = |v: &LeaseView, p: &str| v.lease.target.covers(p);

    let mut verdict = Verdict {
        session: id.to_owned(),
        allowed: Vec::new(),
        paused: Vec::new(),
        notices: Vec::new(),
    };
    for p in &rel {
        let one = std::slice::from_ref(p);
        let mine = of_session(&me, &r, at, one);
        let mut stopped: Option<Paused> = None;
        for o in &others {
            let changed = place_of(o).is_some_and(|pl| touches(&pl.changed, p));
            let claimed = r
                .claims_of(&o.id)
                .any(|c| c.kind == "paths" && c.values.iter().any(|v| overlaps(v, p)));
            let leased = leases
                .iter()
                .any(|v| v.lease.holder.session == o.id && covers(v, p));
            if !(changed || claimed || leased) {
                continue;
            }
            let theirs = of_session(o, &r, at, one);
            let (continues, says) = decide(&me.id, &mine, &o.id, &theirs);
            if !continues {
                stopped.get_or_insert(Paused {
                    session: me.id.clone(),
                    path: p.clone(),
                    holder: o.id.clone(),
                    why: says,
                });
            } else {
                verdict
                    .notices
                    .push(format!("{p}: {says} {}'s writes there are paused.", o.id));
            }
        }
        for pl in &strangers {
            if !touches(&pl.changed, p) {
                continue;
            }
            let theirs = of_place(pl, one);
            let (continues, says) = decide(&me.id, &mine, &pl.name, &theirs);
            if !continues {
                stopped.get_or_insert(Paused {
                    session: me.id.clone(),
                    path: p.clone(),
                    holder: pl.name.clone(),
                    why: says,
                });
            } else {
                verdict.notices.push(format!(
                    "{p}: {says} {} can't be reached, so it may still change it; whichever merges second rebases.",
                    pl.name
                ));
            }
        }
        // A lease held on another device: its session can't be paused from here.
        for v in leases.iter().filter(|v| !v.local && covers(v, p)) {
            let holder = &v.lease.holder;
            let theirs = of_remote(&holder.device, &holder.surface);
            let (continues, says) = decide(&me.id, &mine, &holder.session, &theirs);
            if !continues {
                stopped.get_or_insert(Paused {
                    session: me.id.clone(),
                    path: p.clone(),
                    holder: holder.session.clone(),
                    why: says,
                });
            } else {
                verdict.notices.push(format!(
                    "{p}: {says} {} is on another device, so it may still change it; git's merge decides.",
                    holder.session
                ));
            }
        }
        match stopped {
            Some(x) => verdict.paused.push(x),
            None => verdict.allowed.push(p.clone()),
        }
    }

    // Record what's paused for these paths now, and log what changed.
    let asked: Vec<String> = rel.clone();
    let now_paused = verdict.paused.clone();
    let repo = me.repo.clone();
    store.change(|reg, at| {
        let before: Vec<Paused> = reg
            .paused
            .iter()
            .filter(|x| x.session == me.id && asked.contains(&x.path))
            .cloned()
            .collect();
        for x in &now_paused {
            if !before
                .iter()
                .any(|b| b.path == x.path && b.holder == x.holder)
            {
                reg.log.push(crate::registry::Event {
                    at,
                    repo: repo.clone(),
                    kind: "paused".to_owned(),
                    session: Some(me.id.clone()),
                    what: format!("{}: writes to {} paused. {}", me.id, x.path, x.why),
                });
            }
        }
        for b in &before {
            if !now_paused.iter().any(|x| x.path == b.path) {
                reg.log.push(crate::registry::Event {
                    at,
                    repo: repo.clone(),
                    kind: "cleared".to_owned(),
                    session: Some(me.id.clone()),
                    what: format!("{}: writes to {} open again", me.id, b.path),
                });
            }
        }
        reg.paused
            .retain(|x| !(x.session == me.id && asked.contains(&x.path)));
        reg.paused.extend(now_paused);
        Ok(())
    })?;
    Ok(verdict)
}

/// Whether changed files touch `p`: the file itself, or, when `p` is an item's folder (a leased
/// skill, L5.5), any file inside it.
fn touches(changed: &[String], p: &str) -> bool {
    let dir = format!("{}/", p.trim_end_matches('/'));
    changed.iter().any(|c| c == p || c.starts_with(&dir))
}

fn canon(p: &str) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p))
}

/// A path relative to the worktree's top, from an absolute or relative one. A path outside the
/// worktree is refused.
fn relative(top: &Path, p: &str) -> Result<String, String> {
    let path = Path::new(p);
    // `/x` on Windows has no drive, so it isn't "absolute", but it's the drive's root, not here.
    if !path.is_absolute() && !path.has_root() {
        return Ok(p.trim_start_matches("./").to_owned());
    }
    let top = canon(&top.display().to_string());
    // The file may not exist yet: canonicalize its folder.
    let full = match (path.parent(), path.file_name()) {
        (Some(dir), Some(name)) => canon(&dir.display().to_string()).join(name),
        _ => path.to_path_buf(),
    };
    full.strip_prefix(&top)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .map_err(|_| format!("{p}: outside this session's worktree"))
}
