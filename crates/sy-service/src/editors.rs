//! The editor guard (Sean, 2026-12-21 and 2026-12-22: editors are optional and go through
//! Synapse). An editor or one of its plugins that writes the workspace's tracked files on its own
//! is named, its changes are judged by the checks, and the person picks what happens.
//!
//! - **Detect:** after each batch the watcher hears, once the checks have run. A tracked file that
//!   differs from the last commit is matched against the workspace's own rules file, [`RULES`],
//!   the same one its nightly tracked-drift check reads. No file, no guard.
//! - **Judge:** by the checks' own issues, never by rules of the guard's. An issue counts against
//!   the editor only when the file didn't have it at its last commit ([`State::known`]). A tracked
//!   file inside a folder the tool owns is a problem by itself: tools don't write tracked files.
//! - **Flag:** one issue per editor ([`CHECK`]) in the checks' one list, with what broke.
//! - **Ask:** revert (from git, undoable), allow until the end of the day, always allow, or a fix
//!   through the usual proposals.
//! - **Hand back:** while an editor is allowed until a time, the files it changes are noted. When
//!   the time is up they're judged once: the changes stay, and those that break a rule are one issue.
//!
//! Only the default branch is guarded: on any other, an agent's work in progress lives there.
//!
//! What the person allowed is kept in the rules file, under `allow`: the editor, the paths, an end
//! time or none, and why. So every device, and the nightly check, reads the same answer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sy_check::{Issue, Severity};
use sy_write::{Change, Proposal};

use crate::prefs::{Reader, resolve};

/// The workspace's rules: which tool owns which paths, and what the person allows.
pub const RULES: &str = "02-shared-references/tool-owned-paths.json";
/// The check the guard's issues carry.
pub const CHECK: &str = "editors.changed";
/// Settings: how far "Always allow" reaches unless the person picks: `folder` or `workspace`.
pub const SCOPE: &str = "editors.scope";
/// Settings: the scope above is the only one offered.
pub const SCOPE_ONLY: &str = "editors.scope_only";

/// One tool and the paths it owns.
#[derive(Debug, Clone, Default, Deserialize)]
struct Owned {
    tool: String,
    #[serde(default)]
    globs: Vec<String>,
    fix: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Properties {
    tool: Option<String>,
    fix: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Heuristics {
    frontmatter_only: Option<Properties>,
    #[serde(default)]
    symlink_into: Vec<Owned>,
}

/// One answer the person gave: this editor may change these paths, until a time or always.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EditorAllow {
    pub editor: String,
    /// Workspace paths as in the rules' own globs; `**` is the whole workspace.
    pub paths: Vec<String>,
    /// When it ends (RFC 3339); none is always.
    pub until: Option<String>,
    pub reason: String,
}

impl EditorAllow {
    pub fn holds(&self, now: DateTime<FixedOffset>) -> bool {
        // An end time that doesn't read never becomes "always".
        self.until
            .as_deref()
            .is_none_or(|u| DateTime::parse_from_rfc3339(u).is_ok_and(|end| now < end))
    }

    fn covers(&self, editor: &str, path: &str) -> bool {
        self.editor == editor && matches(path, &self.paths)
    }
}

/// The rules file, as far as the guard reads it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Rules {
    #[serde(default)]
    rules: Vec<Owned>,
    #[serde(default)]
    heuristics: Heuristics,
    #[serde(default)]
    pub allow: Vec<EditorAllow>,
}

impl Rules {
    /// The workspace's rules; none when it has no such file, or one that doesn't read.
    pub fn load(root: &Path) -> Option<Rules> {
        let text = std::fs::read_to_string(root.join(RULES)).ok()?;
        serde_json::from_str(&text).ok()
    }
}

/// One file an editor changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EditorFile {
    pub path: String,
    pub deleted: bool,
    /// What broke, in the checks' words. Empty: the file only sits in a folder the tool owns.
    pub broke: Vec<String>,
    /// The checks behind `broke`, for a fix.
    pub checks: Vec<String>,
}

