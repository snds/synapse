//! The connection helper: after a good night, a small model suggests the phrases a skill is missing,
//! so agents find it (D294; the workspace's contract is its `connections.md`, "The helper agent").
//!
//! - **The helper only gets text and returns text.** It's Claude Code with no tools, no files, no
//!   settings and no MCP servers, in an empty folder. It says what it has before it thinks; if that
//!   isn't nothing, it's stopped there and the switch goes off ([`ask`]).
//! - **It's sent what `jobs` prints and nothing else.** The reply is saved in the app's data folder,
//!   and the workspace's `answer` is the only way in: it checks every phrase, and tests and commits
//!   what passes.
//! - **Off until a person turns it on**, and only where nightly upkeep may run. It goes after a run
//!   that finished, inside the same turn and under the workspace's own upkeep lock.
//! - **Every phrase can be taken back** with the workspace's `undo` ([`undo`]).
//!
//! Upkeep replays only its own commits when GitHub has moved on, so one left here would hold up the
//! next night's push. The approved `upkeep.py push` therefore sends the helper's commit right away.
//! The commit the checkout was on is noted first ([`crate::upkeep_run`] keeps it), and until the push
//! says it's done, it's asked again before the next night and nothing more is added.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use chrono::{DateTime, FixedOffset};
use serde::Serialize;
use serde_json::{Value, json};
use sy_check::tools::{Output, Safety};

use crate::upkeep_run::{
    self, Places, network, read_json, set_unsent, start, steps, unsent, write_json,
};

const TOOL: &str = "09-tools/connection-trace.py";
const LOG: &str = "06-context/connection-log.jsonl";
/// The nightly step whose tool this is. Approving it is what approves the tool.
const STEP: &str = "connections";
const MODEL: &str = "haiku";
const BUDGET_USD: &str = "0.25";
const PATIENCE: Duration = Duration::from_secs(3 * 60);
/// The most text the helper is sent.
const MOST: usize = 60_000;
/// Its whole instruction; the questions carry their own rules.
const SYSTEM: &str = "Answer with only the JSON object that answer_shape describes.";

/// Phrases the helper added to one skill, still in place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "UpkeepAdded")]
pub struct Added {
    pub skill: String,
    /// The day it was last added to, as "2026-12-30".
    pub on: String,
    pub phrases: Vec<String>,
}

/// The helper on the Upkeep page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "UpkeepHelper")]
pub struct View {
    pub on: bool,
    /// Why it can't run on this device, when it can't.
    pub refused: Option<String>,
    /// It waits for this device's approved tools to be updated.
    pub outdated: bool,
    /// What went wrong the last time, when something did.
    pub problem: Option<String>,
    /// Newest first.
    pub added: Vec<Added>,
}

/// None when the workspace has no such tool.
pub fn view(at: &Places, root: &Path, on: bool, problem: Option<String>) -> Option<View> {
    let runs = read_json(&root.join(TOOL).with_extension("tool.json"));
    ["jobs", "answer", "undo"]
        .iter()
        .all(|r| runs["run"][r].is_object())
        .then(|| View {
            on,
            refused: refuse(at, root, sy_plan::scan::find_claude().as_deref()).err(),
            outdated: !can_send(at),
            problem,
            added: added(root),
        })
}

/// Why the helper can't start here.
pub fn refuse(at: &Places, root: &Path, claude: Option<&Path>) -> Result<(), String> {
    approved(at, root)?;
    if !can_send(at) {
        return Err(OLD.into());
    }
    claude
        .map(drop)
        .ok_or_else(|| "Claude Code isn't installed here.".into())
}

const OLD: &str = "This device's approved tools need an update first.";

/// Whether the approved tools have the push that sends the helper's commits.
fn can_send(at: &Places) -> bool {
    std::fs::read_to_string(at.current().join(upkeep_run::TOOL))
        .is_ok_and(|t| t.contains("\"--since\""))
}

