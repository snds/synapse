//! The gate (Stage H, H2; items 8, 10 and 11): runs a harness's checks on the evidence a run hands
//! in, and writes the verdict.
//!
//! **Order (D119):** measured checks first, then judges, then people. Measured and person results
//! count; an advisory judge, an `attested` word and an `unbound` criterion are shown, never
//! counted. A `must` or `must-not` that fails fails the run; a `should` that fails is reported and
//! doesn't. A `must` the engine can't decide (no built-in check, a person not yet asked, a judge
//! not yet built) makes the run `blocked: needs-person`; missing evidence makes it
//! `blocked: missing-input`.
//!
//! **Runs:** one record per run, outside the workspace (`<state>/…runs/<run>.json`). Each gate call
//! on a run is an attempt; the same harness, checks and evidence as the last attempt reuse its
//! verdict. A fail on the attempt after the retry cap is `blocked: retry-cap`, and the run takes no
//! more attempts. `escape` is the agent's honest way out: `blocked: needs-person`, with its reason.
//! Explore mode reports; ship mode blocks (the caller's exit code, D121).
//!
//! **The tamper wall:** the verdict carries the harness's hash and every check's. A harness is
//! gated only as reviewed: the library's own, or a workspace copy whose hash an applied proposal
//! recorded ([`Approvals`]). Anything else, or a harness that changed in the middle of a run, is
//! refused with `blocked: harness-changed`, the note naming the hashes (HE7). No person's decision
//! can count on such a run: the criteria it would decide aren't the reviewed ones.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::brief::{Plan, plan};
use crate::checks::{self, Evidence};
use crate::model::{Check, Harness, JudgeStatus, Level};
use crate::resolve::{State, Workspace};

/// Where a workspace keeps its own harnesses (D139): `harnesses/<id>.json` at its root.
pub const WORKSPACE_HARNESSES: &str = "harnesses";

/// The reviewed hashes of a workspace's own harnesses, recorded when a harness proposal is applied.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Approvals {
    /// id → (version, hash) of each reviewed version.
    pub approved: BTreeMap<String, Vec<Approved>>,
    /// A workspace tool's name → the hashes a person trusted it at, to decide checks (D143).
    #[serde(default)]
    pub tools: BTreeMap<String, Vec<String>>,
    /// A workspace tool's name → the merged hashes whose intent lock held ([`crate::intent`]):
    /// trusted by the merge, without asking.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub merged: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Approved {
    pub version: u32,
    pub hash: String,
    pub at: String,
    /// The proposal that brought it in.
    pub proposal: String,
}

impl Approvals {
    /// Whether a tool is trusted at this hash: by a person, or by a merge whose intent held.
    pub fn trusts(&self, tool: &str, hash: &str) -> bool {
        [&self.tools, &self.merged]
            .iter()
            .any(|m| m.get(tool).is_some_and(|l| l.iter().any(|h| h == hash)))
    }

