//! Import E (Stage 3 item 5): the deep scan, one agent pass per packet.
//!
//! - **The agent** is Claude Code run headless (D102): `claude -p` with only Read, Grep and Glob,
//!   in restricted mode (no settings files, no hooks, file tools confined to its folders), no MCP
//!   servers, no saved session. Its working folder is an empty one of its own; the snapshot is
//!   added with `--add-dir`, so the snapshot's own `CLAUDE.md` is never loaded as instructions.
//!   It answers in a JSON Schema the CLI enforces.
//! - **Each pass** gets the [protocol](../../../docs/stage-3/scan-protocol-v2.md), its packet's files
//!   and the rule findings about them, and has a budget in dollars and in time. A pass that stops
//!   at either is incomplete, and its ledger says so.
//! - **Assembly** checks every ledger against its packet, normalizes and validates the findings
//!   against `finding.schema.json`, merges duplicates, and records the rule findings an agent
//!   disproved as retractions. **Synthesis** groups the areas into a domain map and lists the
//!   findings that span packets and the decisions a person must make.
//! - **The sanitize gate:** raw findings stay in the scan's folder, which may not be inside a git
//!   work tree. The only text meant to leave the machine, the summary, is written only when it
//!   passes the deny list.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::prepass::Packet;

/// The protocol every pass is given.
pub const PROTOCOL: &str = include_str!("../../../docs/stage-3/scan-protocol-v2.md");

/// The expected cost, from scan v1: about 8.4 million agent tokens per 1,000 files.
pub const TOKENS_PER_FILE: u64 = 8_400;
/// And what any pass costs before it reads a file: the agent's own prompt and the protocol.
pub const TOKENS_PER_PASS: u64 = 30_000;

/// The tools a pass has, and the only ones.
pub const TOOLS: &str = "Read,Grep,Glob";

const SEVERITY: [&str; 5] = ["critical", "high", "medium", "low", "info"];
const CONFIDENCE: [&str; 3] = ["high", "medium", "low"];
const FIX_KINDS: [&str; 8] = [
    "mechanical",
    "edit",
    "merge",
    "split",
    "retire",
    "new-trigger",
    "move",
    "decide",
];
/// Fix kinds passes used in v1, mapped to the schema's names. Anything else becomes `decide`.
const FIX_KIND_SYNONYMS: [(&str, &str); 12] = [
    ("add", "edit"),
    ("retier", "edit"),
    ("rename", "edit"),
    ("reroute", "edit"),
    ("create", "edit"),
    ("decision", "decide"),
    ("archive", "retire"),
    ("delete", "retire"),
    ("remove", "retire"),
    ("relocate", "move"),
    ("trigger", "new-trigger"),
    ("trigger-add", "new-trigger"),
];

fn categories() -> Vec<String> {
    let schema: Value =
        serde_json::from_str(include_str!("../../../schemas/v1/finding.schema.json"))
            .unwrap_or_default();
    schema["properties"]["category"]["enum"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// A rule check's finding, with the id passes use to retract it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleFinding {
    pub id: String,
    pub check: String,
    pub severity: String,
    pub category: String,
    pub nodes: Vec<String>,
    /// Files covered; more than `nodes` when the issue is grouped.
    pub count: usize,
    pub summary: String,
    pub fix: String,
    pub fix_kind: String,
}

/// The rule checks' issues, numbered `c0001`… in the pre-pass's order.
pub fn rule_findings(issues: &[sy_check::Issue]) -> Vec<RuleFinding> {
    issues
        .iter()
        .enumerate()
        .map(|(i, x)| RuleFinding {
            id: format!("c{:04}", i + 1),
            check: x.check.clone(),
            severity: serde_json::to_value(x.severity)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_else(|| "info".to_owned()),
            category: x.category.clone(),
            nodes: x.nodes.clone(),
            count: x.count,
            summary: x.summary.clone(),
            fix: x.fix.clone(),
            fix_kind: x.fix_kind.clone(),
        })
        .collect()
}

/// A rule finding's number: `c0012` is 12.
fn rule_number(id: &str) -> usize {
    id.trim_start_matches('c').parse().unwrap_or(0)
}

/// A rule finding in `finding.schema.json`'s shape. Its id keeps the rule's number: `c0012` in
/// scan `s1` is `f-s1-0012`.
pub fn deterministic(scan: &str, r: &RuleFinding) -> Value {
    json!({
        "id": format!("f-{scan}-{:04}", rule_number(&r.id)),
        "scan": scan,
        "category": r.category,
        "severity": r.severity,
        "confidence": "high",
        "nodes": r.nodes,
        "summary": format!("{} ({})", r.summary, r.check),
        "proposed_fix": r.fix,
        "fix_kind": r.fix_kind,
        "source": "deterministic",
    })
}

/// One pass to run: a packet and the rule findings about its files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassJob {
    pub scan: String,
    pub packet: Packet,
    /// Rule findings naming a file in the packet. Grouped ones (a migration pending everywhere)
    /// are left out: they're mechanical and global.
    pub rules: Vec<RuleFinding>,
}

impl PassJob {
    pub fn id(&self) -> &str {
        &self.packet.id
    }

    pub fn skill_packet(&self) -> bool {
        self.packet.family == "skills"
    }
}

/// One job per packet.
pub fn jobs(scan: &str, packets: &[Packet], rules: &[RuleFinding]) -> Vec<PassJob> {
    packets
        .iter()
        .map(|p| {
            let files: BTreeSet<&str> = p.files.iter().map(String::as_str).collect();
            PassJob {
                scan: scan.to_owned(),
                packet: p.clone(),
                rules: rules
                    .iter()
                    .filter(|r| {
                        r.count <= r.nodes.len()
                            && r.nodes.iter().any(|n| files.contains(n.as_str()))
                    })
                    .cloned()
                    .collect(),
            }
        })
        .collect()
}

