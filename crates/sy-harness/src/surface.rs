//! Surfaces (Stage H, H3; item 13, D120): every agent app reaches the same gate.
//!
//! The CLI is the gate. Each surface only calls it:
//!
//! - **A stop hook,** where an app has hooks (Claude Code's `Stop`): [`stop_hook`] gates the
//!   session's active run when the agent tries to finish. A failed verdict keeps the agent working,
//!   with what failed and what to read; a blocked one lets it stop and tells the person why.
//! - **The MCP server,** where an app takes MCP servers: [`Mcp`] answers `harness_find`,
//!   `harness_brief`, `harness_open`, `harness_gate`, `harness_escalate` and `harness_propose` over
//!   JSON-RPC on stdio (plan 09 §5.1's `harness.find` … with `_` for `.`, which some apps refuse
//!   in tool names). It can't stop an agent; the agent calls it.
//! - **A rules block,** where an app reads rules only: the Surface installer's block asks the agent
//!   to brief and gate (`sy-surface`). It can't stop an agent either.
//! - **CI,** the floor no surface skips: [`ci`] gates every run a workspace lists in its
//!   `harness-runs.json`.
//!
//! [`reach`] says, for each app in the catalog, which of these it gets and whether it can block
//! (HT8). Parity (HE10): every surface ends in [`crate::gate::gate`] with the same inputs, so it
//! gives the same verdict.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::brief::plan;
use crate::gate::{self, Approvals, Gate, RunRecord, Runs};
use crate::model::Harness;
use crate::resolve::Workspace;

/// What a surface gets, and whether it can stop an agent from finishing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reach {
    pub surface: String,
    pub label: String,
    /// `stop-hook`, `mcp`, `rules` or `none`.
    pub mechanism: String,
    pub can_block: bool,
    pub note: String,
}

/// Each app in the catalog: the strongest mechanism it accepts.
pub fn reach(catalog: &Value) -> Vec<Reach> {
    let mut out = Vec::new();
    for s in catalog["surfaces"].as_array().into_iter().flatten() {
        let accepts: Vec<&str> = s["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| r["accepts"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect();
        let has = |a: &str| accepts.contains(&a);
        let id = s["id"].as_str().unwrap_or("");
        // Only Claude Code's Stop hook answer is built and tested; other apps' hook formats differ.
        let (mechanism, can_block, note) = if has("hooks") && id == "claude-code" {
            (
                "stop-hook",
                true,
                "a stop hook gates the session's run; a fail keeps the agent working",
            )
        } else if has("hooks") && has("mcp") {
            (
                "mcp",
                false,
                "can't block yet: the agent calls harness_gate through the MCP server; a stop gate in this app's own hook format is later work; CI is the floor",
            )
        } else if has("mcp") {
            (
                "mcp",
                false,
                "can't block here: the agent calls harness_gate through the MCP server; CI is the floor",
            )
        } else if has("rules") {
            (
                "rules",
                false,
                "can't block here: the rules block asks the agent to run the gate; CI is the floor",
            )
        } else {
            ("none", false, "no way in: CI is the only gate")
        };
        out.push(Reach {
            surface: s["id"].as_str().unwrap_or("").to_owned(),
            label: s["label"].as_str().unwrap_or("").to_owned(),
            mechanism: mechanism.to_owned(),
            can_block,
            note: note.to_owned(),
        });
    }
    out
}

/// The run a session is working in: set by `sy harness start`, read by the stop hook.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Active {
    pub run: String,
    pub harness: String,
    pub evidence: String,
    pub mode: String,
}

fn active_path(runs: &Runs) -> PathBuf {
    runs.dir.join("active.json")
}

