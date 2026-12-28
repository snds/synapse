//! Skills written by an agent (Stage 3 item 10, its first half): each outline skill a new
//! workspace starts with, written in full at the person's level in that domain.
//!
//! - **The agent** is Claude Code run headless (D102) with **no tools at all**: it reads only what
//!   the prompt holds (the outline, the person's profile, the rules) and answers with the skill's
//!   body in a JSON Schema the CLI enforces. It never sees or touches a file.
//! - **The engine checks every answer** before it's used: the frontmatter stays exactly as it was
//!   (the name, description, triggers and level are the person's), every writing prompt is gone,
//!   the body opens with the skill's heading and stays within bounds. An answer that fails is
//!   refused, with why, and the outline stays.
//! - **The cost is shown first** and a run starts only when you say so; each skill stops at its
//!   budget, and a run stops starting skills at its total.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::scan::{AgentRun, run_process};

/// About what writing one skill costs: the prompt, the outline and the answer.
pub const TOKENS_PER_SKILL: u64 = 12_000;
/// The mark an outline carries until it's written.
pub const OUTLINE: &str = "> **To be written.**";

/// The rules every answer is written to, sent with each outline.
const RULES: &str = "You are writing one skill for a person's AI workspace. The outline below has the skill's frontmatter and its sections; each _(…)_ line is a prompt saying what goes there.

Write the skill's body in full:
- Replace every _(…)_ prompt with the real thing. Leave none.
- Remove the quoted \"To be written.\" block at the top.
- Write at the level the outline names for this person in this domain: for a hobbyist, teach and define terms; for an expert, skip the basics and give the judgment calls.
- Plain language: the answer first, one idea per sentence, ordinary words, a term explained the first time it's used.
- Keep the outline's headings, in its order. Keep the Related section's links exactly.
- Nothing about any real person, employer, product or private detail beyond what the profile says.
- Between 250 and 1,200 words.

Answer with the body only: everything after the frontmatter's closing ---, starting with the skill's # heading.";

/// The answer's shape, enforced by the agent's CLI.
pub fn answer_schema() -> Value {
    json!({"type": "object", "required": ["body"], "properties": {"body": {"type": "string"}}})
}

/// The skill files under `root` that are still outlines.
pub fn outlines(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root.join("03-skills"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let rel = format!("03-skills/{}/SKILL.md", e.file_name().to_string_lossy());
            std::fs::read_to_string(root.join(&rel))
                .ok()
                .filter(|t| t.contains(OUTLINE))
                .map(|_| rel)
        })
        .collect();
    out.sort();
    out
}

/// The frontmatter (with its closing line) and the body after it.
fn split(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---\n")? + 4 + "\n---\n".len();
    Some((&text[..end], &text[end..]))
}

/// The prompt for one outline.
pub fn prompt(outline: &str, profile: &str) -> String {
    format!(
        "{RULES}\n\n## The person's profile\n\n```yaml\n{profile}```\n\n## The outline\n\n```markdown\n{outline}```\n"
    )
}

/// The written skill: the outline's frontmatter, unchanged, and the agent's body, if it passes.
pub fn assemble(outline: &str, body: &str) -> Result<String, String> {
    let (fm, old_body) = split(outline).ok_or("the outline has no frontmatter")?;
    let body = body.trim_start_matches('\n');
    if body.trim_start().starts_with("---") {
        return Err("the answer brought its own frontmatter".to_owned());
    }
    let heading = old_body
        .lines()
        .find(|l| l.starts_with("# "))
        .unwrap_or_default();
    if !body.starts_with(heading) {
        return Err(format!(
            "the answer doesn't open with the skill's heading ({heading})"
        ));
    }
    if body.contains("_(") || body.contains(OUTLINE) {
        return Err("the answer left a writing prompt in".to_owned());
    }
    let words = body.split_whitespace().count();
    if !(150..=2000).contains(&words) {
        return Err(format!(
            "the answer is {words} words; a skill here is 250 to 1,200"
        ));
    }
    for link in old_body
        .lines()
        .filter(|l| l.starts_with("- **Hub:**") || l.starts_with("- **All skills:**"))
    {
        if !body.contains(link) {
            return Err(format!("the answer dropped a Related link: {link}"));
        }
    }
    Ok(format!("{fm}\n{}{}", body.trim_end(), "\n"))
}

/// Claude Code with no tools, for writing.
#[derive(Debug, Clone)]
pub struct Writer {
    pub program: PathBuf,
    pub model: Option<String>,
    pub budget_usd: Option<f64>,
    pub timeout: Duration,
}

impl Writer {
    pub fn new() -> Writer {
        Writer {
            program: crate::scan::find_claude().unwrap_or_else(|| PathBuf::from("claude")),
            model: None,
            budget_usd: Some(1.0),
            timeout: Duration::from_secs(10 * 60),
        }
    }

