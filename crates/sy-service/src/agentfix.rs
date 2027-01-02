//! Fixes an agent drafts, from Health and Home (Sean's UI review round 2, F22; D114). Most of the
//! real workspace's issues need an edit written: 52 of its 63 are skill descriptions over the
//! length limit. Asked, an agent drafts the edits; the engine checks them; you review the one
//! proposal they make and accept it or not, with undo.
//!
//! - **The estimate first.** `agent_fix_estimate` names the files, the issues an agent can fix and
//!   the engine can check with the file alone, the ones left out and why, and the expected tokens.
//! - **Your OK, then the run.** `agent_fix` starts only with `confirm_tokens` equal to that
//!   estimate (as an import's scan does, U8), one run at a time, each file stopped at its budget and
//!   the run at its total.
//! - **One proposal at the end,** of every file whose edits fixed its issues and added nothing high
//!   or critical; each refused file comes back with its reason. Nothing is written until you accept.
//! - **Or made at once, for a bulk fix** (Sean's app feedback, 2026-10-28): a run across several
//!   checks asked with `apply` applies its proposal when it ends and commits the files it wrote,
//!   through the service's applier. Only files that passed the checks are in it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::{Value, json};
use sy_check::CheckReport;
use sy_plan::fixer::{self, Ask, Asked, Fixed};

use crate::api::{Shared, saved_json};

/// Checks an agent isn't asked to fix, and why. The agent sees one file and nothing else, so a fix
/// that depends on the rest of the workspace (where a link should point, what a tool does) would
/// be a guess, and a baton's history moves word for word rather than being rewritten.
pub const NOT_FOR_AGENTS: [(&str, &str); 6] = [
    (
        "batons.size",
        "a baton's older history moves word for word, which the workspace app does; a rewrite could lose some",
    ),
    (
        "coverage.accounted",
        "the fix is a rule in the layout, not an edit to the file",
    ),
    (
        "links.ambiguous",
        "only you know which of the files the link means",
    ),
    (
        "links.anchor",
        "the linked note's headings are in another file, which the agent doesn't see",
    ),
    (
        "links.resolve",
        "the right target is elsewhere in the workspace, which the agent doesn't see, so it could only delete the link",
    ),
    (
        "tools.manifest-honesty",
        "the fix depends on what the tool does, which the agent doesn't see",
    ),
];

/// Files drafted at once.
const PARALLEL: usize = 4;

/// What a run would do and cost.
#[derive(Debug, Clone, Serialize)]
pub struct Estimate {
    pub files: usize,
    pub issues: usize,
    pub tokens: u64,
    pub asks: Vec<Ask>,
    pub left_out: Vec<LeftOut>,
}

/// An issue no agent is asked about, and why.
#[derive(Debug, Clone, Serialize)]
pub struct LeftOut {
    pub path: String,
    pub check: String,
    pub why: String,
}

/// One run.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct FixJob {
    pub id: String,
    pub started: String,
    /// `running`; `stopping` (asked to stop: the files being drafted finish, no new ones start);
    /// `done`, `stopped` or `failed`; or `interrupted` (the service stopped mid-run: what was
    /// drafted is kept as a proposal, and nothing was written to the workspace).
    pub state: String,
    /// The files being drafted right now (D192: each shows a loader).
    #[serde(default)]
    pub in_progress: Vec<String>,
    pub files: usize,
    pub tokens: u64,
    pub results: Vec<Fixed>,
    pub drafted: usize,
    pub cost_usd: f64,
    /// The proposal the drafted files make, once it's saved.
    pub proposal: Option<Value>,
    pub error: Option<String>,
    /// Asked to apply and commit the fixes when the run ends (a bulk fix), rather than wait.
    pub apply: bool,
    /// The commit the fixes were made in, once a bulk fix has applied them.
    pub commit: Option<String>,
    /// A bulk fix whose files were written but whose commit was refused (D192): Commit again.
    #[serde(default)]
    pub commit_failed: bool,
}

/// A run's state while it goes: the job, the drafted changes, and the proposal saved so far.
struct Live {
    job: FixJob,
    changes: Vec<sy_write::Change>,
    saved: Option<sy_write::store::Saved>,
}