fn load_active(runs: &Runs) -> serde_json::Map<String, Value> {
    std::fs::read_to_string(active_path(runs))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_active(runs: &Runs, m: &serde_json::Map<String, Value>) -> Result<(), String> {
    std::fs::create_dir_all(&runs.dir).map_err(|e| e.to_string())?;
    std::fs::write(
        active_path(runs),
        serde_json::to_string_pretty(m).expect("serializes") + "\n",
    )
    .map_err(|e| e.to_string())
}

/// The active run for a session (`default` when the app gives none).
pub fn active(runs: &Runs, session: &str) -> Option<Active> {
    load_active(runs)
        .get(session)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
}

#[allow(clippy::too_many_arguments)]
/// Starts a run for a session: a run record with no attempt yet, made active, so the session's
/// stop hook gates it. Returns the run id.
pub fn start(
    h: &Harness,
    ws: &Workspace,
    runs: &Runs,
    session: &str,
    task: &str,
    evidence: &Path,
    mode: &str,
    now: &str,
) -> Result<String, String> {
    let p = plan(h, ws, task);
    let mut k = blake3::Hasher::new();
    k.update(p.key.key.as_bytes());
    k.update(session.as_bytes());
    k.update(now.as_bytes());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    k.update(&nanos.to_le_bytes());
    let run = format!("run-{}", &k.finalize().to_hex()[..16]);
    runs.save(&RunRecord {
        run: run.clone(),
        harness: h.id.clone(),
        harness_hash: h.hash(),
        task: p.key.task.clone(),
        // Its first gate attempt records the project, from the session's folder.
        project: None,
        item: None,
        attempts: Vec::new(),
        decisions: Default::default(),
        proposals: Vec::new(),
        evidence: Some(evidence.display().to_string()),
    })?;
    let mut m = load_active(runs);
    m.insert(
        session.to_owned(),
        serde_json::to_value(Active {
            run: run.clone(),
            harness: h.id.clone(),
            evidence: evidence.display().to_string(),
            mode: mode.to_owned(),
        })
        .expect("serializes"),
    );
    save_active(runs, &m)?;
    Ok(run)
}

/// Ends a session's run (it passed, or a person took it over).
pub fn finish(runs: &Runs, session: &str) -> Result<(), String> {
    let mut m = load_active(runs);
    if m.remove(session).is_some() {
        save_active(runs, &m)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
/// Gates one run the way every surface does: the harness the workspace uses for its id, the
/// reviewed hashes, ship or explore mode.
pub fn gate_run(
    root: &Path,
    ws: &Workspace,
    runs: &Runs,
    harness: &str,
    run: Option<&str>,
    task: &str,
    evidence: &Path,
    mode: &str,
    escape: Option<&str>,
    now: &str,
) -> Result<gate::Outcome, String> {
    let (h, _) = gate::harness_for(root, harness)?;
    let approvals = Approvals::load(&runs.dir);
    let project = std::env::current_dir()
        .ok()
        .and_then(|d| sy_session::home::project_of(root, &d));
    gate::gate(
        &Gate {
            harness: &h,
            ws,
            task,
            intent: None,
            evidence,
            mode,
            run,
            escape,
            project: project.as_ref(),
            approvals: &approvals,
            now,
            dry: false,
        },
        runs,
    )
}

/// The returned reading as short lines for an agent.
pub fn summary(o: &gate::Outcome) -> String {
    let v = &o.verdict;
    let mut s = format!(
        "Harness {} v{}, {} attempt {}: {}",
        v["harness"]["id"].as_str().unwrap_or(""),
        v["harness"]["version"],
        v["run"].as_str().unwrap_or(""),
        v["attempt"],
        v["result"].as_str().unwrap_or("")
    );
    if let Some(b) = v.get("blocked") {
        s.push_str(&format!(
            " ({}: {})",
            b["reason"].as_str().unwrap_or(""),
            b["note"].as_str().unwrap_or("")
        ));
    }
    for r in &o.returns {
        s.push_str(&format!(
            "\n- {} {}: {}",
            r.criterion, r.result, r.statement
        ));
        for w in &r.why {
            s.push_str(&format!("\n  why: {w}"));
        }
        for p in &r.read {
            s.push_str(&format!("\n  read: {p}"));
        }
    }
    s
}

/// Claude Code's `Stop` hook: reads the hook's JSON, gates the session's active run, and answers
/// in the hook's terms. `None` lets the agent stop with nothing said (no active run).
pub fn stop_hook(
    input: &Value,
    root: &Path,
    ws: &Workspace,
    runs: &Runs,
    now: &str,
) -> Result<Option<Value>, String> {
    let session = input["session_id"].as_str().unwrap_or("default");
    let Some(a) = active(runs, session).or_else(|| active(runs, "default")) else {
        return Ok(None);
    };
    let record = runs
        .load(&a.run)
        .ok_or_else(|| format!("no run {}", a.run))?;
    let o = gate_run(
        root,
        ws,
        runs,
        &a.harness,
        Some(&a.run),
        &record.task,
        Path::new(&a.evidence),
        &a.mode,
        None,
        now,
    )?;
    let result = o.verdict["result"].as_str().unwrap_or("");
    Ok(Some(match (result, a.mode.as_str()) {
        ("pass", _) => {
            finish(runs, session)?;
            json!({"systemMessage": format!("Harness gate passed: {}", summary(&o))})
        }
        ("fail", "ship") => json!({
            "decision": "block",
            "reason": format!("The harness gate failed; the work isn't done yet. Fix these, then finish again.\n{}", summary(&o)),
        }),
        // Blocked: a person decides. The agent may stop; the person is told why.
        _ => json!({"systemMessage": format!("Harness gate: {}", summary(&o))}),
    }))
}

/// One CI entry: a run a workspace lists in `harness-runs.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CiRun {
    pub harness: String,
    pub task: String,
    /// The evidence folder, relative to the workspace.
    pub evidence: String,
}

/// CI: gates every listed run in ship mode with a fresh run store. Returns each outcome; any
/// result other than pass fails the build.
pub fn ci(
    root: &Path,
    ws: &Workspace,
    runs: &Runs,
    list: &[CiRun],
    now: &str,
) -> Vec<(CiRun, Result<gate::Outcome, String>)> {
    list.iter()
        .map(|r| {
            let ev = root.join(&r.evidence);
            let o = if ev.starts_with(root) && !r.evidence.contains("..") {
                gate_run(
                    root, ws, runs, &r.harness, None, &r.task, &ev, "ship", None, now,
                )
            } else {
                Err(format!("{} is outside the workspace", r.evidence))
            };
            (r.clone(), o)
        })
        .collect()
}

/// Which harnesses a request is about: the library's and the workspace's own, scored by their
/// triggers and terms found in the request.
pub fn find(root: &Path, task: &str) -> Vec<(String, String, usize)> {
    let lower = task.to_lowercase();
    let mut ids: Vec<String> = crate::library::harnesses()
        .unwrap_or_default()
        .into_iter()
        .map(|h| h.id)
        .collect();
    if let Ok(rd) = std::fs::read_dir(root.join(gate::WORKSPACE_HARNESSES)) {
        for e in rd.flatten() {
            if let Some(id) = e.file_name().to_str().and_then(|n| n.strip_suffix(".json"))
                && !ids.iter().any(|i| i == id)
            {
                ids.push(id.to_owned());
            }
        }
    }
    let mut out: Vec<(String, String, usize)> = ids
        .into_iter()
        .filter_map(|id| gate::harness_for(root, &id).ok())
        .map(|(h, _)| {
            let score = h
                .scope
                .triggers
                .iter()
                .map(|t| {
                    if lower.contains(&t.to_lowercase()) {
                        3
                    } else {
                        0
                    }
                })
                .chain(
                    h.scope
                        .terms
                        .iter()
                        .map(|t| usize::from(lower.contains(&t.to_lowercase()))),
                )
                .sum();
            (h.id.clone(), h.title.clone(), score)
        })
        .filter(|x| x.2 > 0)
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    out
}

/// The MCP server's state: one workspace.
pub struct Mcp<'a> {
    pub root: &'a Path,
    pub ws: &'a Workspace,
    pub runs: &'a Runs,
    /// The workspace's proposal store, where a filed proposal waits for review.
    pub store: &'a sy_write::store::Store,
    pub now: fn() -> String,
}

fn tool(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {"type": "object", "properties": props, "required": required},
    })
}

