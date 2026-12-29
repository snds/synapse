//! The tool runner (Stage 1 item 6, D78, D80): reads `tool.json` manifests (model §11), fills a
//! run's `{params}`, enforces safety, runs the script with its timeout, and collects JSON, a text
//! report or an exit code.
//!
//! Safety, enforced here rather than trusted to callers:
//! - Read-only runs go ahead. A run that writes needs `allow_write`.
//! - Network use is reported with every plan and result.
//! - Only tools from the person's own workspaces run. A tool inside an imported or third-party
//!   workspace never runs before review (D80): callers must say the workspace is trusted.
//!
//! Also here: `tools.manifest` (every script has a manifest) and `tools.manifest-honesty` (a
//! manifest's claims match the network and write signals in its script).

use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Issue, Severity, Snapshot};

/// What a run may change (model §11). Writing only to the OS temporary folder is read-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "ToolSafety")]
pub enum Safety {
    ReadOnly,
    WritesWorkspace,
    WritesOutside,
}

/// What a run prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "ToolOutput")]
pub enum Output {
    Json,
    TextReport,
    ExitCode,
}

/// A named run: a list of arguments, or arguments with overrides (D78).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum RunSpec {
    Args(Vec<String>),
    Full {
        args: Vec<String>,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        safety: Option<Safety>,
        #[serde(default)]
        network: Option<bool>,
        #[serde(default)]
        output: Option<Output>,
        #[serde(default)]
        timeout_s: Option<u64>,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct Param {
    pub description: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default: Option<String>,
}

/// A `tool.json`, as model §11 and `tool.schema.json` define it.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub language: String,
    pub entry: String,
    pub safety: Safety,
    pub network: bool,
    #[serde(default)]
    pub implements: Vec<String>,
    /// The other files the tool runs or reads, relative to the manifest. When set, the tool's
    /// hash covers these instead of its whole folder (`sy_harness::gate::tool_file_list`).
    #[serde(default)]
    pub files: Option<Vec<String>>,
    #[serde(default)]
    pub run: BTreeMap<String, RunSpec>,
    #[serde(default)]
    pub params: BTreeMap<String, Param>,
    pub output: Output,
    #[serde(default)]
    pub timeout_s: Option<u64>,
}

/// A manifest found in the workspace.
#[derive(Debug, Clone)]
pub struct Tool {
    /// The manifest's path, relative to the workspace.
    pub manifest_path: String,
    /// The script's path, relative to the workspace: `entry`, beside the manifest.
    pub entry_path: String,
    pub manifest: Manifest,
}

/// Used when neither the run nor the tool sets a timeout.
const DEFAULT_TIMEOUT_S: u64 = 60;
/// Output kept from a run, per stream.
const MAX_OUTPUT: usize = 8 * 1024 * 1024;

fn is_manifest(path: &str) -> bool {
    path.ends_with(".tool.json") || path == "tool.json" || path.ends_with("/tool.json")
}

fn join(dir: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = if dir.is_empty() {
        Vec::new()
    } else {
        dir.split('/').collect()
    };
    for p in rel.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Every manifest in the workspace, with an issue for each one that doesn't parse or doesn't
/// match `tool.schema.json`.
pub fn discover(snap: &Snapshot, schemas: &sy_model::schema::Schemas) -> (Vec<Tool>, Vec<Issue>) {
    let mut tools = Vec::new();
    let mut issues = Vec::new();
    for f in snap.files.iter().filter(|f| is_manifest(&f.path)) {
        let bad = |why: String| {
            Issue::one(
                "structure.schema",
                Severity::High,
                "tool-manifest",
                &f.path,
                why,
                "Fix the manifest so it matches tool.schema.json (model §11).",
                "edit",
            )
        };
        let text = match sy_model::text::read_to_string_capped(snap.root.join(&f.path)) {
            Ok(t) => t,
            Err(e) => {
                issues.push(bad(format!("Can't read the manifest: {e}")));
                continue;
            }
        };
        let value: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                issues.push(bad(format!("The manifest isn't valid JSON: {e}")));
                continue;
            }
        };
        if let Err(errors) = schemas.validate("tool", &value) {
            let shown: Vec<&str> = errors.iter().take(3).map(String::as_str).collect();
            issues.push(bad(format!(
                "Doesn't match the tool schema: {}",
                shown.join("; ")
            )));
            continue;
        }
        let manifest: Manifest = match serde_json::from_value(value) {
            Ok(m) => m,
            Err(e) => {
                issues.push(bad(format!("Can't read the manifest's fields: {e}")));
                continue;
            }
        };
        let dir = f.path.rsplit_once('/').map_or("", |(d, _)| d);
        tools.push(Tool {
            entry_path: join(dir, &manifest.entry),
            manifest_path: f.path.clone(),
            manifest,
        });
    }
    (tools, issues)
}