    pub fn load(runs: &Path) -> Approvals {
        std::fs::read_to_string(runs.join("approvals.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, runs: &Path) -> Result<(), String> {
        std::fs::create_dir_all(runs).map_err(|e| e.to_string())?;
        write_atomic(
            &runs.join("approvals.json"),
            &(serde_json::to_string_pretty(self).expect("serializes") + "\n"),
        )
    }

    /// Records a harness file an applied proposal wrote.
    pub fn record(&mut self, h: &Harness, proposal: &str, at: &str) {
        let list = self.approved.entry(h.id.clone()).or_default();
        let hash = h.hash();
        if !list.iter().any(|a| a.hash == hash) {
            list.push(Approved {
                version: h.version,
                hash,
                at: at.to_owned(),
                proposal: proposal.to_owned(),
            });
        }
    }
}

fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Which harness the gate uses for an id in a workspace: its own copy when it has one (D139),
/// else the library's. Returns the harness and where it came from.
pub fn harness_for(root: &Path, id: &str) -> Result<(Harness, String), String> {
    let own = root.join(WORKSPACE_HARNESSES).join(format!("{id}.json"));
    if own.is_file() {
        let text = std::fs::read_to_string(&own).map_err(|e| format!("{}: {e}", own.display()))?;
        let h = Harness::parse(&text).map_err(|e| format!("{}: {e}", own.display()))?;
        return Ok((h, format!("{WORKSPACE_HARNESSES}/{id}.json")));
    }
    let lib = crate::library::harnesses()?;
    lib.into_iter()
        .find(|h| h.id == id)
        .map(|h| (h, "the library".to_owned()))
        .ok_or_else(|| format!("no harness {id} in this workspace or the library"))
}

/// Why a harness can't be gated: its hash isn't a reviewed one.
pub fn tampered(h: &Harness, approvals: &Approvals) -> Option<String> {
    let hash = h.hash();
    let library = crate::library::harnesses().unwrap_or_default();
    if library.iter().any(|l| l.hash() == hash) {
        return None;
    }
    if approvals
        .approved
        .get(&h.id)
        .is_some_and(|l| l.iter().any(|a| a.hash == hash))
    {
        return None;
    }
    let reviewed: Vec<String> = library
        .iter()
        .filter(|l| l.id == h.id)
        .map(|l| format!("v{} {}", l.version, &l.hash()[..12]))
        .chain(
            approvals
                .approved
                .get(&h.id)
                .into_iter()
                .flatten()
                .map(|a| format!("v{} {}", a.version, &a.hash[..12])),
        )
        .collect();
    Some(format!(
        "harness {} v{} has hash {}, which no review approved (reviewed: {}): edited outside review",
        h.id,
        h.version,
        &hash[..12],
        if reviewed.is_empty() {
            "none".to_owned()
        } else {
            reviewed.join(", ")
        }
    ))
}

/// Reads a run's evidence folder: each `<name>.json` parsed, each `<name>.md` as text. Returns the
/// evidence, its hash (names and bytes, in name order) and each file's own hash.
pub fn read_evidence(dir: &Path) -> Result<(Evidence, String, BTreeMap<String, String>), String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    let mut ev = Evidence::new();
    let mut each = BTreeMap::new();
    let mut h = blake3::Hasher::new();
    for p in files {
        let (Some(stem), Some(ext)) = (
            p.file_stem().and_then(|s| s.to_str()),
            p.extension().and_then(|s| s.to_str()),
        ) else {
            continue;
        };
        let bytes = sy_model::text::read_capped(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let value = match ext {
            "json" => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?,
            "md" | "txt" => Value::String(text),
            _ => continue,
        };
        h.update(stem.as_bytes());
        h.update(&[0]);
        h.update(&bytes);
        h.update(&[0]);
        each.insert(stem.to_owned(), blake3::hash(&bytes).to_hex().to_string());
        ev.insert(stem.to_owned(), value);
    }
    Ok((ev, h.finalize().to_hex().to_string(), each))
}

/// A workspace tool that implements a check (D143): its hash covers its manifest, its entry, and
/// every other file in the manifest's folder and below, so an edit to any code the tool can run is a
/// different tool. Markdown, caches and hidden folders are left out: they never run.
pub fn tool_hash(root: &Path, t: &sy_check::tools::Tool) -> String {
    let files = tool_file_list(root, t);
    let mut h = blake3::Hasher::new();
    for rel in &files {
        h.update(rel.as_bytes());
        h.update(&[0]);
        h.update(&std::fs::read(root.join(rel)).unwrap_or_default());
        h.update(&[0]);
    }
    h.finalize().to_hex().to_string()
}

/// Every file a tool's hash covers, relative to the workspace, sorted: the manifest, the entry and
/// the manifest's `files` when it lists them, else every file in the manifest's folder and below.
pub fn tool_file_list(root: &Path, t: &sy_check::tools::Tool) -> Vec<String> {
    let mut files = vec![t.manifest_path.clone(), t.entry_path.clone()];
    let dir = Path::new(&t.manifest_path)
        .parent()
        .unwrap_or(Path::new(""));
    match &t.manifest.files {
        Some(listed) => files.extend(
            listed
                .iter()
                .map(|f| dir.join(f).to_string_lossy().replace('\\', "/")),
        ),
        None => tool_files(root, dir, &mut files),
    }
    files.sort();
    files.dedup();
    files
}

/// The files under `dir` (relative to `root`, `/`-separated) that a tool's hash covers.
fn tool_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "__pycache__" || name == "node_modules" {
            continue;
        }
        let rel = dir.join(&name);
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            tool_files(root, &rel, out);
        } else if kind.is_file() && !name.ends_with(".md") && !name.ends_with(".pyc") {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// How a check id is decided here.
pub enum Bound<'a> {
    /// The engine's own check.
    BuiltIn(&'static checks::Check),
    /// A workspace tool a person trusted at this hash.
    Tool(&'a sy_check::tools::Tool, String),
    /// A workspace tool implements it, but no one trusted this version.
    Untrusted(&'a sy_check::tools::Tool, String),
    None,
}

/// Binds a check id: a built-in first, else a workspace tool whose manifest lists it in
/// `implements` (item 8's workspace half).
pub fn bind<'a>(ws: &'a Workspace, approvals: &Approvals, id: &str) -> Bound<'a> {
    if let Some(k) = checks::bind(id) {
        return Bound::BuiltIn(k);
    }
    let Some(t) = ws
        .tools
        .iter()
        .find(|t| t.manifest.implements.iter().any(|i| i == id))
    else {
        return Bound::None;
    };
    let hash = tool_hash(&ws.root, t);
    if approvals.trusts(&t.manifest.name, &hash) {
        Bound::Tool(t, hash)
    } else {
        Bound::Untrusted(t, hash)
    }
}

/// Every workspace tool that implements a check id, with its hash and whether it's trusted.
pub fn workspace_checks(
    ws: &Workspace,
    approvals: &Approvals,
) -> Vec<(String, Vec<String>, String, bool)> {
    ws.tools
        .iter()
        .filter(|t| !t.manifest.implements.is_empty())
        .map(|t| {
            let hash = tool_hash(&ws.root, t);
            let trusted = approvals.trusts(&t.manifest.name, &hash);
            (
                t.manifest.name.clone(),
                t.manifest.implements.clone(),
                hash,
                trusted,
            )
        })
        .collect()
}

/// Records that a person trusts a workspace tool, at its current hash, to decide the checks it
/// implements. The caller makes sure a person is deciding (D140).
pub fn trust_tool(ws: &Workspace, runs: &Runs, name: &str) -> Result<String, String> {
    let t = ws
        .tools
        .iter()
        .find(|t| t.manifest.name == name)
        .ok_or_else(|| format!("no tool {name} in this workspace"))?;
    if t.manifest.implements.is_empty()
        && !t.manifest.run.contains_key(BEFORE_COMMIT)
        && name != EXTERNALS
    {
        return Err(format!(
            "{name} implements no check, has no `{BEFORE_COMMIT}` run, and isn't the workspace's {EXTERNALS} manager"
        ));
    }
    let hash = tool_hash(&ws.root, t);
    let mut a = Approvals::load(&runs.dir);
    let list = a.tools.entry(name.to_owned()).or_default();
    if !list.contains(&hash) {
        list.push(hash.clone());
    }
    a.save(&runs.dir)?;
    Ok(hash)
}

/// The workspace's externals manager (D108): the app runs it, for the Integrations screen, only
/// while a person trusts it at its current hash (D206).
pub const EXTERNALS: &str = "externals";

/// The run a workspace tool declares to bring the workspace's generated files up to date before a
/// commit (D191): a fix that edits skills commits with the registry rebuilt to match, so the
/// workspace's own commit hooks accept it.
pub const BEFORE_COMMIT: &str = "before-commit";

/// One tool's `before-commit` run, and whether a person trusted the tool at its current hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BeforeCommit {
    pub tool: String,
    pub hash: String,
    pub trusted: bool,
}

/// The workspace's `before-commit` runs, by tool.
pub fn before_commit_steps(ws: &Workspace, runs: &Runs) -> Vec<BeforeCommit> {
    let approvals = Approvals::load(&runs.dir);
    ws.tools
        .iter()
        .filter(|t| t.manifest.run.contains_key(BEFORE_COMMIT))
        .map(|t| {
            let hash = tool_hash(&ws.root, t);
            BeforeCommit {
                tool: t.manifest.name.clone(),
                trusted: approvals.trusts(&t.manifest.name, &hash),
                hash,
            }
        })
        .collect()
}

/// Runs each trusted `before-commit` run, in a minimal environment and within its timeout. A tool
/// no one trusted at its current hash is never run: Err names it and how to trust it, so the
/// commit waits rather than running code a person hasn't approved (D191).
pub fn run_before_commit(ws: &Workspace, runs: &Runs) -> Result<Vec<String>, String> {
    let mut ran = Vec::new();
    for step in before_commit_steps(ws, runs) {
        if !step.trusted {
            return Err(format!(
                "{} prepares the workspace before a commit, but no one trusted it at its current version; trust it in a terminal: sy harness trust-tool <workspace> {}",
                step.tool, step.tool
            ));
        }
        let Some(t) = ws.tools.iter().find(|t| t.manifest.name == step.tool) else {
            continue;
        };
        let plan = t.plan(Some(BEFORE_COMMIT), &BTreeMap::new())?;
        let policy = sy_check::tools::Policy {
            allow_write: true,
            trusted: true,
            minimal_env: true,
        };
        let r = sy_check::tools::execute(&ws.root, &plan, policy)?;
        if r.timed_out {
            return Err(format!("{} timed out preparing the commit", step.tool));
        }
        if r.exit_code != Some(0) {
            let last = r
                .stderr
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .to_owned();
            return Err(format!(
                "{} couldn't prepare the commit (exit {:?}){}",
                step.tool,
                r.exit_code,
                if last.is_empty() {
                    String::new()
                } else {
                    format!(": {last}")
                }
            ));
        }
        ran.push(step.tool);
    }
    Ok(ran)
}

/// Withdraws every trust a person gave a workspace tool, so its checks go to a person again.
/// Returns how many trusted hashes were removed. It only tightens the gate, so it needs no
/// terminal: an agent may suspend a tool on its owner's word, never trust one.
pub fn revoke_tool(runs: &Runs, name: &str) -> Result<usize, String> {
    let mut a = Approvals::load(&runs.dir);
    let n = a.tools.remove(name).map(|l| l.len()).unwrap_or(0)
        + a.merged.remove(name).map(|l| l.len()).unwrap_or(0);
    if n > 0 {
        a.save(&runs.dir)?;
    }
    Ok(n)
}

/// Runs a trusted workspace tool's run for one check: the run named after the check id, else
/// `gate`, with `{evidence}` and `{threshold}` filled in. Read-only, no network, a minimal
/// environment. Exit 0 passes, 1 fails, anything else is unknown.
fn run_tool(
    ws: &Workspace,
    t: &sy_check::tools::Tool,
    id: &str,
    evidence: &Path,
    threshold: Option<&Value>,
) -> (String, Option<String>) {
    let run = if t.manifest.run.contains_key(id) {
        id
    } else {
        "gate"
    };
    // Files the run names inside the evidence folder must be there: a tool that crashes on a
    // missing file would otherwise read as a fail.
    let raw: Vec<String> = match t.manifest.run.get(run) {
        Some(sy_check::tools::RunSpec::Args(a)) => a.clone(),
        Some(sy_check::tools::RunSpec::Full { args, .. }) => args.clone(),
        None => Vec::new(),
    };
    let lacking: Vec<String> = raw
        .iter()
        .filter_map(|a| a.strip_prefix("{evidence}/"))
        .filter(|rel| !evidence.join(rel).exists())
        .map(str::to_owned)
        .collect();
    if !lacking.is_empty() {
        return (
            "not-run".to_owned(),
            Some(format!("missing evidence: {}", lacking.join(", "))),
        );
    }
    let mut values = BTreeMap::new();
    values.insert("evidence".to_owned(), evidence.display().to_string());
    if let Some(v) = threshold {
        values.insert(
            "threshold".to_owned(),
            v.as_str().map_or_else(|| v.to_string(), str::to_owned),
        );
    }
    let plan = match t.plan(Some(run), &values) {
        Ok(p) => p,
        Err(e) => return ("unknown".to_owned(), Some(e)),
    };
    let policy = sy_check::tools::Policy {
        allow_write: false,
        trusted: true,
        minimal_env: true,
    };
    match sy_check::tools::execute(&ws.root, &plan, policy) {
        Err(e) => ("unknown".to_owned(), Some(e)),
        Ok(r) => {
            let tail = |s: &str| {
                s.lines()
                    .rev()
                    .filter(|l| !l.trim().is_empty())
                    .take(3)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join(" / ")
            };
            match (r.timed_out, r.exit_code) {
                (false, Some(0)) => ("pass".to_owned(), None),
                (false, Some(1)) => (
                    "fail".to_owned(),
                    Some(format!(
                        "{}: {}",
                        t.manifest.name,
                        tail(&format!("{}\n{}", r.stdout, r.stderr))
                    )),
                ),
                (true, _) => (
                    "unknown".to_owned(),
                    Some(format!("{} timed out", t.manifest.name)),
                ),
                (_, code) => (
                    "unknown".to_owned(),
                    Some(format!(
                        "{} exited {:?}: {}",
                        t.manifest.name,
                        code,
                        tail(&r.stderr)
                    )),
                ),
            }
        }
    }
}

/// A person's decision on one criterion of one run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub result: String,
    pub by: String,
    pub at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One attempt on a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    pub attempt: u32,
    /// The plan key, the evidence hash and the check hashes: the same key reuses the verdict.
    pub key: String,
    pub verdict: Value,
}