/// What a scan is expected to cost, shown before it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Estimate {
    pub passes: usize,
    pub files: usize,
    pub tokens: u64,
}

pub fn estimate(jobs: &[PassJob]) -> Estimate {
    let files: usize = jobs.iter().map(|j| j.packet.files.len()).sum();
    Estimate {
        passes: jobs.len(),
        files,
        tokens: files as u64 * TOKENS_PER_FILE + jobs.len() as u64 * TOKENS_PER_PASS,
    }
}

/// The prompt for one pass: the protocol, then the packet.
pub fn prompt(job: &PassJob, snapshot: &Path) -> String {
    let mut s = String::with_capacity(PROTOCOL.len() + 64 * job.packet.files.len());
    s.push_str(PROTOCOL);
    s.push_str("\n---\n\n## This pass\n\n");
    s.push_str(&format!("- **Pass:** `{}`\n", job.id()));
    s.push_str(&format!(
        "- **Packet:** {} ({} files)\n",
        job.packet.label,
        job.packet.files.len()
    ));
    s.push_str(if job.skill_packet() {
        "- **A skill packet:** `areas` is required.\n"
    } else {
        "- **Not a skill packet:** `areas` is null.\n"
    });
    s.push_str(&format!(
        "- **The snapshot** is the folder `{}`. Read files by their full path there; give paths relative to it.\n\n",
        snapshot.display()
    ));
    s.push_str("### Files\n\n");
    for f in &job.packet.files {
        s.push_str(&format!("- `{f}`\n"));
    }
    s.push_str("\n### Rule findings for these files\n\n");
    if job.rules.is_empty() {
        s.push_str("None.\n");
    }
    for r in &job.rules {
        s.push_str(&format!(
            "- `{}` {} `{}`, {}: {}\n",
            r.id,
            r.severity,
            r.check,
            r.nodes
                .iter()
                .map(|n| format!("`{n}`"))
                .collect::<Vec<_>>()
                .join(", "),
            r.summary
        ));
    }
    s.push_str("\nAnswer with the JSON object only.\n");
    s
}

/// The pass answer's JSON Schema, which the agent's CLI enforces.
pub fn answer_schema() -> Value {
    let strings = json!({"type": "array", "items": {"type": "string"}});
    json!({
        "type": "object",
        "required": ["pass", "ledger", "findings"],
        "properties": {
            "pass": {"type": "string"},
            "ledger": {"type": "array", "items": {
                "type": "object",
                "required": ["path", "status"],
                "properties": {
                    "path": {"type": "string"},
                    "status": {"enum": ["read", "inventory-only", "skipped"]},
                    "reason": {"type": "string"},
                    "findings": {"type": "integer", "minimum": 0}
                }
            }},
            "findings": {"type": "array", "items": {
                "type": "object",
                "required": ["category", "severity", "confidence", "nodes", "summary", "proposed_fix", "fix_kind"],
                "properties": {
                    "category": {"enum": categories()},
                    "severity": {"enum": SEVERITY},
                    "confidence": {"enum": CONFIDENCE},
                    "nodes": strings,
                    "evidence": {"type": "array", "items": {
                        "type": "object",
                        "required": ["path", "quote"],
                        "properties": {
                            "path": {"type": "string"},
                            "line": {"type": "integer", "minimum": 1},
                            "quote": {"type": "string", "maxLength": 300}
                        }
                    }},
                    "summary": {"type": "string"},
                    "proposed_fix": {"type": "string"},
                    "fix_kind": {"enum": FIX_KINDS},
                    "domain": {"type": "string"}
                }
            }},
            "retractions": {"type": "array", "items": {
                "type": "object",
                "required": ["id", "reason"],
                "properties": {"id": {"type": "string"}, "reason": {"type": "string"}}
            }},
            "areas": {"type": ["object", "null"]},
            "notes": {"type": ["string", "null"]}
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub path: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub findings: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Retraction {
    pub id: String,
    pub reason: String,
}

/// What a pass answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassAnswer {
    pub pass: String,
    pub ledger: Vec<LedgerEntry>,
    pub findings: Vec<Value>,
    #[serde(default)]
    pub retractions: Vec<Retraction>,
    #[serde(default)]
    pub areas: Option<Value>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// What one agent process gave back.
#[derive(Debug, Clone, Default)]
pub struct AgentRun {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub millis: u64,
}

/// Who runs a pass. [`ClaudeCode`] in use; tests script their own.
pub trait Agent: Sync {
    fn run(&self, prompt: &str, workdir: &Path) -> AgentRun;
}

/// Claude Code, headless, with read tools only (D102).
#[derive(Debug, Clone)]
pub struct ClaudeCode {
    pub program: PathBuf,
    pub snapshot: PathBuf,
    pub model: Option<String>,
    /// Each pass stops at this many dollars of model use.
    pub budget_usd: Option<f64>,
    /// And at this much time.
    pub timeout: Duration,
}

impl ClaudeCode {
    pub fn new(snapshot: &Path) -> Self {
        ClaudeCode {
            program: PathBuf::from("claude"),
            snapshot: snapshot.to_path_buf(),
            model: None,
            budget_usd: Some(10.0),
            timeout: Duration::from_secs(30 * 60),
        }
    }

    /// The command line. The prompt goes on standard input.
    pub fn args(&self) -> Vec<String> {
        let mut a: Vec<String> = [
            "-p",
            "--output-format",
            "json",
            "--tools",
            TOOLS,
            "--allowedTools",
            TOOLS,
            "--permission-mode",
            "dontAsk",
            "--restricted",
            "--strict-mcp-config",
            "--no-session-persistence",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        a.push("--add-dir".to_owned());
        a.push(self.snapshot.to_string_lossy().into_owned());
        a.push("--json-schema".to_owned());
        a.push(answer_schema().to_string());
        if let Some(m) = &self.model {
            a.push("--model".to_owned());
            a.push(m.clone());
        }
        if let Some(b) = self.budget_usd {
            a.push("--max-budget-usd".to_owned());
            a.push(format!("{b}"));
        }
        a
    }
}

/// Where Claude Code is: on the `PATH`, or in its installer's usual places (a login item's `PATH`
/// is short, so the service looks there too).
pub fn find_claude() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["claude.exe", "claude.cmd"]
    } else {
        &["claude"]
    };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".claude/local"));
    }
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    dirs.iter()
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .find(|p| p.is_file())
}