/// Whether the person approved the tool: the same step, with the same commands, is in this
/// device's approved list.
fn approved(at: &Places, root: &Path) -> Result<(), String> {
    let runs = |folder: &Path| {
        steps(folder)
            .into_iter()
            .find(|s| s["id"] == STEP)
            .map(|s| s["runs"].clone())
    };
    match (runs(&at.current()), runs(root)) {
        (Some(ok), Some(now)) if ok == now => Ok(()),
        _ => Err("Review the waiting steps first.".into()),
    }
}

/// What the helper added that nobody took back, from the workspace's own log: the last line about
/// each question counts.
fn added(root: &Path) -> Vec<Added> {
    let text = std::fs::read_to_string(root.join(LOG)).unwrap_or_default();
    let mut last: Vec<(String, Value)> = Vec::new();
    for row in text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let Some(id) = row["id"].as_str().map(str::to_owned) else {
            continue;
        };
        last.retain(|(i, _)| *i != id);
        last.push((id, row));
    }
    let mut out: Vec<Added> = Vec::new();
    for (id, row) in last.iter().rev() {
        if row["did"] != "fixed" || row["by"] != "helper" {
            continue;
        }
        let Some(skill) = skill_of(id) else { continue };
        let phrases = row["phrases"].as_array().into_iter().flatten();
        let phrases = phrases.filter_map(Value::as_str).map(str::to_owned);
        match out.iter_mut().find(|a| a.skill == skill) {
            Some(a) => a.phrases.extend(phrases),
            None => out.push(Added {
                skill,
                on: row["on"].as_str().unwrap_or_default().to_owned(),
                phrases: phrases.collect(),
            }),
        }
    }
    out
}

/// The skill in `ask-misses:03-skills/<skill>/SKILL.md#<phrase>`.
fn skill_of(id: &str) -> Option<String> {
    let path = id.split_once(':').map_or(id, |(_, p)| p);
    let path = path.split_once('#').map_or(path, |(p, _)| p);
    let dir = Path::new(path).parent()?.file_name()?;
    Some(dir.to_string_lossy().into_owned())
}

// ------------------------------------------------------------------ the workspace's tool, and git

/// Runs the workspace's tool and gives its JSON, whatever its exit code.
fn tool(at: &Places, root: &Path, args: &[&str], safety: Safety) -> Result<Value, String> {
    let limit = if safety == Safety::ReadOnly { 120 } else { 600 };
    script(at, root, &[&[TOOL], args].concat(), safety, limit)
}

fn script(
    at: &Places,
    root: &Path,
    args: &[&str],
    safety: Safety,
    limit: u64,
) -> Result<Value, String> {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let r = start(at, root, python, args, (safety, Output::Json), limit, &[])?;
    if r.timed_out {
        return Err("The workspace's check took too long.".into());
    }
    r.json.ok_or_else(|| {
        let why = r.stderr.lines().rev().find(|l| !l.trim().is_empty());
        why.unwrap_or("The workspace's check gave no answer.")
            .trim()
            .to_owned()
    })
}

fn git(at: &Places, root: &Path, args: &[&str]) -> Option<String> {
    let quiet = [("GIT_TERMINAL_PROMPT", "0".into())];
    let how = (Safety::WritesOutside, Output::ExitCode);
    let r = start(at, root, "git", args, how, 120, &quiet).ok()?;
    r.passed.then(|| r.stdout.trim().to_owned())
}

/// Whether nothing here waits to be sent, so a new commit could go alone.
fn all_sent(at: &Places, root: &Path) -> bool {
    git(at, root, &["symbolic-ref", "--short", "HEAD"]).as_deref() == Some("main")
        && git(at, root, &["rev-list", "--count", "origin/main..HEAD"]).as_deref() == Some("0")
}

