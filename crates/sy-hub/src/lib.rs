//! The hub (plan 18 §6, D239): one per machine, grown from `sy-session` (Stage L item L5.1). It
//! holds the session registry, claims and collision scoring of plan 13 ([`registry`], [`score`]),
//! keeps that live state in SQLite ([`store`]), and records what happened in a git ledger
//! ([`ledger`]). It is advisory: nothing in project work waits on it, and every check that can't
//! run lets the work through (D239, security review LS11).
//!
//! This top module is still phase W0 (docs/plan/13-session-handler.md §14): where work is happening
//! in one repository and what would collide, read from git alone. No agent, no hooks, no writes.
//!
//! - **Places:** every worktree, and each recent remote branch that no worktree holds. A remote
//!   branch stands in for a session Synapse can't reach: a cloud session or another device (the
//!   plan's Files level, §7.2).
//! - **Collisions (§6.2):** one file changed in two places; a place whose base moved under files it
//!   changed; one sequenced ID (a decision row such as `D148`) added in two places, or added in a
//!   place after the base took it.
//!
//! Paths are relative to the repository, so they compare across worktrees. Every finding names the
//! places, the files and one suggested move.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Where work is happening: a worktree on this device, or a remote branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Place {
    /// What the report calls it: the branch, or the folder's name for a detached worktree.
    pub name: String,
    /// `worktree` or `remote`.
    pub kind: String,
    /// The worktree's folder; none for a remote branch.
    pub path: Option<String>,
    pub branch: Option<String>,
    /// Commits it has that the base doesn't, and the reverse.
    #[ts(type = "number")]
    pub ahead: u64,
    #[ts(type = "number")]
    pub behind: u64,
    /// Every file it changed against where it left the base: committed and not, sorted.
    pub changed: Vec<String>,
    /// The ones not committed yet (worktrees only).
    pub uncommitted: Vec<String>,
    /// Its last commit, as an ISO 8601 time.
    pub last_commit: Option<String>,
    /// The same, in seconds since 1970, for comparing.
    #[serde(skip)]
    #[ts(skip)]
    pub when: u64,
}

/// Something that would collide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Collision {
    /// `same-file`, `base-moved` or `same-number`.
    pub kind: String,
    /// `collision` (two places will write the same thing) or `warning`.
    pub level: String,
    /// The places involved, by name.
    pub places: Vec<String>,
    /// The files, or for `same-number` the file the ID is in.
    pub files: Vec<String>,
    /// For `same-number`: the ID.
    pub id: Option<String>,
    /// What's wrong, in a sentence.
    pub what: String,
    /// One suggested move.
    pub fix: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SessionReport {
    pub repo: String,
    /// The branch everything is compared with, such as `origin/main`.
    pub base: String,
    pub places: Vec<Place>,
    pub collisions: Vec<Collision>,
}

impl SessionReport {
    /// Whether anything would collide (warnings don't count).
    pub fn collides(&self) -> bool {
        self.collisions.iter().any(|c| c.level == "collision")
    }
}

/// How far back a remote branch still counts as work in progress.
pub const RECENT_DAYS: u64 = 14;

/// Options for [`check`].
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The base branch; the remote's default branch when none.
    pub base: Option<String>,
    /// Remote branches with no commit in this many days are left out; [`RECENT_DAYS`] when none.
    pub recent_days: Option<u64>,
}

/// The report for the repository that `repo` is in (any of its worktrees).
pub fn check(repo: &Path, opts: &Options) -> Result<SessionReport, String> {
    let w = places(repo, opts)?;
    let mut collisions = same_files(&w.places);
    collisions.extend(base_moved(&w.top, &w.base, &w.base_sha, &w.places)?);
    collisions.extend(same_numbers(&w.top, &w.base, &w.base_sha, &w.places)?);
    Ok(SessionReport {
        repo: w.top.display().to_string(),
        base: w.base,
        places: w.places,
        collisions,
    })
}

/// The places in a repository and what each changed, without the findings: what a write check needs.
pub struct Places {
    /// The worktree `repo` is in.
    pub top: PathBuf,
    pub base: String,
    pub base_sha: String,
    pub places: Vec<Place>,
}