/// One run, resolved and ready: what will execute, and what it may do.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export, rename = "ToolPlan")]
pub struct Plan {
    pub tool: String,
    pub run: String,
    pub program: String,
    /// The script, then the filled-in arguments.
    pub args: Vec<String>,
    pub safety: Safety,
    pub network: bool,
    pub output: Output,
    pub timeout_s: u64,
}

/// The interpreter for a manifest's language. Languages without one can't run yet.
fn program_for(language: &str) -> Result<&'static str, String> {
    Ok(match language {
        "python" => {
            if cfg!(windows) {
                "python"
            } else {
                "python3"
            }
        }
        "node" => "node",
        "shell" => "sh",
        "powershell" => "pwsh",
        other => {
            return Err(format!(
                "{other} tools can't be run yet; only python, node, shell and powershell"
            ));
        }
    })
}

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{([a-z][a-z0-9_]*)\}").expect("valid pattern"));

impl Tool {
    /// A run's safety, network use, output and timeout, without filling its parameters.
    pub fn traits(&self, run: &str) -> Option<(Safety, bool, Output, u64)> {
        let m = &self.manifest;
        let (safety, network, output, timeout) = match m.run.get(run)? {
            RunSpec::Args(_) => (None, None, None, None),
            RunSpec::Full {
                safety,
                network,
                output,
                timeout_s,
                ..
            } => (*safety, *network, *output, *timeout_s),
        };
        Some((
            safety.unwrap_or(m.safety),
            network.unwrap_or(m.network),
            output.unwrap_or(m.output),
            timeout.or(m.timeout_s).unwrap_or(DEFAULT_TIMEOUT_S),
        ))
    }

    /// The run names, in order.
    pub fn runs(&self) -> Vec<&str> {
        self.manifest.run.keys().map(String::as_str).collect()
    }

    /// Resolves a named run (or `default`) with parameter values. A run's own fields override
    /// the tool's (D78). Every `{placeholder}` must be declared in `params`.
    pub fn plan(
        &self,
        run: Option<&str>,
        values: &BTreeMap<String, String>,
    ) -> Result<Plan, String> {
        let m = &self.manifest;
        let name = run.unwrap_or("default");
        let spec = match m.run.get(name) {
            Some(s) => s.clone(),
            None if run.is_none() && m.run.is_empty() => RunSpec::Args(Vec::new()),
            None => {
                return Err(format!(
                    "{} has no run named '{name}'. Its runs: {}",
                    m.name,
                    if m.run.is_empty() {
                        "none".to_owned()
                    } else {
                        self.runs().join(", ")
                    }
                ));
            }
        };
        let (args, safety, network, output, timeout) = match spec {
            RunSpec::Args(a) => (a, None, None, None, None),
            RunSpec::Full {
                args,
                safety,
                network,
                output,
                timeout_s,
                ..
            } => (args, safety, network, output, timeout_s),
        };
        let mut filled = vec![self.entry_path.clone()];
        for arg in &args {
            let mut missing = None;
            let out = PLACEHOLDER.replace_all(arg, |c: &regex::Captures| {
                let key = &c[1];
                match (values.get(key), m.params.get(key)) {
                    (Some(v), Some(_)) => v.clone(),
                    (None, Some(p)) => match (&p.default, p.required) {
                        (Some(d), _) => d.clone(),
                        (None, true) => {
                            missing = Some(format!(
                                "{} {name} needs --param {key}=… ({})",
                                m.name, p.description
                            ));
                            String::new()
                        }
                        (None, false) => String::new(),
                    },
                    (_, None) => {
                        missing = Some(format!(
                            "{} uses {{{key}}}, which its params don't declare",
                            m.name
                        ));
                        String::new()
                    }
                }
            });
            if let Some(why) = missing {
                return Err(why);
            }
            filled.push(out.into_owned());
        }
        Ok(Plan {
            tool: m.name.clone(),
            run: name.to_owned(),
            program: program_for(&m.language)?.to_owned(),
            args: filled,
            safety: safety.unwrap_or(m.safety),
            network: network.unwrap_or(m.network),
            output: output.unwrap_or(m.output),
            timeout_s: timeout.or(m.timeout_s).unwrap_or(DEFAULT_TIMEOUT_S),
        })
    }
}