/// The tools the server lists (plan 09 §5.1).
pub fn tools() -> Value {
    let s = |d: &str| json!({"type": "string", "description": d});
    json!([
        tool(
            "harness_find",
            "The harnesses that apply to a request, best first.",
            json!({"task": s("the request")}),
            &["task"]
        ),
        tool(
            "harness_brief",
            "Level 1 (the criteria and their checks) and Level 2 (what to read first) for a harness and a task.",
            json!({"id": s("the harness id"), "task": s("the request")}),
            &["id"]
        ),
        tool(
            "harness_open",
            "Level 3 for one criterion: its deeper reading and what's missing.",
            json!({"id": s("the harness id"), "criterion": s("c1, c2 …"), "task": s("the request")}),
            &["id", "criterion"]
        ),
        tool(
            "harness_gate",
            "Runs the harness's checks on the evidence folder and returns the verdict and what to fix. Ship mode is the default.",
            json!({"id": s("the harness id"), "evidence": s("the evidence folder"), "task": s("the request"), "run": s("an existing run to attempt again"), "mode": s("explore or ship")}),
            &["id", "evidence"]
        ),
        tool(
            "harness_escalate",
            "Stops honestly: the run becomes blocked for a person, with your reason.",
            json!({"id": s("the harness id"), "run": s("the run"), "evidence": s("the evidence folder"), "reason": s("why a person must decide")}),
            &["id", "run", "evidence", "reason"]
        ),
        tool(
            "harness_propose",
            "Proposes a change to a harness with the plan 09 §4.1 evidence; returned if a field is missing. It never changes the current run's verdict.",
            json!({"proposal": {"type": "object", "description": "harness, run, task, required, friction, change, proof"}}),
            &["proposal"]
        ),
    ])
}

