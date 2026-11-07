//! Agent-drafted fixes (Sean's UI review round 2, F22; D114). Most issues need an edit someone has
//! to write: 63 of the real workspace's 70 have no automatic fix. An agent writes the edit, one
//! file at a time, and the engine decides whether it's a fix:
//!
//! - **The agent has no tools** (the writer's Claude Code, `--tools ""`): it sees one file's text
//!   and its issues, and answers with edits in a fixed shape: each the exact text to find, once,
//!   and what replaces it. It can't read, write or run anything, and the rest of the file stays
//!   byte for byte, since only the edits change it. (Edits, not the whole new file: a skill file
//!   runs to tens of kilobytes, and writing it all back would cost as much again.)
//! - **The answer is checked, not trusted.** The same checks run on the file before and after, in
//!   a throwaway copy: the issues asked about must be gone, and the answer may add no high or
//!   critical issue the original didn't have. An answer that fails is refused with the reason.
//! - **Nothing is written here.** Each drafted file comes back with its text, for one proposal you
//!   review and accept (or not), with undo.
//! - **It costs model use,** so the caller shows the estimate first and runs only on your OK; each
//!   file stops at the writer's budget and the run at its total.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Serialize;
use serde_json::{Value, json};
use sy_model::layout::Layout;

use crate::scan::AgentRun;

/// The prompt's own length, and the answer's, in tokens (bytes over four).
pub const TOKENS_PER_FILE: u64 = 2_500;

/// The shape the agent answers in.
pub fn answer_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "edits": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "find": {"type": "string", "description": "Exact text from the file, found once."},
                        "replace": {"type": "string", "description": "What replaces it."}
                    },
                    "required": ["find", "replace"],
                    "additionalProperties": false
                }
            },
            "note": {"type": "string", "description": "One sentence: what changed."}
        },
        "required": ["edits", "note"],
        "additionalProperties": false
    })
}

/// The file with `edits` made: each `find` must be in `text` exactly once, and no two may
/// overlap, so an edit can't land somewhere the agent didn't mean.
pub fn apply_edits(text: &str, edits: &[(String, String)]) -> Result<String, String> {
    if edits.is_empty() {
        return Err("the answer has no edits".to_owned());
    }
    let mut at: Vec<(usize, &str, &str)> = Vec::new();
    for (find, replace) in edits {
        if find.is_empty() {
            return Err("an edit finds nothing".to_owned());
        }
        let mut hits = text.match_indices(find.as_str());
        let Some((i, _)) = hits.next() else {
            return Err(format!(
                "an edit's text isn't in the file: {:?}",
                short(find)
            ));
        };
        if hits.next().is_some() {
            return Err(format!(
                "an edit's text is in the file more than once: {:?}",
                short(find)
            ));
        }
        at.push((i, find, replace));
    }
    at.sort_by_key(|a| a.0);
    if at.windows(2).any(|w| w[0].0 + w[0].1.len() > w[1].0) {
        return Err("two edits overlap".to_owned());
    }
    let (mut out, mut from) = (String::with_capacity(text.len()), 0);
    for (i, find, replace) in at {
        out.push_str(&text[from..i]);
        out.push_str(replace);
        from = i + find.len();
    }
    out.push_str(&text[from..]);
    Ok(out)
}

fn short(s: &str) -> String {
    let t: String = s.chars().take(60).collect();
    if t.len() < s.len() {
        format!("{t}…")
    } else {
        t
    }
}

/// One issue to fix in a file: the check that found it, what it says, and how to fix it. `fix` is
/// what the agent is told; `change` is what a person reads before the run, in a plain sentence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asked {
    pub check: String,
    pub summary: String,
    pub fix: String,
    pub change: String,
}

/// One file and its issues.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ask {
    pub path: String,
    pub issues: Vec<Asked>,
}

/// The tokens a run of `asks` is likely to cost: each file read once, plus the prompt and the edits.
pub fn estimate(root: &Path, asks: &[Ask]) -> u64 {
    asks.iter()
        .map(|a| {
            let bytes = std::fs::metadata(root.join(&a.path)).map_or(0, |m| m.len());
            bytes / 4 + TOKENS_PER_FILE
        })
        .sum()
}