/// Now, as a run's records write it.
fn created_at() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// The proposal a run's drafted changes make.
fn proposal_of(changes: &[sy_write::Change]) -> sy_write::Proposal {
    let n = changes.len();
    sy_write::Proposal {
        title: format!(
            "Agent fixes for {n} {}",
            if n == 1 { "file" } else { "files" }
        ),
        why: "drafted by an agent on your OK; the checks ran before and after, and each \
              file's issues are gone with nothing serious added"
            .to_owned(),
        changes: changes.to_vec(),
    }
}

/// What an agent-fix proposal is saved with (L1.5, X3): its review context, and a `correct`
/// record whose test is `none`: the checks already proved each file's issues gone, so what is
/// left to judge is the owner's.
fn meta_of(
    root: &std::path::Path,
    layout: &sy_model::layout::Layout,
    p: &sy_write::Proposal,
    now: &str,
) -> sy_write::store::Meta {
    sy_write::store::Meta {
        fence: None,
        review: Some(crate::reviewed::review(root, layout, None, p, now)),
        record: Some(crate::reviewed::own_record(
            "correct",
            "other",
            &format!(
                "{}: each file's issues stay fixed, and the checks find nothing new in them.",
                p.title
            ),
            14,
        )),
        notice: None,
        asked: None,
    }
}

type Notify = Box<dyn Fn(&str, Value) + Send + Sync>;
/// Applies a saved proposal by id and commits it, answering the commit (or none) and why not.
type Apply = Box<dyn Fn(&str) -> Result<Value, String> + Send + Sync>;

/// The runs, the agent they use, and who hears when one ends.
#[derive(Default)]
pub struct AgentFixes {
    jobs: Mutex<Vec<FixJob>>,
    /// Where the runs are kept between starts of the service (D192), when it keeps them.
    dir: Mutex<Option<PathBuf>>,
    /// Each running run's stop flag.
    stops: Mutex<BTreeMap<String, Arc<AtomicBool>>>,
    agent: Mutex<Option<PathBuf>>,
    notify: Mutex<Option<Notify>>,
    applier: Mutex<Option<Apply>>,
}

impl std::fmt::Debug for AgentFixes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentFixes").finish_non_exhaustive()
    }
}

/// The issues an agent could be asked about, by file: edits (not moves or automatic fixes), not
/// notes (info: expected, such as a template's placeholders), not migration-pending, of the checks and files asked for, in no file a proposal already waits on.
fn asks(
    report: &CheckReport,
    waiting: &BTreeSet<String>,
    checks: Option<&[String]>,
    paths: Option<&[String]>,
) -> (Vec<Ask>, Vec<LeftOut>) {
    let mut by_path: BTreeMap<String, Vec<Asked>> = BTreeMap::new();
    let mut left = Vec::new();
    for i in report.issues.iter().filter(|i| {
        i.fix_kind == "edit"
            && i.severity != sy_check::Severity::Info
            && !i.is_pending()
            && checks.is_none_or(|c| c.iter().any(|k| k == &i.check))
    }) {
        for node in i
            .nodes
            .iter()
            .filter(|n| paths.is_none_or(|p| p.iter().any(|x| x == *n)))
        {
            if let Some((_, why)) = NOT_FOR_AGENTS.iter().find(|(c, _)| *c == i.check) {
                left.push(LeftOut {
                    path: node.clone(),
                    check: i.check.clone(),
                    why: (*why).to_owned(),
                });
            } else if waiting.contains(node) {
                left.push(LeftOut {
                    path: node.clone(),
                    check: i.check.clone(),
                    why: "a proposal for it is waiting for your review".to_owned(),
                });
            } else {
                by_path.entry(node.clone()).or_default().push(Asked {
                    check: i.check.clone(),
                    summary: i.summary.clone(),
                    fix: i.fix.clone(),
                    change: sy_check::change::plain(&i.check)
                        .map(str::to_owned)
                        .unwrap_or_else(|| i.fix.clone()),
                });
            }
        }
    }
    let asks = by_path
        .into_iter()
        .map(|(path, issues)| Ask { path, issues })
        .collect();
    (asks, left)
}