impl Agent for ClaudeCode {
    fn run(&self, prompt: &str, workdir: &Path) -> AgentRun {
        run_process(&self.program, &self.args(), prompt, workdir, self.timeout)
    }
}

/// How long the output is waited for once the program has ended. A program can leave a child
/// behind that still holds its output open (a server it started, a stuck helper); without a
/// bound, reading to the end would wait for that child forever, past `timeout`.
pub const OUTPUT_GRACE: Duration = Duration::from_secs(2);

/// Runs a program with `input` on standard input, stopping it at `timeout`.
///
/// On Linux and macOS the program runs in its own process group, and anything of that group
/// still holding its output after it ends (or when it times out) is stopped too, so a run never
/// outlasts `timeout` by more than [`OUTPUT_GRACE`]. Output read up to then is kept.
pub fn run_process(
    program: &Path,
    args: &[String],
    input: &str,
    workdir: &Path,
    timeout: Duration,
) -> AgentRun {
    let start = Instant::now();
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(workdir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return AgentRun {
                stderr: format!("couldn't start {}: {e}", program.display()),
                ..AgentRun::default()
            };
        }
    };
    let mut stdin = child.stdin.take();
    let input = input.to_owned();
    // Never joined: a program that never reads its input would hold this thread, not the run.
    std::thread::spawn(move || {
        if let Some(s) = stdin.as_mut() {
            let _ = s.write_all(input.as_bytes());
        }
        drop(stdin);
    });
    let out = collect(child.stdout.take());
    let err = collect(child.stderr.take());
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() >= timeout => {
                timed_out = true;
                stop_group(&mut child);
                break child.wait().ok();
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => break None,
        }
    };
    let deadline = Instant::now() + OUTPUT_GRACE;
    let finished = out.wait_until(deadline) & err.wait_until(deadline);
    if !finished {
        // Something the program started still holds its output: stop it, and keep what was read.
        stop_group(&mut child);
        let again = Instant::now() + Duration::from_millis(500);
        out.wait_until(again);
        err.wait_until(again);
    }
    AgentRun {
        stdout: out.text(),
        stderr: err.text(),
        exit_code: status.and_then(|s| s.code()),
        timed_out,
        millis: start.elapsed().as_millis() as u64,
    }
}

/// One output stream, read on its own thread into a buffer the caller can take at any time.
struct Collected {
    buf: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    done: std::sync::mpsc::Receiver<()>,
    finished: std::cell::Cell<bool>,
}

impl Collected {
    /// Waits until the stream ends or `deadline`; whether it ended.
    fn wait_until(&self, deadline: Instant) -> bool {
        if !self.finished.get() {
            let left = deadline.saturating_duration_since(Instant::now());
            let ended = !matches!(
                self.done.recv_timeout(left),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            );
            self.finished.set(ended);
        }
        self.finished.get()
    }

    fn text(&self) -> String {
        let b = self.buf.lock().map(|b| b.clone()).unwrap_or_default();
        String::from_utf8_lossy(&b).into_owned()
    }
}

fn collect(stream: Option<impl Read + Send + 'static>) -> Collected {
    let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let (tx, done) = std::sync::mpsc::channel();
    let sink = std::sync::Arc::clone(&buf);
    std::thread::spawn(move || {
        if let Some(mut s) = stream {
            let mut chunk = [0u8; 8192];
            loop {
                match s.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Ok(mut b) = sink.lock() {
                            b.extend_from_slice(&chunk[..n]);
                        }
                    }
                }
            }
        }
        let _ = tx.send(());
    });
    Collected {
        buf,
        done,
        finished: std::cell::Cell::new(false),
    }
}

/// Stops the program and, on Linux and macOS, everything in its process group.
fn stop_group(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        // The group's ID is the program's own (process_group(0)); `kill -KILL -- -<id>` reaches
        // every process in it, including children that outlived the program.
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

/// What Claude Code's JSON result says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub answer: Option<PassAnswer>,
    /// `success`, or why it stopped (`error_max_budget_usd`, `error_max_turns`…).
    pub subtype: String,
    pub cost_usd: Option<f64>,
    pub tokens: Option<u64>,
    /// Why there's no answer, when there isn't.
    pub problem: Option<String>,
    /// It stopped at a limit (its budget or turns), not on an error.
    pub stopped: bool,
    /// Tool uses the CLI refused, by tool name: what an agent tried beyond its limits.
    pub denied: Vec<String>,
}

/// The answer inside text: the whole text as JSON, or its last fenced `json` block.
fn answer_in(text: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str::<Value>(text.trim())
        && v.is_object()
    {
        return Some(v);
    }
    let start = text.rfind("```json")? + "```json".len();
    let end = text[start..].find("```")? + start;
    serde_json::from_str(&text[start..end]).ok()
}

