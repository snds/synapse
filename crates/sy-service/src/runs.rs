//! The workspace's own tools, run from Health (Stage 2 item 7): doctor, the harness, the nightly
//! rebuild, and any other tool with a `tool.json`.
//!
//! - **Through the tool runner,** with its safety rules: a run that writes needs `allow_write`,
//!   which the app sends only after asking. The workspace the service watches is the one you chose
//!   in Settings, so it counts as yours (D80). Runs get the minimal environment, so a token in the
//!   service's environment never reaches a tool.
//! - **In the background.** A harness run takes minutes, so `start` answers at once with the run,
//!   and a `tool` event carries it again when it ends. One run per tool at a time: asking again
//!   while it runs returns the run already going.
//! - **Results as issues.** A failed run becomes Health issues ([`sy_check::tools::issues_from`]);
//!   the latest finished run of each tool joins the overview's issues.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::Value;
use sy_check::tools::{self, Policy, Safety, Tool};
use sy_check::{Issue, Snapshot};

/// Runs kept for the screen: the newest, finished or not.
const KEEP: usize = 20;
/// The end of each output stream kept with a finished run, for its details.
const TAIL: usize = 16 * 1024;

/// One run of a tool.
#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub id: String,
    pub tool: String,
    pub run: String,
    /// When it started (RFC 3339).
    pub started: String,
    /// "running" or "done".
    pub state: String,
    pub safety: Safety,
    pub network: bool,
    pub timeout_s: u64,
    /// When it's done: exit 0 in time (and the JSON its manifest promises).
    pub passed: Option<bool>,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub millis: Option<u64>,
    pub stdout: String,
    pub stderr: String,
    pub issues: Vec<Issue>,
}

/// A tool as Health lists it.
#[derive(Debug, Clone, Serialize)]
pub struct ToolInfo {
    pub name: String,
    pub description: Option<String>,
    pub entry: String,
    pub runs: Vec<RunInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunInfo {
    pub name: String,
    pub description: Option<String>,
    pub safety: Safety,
    pub network: bool,
    pub timeout_s: u64,
}

/// Who hears that a run ended: the API's broadcast.
type Notify = Box<dyn Fn(&str, Value) + Send + Sync>;

/// The runs, and who to tell when one ends.
#[derive(Default)]
pub struct Runs {
    jobs: Mutex<Vec<Job>>,
    notify: Mutex<Option<Notify>>,
    next: Mutex<u64>,
}

impl std::fmt::Debug for Runs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runs").finish_non_exhaustive()
    }
}

impl Runs {
    /// Where a finished run is announced: the API's broadcast, once the server is up.
    pub fn on_done(&self, f: impl Fn(&str, Value) + Send + Sync + 'static) {
        if let Ok(mut n) = self.notify.lock() {
            *n = Some(Box::new(f));
        }
    }

    /// The runs, newest first.
    pub fn jobs(&self) -> Vec<Job> {
        self.jobs
            .lock()
            .map(|j| j.iter().rev().cloned().collect())
            .unwrap_or_default()
    }

    /// The issues of each tool's latest finished run.
    pub fn issues(&self) -> Vec<Issue> {
        let Ok(jobs) = self.jobs.lock() else {
            return Vec::new();
        };
        let mut latest: BTreeMap<&str, &Job> = BTreeMap::new();
        for j in jobs.iter().filter(|j| j.state == "done") {
            latest.insert(j.tool.as_str(), j);
        }
        latest.values().flat_map(|j| j.issues.clone()).collect()
    }

    fn running(&self, tool: &str) -> Option<Job> {
        self.jobs
            .lock()
            .ok()?
            .iter()
            .find(|j| j.tool == tool && j.state == "running")
            .cloned()
    }

    fn add(&self, job: Job) {
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.push(job);
            let over = jobs.len().saturating_sub(KEEP);
            jobs.drain(..over);
        }
    }

    fn finish(&self, done: Job) {
        if let Ok(mut jobs) = self.jobs.lock()
            && let Some(j) = jobs.iter_mut().find(|j| j.id == done.id)
        {
            *j = done.clone();
        }
        if let Ok(n) = self.notify.lock()
            && let Some(f) = n.as_ref()
        {
            f("tool", serde_json::to_value(&done).unwrap_or(Value::Null));
        }
    }

    fn id(&self) -> String {
        let mut n = self.next.lock().map(|g| *g).unwrap_or(0);
        n += 1;
        if let Ok(mut g) = self.next.lock() {
            *g = n;
        }
        format!("run-{n}")
    }
}

/// The workspace's tools.
pub fn list(snap: &Snapshot) -> Result<Vec<ToolInfo>, String> {
    let schemas = sy_model::schema::Schemas::load()?;
    let (found, _) = tools::discover(snap, &schemas);
    Ok(found
        .iter()
        .map(|t| ToolInfo {
            name: t.manifest.name.clone(),
            description: t.manifest.description.clone(),
            entry: t.entry_path.clone(),
            runs: t
                .runs()
                .into_iter()
                .filter_map(|r| {
                    let plan = t.plan(Some(r), &BTreeMap::new()).ok()?;
                    Some(RunInfo {
                        name: r.to_owned(),
                        description: run_description(t, r),
                        safety: plan.safety,
                        network: plan.network,
                        timeout_s: plan.timeout_s,
                    })
                })
                .collect(),
        })
        .collect())
}

fn run_description(tool: &Tool, run: &str) -> Option<String> {
    match tool.manifest.run.get(run) {
        Some(tools::RunSpec::Full { description, .. }) => description.clone(),
        _ => None,
    }
}