/// What a run over `checks` and `paths` (all, when `None`) would do and cost.
pub fn estimate(
    shared: &Shared,
    report: &CheckReport,
    checks: Option<&[String]>,
    paths: Option<&[String]>,
) -> Result<Estimate, String> {
    let waiting = shared
        .store
        .as_ref()
        .map(crate::conform::waiting_files)
        .unwrap_or_default();
    let (root, layout) = {
        let ix = shared.index.lock().map_err(|e| e.to_string())?;
        (ix.root().to_path_buf(), ix.layout().clone())
    };
    let (asks, mut left_out) = asks(report, &waiting, checks, paths);
    let (asks, blind) = fixer::checkable(&root, &layout, asks);
    left_out.extend(
        blind
            .into_iter()
            .map(|(path, check, why)| LeftOut { path, check, why }),
    );
    Ok(Estimate {
        files: asks.len(),
        issues: asks.iter().map(|a| a.issues.len()).sum(),
        tokens: fixer::estimate(&root, &asks),
        asks,
        left_out,
    })
}

impl AgentFixes {
    /// The Claude Code to run instead of the one on the PATH (tests).
    pub fn with_agent(self, program: PathBuf) -> AgentFixes {
        *self.agent.lock().expect("agent") = Some(program);
        self
    }

    /// Where an ended run is announced: the API's broadcast, once the server is up.
    pub fn on_done(&self, f: impl Fn(&str, Value) + Send + Sync + 'static) {
        if let Ok(mut n) = self.notify.lock() {
            *n = Some(Box::new(f));
        }
    }

    /// How a bulk fix's proposal is applied and committed: the API's, once the server is up.
    pub fn on_apply(&self, f: impl Fn(&str) -> Result<Value, String> + Send + Sync + 'static) {
        if let Ok(mut a) = self.applier.lock() {
            *a = Some(Box::new(f));
        }
    }

    /// The runs, newest first.
    pub fn jobs(&self) -> Vec<FixJob> {
        self.jobs
            .lock()
            .map(|j| j.iter().rev().cloned().collect())
            .unwrap_or_default()
    }

    fn put(&self, job: FixJob) {
        if let Ok(mut jobs) = self.jobs.lock() {
            match jobs.iter_mut().find(|j| j.id == job.id) {
                Some(j) => *j = job,
                None => jobs.push(job),
            }
            let extra = jobs.len().saturating_sub(10);
            jobs.drain(..extra);
            self.persist(&jobs);
        }
    }

    fn jobs_file(&self) -> Option<PathBuf> {
        self.dir
            .lock()
            .ok()?
            .as_ref()
            .map(|d| d.join("agent-fix-runs.json"))
    }

    /// The runs, written after every change so a restart finds them (D192). Paths and reasons
    /// only: the drafted text lives in the run's proposal, sealed like any other.
    fn persist(&self, jobs: &[FixJob]) {
        let Some(f) = self.jobs_file() else { return };
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(text) = serde_json::to_string_pretty(jobs) {
            let tmp = f.with_extension("json.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &f);
            }
        }
    }

    /// Keeps the runs in `dir`, and reads the ones kept there. A run that was going when the
    /// service last stopped is `interrupted`: its drafts are in its proposal, nothing was written
    /// to the workspace, and the files not drafted can be asked for again.
    pub fn keep_in(self, dir: PathBuf) -> AgentFixes {
        *self.dir.lock().expect("dir") = Some(dir);
        let kept: Vec<FixJob> = self
            .jobs_file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let kept: Vec<FixJob> = kept
            .into_iter()
            .map(|mut j| {
                if matches!(j.state.as_str(), "running" | "stopping") {
                    j.state = "interrupted".to_owned();
                    j.in_progress.clear();
                    j.error = Some(format!(
                        "the app stopped mid-run; {} of {} files were drafted and kept for review",
                        j.drafted, j.files
                    ));
                }
                j
            })
            .collect();
        if let Ok(mut jobs) = self.jobs.lock() {
            *jobs = kept;
            self.persist(&jobs);
        }
        self
    }

    /// Asks a run to stop: the files being drafted finish, no new one starts, and what's drafted
    /// is kept as a proposal. False when no run by that ID is going.
    pub fn stop(&self, id: &str) -> bool {
        let flag = self.stops.lock().ok().and_then(|s| s.get(id).cloned());
        let Some(flag) = flag else { return false };
        flag.store(true, Ordering::SeqCst);
        if let Some(mut j) = self.jobs().into_iter().find(|j| j.id == id) {
            j.state = "stopping".to_owned();
            self.put(j.clone());
            self.announce("agent_fix", json!(j));
        }
        true
    }