impl Mcp<'_> {
    /// One tool call: text for the agent, and whether it's an error.
    pub fn call(&self, name: &str, args: &Value) -> (String, bool) {
        let s = |k: &str| args[k].as_str().unwrap_or("");
        let now = (self.now)();
        let result: Result<String, String> = (|| match name {
            "harness_find" => {
                let found = find(self.root, s("task"));
                Ok(if found.is_empty() {
                    "No harness applies to this request.".to_owned()
                } else {
                    found
                        .iter()
                        .map(|(id, title, _)| format!("{id}: {title}"))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
            }
            "harness_brief" | "harness_open" => {
                let (h, _) = gate::harness_for(self.root, s("id"))?;
                let p = plan(&h, self.ws, s("task"));
                if name == "harness_open" {
                    let d = p
                        .open(self.ws, s("criterion"))
                        .ok_or_else(|| format!("{} has no criterion {}", h.id, s("criterion")))?;
                    return Ok(serde_json::to_string_pretty(&d).expect("serializes"));
                }
                let b = p.brief(self.ws);
                let mut t = b.level1.clone();
                t.push_str("\n## Read first (Level 2)\n");
                for r in &b.level2 {
                    t.push_str(&format!("- {} ({})\n", r.path, r.for_criteria.join(", ")));
                }
                if !b.level3.is_empty() {
                    t.push_str(&format!(
                        "\nLevel 3 on demand (harness_open): {}\n",
                        b.level3.join(", ")
                    ));
                }
                Ok(t)
            }
            "harness_gate" | "harness_escalate" => {
                let mode = if s("mode").is_empty() {
                    "ship"
                } else {
                    s("mode")
                };
                let run = (!s("run").is_empty()).then(|| s("run"));
                let escape = (name == "harness_escalate").then(|| s("reason"));
                let o = gate_run(
                    self.root,
                    self.ws,
                    self.runs,
                    s("id"),
                    run,
                    s("task"),
                    Path::new(s("evidence")),
                    mode,
                    escape,
                    &now,
                )?;
                Ok(format!(
                    "{}\n\n{}",
                    summary(&o),
                    serde_json::to_string(&o.verdict).expect("serializes")
                ))
            }
            "harness_propose" => {
                let f: crate::propose::Filed = serde_json::from_value(args["proposal"].clone())
                    .map_err(|e| format!("the proposal: {e}"))?;
                let (h, _) = gate::harness_for(self.root, &f.harness)?;
                match crate::propose::file(&f, &h, self.ws, self.root, self.runs, self.store, &now)?
                {
                    crate::propose::Filing::Returned(missing) => {
                        Err(format!("Returned, not queued: {}", missing.join("; ")))
                    }
                    crate::propose::Filing::Held(why) => Ok(format!("Held: {why}")),
                    crate::propose::Filing::Saved {
                        id, title, flags, ..
                    } => Ok(format!(
                        "Saved {id} for review: {title}\nFlags: {}\nThe run keeps its verdict; a person applies or rejects the change.",
                        if flags.is_empty() {
                            "none".to_owned()
                        } else {
                            flags.join("; ")
                        }
                    )),
                }
            }
            _ => Err(format!("no tool {name}")),
        })();
        match result {
            Ok(t) => (t, false),
            Err(e) => (e, true),
        }
    }

    /// One JSON-RPC message; `None` for a notification.
    pub fn handle(&self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned()?;
        let method = msg["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" => json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "sy-harness", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Before work a harness covers, call harness_brief. Before saying it's done, call harness_gate; a fail or blocked verdict means it isn't done.",
            }),
            "ping" => json!({}),
            "tools/list" => json!({"tools": tools()}),
            "tools/call" => {
                let (text, is_error) = self.call(
                    msg["params"]["name"].as_str().unwrap_or(""),
                    &msg["params"]["arguments"],
                );
                json!({"content": [{"type": "text", "text": text}], "isError": is_error})
            }
            _ => {
                return Some(json!({"jsonrpc": "2.0", "id": id,
                    "error": {"code": -32601, "message": format!("no method {method}")}}));
            }
        };
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    /// Serves JSON-RPC, one message per line, until the input ends.
    pub fn serve(&self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let reply = match serde_json::from_str::<Value>(&line) {
                Ok(msg) => self.handle(&msg),
                Err(e) => Some(json!({"jsonrpc": "2.0", "id": null,
                    "error": {"code": -32700, "message": e.to_string()}})),
            };
            if let Some(r) = reply {
                writeln!(output, "{r}")?;
                output.flush()?;
            }
        }
        Ok(())
    }
}