    pub fn args(&self) -> Vec<String> {
        self.args_for(&answer_schema())
    }

    /// The same Claude Code, no tools, answering in `schema`'s shape (the fixer's, D114).
    pub fn args_for(&self, schema: &Value) -> Vec<String> {
        let mut a: Vec<String> = [
            "-p",
            "--output-format",
            "json",
            "--tools",
            "",
            "--permission-mode",
            "dontAsk",
            "--restricted",
            "--strict-mcp-config",
            "--no-session-persistence",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        a.push("--json-schema".to_owned());
        a.push(schema.to_string());
        if let Some(m) = &self.model {
            a.extend(["--model".to_owned(), m.clone()]);
        }
        if let Some(b) = self.budget_usd {
            a.extend(["--max-budget-usd".to_owned(), format!("{b}")]);
        }
        a
    }
}

impl Default for Writer {
    fn default() -> Self {
        Writer::new()
    }
}

/// What happened to one outline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub path: String,
    /// `written`, `refused` (an answer that failed the checks), `failed` or `not-run`.
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// The written skill, for a write.
    #[serde(skip)]
    pub text: Option<String>,
}

/// The body from Claude Code's result, and what it cost.
pub fn answer(run: &AgentRun) -> Result<(String, Option<f64>), String> {
    let result = run
        .stdout
        .lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .find(|v| v.get("type").and_then(Value::as_str) == Some("result"))
        .ok_or_else(|| {
            if run.timed_out {
                "stopped at its time limit".to_owned()
            } else {
                "no result from the agent".to_owned()
            }
        })?;
    let cost = result.get("total_cost_usd").and_then(Value::as_f64);
    if result.get("is_error").and_then(Value::as_bool) == Some(true) {
        return Err(format!(
            "the agent stopped: {}",
            result
                .get("subtype")
                .and_then(Value::as_str)
                .unwrap_or("an error")
        ));
    }
    let body = result
        .get("structured_output")
        .and_then(|s| s.get("body"))
        .and_then(Value::as_str)
        .ok_or("the agent answered without the body")?;
    Ok((body.to_owned(), cost))
}

/// Writes each outline in `which` (paths under `root`), `parallel` at a time; once the run has
/// cost `total_usd`, the rest don't start. Nothing is written to disk here: each outcome holds
/// its text, for one proposal.
pub fn run(
    root: &Path,
    which: &[String],
    writer: &(dyn Fn(&str, &Path) -> AgentRun + Sync),
    parallel: usize,
    total_usd: Option<f64>,
) -> Vec<Outcome> {
    let profile = std::fs::read_to_string(root.join("06-context/profile.yaml")).unwrap_or_default();
    run_with(
        root,
        which,
        writer,
        parallel,
        total_usd,
        &|outline| prompt(outline, &profile),
        &assemble,
    )
}