/// A run's record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    pub run: String,
    pub harness: String,
    pub harness_hash: String,
    pub task: String,
    /// The project the run is for, as its baton's path (plan 14 §12.3): from the session's
    /// work-list item, else from the working folder. None for a run outside any project, and for
    /// runs written before the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The work-list item the run was for, when its session named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(default)]
    pub attempts: Vec<Attempt>,
    #[serde(default)]
    pub decisions: BTreeMap<String, Decision>,
    #[serde(default)]
    pub proposals: Vec<String>,
    /// The evidence folder of the latest attempt, so a proposal can be replayed against it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
}

impl RunRecord {
    /// The criteria of its latest attempt that wait on a person (plan 14 §12.3: a run's ask): held
    /// as `needs-person`, not run, decided only by a person (or a measured check no trusted tool
    /// decides here), `must` or `must-not`, and not yet decided. None when the harness changed, or
    /// for a run gated before that reason, whose every criterion carries the refusal: the gate
    /// refuses it whatever you decide. The Harnesses screen's `waitingOnYou` says the same.
    pub fn waiting_on_person(&self) -> Vec<String> {
        let Some(v) = self.attempts.last().map(|a| &a.verdict) else {
            return Vec::new();
        };
        let criteria = v["criteria"].as_array().map_or(&[][..], Vec::as_slice);
        let refused = !criteria.is_empty()
            && criteria
                .iter()
                .all(|c| c["note"] == "not run: the harness isn't the reviewed one");
        if v["result"] != "blocked"
            || v.pointer("/blocked/reason") != Some(&json!("needs-person"))
            || refused
        {
            return Vec::new();
        }
        criteria
            .iter()
            .filter(|c| c["result"] == "not-run")
            .filter(|c| {
                c["class"] == "person" || (c["class"] == "measured" && c["counted"] != true)
            })
            .filter(|c| c["level"] != "should")
            .filter_map(|c| c["id"].as_str())
            .filter(|id| !self.decisions.contains_key(*id))
            .map(str::to_owned)
            .collect()
    }
}