/// Runs `answer` or `undo`. The commit it starts from is saved first, so what it commits is sent
/// even when this service stops halfway. An older one still unsent stays: the push starts there.
fn change(
    at: &Places,
    root: &Path,
    args: &[&str],
    now: DateTime<FixedOffset>,
) -> Result<Value, String> {
    let had = unsent(at, root);
    if had.is_none() {
        let from = git(at, root, &["rev-parse", "HEAD"]).ok_or("This workspace has no commits.")?;
        set_unsent(at, root, Some(from), now)?;
    }
    let did = tool(at, root, args, Safety::WritesWorkspace)?;
    if had.is_none() && did["committed"] != true {
        set_unsent(at, root, None, now)?;
    }
    Ok(did)
}

/// Sends what the helper's tool committed, if anything still waits. The approved push takes the
/// upkeep lock itself, so it mustn't be held here. With GitHub off, it keeps waiting.
pub fn send(at: &Places, root: &Path, now: DateTime<FixedOffset>) -> Result<(), String> {
    let Some(from) = unsent(at, root).filter(|_| network(at).github) else {
        return Ok(());
    };
    let wait = |why: &str| format!("Saved here, but not on GitHub yet: {why}");
    if !can_send(at) {
        return Err(wait(OLD));
    }
    let program = at.current().join(upkeep_run::TOOL).display().to_string();
    let folder = root.display().to_string();
    let args = [
        &program, "push", "--since", &from, "--by", "synapse", "--root", &folder, "--json",
    ];
    let did = script(at, root, &args, Safety::WritesOutside, 15 * 60).map_err(|why| wait(&why))?;
    if did["ok"] != true {
        return Err(wait(did["note"].as_str().unwrap_or("it gave no reason")));
    }
    set_unsent(at, root, None, now)
}

/// Takes the workspace's own upkeep lock, so its fallback timer or a run by hand can't overlap.
fn lock(at: &Places, root: &Path) -> Result<std::fs::File, String> {
    let dir = git(at, root, &["rev-parse", "--absolute-git-dir"])
        .ok_or("This workspace isn't a git folder.")?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        // Windows won't lock a file opened only to append.
        .read(true)
        .append(true)
        .open(Path::new(&dir).join("upkeep.lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock()
        .map_err(|_| "Upkeep is already running.".to_owned())?;
    Ok(file)
}

// ------------------------------------------------------------------ the helper

/// Why there's no answer from the helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    /// It started with something it could act with, so it was stopped. Never start it again.
    Armed,
    Other(String),
}

impl From<String> for Fail {
    fn from(why: String) -> Fail {
        Fail::Other(why)
    }
}

fn args() -> [&'static str; 18] {
    [
        "-p",
        "--output-format",
        "stream-json",
        "--verbose",
        "--tools",
        "",
        "--permission-mode",
        "dontAsk",
        "--restricted",
        "--safe-mode",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--model",
        MODEL,
        "--max-budget-usd",
        BUDGET_USD,
        "--system-prompt",
        SYSTEM,
    ]
}

/// Whether Claude Code's first line says it has nothing to act with. Anything unclear is a no.
fn bare(init: &Value) -> bool {
    ["tools", "mcp_servers"]
        .iter()
        .all(|k| init[k].as_array().is_some_and(Vec::is_empty))
}

/// Sends `text` to Claude Code and gives its reply. It names its tools before it reaches the model,
/// so one that has any is stopped before it can use them.
fn ask(claude: &Path, text: &str, patience: Duration) -> Result<String, Fail> {
    let empty = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut child = Command::new(claude)
        .args(args())
        .current_dir(empty.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Claude Code didn't start: {e}"))?;
    let (tx, lines) = mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let (etx, errors) = mpsc::channel();
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.take(20_000).read_to_string(&mut s);
            let _ = etx.send(s);
        });
    }
    if let Some(mut input) = child.stdin.take() {
        let text = text.to_owned();
        std::thread::spawn(move || drop(input.write_all(text.as_bytes())));
    }
    let end = Instant::now() + patience;
    let mut checked = false;
    let got = loop {
        let left = end.saturating_duration_since(Instant::now());
        let line = match lines.recv_timeout(left) {
            Ok(l) => l,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                break Err(Fail::Other("Claude took too long.".into()));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                let said = errors.recv_timeout(Duration::from_secs(1));
                let said = said.unwrap_or_default();
                let why = said.lines().find(|l| !l.trim().is_empty());
                break Err(Fail::Other(
                    why.unwrap_or("Claude gave no answer.").trim().to_owned(),
                ));
            }
        };
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if v["type"] == "system" && v["subtype"] == "init" {
            if !bare(&v) {
                break Err(Fail::Armed);
            }
            checked = true;
        } else if v["type"] == "assistant" || v["type"] == "result" {
            if !checked {
                break Err(Fail::Armed);
            }
            if v["type"] == "result" {
                let said = v["result"].as_str().unwrap_or_default().trim();
                break if v["is_error"] == false && !said.is_empty() {
                    Ok(said.to_owned())
                } else if said.is_empty() {
                    Err(Fail::Other("Claude gave no answer.".into()))
                } else {
                    Err(Fail::Other(said.to_owned()))
                };
            }
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    got
}