/// What a caller allows. Each defaults to no.
#[derive(Debug, Clone, Copy, Default)]
pub struct Policy {
    /// Runs whose safety isn't read-only may go ahead.
    pub allow_write: bool,
    /// The workspace is the person's own. Tools in any other workspace never run before review
    /// (D80).
    pub trusted: bool,
    /// Run with only the environment a tool needs ([`KEPT_ENV`]), not the caller's: scheduled
    /// runs, so a token in the environment never reaches a tool (Stage 1 security review).
    pub minimal_env: bool,
}

/// The variables a tool keeps in a minimal environment: where programs and home are, the
/// language, and the temporary folder. Windows needs its system folders too.
pub const KEPT_ENV: [&str; 17] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TMPDIR",
    "TEMP",
    "TMP",
    "SYSTEMROOT",
    "SYSTEMDRIVE",
    "WINDIR",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "PATHEXT",
];

/// Stops a process and everything it started. On Unix the tool runs as the leader of its own
/// process group, so the whole group goes; on Windows, `taskkill /T` stops the tree.
fn stop_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        use nix::sys::signal::{Signal, killpg};
        use nix::unistd::Pid;
        let _ = killpg(Pid::from_raw(child.id() as i32), Signal::SIGKILL);
    }
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// What a run did.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export, rename = "ToolRunResult")]
pub struct RunResult {
    pub plan: Plan,
    /// None when the run was stopped at its timeout, or ended by a signal.
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    #[ts(type = "number")]
    pub millis: u64,
    pub stdout: String,
    pub stderr: String,
    /// The parsed output, for runs whose output is JSON.
    #[ts(type = "unknown")]
    pub json: Option<Value>,
    /// Exit 0 in time, and parsable JSON when JSON was promised.
    pub passed: bool,
}

fn read_capped(mut stream: impl Read) -> String {
    let mut buf = Vec::new();
    let _ = stream
        .by_ref()
        .take(MAX_OUTPUT as u64)
        .read_to_end(&mut buf);
    // Drain the rest so the child never blocks on a full pipe.
    let _ = std::io::copy(&mut stream, &mut std::io::sink());
    String::from_utf8_lossy(&buf).into_owned()
}

/// The program that runs a plan: its language's, except that a shell script whose first line
/// names bash runs under bash, since `sh` may not be bash (workspace-doctor.sh needs it).
fn interpreter(root: &Path, plan: &Plan) -> String {
    if plan.program == "sh"
        && let Some(entry) = plan.args.first()
        && let Ok(text) = std::fs::read_to_string(root.join(entry))
        && text
            .lines()
            .next()
            .is_some_and(|l| l.starts_with("#!") && l.contains("bash"))
    {
        return "bash".to_owned();
    }
    plan.program.clone()
}

/// Runs a plan from the workspace folder, within the policy.
pub fn execute(root: &Path, plan: &Plan, policy: Policy) -> Result<RunResult, String> {
    execute_with(root, plan, policy, &[])
}