/// [`run`] with its own prompt for an outline, and its own check that turns the outline and the
/// answer's body into the written skill (the reference track's, `sy_harness::research`).
pub fn run_with(
    root: &Path,
    which: &[String],
    writer: &(dyn Fn(&str, &Path) -> AgentRun + Sync),
    parallel: usize,
    total_usd: Option<f64>,
    prompt: &(dyn Fn(&str) -> String + Sync),
    check: &(dyn Fn(&str, &str) -> Result<String, String> + Sync),
) -> Vec<Outcome> {
    let next = AtomicUsize::new(0);
    let spent = Mutex::new(0.0_f64);
    let out: Mutex<Vec<Option<Outcome>>> = Mutex::new(vec![None; which.len()]);
    std::thread::scope(|s| {
        for _ in 0..parallel.max(1).min(which.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(path) = which.get(i) else { break };
                    let mut o = Outcome {
                        path: path.clone(),
                        state: "failed".to_owned(),
                        reason: None,
                        cost_usd: None,
                        text: None,
                    };
                    if total_usd.is_some_and(|t| *spent.lock().expect("spent") >= t) {
                        o.state = "not-run".to_owned();
                        o.reason = Some("the run reached its budget".to_owned());
                    } else {
                        match std::fs::read_to_string(root.join(path)) {
                            Err(e) => o.reason = Some(e.to_string()),
                            Ok(outline) => {
                                let dir = tempfile::tempdir();
                                let run = match &dir {
                                    Ok(d) => writer(&prompt(&outline), d.path()),
                                    Err(e) => AgentRun {
                                        stderr: e.to_string(),
                                        ..AgentRun::default()
                                    },
                                };
                                match answer(&run) {
                                    Err(why) => o.reason = Some(why),
                                    Ok((body, cost)) => {
                                        o.cost_usd = cost;
                                        *spent.lock().expect("spent") += cost.unwrap_or(0.0);
                                        match check(&outline, &body) {
                                            Ok(text) => {
                                                o.state = "written".to_owned();
                                                o.text = Some(text);
                                            }
                                            Err(why) => {
                                                o.state = "refused".to_owned();
                                                o.reason = Some(why);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    out.lock().expect("out")[i] = Some(o);
                }
            });
        }
    });
    out.into_inner()
        .expect("out")
        .into_iter()
        .flatten()
        .collect()
}

/// Claude Code as a writer function for [`run`].
pub fn claude(w: &Writer) -> impl Fn(&str, &Path) -> AgentRun + Sync + '_ {
    move |prompt, dir| run_process(&w.program, &w.args(), prompt, dir, w.timeout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline() -> String {
        let s = crate::create::SkillSpec {
            name: "ux-synthesis".to_owned(),
            kind: "spoke".to_owned(),
            hub: Some("lead-ux".to_owned()),
            level: "expert".to_owned(),
            seniority: None,
            desc: "Turns notes into themes.".to_owned(),
            triggers: "affinity mapping".to_owned(),
            title: None,
        };
        crate::create::skill_file(&s)
    }

    fn body(words: usize) -> String {
        format!(
            "# UX Synthesis\n\n{}\n\n## Related\n\n- **Hub:** [lead-ux](../lead-ux/SKILL.md)\n- **All skills:** [the index](../_INDEX.md)\n",
            "word ".repeat(words)
        )
    }

    #[test]
    fn a_written_body_keeps_the_frontmatter_and_passes_only_when_complete() {
        let o = outline();
        assert!(o.contains(OUTLINE));
        let written = assemble(&o, &body(300)).unwrap();
        assert_eq!(
            split(&written).unwrap().0,
            split(&o).unwrap().0,
            "the frontmatter is the person's"
        );
        assert!(!written.contains(OUTLINE));
        assert!(
            assemble(&o, "# UX Synthesis\n\n_(still a prompt)_\n")
                .unwrap_err()
                .contains("writing prompt")
        );
        assert!(assemble(&o, &body(20)).unwrap_err().contains("words"));
        assert!(
            assemble(&o, &body(300).replace("# UX Synthesis", "# Something else"))
                .unwrap_err()
                .contains("heading")
        );
        assert!(
            assemble(
                &o,
                &body(300).replace("- **Hub:** [lead-ux](../lead-ux/SKILL.md)\n", "")
            )
            .unwrap_err()
            .contains("Related link")
        );
        assert!(
            assemble(&o, &format!("---\nname: x\n---\n{}", body(300)))
                .unwrap_err()
                .contains("frontmatter")
        );
    }

    #[test]
    fn the_writer_has_no_tools_and_runs_stop_at_their_budget() {
        let a = Writer::new().args();
        let at = a.iter().position(|x| x == "--tools").unwrap();
        assert_eq!(a[at + 1], "", "no tools at all");
        assert!(
            a.iter().any(|x| x == "--restricted")
                && !a.iter().any(|x| x.contains("Bash") || x == "--add-dir")
        );

        let ws = tempfile::tempdir().unwrap();
        let mut paths = Vec::new();
        for n in ["a", "b", "c"] {
            let p = ws.path().join(format!("03-skills/{n}/SKILL.md"));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, outline()).unwrap();
            paths.push(format!("03-skills/{n}/SKILL.md"));
        }
        std::fs::write(ws.path().join("03-skills/a/SKILL.md"), "# Done\n").unwrap();
        assert_eq!(
            outlines(ws.path()),
            ["03-skills/b/SKILL.md", "03-skills/c/SKILL.md"]
        );
        let good = |_: &str, _: &Path| {
            AgentRun {
            stdout: json!({"type": "result", "subtype": "success", "total_cost_usd": 0.5, "structured_output": {"body": body(300)}}).to_string(),
            ..AgentRun::default()
        }
        };
        let all = run(ws.path(), &paths[1..], &good, 1, Some(0.5));
        assert_eq!(
            all.iter().map(|o| o.state.as_str()).collect::<Vec<_>>(),
            ["written", "not-run"]
        );
        assert!(
            all[0]
                .text
                .as_ref()
                .unwrap()
                .starts_with("---\nname: ux-synthesis\n")
        );
        let lazy = |_: &str, _: &Path| {
            AgentRun {
            stdout: json!({"type": "result", "subtype": "success", "structured_output": {"body": "# UX Synthesis\n\n_(later)_\n"}}).to_string(),
            ..AgentRun::default()
        }
        };
        let refused = run(ws.path(), &paths[1..2], &lazy, 1, None);
        assert_eq!(
            (refused[0].state.as_str(), refused[0].reason.as_deref()),
            ("refused", Some("the answer left a writing prompt in"))
        );
    }
}