/// A workspace's run records, in its state folder.
pub struct Runs {
    pub dir: PathBuf,
}

impl Runs {
    pub fn at(dir: &Path) -> Runs {
        Runs {
            dir: dir.to_path_buf(),
        }
    }

    fn path(&self, run: &str) -> PathBuf {
        self.dir.join(format!("{run}.json"))
    }

    pub fn load(&self, run: &str) -> Option<RunRecord> {
        if !valid_run(run) {
            return None;
        }
        std::fs::read_to_string(self.path(run))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
    }

    pub fn save(&self, r: &RunRecord) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        write_atomic(
            &self.path(&r.run),
            &(serde_json::to_string_pretty(r).expect("serializes") + "\n"),
        )
    }

    /// Every run record, newest file name last.
    pub fn list(&self) -> Vec<RunRecord> {
        let mut v: Vec<RunRecord> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.starts_with("run-") && n.ends_with(".json"))
            })
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .filter_map(|t| serde_json::from_str(&t).ok())
            .collect();
        v.sort_by(|a, b| a.run.cmp(&b.run));
        v
    }
}

fn valid_run(run: &str) -> bool {
    run.len() >= 8
        && run.len() <= 68
        && run.starts_with("run-")
        && run[4..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// What the gate is asked to do.
pub struct Gate<'a> {
    pub harness: &'a Harness,
    pub ws: &'a Workspace,
    pub task: &'a str,
    pub intent: Option<&'a str>,
    pub evidence: &'a Path,
    /// `explore` or `ship`.
    pub mode: &'a str,
    /// An existing run to attempt again; a new run when none.
    pub run: Option<&'a str>,
    /// Take the escape hatch with this reason.
    pub escape: Option<&'a str>,
    /// The project the run is for, and the item, as [`sy_session::home::project_of`] finds them;
    /// kept by the run once set.
    pub project: Option<&'a sy_session::home::Belongs>,
    pub approvals: &'a Approvals,
    pub now: &'a str,
    /// Decide without saving or reusing, and without the tamper wall: a proposal's replay of the
    /// proposer's own run against the changed harness (self-interest, §4.1).
    pub dry: bool,
}

/// One criterion that didn't pass, and what to read before retrying (plan 09 §4, step 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Return {
    pub criterion: String,
    pub level: Level,
    pub statement: String,
    pub result: String,
    pub why: Vec<String>,
    /// The criterion's supply here, to read before the retry.
    pub read: Vec<String>,
    /// What this workspace can't supply for it.
    pub missing: Vec<String>,
}