/// One editor's changes that need an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EditorChange {
    pub editor: String,
    pub files: Vec<EditorFile>,
    /// What the rules file suggests.
    pub fix: Option<String>,
    /// The time it was allowed for has ended, and these are what it left broken.
    pub handed_back: bool,
    /// Some of it isn't committed yet, so it can be put back to the last commit.
    pub revertible: bool,
    /// The folders "this folder" means for these files.
    pub folders: Vec<String>,
}

/// The issues each file already had, as `check\nsummary`.
type Known = BTreeMap<String, BTreeSet<String>>;

/// What an editor changed while it was allowed until a time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Window {
    until: String,
    /// Each file it changed, with the issues the file had before.
    files: Known,
}

/// What the guard keeps between looks, beside the index and never in the workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// The issues of files as they were last committed.
    known: Known,
    /// By editor.
    windows: BTreeMap<String, Window>,
    /// What an ended window left broken, by editor, until it's settled.
    left: BTreeMap<String, Known>,
}

/// The guard in the running service: its state's file, and the latest look.
#[derive(Debug, Default)]
pub struct Editors {
    file: Option<PathBuf>,
    state: State,
    pub changes: Vec<EditorChange>,
    /// The last commit at the latest look.
    head: Option<String>,
}

/// `*` crosses folders, as in the rules file's other reader (Python's `fnmatch`), and a glob for a
/// folder's content covers the folder itself.
fn matches(path: &str, globs: &[String]) -> bool {
    globs.iter().any(|g| {
        wild(g.as_bytes(), path.as_bytes())
            || wild(
                g.trim_end_matches('*').trim_end_matches('/').as_bytes(),
                path.as_bytes(),
            )
    })
}

fn wild(glob: &[u8], text: &[u8]) -> bool {
    let (mut g, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if g < glob.len() && glob[g] == b'*' {
            star = Some((g, t));
            g += 1;
        } else if g < glob.len() && (glob[g] == b'?' || glob[g] == text[t]) {
            g += 1;
            t += 1;
        } else if let Some((sg, st)) = star {
            g = sg + 1;
            t = st + 1;
            star = Some((sg, st + 1));
        } else {
            return false;
        }
    }
    glob[g..].iter().all(|b| *b == b'*')
}

fn git(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        // A look must never take the index lock from the person's own git.
        .arg("--no-optional-locks")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

fn word(bytes: Option<Vec<u8>>) -> Option<String> {
    bytes
        .and_then(|b| String::from_utf8(b).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Whether the workspace has its default branch checked out.
fn on_default(root: &Path) -> bool {
    let Some(here) = word(git(root, &["symbolic-ref", "--short", "-q", "HEAD"])) else {
        return false;
    };
    match word(git(
        root,
        &["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"],
    )) {
        Some(d) => d.strip_prefix("origin/") == Some(here.as_str()),
        None => here == "main" || here == "master",
    }
}

/// The tracked paths that differ from the last commit, and whether each is gone.
fn changed(root: &Path) -> Option<BTreeMap<String, bool>> {
    let out = git(
        root,
        &["diff", "--name-status", "--no-renames", "-z", "HEAD"],
    )?;
    let text = String::from_utf8_lossy(&out).into_owned();
    let mut parts = text.split('\0');
    let mut all = BTreeMap::new();
    while let (Some(kind), Some(path)) = (parts.next(), parts.next()) {
        if !path.is_empty() && !kind.starts_with('A') {
            all.insert(path.to_owned(), kind.starts_with('D'));
        }
    }
    Some(all)
}

/// A file's bytes at the last commit.
fn committed(root: &Path, path: &str) -> Option<Vec<u8>> {
    git(root, &["show", &format!("HEAD:{path}")])
}

/// A file's mode at the last commit, such as `100644`, or `120000` for a link.
fn mode(root: &Path, path: &str) -> Option<String> {
    let line = word(git(root, &["ls-tree", "HEAD", "--", path]))?;
    line.split_whitespace().next().map(str::to_owned)
}

/// Whether only the text between the front matter's fences changed.
fn frontmatter_only(root: &Path, path: &str) -> bool {
    fn split(t: &str) -> (&str, &str) {
        let end = t
            .starts_with("---\n")
            .then(|| t[4..].find("\n---").map(|e| e + 8))
            .flatten();
        end.map_or(("", t), |e| t.split_at(e))
    }
    if !Path::new(path).extension().is_some_and(|e| e == "md") {
        return false;
    }
    let (Some(old), Ok(new)) = (committed(root, path), std::fs::read(root.join(path))) else {
        return false;
    };
    let (old, new) = (
        String::from_utf8_lossy(&old).into_owned(),
        String::from_utf8_lossy(&new).into_owned(),
    );
    let ((was, body), (is, now)) = (split(&old), split(&new));
    was != is && body == now
}

/// The target of a committed link, as a workspace path.
fn link_target(root: &Path, path: &str) -> Option<String> {
    if mode(root, path)? != "120000" {
        return None;
    }
    let target = word(committed(root, path))?;
    let mut at: Vec<&str> = path.split('/').collect();
    at.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                at.pop();
            }
            p => at.push(p),
        }
    }
    Some(at.join("/"))
}