/// What the agent is asked.
pub fn prompt(path: &str, text: &str, issues: &[Asked]) -> String {
    let list: Vec<String> = issues
        .iter()
        .map(|i| format!("- {} ({}). How to fix it: {}", i.summary, i.check, i.fix))
        .collect();
    format!(
        "You fix one file in a plain-text workspace of Markdown notes and skills. \
         Change only what the issues below need, and keep every other byte exactly as it is: \
         the same frontmatter keys in the same order, the same headings, the same links, the same \
         line endings. Don't add commentary to the file. Write in the file's own voice.\n\n\
         The file is `{path}`. Its issues:\n{}\n\n\
         Answer with `edits`: for each change, `find` is exact text copied from the file that \
         appears in it only once (include enough of the line to be unique) and `replace` is \
         what replaces it. Edit nothing else. Add `note`, one sentence saying what you \
         changed.\n\n<file>\n{text}\n</file>\n",
        list.join("\n")
    )
}

/// The asks a run can verify: the issues whose check finds them in the file alone. A check that
/// needs the rest of the workspace (a broken link, a duplicate name) couldn't tell a fix from a
/// change, so its issues are left out before anything is spent, each as (path, check, reason).
pub fn checkable(
    root: &Path,
    layout: &Layout,
    asks: Vec<Ask>,
) -> (Vec<Ask>, Vec<(String, String, String)>) {
    let (mut keep, mut left) = (Vec::new(), Vec::new());
    for mut ask in asks {
        let found = std::fs::read_to_string(root.join(&ask.path))
            .map_err(|e| e.to_string())
            .and_then(|text| issues_alone(&ask.path, &text, layout));
        match found {
            Err(e) => left.extend(
                ask.issues
                    .into_iter()
                    .map(|a| (ask.path.clone(), a.check, e.clone())),
            ),
            Ok(found) => {
                let (alone, rest): (Vec<Asked>, Vec<Asked>) = ask
                    .issues
                    .into_iter()
                    .partition(|a| found.iter().any(|(c, _)| c == &a.check));
                for r in rest {
                    left.push((
                        ask.path.clone(),
                        r.check,
                        format!("needs the rest of the workspace to check: {}", r.summary),
                    ));
                }
                if !alone.is_empty() {
                    ask.issues = alone;
                    keep.push(ask);
                }
            }
        }
    }
    (keep, left)
}

/// What happened to one file.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Fixed {
    pub path: String,
    /// `drafted`, `refused` (an answer that didn't fix it, or broke something), `failed` or
    /// `not-run` (the run reached its budget first).
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(skip)]
    pub before: Option<String>,
    #[serde(skip)]
    pub after: Option<String>,
}

/// An agent's answer: its edits (find, replace), its note, and what it cost.
type Answer = (Vec<(String, String)>, String, Option<f64>);