/// The end of a long output, cut at a line.
fn tail(s: &str) -> String {
    if s.len() <= TAIL {
        return s.to_owned();
    }
    let mut at = s.len() - TAIL;
    while !s.is_char_boundary(at) {
        at += 1;
    }
    let cut = &s[at..];
    let cut = cut.split_once('\n').map_or(cut, |(_, rest)| rest);
    format!("…\n{cut}")
}

/// Starts a tool's run in the background and returns it. A run that writes needs `allow_write`.
pub fn start(
    runs: &Arc<Runs>,
    snap: &Snapshot,
    tool: &str,
    run: &str,
    allow_write: bool,
    now: &str,
) -> Result<Job, String> {
    if let Some(j) = runs.running(tool) {
        return Ok(j);
    }
    let schemas = sy_model::schema::Schemas::load()?;
    let (found, _) = tools::discover(snap, &schemas);
    let t = found
        .into_iter()
        .find(|t| t.manifest.name == tool)
        .ok_or_else(|| format!("this workspace has no tool named {tool}"))?;
    let plan = t.plan(Some(run), &BTreeMap::new())?;
    if plan.safety != Safety::ReadOnly && !allow_write {
        return Err(format!(
            "{tool} {run} writes {}; the app asks before it runs",
            if plan.safety == Safety::WritesWorkspace {
                "workspace files"
            } else {
                "outside the workspace"
            }
        ));
    }
    let job = Job {
        id: runs.id(),
        tool: tool.to_owned(),
        run: run.to_owned(),
        started: now.to_owned(),
        state: "running".to_owned(),
        safety: plan.safety,
        network: plan.network,
        timeout_s: plan.timeout_s,
        passed: None,
        exit_code: None,
        timed_out: false,
        millis: None,
        stdout: String::new(),
        stderr: String::new(),
        issues: Vec::new(),
    };
    runs.add(job.clone());
    let (runs2, root, mut done) = (runs.clone(), snap.root.clone(), job.clone());
    std::thread::spawn(move || {
        let policy = Policy {
            allow_write,
            trusted: true,
            minimal_env: true,
        };
        match tools::execute(&root, &plan, policy) {
            Ok(result) => {
                done.issues = tools::issues_from(&t, &result);
                done.passed = Some(result.passed);
                done.exit_code = result.exit_code;
                done.timed_out = result.timed_out;
                done.millis = Some(result.millis);
                done.stdout = tail(&result.stdout);
                done.stderr = tail(&result.stderr);
            }
            Err(e) => {
                done.passed = Some(false);
                done.stderr = e;
            }
        }
        done.state = "done".to_owned();
        runs2.finish(done);
    });
    Ok(job)
}

/// The JSON a job is answered with.
pub fn job_json(job: &Job) -> Value {
    serde_json::to_value(job).unwrap_or(Value::Null)
}

/// One MCP server the workspace's agent settings name (the Tools list, canvas v66).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McpServer {
    /// The server's name in its settings file.
    pub name: String,
    /// The settings file, from the workspace's root.
    pub file: String,
    /// What it runs (`npx -y some-server`), or the address it is reached at.
    pub detail: String,
    /// Reached over the network at an address, not started on this machine.
    pub remote: bool,
}

/// The agent settings files in a workspace that can name MCP servers.
const MCP_FILES: &[&str] = &[".mcp.json", ".cursor/mcp.json", ".claude/settings.json"];

/// The MCP servers the workspace's agent settings name, file by file. Read only: nothing is
/// started, and a file that is missing or doesn't read is left out.
pub fn mcp_servers(root: &std::path::Path) -> Vec<McpServer> {
    let mut out = Vec::new();
    for file in MCP_FILES {
        let Ok(bytes) = std::fs::read(root.join(file)) else {
            continue;
        };
        for t in sy_source::adopt::tools::tools_in(file, &bytes) {
            if t.kind != sy_source::adopt::tools::ToolKind::McpServer || t.id.ends_with('#') {
                continue;
            }
            let detail = t.detail.into_iter().next().unwrap_or_default();
            out.push(McpServer {
                remote: detail.starts_with("http://") || detail.starts_with("https://"),
                name: t.name,
                file: t.file,
                detail,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_output_keeps_its_end_from_a_line() {
        let s = format!("{}\nlast line\n", "x".repeat(TAIL * 2));
        let t = tail(&s);
        assert!(t.starts_with("…\n"));
        assert!(t.ends_with("last line\n"));
        assert!(t.len() <= TAIL + 4);
        assert_eq!(tail("short"), "short");
    }

    #[test]
    fn mcp_servers_come_from_the_workspace_settings_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".mcp.json"),
            r#"{"mcpServers":{"db":{"command":"npx","args":["-y","db-mcp"]},"web":{"url":"https://x.example/mcp"}}}"#,
        )
        .unwrap();
        std::fs::create_dir(dir.path().join(".cursor")).unwrap();
        std::fs::write(dir.path().join(".cursor/mcp.json"), b"{nope").unwrap();
        let found = mcp_servers(dir.path());
        assert_eq!(
            found,
            vec![
                McpServer {
                    name: "db".into(),
                    file: ".mcp.json".into(),
                    detail: "npx -y db-mcp".into(),
                    remote: false
                },
                McpServer {
                    name: "web".into(),
                    file: ".mcp.json".into(),
                    detail: "https://x.example/mcp".into(),
                    remote: true
                },
            ]
        );
        assert!(mcp_servers(&dir.path().join("missing")).is_empty());
    }
}
