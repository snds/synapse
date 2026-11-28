//! Agent-app transcripts for Warpcore's import (import canvas: "agent apps on the Mac"): the chats
//! Claude Code and Codex keep on this machine, read so a Warpcore on the home server can bring them
//! in. Read only, and narrower than it sounds.
//!
//! - **Only personal work leaves.** A session is offered only when the folder it worked in is a git
//!   repository the access policy classes `personal` (the same persona walls as the hub's transport,
//!   D15). An employer repository, a folder that isn't a repository, a repository with only local
//!   remotes, or no policy: the session isn't listed, and asking for it by id finds nothing.
//! - **Words only.** What a person typed and what the agent answered, as text. Tool calls, tool
//!   output, attachments and the app's own preamble are skipped, never sent.
//! - **Off unless turned on.** Remotely, `POST /v1/transcripts/list` and `/v1/transcripts/read`
//!   answer only when `remote_transcripts` is `"on"` in settings, on top of everything the remote
//!   listener already checks (Tailscale, the allow list, the token, the lock).
//! - **Bounded.** A list is at most [`MAX_SESSIONS`] sessions; a read is at most [`MAX_TEXT`] bytes
//!   of text, newest kept, and says when it was cut. A log that is a link is skipped.
//!
//! Where the logs are comes from the hub's log watching ([`Roots`]), so `CLAUDE_CONFIG_DIR` and
//! `CODEX_HOME` are honoured the same way.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use serde_json::Value;
use sy_session::logwatch::Roots;
use sy_session::stream::Walls;

/// The apps read.
pub const APPS: [&str; 2] = ["claude-code", "codex"];
/// The most sessions one list carries, newest first.
pub const MAX_SESSIONS: usize = 500;
/// The most text one read carries.
pub const MAX_TEXT: usize = 4 * 1024 * 1024;
/// The longest title, from the first thing the person typed.
const TITLE_CHARS: usize = 80;

/// One session, as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Session {
    pub app: String,
    pub id: String,
    /// The folder it worked in.
    pub cwd: String,
    /// The repository's folder name, the same for every worktree of it.
    pub repo: String,
    /// The first thing the person typed, cut short.
    pub title: String,
    /// When the log was last written, in seconds since 1970.
    pub updated: u64,
    pub messages: usize,
}

/// One turn: `user` or `assistant`, its text, and when, as the log says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Turn {
    pub role: String,
    pub text: String,
    pub at: Option<String>,
}

/// A session's turns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Transcript {
    pub session: Session,
    pub turns: Vec<Turn>,
    /// True when older turns were left out to stay under [`MAX_TEXT`].
    pub cut: bool,
}

/// What one log said, before the walls are asked.
/// Reads one app's log.
type Parse = fn(&Path) -> Option<Parsed>;

struct Parsed {
    id: String,
    cwd: String,
    turns: Vec<Turn>,
}

/// The text in a message's `content`: a string, or the `text` of its text parts.
fn text_of(content: &Value, kinds: &[&str]) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|p| p["type"].as_str().is_some_and(|t| kinds.contains(&t)))
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => String::new(),
    }
}

/// The app's own words dressed as the person's: command wrappers, reminders, environment notes.
fn preamble(text: &str) -> bool {
    let t = text.trim_start();
    [
        "<command-",
        "<local-command-",
        "<system-reminder>",
        "<environment_context>",
        "<user_instructions>",
        "Caveat: The messages below",
    ]
    .iter()
    .any(|p| t.starts_with(p))
}

fn lines(path: &Path) -> Option<impl Iterator<Item = Value>> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    Some(
        BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .filter_map(|l| serde_json::from_str::<Value>(&l).ok()),
    )
}

/// A Claude Code log: `{type: user|assistant, sessionId, cwd, timestamp, isMeta?, message: {content}}`.
fn parse_claude(path: &Path) -> Option<Parsed> {
    let (mut id, mut cwd, mut turns) = (String::new(), String::new(), Vec::new());
    for v in lines(path)? {
        if id.is_empty() {
            id = v["sessionId"].as_str().unwrap_or_default().to_owned();
        }
        if cwd.is_empty() {
            cwd = v["cwd"].as_str().unwrap_or_default().to_owned();
        }
        let role = v["type"].as_str().unwrap_or_default();
        if !matches!(role, "user" | "assistant")
            || v["isMeta"] == Value::Bool(true)
            || v["isSidechain"] == Value::Bool(true)
        {
            continue;
        }
        let text = text_of(&v["message"]["content"], &["text"]);
        if text.trim().is_empty() || (role == "user" && preamble(&text)) {
            continue;
        }
        turns.push(Turn {
            role: role.to_owned(),
            text,
            at: v["timestamp"].as_str().map(str::to_owned),
        });
    }
    if id.is_empty() {
        id = path.file_stem()?.to_str()?.to_owned();
    }
    Some(Parsed { id, cwd, turns })
}