/// What to add to an app's own settings so it reaches the gate: the stop hook and the MCP server
/// for an app with hooks, the MCP server for an app with MCP. The Surface installer writes rules
/// only; settings, hooks and MCP entries come with the agent bridge (Stage 5), so until then this
/// is shown for the person to add, never written.
pub fn setup(r: &Reach, root: &Path, sy: &str) -> String {
    let ws = root.display().to_string();
    let mcp =
        json!({"mcpServers": {"sy-harness": {"command": sy, "args": ["harness", "mcp", ws]}}});
    match r.mechanism.as_str() {
        "stop-hook" if r.surface == "claude-code" => {
            let hooks = json!({"hooks": {"Stop": [{"hooks": [{"type": "command",
                "command": format!("{sy} harness hook stop '{ws}'")}]}]}});
            format!(
                "{}: add to your settings.json, then start a run with `sy harness start`:\n{}\n\nAnd the MCP server:\n{}\n",
                r.label,
                serde_json::to_string_pretty(&hooks).expect("serializes"),
                serde_json::to_string_pretty(&mcp).expect("serializes")
            )
        }
        "stop-hook" | "mcp" => format!(
            "{}: add the MCP server to its MCP settings:\n{}\n",
            r.label,
            serde_json::to_string_pretty(&mcp).expect("serializes")
        ),
        "rules" => format!(
            "{}: the Surface installer's rules block asks the agent to brief and gate (`sy install {}`); it can't block.\n",
            r.label, r.surface
        ),
        _ => format!("{}: no way in; CI is the gate.\n", r.label),
    }
}
