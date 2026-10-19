//! A project's past and its connections, for Projects (Sean's UI review, F9).
//!
//! - **Persona:** from the baton's declared context profile (`**Context profile**: \`name\``), the
//!   name's first part: `personal-solo` is `personal`. Read from the workspace, never assumed.
//! - **Timeline:** every trace the project left, newest first, joined from several files so a long
//!   history can be split without losing it: the baton's own session history, split-off history
//!   files beside it (`SESSION-HISTORY*.md`, `history/*.md`), the session log and its archive
//!   (blocks whose `Project(s):` line names the project), unfolded session fragments, and the
//!   baton's git history, which reaches back to the project's first commit.
//! - **Connections:** the repositories, trackers and tickets the project's files point at (GitHub,
//!   GitLab, Bitbucket, Jira, Linear), and local checkouts with their remotes. Read-only: the app
//!   never works on those destinations.
//! - **Tickets:** a GitHub repository's open issues and pull requests, through your own `gh`, and
//!   only when you ask. They can go into a resume prompt as context.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;

/// One trace of a project in time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Moment {
    /// `YYYY-MM-DD`, or a full timestamp for a commit; none when the entry gives no date.
    pub date: Option<String>,
    pub title: String,
    /// The entry's text, as written (markdown).
    pub body: String,
    /// Who wrote it (`Agent · Surface · Machine`), when the entry says.
    pub agent: Option<String>,
    /// `history` (the baton or a split-off history file), `session` (the session log, its
    /// archive or a fragment) or `commit` (the baton's git history).
    pub kind: String,
    /// The file it came from, relative to the workspace.
    pub source: String,
    /// The commit, for a `commit`.
    pub commit: Option<String>,
    /// Which memory tier it belongs to (decision-memory-tiers): `recent` (the baton's own history,
    /// the session log and unfolded fragments), `long-term` (split-off history files and the
    /// session-log archive) or `record` (the baton's git history). The Live handoff is current.
    pub tier: String,
}

/// A moment's tier, from where it came from.
fn tier_of(m: &Moment, baton: &str) -> &'static str {
    if m.kind == "commit" {
        "record"
    } else if m.source == baton
        || m.source == "06-context/session-log.md"
        || m.source.starts_with("06-context/sessions/")
    {
        "recent"
    } else {
        "long-term"
    }
}

/// Something the project points at outside the workspace.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Connection {
    /// `github`, `gitlab`, `bitbucket`, `jira`, `linear` or `checkout`.
    pub kind: String,
    /// `owner/repo`, a ticket key such as `ABC-12`, or a folder.
    pub label: String,
    /// Where it opens; none for a checkout with no remote.
    pub url: Option<String>,
    /// For a repository: `owner/repo` on its host, so its tickets can be read.
    pub repo: Option<String>,
    /// For a checkout: its folder on this device.
    pub path: Option<String>,
}

/// An open issue or pull request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Ticket {
    /// `issue` or `pull`.
    pub kind: String,
    #[ts(type = "number")]
    pub number: u64,
    pub title: String,
    pub url: String,
    pub updated: String,
    pub labels: Vec<String>,
}

/// The persona a baton declares: the first part of its context profile's name.
pub fn persona_of(text: &str) -> Option<(String, String)> {
    let at = text.find("**Context profile**")?;
    let rest = &text[at + "**Context profile**".len()..];
    let line = rest.lines().next()?;
    let open = line.find('`')?;
    let close = line[open + 1..].find('`')? + open + 1;
    let profile = line[open + 1..close].trim();
    if profile.is_empty() || profile.contains(char::is_whitespace) {
        return None;
    }
    let persona = profile.split(['-', '_']).next().unwrap_or(profile);
    Some((profile.to_owned(), persona.to_owned()))
}

/// The project's folder (its baton's) and the folder's name, which session blocks use.
fn folder(baton: &str) -> (&str, &str) {
    let dir = baton.rsplit_once('/').map_or("", |(d, _)| d);
    (dir, dir.rsplit('/').next().unwrap_or(dir))
}

/// The leading `YYYY-MM-DD` of a heading, if it has one.
fn leading_date(s: &str) -> Option<String> {
    let s = s.trim();
    let d = s.get(..10)?;
    let b = d.as_bytes();
    let ok = b.iter().enumerate().all(|(i, c)| match i {
        4 | 7 => *c == b'-',
        _ => c.is_ascii_digit(),
    });
    ok.then(|| d.to_owned())
}

/// A heading's title without its date and the separator after it.
fn heading_title(h: &str) -> String {
    let h = h.trim();
    let rest = if leading_date(h).is_some() {
        &h[10..]
    } else {
        h
    };
    rest.trim_start_matches([' ', '—', '–', '-', ':', '·'])
        .trim()
        .to_owned()
}