/// Who most likely made a change: the tool, the suggestion, and whether the tool owns the path.
fn author(
    root: &Path,
    rules: &Rules,
    path: &str,
    deleted: bool,
) -> Option<(String, Option<String>, bool)> {
    if let Some(r) = rules.rules.iter().find(|r| matches(path, &r.globs)) {
        return Some((r.tool.clone(), r.fix.clone(), true));
    }
    if deleted {
        let target = link_target(root, path)?;
        let r = rules
            .heuristics
            .symlink_into
            .iter()
            .find(|r| matches(&target, &r.globs))?;
        return Some((r.tool.clone(), None, true));
    }
    let p = rules.heuristics.frontmatter_only.as_ref()?;
    let tool = p.tool.clone()?;
    frontmatter_only(root, path).then(|| (tool, p.fix.clone(), false))
}

fn key(i: &Issue) -> String {
    format!("{}\n{}", i.check, i.summary)
}

/// The folders "this folder" means: each file's own, without one that sits inside another.
fn folders(files: &[EditorFile]) -> Vec<String> {
    let all: BTreeSet<&str> = files
        .iter()
        .map(|f| f.path.rsplit_once('/').map_or("", |(d, _)| d))
        .collect();
    all.iter()
        .filter(|d| {
            !d.is_empty()
                && !all.iter().any(|o| {
                    !o.is_empty()
                        && o != *d
                        && d.strip_prefix(o).is_some_and(|r| r.starts_with('/'))
                })
        })
        .map(|d| (*d).to_owned())
        .collect()
}

impl Editors {
    /// The guard with what it kept in `file`.
    pub fn at(file: PathBuf) -> Editors {
        Editors {
            state: std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default(),
            file: Some(file),
            changes: Vec::new(),
            head: None,
        }
    }

    /// Looks at the workspace after a run of the checks. `issues` is what they found; the answer
    /// is the guard's own issues, one per editor.
    pub fn look(
        &mut self,
        root: &Path,
        issues: &[Issue],
        now: DateTime<FixedOffset>,
    ) -> Vec<Issue> {
        let before = self.state.clone();
        self.head = word(git(root, &["rev-parse", "-q", "--verify", "HEAD"]));
        self.changes = match Rules::load(root) {
            Some(rules) if on_default(root) => match changed(root) {
                Some(files) => self.judge(root, &rules, &files, issues, now),
                None => Vec::new(),
            },
            _ => Vec::new(),
        };
        if self.state != before
            && let Some(file) = &self.file
            && let Ok(text) = serde_json::to_string(&self.state)
            && let Err(e) = crate::prefs::write_atomic(file, &text)
        {
            eprintln!("sy-service: the editor guard: {e}");
        }
        self.changes.iter().map(issue).collect()
    }