/// Every place in the repository that `repo` is in, measured against the base.
pub fn places(repo: &Path, opts: &Options) -> Result<Places, String> {
    let top = git(repo, &["rev-parse", "--show-toplevel"])?;
    let top = PathBuf::from(top.trim());
    let base = match &opts.base {
        Some(b) => b.clone(),
        None => default_base(&top)?,
    };
    let base_sha = rev(&top, &base).ok_or_else(|| format!("{base}: no such branch here"))?;
    let base_name = base.strip_prefix("origin/").unwrap_or(&base).to_owned();

    let mut places = Vec::new();
    let mut held = BTreeSet::new();
    for w in worktrees(&top)? {
        if let Some(b) = &w.branch {
            held.insert(b.clone());
        }
        let name = w.branch.clone().unwrap_or_else(|| {
            Path::new(&w.path).file_name().map_or_else(
                || w.path.clone(),
                |n| format!("{} (detached)", n.to_string_lossy()),
            )
        });
        places.push(measure(
            &top,
            &base_sha,
            name,
            "worktree",
            Some(&w.path),
            w.branch.clone(),
            &w.head,
        )?);
    }
    let days = opts.recent_days.unwrap_or(RECENT_DAYS);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for r in remote_branches(&top)? {
        let short = r.name.strip_prefix("origin/").unwrap_or(&r.name).to_owned();
        if short == "HEAD"
            || short == base_name
            || r.name == base
            || held.contains(&short)
            || now.saturating_sub(r.when) > days * 86_400
        {
            continue;
        }
        let p = measure(
            &top,
            &base_sha,
            r.name.clone(),
            "remote",
            None,
            Some(short),
            &r.sha,
        )?;
        if p.ahead > 0 {
            places.push(p);
        }
    }
    Ok(Places {
        top,
        base,
        base_sha,
        places,
    })
}

/// The remote's default branch (`origin/HEAD`), else `origin/main`, else `main`.
fn default_base(top: &Path) -> Result<String, String> {
    if let Ok(b) = git(top, &["rev-parse", "--abbrev-ref", "origin/HEAD"]) {
        let b = b.trim();
        if !b.is_empty() && b != "origin/HEAD" {
            return Ok(b.to_owned());
        }
    }
    ["origin/main", "main", "origin/master", "master"]
        .into_iter()
        .find(|b| rev(top, b).is_some())
        .map(str::to_owned)
        .ok_or_else(|| "no base branch found; name one with --base".to_owned())
}

struct Worktree {
    path: String,
    head: String,
    branch: Option<String>,
}

fn worktrees(top: &Path) -> Result<Vec<Worktree>, String> {
    let out = git(top, &["worktree", "list", "--porcelain"])?;
    let mut list = Vec::new();
    for block in out.split("\n\n") {
        let (mut path, mut head, mut branch, mut gone) = (None, None, None, false);
        for line in block.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                path = Some(p.to_owned());
            } else if let Some(h) = line.strip_prefix("HEAD ") {
                head = Some(h.to_owned());
            } else if let Some(b) = line.strip_prefix("branch ") {
                branch = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_owned());
            } else if line == "bare" || line.starts_with("prunable") {
                gone = true;
            }
        }
        if let (Some(path), Some(head), false) = (path, head, gone) {
            list.push(Worktree { path, head, branch });
        }
    }
    Ok(list)
}

struct Remote {
    name: String,
    sha: String,
    when: u64,
}

fn remote_branches(top: &Path) -> Result<Vec<Remote>, String> {
    let out = git(
        top,
        &[
            "for-each-ref",
            "--format=%(refname:short)%1f%(objectname)%1f%(committerdate:unix)",
            "refs/remotes/origin",
        ],
    )?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\x1f');
            Some(Remote {
                name: f.next()?.to_owned(),
                sha: f.next()?.to_owned(),
                when: f.next()?.trim().parse().ok()?,
            })
        })
        .collect())
}