/// `### date — title` entries from a stretch of markdown, with their bodies.
fn h3_entries(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("### ") {
            if let Some((t, b)) = current.take() {
                out.push((t, b.join("\n").trim().to_owned()));
            }
            current = Some((h.to_owned(), Vec::new()));
        } else if line.starts_with("## ") || line.starts_with("# ") {
            if let Some((t, b)) = current.take() {
                out.push((t, b.join("\n").trim().to_owned()));
            }
        } else if let Some((_, b)) = current.as_mut() {
            b.push(line);
        }
    }
    if let Some((t, b)) = current {
        out.push((t, b.join("\n").trim().to_owned()));
    }
    out
}

/// The baton's history: everything after its first `## … history …` heading (`## Session history`
/// or `## History`, both in use).
fn history_section(text: &str) -> &str {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.starts_with("## ") && line.to_lowercase().contains("history") {
            return &text[at + line.len()..];
        }
        at += line.len();
    }
    ""
}

/// History written as bullets, `- **2026-10-16** — what happened`, each with the lines that
/// continue it: `(date, title, body)`. The title is the first sentence, the body the whole entry.
fn bullet_entries(text: &str) -> Vec<(Option<String>, String, String)> {
    let mut out = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    let flush = |cur: Option<Vec<&str>>, out: &mut Vec<(Option<String>, String, String)>| {
        let Some(lines) = cur else { return };
        let joined = lines.join("\n");
        let first = joined.trim_start_matches("- ").trim();
        let (date, rest) = match first.strip_prefix("**").and_then(|r| r.split_once("**")) {
            Some((label, rest)) => (leading_date(label), rest),
            None => (None, first),
        };
        let rest = rest.trim_start_matches([' ', '—', '–', '-', ':']).trim();
        let sentence = rest.split_inclusive(". ").next().unwrap_or(rest).trim();
        let title: String = if sentence.chars().count() > 140 {
            sentence.chars().take(139).collect::<String>() + "…"
        } else {
            sentence.trim_end_matches('.').to_owned()
        };
        out.push((date, title, rest.to_owned()));
    };
    for line in text.lines() {
        if line.starts_with("- ") {
            flush(current.take(), &mut out);
            current = Some(vec![line]);
        } else if line.starts_with('#') {
            flush(current.take(), &mut out);
        } else if let Some(cur) = current.as_mut() {
            if line.trim().is_empty() {
                flush(current.take(), &mut out);
            } else {
                cur.push(line.trim());
            }
        }
    }
    flush(current, &mut out);
    // Only dated bullets are history; an undated one is a note inside an entry.
    out.into_iter().filter(|e| e.0.is_some()).collect()
}

/// A session block's `Agent`, `Surface` and `Machine` lines, as one attribution.
fn attribution(body: &str) -> Option<String> {
    let field = |name: &str| {
        body.lines().find_map(|l| {
            l.trim()
                .strip_prefix(name)
                .and_then(|r| r.strip_prefix(':'))
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        })
    };
    let parts: Vec<String> = ["Agent", "Surface", "Machine"]
        .iter()
        .filter_map(|n| field(n))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Whether a session block is about the project: its `Project(s):` line names the folder.
fn block_names(body: &str, name: &str) -> bool {
    body.lines().any(|l| {
        let l = l.trim();
        (l.starts_with("Project(s):") || l.starts_with("Project:")) && l.contains(name)
    })
}

fn read(root: &Path, rel: &str) -> Option<String> {
    sy_model::text::read_to_string_capped(root.join(rel)).ok()
}

/// Runs a command with a deadline; its standard output when it succeeds.
pub(crate) fn run(cmd: &mut Command, limit: Duration) -> Result<String, String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(_) => break,
            None if start.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("no answer within {} s", limit.as_secs()));
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// The baton's commits, newest first: when, who and what, back to its first.
fn commits(root: &Path, baton: &str) -> Vec<Moment> {
    let out = run(
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["log", "--follow", "--format=%H%x1f%aI%x1f%an%x1f%s", "--"])
            .arg(baton),
        Duration::from_secs(15),
    )
    .unwrap_or_default();
    out.lines()
        .filter_map(|l| {
            let mut f = l.split('\x1f');
            let (sha, when, who, subject) = (f.next()?, f.next()?, f.next()?, f.next()?);
            Some(Moment {
                date: Some(when.to_owned()),
                title: subject.to_owned(),
                body: String::new(),
                agent: Some(who.to_owned()),
                kind: "commit".to_owned(),
                source: baton.to_owned(),
                commit: Some(sha.to_owned()),
                tier: String::new(),
            })
        })
        .collect()
}