    /// Stops every run and waits up to `wait` for the files being drafted to finish, so the
    /// service can quit without losing a draft (D192).
    pub fn stop_all(&self, wait: std::time::Duration) {
        let ids: Vec<String> = self
            .stops
            .lock()
            .map(|s| s.keys().cloned().collect())
            .unwrap_or_default();
        for id in &ids {
            self.stop(id);
        }
        let until = std::time::Instant::now() + wait;
        while std::time::Instant::now() < until && self.stops.lock().is_ok_and(|s| !s.is_empty()) {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    /// One step of a run: a file started, or finished (drafted, refused, failed or not run).
    #[allow(clippy::too_many_arguments)]
    fn progress(
        &self,
        live: &Mutex<Live>,
        store: &sy_write::store::Store,
        root: &std::path::Path,
        layout: &sy_model::layout::Layout,
        now: &str,
        p: fixer::Progress,
    ) {
        let Ok(mut l) = live.lock() else { return };
        match p {
            fixer::Progress::Started(path) => l.job.in_progress.push(path),
            fixer::Progress::Finished(f) => {
                if let Some(i) = l.job.in_progress.iter().position(|x| x == &f.path) {
                    l.job.in_progress.remove(i);
                }
                if let (Some(before), Some(after)) = (&f.before, &f.after) {
                    let change = sy_write::Change::new(
                        &f.path,
                        before.clone().into_bytes(),
                        after.clone().into_bytes(),
                    );
                    l.changes.push(change);
                    // Saved after each drafted file: a run cut short keeps what it drafted.
                    let p = proposal_of(&l.changes);
                    // Its review context and evaluator record (L1.5, X3).
                    let meta = meta_of(root, layout, &p, now);
                    let saved = match &l.saved {
                        Some(s) => store.resave_with(s, &p, &meta),
                        None => store.save_with(&p, now, &meta),
                    };
                    if let Ok(saved) = saved {
                        l.job.proposal = Some(saved_json(&saved, false));
                        l.saved = Some(saved);
                    }
                    l.job.drafted = l.changes.len();
                }
                l.job.cost_usd += f.cost_usd.unwrap_or(0.0);
                l.job.results.push(f);
            }
        }
        // A stop asked for while running shows until the last file finishes.
        if let Some(cur) = self.jobs().into_iter().find(|j| j.id == l.job.id)
            && cur.state == "stopping"
        {
            l.job.state = "stopping".to_owned();
        }
        let job = l.job.clone();
        drop(l);
        self.put(job.clone());
        self.announce("agent_fix", json!(job));
    }

    fn announce(&self, kind: &str, data: Value) {
        if let Ok(n) = self.notify.lock()
            && let Some(f) = n.as_ref()
        {
            f(kind, data);
        }
    }

    /// Starts a run, once `confirm_tokens` is the estimate the app showed. It answers at once with
    /// the run; an `agent_fix` event carries it again when it ends, after a `proposal` event for
    /// what it drafted.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        self: &Arc<Self>,
        shared: &Shared,
        report: &CheckReport,
        checks: Option<&[String]>,
        paths: Option<&[String]>,
        confirm_tokens: u64,
        budget_usd: f64,
        total_usd: Option<f64>,
        apply: bool,
        now: &str,
    ) -> Result<FixJob, String> {
        let est = estimate(shared, report, checks, paths)?;
        if est.files == 0 {
            return Err("nothing here an agent can fix and the engine can check".to_owned());
        }
        if confirm_tokens != est.tokens {
            return Err(format!(
                "confirm the expected cost first: {} tokens",
                est.tokens
            ));
        }
        if self.jobs().iter().any(|j| j.state == "running") {
            return Err("an agent is already drafting fixes; one run at a time".to_owned());
        }
        let program = self
            .agent
            .lock()
            .ok()
            .and_then(|a| a.clone())
            .or_else(sy_plan::scan::find_claude)
            .ok_or("Claude Code isn't installed where the app can find it")?;
        let store = shared
            .store
            .clone()
            .ok_or("this service keeps no proposals")?;
        let (root, layout) = {
            let ix = shared.index.lock().map_err(|e| e.to_string())?;
            (ix.root().to_path_buf(), ix.layout().clone())
        };
        let job = FixJob {
            id: format!("fix-{}", now.replace([':', '+'], "")),
            started: now.to_owned(),
            state: "running".to_owned(),
            files: est.files,
            tokens: est.tokens,
            results: Vec::new(),
            drafted: 0,
            cost_usd: 0.0,
            proposal: None,
            error: None,
            apply,
            commit: None,
            in_progress: Vec::new(),
            commit_failed: false,
        };
        self.put(job.clone());
        let (me, done) = (Arc::clone(self), job.clone());
        let stop = Arc::new(AtomicBool::new(false));
        if let Ok(mut s) = self.stops.lock() {
            s.insert(job.id.clone(), Arc::clone(&stop));
        }
        std::thread::spawn(move || {
            let mut writer = sy_plan::author::Writer::new();
            writer.program = program;
            writer.budget_usd = Some(budget_usd);
            // The run's state as it goes: which files are being drafted, what's done, and the
            // proposal so far, saved after each drafted file so a run cut short keeps its drafts.
            let live = Mutex::new(Live {
                job: done,
                changes: Vec::new(),
                saved: None,
            });
            let results = fixer::run_with(
                &root,
                &layout,
                &est.asks,
                &fixer::claude(&writer),
                PARALLEL,
                total_usd,
                &|p| me.progress(&live, &store, &root, &layout, &created_at(), p),
                &stop,
            );
            let Live {
                job: mut done,
                saved,
                ..
            } = live
                .into_inner()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            done.cost_usd = results.iter().filter_map(|r| r.cost_usd).sum();
            done.results = results;
            done.in_progress.clear();
            done.state = if stop.load(Ordering::SeqCst) {
                "stopped"
            } else {
                "done"
            }
            .to_owned();
            if let Some(saved) = saved {
                let mut v = saved_json(&saved, false);
                if apply {
                    // A bulk fix: made and committed now. If it can't be, it waits for review
                    // like any other, and the run says why.
                    let applied = me
                        .applier
                        .lock()
                        .ok()
                        .and_then(|a| a.as_ref().map(|f| f(&saved.id)))
                        .unwrap_or_else(|| {
                            Err("this service can't apply fixes by itself".to_owned())
                        });
                    match applied {
                        Ok(a) => {
                            done.commit = a["commit"].as_str().map(str::to_owned);
                            if let Some(why) = a["commit_error"].as_str() {
                                done.error = Some(why.to_owned());
                                done.commit_failed = true;
                            }
                            v = a;
                        }
                        Err(e) => {
                            done.error = Some(format!(
                                "drafted, but not made: {e}; the fixes wait for your review"
                            ));
                        }
                    }
                }
                me.announce("proposal", v.clone());
                done.proposal = Some(v);
            }
            if let Ok(mut s) = me.stops.lock() {
                s.remove(&done.id);
            }
            me.put(done.clone());
            me.announce("agent_fix", json!(done));
        });
        Ok(job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as M;

    const LAYOUT: &str = r#"{"name":"t","layout":[{"match":"03-skills/*/SKILL.md","type":"skill"},{"match":"**/*.md","type":"note"}],"exclude":[]}"#;

    fn long() -> String {
        "word ".repeat(260)
    }

    type Events = std::sync::mpsc::Receiver<(String, Value)>;

    /// A run's events until it ends: its progress (D192: `agent_fix` while running), then the
    /// rest in order, the ending `agent_fix` last.
    fn settle(rx: &Events) -> (Vec<Value>, Vec<(String, Value)>) {
        let (mut progress, mut rest) = (Vec::new(), Vec::new());
        loop {
            let (kind, v) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
            let going =
                kind == "agent_fix" && matches!(v["state"].as_str(), Some("running" | "stopping"));
            if going {
                progress.push(v);
                continue;
            }
            let end = kind == "agent_fix";
            rest.push((kind, v));
            if end {
                return (progress, rest);
            }
        }
    }

    #[cfg(unix)]
    fn fake_agent(dir: &std::path::Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        // Answers with the one edit that shortens the description, as Claude Code would.
        let p = dir.join("claude");
        let edit = json!({"type": "result", "is_error": false, "total_cost_usd": 0.03,
            "structured_output": {"edits": [{"find": format!("\"{}\"", long()), "replace": "\"Keeps things tidy.\""}],
                "note": "Shortened the description."}});
        std::fs::write(
            &p,
            format!("#!/bin/sh\ncat >/dev/null\nprintf '%s\\n' '{edit}'\n"),
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    /// The checks pass over the notes and views the engine itself writes into a project's work list,
    /// asks and baton; an agent asked to "fix" them would only break them.
    #[test]
    fn the_checks_know_what_the_engine_writes() {
        use sy_model::markers::{ENGINE_VIEWS, NOTES};
        assert!(ENGINE_VIEWS.contains(&sy_session::work::NEXT_VIEW));
        assert!(ENGINE_VIEWS.contains(&sy_session::asks::ASKS_VIEW));
        for note in ["goal", "item", "ask", "asks"] {
            assert!(NOTES.contains(&note), "{note}");
        }
    }

    /// Over a real workspace: how many issues an agent could take, what's left out, and how long
    /// the estimate takes (it checks each file alone). `SY_LIVE_ROOT=<workspace> cargo test
    /// -p sy-service the_estimate_over -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_estimate_over_a_live_workspace() {
        let Some(root) = std::env::var_os("SY_LIVE_ROOT").map(PathBuf::from) else {
            return;
        };
        let layout = sy_plan::dialect::layout("wsx").unwrap();
        let mut ix = sy_index::Index::open_in_memory(&root, layout).unwrap();
        ix.refresh().unwrap();
        let report = sy_check::run(&ix).unwrap();
        let shared = Shared::new(Arc::new(M::new(ix)));
        let started = std::time::Instant::now();
        let est = estimate(&shared, &report, None, None).unwrap();
        let mut why: BTreeMap<&str, usize> = BTreeMap::new();
        for l in &est.left_out {
            *why.entry(l.check.as_str()).or_default() += 1;
        }
        eprintln!(
            "{} files, {} issues, {} tokens; left out {why:?}; in {:?}",
            est.files,
            est.issues,
            est.tokens,
            started.elapsed()
        );
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }

    #[cfg(unix)]
    #[test]
    fn a_run_starts_on_the_estimate_and_ends_in_one_proposal() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let path = "03-skills/tidy/SKILL.md";
        let text = format!(
            "---\nname: tidy\ndescription: \"{}\"\n---\n# Tidy\n\nKeeps things tidy.\n",
            long()
        );
        std::fs::create_dir_all(ws.path().join("03-skills/tidy")).unwrap();
        std::fs::write(ws.path().join(path), &text).unwrap();
        let mut ix = sy_index::Index::open_in_memory(
            ws.path(),
            sy_model::layout::Layout::from_json(LAYOUT).unwrap(),
        )
        .unwrap();
        ix.refresh().unwrap();
        let report = sy_check::run(&ix).unwrap();
        let shared = Shared::with_store(
            Arc::new(M::new(ix)),
            sy_write::store::Store::at(data.path()),
        );
        let fixes = Arc::new(AgentFixes::default().with_agent(fake_agent(data.path())));
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = M::new(tx);
        fixes.on_done(move |kind, data| {
            let _ = tx.lock().unwrap().send((kind.to_owned(), data));
        });

        let est = estimate(&shared, &report, None, None).unwrap();
        assert_eq!((est.files, est.issues), (1, 1), "{est:?}");
        assert!(est.tokens > 0);
        let refused = fixes.start(
            &shared,
            &report,
            None,
            None,
            est.tokens + 1,
            1.0,
            None,
            false,
            "2026-10-20T12:00:00-07:00",
        );
        assert!(refused.unwrap_err().contains("confirm the expected cost"));

        let job = fixes
            .start(
                &shared,
                &report,
                None,
                None,
                est.tokens,
                1.0,
                None,
                false,
                "2026-10-20T12:00:00-07:00",
            )
            .unwrap();
        assert_eq!(job.state, "running");
        let (progress, rest) = settle(&rx);
        // D192: the file showed as being drafted, then as drafted, with the proposal so far.
        assert_eq!(progress[0]["in_progress"][0], path, "{progress:?}");
        let last = progress.last().unwrap();
        assert_eq!(
            (
                last["drafted"].as_u64(),
                last["in_progress"].as_array().map(Vec::len)
            ),
            (Some(1), Some(0))
        );
        assert_eq!(
            last["proposal"]["files"][0], path,
            "saved as each file is drafted"
        );
        let (kind, proposal) = rest[0].clone();
        assert_eq!(kind, "proposal");
        assert_eq!(proposal["files"][0], path);
        let (kind, ended) = rest[1].clone();
        assert_eq!(
            (
                kind.as_str(),
                ended["state"].as_str(),
                ended["drafted"].as_u64()
            ),
            ("agent_fix", Some("done"), Some(1)),
            "{ended}"
        );
        assert_eq!(
            std::fs::read_to_string(ws.path().join(path)).unwrap(),
            text,
            "nothing written until accepted"
        );

        // The file now has a proposal waiting, so it's left out of the next estimate.
        let again = estimate(&shared, &report, None, None).unwrap();
        assert_eq!(again.files, 0);
        assert!(again.left_out[0].why.contains("waiting for your review"));
    }

    #[cfg(unix)]
    #[test]
    fn a_bulk_run_is_made_at_once_and_says_why_it_isnt_committed() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let path = "03-skills/tidy/SKILL.md";
        let text = format!(
            "---\nname: tidy\ndescription: \"{}\"\n---\n# Tidy\n\nKeeps things tidy.\n",
            long()
        );
        std::fs::create_dir_all(ws.path().join("03-skills/tidy")).unwrap();
        std::fs::write(ws.path().join(path), &text).unwrap();
        // Changed a minute ago, past the quiet period the writer waits out.
        std::fs::File::options()
            .write(true)
            .open(ws.path().join(path))
            .unwrap()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60))
            .unwrap();
        let mut ix = sy_index::Index::open_in_memory(
            ws.path(),
            sy_model::layout::Layout::from_json(LAYOUT).unwrap(),
        )
        .unwrap();
        ix.refresh().unwrap();
        let report = sy_check::run(&ix).unwrap();
        let shared = Arc::new(Shared::with_store(
            Arc::new(M::new(ix)),
            sy_write::store::Store::at(data.path()),
        ));
        let fixes = Arc::new(AgentFixes::default().with_agent(fake_agent(data.path())));
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = M::new(tx);
        fixes.on_done(move |kind, data| {
            let _ = tx.lock().unwrap().send((kind.to_owned(), data));
        });
        let me = Arc::downgrade(&shared);
        fixes.on_apply(move |id| {
            crate::api::apply_saved(&me.upgrade().unwrap(), id, true).map_err(|e| e.message)
        });

        let est = estimate(&shared, &report, None, None).unwrap();
        let job = fixes
            .start(
                &shared,
                &report,
                None,
                None,
                est.tokens,
                1.0,
                None,
                true,
                "2026-10-28T12:00:00-07:00",
            )
            .unwrap();
        assert!(job.apply);
        let (_, rest) = settle(&rx);
        let (kind, proposal) = rest[0].clone();
        let (_, ended) = rest[1].clone();
        assert_eq!(
            (kind.as_str(), proposal["state"].as_str()),
            ("proposal", Some("applied")),
            "{proposal} {ended}"
        );
        assert_eq!(ended["state"], "done", "{ended}");
        assert!(ended["commit"].is_null());
        assert!(
            ended["error"]
                .as_str()
                .unwrap()
                .contains("isn't a git repository"),
            "{ended}"
        );
        assert_ne!(
            std::fs::read_to_string(ws.path().join(path)).unwrap(),
            text,
            "the fix is made"
        );
        assert!(ended["commit_failed"].as_bool().unwrap(), "{ended}");
    }