/// A Codex rollout: a `session_meta` line with `{id, cwd}`, then `response_item` messages.
fn parse_codex(path: &Path) -> Option<Parsed> {
    let (mut id, mut cwd, mut turns) = (String::new(), String::new(), Vec::new());
    for v in lines(path)? {
        let p = &v["payload"];
        match v["type"].as_str() {
            Some("session_meta") => {
                id = p["id"].as_str().unwrap_or_default().to_owned();
                cwd = p["cwd"].as_str().unwrap_or_default().to_owned();
            }
            Some("response_item") if p["type"] == "message" => {
                let role = p["role"].as_str().unwrap_or_default();
                if !matches!(role, "user" | "assistant") {
                    continue;
                }
                let text = text_of(&p["content"], &["input_text", "output_text"]);
                if text.trim().is_empty() || (role == "user" && preamble(&text)) {
                    continue;
                }
                turns.push(Turn {
                    role: role.to_owned(),
                    text,
                    at: v["timestamp"].as_str().map(str::to_owned),
                });
            }
            _ => {}
        }
    }
    (!id.is_empty()).then_some(Parsed { id, cwd, turns })
}

/// Every `.jsonl` under `root`, a few folders deep, links skipped.
fn logs(root: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for e in entries.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let path = e.path();
        if kind.is_dir() && depth > 0 {
            logs(&path, depth - 1, out);
        } else if kind.is_file() && path.extension().is_some_and(|x| x == "jsonl") {
            out.push(path);
        }
    }
}

fn updated(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// The git folder of the repository `cwd` is in, shared by its worktrees; `None` outside one.
pub fn git_dir(cwd: &str) -> Option<String> {
    if cwd.is_empty() || !Path::new(cwd).is_absolute() {
        return None;
    }
    let out = Command::new("git")
        .args([
            "-C",
            cwd,
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
        ])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// May this folder's work leave? Only a repository the policy classes `personal`. When it may,
/// the repository's name: the folder its `.git` is in.
fn personal(walls: &dyn Walls, cwd: &str) -> Option<String> {
    let g = git_dir(cwd)?;
    if walls.class_of(&g).as_deref() != Some("personal") {
        return None;
    }
    let g = Path::new(&g);
    let top = if g.file_name().is_some_and(|n| n == ".git") {
        g.parent()?
    } else {
        g
    };
    let name = top.file_name()?.to_string_lossy();
    Some(name.trim_end_matches(".git").to_owned())
}

fn sessions_in(roots: &Roots, app: &str) -> Vec<(PathBuf, Parsed)> {
    let (root, parse): (Option<&Path>, Parse) = match app {
        "claude-code" => (roots.claude_code.as_deref(), parse_claude),
        "codex" => (roots.codex.as_deref(), parse_codex),
        _ => (None, parse_claude),
    };
    let Some(root) = root else { return Vec::new() };
    let mut found = Vec::new();
    logs(root, 4, &mut found);
    found
        .into_iter()
        .filter_map(|p| parse(&p).map(|s| (p, s)))
        .filter(|(_, s)| !s.turns.is_empty())
        .collect()
}

fn summary(app: &str, path: &Path, s: &Parsed, repo: String) -> Session {
    let first = s
        .turns
        .iter()
        .find(|t| t.role == "user")
        .map_or("", |t| t.text.as_str());
    let line = first
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("Untitled");
    Session {
        app: app.to_owned(),
        id: s.id.clone(),
        cwd: s.cwd.clone(),
        repo,
        title: line.chars().take(TITLE_CHARS).collect(),
        updated: updated(path),
        messages: s.turns.len(),
    }
}

/// The sessions that may leave, newest first: from `apps` (every app when empty), and only those
/// written at or after `since` when it's given.
pub fn list(roots: &Roots, walls: &dyn Walls, apps: &[String], since: Option<u64>) -> Vec<Session> {
    let mut out = Vec::new();
    for app in APPS
        .iter()
        .filter(|a| apps.is_empty() || apps.iter().any(|x| x == *a))
    {
        for (path, s) in sessions_in(roots, app) {
            if since.is_some_and(|t| updated(&path) < t) {
                continue;
            }
            let Some(repo) = personal(walls, &s.cwd) else {
                continue;
            };
            out.push(summary(app, &path, &s, repo));
        }
    }
    out.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.id.cmp(&b.id)));
    out.truncate(MAX_SESSIONS);
    out
}