    fn judge(
        &mut self,
        root: &Path,
        rules: &Rules,
        dirty: &BTreeMap<String, bool>,
        issues: &[Issue],
        now: DateTime<FixedOffset>,
    ) -> Vec<EditorChange> {
        // Each file's issues now. A grouped issue only lists examples, so it says nothing about
        // one file.
        let mut has: BTreeMap<&str, Vec<&Issue>> = BTreeMap::new();
        for i in issues.iter().filter(|i| i.count == i.nodes.len()) {
            for n in &i.nodes {
                has.entry(n).or_default().push(i);
            }
        }
        let none = BTreeSet::new();
        // What's new about a file since `known`.
        let judged = |path: &str, deleted: bool, known: &BTreeSet<String>| {
            let new: Vec<&&Issue> = has
                .get(path)
                .into_iter()
                .flatten()
                .filter(|i| !known.contains(&key(i)))
                .collect();
            EditorFile {
                path: path.to_owned(),
                deleted,
                broke: new.iter().map(|i| i.summary.clone()).collect(),
                checks: new
                    .iter()
                    .map(|i| i.check.clone())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
            }
        };

        let mut found: BTreeMap<String, EditorChange> = BTreeMap::new();
        let mut add = |editor: &str, fix: Option<String>, handed_back: bool, file: EditorFile| {
            let c = found
                .entry(editor.to_owned())
                .or_insert_with(|| EditorChange {
                    editor: editor.to_owned(),
                    files: Vec::new(),
                    fix: None,
                    handed_back: false,
                    revertible: false,
                    folders: Vec::new(),
                });
            c.fix = c.fix.take().or(fix);
            c.handed_back |= handed_back;
            if !c.files.iter().any(|f| f.path == file.path) {
                c.files.push(file);
            }
        };
        let mut noted: Vec<(String, String, String, BTreeSet<String>)> = Vec::new();
        for (path, deleted) in dirty {
            let Some((editor, fix, owns)) = author(root, rules, path, *deleted) else {
                continue;
            };
            let known = self.state.known.get(path).unwrap_or(&none);
            if let Some(a) = rules
                .allow
                .iter()
                .filter(|a| a.holds(now) && a.covers(&editor, path))
                // Always wins over a time: there's nothing to hand back.
                .min_by_key(|a| a.until.is_some())
            {
                if let Some(until) = &a.until {
                    noted.push((editor, until.clone(), path.clone(), known.clone()));
                }
                continue;
            }
            let file = judged(path, *deleted, known);
            if owns || !file.broke.is_empty() {
                add(&editor, fix, false, file);
            }
        }
        for (editor, until, path, known) in noted {
            let w = self.state.windows.entry(editor).or_default();
            w.until = until;
            w.files.entry(path).or_insert(known);
        }

        // Windows that ended: what each left broken is judged once, and kept until it's settled.
        let ended: Vec<String> = self
            .state
            .windows
            .iter()
            .filter(|(editor, w)| {
                !rules.allow.iter().any(|a| {
                    a.editor == **editor && a.until.as_ref() == Some(&w.until) && a.holds(now)
                })
            })
            .map(|(e, _)| e.clone())
            .collect();
        for editor in ended {
            let Some(w) = self.state.windows.remove(&editor) else {
                continue;
            };
            let broken: Known = w
                .files
                .into_iter()
                .filter(|(path, known)| !judged(path, false, known).broke.is_empty())
                .collect();
            if !broken.is_empty() {
                self.state.left.entry(editor).or_default().extend(broken);
            }
        }
        for (editor, files) in &mut self.state.left {
            files.retain(|path, known| {
                let deleted = dirty.get(path).copied().unwrap_or(false);
                let file = judged(path, deleted, known);
                let still = !file.broke.is_empty();
                let allowed = rules
                    .allow
                    .iter()
                    .any(|a| a.holds(now) && a.covers(editor, path));
                if still && !allowed {
                    add(editor, None, true, file);
                }
                still
            });
        }
        self.state.left.retain(|_, files| !files.is_empty());

        // A clean file's issues are the ones it had before anyone changes it next.
        self.state.known.retain(|path, _| dirty.contains_key(path));
        for (path, list) in &has {
            if !dirty.contains_key(*path) {
                self.state
                    .known
                    .insert((*path).to_owned(), list.iter().map(|i| key(i)).collect());
            }
        }
        found
            .into_values()
            .map(|mut c| {
                c.folders = folders(&c.files);
                c.revertible = c.files.iter().any(|f| dirty.contains_key(&f.path));
                c
            })
            .collect()
    }