/// [`execute`], with variables set on top of the environment the policy leaves.
pub fn execute_with(
    root: &Path,
    plan: &Plan,
    policy: Policy,
    env: &[(&str, std::ffi::OsString)],
) -> Result<RunResult, String> {
    if !policy.trusted {
        return Err(
            "This workspace isn't marked as yours, so its tools don't run before review (D80)."
                .to_owned(),
        );
    }
    if plan.safety != Safety::ReadOnly && !policy.allow_write {
        return Err(format!(
            "{} {} {}; it needs --allow-write.",
            plan.tool,
            plan.run,
            match plan.safety {
                Safety::WritesWorkspace => "writes into the workspace",
                _ => "writes outside the workspace",
            }
        ));
    }
    let start = Instant::now();
    let mut cmd = Command::new(interpreter(root, plan));
    cmd.args(&plan.args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if policy.minimal_env {
        cmd.env_clear();
        for key in KEPT_ENV {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
    }
    cmd.envs(env.iter().map(|(k, v)| (k, v)));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0); // its own group, so a timeout stops what it started too
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("can't start {}: {e}", interpreter(root, plan)))?;
    let out = child
        .stdout
        .take()
        .map(|s| std::thread::spawn(move || read_capped(s)));
    let err = child
        .stderr
        .take()
        .map(|s| std::thread::spawn(move || read_capped(s)));
    let limit = Duration::from_secs(plan.timeout_s);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break Some(status),
            None if start.elapsed() >= limit => {
                timed_out = true;
                // A process it started may hold the output open; stop them all, or reading the
                // output would wait for it.
                stop_tree(&mut child);
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    let stdout = out.and_then(|h| h.join().ok()).unwrap_or_default();
    let stderr = err.and_then(|h| h.join().ok()).unwrap_or_default();
    let exit_code = status.and_then(|s| s.code());
    let json = (plan.output == Output::Json)
        .then(|| serde_json::from_str(&stdout).ok())
        .flatten();
    let passed = exit_code == Some(0) && (plan.output != Output::Json || json.is_some());
    Ok(RunResult {
        plan: plan.clone(),
        exit_code,
        timed_out,
        millis: start.elapsed().as_millis() as u64,
        stdout,
        stderr,
        json,
        passed,
    })
}

/// A failed run as issues: one for each check the tool implements, or `tools.run` when it
/// implements none.
pub fn issues_from(tool: &Tool, result: &RunResult) -> Vec<Issue> {
    if result.passed {
        return Vec::new();
    }
    let why = if result.timed_out {
        format!("stopped after {} s", result.plan.timeout_s)
    } else if result.exit_code == Some(0) {
        "its output wasn't the JSON its manifest promises".to_owned()
    } else {
        match result.exit_code {
            Some(c) => format!("exit {c}"),
            None => "ended without an exit code".to_owned(),
        }
    };
    let last = result
        .stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let summary = format!(
        "`{}` run `{}` failed ({why}){}",
        tool.manifest.name,
        result.plan.run,
        if last.is_empty() {
            ".".to_owned()
        } else {
            format!(": {}", last.chars().take(300).collect::<String>())
        }
    );
    let checks: Vec<&str> = if tool.manifest.implements.is_empty() {
        vec!["tools.run"]
    } else {
        tool.manifest
            .implements
            .iter()
            .map(String::as_str)
            .collect()
    };
    checks
        .into_iter()
        .map(|check| {
            Issue::one(
                check,
                Severity::High,
                "other",
                &tool.entry_path,
                summary.clone(),
                "Run the tool by hand to see its full report.",
                "edit",
            )
        })
        .collect()
}

/// The run `sy check --tools` uses for a tool that implements checks: `check` if there is one,
/// else `default`, and only when it's read-only, offline, and needs no input.
pub fn check_run(tool: &Tool) -> Option<Plan> {
    if tool.manifest.implements.is_empty() {
        return None;
    }
    let name = if tool.manifest.run.contains_key("check") {
        Some("check")
    } else {
        None
    };
    let plan = tool.plan(name, &BTreeMap::new()).ok()?;
    (plan.safety == Safety::ReadOnly && !plan.network).then_some(plan)
}

const SCRIPT_EXTENSIONS: [&str; 7] = [".py", ".sh", ".ps1", ".js", ".mjs", ".cjs", ".ts"];

/// `tools.manifest`: every script has a manifest. A rule model v1 adds, so before migration it's
/// one grouped item (D88).
pub(crate) fn manifest_coverage(snap: &Snapshot, tools: &[Tool], issues: &mut Vec<Issue>) {
    let covered: HashSet<&str> = tools.iter().map(|t| t.entry_path.as_str()).collect();
    let missing: Vec<String> = snap
        .files
        .iter()
        .filter(|f| {
            f.node_type.as_deref() == Some("tool")
                && SCRIPT_EXTENSIONS.iter().any(|e| f.path.ends_with(e))
        })
        .filter(|f| !covered.contains(f.path.as_str()))
        .map(|f| f.path.clone())
        .collect();
    if missing.is_empty() {
        return;
    }
    if snap.migrated {
        for path in &missing {
            issues.push(Issue::one(
                "tools.manifest",
                Severity::Medium,
                "tool-manifest",
                path,
                "This script has no tool.json, so it can't be scheduled.".to_owned(),
                "Add a manifest beside it (model §11).",
                "edit",
            ));
        }
    } else {
        issues.push(Issue::pending("tools.manifest", &missing,
            format!("Migration pending: {} no tool.json yet, so they can't be scheduled.", crate::counted(missing.len(), "script has", "scripts have")),
            "The migration (model §13) adds a manifest beside each script; until then, write them for the tools you run."));
    }
}

static NETWORK_SIGNS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?m)^\s*(import|from)\s+(urllib|requests|httpx|aiohttp|socket|http\.client|ftplib|smtplib)\b"#,
        r#"|urlopen\(|\bfetch\(|require\(['"]https?['"]\)|from ['"]node:https?['"]"#,
        r#"|['"]gh['"]\s*,|['"]curl['"]|['"]wget['"]|\bcurl\s+-|git['"]?\s*,\s*['"](push|fetch|pull|clone|ls-remote)['"]"#
    ))
    .expect("valid pattern")
});
static WRITE_SIGNS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"open\([^)\n]*,\s*['"][^'"]*[wax+]"#,
        r#"|\.write_text\(|\.write_bytes\(|\.mkdir\(|\.unlink\(|\.rmdir\(|\.touch\("#,
        r#"|shutil\.(copy|copy2|copyfile|copytree|move|rmtree)\(|os\.(remove|unlink|rename|replace|makedirs|mkdir|rmdir)\("#,
        r#"|writeFileSync\(|appendFileSync\(|fs\.(writeFile|appendFile|mkdir|rm|rename|unlink)\("#
    ))
    .expect("valid pattern")
});