/// Reads Claude Code's `--output-format json` result.
pub fn parse_claude(stdout: &str) -> Report {
    let Some(result) = stdout
        .lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .find(|v| v.get("type").and_then(Value::as_str) == Some("result"))
        .or_else(|| {
            serde_json::from_str::<Value>(stdout.trim())
                .ok()
                .filter(|v| v.get("type").is_some())
        })
    else {
        return Report {
            problem: Some("no result from the agent".to_owned()),
            ..Report::default()
        };
    };
    let usage = result.get("usage");
    let tokens = usage.map(|u| {
        [
            "input_tokens",
            "cache_creation_input_tokens",
            "cache_read_input_tokens",
            "output_tokens",
        ]
        .iter()
        .filter_map(|k| u.get(*k).and_then(Value::as_u64))
        .sum()
    });
    let text = |k: &str| {
        result
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let subtype = text("subtype");
    let terminal = text("terminal_reason");
    let mut r = Report {
        subtype: if subtype.is_empty() {
            "unknown".to_owned()
        } else {
            subtype.clone()
        },
        cost_usd: result.get("total_cost_usd").and_then(Value::as_f64),
        tokens,
        stopped: subtype.starts_with("error_max")
            || terminal.contains("budget")
            || terminal.contains("max_turns"),
        denied: result
            .get("permission_denials")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|d| {
                        d.get("tool_name")
                            .and_then(Value::as_str)
                            .unwrap_or("?")
                            .to_owned()
                    })
                    .collect()
            })
            .unwrap_or_default(),
        ..Report::default()
    };
    if result.get("is_error").and_then(Value::as_bool) == Some(true) && !r.stopped {
        let why = if terminal.is_empty() {
            r.subtype.clone()
        } else {
            terminal
        };
        r.problem = Some(format!(
            "the agent failed ({why}): {}",
            text("result").chars().take(200).collect::<String>()
        ));
        return r;
    }
    let raw = result
        .get("structured_output")
        .filter(|v| v.is_object())
        .cloned()
        .or_else(|| {
            result
                .get("result")
                .and_then(Value::as_str)
                .and_then(answer_in)
        });
    match raw.map(serde_json::from_value::<PassAnswer>) {
        Some(Ok(a)) => r.answer = Some(a),
        Some(Err(e)) => r.problem = Some(format!("the answer isn't in the pass shape: {e}")),
        None if r.subtype == "success" => {
            r.problem = Some("the agent answered without the JSON object".to_owned())
        }
        None => r.problem = Some(format!("the agent stopped: {}", r.subtype)),
    }
    r
}

/// How a pass's ledger covers its packet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage {
    pub assigned: usize,
    pub covered: usize,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    pub duplicates: Vec<String>,
    pub by_status: BTreeMap<String, usize>,
    /// Every file in the ledger exactly once.
    pub complete: bool,
}

pub fn coverage(packet: &Packet, ledger: &[LedgerEntry]) -> Coverage {
    let want: BTreeSet<&str> = packet.files.iter().map(String::as_str).collect();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for e in ledger {
        *seen.entry(e.path.as_str()).or_default() += 1;
    }
    let missing: Vec<String> = packet
        .files
        .iter()
        .filter(|f| !seen.contains_key(f.as_str()))
        .cloned()
        .collect();
    let mut by_status = BTreeMap::new();
    for e in ledger.iter().filter(|e| want.contains(e.path.as_str())) {
        *by_status.entry(e.status.clone()).or_default() += 1;
    }
    let duplicates: Vec<String> = seen
        .iter()
        .filter(|(_, n)| **n > 1)
        .map(|(p, _)| (*p).to_owned())
        .collect();
    Coverage {
        assigned: want.len(),
        covered: want.len() - missing.len(),
        complete: missing.is_empty() && duplicates.is_empty(),
        extra: seen
            .keys()
            .filter(|p| !want.contains(**p))
            .map(|p| (*p).to_owned())
            .collect(),
        duplicates,
        missing,
        by_status,
    }
}

/// One pass's outcome, kept in the scan's folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassResult {
    pub pass: String,
    /// `complete` (an answer whose ledger covers its packet), `incomplete` (an answer that
    /// doesn't, or a pass stopped at its budget or time), `failed` (no usable answer) or `not-run`
    /// (the scan reached its budget first).
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub answer: Option<PassAnswer>,
    pub coverage: Coverage,
    pub cost_usd: Option<f64>,
    pub tokens: Option<u64>,
    pub millis: u64,
    pub timed_out: bool,
    pub exit_code: Option<i32>,
    /// The end of the agent's error output, for the details.
    pub stderr_tail: String,
    /// Tool uses the agent's CLI refused (U1's evidence that limits held).
    #[serde(default)]
    pub denied: Vec<String>,
}

fn tail(s: &str, n: usize) -> String {
    let start = s.len().saturating_sub(n);
    let start = (start..=s.len())
        .find(|i| s.is_char_boundary(*i))
        .unwrap_or(s.len());
    s[start..].to_owned()
}