fn measure(
    top: &Path,
    base_sha: &str,
    name: String,
    kind: &str,
    path: Option<&str>,
    branch: Option<String>,
    head: &str,
) -> Result<Place, String> {
    let fork = merge_base(top, base_sha, head)?;
    let counts = git(
        top,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("{base_sha}...{head}"),
        ],
    )?;
    let mut n = counts.split_whitespace().map(|x| x.parse().unwrap_or(0));
    let (behind, ahead) = (n.next().unwrap_or(0), n.next().unwrap_or(0));
    let mut changed: BTreeSet<String> = lines(&git(top, &["diff", "--name-only", &fork, head])?);
    let uncommitted = match path {
        Some(p) if Path::new(p).is_dir() => dirty(Path::new(p))?,
        _ => BTreeSet::new(),
    };
    changed.extend(uncommitted.iter().cloned());
    let stamp = git(top, &["log", "-1", "--format=%ct%x1f%cI", head]).unwrap_or_default();
    let (when, last_commit) = stamp
        .trim()
        .split_once('\x1f')
        .map_or((0, None), |(t, iso)| {
            (t.parse().unwrap_or(0), Some(iso.to_owned()))
        });
    Ok(Place {
        name,
        kind: kind.to_owned(),
        path: path.map(str::to_owned),
        branch,
        ahead,
        behind,
        changed: changed.into_iter().collect(),
        uncommitted: uncommitted.into_iter().collect(),
        last_commit,
        when,
    })
}