    /// Whether the guard should look again though no file changed: an editor's time has ended, or
    /// what it changed was committed.
    pub fn due(&self, root: &Path, now: DateTime<FixedOffset>) -> bool {
        let ended = self
            .state
            .windows
            .values()
            .any(|w| !DateTime::parse_from_rfc3339(&w.until).is_ok_and(|end| now < end));
        ended
            || (!self.changes.is_empty()
                && word(git(root, &["rev-parse", "-q", "--verify", "HEAD"])) != self.head)
    }
}

/// One editor's changes as an issue in the checks' one list.
fn issue(c: &EditorChange) -> Issue {
    let broken = c.files.iter().filter(|f| !f.broke.is_empty()).count();
    let deleted = c.files.iter().filter(|f| f.deleted).count();
    let files = |n: usize| format!("{n} {}", if n == 1 { "file" } else { "files" });
    let mut what = Vec::new();
    if deleted < c.files.len() {
        what.push(format!("changed {}", files(c.files.len() - deleted)));
    }
    if deleted > 0 {
        what.push(format!("deleted {}", files(deleted)));
    }
    let mut summary = format!("{} {}", c.editor, what.join(" and "));
    if broken > 0 {
        summary.push_str(&format!(
            "; {broken} {} a rule",
            if broken == 1 { "breaks" } else { "break" }
        ));
    }
    Issue {
        check: CHECK.to_owned(),
        severity: if deleted > 0 {
            Severity::High
        } else {
            Severity::Medium
        },
        category: "other".to_owned(),
        nodes: c.files.iter().map(|f| f.path.clone()).collect(),
        count: c.files.len(),
        line: None,
        summary,
        fix: c
            .fix
            .clone()
            .unwrap_or_else(|| "Revert the changes, or allow this editor here.".to_owned()),
        fix_kind: "decide".to_owned(),
    }
}

/// How far an allow reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Folder,
    Workspace,
}

impl Scope {
    pub fn parse(s: &str) -> Option<Scope> {
        match s {
            "folder" => Some(Scope::Folder),
            "workspace" => Some(Scope::Workspace),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Folder => "folder",
            Scope::Workspace => "workspace",
        }
    }
}

/// Settings' scope for an allow, and whether it's the only one.
pub fn scope_setting(list: &[Value], who: &Reader) -> (Scope, bool) {
    let scope = resolve(list, SCOPE, who)
        .and_then(Value::as_str)
        .and_then(Scope::parse)
        .unwrap_or(Scope::Folder);
    let only = resolve(list, SCOPE_ONLY, who)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    (scope, only)
}