/// One session's turns, if it may leave. Newest turns are kept when it's over [`MAX_TEXT`].
pub fn read(roots: &Roots, walls: &dyn Walls, app: &str, id: &str) -> Option<Transcript> {
    if !APPS.contains(&app)
        || id.is_empty()
        || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return None;
    }
    let (path, s) = sessions_in(roots, app)
        .into_iter()
        .find(|(_, s)| s.id == id)?;
    let repo = personal(walls, &s.cwd)?;
    let session = summary(app, &path, &s, repo);
    let mut kept = Vec::new();
    let mut size = 0;
    let mut cut = false;
    for t in s.turns.into_iter().rev() {
        size += t.text.len();
        if size > MAX_TEXT {
            cut = true;
            break;
        }
        kept.push(t);
    }
    kept.reverse();
    Some(Transcript {
        session,
        turns: kept,
        cut,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// Classes by the repository's one remote: `snds` is personal, `acme` the employer's.
    struct ByOwner;
    impl Walls for ByOwner {
        fn class_of(&self, repo: &str) -> Option<String> {
            let out = Command::new("git")
                .arg(format!("--git-dir={repo}"))
                .args(["remote", "get-url", "origin"])
                .output()
                .ok()?;
            let url = String::from_utf8_lossy(&out.stdout).to_string();
            if url.contains("/snds/") {
                Some("personal".into())
            } else if url.contains("/acme/") {
                Some("employer".into())
            } else {
                None
            }
        }
    }

    fn repo(at: &Path, remote: Option<&str>) -> String {
        std::fs::create_dir_all(at).unwrap();
        assert!(
            Command::new("git")
                .args(["init", "-q"])
                .current_dir(at)
                .status()
                .unwrap()
                .success()
        );
        if let Some(r) = remote {
            assert!(
                Command::new("git")
                    .args(["remote", "add", "origin", r])
                    .current_dir(at)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        at.to_string_lossy().into_owned()
    }

    fn claude_log(dir: &Path, id: &str, cwd: &str) {
        std::fs::create_dir_all(dir).unwrap();
        let lines = [
            serde_json::json!({"type": "user", "sessionId": id, "cwd": cwd, "timestamp": "2026-11-28T01:00:00Z", "message": {"role": "user", "content": "<command-name>/clear</command-name>"}}),
            serde_json::json!({"type": "user", "sessionId": id, "cwd": cwd, "timestamp": "2026-11-28T01:00:01Z", "message": {"role": "user", "content": "Fix the Safari export button\nIt does nothing."}}),
            serde_json::json!({"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": "2026-11-28T01:00:02Z", "message": {"role": "assistant", "content": [{"type": "text", "text": "Looking at it."}, {"type": "tool_use", "name": "Bash", "input": {"command": "cat .env"}}]}}),
            serde_json::json!({"type": "user", "sessionId": id, "cwd": cwd, "message": {"role": "user", "content": [{"type": "tool_result", "content": "SECRET=1"}]}}),
            serde_json::json!({"type": "assistant", "sessionId": id, "cwd": cwd, "isSidechain": true, "message": {"content": "a subagent's work"}}),
            serde_json::json!({"type": "assistant", "sessionId": id, "cwd": cwd, "timestamp": "2026-11-28T01:00:03Z", "message": {"content": [{"type": "text", "text": "Fixed: the print stylesheet."}]}}),
        ];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(dir.join(format!("{id}.jsonl")), text).unwrap();
    }

    fn codex_log(dir: &Path, id: &str, cwd: &str) {
        std::fs::create_dir_all(dir).unwrap();
        let lines = [
            serde_json::json!({"timestamp": "2026-11-27T10:00:00Z", "type": "session_meta", "payload": {"id": id, "cwd": cwd}}),
            serde_json::json!({"timestamp": "2026-11-27T10:00:01Z", "type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "<environment_context>cwd</environment_context>"}]}}),
            serde_json::json!({"timestamp": "2026-11-27T10:00:02Z", "type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Add a test for the queue"}]}}),
            serde_json::json!({"timestamp": "2026-11-27T10:00:03Z", "type": "response_item", "payload": {"type": "function_call", "name": "shell", "arguments": "{}"}}),
            serde_json::json!({"timestamp": "2026-11-27T10:00:04Z", "type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Added queue.test.ts."}]}}),
        ];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(
            dir.join(format!("rollout-2026-11-27T10-00-00-{id}.jsonl")),
            text,
        )
        .unwrap();
    }

    #[test]
    fn only_personal_repositories_sessions_leave_with_words_only() {
        let tmp = tempfile::tempdir().unwrap();
        let mine = repo(
            &tmp.path().join("code/warpcore"),
            Some("https://github.com/snds/warpcore.git"),
        );
        let work = repo(
            &tmp.path().join("code/portal"),
            Some("https://github.com/acme/portal.git"),
        );
        let local = repo(&tmp.path().join("code/scratch"), None);
        let plain = tmp.path().join("notes").to_string_lossy().into_owned();
        std::fs::create_dir_all(&plain).unwrap();
        let roots = Roots {
            claude_code: Some(tmp.path().join("claude/projects")),
            codex: Some(tmp.path().join("codex/sessions")),
            cursor: None,
        };
        let cc = tmp.path().join("claude/projects/-code-warpcore");
        claude_log(&cc, "aaaa-1111", &mine);
        claude_log(&cc, "bbbb-2222", &work);
        claude_log(&cc, "cccc-3333", &local);
        claude_log(&cc, "dddd-4444", &plain);
        // A folder inside the repository counts as the repository.
        std::fs::create_dir_all(format!("{mine}/apps")).unwrap();
        codex_log(
            &tmp.path().join("codex/sessions/2026/11/27"),
            "eeee-5555",
            &format!("{mine}/apps"),
        );

        let found = list(&roots, &ByOwner, &[], None);
        let mut ids: Vec<_> = found
            .iter()
            .map(|s| (s.app.as_str(), s.id.as_str()))
            .collect();
        ids.sort();
        assert_eq!(ids, [("claude-code", "aaaa-1111"), ("codex", "eeee-5555")]);
        let cc_row = found.iter().find(|s| s.id == "aaaa-1111").unwrap();
        assert_eq!(
            (cc_row.title.as_str(), cc_row.messages),
            ("Fix the Safari export button", 3)
        );

        let t = read(&roots, &ByOwner, "claude-code", "aaaa-1111").unwrap();
        let words: Vec<_> = t
            .turns
            .iter()
            .map(|t| (t.role.as_str(), t.text.as_str()))
            .collect();
        assert_eq!(
            words,
            [
                ("user", "Fix the Safari export button\nIt does nothing."),
                ("assistant", "Looking at it."),
                ("assistant", "Fixed: the print stylesheet."),
            ]
        );
        assert!(!t.cut);
        let codex = read(&roots, &ByOwner, "codex", "eeee-5555").unwrap();
        assert_eq!(codex.turns.len(), 2);
        assert_eq!(codex.session.title, "Add a test for the queue");
        // Named by its repository, from a folder inside it too.
        assert_eq!(
            (cc_row.repo.as_str(), codex.session.repo.as_str()),
            ("warpcore", "warpcore")
        );

        // The employer's, a repository with no remote, and a plain folder: never found by id either.
        for id in ["bbbb-2222", "cccc-3333", "dddd-4444"] {
            assert!(read(&roots, &ByOwner, "claude-code", id).is_none(), "{id}");
        }
        // Only the apps asked for, and only since a time.
        assert_eq!(list(&roots, &ByOwner, &["codex".into()], None).len(), 1);
        assert!(list(&roots, &ByOwner, &[], Some(u64::MAX)).is_empty());
        // An id that isn't one is refused before anything is read.
        assert!(read(&roots, &ByOwner, "claude-code", "../aaaa").is_none());
        assert!(read(&roots, &ByOwner, "cursor", "aaaa-1111").is_none());
    }
}