/// Every trace of a project, newest first (see the module's notes for the sources).
pub fn timeline(root: &Path, baton: &str) -> Result<Vec<Moment>, String> {
    let text = read(root, baton).ok_or_else(|| format!("{baton}: no such baton"))?;
    let (dir, name) = folder(baton);
    let mut out = Vec::new();
    let mut push_entries = |source: &str, text: &str, kind: &str, only: Option<&str>| {
        for (heading, body) in h3_entries(text) {
            if only.is_some_and(|n| !block_names(&body, n)) {
                continue;
            }
            out.push(Moment {
                date: leading_date(&heading),
                title: heading_title(&heading),
                agent: attribution(&body),
                body,
                kind: kind.to_owned(),
                source: source.to_owned(),
                commit: None,
                tier: String::new(),
            });
        }
    };
    let push_bullets = |source: &str, text: &str, out: &mut Vec<Moment>| {
        for (date, title, body) in bullet_entries(text) {
            out.push(Moment {
                date,
                title,
                body,
                agent: None,
                kind: "history".to_owned(),
                source: source.to_owned(),
                commit: None,
                tier: String::new(),
            });
        }
    };
    let mut bullets: Vec<Moment> = Vec::new();
    push_bullets(baton, history_section(&text), &mut bullets);
    push_entries(baton, history_section(&text), "history", None);

    // History split off beside the baton, so the baton itself stays cheap to read.
    let mut split: Vec<String> = Vec::new();
    if let Ok(list) = std::fs::read_dir(root.join(dir)) {
        for e in list.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("SESSION-HISTORY") && n.ends_with(".md") {
                split.push(format!("{dir}/{n}"));
            }
        }
    }
    if let Ok(list) = std::fs::read_dir(root.join(dir).join("history")) {
        for e in list.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            // The index lists the months; the months hold the entries.
            if n.ends_with(".md") && n != "README.md" {
                split.push(format!("{dir}/history/{n}"));
            }
        }
    }
    split.sort();
    for rel in &split {
        if let Some(t) = read(root, rel) {
            push_bullets(rel, &t, &mut bullets);
            push_entries(rel, &t, "history", None);
        }
    }

    // The session log, its archive and fragments not yet folded in: blocks that name the project.
    let mut logs = vec![
        "06-context/session-log.md".to_owned(),
        "06-context/session-log-archive.md".to_owned(),
    ];
    if let Ok(list) = std::fs::read_dir(root.join("06-context/sessions")) {
        let mut frags: Vec<String> = list
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".md"))
            .map(|n| format!("06-context/sessions/{n}"))
            .collect();
        frags.sort();
        logs.extend(frags);
    }
    if !name.is_empty() {
        for rel in &logs {
            if let Some(t) = read(root, rel) {
                push_entries(rel, &t, "session", Some(name));
            }
        }
    }

    out.extend(bullets);
    out.extend(commits(root, baton));
    for m in &mut out {
        m.tier = tier_of(m, baton).to_owned();
    }
    // Newest first. Undated entries go last, in the order they were found.
    out.sort_by(|a, b| match (&b.date, &a.date) {
        (Some(x), Some(y)) => x.get(..10).cmp(&y.get(..10)).then_with(|| x.cmp(y)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    Ok(out)
}

/// A passage about the project from the workspace's shared context files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Note {
    /// The file it came from, relative to the workspace.
    pub source: String,
    /// The heading it sits under there, such as `Active Projects` or `Pending Items`.
    pub section: String,
    pub text: String,
}

/// A project's past (F9): its timeline, and what the shared context files say about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Past {
    pub moments: Vec<Moment>,
    pub notes: Vec<Note>,
}

/// Top-level bullets with their continuation lines, each with the heading above it.
fn bullets_under_headings(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut heading = String::new();
    let mut current: Option<Vec<&str>> = None;
    let mut flush = |cur: Option<Vec<&str>>, heading: &str| {
        if let Some(lines) = cur {
            out.push((
                heading.to_owned(),
                lines.join("\n").trim_start_matches("- ").trim().to_owned(),
            ));
        }
    };
    for line in text.lines() {
        if line.starts_with('#') {
            flush(current.take(), &heading);
            heading = line.trim_start_matches('#').trim().to_owned();
        } else if line.starts_with("- ") {
            flush(current.take(), &heading);
            current = Some(vec![line]);
        } else if line.trim().is_empty() {
            flush(current.take(), &heading);
        } else if let Some(cur) = current.as_mut() {
            cur.push(line.trim());
        }
    }
    flush(current, &heading);
    out
}