/// The edits, the note and the cost from Claude Code's result.
fn answer(run: &AgentRun) -> Result<Answer, String> {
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
    let out = result
        .get("structured_output")
        .ok_or("the agent answered in another shape")?;
    let edits = out["edits"]
        .as_array()
        .ok_or("the agent answered without edits")?
        .iter()
        .map(|e| match (e["find"].as_str(), e["replace"].as_str()) {
            (Some(f), Some(r)) => Ok((f.to_owned(), r.to_owned())),
            _ => Err("an edit is missing its text".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let note = out["note"].as_str().unwrap_or("").trim().to_owned();
    Ok((edits, note, cost))
}

/// The issues the checks find in one file, alone in a throwaway workspace with `layout`, as
/// (check, severity) pairs. Checks that need the rest of the workspace (links, edges) see the file
/// alone both times, so comparing before with after is fair.
fn issues_alone(path: &str, text: &str, layout: &Layout) -> Result<Vec<(String, String)>, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = dir.path().join(path);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&file, text).map_err(|e| e.to_string())?;
    let mut ix =
        sy_index::Index::open_in_memory(dir.path(), layout.clone()).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    let report = sy_check::run(&ix).map_err(|e| e.to_string())?;
    Ok(report
        .issues
        .iter()
        // A migration-pending note shares its check's name with the defect it isn't (an invalid
        // frontmatter fixed into a valid but unmigrated one is still `structure.schema`), so it
        // would read as "still there". It's never asked about, so it's never counted.
        .filter(|i| i.nodes.iter().any(|n| n == path) && !i.is_pending())
        .map(|i| (i.check.clone(), format!("{:?}", i.severity).to_lowercase()))
        .collect())
}

/// The triggers a file's frontmatter lists (`triggers`, or `metadata.triggers`), lowercased. A
/// list or a comma-separated string; none when the file has no readable frontmatter.
fn triggers_of(text: &str) -> std::collections::BTreeSet<String> {
    use sy_index::parse::{Frontmatter, frontmatter_of};
    let Frontmatter::Ok(fm) = frontmatter_of(text) else {
        return Default::default();
    };
    let v = fm
        .get("triggers")
        .or_else(|| fm.get("metadata").and_then(|m| m.get("triggers")));
    let words: Vec<String> = match v {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        Some(Value::String(s)) => s.split(',').map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    words
        .into_iter()
        .map(|w| w.trim().to_lowercase())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Whether `after` fixes `asked` in `path` without breaking anything `before` didn't break.
pub fn verify(
    path: &str,
    before: &str,
    after: &str,
    asked: &[Asked],
    layout: &Layout,
) -> Result<(), String> {
    if after.trim().is_empty() {
        return Err("the answer is empty".to_owned());
    }
    if after == before {
        return Err("the answer changes nothing".to_owned());
    }
    // A fix can shorten a line a lot (a long description), but an answer missing half the
    // file's lines is a truncated answer, not a fix.
    if after.lines().count() * 2 < before.lines().count() {
        return Err("the answer drops half the file's lines".to_owned());
    }
    // A fix for one limit must not break another (graceful growth, 2026-11-07): moving phrases
    // into `triggers` to shorten a description is how 31 shared triggers came about.
    let (had, has) = (triggers_of(before), triggers_of(after));
    if let Some(added) = has.difference(&had).next() {
        return Err(format!(
            "the answer adds a trigger ({added}): a phrase two skills share costs tokens; move detail into the body instead"
        ));
    }
    let was = issues_alone(path, before, layout)?;
    if let Some(blind) = asked
        .iter()
        .find(|a| !was.iter().any(|(c, _)| c == &a.check))
    {
        return Err(format!("can't be checked on its own: {}", blind.summary));
    }
    let now = issues_alone(path, after, layout)?;
    if let Some(still) = asked
        .iter()
        .find(|a| now.iter().any(|(c, _)| c == &a.check))
    {
        return Err(format!("still there: {}", still.summary));
    }
    let serious = |s: &str| s == "critical" || s == "high";
    if let Some((check, _)) = now
        .iter()
        .find(|(c, s)| serious(s) && !was.iter().any(|(wc, _)| wc == c))
    {
        return Err(format!("the answer adds a new issue: {check}"));
    }
    Ok(())
}

/// Drafts a fix for each of `asks` (paths under `root`), `parallel` at a time; once the run has
/// cost `total_usd`, the rest don't start. Nothing is written: each drafted file holds its text.
pub fn run(
    root: &Path,
    layout: &Layout,
    asks: &[Ask],
    writer: &(dyn Fn(&str, &Path) -> AgentRun + Sync),
    parallel: usize,
    total_usd: Option<f64>,
) -> Vec<Fixed> {
    let stop = std::sync::atomic::AtomicBool::new(false);
    run_with(
        root,
        layout,
        asks,
        writer,
        parallel,
        total_usd,
        &|_| {},
        &stop,
    )
}

/// What a run says as it goes, so a person can see where it is (D192).
#[derive(Debug, Clone)]
pub enum Progress {
    /// A file is being drafted now.
    Started(String),
    /// A file is done, drafted or not.
    Finished(Fixed),
}

/// [`run`], telling `progress` as each file starts and finishes. Once `stop` is set, no new file
/// starts; the files already being drafted finish, and the rest come back `not-run`.
#[allow(clippy::too_many_arguments)]
pub fn run_with(
    root: &Path,
    layout: &Layout,
    asks: &[Ask],
    writer: &(dyn Fn(&str, &Path) -> AgentRun + Sync),
    parallel: usize,
    total_usd: Option<f64>,
    progress: &(dyn Fn(Progress) + Sync),
    stop: &std::sync::atomic::AtomicBool,
) -> Vec<Fixed> {
    let next = AtomicUsize::new(0);
    let spent = Mutex::new(0.0_f64);
    let out: Mutex<Vec<Option<Fixed>>> = Mutex::new(vec![None; asks.len()]);
    std::thread::scope(|s| {
        for _ in 0..parallel.max(1).min(asks.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(ask) = asks.get(i) else { break };
                    let f = if stop.load(Ordering::SeqCst) {
                        Fixed::new(ask, "not-run", Some("the run was stopped".to_owned()))
                    } else if total_usd.is_some_and(|t| *spent.lock().expect("spent") >= t) {
                        Fixed::new(
                            ask,
                            "not-run",
                            Some("the run reached its budget".to_owned()),
                        )
                    } else {
                        progress(Progress::Started(ask.path.clone()));
                        let f = one(root, layout, ask, writer);
                        *spent.lock().expect("spent") += f.cost_usd.unwrap_or(0.0);
                        f
                    };
                    progress(Progress::Finished(f.clone()));
                    out.lock().expect("out")[i] = Some(f);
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

impl Fixed {
    fn new(ask: &Ask, state: &str, reason: Option<String>) -> Fixed {
        Fixed {
            path: ask.path.clone(),
            state: state.to_owned(),
            reason,
            note: None,
            cost_usd: None,
            before: None,
            after: None,
        }
    }
}

/// One file: asked, its edits made, and the result checked.
fn one(
    root: &Path,
    layout: &Layout,
    ask: &Ask,
    writer: &(dyn Fn(&str, &Path) -> AgentRun + Sync),
) -> Fixed {
    let before = match std::fs::read_to_string(root.join(&ask.path)) {
        Ok(t) => t,
        Err(e) => return Fixed::new(ask, "failed", Some(e.to_string())),
    };
    let run = match tempfile::tempdir() {
        Ok(d) => writer(&prompt(&ask.path, &before, &ask.issues), d.path()),
        Err(e) => return Fixed::new(ask, "failed", Some(e.to_string())),
    };
    let (edits, note, cost) = match answer(&run) {
        Ok(a) => a,
        Err(why) => return Fixed::new(ask, "failed", Some(why)),
    };
    let checked = apply_edits(&before, &edits)
        .and_then(|after| verify(&ask.path, &before, &after, &ask.issues, layout).map(|()| after));
    let mut f = match checked {
        Ok(after) => Fixed {
            note: Some(note),
            before: Some(before),
            after: Some(after),
            ..Fixed::new(ask, "drafted", None)
        },
        Err(why) => Fixed::new(ask, "refused", Some(why)),
    };
    f.cost_usd = cost;
    f
}

/// Claude Code as the fixer's writer: the writer's own setup, answering in [`answer_schema`].
pub fn claude(w: &crate::author::Writer) -> impl Fn(&str, &Path) -> AgentRun + Sync + '_ {
    move |prompt, dir| {
        crate::scan::run_process(
            &w.program,
            &w.args_for(&answer_schema()),
            prompt,
            dir,
            w.timeout,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUT: &str = r#"{"name":"t","layout":[{"match":"03-skills/*/SKILL.md","type":"skill"},{"match":"**/*.md","type":"note"}],"exclude":[]}"#;
    const PATH: &str = "03-skills/tidy/SKILL.md";

    fn skill(desc: &str) -> String {
        format!("---\nname: tidy\ndescription: \"{desc}\"\n---\n# Tidy\n\nKeeps things tidy.\n")
    }

    fn reply(edits: &[(&str, &str)], cost: f64) -> AgentRun {
        let edits: Vec<Value> = edits
            .iter()
            .map(|(f, r)| json!({"find": f, "replace": r}))
            .collect();
        let r = json!({"type": "result", "is_error": false, "total_cost_usd": cost,
            "structured_output": {"edits": edits, "note": "Shortened the description."}});
        AgentRun {
            stdout: r.to_string(),
            ..AgentRun::default()
        }
    }

    /// A workspace with one skill whose description is too long, and the ask to fix it.
    fn long_skill() -> (tempfile::TempDir, Layout, String, Ask) {
        let d = tempfile::tempdir().unwrap();
        let long = skill(&"word ".repeat(260));
        std::fs::create_dir_all(d.path().join("03-skills/tidy")).unwrap();
        std::fs::write(d.path().join(PATH), &long).unwrap();
        let layout = Layout::from_json(LAYOUT).unwrap();
        let check = issues_alone(PATH, &long, &layout)
            .unwrap()
            .into_iter()
            .find(|(c, _)| c.contains("description"))
            .expect("a description issue")
            .0;
        let ask = Ask {
            path: PATH.to_owned(),
            issues: vec![Asked {
                check,
                summary: "too long".into(),
                fix: "shorten it".into(),
                change: String::new(),
            }],
        };
        (d, layout, long, ask)
    }

    /// A note whose title holds ": " is invalid YAML; quoted, it's valid but not yet migrated,
    /// which the checks note under the same name. That note isn't the issue, so it's fixed.
    #[test]
    fn a_fix_that_leaves_only_a_migration_note_is_a_fix() {
        let layout = crate::dialect::layout("wsx").unwrap();
        let path = "07-projects/25-fontface/notes/plan.md";
        let before = "---\ntitle: Fontface — fonts: a plan\ntype: note\n---\n# Plan\n";
        let after = "---\ntitle: \"Fontface — fonts: a plan\"\ntype: note\n---\n# Plan\n";
        let asked = [Asked {
            check: "structure.schema".into(),
            summary: "Frontmatter no YAML reader accepts".into(),
            fix: "Quote the value the message points at.".into(),
            change: String::new(),
        }];
        assert_eq!(verify(path, before, after, &asked, &layout), Ok(()));
        assert!(
            verify(
                path,
                before,
                &before.replace("# Plan", "# Plans"),
                &asked,
                &layout
            )
            .unwrap_err()
            .contains("still there")
        );
    }

    /// Graceful growth (2026-11-07): an answer that shortens a description by moving its phrases
    /// into `triggers` is refused, however well it fixes the length.
    #[test]
    fn a_fix_that_adds_triggers_is_refused() {
        let (_d, layout, long, ask) = long_skill();
        let before = long.replacen("---\n", "---\ntriggers: [tidy]\n", 1);
        let short = "\"Keeps things tidy. Use for tidying.\"";
        let old = format!("\"{}\"", "word ".repeat(260));
        let after = before
            .replace(&old, short)
            .replace("triggers: [tidy]", "triggers: [tidy, word cleanup]");
        let why = verify(PATH, &before, &after, &ask.issues, &layout).unwrap_err();
        assert!(why.contains("adds a trigger (word cleanup)"), "{why}");
        let fine = before.replace(&old, short);
        assert_eq!(verify(PATH, &before, &fine, &ask.issues, &layout), Ok(()));
    }

    #[test]
    fn edits_land_once_and_only_where_found() {
        let e = |f: &str, r: &str| (f.to_owned(), r.to_owned());
        assert_eq!(
            apply_edits("a b c", &[e("b", "B"), e("c", "C")]).unwrap(),
            "a B C"
        );
        assert!(
            apply_edits("a a", &[e("a", "b")])
                .unwrap_err()
                .contains("more than once")
        );
        assert!(
            apply_edits("abc", &[e("x", "y")])
                .unwrap_err()
                .contains("isn't in the file")
        );
        assert!(
            apply_edits("abc", &[e("ab", "1"), e("bc", "2")])
                .unwrap_err()
                .contains("overlap")
        );
        assert!(apply_edits("abc", &[]).is_err());
    }

    #[test]
    fn an_answer_that_fixes_it_is_drafted_and_nothing_is_written() {
        let (d, layout, long, ask) = long_skill();
        let old = format!("\"{}\"", "word ".repeat(260));
        let fix = [(old.as_str(), "\"Keeps things tidy. Use for tidying.\"")];
        let fixed = run(
            d.path(),
            &layout,
            std::slice::from_ref(&ask),
            &|_, _| reply(&fix, 0.02),
            1,
            None,
        );
        assert_eq!(fixed[0].state, "drafted", "{fixed:?}");
        assert_eq!(
            fixed[0].after.as_deref(),
            Some(skill("Keeps things tidy. Use for tidying.").as_str())
        );
        assert_eq!(fixed[0].cost_usd, Some(0.02));
        let on_disk = std::fs::read_to_string(d.path().join(PATH)).unwrap();
        assert_eq!(on_disk, long, "nothing written");
        // An answer that leaves the issue, or misses the file, is refused with the reason.
        let worse = format!("\"{}\"", "word ".repeat(300));
        let still = run(
            d.path(),
            &layout,
            std::slice::from_ref(&ask),
            &|_, _| reply(&[(old.as_str(), worse.as_str())], 0.02),
            1,
            None,
        );
        assert!(
            still[0]
                .reason
                .as_deref()
                .unwrap_or("")
                .contains("still there"),
            "{still:?}"
        );
        let missed = run(
            d.path(),
            &layout,
            std::slice::from_ref(&ask),
            &|_, _| reply(&[("nowhere", "x")], 0.02),
            1,
            None,
        );
        assert_eq!(missed[0].state, "refused");
        // A run past its budget doesn't start the rest.
        let two = [ask.clone(), ask];
        let capped = run(
            d.path(),
            &layout,
            &two,
            &|_, _| reply(&fix, 1.0),
            1,
            Some(0.5),
        );
        assert_eq!(
            (capped[0].state.as_str(), capped[1].state.as_str()),
            ("drafted", "not-run")
        );
    }

    #[test]
    fn a_run_says_where_it_is_and_stops_when_asked() {
        // D192: each file is reported as it starts and as it finishes; once stopped, the files
        // not begun come back `not-run`, with the reason, and nothing more is asked.
        let (d, layout, _, ask) = long_skill();
        let old = format!("\"{}\"", "word ".repeat(260));
        let fix = [(old.as_str(), "\"Keeps things tidy.\"")];
        let three = [ask.clone(), ask.clone(), ask];
        let seen = Mutex::new(Vec::new());
        let stop = std::sync::atomic::AtomicBool::new(false);
        let asked = AtomicUsize::new(0);
        let fixed = run_with(
            d.path(),
            &layout,
            &three,
            &|_, _| {
                // The first file's answer stops the run: the second and third never start.
                asked.fetch_add(1, Ordering::SeqCst);
                stop.store(true, Ordering::SeqCst);
                reply(&fix, 0.01)
            },
            1,
            None,
            &|p| {
                seen.lock().unwrap().push(match p {
                    Progress::Started(_) => "started".to_owned(),
                    Progress::Finished(f) => f.state,
                })
            },
            &stop,
        );
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert_eq!(
            *seen.lock().unwrap(),
            ["started", "drafted", "not-run", "not-run"]
        );
        assert_eq!(fixed[2].reason.as_deref(), Some("the run was stopped"));
    }

    #[test]
    fn only_issues_a_file_shows_alone_are_asked_about() {
        let (d, layout, _, mut ask) = long_skill();
        ask.issues.push(Asked {
            check: "identity.unique".into(),
            summary: "shares a name".into(),
            fix: "rename".into(),
            change: String::new(),
        });
        let (keep, left) = checkable(d.path(), &layout, vec![ask]);
        assert_eq!(keep.len(), 1);
        assert_eq!(keep[0].issues.len(), 1, "only the one it can verify");
        assert_eq!(left[0].1, "identity.unique");
        assert!(left[0].2.contains("rest of the workspace"), "{left:?}");
    }

    #[test]
    fn the_agent_is_asked_for_only_the_fix_and_has_no_tools() {
        let p = prompt(
            "a.md",
            "text",
            &[Asked {
                check: "c".into(),
                summary: "s".into(),
                fix: "f".into(),
                change: String::new(),
            }],
        );
        assert!(p.contains("keep every other byte") && p.contains("<file>\ntext\n</file>"));
        let w = crate::author::Writer::new();
        let a = w.args_for(&answer_schema());
        let at = a.iter().position(|x| x == "--tools").unwrap();
        assert_eq!(a[at + 1], "", "no tools");
        assert!(
            a.iter().any(|x| x.contains("\"edits\"")),
            "answers in the fixer's shape"
        );
    }
}