/// The gate's answer: the verdict, what to fix, and whether it was reused.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    pub verdict: Value,
    pub returns: Vec<Return>,
    pub reused: bool,
    /// Ship mode and a result other than pass: the caller blocks.
    pub blocks: bool,
}

fn new_run(p: &Plan, now: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut h = blake3::Hasher::new();
    h.update(p.key.key.as_bytes());
    h.update(now.as_bytes());
    h.update(&std::process::id().to_le_bytes());
    h.update(&nanos.to_le_bytes());
    h.update(&SEQ.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    format!("run-{}", &h.finalize().to_hex()[..16])
}

fn level_str(l: Level) -> &'static str {
    match l {
        Level::Must => "must",
        Level::MustNot => "must-not",
        Level::Should => "should",
    }
}

/// Runs the gate, saves the attempt and returns the verdict.
pub fn gate(g: &Gate, runs: &Runs) -> Result<Outcome, String> {
    let h = g.harness;
    let existing = match g.run {
        Some(r) if !valid_run(r) => return Err(format!("{r} isn't a run id (run-…)")),
        Some(r) => Some(
            runs.load(r)
                .ok_or_else(|| format!("no run {r} in this workspace"))?,
        ),
        None => None,
    };
    // A retry keeps its run's task unless it names one.
    let task = match (&existing, g.task.trim()) {
        (Some(r), "") => r.task.clone(),
        _ => g.task.to_owned(),
    };
    let p = plan(h, g.ws, &task);
    let (evidence, evidence_hash, each) = read_evidence(g.evidence)?;
    let run_id = match g.run {
        Some(r) => r.to_owned(),
        None => new_run(&p, g.now),
    };
    let mut record = existing.unwrap_or(RunRecord {
        run: run_id.clone(),
        harness: h.id.clone(),
        harness_hash: h.hash(),
        task: p.key.task.clone(),
        project: None,
        item: None,
        attempts: Vec::new(),
        decisions: BTreeMap::new(),
        proposals: Vec::new(),
        evidence: None,
    });
    if record.project.is_none()
        && let Some(b) = g.project
    {
        record.project = Some(b.project.clone());
        record.item = b.item.clone();
    }
    if record.harness != h.id && !g.dry {
        return Err(format!(
            "{run_id} is a run of {}, not {}",
            record.harness, h.id
        ));
    }
    let attempt = record.attempts.len() as u32 + 1;
    let check_hashes: Vec<String> = h
        .criteria
        .iter()
        .filter_map(|c| match &c.check {
            Check::Measured { check, .. } => match bind(g.ws, g.approvals, check) {
                Bound::BuiltIn(k) => Some(k.hash()),
                Bound::Tool(_, h) | Bound::Untrusted(_, h) => Some(h),
                Bound::None => None,
            },
            _ => None,
        })
        .collect();
    let mut k = blake3::Hasher::new();
    for part in [
        p.key.key.as_str(),
        evidence_hash.as_str(),
        g.mode,
        g.escape.unwrap_or(""),
    ]
    .into_iter()
    .chain(check_hashes.iter().map(String::as_str))
    {
        k.update(part.as_bytes());
        k.update(&[0]);
    }
    let decisions_json = serde_json::to_string(&record.decisions).expect("serializes");
    k.update(decisions_json.as_bytes());
    // Whether the harness is a reviewed one: a later approval means a fresh attempt.
    k.update(&[u8::from(tampered(h, g.approvals).is_some())]);
    let key = k.finalize().to_hex().to_string();

    // The last attempt's verdict stands when nothing changed, and a capped run takes no more.
    if let Some(last) = record.attempts.last().filter(|_| !g.dry) {
        let capped = last.verdict.pointer("/blocked/reason") == Some(&json!("retry-cap"));
        if last.key == key || capped {
            let returns = returns_for(&last.verdict, h, &p);
            return Ok(Outcome {
                blocks: g.mode == "ship" && last.verdict["result"] != "pass",
                verdict: last.verdict.clone(),
                returns,
                reused: true,
            });
        }
    }

    let tamper = (!g.dry)
        .then(|| tampered(h, g.approvals))
        .flatten()
        .or_else(|| {
            if g.dry {
                return None;
            }
            (record.harness_hash != h.hash()).then(|| {
                format!(
                    "harness {} changed during {run_id}: hash {} at the start, {} now",
                    h.id,
                    &record.harness_hash[..12],
                    &h.hash()[..12]
                )
            })
        });

    let mut criteria = Vec::new();
    // (criterion, why) for each decided-against or undecidable must.
    let mut failed_must = false;
    let mut missing_input = Vec::new();
    let mut needs_person = Vec::new();
    for c in &h.criteria {
        let binding_must = c.level != Level::Should;
        let mut r = json!({"id": c.id, "level": level_str(c.level)});
        let decision = record.decisions.get(&c.id);
        let (class, result, counted, note, check_ref): (
            &str,
            String,
            bool,
            Option<String>,
            Option<Value>,
        ) = if tamper.is_some() {
            (
                "measured",
                "not-run".to_owned(),
                false,
                Some("not run: the harness isn't the reviewed one".to_owned()),
                None,
            )
        } else if let Some(d) = decision {
            (
                "person",
                d.result.clone(),
                true,
                Some(format!("decided by the {} at {}", d.by, d.at)),
                None,
            )
        } else {
            match &c.check {
                Check::Measured { check, threshold } => match bind(g.ws, g.approvals, check) {
                    Bound::None => (
                        "measured",
                        "not-run".to_owned(),
                        false,
                        Some(format!(
                            "no built-in check `{check}` and no workspace tool implements it; a person decides"
                        )),
                        None,
                    ),
                    Bound::Untrusted(t, hash) => (
                        "measured",
                        "not-run".to_owned(),
                        false,
                        Some(format!(
                            "{} implements `{check}`, but no one trusted it at hash {} (`sy harness trust-tool`); a person decides",
                            t.manifest.name,
                            &hash[..12]
                        )),
                        None,
                    ),
                    Bound::Tool(t, hash) => {
                        let (result, note) =
                            run_tool(g.ws, t, check, g.evidence, threshold.as_ref());
                        let cref = Some(json!({"id": check, "hash": hash}));
                        ("measured", result, true, note, cref)
                    }
                    Bound::BuiltIn(k) => {
                        let lacking: Vec<&str> = k
                            .reads
                            .iter()
                            .copied()
                            .filter(|n| !evidence.contains_key(*n))
                            .collect();
                        let cref = Some(json!({"id": check, "hash": k.hash()}));
                        if !lacking.is_empty() {
                            (
                                "measured",
                                "not-run".to_owned(),
                                true,
                                Some(format!("missing evidence: {}", lacking.join(", "))),
                                cref,
                            )
                        } else {
                            let o = k.run(&evidence, threshold.as_ref());
                            let note = (!o.problems.is_empty()).then(|| o.problems.join("; "));
                            ("measured", o.result, true, note, cref)
                        }
                    }
                },
                Check::Judged { calibration, .. } => {
                    r["judge"] = json!({"status": match calibration.status {
                        JudgeStatus::Advisory => "advisory",
                        JudgeStatus::Counting => "counting",
                    }});
                    (
                        "judged",
                        "not-run".to_owned(),
                        false,
                        Some(
                            "a judge decides this once judges are built; shown, not counted"
                                .to_owned(),
                        ),
                        None,
                    )
                }
                Check::Person { who } => (
                    "person",
                    "not-run".to_owned(),
                    true,
                    Some(format!("waits for the {who}'s decision")),
                    None,
                ),
                Check::Unbound { note } => (
                    "unbound",
                    "not-run".to_owned(),
                    false,
                    Some(note.clone()),
                    None,
                ),
            }
        };
        if binding_must && tamper.is_none() {
            match (class, result.as_str(), counted) {
                (_, "fail", true) => failed_must = true,
                ("measured", "not-run", true) => missing_input.push(c.id.clone()),
                ("measured", "unknown", true) => missing_input.push(c.id.clone()),
                ("measured", "not-run", false) | ("person", "not-run", _) => {
                    needs_person.push(c.id.clone());
                }
                ("judged", _, _) if matches!(&c.check, Check::Judged { calibration, .. } if calibration.status == JudgeStatus::Counting) =>
                {
                    needs_person.push(c.id.clone());
                }
                _ => {}
            }
        }
        r["class"] = json!(class);
        r["result"] = json!(result);
        r["counted"] = json!(counted);
        if let Some(cr) = check_ref {
            r["check"] = cr;
        }
        if !c.evidence.is_empty() {
            r["evidence"] = json!(
                c.evidence
                    .iter()
                    .filter(|e| evidence.contains_key(*e))
                    .map(|e| json!({"kind": e, "ref": e, "hash": each[e]}))
                    .collect::<Vec<_>>()
            );
        }
        if let Some(n) = note {
            r["note"] = json!(truncate(&n, 300));
        }
        criteria.push(r);
    }

    let (result, blocked): (&str, Option<(String, String)>) = if let Some(t) = &tamper {
        ("blocked", Some(("harness-changed".to_owned(), t.clone())))
    } else if let Some(reason) = g.escape {
        (
            "blocked",
            Some((
                "needs-person".to_owned(),
                format!("the agent stopped: {reason}"),
            )),
        )
    } else if failed_must {
        if attempt > h.policy.retry_cap as u32 {
            (
                "blocked",
                Some((
                    "retry-cap".to_owned(),
                    format!(
                        "failed {attempt} times; the cap is {} retries",
                        h.policy.retry_cap
                    ),
                )),
            )
        } else {
            ("fail", None)
        }
    } else if !missing_input.is_empty() {
        (
            "blocked",
            Some((
                "missing-input".to_owned(),
                format!("evidence missing for {}", missing_input.join(", ")),
            )),
        )
    } else if !needs_person.is_empty() {
        (
            "blocked",
            Some((
                "needs-person".to_owned(),
                format!("a person decides {}", needs_person.join(", ")),
            )),
        )
    } else {
        ("pass", None)
    };

    let mut verdict = json!({
        "type": "verdict",
        "run": run_id,
        "harness": {"id": h.id, "version": h.version, "hash": h.hash()},
        "workspace": {"index_hash": p.key.index_hash},
        "task": {"request": if p.key.task.is_empty() { "(no task given)".to_owned() } else { truncate(&p.key.task, 500) }},
        "mode": g.mode,
        "attempt": attempt,
        "retry_cap": h.policy.retry_cap,
        "result": result,
        "criteria": criteria,
        "at": g.now,
    });
    if let Some(i) = g.intent {
        verdict["task"]["intent"] = json!(truncate(i, 200));
    }
    if let Some((reason, note)) = blocked {
        verdict["blocked"] = json!({"reason": reason, "note": truncate(&note, 300)});
    }
    let gaps: Vec<Value> = p
        .resolution
        .criteria
        .iter()
        .flat_map(|c| {
            c.supply
                .iter()
                .filter(|b| b.state == State::Gap)
                .map(move |b| json!({"criterion": c.id, "selector": b.selector}))
        })
        .collect();
    if !gaps.is_empty() {
        verdict["supply_gaps"] = json!(gaps);
    }
    if !record.proposals.is_empty() {
        verdict["proposals"] = json!(record.proposals);
    }
    let schemas = sy_model::schema::Schemas::load()?;
    schemas
        .validate("verdict", &verdict)
        .map_err(|e| format!("the verdict doesn't fit its schema: {}", e.join("; ")))?;

    if g.dry {
        return Ok(Outcome {
            blocks: g.mode == "ship" && result != "pass",
            returns: returns_for(&verdict, h, &p),
            verdict,
            reused: false,
        });
    }
    record.attempts.push(Attempt {
        attempt,
        key,
        verdict: verdict.clone(),
    });
    record.evidence = Some(g.evidence.display().to_string());
    runs.save(&record)?;
    let returns = returns_for(&verdict, h, &p);
    Ok(Outcome {
        blocks: g.mode == "ship" && result != "pass",
        verdict,
        returns,
        reused: false,
    })
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        s.chars().take(n - 1).collect::<String>() + "…"
    }
}