/// A pass judged from what its agent gave back.
pub fn judge(job: &PassJob, run: &AgentRun) -> PassResult {
    let report = parse_claude(&run.stdout);
    let mut answer = report.answer;
    let mut reason = report.problem.clone();
    if let Some(a) = answer.as_mut()
        && a.pass != job.id()
    {
        reason = Some(format!("answered as {}; recorded as {}", a.pass, job.id()));
        a.pass = job.id().to_owned();
    }
    let cov = coverage(&job.packet, answer.as_ref().map_or(&[][..], |a| &a.ledger));
    let stopped = run.timed_out || report.stopped;
    let state = match (&answer, stopped, cov.complete) {
        (None, false, _) => "failed",
        (None, true, _) | (Some(_), true, _) | (Some(_), false, false) => "incomplete",
        (Some(_), false, true) => "complete",
    };
    if run.timed_out {
        reason = Some("stopped at its time limit".to_owned());
    } else if stopped && reason.is_none() {
        reason = Some(format!("stopped: {}", report.subtype));
    } else if state == "incomplete" && reason.is_none() {
        reason = Some(format!(
            "the ledger covers {} of {} files",
            cov.covered, cov.assigned
        ));
    }
    if state == "failed" && reason.is_none() {
        reason = Some(format!("exit {:?}", run.exit_code));
    }
    PassResult {
        pass: job.id().to_owned(),
        state: state.to_owned(),
        reason,
        answer,
        coverage: cov,
        cost_usd: report.cost_usd,
        tokens: report.tokens,
        millis: run.millis,
        timed_out: run.timed_out,
        exit_code: run.exit_code,
        stderr_tail: tail(&run.stderr, 4096),
        denied: report.denied,
    }
}

/// Runs the passes, `parallel` at a time, each in its own empty folder under `work`. Once the
/// passes so far have cost `total_usd`, the rest don't start. `done` hears each pass as it ends.
pub fn run_passes(
    jobs: &[PassJob],
    snapshot: &Path,
    agent: &dyn Agent,
    work: &Path,
    parallel: usize,
    total_usd: Option<f64>,
    done: &(dyn Fn(&PassResult) + Sync),
) -> Vec<PassResult> {
    let next = AtomicUsize::new(0);
    let spent = Mutex::new(0.0_f64);
    let results: Mutex<Vec<Option<PassResult>>> = Mutex::new(vec![None; jobs.len()]);
    std::thread::scope(|s| {
        for _ in 0..parallel.max(1).min(jobs.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(job) = jobs.get(i) else { break };
                    let over = total_usd.is_some_and(|t| *spent.lock().expect("spent") >= t);
                    let result = if over {
                        PassResult {
                            pass: job.id().to_owned(),
                            state: "not-run".to_owned(),
                            reason: Some("the scan reached its budget".to_owned()),
                            answer: None,
                            coverage: coverage(&job.packet, &[]),
                            cost_usd: None,
                            tokens: None,
                            millis: 0,
                            timed_out: false,
                            exit_code: None,
                            stderr_tail: String::new(),
                            denied: Vec::new(),
                        }
                    } else {
                        let dir = work.join(job.id());
                        let run = match std::fs::create_dir_all(&dir) {
                            Ok(()) => agent.run(&prompt(job, snapshot), &dir),
                            Err(e) => AgentRun {
                                stderr: format!("{}: {e}", dir.display()),
                                ..AgentRun::default()
                            },
                        };
                        let r = judge(job, &run);
                        *spent.lock().expect("spent") += r.cost_usd.unwrap_or(0.0);
                        r
                    };
                    done(&result);
                    results.lock().expect("results")[i] = Some(result);
                }
            });
        }
    });
    results
        .into_inner()
        .expect("results")
        .into_iter()
        .flatten()
        .collect()
}

/// The domain and area map, and what a person must decide.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Synthesis {
    pub domains: BTreeMap<String, DomainMap>,
    /// Agent findings whose files sit in more than one packet: issues between areas.
    pub spans_packets: Vec<String>,
    /// Findings a person must decide (`fix_kind: decide`).
    pub decisions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DomainMap {
    pub areas: Vec<Value>,
    pub unassigned: Vec<String>,
    pub merges: Vec<String>,
    pub passes: Vec<String>,
}

/// Counts and problems from one assembly.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub scan: String,
    pub passes: usize,
    pub passes_complete: Vec<String>,
    pub passes_incomplete: Vec<String>,
    pub assigned: usize,
    pub covered: usize,
    pub findings: usize,
    pub retracted: usize,
    pub agent_findings_raw: usize,
    pub agent_findings_merged: usize,
    pub by_source: BTreeMap<String, usize>,
    pub by_severity: BTreeMap<String, usize>,
    pub by_category: BTreeMap<String, usize>,
    pub cost_usd: f64,
    pub tokens: u64,
    pub problems: Vec<String>,
    pub problem_count: usize,
}