/// Sections (by `##` or `###` heading) whose heading names the project, with their text.
fn sections_naming(text: &str, names: &[&str]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut current: Option<(String, usize, Vec<&str>)> = None;
    for line in text.lines() {
        let level = line.chars().take_while(|&c| c == '#').count();
        if (2..=3).contains(&level) && line[level..].starts_with(' ') {
            if let Some((h, l, body)) = current.take() {
                if level > l {
                    current = Some((h, l, body));
                    if let Some((_, _, b)) = current.as_mut() {
                        b.push(line);
                    }
                    continue;
                }
                out.push((h, body.join("\n").trim().to_owned()));
            }
            let heading = line[level..].trim();
            let lower = heading.to_lowercase();
            if names
                .iter()
                .any(|n| !n.is_empty() && lower.contains(&n.to_lowercase()))
            {
                current = Some((heading.to_owned(), level, Vec::new()));
            }
        } else if let Some((_, _, body)) = current.as_mut() {
            body.push(line);
        }
    }
    if let Some((h, _, body)) = current {
        out.push((h, body.join("\n").trim().to_owned()));
    }
    out
}

/// What the shared context files say about a project: its entry and pending items in
/// `project-context.md`, and its sections in `project-context-detail.md`.
fn notes(root: &Path, title: &str, name: &str) -> Vec<Note> {
    let mut out = Vec::new();
    let title_l = title.to_lowercase();
    let src = "06-context/project-context.md";
    if let Some(t) = read(root, src) {
        for (section, text) in bullets_under_headings(&t) {
            let label = text
                .strip_prefix("**")
                .and_then(|r| r.split_once("**"))
                .map(|(l, _)| l.to_lowercase())
                .unwrap_or_default();
            let named = (!title_l.is_empty() && label.starts_with(&title_l))
                || (!name.is_empty() && text.contains(name));
            if named {
                out.push(Note {
                    source: src.to_owned(),
                    section,
                    text,
                });
            }
        }
    }
    let src = "06-context/project-context-detail.md";
    if let Some(t) = read(root, src) {
        for (section, text) in sections_naming(&t, &[title, name]) {
            let text: String = if text.chars().count() > 6000 {
                text.chars().take(6000).collect::<String>() + "\n\n…"
            } else {
                text
            };
            out.push(Note {
                source: src.to_owned(),
                section,
                text,
            });
        }
    }
    out
}

/// A project's timeline and its notes in the shared context files.
pub fn past(root: &Path, baton: &str, title: &str) -> Result<Past, String> {
    let moments = timeline(root, baton)?;
    let (_, name) = folder(baton);
    Ok(Past {
        moments,
        notes: notes(root, title, name),
    })
}

/// `owner/repo` with any `.git` and trailing punctuation removed.
fn clean_repo(owner: &str, repo: &str) -> String {
    let repo = repo.trim_end_matches(['.', ',', ')', ';', ':']);
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    format!("{owner}/{repo}")
}

/// URLs in text: anything from `http://` or `https://` to the next space or closing mark.
fn urls(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("http") {
        let tail = &rest[i..];
        if tail.starts_with("https://") || tail.starts_with("http://") {
            let end = tail
                .find(|c: char| {
                    c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '`' | '\'')
                })
                .unwrap_or(tail.len());
            out.push(tail[..end].trim_end_matches(['.', ',', ';', ':']));
            rest = &tail[end..];
        } else {
            rest = &tail[4..];
        }
    }
    out
}

/// What a URL points at, if it's a host the app knows.
fn classify(url: &str) -> Option<Connection> {
    let after = url.split_once("://")?.1;
    let mut parts = after.split('/');
    let host = parts.next()?.to_lowercase();
    let segs: Vec<&str> = parts.filter(|s| !s.is_empty()).collect();
    let repo_on = |kind: &str, base: &str| -> Option<Connection> {
        let (o, r) = (segs.first()?, segs.get(1)?);
        let repo = clean_repo(o, r);
        Some(Connection {
            kind: kind.to_owned(),
            label: repo.clone(),
            url: Some(format!("https://{base}/{repo}")),
            repo: Some(repo),
            path: None,
        })
    };
    match host.as_str() {
        "github.com" | "www.github.com" => repo_on("github", "github.com"),
        "gitlab.com" => repo_on("gitlab", "gitlab.com"),
        "bitbucket.org" => repo_on("bitbucket", "bitbucket.org"),
        "linear.app" => Some(Connection {
            kind: "linear".to_owned(),
            label: segs
                .get(2)
                .or(segs.first())
                .map_or(host.clone(), |s| (*s).to_owned()),
            url: Some(url.to_owned()),
            repo: None,
            path: None,
        }),
        h if h.ends_with(".atlassian.net") => {
            let key = segs
                .iter()
                .position(|s| *s == "browse")
                .and_then(|i| segs.get(i + 1));
            Some(Connection {
                kind: "jira".to_owned(),
                label: key.map_or_else(|| h.to_owned(), |k| (*k).to_owned()),
                url: Some(url.to_owned()),
                repo: None,
                path: None,
            })
        }
        _ => None,
    }
}