    #[test]
    fn a_run_cut_short_by_a_stop_comes_back_interrupted_with_its_drafts() {
        // D192: the service stopped mid-run. On its next start the run reads `interrupted`, with
        // what it drafted kept (in its proposal) and nothing written to the workspace.
        let dir = tempfile::tempdir().unwrap();
        let f = AgentFixes::default().keep_in(dir.path().to_path_buf());
        let job = FixJob {
            id: "fix-1".into(),
            started: "2026-11-07T10:00:00Z".into(),
            state: "running".into(),
            in_progress: vec!["03-skills/a/SKILL.md".into()],
            files: 3,
            tokens: 1,
            results: vec![],
            drafted: 2,
            cost_usd: 0.1,
            proposal: Some(json!({"id": "001-agent-fixes-for-2-files"})),
            error: None,
            apply: true,
            commit: None,
            commit_failed: false,
        };
        f.put(job);
        drop(f);
        let again = AgentFixes::default().keep_in(dir.path().to_path_buf());
        let j = &again.jobs()[0];
        assert_eq!(j.state, "interrupted");
        assert!(j.in_progress.is_empty());
        assert!(
            j.error
                .as_deref()
                .unwrap()
                .contains("2 of 3 files were drafted and kept"),
            "{j:?}"
        );
        assert_eq!(
            j.proposal.as_ref().unwrap()["id"],
            "001-agent-fixes-for-2-files"
        );
        // Nothing to stop: it isn't running here.
        assert!(!again.stop("fix-1"));
    }
}