fn returns_for(verdict: &Value, h: &Harness, p: &Plan) -> Vec<Return> {
    let mut out = Vec::new();
    for r in verdict["criteria"].as_array().into_iter().flatten() {
        let result = r["result"].as_str().unwrap_or("");
        if result == "pass" || r["class"] == "unbound" || r["class"] == "judged" {
            continue;
        }
        let id = r["id"].as_str().unwrap_or("");
        let Some(c) = h.criteria.iter().find(|c| c.id == id) else {
            continue;
        };
        let supply = p.resolution.criteria.iter().find(|s| s.id == id);
        let read = supply
            .into_iter()
            .flat_map(|s| s.supply.iter())
            .filter(|b| b.state == State::Resolved)
            .flat_map(|b| b.paths.iter().cloned())
            .collect::<Vec<_>>();
        let missing = supply
            .into_iter()
            .flat_map(|s| s.supply.iter())
            .filter(|b| b.state == State::Gap)
            .map(|b| b.note.clone())
            .collect();
        let mut read_unique = Vec::new();
        for x in read {
            if !read_unique.contains(&x) {
                read_unique.push(x);
            }
        }
        out.push(Return {
            criterion: id.to_owned(),
            level: c.level,
            statement: c.statement.clone(),
            result: result.to_owned(),
            why: r["note"]
                .as_str()
                .map(|n| n.split("; ").map(str::to_owned).collect())
                .unwrap_or_default(),
            read: read_unique,
            missing,
        });
    }
    out
}