/// `owner/repo#12` references, the way batons cite pull requests and issues.
fn hash_refs(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for word in
        text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '[' | ']' | ',' | '`'))
    {
        let Some((repo, num)) = word.split_once('#') else {
            continue;
        };
        let num: String = num.chars().take_while(char::is_ascii_digit).collect();
        let mut parts = repo.split('/');
        let (Some(o), Some(r), None) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let ok = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        // A vault's numbered folder (`07-projects/x#1`) is a path, not an owner.
        let numbered = o.len() > 3
            && o.as_bytes()[..2].iter().all(u8::is_ascii_digit)
            && o.as_bytes()[2] == b'-';
        if !num.is_empty() && ok(o) && ok(r) && !numbered && !o.chars().all(|c| c.is_ascii_digit())
        {
            out.push((clean_repo(o, r), num));
        }
    }
    out
}

/// Local folders the text names under a Projects folder (`~/Projects/x`, `/Users/me/Projects/x`).
fn checkouts(text: &str) -> BTreeSet<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let mut out = BTreeSet::new();
    for word in
        text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '`' | ',' | ';' | '"'))
    {
        let word = word.trim_end_matches(['.', ':']);
        let path = if let Some(rest) = word.strip_prefix("~/") {
            home.as_ref().map(|h| h.join(rest))
        } else if word.starts_with('/') {
            Some(PathBuf::from(word))
        } else {
            None
        };
        let Some(path) = path else { continue };
        // The repository folder: the Projects folder's direct child.
        let mut acc = PathBuf::new();
        let mut parent_is_projects = false;
        let mut found = None;
        for c in path.components() {
            acc.push(c);
            if parent_is_projects {
                found = Some(acc.clone());
                break;
            }
            parent_is_projects = c.as_os_str() == "Projects";
        }
        if let Some(dir) = found.filter(|d| d.join(".git").exists()) {
            out.insert(dir);
        }
    }
    out
}

/// A git remote as `(kind, owner/repo, https URL)`.
fn remote_of(dir: &Path) -> Option<(String, String, String)> {
    let raw = run(
        Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["remote", "get-url", "origin"]),
        Duration::from_secs(5),
    )
    .ok()?;
    let raw = raw.trim();
    // git@host:owner/repo.git, ssh://git@host/owner/repo, or https://host/owner/repo.
    let (host, path) = if let Some(rest) = raw.strip_prefix("git@") {
        rest.split_once(':')?
    } else {
        let after = raw.split_once("://")?.1;
        let after = after.rsplit_once('@').map_or(after, |(_, h)| h);
        after.split_once('/')?
    };
    let mut segs = path.split('/');
    let repo = clean_repo(segs.next()?, segs.next()?);
    let kind = match host {
        h if h.contains("github") => "github",
        h if h.contains("gitlab") => "gitlab",
        h if h.contains("bitbucket") => "bitbucket",
        _ => "git",
    };
    Some((
        kind.to_owned(),
        repo.clone(),
        format!("https://{host}/{repo}"),
    ))
}

/// Where the workspace's files open on the web, for a link that works on a phone (D107).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct WebBase {
    /// `https://github.com/<owner>/<repo>/blob/`: add a branch or a commit, then the path.
    pub blob: String,
    /// The remote's default branch, for a link to a file or a heading that should follow it.
    pub branch: String,
    /// That branch's commit as last fetched, for a link to a line that mustn't move. None
    /// before the first fetch.
    pub commit: Option<String>,
}

/// The workspace's GitHub address. None without a GitHub remote.
pub fn web_base(root: &Path) -> Option<WebBase> {
    let (kind, _, url) = remote_of(root)?;
    if kind != "github" {
        return None;
    }
    let git = |args: &[&str]| {
        run(
            Command::new("git").arg("-C").arg(root).args(args),
            Duration::from_secs(5),
        )
        .ok()
        .map(|o| o.trim().to_owned())
        .filter(|o| !o.is_empty())
    };
    // The remote's default branch, so a link outlives the branch checked out now.
    let branch = git(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .and_then(|b| b.strip_prefix("origin/").map(str::to_owned))
        .unwrap_or_else(|| "main".to_owned());
    let commit = git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("refs/remotes/origin/{branch}"),
    ]);
    Some(WebBase {
        blob: format!("{url}/blob/"),
        branch,
        commit,
    })
}

