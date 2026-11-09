//! Import, run by the service for the Import screen (Stage 3 item 6).
//!
//! - **Prepare:** a read-only snapshot of the source, its inventory, the baseline and the
//!   pre-pass, then the scan's packets and its expected cost. In the background; an `import`
//!   event says when it's ready.
//! - **Scan:** only when the app sends back the expected tokens it showed you (U8), and one scan at
//!   a time. Each pass is announced as it ends; the assembly and the deny-list gate follow.
//! - **Review:** each finding accepted, edited or rejected, kept beside the scan.
//! - **Write:** a copy of the snapshot into a new, empty folder you pick (D103), with the accepted
//!   rule findings' mechanical fixes applied, then scored against the snapshot and its baseline.
//!
//! Everything lives in `imports/<id>/` in the app's data folder, which is never a workspace and
//! never in git: the snapshot, the scan's raw findings, the review and `import.json`, the state.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sy_plan::prepass::Packet;
use sy_plan::scan::{self, Estimate, PassJob, PassResult, RuleFinding};

/// Who hears that an import changed: the API's broadcast.
type Notify = Box<dyn Fn(&str, Value) + Send + Sync>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PassState {
    pub pass: String,
    pub label: String,
    pub files: usize,
    /// `waiting`, `running`, or a [`PassResult`]'s state.
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
}

/// One import, as the screen shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ImportInfo {
    pub id: String,
    pub source: String,
    pub name: String,
    pub created: String,
    /// `preparing`, `ready`, `scanning`, `scanned`, `written` or `failed`.
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialect: Option<sy_plan::dialect::Detected>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepass: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<Estimate>,
    #[serde(default)]
    pub passes: Vec<PassState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<scan::Summary>,
    /// What the deny-list gate did with the summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<Value>,
    /// The fix-back branch, once made (item 13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixback: Option<Value>,
}

/// One scorecard from a write, for Health → Create and import.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreRow {
    pub import: String,
    pub name: String,
    pub source: String,
    /// When it was scored (from its file name, `score-YYYYMMDD-HHMMSS.json`).
    pub at: String,
    pub output: String,
    pub passed: usize,
    pub failed: Vec<String>,
    pub tracked: usize,
}

/// A review decision on one finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    /// `accept`, `edit` or `reject`.
    pub decision: String,
    /// The edited fix, for `edit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub at: String,
}

/// The imports, and who to tell when one changes.
pub struct Imports {
    root: PathBuf,
    /// The agent program, when not found on the `PATH` (tests use a stand-in).
    agent: Mutex<Option<PathBuf>>,
    notify: Mutex<Option<Notify>>,
    /// The import whose scan is running: one at a time.
    scanning: Mutex<Option<String>>,
    lock: Mutex<()>,
}

impl std::fmt::Debug for Imports {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Imports")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Default for Imports {
    fn default() -> Self {
        Imports::new(
            crate::settings::data_dir()
                .unwrap_or_else(std::env::temp_dir)
                .join("imports"),
        )
    }
}

fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Imports {
    pub fn new(root: PathBuf) -> Imports {
        Imports {
            root,
            agent: Mutex::new(None),
            notify: Mutex::new(None),
            scanning: Mutex::new(None),
            lock: Mutex::new(()),
        }
    }

    /// Runs passes with `program` instead of Claude Code (tests).
    pub fn with_agent(self, program: PathBuf) -> Imports {
        if let Ok(mut a) = self.agent.lock() {
            *a = Some(program);
        }
        self
    }

    /// Where a change is announced: the API's broadcast, once the server is up.
    pub fn on_change(&self, f: impl Fn(&str, Value) + Send + Sync + 'static) {
        if let Ok(mut n) = self.notify.lock() {
            *n = Some(Box::new(f));
        }
    }

    fn dir(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(format!("no import named {id}"));
        }
        Ok(self.root.join(id))
    }

    pub fn get(&self, id: &str) -> Result<ImportInfo, String> {
        let p = self.dir(id)?.join("import.json");
        let t = std::fs::read_to_string(&p).map_err(|_| format!("no import named {id}"))?;
        serde_json::from_str(&t).map_err(err)
    }

    /// Writes the state through a temporary file, so a crash mid-write never leaves half a
    /// `import.json` (which `get` and `list` would then treat as no import at all). Callers hold
    /// `self.lock`, so two writes never share the temporary file.
    fn write_state(&self, info: &ImportInfo) {
        if let Ok(dir) = self.dir(&info.id)
            && let Ok(text) = serde_json::to_string_pretty(info)
        {
            let _ = crate::prefs::write_atomic(&dir.join("import.json"), &text);
        }
    }

    fn announce(&self, info: &ImportInfo) {
        if let Ok(n) = self.notify.lock()
            && let Some(f) = n.as_ref()
        {
            f("import", serde_json::to_value(info).unwrap_or(Value::Null));
        }
    }

    fn save(&self, info: &ImportInfo) {
        {
            let _g = self.lock.lock();
            self.write_state(info);
        }
        self.announce(info);
    }

    /// Reads, changes and writes an import's state under one lock: passes end on several
    /// threads, and each must keep the others' results.
    fn update(&self, id: &str, change: impl FnOnce(&mut ImportInfo)) -> Option<ImportInfo> {
        let info = {
            let _g = self.lock.lock();
            let mut info = self.get(id).ok()?;
            change(&mut info);
            self.write_state(&info);
            info
        };
        self.announce(&info);
        Some(info)
    }

    /// The imports, newest first.
    pub fn list(&self) -> Vec<ImportInfo> {
        let mut out: Vec<ImportInfo> = std::fs::read_dir(&self.root)
            .map(|d| {
                d.flatten()
                    .filter_map(|e| std::fs::read_to_string(e.path().join("import.json")).ok())
                    .filter_map(|t| serde_json::from_str(&t).ok())
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by(|a: &ImportInfo, b| b.created.cmp(&a.created).then(b.id.cmp(&a.id)));
        out
    }

    /// Every write's scorecard, newest first.
    pub fn scores(&self) -> Vec<ScoreRow> {
        let mut out = Vec::new();
        for info in self.list() {
            let Ok(dir) = self.dir(&info.id) else {
                continue;
            };
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let Some(stamp) = name
                    .strip_prefix("score-")
                    .and_then(|n| n.strip_suffix(".json"))
                else {
                    continue;
                };
                let Some(card) = std::fs::read_to_string(e.path())
                    .ok()
                    .and_then(|t| serde_json::from_str::<sy_plan::score::Scorecard>(&t).ok())
                else {
                    continue;
                };
                let at = chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S")
                    .ok()
                    .and_then(|t| t.and_local_timezone(chrono::Local).single())
                    .map_or_else(
                        || stamp.to_owned(),
                        |t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
                    );
                out.push(ScoreRow {
                    import: info.id.clone(),
                    name: info.name.clone(),
                    source: info.source.clone(),
                    at,
                    output: card.output.clone(),
                    passed: card.gates.iter().filter(|g| g.passed == Some(true)).count(),
                    failed: card
                        .gates
                        .iter()
                        .filter(|g| g.passed == Some(false))
                        .map(|g| format!("{} {}", g.metric, g.name))
                        .collect(),
                    tracked: card.gates.iter().filter(|g| g.passed.is_none()).count(),
                });
            }
        }
        out.sort_by(|a, b| b.at.cmp(&a.at));
        out
    }

    /// Starts preparing an import of `source`. Answers at once; an `import` event says when it's
    /// ready.
    pub fn prepare(self: &Arc<Self>, source: &Path) -> Result<ImportInfo, String> {
        let source = source
            .canonicalize()
            .map_err(|e| format!("{}: {e}", source.display()))?;
        if !source.is_dir() {
            return Err(format!("{} isn't a folder", source.display()));
        }
        if let Ok(root) = self.root.canonicalize()
            && (source.starts_with(&root) || root.starts_with(&source))
        {
            return Err("that folder holds the app's own imports".to_owned());
        }
        let stamp = chrono::Local::now();
        let base = format!("imp-{}", stamp.format("%Y%m%d-%H%M%S"));
        let id = (0..100)
            .map(|n| {
                if n == 0 {
                    base.clone()
                } else {
                    format!("{base}-{n}")
                }
            })
            .find(|id| !self.root.join(id).exists())
            .ok_or("too many imports this second")?;
        let name = source
            .file_name()
            .map_or("workspace".to_owned(), |n| n.to_string_lossy().into_owned());
        let info = ImportInfo {
            id: id.clone(),
            source: source.display().to_string(),
            name,
            created: now(),
            state: "preparing".to_owned(),
            ..ImportInfo::default()
        };
        self.save(&info);
        let me = Arc::clone(self);
        std::thread::spawn(move || {
            let result = me.do_prepare(&id, &source);
            me.update(&id, |i| match result {
                Ok(()) => i.state = "ready".to_owned(),
                Err(e) => {
                    i.state = "failed".to_owned();
                    i.error = Some(e);
                }
            });
        });
        Ok(info)
    }

    fn do_prepare(&self, id: &str, source: &Path) -> Result<(), String> {
        let dir = self.dir(id)?;
        let (snap, manifest) =
            sy_plan::snapshot::take(source, &dir.join("snapshot"), None, None, &now())?;
        let detected = sy_plan::dialect::detect(&snap);
        let inv = sy_plan::inventory::inventory(&snap, Some(&detected.dialect))?;
        let pre = sy_plan::prepass::prepass(&snap, &detected.dialect, &[])?;
        let base = sy_route::baseline::baseline(&snap, &[]);
        std::fs::write(
            dir.join("baseline.json"),
            serde_json::to_string(&base).map_err(err)?,
        )
        .map_err(err)?;
        let rules = scan::rule_findings(&pre.issues);
        let jobs = scan::jobs(id, &pre.packets, &rules);
        let scan_dir = dir.join("scan");
        scan::prepare(&scan_dir, &snap)?;
        scan::save_jobs(&scan_dir, &jobs, &rules)?;
        std::fs::write(
            scan_dir.join("prepass.json"),
            serde_json::to_string_pretty(&pre).map_err(err)?,
        )
        .map_err(err)?;
        let estimate = scan::estimate(&jobs);
        self.update(id, |i| {
            i.dialect = Some(detected);
            i.snapshot = Some(json!({
                "path": snap.display().to_string(), "files": manifest.files, "markdown_files": manifest.markdown_files,
                "links": manifest.links, "commit": manifest.commit, "uncommitted_left_out": manifest.uncommitted_left_out, "ignored_left_out": manifest.ignored_left_out,
            }));
            i.inventory = Some(json!({
                "files": inv.coverage.files, "typed": inv.coverage.typed, "excluded": inv.coverage.excluded,
                "unknown": inv.unknown.len(), "accounted": inv.accounted, "mapped": inv.mapped, "by_type": inv.by_type,
            }));
            i.prepass = Some(json!({
                "deep": pre.deep, "inventory_only": pre.inventory_only, "reach": pre.reach,
                "foundations_late": pre.foundations_late, "rule_findings": pre.rule_findings,
                "baseline_requests": pre.baseline_requests, "baseline_stable": pre.baseline_stable,
            }));
            i.estimate = Some(estimate);
            i.passes = jobs.iter().map(|j| pass_state(&j.packet, "waiting")).collect();
        });
        Ok(())
    }

    fn snapshot_of(&self, info: &ImportInfo) -> Result<PathBuf, String> {
        info.snapshot
            .as_ref()
            .and_then(|s| s["path"].as_str())
            .map(PathBuf::from)
            .ok_or_else(|| "the import has no snapshot yet".to_owned())
    }

    /// Starts the scan, once `confirm_tokens` is the expected cost the app showed.
    pub fn scan(
        self: &Arc<Self>,
        id: &str,
        confirm_tokens: u64,
        budget_usd: f64,
        total_usd: Option<f64>,
    ) -> Result<ImportInfo, String> {
        let info = self.get(id)?;
        if info.state != "ready" {
            return Err(format!("the import is {}, not ready to scan", info.state));
        }
        let est = info.estimate.ok_or("the import has no estimate yet")?;
        if confirm_tokens != est.tokens {
            return Err(format!(
                "confirm the expected cost first: {} tokens",
                est.tokens
            ));
        }
        {
            let mut s = self.scanning.lock().map_err(err)?;
            if let Some(other) = s.as_ref() {
                return Err(format!(
                    "a scan is already running ({other}); one at a time"
                ));
            }
            *s = Some(id.to_owned());
        }
        let snap = self.snapshot_of(&info)?;
        let program = match self
            .agent
            .lock()
            .ok()
            .and_then(|a| a.clone())
            .or_else(scan::find_claude)
        {
            Some(p) => p,
            None => {
                *self.scanning.lock().map_err(err)? = None;
                return Err("Claude Code isn't installed where the app can find it".to_owned());
            }
        };
        let info = self
            .update(id, |i| i.state = "scanning".to_owned())
            .ok_or("the import went away")?;
        let me = Arc::clone(self);
        let id = id.to_owned();
        std::thread::spawn(move || {
            let result = me.do_scan(&id, &snap, program, budget_usd, total_usd);
            me.update(&id, |i| match result {
                Ok((summary, gate)) => {
                    i.state = "scanned".to_owned();
                    i.summary = Some(summary);
                    i.gate = Some(gate);
                }
                Err(e) => {
                    i.state = "failed".to_owned();
                    i.error = Some(e);
                }
            });
            if let Ok(mut s) = me.scanning.lock() {
                *s = None;
            }
        });
        Ok(info)
    }

    fn do_scan(
        &self,
        id: &str,
        snap: &Path,
        program: PathBuf,
        budget_usd: f64,
        total_usd: Option<f64>,
    ) -> Result<(scan::Summary, String), String> {
        let scan_dir = self.dir(id)?.join("scan");
        let (jobs, _, rules) = scan::load(&scan_dir)?;
        let mut agent = scan::ClaudeCode::new(snap);
        agent.program = program;
        agent.budget_usd = Some(budget_usd);
        let results = scan::run_passes(
            &jobs,
            snap,
            &agent,
            &scan_dir.join("work"),
            4,
            total_usd,
            &|r| {
                let _ = scan::save_result(&scan_dir, r);
                self.update(id, |i| {
                    if let Some(p) = i.passes.iter_mut().find(|p| p.pass == r.pass) {
                        p.state = r.state.clone();
                        p.reason = r.reason.clone();
                        p.cost_usd = r.cost_usd;
                    }
                });
            },
        );
        assemble(id, &scan_dir, &jobs, &results, &rules)
    }

    /// A scan's findings, its synthesis and coverage, and the review so far.
    pub fn findings(&self, id: &str) -> Result<Value, String> {
        let scan_dir = self.dir(id)?.join("scan");
        let read = |name: &str| {
            std::fs::read_to_string(scan_dir.join(name))
                .map_err(|_| format!("the scan has no {name} yet"))
        };
        let findings: Vec<Value> = read("findings-all.jsonl")?
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        let retracted: Vec<Value> = read("findings-retracted.jsonl")
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        let parse = |name: &str| {
            read(name)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .unwrap_or(Value::Null)
        };
        Ok(json!({
            "findings": findings,
            "retracted": retracted,
            "synthesis": parse("synthesis.json"),
            "coverage": parse("coverage.json"),
            "summary": parse("assembly.json"),
            "review": self.review(id)?,
        }))
    }

    fn review(&self, id: &str) -> Result<BTreeMap<String, Decision>, String> {
        let p = self.dir(id)?.join("review.json");
        Ok(std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default())
    }

    /// Records a decision on one finding (`clear` removes it).
    pub fn decide(
        &self,
        id: &str,
        finding: &str,
        decision: &str,
        note: Option<&str>,
    ) -> Result<BTreeMap<String, Decision>, String> {
        if !matches!(decision, "accept" | "edit" | "reject" | "clear") {
            return Err(format!(
                "a decision is accept, edit, reject or clear, not {decision}"
            ));
        }
        if decision == "edit" && note.is_none_or(|n| n.trim().is_empty()) {
            return Err("an edit needs the fix as you'd have it".to_owned());
        }
        let known = self.findings(id)?["findings"]
            .as_array()
            .is_some_and(|f| f.iter().any(|x| x["id"] == finding));
        if !known {
            return Err(format!("no finding {finding} in this scan"));
        }
        let _g = self.lock.lock();
        let mut r = self.review(id)?;
        if decision == "clear" {
            r.remove(finding);
        } else {
            r.insert(
                finding.to_owned(),
                Decision {
                    decision: decision.to_owned(),
                    note: note.map(str::to_owned),
                    at: now(),
                },
            );
        }
        std::fs::write(
            self.dir(id)?.join("review.json"),
            serde_json::to_string_pretty(&r).map_err(err)?,
        )
        .map_err(err)?;
        Ok(r)
    }

    /// Writes the import into `dest`, a new or empty folder, applies the accepted rule findings'
    /// mechanical fixes, and scores it against the snapshot.
    pub fn write(&self, id: &str, dest: &Path) -> Result<ImportInfo, String> {
        let info = self.get(id)?;
        if !matches!(info.state.as_str(), "ready" | "scanned" | "written") {
            return Err(format!("the import is {}, not ready to write", info.state));
        }
        let snap = self.snapshot_of(&info)?;
        let source = Path::new(&info.source);
        if !dest.is_absolute() {
            return Err("pick a full path for the new workspace".to_owned());
        }
        let dest_abs = resolved(dest);
        for (what, p) in [
            ("the source", source),
            ("the snapshot", snap.as_path()),
            ("the app's imports", self.root.as_path()),
        ] {
            if dest_abs.starts_with(resolved(p)) {
                return Err(format!("the new workspace can't go inside {what}"));
            }
        }
        let dialect = info
            .dialect
            .as_ref()
            .map_or("plain", |d| d.dialect.as_str())
            .to_owned();
        let plan = sy_plan::score::copy_import(&snap, &dialect, &dest_abs)?;
        let fixed = self.apply_accepted(id, &dest_abs, &dialect)?;
        let baseline: Option<sy_route::baseline::Baseline> =
            std::fs::read_to_string(self.dir(id)?.join("baseline.json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
        let scan_dir = self.dir(id)?.join("scan");
        let card = sy_plan::score::score(&sy_plan::score::Inputs {
            source: &snap,
            output: &dest_abs,
            source_dialect: &dialect,
            output_dialect: &dialect,
            plan: Some(&plan),
            baseline: baseline.as_ref().map(|b| b.rows.as_slice()),
            scan: scan_dir
                .join("findings-all.jsonl")
                .exists()
                .then_some(scan_dir.as_path()),
        })?;
        let card_path = self.dir(id)?.join(format!(
            "score-{}.json",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        ));
        let _ = std::fs::write(
            &card_path,
            serde_json::to_string_pretty(&card).unwrap_or_default(),
        );
        self.update(id, |i| {
            i.state = "written".to_owned();
            i.written = Some(json!({"dest": dest_abs.display().to_string(), "fixed": fixed, "passed": card.passed(), "scorecard": card}));
        })
        .ok_or_else(|| "the import went away".to_owned())
    }

    /// Sends the accepted fixes back to the original (item 13): a branch for your review in your
    /// own workspace, nothing for an employer's. `said` is your word on whose it is.
    pub fn fix_back(
        &self,
        id: &str,
        said: Option<sy_plan::fixback::Owner>,
    ) -> Result<ImportInfo, String> {
        use sy_plan::fixback;
        let info = self.get(id)?;
        if !matches!(info.state.as_str(), "scanned" | "written") {
            return Err("fixes go back after the scan and your review".to_owned());
        }
        let source = PathBuf::from(&info.source);
        let owner = fixback::resolve(said, &source);
        let base = info
            .snapshot
            .as_ref()
            .and_then(|s| s["commit"].as_str())
            .ok_or("the original wasn't a git workspace when it was imported, so there's no commit to branch from; copy the fixes by hand")?
            .to_owned();
        let dialect = info
            .dialect
            .as_ref()
            .map_or("plain", |d| d.dialect.as_str())
            .to_owned();
        let findings = self.findings(id)?;
        let review = self.review(id)?;
        let left: Vec<String> = findings["findings"]
            .as_array()
            .map(|all| {
                all.iter()
                    .filter(|f| f["source"] == "agent")
                    .filter_map(|f| {
                        let fid = f["id"].as_str()?;
                        let d = review.get(fid).filter(|d| d.decision != "reject")?;
                        let fix = d.note.clone().unwrap_or_else(|| {
                            f["proposed_fix"].as_str().unwrap_or_default().to_owned()
                        });
                        Some(format!(
                            "- {} ({}): {}",
                            f["summary"].as_str().unwrap_or_default(),
                            f["nodes"][0].as_str().unwrap_or_default(),
                            fix
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut message = format!(
            "Fixes from import {id}\n\nThe mechanical fixes of the findings accepted in the app's import review."
        );
        if !left.is_empty() {
            message.push_str("\n\nAccepted, but for a person or an agent to make:\n");
            message.push_str(&left.join("\n"));
        }
        let branch = format!("sy/fix-back-{id}");
        let made = fixback::fix_back(&source, &base, owner, &branch, &message, &|wt| {
            self.apply_accepted(id, wt, &dialect)
        })?;
        self.update(id, |i| {
            i.fixback = Some(json!({"branch": made.branch, "base": made.base, "commit": made.commit, "files": made.files, "left": left.len(), "pushed": false}));
        })
        .ok_or_else(|| "the import went away".to_owned())
    }

    /// The accepted rule findings' mechanical fixes, applied in the new folder. Returns the files changed.
    fn apply_accepted(&self, id: &str, dest: &Path, dialect: &str) -> Result<Vec<String>, String> {
        let review = self.review(id)?;
        let accepted: Vec<&str> = review
            .iter()
            .filter(|(_, d)| d.decision != "reject")
            .map(|(f, _)| f.as_str())
            .collect();
        if accepted.is_empty() {
            return Ok(Vec::new());
        }
        let rules_path = self.dir(id)?.join("scan").join("rules.json");
        let rules: Vec<RuleFinding> = std::fs::read_to_string(rules_path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let wanted: Vec<(String, Vec<String>)> = rules
            .iter()
            .filter(|r| {
                accepted.contains(
                    &scan::deterministic(id, r)["id"]
                        .as_str()
                        .unwrap_or_default(),
                )
            })
            .map(|r| (r.check.clone(), r.nodes.clone()))
            .collect();
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let mut ix = sy_index::Index::open_in_memory(dest, sy_plan::dialect::layout(dialect)?)
            .map_err(err)?;
        ix.refresh().map_err(err)?;
        let report = sy_check::run(&ix)?;
        let issues: Vec<sy_check::Issue> = report
            .issues
            .into_iter()
            .filter(|i| {
                wanted
                    .iter()
                    .any(|(c, n)| *c == i.check && i.nodes.iter().any(|x| n.contains(x)))
            })
            .collect();
        let snap = sy_check::Snapshot::read(&ix).map_err(err)?;
        let rules = sy_write::linter::Rules::load(&snap.root);
        let f = sy_check::fixes::fixes(&snap, &issues, &rules);
        if f.proposal.changes.is_empty() {
            return Ok(Vec::new());
        }
        let done = sy_write::apply(dest, &f.proposal, std::time::Duration::ZERO)
            .map_err(|e| format!("{e:?}"))?;
        Ok(done.written.iter().map(|c| c.path.clone()).collect())
    }
}

/// A path with its links resolved, through its nearest parent that exists (a new folder doesn't
/// yet, and on the Mac `/var` is a link to `/private/var`).
fn resolved(p: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut at = p;
    loop {
        if let Ok(real) = at.canonicalize() {
            return rest.iter().rev().fold(real, |acc, part| acc.join(part));
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                at = parent;
            }
            _ => return p.to_path_buf(),
        }
    }
}

fn pass_state(p: &Packet, state: &str) -> PassState {
    PassState {
        pass: p.id.clone(),
        label: p.label.clone(),
        files: p.files.len(),
        state: state.to_owned(),
        reason: None,
        cost_usd: None,
    }
}

fn assemble(
    id: &str,
    dir: &Path,
    jobs: &[PassJob],
    results: &[PassResult],
    rules: &[RuleFinding],
) -> Result<(scan::Summary, String), String> {
    let a = scan::assemble(id, jobs, results, rules)?;
    let deny = scan::deny_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| scan::Deny::parse(&t));
    let gate = match scan::write_assembly(dir, &a, deny.as_ref())? {
        scan::Gate::Written(_) => "it passed the deny list".to_owned(),
        scan::Gate::Blocked(t) => {
            format!("it names {} denied term(s), so it stays unwritten", t.len())
        }
        scan::Gate::NoList => "there's no deny list yet, so it stays unwritten".to_owned(),
    };
    Ok((a.summary, gate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_is_written_whole_through_a_temporary_file() {
        let d = tempfile::tempdir().unwrap();
        let imports = Imports::new(d.path().join("imports"));
        let mut info = ImportInfo {
            id: "abc-1".into(),
            state: "preparing".into(),
            ..ImportInfo::default()
        };
        imports.save(&info);
        // A crash's leftover beside it is never read, and the next write replaces it.
        let dir = d.path().join("imports/abc-1");
        std::fs::write(dir.join("import.json.tmp"), "{\"id\": \"abc-1\", \"sta").unwrap();
        assert_eq!(imports.get("abc-1").unwrap().state, "preparing");
        info.state = "ready".into();
        imports.save(&info);
        assert_eq!(imports.get("abc-1").unwrap().state, "ready");
        assert!(!dir.join("import.json.tmp").exists());
        assert_eq!(imports.list().len(), 1);
    }

    fn wait(imports: &Imports, id: &str, not: &str) -> ImportInfo {
        for _ in 0..600 {
            let i = imports.get(id).unwrap();
            if i.state != not {
                return i;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("{id} stayed {not}");
    }

    fn source() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let w = |rel: &str, t: &str| {
            let p = d.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        w(
            ".claude/skills/notes/SKILL.md",
            "---\nname: notes\ndescription: Takes notes.\n---\n# Notes\n",
        );
        w("README.md", "# Team\n");
        d
    }

    #[cfg(unix)]
    fn fake_agent(dir: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        // Answers every pass with a full ledger and one finding, as Claude Code would.
        let p = dir.join("claude");
        std::fs::write(
            &p,
            r#"#!/bin/sh
input=$(cat)
pass=$(printf '%s' "$input" | sed -n 's/^- \*\*Pass:\*\* `\([^`]*\)`.*/\1/p')
ledger=$(printf '%s' "$input" | sed -n 's/^- `\([^`]*\)`$/{"path":"\1","status":"read"}/p' | paste -sd, -)
first=$(printf '%s' "$input" | sed -n 's/^- `\([^`]*\)`$/\1/p' | head -1)
printf '{"type":"result","subtype":"success","total_cost_usd":0.01,"structured_output":{"pass":"%s","ledger":[%s],"findings":[{"category":"quality","severity":"low","confidence":"medium","nodes":["%s"],"summary":"Short.","proposed_fix":"Longer.","fix_kind":"edit"}]}}\n' "$pass" "$ledger" "$first"
"#,
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[cfg(unix)]
    #[test]
    fn an_import_is_prepared_scanned_on_confirmation_reviewed_and_written() {
        let data = tempfile::tempdir().unwrap();
        let src = source();
        let imports =
            Arc::new(Imports::new(data.path().join("imports")).with_agent(fake_agent(data.path())));
        let heard = Arc::new(Mutex::new(Vec::<String>::new()));
        let h = heard.clone();
        imports.on_change(move |kind, v| {
            h.lock()
                .unwrap()
                .push(format!("{kind} {}", v["state"].as_str().unwrap_or("")))
        });

        let started = imports.prepare(src.path()).unwrap();
        assert_eq!(started.state, "preparing");
        let ready = wait(&imports, &started.id, "preparing");
        assert_eq!(ready.state, "ready", "{:?}", ready.error);
        assert_eq!(ready.dialect.as_ref().unwrap().dialect, "claude-skills");
        let est = ready.estimate.unwrap();
        assert!(est.tokens > 0 && est.passes == ready.passes.len());
        assert!(ready.passes.iter().all(|p| p.state == "waiting"));

        // U8: no scan without the cost the screen showed.
        assert!(
            imports
                .scan(&started.id, 1, 1.0, None)
                .unwrap_err()
                .contains("confirm the expected cost")
        );
        let scanning = imports.scan(&started.id, est.tokens, 1.0, None).unwrap();
        assert_eq!(scanning.state, "scanning");
        let done = wait(&imports, &started.id, "scanning");
        assert_eq!(done.state, "scanned", "{:?}", done.error);
        assert!(
            done.passes.iter().all(|p| p.state == "complete"),
            "{:?}",
            done.passes
        );
        let s = done.summary.as_ref().unwrap();
        assert!(s.ok(), "{:?}", s.problems);
        assert_eq!(
            done.gate.as_deref(),
            Some("there's no deny list yet, so it stays unwritten")
        );
        assert!(heard.lock().unwrap().iter().any(|e| e == "import scanned"));

        let f = imports.findings(&started.id).unwrap();
        let first = f["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["source"] == "agent")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            imports.decide(&started.id, &first, "edit", None).is_err(),
            "an edit needs its fix"
        );
        assert!(
            imports
                .decide(&started.id, "f-nope-0001", "accept", None)
                .is_err()
        );
        let r = imports.decide(&started.id, &first, "accept", None).unwrap();
        assert_eq!(r[&first].decision, "accept");
        assert_eq!(
            imports.findings(&started.id).unwrap()["review"][&first]["decision"],
            "accept"
        );

        assert!(
            imports
                .write(&started.id, &src.path().join("inside"))
                .unwrap_err()
                .contains("inside the source")
        );
        assert!(
            !src.path().join("inside").exists(),
            "nothing written into the source"
        );
        assert!(
            imports
                .write(&started.id, Path::new("relative/new"))
                .unwrap_err()
                .contains("full path")
        );
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("new");
        let written = imports.write(&started.id, &dest).unwrap();
        assert_eq!(written.state, "written");
        let w = written.written.unwrap();
        assert_eq!(w["passed"], true, "{}", w["scorecard"]);
        assert!(dest.join(".claude/skills/notes/SKILL.md").is_file());
        assert_eq!(imports.list().len(), 1);
        let scores = imports.scores();
        assert_eq!(scores.len(), 1);
        assert!(
            scores[0].failed.is_empty() && scores[0].passed > 0,
            "{scores:?}"
        );
        assert_eq!(scores[0].import, started.id);
    }

    #[cfg(unix)]
    #[test]
    fn accepted_fixes_go_back_as_a_branch_only_to_your_own_workspace() {
        let git = |dir: &Path, args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        let src = source();
        // A value a YAML 1.1 reader would retype: a mechanical fix (frontmatter.portable).
        std::fs::write(
            src.path().join("README.md"),
            "---\ndraft: yes\n---\n# Team\n",
        )
        .unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "Test Person"],
            &["config", "user.email", "test@example.invalid"],
            &["config", "commit.gpgsign", "false"],
            &["add", "."],
            &["commit", "-q", "-m", "first"],
        ] {
            git(src.path(), args);
        }
        let data = tempfile::tempdir().unwrap();
        let imports =
            Arc::new(Imports::new(data.path().join("imports")).with_agent(fake_agent(data.path())));
        let id = imports.prepare(src.path()).unwrap().id;
        let ready = wait(&imports, &id, "preparing");
        assert!(
            ready.snapshot.as_ref().unwrap()["commit"].is_string(),
            "a git source is snapshotted at its commit"
        );
        assert!(
            imports
                .fix_back(&id, Some(sy_plan::fixback::Owner::Personal))
                .unwrap_err()
                .contains("after the scan")
        );
        imports
            .scan(&id, ready.estimate.unwrap().tokens, 1.0, None)
            .unwrap();
        wait(&imports, &id, "scanning");
        let f = imports.findings(&id).unwrap();
        let portable = f["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| {
                x["summary"]
                    .as_str()
                    .unwrap()
                    .contains("frontmatter.portable")
            })
            .expect("the rule finding")["id"]
            .as_str()
            .unwrap()
            .to_owned();
        imports.decide(&id, &portable, "accept", None).unwrap();

        assert!(
            imports
                .fix_back(&id, Some(sy_plan::fixback::Owner::Employer))
                .unwrap_err()
                .contains("employer")
        );
        assert!(
            imports
                .fix_back(&id, None)
                .unwrap_err()
                .contains("whose workspace")
        );
        let done = imports
            .fix_back(&id, Some(sy_plan::fixback::Owner::Personal))
            .unwrap();
        let fb = done.fixback.unwrap();
        let branch = fb["branch"].as_str().unwrap();
        assert_eq!(fb["pushed"], false);
        assert_eq!(fb["files"], json!(["README.md"]));
        assert!(
            git(src.path(), &["show", &format!("{branch}:README.md")]).contains("draft: \"yes\"")
        );
        assert_eq!(
            std::fs::read_to_string(src.path().join("README.md")).unwrap(),
            "---\ndraft: yes\n---\n# Team\n",
            "your checkout is untouched"
        );
        assert!(
            git(src.path(), &["log", "-1", "--format=%B", branch])
                .starts_with(&format!("Fixes from import {id}"))
        );
    }

    #[test]
    fn updates_from_many_threads_all_keep() {
        let data = tempfile::tempdir().unwrap();
        let imports = Arc::new(Imports::new(data.path().join("imports")));
        let info = ImportInfo {
            id: "imp-x".to_owned(),
            state: "scanning".to_owned(),
            passes: (0..16)
                .map(|n| PassState {
                    pass: format!("p{n}"),
                    state: "waiting".to_owned(),
                    ..PassState::default()
                })
                .collect(),
            ..ImportInfo::default()
        };
        imports.save(&info);
        std::thread::scope(|s| {
            for n in 0..16 {
                let imports = &imports;
                s.spawn(move || {
                    imports.update("imp-x", |i| i.passes[n].state = "complete".to_owned());
                });
            }
        });
        let after = imports.get("imp-x").unwrap();
        assert!(
            after.passes.iter().all(|p| p.state == "complete"),
            "{:?}",
            after.passes
        );
    }

    #[test]
    fn a_folder_holding_the_imports_isnt_imported() {
        let data = tempfile::tempdir().unwrap();
        let imports = Arc::new(Imports::new(data.path().join("imports")));
        std::fs::create_dir_all(data.path().join("imports")).unwrap();
        assert!(
            imports
                .prepare(data.path())
                .unwrap_err()
                .contains("app's own imports")
        );
        assert!(imports.get("../x").is_err());
    }
}