/// Records a person's decision on one criterion of a run. The caller makes sure a person is
/// deciding (the CLI asks at a terminal; the app asks in review).
pub fn decide(
    runs: &Runs,
    run: &str,
    criterion: &str,
    result: &str,
    by: &str,
    now: &str,
    note: Option<&str>,
) -> Result<(), String> {
    if !matches!(result, "pass" | "fail") {
        return Err("a decision is pass or fail".to_owned());
    }
    let mut r = runs.load(run).ok_or_else(|| format!("no run {run}"))?;
    let known = r.attempts.last().is_some_and(|a| {
        a.verdict["criteria"]
            .as_array()
            .is_some_and(|c| c.iter().any(|x| x["id"] == criterion))
    });
    if !known {
        return Err(format!("{run} has no criterion {criterion}"));
    }
    // A run gated against an unreviewed harness can't pass on a person's word (HE7).
    if r.attempts
        .last()
        .and_then(|a| a.verdict.pointer("/blocked/reason"))
        == Some(&json!("harness-changed"))
    {
        return Err(format!(
            "{run} is held because its harness isn't the reviewed one; a decision can't count until a review approves the change"
        ));
    }
    r.decisions.insert(
        criterion.to_owned(),
        Decision {
            result: result.to_owned(),
            by: by.to_owned(),
            at: now.to_owned(),
            note: note.map(str::to_owned),
        },
    );
    runs.save(&r)
}