/// The answers in a reply, which may come wrapped in a code block.
fn answers(reply: &str) -> Option<Value> {
    let text = reply.get(reply.find('{')?..=reply.rfind('}')?)?;
    let v: Value = serde_json::from_str(text).ok()?;
    // Only what was asked for is kept.
    v["answers"]
        .is_array()
        .then(|| json!({"answers": v["answers"]}))
}

/// Asks the open questions and gives the answers to the workspace. How many skills it added to;
/// none when the questions have to wait for earlier changes to be sent.
pub fn run(
    at: &Places,
    root: &Path,
    claude: Option<&Path>,
    now: DateTime<FixedOffset>,
) -> Result<Option<usize>, Fail> {
    refuse(at, root, claude)?;
    let Some(claude) = claude else {
        return Ok(None);
    };
    send(at, root, now)?;
    let lock = lock(at, root)?;
    if network(at).github && !all_sent(at, root) {
        return Ok(None);
    }
    let jobs = tool(at, root, &["jobs"], Safety::ReadOnly)?;
    if jobs["jobs"].as_array().is_none_or(Vec::is_empty) {
        return Ok(Some(0));
    }
    let text = serde_json::to_string_pretty(&jobs).map_err(|e| e.to_string())?;
    if text.len() > MOST {
        return Err("There are too many questions for one night."
            .to_owned()
            .into());
    }
    let reply = ask(claude, &text, PATIENCE)?;
    let given = answers(&reply).ok_or_else(|| "Claude's answer couldn't be read.".to_owned())?;
    let file: PathBuf = at.data.join("connection-answers.json");
    write_json(&file, &given)?;
    let path = file.display().to_string();
    let did = change(at, root, &["answer", &path, "--commit"], now)?;
    let fixed = did["fixed"].as_u64().unwrap_or(0) as usize;
    if fixed > 0 && did["committed"] != true {
        return Err("The new phrases weren't committed.".to_owned().into());
    }
    drop(lock);
    // Refused answers are committed too, as lines in the log.
    send(at, root, now)?;
    Ok(Some(fixed))
}

/// Takes back what the helper added to one skill, or `all`. A person asks for this, so it works
/// while a changed step still waits for approval.
pub fn undo(
    at: &Places,
    root: &Path,
    which: &str,
    now: DateTime<FixedOffset>,
) -> Result<(), String> {
    // The name goes on a command line: only one the log holds.
    if which != "all" && !added(root).iter().any(|a| a.skill == which) {
        return Err("Nothing to take back there.".into());
    }
    let lock = lock(at, root)?;
    let did = change(at, root, &["undo", which, "--commit"], now)?;
    if let Some(why) = did["why"].as_str() {
        return Err(format!("Undo didn't work: {why}"));
    }
    if did["committed"] != true {
        return Err("Undo wasn't committed.".into());
    }
    drop(lock);
    send(at, root, now)
}

#[cfg(all(test, unix))]
#[path = "upkeep_helper_tests.rs"]
mod tests;