/// A project's published status page (artifact-standards → Status pages): the address on its
/// `roadmap.html` wrapper, `data-status-page="https://…"`.
fn status_page(root: &Path, dir: &str) -> Option<String> {
    let page = read(root, &format!("{dir}/roadmap.html"))?;
    let at = page.find("data-status-page=\"")? + "data-status-page=\"".len();
    let url = &page[at..at + page[at..].find('"')?];
    url.starts_with("https://").then(|| url.to_owned())
}

/// What the project points at: repositories, trackers and tickets in its baton and README, and
/// local checkouts named there with their remotes.
pub fn connections(root: &Path, baton: &str) -> Result<Vec<Connection>, String> {
    let (dir, _) = folder(baton);
    let mut text = read(root, baton).ok_or_else(|| format!("{baton}: no such baton"))?;
    if let Some(readme) = read(root, &format!("{dir}/README.md")) {
        text.push('\n');
        text.push_str(&readme);
    }
    let mut out: BTreeSet<Connection> = BTreeSet::new();
    if let Some(url) = status_page(root, dir) {
        out.insert(Connection {
            kind: "status".to_owned(),
            label: "Status page".to_owned(),
            url: Some(url),
            repo: None,
            path: None,
        });
    }
    for u in urls(&text) {
        if let Some(c) = classify(u) {
            out.insert(c);
        }
    }
    for (repo, _) in hash_refs(&text) {
        out.insert(Connection {
            kind: "github".to_owned(),
            label: repo.clone(),
            url: Some(format!("https://github.com/{repo}")),
            repo: Some(repo),
            path: None,
        });
    }
    for dir in checkouts(&text) {
        let remote = remote_of(&dir);
        let label = dir.file_name().map_or_else(
            || dir.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        out.insert(Connection {
            kind: "checkout".to_owned(),
            label,
            url: remote.as_ref().map(|r| r.2.clone()),
            repo: remote
                .as_ref()
                .filter(|r| r.0 == "github")
                .map(|r| r.1.clone()),
            path: Some(dir.display().to_string()),
        });
        if let Some((kind, repo, url)) = remote
            && kind != "git"
        {
            out.insert(Connection {
                kind,
                label: repo.clone(),
                url: Some(url),
                repo: Some(repo),
                path: None,
            });
        }
    }
    // One entry per repository: a repo seen by URL and by reference is the same connection.
    let mut seen = BTreeSet::new();
    Ok(out
        .into_iter()
        .filter(|c| c.kind == "checkout" || seen.insert((c.kind.clone(), c.label.to_lowercase())))
        .collect())
}

/// A GitHub repository's open issues and pull requests, through your own `gh`.
pub fn tickets(repo: &str) -> Result<Vec<Ticket>, String> {
    let valid = repo.split('/').count() == 2
        && repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'));
    if !valid {
        return Err(format!("{repo}: not an owner/repo name"));
    }
    let list = |what: &str| -> Result<Vec<Ticket>, String> {
        let out = run(
            Command::new("gh")
                .args([what, "list", "-R", repo, "--state", "open", "--limit", "50"])
                .args(["--json", "number,title,url,updatedAt,labels"])
                .env("GH_PROMPT_DISABLED", "1")
                .env("NO_COLOR", "1"),
            Duration::from_secs(20),
        )
        .map_err(|e| {
            if e.contains("No such file") || e.contains("not found") {
                "GitHub's gh isn't installed here".to_owned()
            } else {
                e
            }
        })?;
        let rows: Vec<serde_json::Value> = serde_json::from_str(&out).map_err(|e| e.to_string())?;
        Ok(rows
            .iter()
            .map(|r| Ticket {
                kind: if what == "pr" { "pull" } else { "issue" }.to_owned(),
                number: r["number"].as_u64().unwrap_or(0),
                title: r["title"].as_str().unwrap_or("").to_owned(),
                url: r["url"].as_str().unwrap_or("").to_owned(),
                updated: r["updatedAt"].as_str().unwrap_or("").to_owned(),
                labels: r["labels"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|l| l["name"].as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect())
    };
    let mut out = list("issue")?;
    out.extend(list("pr")?);
    out.sort_by(|a, b| b.updated.cmp(&a.updated));
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_web_base_is_the_github_remote_at_its_default_branch() {
        let d = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(d.path())
                .args(args)
                .output()
                .unwrap()
        };
        git(&["init", "-q", "-b", "trunk"]);
        assert_eq!(web_base(d.path()), None, "no remote");
        git(&["remote", "add", "origin", "git@github.com:acme/widget.git"]);
        let w = web_base(d.path()).unwrap();
        assert_eq!(w.blob, "https://github.com/acme/widget/blob/");
        assert_eq!(
            (w.branch.as_str(), w.commit),
            ("main", None),
            "never fetched: main, no commit"
        );
        git(&[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "x",
        ]);
        git(&["update-ref", "refs/remotes/origin/trunk", "HEAD"]);
        git(&[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/trunk",
        ]);
        let w = web_base(d.path()).unwrap();
        assert_eq!(w.branch, "trunk");
        assert_eq!(
            w.commit.map(|c| c.len()),
            Some(40),
            "the fetched branch's commit"
        );
        git(&[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/acme/widget.git",
        ]);
        assert_eq!(web_base(d.path()), None, "GitHub only");
    }

    #[test]
    fn a_status_page_is_a_connection() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("07-projects/26-x");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SESSION-STATE.md"), "# S\n").unwrap();
        std::fs::write(
            dir.join("roadmap.html"),
            r#"<div class="wrap" data-status-page="https://claude.ai/artifact/abc">"#,
        )
        .unwrap();
        let c = connections(d.path(), "07-projects/26-x/SESSION-STATE.md").unwrap();
        assert!(
            c.iter().any(|c| c.kind == "status"
                && c.url.as_deref() == Some("https://claude.ai/artifact/abc"))
        );
        std::fs::write(
            dir.join("roadmap.html"),
            r#"data-status-page="javascript:x""#,
        )
        .unwrap();
        let c = connections(d.path(), "07-projects/26-x/SESSION-STATE.md").unwrap();
        assert!(!c.iter().any(|c| c.kind == "status"), "web addresses only");
    }

    use super::*;

    #[test]
    fn the_persona_is_the_profiles_first_part() {
        let t = "### Environment\n- **Context profile**: `personal-solo` + `visibility: public`.\n";
        assert_eq!(
            persona_of(t),
            Some(("personal-solo".to_owned(), "personal".to_owned()))
        );
        let t = "- **Context profile**: `acme-engineering` — provisional\n";
        assert_eq!(persona_of(t).map(|p| p.1), Some("acme".to_owned()));
        assert_eq!(persona_of("no profile here"), None);
    }

    #[test]
    fn headings_give_dates_and_titles() {
        assert_eq!(
            leading_date("2026-10-15 — checkpoint"),
            Some("2026-10-15".to_owned())
        );
        assert_eq!(
            heading_title("2026-10-15 — checkpoint (seeded)"),
            "checkpoint (seeded)"
        );
        assert_eq!(leading_date("Not a date"), None);
        assert_eq!(heading_title("Not a date"), "Not a date");
    }

    #[test]
    fn session_blocks_are_matched_by_their_project_line() {
        let block = "SessionID: x\nAgent: Claude\nSurface: Claude Code\nMachine: Work MBP\nProject(s): 26-app, 29-ds\nSummary: did things";
        assert!(block_names(block, "26-app"));
        assert!(!block_names(block, "28-other"));
        assert_eq!(
            attribution(block).as_deref(),
            Some("Claude · Claude Code · Work MBP")
        );
    }

    #[test]
    fn links_become_connections() {
        let c = classify("https://github.com/acme/widget.git").unwrap();
        assert_eq!(
            (c.kind.as_str(), c.label.as_str()),
            ("github", "acme/widget")
        );
        let j = classify("https://acme.atlassian.net/browse/ABC-12").unwrap();
        assert_eq!((j.kind.as_str(), j.label.as_str()), ("jira", "ABC-12"));
        assert!(classify("https://example.com/x").is_none());
        assert_eq!(
            urls("see https://github.com/a/b). and http://x.y/z, done"),
            vec!["https://github.com/a/b", "http://x.y/z"]
        );
        assert_eq!(
            hash_refs("merged acme/widget#34 and (acme/ui#7), not 07-projects/x#1y"),
            vec![
                ("acme/widget".to_owned(), "34".to_owned()),
                ("acme/ui".to_owned(), "7".to_owned()),
            ]
        );
    }

    #[test]
    fn a_timeline_joins_the_baton_the_log_and_split_history() {
        let root = std::env::temp_dir().join(format!("sy-timeline-{}", std::process::id()));
        let p = root.join("07-projects/26-app");
        std::fs::create_dir_all(p.join("history")).unwrap();
        std::fs::create_dir_all(root.join("06-context")).unwrap();
        std::fs::write(
            p.join("SESSION-STATE.md"),
            "# State\n\n## Live handoff\n- **Next action**: ship\n\n## Session history (append-only)\n\n### 2026-10-16 — second\nbody two\n\n### 2026-10-15 — first\nbody one\n",
        )
        .unwrap();
        std::fs::write(
            p.join("history/2026-09.md"),
            "# Older\n\n### 2026-09-01 — the start\nit began\n",
        )
        .unwrap();
        std::fs::write(
            root.join("06-context/session-log.md"),
            "# Log\n\n### 2026-10-17 — a session\nAgent: Claude\nProject(s): 26-app\nSummary: x\n\n### 2026-10-17 — another\nProject(s): 99-else\n",
        )
        .unwrap();
        // The index lists the months and is never read as entries.
        std::fs::write(
            p.join("history/README.md"),
            "# History — App\n\n## [2026-09](2026-09.md) — 1 entry\n\n- 2026-09-01 — the start\n",
        )
        .unwrap();
        let t = timeline(&root, "07-projects/26-app/SESSION-STATE.md").unwrap();
        let titles: Vec<&str> = t.iter().map(|m| m.title.as_str()).collect();
        assert_eq!(titles, vec!["a session", "second", "first", "the start"]);
        assert_eq!(t[0].kind, "session");
        assert_eq!(t[3].source, "07-projects/26-app/history/2026-09.md");
        let tiers: Vec<&str> = t.iter().map(|m| m.tier.as_str()).collect();
        assert_eq!(tiers, vec!["recent", "recent", "recent", "long-term"]);
        std::fs::remove_dir_all(&root).ok();
    }

    /// A live look, counts only: `SY_LIVE_ROOT=<workspace> SY_BATON=<path> SY_TITLE=<title> cargo test -p sy-service
    /// live_project -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_project() {
        let (Some(root), Some(baton)) = (
            std::env::var_os("SY_LIVE_ROOT"),
            std::env::var("SY_BATON").ok(),
        ) else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let title = std::env::var("SY_TITLE").unwrap_or_default();
        let past = past(&root, &baton, &title).unwrap();
        println!(
            "notes: {} ({:?})",
            past.notes.len(),
            past.notes
                .iter()
                .map(|n| n.section.as_str())
                .collect::<Vec<_>>()
        );
        let t = past.moments;
        let count = |k: &str| t.iter().filter(|m| m.kind == k).count();
        println!(
            "timeline: {} moments: {} history, {} session, {} commit",
            t.len(),
            count("history"),
            count("session"),
            count("commit")
        );
        println!(
            "newest: {:?} · oldest: {:?}",
            t.first().and_then(|m| m.date.clone()),
            t.iter().rev().find_map(|m| m.date.clone())
        );
        let c = connections(&root, &baton).unwrap();
        for k in [
            "github",
            "gitlab",
            "bitbucket",
            "jira",
            "linear",
            "checkout",
        ] {
            println!("{k}: {}", c.iter().filter(|x| x.kind == k).count());
        }
    }

    #[test]
    fn context_notes_find_the_projects_entry_and_sections() {
        let ctx = "# Project Context\n\n## Pending Items\n\n- **Review** the 26-app scorecard\n- something else\n\n## Active Projects\n\n- **The App (2026-10-14, new):** a desktop app.\n  More about it.\n- **Other:** not this one.\n";
        let b = bullets_under_headings(ctx);
        let named: Vec<&(String, String)> = b
            .iter()
            .filter(|(_, t)| t.starts_with("**The App") || t.contains("26-app"))
            .collect();
        assert_eq!(named.len(), 2);
        assert_eq!(named[0].0, "Pending Items");
        assert_eq!(named[1].0, "Active Projects");
        assert!(named[1].1.ends_with("More about it."));
        let detail = "# Detail\n\n## The App\n\nIts long story.\n\n### A part of it\n\nstill the app\n\n## Something else\n\nnot it\n";
        let s = sections_naming(detail, &["The App", "26-app"]);
        assert_eq!(s.len(), 1);
        assert!(s[0].1.contains("still the app"));
        assert!(!s[0].1.contains("not it"));
    }

    #[test]
    fn bullet_history_reads_like_headed_history() {
        let h = "- **2026-10-16** — Stage 2 built. Then more.\n  continued line\n- **2026-10-14** — Project created.\n- not dated\n";
        let e = bullet_entries(h);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].0.as_deref(), Some("2026-10-16"));
        assert_eq!(e[0].1, "Stage 2 built");
        assert!(e[0].2.contains("continued line"));
    }

    #[test]
    fn tickets_refuse_names_that_arent_repositories() {
        assert!(tickets("not a repo").is_err());
        assert!(tickets("a/b/c").is_err());
        assert!(tickets("a/b;rm").is_err());
    }
}
