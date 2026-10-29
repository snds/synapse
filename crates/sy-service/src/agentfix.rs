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
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::{Value, json};
use sy_check::CheckReport;
use sy_plan::fixer::{self, Ask, Asked, Fixed};

use crate::api::{Shared, saved_json};

/// Checks an agent isn't asked to fix, and why. The agent sees one file and nothing else, so a fix
/// that depends on the rest of the workspace (where a link should point, what a tool does) would
/// be a guess, and a baton's history moves word for word rather than being rewritten.
pub const NOT_FOR_AGENTS: [(&str, &str); 3] = [
    (
        "batons.size",
        "a baton's older history moves word for word, which the workspace app does; a rewrite could lose some",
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
#[derive(Debug, Clone, Serialize)]
pub struct FixJob {
    pub id: String,
    pub started: String,
    /// `running`, `done` or `failed`.
    pub state: String,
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
}

type Notify = Box<dyn Fn(&str, Value) + Send + Sync>;
/// Applies a saved proposal by id and commits it, answering the commit (or none) and why not.
type Apply = Box<dyn Fn(&str) -> Result<Value, String> + Send + Sync>;

/// The runs, the agent they use, and who hears when one ends.
#[derive(Default)]
pub struct AgentFixes {
    jobs: Mutex<Vec<FixJob>>,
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
/// migration-pending, of the checks and files asked for, in no file a proposal already waits on.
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
        }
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
        };
        self.put(job.clone());
        let (me, mut done) = (Arc::clone(self), job.clone());
        std::thread::spawn(move || {
            let mut writer = sy_plan::author::Writer::new();
            writer.program = program;
            writer.budget_usd = Some(budget_usd);
            let results = fixer::run(
                &root,
                &layout,
                &est.asks,
                &fixer::claude(&writer),
                PARALLEL,
                total_usd,
            );
            done.cost_usd = results.iter().filter_map(|r| r.cost_usd).sum();
            let changes: Vec<sy_write::Change> = results
                .iter()
                .filter_map(|r| {
                    Some(sy_write::Change::new(
                        &r.path,
                        r.before.clone()?.into_bytes(),
                        r.after.clone()?.into_bytes(),
                    ))
                })
                .collect();
            done.drafted = changes.len();
            done.state = "done".to_owned();
            if !changes.is_empty() {
                let n = changes.len();
                let proposal = sy_write::Proposal {
                    title: format!(
                        "Agent fixes for {n} {}",
                        if n == 1 { "file" } else { "files" }
                    ),
                    why:
                        "drafted by an agent on your OK; the checks ran before and after, and each \
                          file's issues are gone with nothing serious added"
                            .to_owned(),
                    changes,
                };
                let created =
                    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                match store.save(&proposal, &created) {
                    Ok(saved) => {
                        let mut v = saved_json(&saved, false);
                        if apply {
                            // A bulk fix: made and committed now. If it can't be, it waits for
                            // review like any other, and the run says why.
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
                    Err(e) => {
                        done.state = "failed".to_owned();
                        done.error = Some(format!("the drafted fixes weren't saved: {e}"));
                    }
                }
            }
            done.results = results;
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
        let (kind, proposal) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        assert_eq!(kind, "proposal");
        assert_eq!(proposal["files"][0], path);
        let (kind, ended) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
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
        let (kind, proposal) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        let (_, ended) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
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
    }
}