/// The last second of `now`'s day.
pub fn end_of_day(now: DateTime<FixedOffset>) -> String {
    now.date_naive()
        .and_hms_opt(23, 59, 59)
        .and_then(|t| t.and_local_timezone(*now.offset()).single())
        .unwrap_or(now)
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// The rules file with `edit` made to its `allow` list, as a proposal. Ended entries go with it.
/// The rest of the file keeps its own layout.
pub fn allowing(
    root: &Path,
    title: &str,
    now: DateTime<FixedOffset>,
    edit: impl FnOnce(&mut Vec<EditorAllow>),
) -> Result<Proposal, String> {
    let before = std::fs::read(root.join(RULES)).map_err(|e| format!("{RULES}: {e}"))?;
    let text = std::str::from_utf8(&before).map_err(|e| format!("{RULES}: {e}"))?;
    let rules: Rules = serde_json::from_str(text).map_err(|e| format!("{RULES}: {e}"))?;
    let mut list: Vec<EditorAllow> = rules.allow.into_iter().filter(|a| a.holds(now)).collect();
    edit(&mut list);
    let value = if list.is_empty() {
        "[]".to_owned()
    } else {
        serde_json::to_string_pretty(&list)
            .map_err(|e| e.to_string())?
            .replace('\n', "\n  ")
    };
    let after = match sy_write::json::value_span(text, &["allow"]) {
        Some((from, to)) => format!("{}{value}{}", &text[..from], &text[to..]),
        None => {
            let end = text
                .trim_end()
                .strip_suffix('}')
                .ok_or(format!("{RULES}: not an object"))?;
            let head = end.trim_end();
            let comma = if head.ends_with('{') { "" } else { "," };
            format!("{head}{comma}\n  \"allow\": {value}\n}}\n")
        }
    };
    serde_json::from_str::<Rules>(&after).map_err(|e| format!("{RULES}: {e}"))?;
    Ok(Proposal {
        title: title.to_owned(),
        why: "Your answer to the editor guard, kept where every device reads it.".to_owned(),
        changes: vec![Change::new(RULES, before, after.into_bytes())],
    })
}

/// What an allow covers for a change, at a scope.
pub fn reach(c: &EditorChange, scope: Scope) -> Vec<String> {
    if scope == Scope::Workspace {
        return vec!["**".to_owned()];
    }
    let mut out: Vec<String> = c.folders.iter().map(|f| format!("{f}/**")).collect();
    // A file at the top has no folder of its own, so it is named itself.
    out.extend(
        c.files
            .iter()
            .filter(|f| !f.path.contains('/'))
            .map(|f| f.path.clone()),
    );
    out
}

/// Whether the rules file already differs from its last commit, so a commit of it would take in
/// someone else's edit.
pub fn rules_dirty(root: &Path) -> bool {
    git(root, &["diff", "--quiet", "HEAD", "--", RULES]).is_none()
}

/// A change's files as a unified diff against the last commit.
pub fn diff(root: &Path, c: &EditorChange) -> String {
    let mut args = vec![
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-renames",
        "HEAD",
        "--",
    ];
    args.extend(c.files.iter().map(|f| f.path.as_str()));
    git(root, &args)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// A revert in two parts: the text files as a proposal, which can be undone, and the rest (links
/// and binary files) for git to put back.
pub struct Revert {
    pub proposal: Proposal,
    pub by_git: Vec<String>,
}

/// Plans putting a change's files back to their last commit.
pub fn revert(root: &Path, c: &EditorChange) -> Result<Revert, String> {
    let dirty = changed(root).ok_or("git didn't answer")?;
    let mut changes = Vec::new();
    let mut by_git = Vec::new();
    for path in c
        .files
        .iter()
        .map(|f| &f.path)
        .filter(|p| dirty.contains_key(*p))
    {
        let old = committed(root, path).ok_or(format!("{path} isn't in the last commit"))?;
        let now = std::fs::read(root.join(path)).unwrap_or_default();
        let gone = !root.join(path).exists();
        let plain = match mode(root, path).as_deref() {
            Some("100644") => true,
            // A write keeps a file's mode, but can't give a new file one.
            Some("100755") => !gone,
            _ => false,
        };
        let empty = old.is_empty() || (now.is_empty() && !gone);
        if plain && !empty && std::str::from_utf8(&old).is_ok() && std::str::from_utf8(&now).is_ok()
        {
            changes.push(Change::new(path, now, old));
        } else {
            by_git.push(path.clone());
        }
    }
    Ok(Revert {
        proposal: Proposal {
            title: format!("Revert what {} changed", c.editor),
            why: "You reverted it from the editor guard.".to_owned(),
            changes,
        },
        by_git,
    })
}

/// Puts `paths` back from the last commit with git. What a file held is kept in git's own store
/// first, so nothing is lost for good.
pub fn restore(root: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    for p in paths.iter().filter(|p| root.join(p).is_file()) {
        git(root, &["hash-object", "-w", "--", p]).ok_or(format!("{p}: couldn't keep a copy"))?;
    }
    let mut args = vec!["restore", "--source=HEAD", "--staged", "--worktree", "--"];
    args.extend(paths.iter().map(String::as_str));
    git(root, &args)
        .map(|_| ())
        .ok_or_else(|| "git couldn't put the files back".to_owned())
}

/// Takes reverted files out of git's staging area, so a staged change isn't left behind.
pub fn unstage(root: &Path, paths: &[String]) {
    if !paths.is_empty() {
        let mut args = vec!["restore", "--staged", "--"];
        args.extend(paths.iter().map(String::as_str));
        let _ = git(root, &args);
    }
}

#[cfg(test)]
#[path = "editors_tests.rs"]
mod tests;