/// Files a worktree has changed and not committed, staged or not, untracked included.
fn dirty(dir: &Path) -> Result<BTreeSet<String>, String> {
    let out = git(
        dir,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    let mut set = BTreeSet::new();
    let mut parts = out.split('\0');
    while let Some(entry) = parts.next() {
        if entry.len() < 4 {
            continue;
        }
        let (code, file) = entry.split_at(3);
        set.insert(file.to_owned());
        // A rename or copy is followed by its old name, which changed too.
        if (code.starts_with('R') || code.starts_with('C'))
            && let Some(old) = parts.next()
        {
            set.insert(old.to_owned());
        }
    }
    Ok(set)
}

/// One file changed in two or more places.
fn same_files(places: &[Place]) -> Vec<Collision> {
    let mut by_file: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for p in places {
        for f in &p.changed {
            by_file.entry(f.as_str()).or_default().push(p.name.as_str());
        }
    }
    // Group files by the set of places that share them, so one pair is one finding.
    let mut by_group: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for (file, names) in by_file {
        if names.len() > 1 {
            let key = names.iter().map(|s| (*s).to_owned()).collect();
            by_group.entry(key).or_default().push(file.to_owned());
        }
    }
    by_group
        .into_iter()
        .map(|(places, files)| {
            let what = format!(
                "{} changed in {}.",
                count(files.len(), "file is", "files are"),
                and_list(&places)
            );
            Collision {
                kind: "same-file".to_owned(),
                level: "collision".to_owned(),
                fix: "Let one place finish and merge first; the other waits, or moves its change to other files."
                    .to_owned(),
                places,
                files,
                id: None,
                what,
            }
        })
        .collect()
}

/// A place whose base changed files it also changed since it left the base.
fn base_moved(
    top: &Path,
    base: &str,
    base_sha: &str,
    places: &[Place],
) -> Result<Vec<Collision>, String> {
    let mut out = Vec::new();
    for p in places
        .iter()
        .filter(|p| p.behind > 0 && !p.changed.is_empty())
    {
        let head = head_of(top, p)?;
        let fork = merge_base(top, base_sha, &head)?;
        let moved = lines(&git(top, &["diff", "--name-only", &fork, base_sha])?);
        let hit: Vec<String> = p
            .changed
            .iter()
            .filter(|f| moved.contains(*f))
            .cloned()
            .collect();
        if !hit.is_empty() {
            out.push(Collision {
                kind: "base-moved".to_owned(),
                level: "warning".to_owned(),
                places: vec![p.name.clone()],
                what: format!(
                    "{base} changed {} that {} also changed, {} since it left {base}.",
                    count(hit.len(), "file", "files"),
                    p.name,
                    count(p.behind as usize, "commit", "commits"),
                ),
                fix: format!(
                    "Bring {} up to date with {base} before its next commit.",
                    p.name
                ),
                files: hit,
                id: None,
            });
        }
    }
    Ok(out)
}

/// One sequenced ID added in two places, or added in a place after the base took it. An ID is
/// the first cell of a table row in a file named `decisions.md`, such as `| D148 <a …> | …`.
fn same_numbers(
    top: &Path,
    base: &str,
    base_sha: &str,
    places: &[Place],
) -> Result<Vec<Collision>, String> {
    // (file, id) → the places that add it.
    let mut added: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut taken: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
    for p in places {
        let head = head_of(top, p)?;
        let fork = merge_base(top, base_sha, &head)?;
        for file in p.changed.iter().filter(|f| is_decision_log(f)) {
            let mut ids = ids_in(&git(top, &["diff", "-U0", &fork, &head, "--", file])?);
            if let Some(dir) = p.path.as_deref().filter(|d| Path::new(d).is_dir())
                && p.uncommitted.contains(file)
            {
                let tracked = git(Path::new(dir), &["ls-files", "--", file])?;
                let text = if tracked.trim().is_empty() {
                    std::fs::read_to_string(Path::new(dir).join(file))
                        .map(|t| t.lines().map(|l| format!("+{l}\n")).collect())
                        .unwrap_or_default()
                } else {
                    git(Path::new(dir), &["diff", "-U0", "HEAD", "--", file])?
                };
                ids.extend(ids_in(&text));
            }
            for id in ids {
                added
                    .entry((file.clone(), id))
                    .or_default()
                    .push(p.name.clone());
            }
            let since = taken.entry(p.name.clone()).or_default();
            for id in ids_in(&git(top, &["diff", "-U0", &fork, base_sha, "--", file])?) {
                since.insert((file.clone(), id));
            }
        }
    }
    let mut out = Vec::new();
    for ((file, id), names) in added {
        let mut names: Vec<String> = names
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let late: Vec<String> = names
            .iter()
            .filter(|n| {
                taken
                    .get(*n)
                    .is_some_and(|t| t.contains(&(file.clone(), id.clone())))
            })
            .cloned()
            .collect();
        if names.len() > 1 {
            out.push(Collision {
                kind: "same-number".to_owned(),
                level: "collision".to_owned(),
                what: format!("{id} is added in {} ({file}).", and_list(&names)),
                fix: format!(
                    "Keep {id} in the place that merges first; the others take the next free number after rebasing."
                ),
                places: std::mem::take(&mut names),
                files: vec![file],
                id: Some(id),
            });
        } else if !late.is_empty() {
            out.push(Collision {
                kind: "same-number".to_owned(),
                level: "collision".to_owned(),
                what: format!(
                    "{id} is added in {}, but {base} has taken {id} since ({file}).",
                    late[0]
                ),
                fix: format!(
                    "Renumber it in {} to the next free number after {base}'s last.",
                    late[0]
                ),
                places: late,
                files: vec![file],
                id: Some(id),
            });
        }
    }
    Ok(out)
}

fn is_decision_log(file: &str) -> bool {
    Path::new(file)
        .file_name()
        .is_some_and(|n| n == "decisions.md")
}

/// IDs on added table rows of a diff: `+| D148 <a name…> | …` gives `D148`.
pub fn ids_in(diff: &str) -> BTreeSet<String> {
    diff.lines()
        .filter(|l| !l.starts_with("+++"))
        .filter_map(|l| l.strip_prefix('+'))
        .filter_map(|l| l.trim_start().strip_prefix('|'))
        .filter_map(|cell| {
            let token: String = cell
                .trim_start()
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            let letters = token.chars().take_while(char::is_ascii_uppercase).count();
            let digits = &token[letters..];
            ((1..=3).contains(&letters)
                && !digits.is_empty()
                && digits.chars().all(|c| c.is_ascii_digit()))
            .then_some(token)
        })
        .collect()
}

pub(crate) fn head_of(top: &Path, p: &Place) -> Result<String, String> {
    let r = match (&p.kind[..], &p.path, &p.branch) {
        ("worktree", Some(dir), _) if Path::new(dir).is_dir() => {
            return git(Path::new(dir), &["rev-parse", "HEAD"]).map(|s| s.trim().to_owned());
        }
        (_, _, Some(_)) if p.kind == "remote" => p.name.clone(),
        (_, _, Some(b)) => b.clone(),
        _ => return Err(format!("{}: no commit to compare", p.name)),
    };
    rev(top, &r).ok_or_else(|| format!("{r}: no such branch here"))
}

pub(crate) fn merge_base(top: &Path, a: &str, b: &str) -> Result<String, String> {
    git(top, &["merge-base", a, b]).map(|s| s.trim().to_owned())
}

pub(crate) fn rev(top: &Path, r: &str) -> Option<String> {
    git(
        top,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{r}^{{commit}}"),
        ],
    )
    .ok()
    .map(|s| s.trim().to_owned())
    .filter(|s| !s.is_empty())
}