/// `tools.manifest-honesty`: a manifest that claims no network, or read-only everywhere, beside a
/// script with network calls or file writes.
pub(crate) fn honesty(snap: &Snapshot, tools: &[Tool], issues: &mut Vec<Issue>) {
    for t in tools {
        let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join(&t.entry_path)) else {
            issues.push(Issue::one(
                "tools.manifest-honesty",
                Severity::High,
                "tool-manifest",
                &t.manifest_path,
                format!("The manifest's entry, {}, isn't there.", t.entry_path),
                "Point `entry` at the script, relative to the manifest.",
                "edit",
            ));
            continue;
        };
        let m = &t.manifest;
        let dir = Path::new(&t.manifest_path)
            .parent()
            .unwrap_or(Path::new(""));
        for f in m.files.iter().flatten() {
            if !snap.root.join(dir).join(f).is_file() {
                issues.push(Issue::one(
                    "tools.manifest-honesty",
                    Severity::High,
                    "tool-manifest",
                    &t.manifest_path,
                    format!("Lists {f} in `files`, but it isn't there."),
                    "List only files that exist, relative to the manifest.",
                    "edit",
                ));
            }
        }
        let runs = m.run.values().filter_map(|r| match r {
            RunSpec::Full {
                safety, network, ..
            } => Some((*safety, *network)),
            RunSpec::Args(_) => None,
        });
        let (mut network, mut writes) = (m.network, m.safety != Safety::ReadOnly);
        for (s, n) in runs {
            network |= n == Some(true);
            writes |= s.is_some_and(|s| s != Safety::ReadOnly);
        }
        if !network && let Some(sign) = NETWORK_SIGNS.find(&text) {
            issues.push(Issue::one(
                "tools.manifest-honesty",
                Severity::Medium,
                "tool-manifest",
                &t.manifest_path,
                format!(
                    "Says no run uses the network, but {} calls out: `{}`.",
                    t.entry_path,
                    sign.as_str().trim()
                ),
                "Set `network: true` on the tool or on the runs that call out.",
                "edit",
            ));
        }
        if !writes && let Some(sign) = WRITE_SIGNS.find(&text) {
            // A script that uses the temporary folder (often in its self-test) may write only
            // there, which counts as read-only (D78). The code alone can't tell, so it's a hint.
            let temp =
                text.contains("tempfile") || text.contains("os.tmpdir") || text.contains("mkdtemp");
            issues.push(Issue::one("tools.manifest-honesty", if temp { Severity::Low } else { Severity::Medium }, "tool-manifest", &t.manifest_path,
                format!("Says every run is read-only, but {} writes files: `{}`. Fine if it writes only to the temporary folder{}.", t.entry_path, sign.as_str().trim(), if temp { ", which it uses" } else { "" }),
                "Declare the writing runs' safety, or confirm the writes go to the temporary folder.", "edit"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_script_that_names_bash_runs_under_bash() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.sh"), "#!/usr/bin/env bash\necho hi\n").unwrap();
        std::fs::write(d.path().join("b.sh"), "#!/bin/sh\necho hi\n").unwrap();
        let plan = |entry: &str, program: &str| Plan {
            tool: "t".into(),
            run: "default".into(),
            program: program.into(),
            args: vec![entry.into()],
            safety: Safety::ReadOnly,
            network: false,
            output: Output::ExitCode,
            timeout_s: 5,
        };
        assert_eq!(interpreter(d.path(), &plan("a.sh", "sh")), "bash");
        assert_eq!(interpreter(d.path(), &plan("b.sh", "sh")), "sh");
        assert_eq!(
            interpreter(d.path(), &plan("a.sh", "python3")),
            "python3",
            "only shell tools"
        );
        assert_eq!(interpreter(d.path(), &plan("missing.sh", "sh")), "sh");
    }

    fn tool(json: &str) -> Tool {
        Tool {
            manifest_path: "09-tools/x.tool.json".into(),
            entry_path: "09-tools/x.py".into(),
            manifest: serde_json::from_str(json).unwrap(),
        }
    }

    const MANIFEST: &str = r#"{
      "id": "n-0000aaaa", "name": "x", "language": "python", "entry": "x.py",
      "safety": "writes-workspace", "network": false, "output": "text-report", "timeout_s": 5,
      "implements": ["links.resolve"],
      "run": {
        "default": ["{prompt}"],
        "check": {"args": ["--check", "--surface", "{surface}"], "safety": "read-only", "output": "exit-code", "timeout_s": 9}
      },
      "params": {
        "prompt": {"description": "The request", "required": true},
        "surface": {"description": "The app", "default": "cli"}
      }
    }"#;

    #[test]
    fn runs_override_the_tool_and_fill_params() {
        let t = tool(MANIFEST);
        let p = t.plan(Some("check"), &BTreeMap::new()).unwrap();
        assert_eq!(p.args, ["09-tools/x.py", "--check", "--surface", "cli"]);
        assert_eq!(
            (p.safety, p.output, p.timeout_s),
            (Safety::ReadOnly, Output::ExitCode, 9)
        );
        let p = t
            .plan(
                None,
                &BTreeMap::from([("prompt".to_owned(), "audit this".to_owned())]),
            )
            .unwrap();
        assert_eq!(p.args, ["09-tools/x.py", "audit this"]);
        assert_eq!(
            (p.safety, p.output, p.timeout_s),
            (Safety::WritesWorkspace, Output::TextReport, 5)
        );
    }

    #[test]
    fn missing_inputs_and_unknown_runs_are_errors() {
        let t = tool(MANIFEST);
        assert!(
            t.plan(None, &BTreeMap::new())
                .unwrap_err()
                .contains("--param prompt")
        );
        assert!(
            t.plan(Some("nope"), &BTreeMap::new())
                .unwrap_err()
                .contains("check, default")
        );
    }

    #[test]
    fn safety_is_enforced_before_anything_runs() {
        let t = tool(MANIFEST);
        let write = t
            .plan(
                None,
                &BTreeMap::from([("prompt".to_owned(), "x".to_owned())]),
            )
            .unwrap();
        let root = Path::new(".");
        assert!(
            execute(
                root,
                &write,
                Policy {
                    allow_write: true,
                    ..Policy::default()
                }
            )
            .unwrap_err()
            .contains("D80")
        );
        assert!(
            execute(
                root,
                &write,
                Policy {
                    trusted: true,
                    ..Policy::default()
                }
            )
            .unwrap_err()
            .contains("--allow-write")
        );
    }

    #[test]
    fn the_check_run_is_read_only_and_offline() {
        let t = tool(MANIFEST);
        assert_eq!(check_run(&t).unwrap().run, "check");
        let online =
            tool(&MANIFEST.replace(r#""timeout_s": 9}"#, r#""timeout_s": 9, "network": true}"#));
        assert!(check_run(&online).is_none());
    }

    #[test]
    fn honesty_signs() {
        assert!(NETWORK_SIGNS.is_match("import urllib.request\n"));
        assert!(NETWORK_SIGNS.is_match("subprocess.run([\"gh\", \"api\"])"));
        assert!(NETWORK_SIGNS.is_match("run([\"git\", \"push\"])"));
        assert!(!NETWORK_SIGNS.is_match("import json\nfrom pathlib import Path\n"));
        assert!(WRITE_SIGNS.is_match("Path(p).write_text(s)"));
        assert!(WRITE_SIGNS.is_match("open(out, \"w\", encoding=\"utf-8\")"));
        assert!(!WRITE_SIGNS.is_match("open(p, encoding=\"utf-8\").read()"));
        assert!(!WRITE_SIGNS.is_match("text.replace(a, b)"));
    }

    #[test]
    fn entries_resolve_beside_the_manifest() {
        assert_eq!(join("09-tools", "x.py"), "09-tools/x.py");
        assert_eq!(join("09-tools/sub", "../x.py"), "09-tools/x.py");
        assert_eq!(join("", "./x.py"), "x.py");
    }
}