impl Summary {
    /// Every pass complete and nothing failed validation.
    pub fn ok(&self) -> bool {
        self.passes_incomplete.is_empty() && self.problem_count == 0
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Assembled {
    pub summary: Summary,
    pub findings: Vec<Value>,
    pub retracted: Vec<Value>,
    pub ledger: Vec<Value>,
    pub coverage: BTreeMap<String, Coverage>,
    pub synthesis: Synthesis,
}

fn severity_rank(s: Option<&str>) -> usize {
    SEVERITY
        .iter()
        .position(|x| Some(*x) == s)
        .map_or(0, |i| SEVERITY.len() - i)
}

fn trimmed(v: &Value, max: usize) -> String {
    let s = v.as_str().map_or_else(
        || {
            if v.is_null() {
                String::new()
            } else {
                v.to_string()
            }
        },
        str::to_owned,
    );
    s.chars().take(max).collect()
}

/// A pass's finding in the schema's terms: unknown categories become `other` (named in the
/// summary), fix kinds are mapped, long fields trimmed, bad line numbers dropped.
fn normalize(mut f: Value, cats: &[String]) -> Value {
    let Some(o) = f.as_object_mut() else { return f };
    for k in ["id", "scan", "source", "pass"] {
        o.remove(k);
    }
    let cat = o
        .get("category")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if !cats.contains(&cat) {
        let summary = trimmed(o.get("summary").unwrap_or(&Value::Null), 400);
        o.insert("summary".into(), json!(format!("[{cat}] {summary}")));
        o.insert("category".into(), json!("other"));
    }
    let fk = o
        .get("fix_kind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let fk = FIX_KIND_SYNONYMS
        .iter()
        .find(|(k, _)| *k == fk)
        .map_or(fk.as_str(), |(_, v)| v)
        .to_owned();
    o.insert(
        "fix_kind".into(),
        json!(if FIX_KINDS.contains(&fk.as_str()) {
            fk
        } else {
            "decide".to_owned()
        }),
    );
    let summary = trimmed(o.get("summary").unwrap_or(&Value::Null), 400);
    o.insert("summary".into(), json!(summary));
    let fix = trimmed(o.get("proposed_fix").unwrap_or(&Value::Null), 600);
    o.insert("proposed_fix".into(), json!(fix));
    if let Some(ev) = o.get_mut("evidence").and_then(Value::as_array_mut) {
        for e in ev.iter_mut() {
            if let Some(eo) = e.as_object_mut() {
                let q = trimmed(eo.get("quote").unwrap_or(&Value::Null), 300);
                eo.insert("quote".into(), json!(q));
                if !eo
                    .get("line")
                    .and_then(Value::as_u64)
                    .is_some_and(|l| l >= 1)
                {
                    eo.remove("line");
                }
                eo.retain(|k, _| matches!(k.as_str(), "path" | "line" | "quote"));
            }
        }
    }
    f
}

fn nodes_key(f: &Value) -> Vec<String> {
    let mut n: Vec<String> = f["nodes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    n.sort();
    n
}

/// Assembles a scan: coverage, findings, retractions, the ledger and the synthesis.
pub fn assemble(
    scan: &str,
    jobs: &[PassJob],
    results: &[PassResult],
    rules: &[RuleFinding],
) -> Result<Assembled, String> {
    let schemas = sy_model::schema::Schemas::load()?;
    let cats = categories();
    let by_pass: BTreeMap<&str, &PassResult> =
        results.iter().map(|r| (r.pass.as_str(), r)).collect();
    let mut a = Assembled::default();
    let mut problems = Vec::new();

    // Retractions first: a rule finding a pass disproved leaves the findings.
    let mut retracted: BTreeMap<String, (String, String)> = BTreeMap::new();
    for r in results {
        for x in r.answer.iter().flat_map(|a| &a.retractions) {
            if rules.iter().any(|f| f.id == x.id) {
                retracted
                    .entry(x.id.clone())
                    .or_insert((x.reason.clone(), r.pass.clone()));
            } else {
                problems.push(format!(
                    "{} retracted {}, which isn't a rule finding",
                    r.pass, x.id
                ));
            }
        }
    }
    for f in rules {
        let mut d = deterministic(scan, f);
        if let Some((reason, pass)) = retracted.get(&f.id) {
            d["retraction"] = json!({"reason": reason, "pass": pass});
            a.retracted.push(d);
        } else {
            if let Err(e) = schemas.validate("finding", &d) {
                problems.push(format!("{}: {}", f.id, e.join("; ")));
            }
            a.findings.push(d);
        }
    }

    // Ledgers and agent findings, pass by pass.
    let file_packet: BTreeMap<&str, &str> = jobs
        .iter()
        .flat_map(|j| j.packet.files.iter().map(move |f| (f.as_str(), j.id())))
        .collect();
    let mut agent: Vec<(Value, String)> = Vec::new();
    for job in jobs {
        let id = job.id();
        let Some(r) = by_pass.get(id) else {
            a.coverage.insert(id.to_owned(), coverage(&job.packet, &[]));
            a.summary.passes_incomplete.push(id.to_owned());
            continue;
        };
        a.summary.cost_usd += r.cost_usd.unwrap_or(0.0);
        a.summary.tokens += r.tokens.unwrap_or(0);
        a.coverage.insert(id.to_owned(), r.coverage.clone());
        if r.state == "complete" {
            a.summary.passes_complete.push(id.to_owned());
        } else {
            a.summary.passes_incomplete.push(id.to_owned());
        }
        let ledger = r.answer.as_ref().map_or(&[][..], |x| &x.ledger);
        let listed: BTreeSet<&str> = ledger.iter().map(|e| e.path.as_str()).collect();
        for e in ledger {
            let mut v = json!({"path": e.path, "pass": id, "status": e.status});
            if let Some(why) = &e.reason {
                v["reason"] = json!(why);
            }
            if let Some(n) = e.findings {
                v["findings"] = json!(n);
            }
            if let Err(err) = schemas.validate("ledger-entry", &v) {
                problems.push(format!("{id} ledger {}: {}", e.path, err.join("; ")));
            }
            a.ledger.push(v);
        }
        // The files a stopped or failed pass never listed, so the ledger still covers them.
        let why = format!("not reached: {}", r.reason.as_deref().unwrap_or(&r.state));
        for f in job
            .packet
            .files
            .iter()
            .filter(|f| !listed.contains(f.as_str()))
        {
            a.ledger
                .push(json!({"path": f, "pass": id, "status": "skipped", "reason": why}));
        }
        for f in r.answer.iter().flat_map(|x| &x.findings) {
            agent.push((normalize(f.clone(), &cats), id.to_owned()));
        }
        if let Some(areas) = r
            .answer
            .as_ref()
            .and_then(|x| x.areas.as_ref())
            .filter(|v| v.is_object())
        {
            let domain = areas["domain"].as_str().unwrap_or("unnamed").to_owned();
            let d = a.synthesis.domains.entry(domain).or_default();
            d.passes.push(id.to_owned());
            d.areas
                .extend(areas["areas"].as_array().cloned().unwrap_or_default());
            let strs = |k: &str| -> Vec<String> {
                areas[k]
                    .as_array()
                    .map(|x| x.iter().map(|v| trimmed(v, 400)).collect())
                    .unwrap_or_default()
            };
            d.unassigned.extend(strs("unassigned"));
            d.merges.extend(strs("merges"));
        }
    }
    a.summary.agent_findings_raw = agent.len();

    // Duplicates merge: the same category and files; the more severe keeps its place.
    let mut merged: Vec<(Value, String)> = Vec::new();
    let mut at: BTreeMap<(String, Vec<String>), usize> = BTreeMap::new();
    for (f, pass) in agent {
        let key = (
            f["category"].as_str().unwrap_or("").to_owned(),
            nodes_key(&f),
        );
        match at.get(&key) {
            Some(&i) => {
                let old = &mut merged[i];
                let mut evidence = f["evidence"].as_array().cloned().unwrap_or_default();
                let old_ev = old.0["evidence"].as_array().cloned().unwrap_or_default();
                if severity_rank(f["severity"].as_str()) > severity_rank(old.0["severity"].as_str())
                {
                    evidence.extend(old_ev);
                    *old = (f, pass);
                } else {
                    let mut ev = old_ev;
                    ev.extend(evidence);
                    evidence = ev;
                }
                old.0["evidence"] = json!(evidence);
            }
            None => {
                at.insert(key, merged.len());
                merged.push((f, pass));
            }
        }
    }
    a.summary.agent_findings_merged = merged.len();
    // Agent findings are numbered after the rule findings.
    let first = rules.iter().map(|r| rule_number(&r.id)).max().unwrap_or(0) + 1;
    for (n, (mut f, pass)) in merged.into_iter().enumerate() {
        if let Some(ev) = f.get_mut("evidence").and_then(Value::as_array_mut) {
            ev.truncate(6);
        }
        let id = format!("f-{scan}-{:04}", first + n);
        let o = f.as_object_mut().expect("normalized findings are objects");
        o.insert("id".into(), json!(id));
        o.insert("scan".into(), json!(scan));
        o.insert("source".into(), json!("agent"));
        o.insert("pass".into(), json!(pass));
        if let Err(e) = schemas.validate("finding", &f) {
            problems.push(format!("{id} ({pass}): {}", e.join("; ")));
        }
        a.findings.push(f);
    }

    // Synthesis: agents' findings between packets, and decisions.
    for f in &a.findings {
        let id = f["id"].as_str().unwrap_or_default().to_owned();
        let packets: BTreeSet<&str> = nodes_key(f)
            .iter()
            .filter_map(|n| file_packet.get(n.as_str()).copied())
            .collect();
        if packets.len() > 1 && f["source"] == "agent" {
            a.synthesis.spans_packets.push(id.clone());
        }
        if f["fix_kind"] == "decide" {
            a.synthesis.decisions.push(id);
        }
    }

    let s = &mut a.summary;
    s.scan = scan.to_owned();
    s.passes = jobs.len();
    s.assigned = a.coverage.values().map(|c| c.assigned).sum();
    s.covered = a.coverage.values().map(|c| c.covered).sum();
    s.findings = a.findings.len();
    s.retracted = a.retracted.len();
    for f in &a.findings {
        let bump = |m: &mut BTreeMap<String, usize>, k: &str| {
            *m.entry(f[k].as_str().unwrap_or("?").to_owned())
                .or_default() += 1
        };
        bump(&mut s.by_source, "source");
        bump(&mut s.by_severity, "severity");
        bump(&mut s.by_category, "category");
    }
    s.problem_count = problems.len();
    problems.truncate(40);
    s.problems = problems;
    Ok(a)
}

/// Where the deny list lives: the app's data folder, never a workspace or git.
pub fn deny_path() -> Option<PathBuf> {
    Some(
        directories::ProjectDirs::from("design", "snds", "sy")?
            .data_local_dir()
            .join("deny-terms.txt"),
    )
}

/// A scan id from a folder name: lowercase letters, digits and hyphens, as finding ids need.
pub fn scan_id(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s.trim_matches('-').to_owned();
    if s.is_empty() { "scan".to_owned() } else { s }
}

/// The deny list: terms that may not leave the machine, one per line (`#` starts a comment).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deny {
    terms: Vec<String>,
}

impl Deny {
    pub fn parse(text: &str) -> Deny {
        Deny {
            terms: text
                .lines()
                .map(|l| l.split('#').next().unwrap_or("").trim().to_lowercase())
                .filter(|l| !l.is_empty())
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// The terms `text` contains, ignoring case, as whole words.
    pub fn hits(&self, text: &str) -> Vec<String> {
        let lower = text.to_lowercase();
        let word = |c: char| c.is_alphanumeric();
        self.terms
            .iter()
            .filter(|t| {
                lower.match_indices(t.as_str()).any(|(i, _)| {
                    !lower[..i].chars().next_back().is_some_and(word)
                        && !lower[i + t.len()..].chars().next().is_some_and(word)
                })
            })
            .cloned()
            .collect()
    }
}

/// The summary meant to leave the machine: counts, the domain map and the most severe findings,
/// without quotes or file contents.
pub fn summary_markdown(a: &Assembled) -> String {
    let s = &a.summary;
    let mut out = format!(
        "# Scan {}\n\n- **Coverage:** {} of {} files, {} of {} passes complete\n- **Findings:** {} ({} merged from {} agent findings, {} rule findings retracted)\n",
        s.scan,
        s.covered,
        s.assigned,
        s.passes_complete.len(),
        s.passes,
        s.findings,
        s.agent_findings_merged,
        s.agent_findings_raw,
        s.retracted
    );
    let list = |m: &BTreeMap<String, usize>| {
        m.iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    out.push_str(&format!(
        "- **By severity:** {}\n- **By category:** {}\n",
        list(&s.by_severity),
        list(&s.by_category)
    ));
    out.push_str(&format!(
        "- **Between packets:** {}; **to decide:** {}\n",
        a.synthesis.spans_packets.len(),
        a.synthesis.decisions.len()
    ));
    if !a.synthesis.domains.is_empty() {
        out.push_str("\n## Domains and areas\n\n");
        for (d, m) in &a.synthesis.domains {
            let titles: Vec<String> = m
                .areas
                .iter()
                .map(|x| trimmed(x.get("title").unwrap_or(&x["id"]), 80))
                .collect();
            out.push_str(&format!("- **{d}:** {}\n", titles.join(", ")));
        }
    }
    let top: Vec<&Value> = a
        .findings
        .iter()
        .filter(|f| matches!(f["severity"].as_str(), Some("critical" | "high")))
        .collect();
    if !top.is_empty() {
        out.push_str("\n## Critical and high\n\n");
        for f in top.iter().take(40) {
            out.push_str(&format!(
                "- `{}` {} {}: {}\n",
                f["id"].as_str().unwrap_or(""),
                f["severity"].as_str().unwrap_or(""),
                f["category"].as_str().unwrap_or(""),
                trimmed(&f["summary"], 200)
            ));
        }
    }
    out
}

/// Whether `path` is inside a git work tree.
pub fn in_git(path: &Path) -> bool {
    let start = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    start.ancestors().any(|p| p.join(".git").exists())
}

/// Readies a scan's folder: new or empty, outside git and outside the snapshot.
pub fn prepare(out: &Path, snapshot: &Path) -> Result<(), String> {
    if out.exists()
        && std::fs::read_dir(out)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        return Err(format!(
            "{} isn't empty; a scan goes into a new folder",
            out.display()
        ));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let real = out.canonicalize().map_err(|e| e.to_string())?;
    if let Ok(snap) = snapshot.canonicalize()
        && real.starts_with(&snap)
    {
        return Err("the scan's folder can't be inside the snapshot".to_owned());
    }
    if in_git(&real) {
        let _ = std::fs::remove_dir(&real);
        return Err(format!(
            "{} is inside a git work tree; raw findings stay out of git, so pick a folder outside one",
            out.display()
        ));
    }
    for d in ["packets", "passes", "work"] {
        std::fs::create_dir_all(real.join(d)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_json(path: &Path, v: &impl Serialize) -> Result<(), String> {
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    std::fs::write(path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))
}

fn write_lines(path: &Path, rows: &[Value]) -> Result<(), String> {
    let text: String = rows.iter().map(|r| r.to_string() + "\n").collect();
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn save_jobs(dir: &Path, jobs: &[PassJob], rules: &[RuleFinding]) -> Result<(), String> {
    for j in jobs {
        write_json(&dir.join("packets").join(format!("{}.json", j.id())), j)?;
    }
    write_json(&dir.join("rules.json"), &rules)
}

pub fn save_result(dir: &Path, r: &PassResult) -> Result<(), String> {
    write_json(&dir.join("passes").join(format!("{}.json", r.pass)), r)
}

fn read_dir_json<T: for<'de> Deserialize<'de>>(dir: &Path) -> Result<Vec<T>, String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort_by_key(|p| {
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        (
            stem.trim_start_matches('p')
                .parse::<u64>()
                .unwrap_or(u64::MAX),
            stem,
        )
    });
    paths
        .iter()
        .map(|p| {
            let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
        })
        .collect()
}

/// A scan's jobs, its results so far and its rule findings.
pub type Saved = (Vec<PassJob>, Vec<PassResult>, Vec<RuleFinding>);

/// A scan's folder read back.
pub fn load(dir: &Path) -> Result<Saved, String> {
    let jobs = read_dir_json(&dir.join("packets"))?;
    let results = read_dir_json(&dir.join("passes"))?;
    let rules_path = dir.join("rules.json");
    let rules = serde_json::from_str(
        &std::fs::read_to_string(&rules_path)
            .map_err(|e| format!("{}: {e}", rules_path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", rules_path.display()))?;
    Ok((jobs, results, rules))
}

/// What writing the assembly did with the summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// The summary passed the deny list and was written.
    Written(PathBuf),
    /// It named a denied term, so it wasn't written.
    Blocked(Vec<String>),
    /// There's no deny list to check it against, so it wasn't written.
    NoList,
}

/// Writes an assembly's files into the scan's folder, the summary only through the gate.
pub fn write_assembly(dir: &Path, a: &Assembled, deny: Option<&Deny>) -> Result<Gate, String> {
    write_lines(&dir.join("findings-all.jsonl"), &a.findings)?;
    write_lines(&dir.join("findings-retracted.jsonl"), &a.retracted)?;
    write_lines(&dir.join("ledger-all.jsonl"), &a.ledger)?;
    write_json(&dir.join("coverage.json"), &a.coverage)?;
    write_json(&dir.join("synthesis.json"), &a.synthesis)?;
    write_json(&dir.join("assembly.json"), &a.summary)?;
    let summary = dir.join("summary.md");
    let _ = std::fs::remove_file(&summary);
    let Some(deny) = deny.filter(|d| !d.is_empty()) else {
        return Ok(Gate::NoList);
    };
    let text = summary_markdown(a);
    let hits = deny.hits(&text);
    if !hits.is_empty() {
        return Ok(Gate::Blocked(hits));
    }
    std::fs::write(&summary, text).map_err(|e| format!("{}: {e}", summary.display()))?;
    Ok(Gate::Written(summary))
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