fn lines(s: &str) -> BTreeSet<String> {
    s.lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// Runs git in `dir`, read-only, with a time limit and no prompts.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    run_git(cmd, args.first().copied().unwrap_or("git"), None)
}

/// Runs a prepared git command with a time limit and no prompts, feeding it `input`. Its output is
/// read while it runs, so a long answer can't fill the pipe and stall it.
pub(crate) fn run_git(
    mut cmd: Command,
    what: &str,
    input: Option<&[u8]>,
) -> Result<String, String> {
    use std::io::{Read, Write};
    let mut child = cmd
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    let feed = match (input, child.stdin.take()) {
        (Some(bytes), Some(mut pipe)) => {
            let bytes = bytes.to_vec();
            Some(std::thread::spawn(move || {
                let _ = pipe.write_all(&bytes);
            }))
        }
        _ => None,
    };
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let limit = Duration::from_secs(20);
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "git {what}: no answer within {} s",
                limit.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if let Some(f) = feed {
        let _ = f.join();
    }
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();
    if status.success() {
        Ok(String::from_utf8_lossy(&out).into_owned())
    } else {
        Err(format!(
            "git {what}: {}",
            String::from_utf8_lossy(&err).trim()
        ))
    }
}

/// The report as text, for a terminal. Every finding has a glyph and words, never color alone.
pub fn render(r: &SessionReport) -> String {
    let mut s = format!("Work in {} (compared with {})\n\n", r.repo, r.base);
    s.push_str(&format!("Places ({})\n", r.places.len()));
    for p in &r.places {
        let mut facts = vec![if p.kind == "remote" {
            "remote branch".to_owned()
        } else {
            "worktree".to_owned()
        }];
        facts.push(format!("{} ahead, {} behind", p.ahead, p.behind));
        if !p.changed.is_empty() {
            let mut c = count(p.changed.len(), "file changed", "files changed");
            if !p.uncommitted.is_empty() {
                c.push_str(&format!(" ({} not committed)", p.uncommitted.len()));
            }
            facts.push(c);
        }
        if let Some(t) = &p.last_commit {
            facts.push(format!("last commit {}", t.get(..10).unwrap_or(t)));
        }
        s.push_str(&format!("  · {} — {}\n", p.name, facts.join(" · ")));
        if let Some(path) = &p.path {
            s.push_str(&format!("      {path}\n"));
        }
    }
    s.push('\n');
    if r.collisions.is_empty() {
        s.push_str("✓ Nothing would collide.\n");
        return s;
    }
    s.push_str(&format!("Findings ({})\n", r.collisions.len()));
    for c in &r.collisions {
        let glyph = if c.level == "collision" {
            "✗ collision"
        } else {
            "! warning"
        };
        s.push_str(&format!("  {glyph}: {}\n", c.what));
        let shown: Vec<&String> = c.files.iter().take(8).collect();
        for f in &shown {
            s.push_str(&format!("      {f}\n"));
        }
        if c.files.len() > shown.len() {
            s.push_str(&format!(
                "      … and {} more\n",
                c.files.len() - shown.len()
            ));
        }
        s.push_str(&format!("      Move: {}\n", c.fix));
    }
    s
}

pub mod asks;
pub mod contend;
pub mod copies;
pub mod device_key;
pub mod family;
pub mod gitdrop;
pub mod handoff;
pub mod home;
pub mod kit;
pub mod lease;
pub mod ledger;
pub mod links;
pub mod logwatch;
pub mod order;
pub mod pair;
pub mod phone;
pub mod registry;
pub mod removal;
pub mod roster;
pub mod score;
pub mod seal;
pub mod seen;
pub mod steady;
pub mod store;
pub mod stream;
pub mod transport;
pub mod work;

#[cfg(test)]
mod tests;
