//! Task replay for the change evaluator, before the agent bridge (plan 16 step 6a, D186, D189).
//!
//! The strongest test of a change is whether real work goes better with it. A replay runs a
//! fixed task set twice, in two copies of the workspace: **before** the change (its parent
//! commit) and **after** it (the change's own commit), so nothing else that changed since is
//! measured. Until Stage 5's agent bridge exists, the app can't start sessions itself, so this
//! follows calibration's approved pattern (D159): `start` writes the copies, the isolation
//! settings and one command per session, and the owner runs them.
//!
//! - **The task set is held out.** Each task has a request and a rubric. Sessions get only the
//!   request; the settings deny the task file, the replay's key and grades, held-out folders,
//!   sealed files and memory (D159).
//! - **Grading is blind.** Each task's two answers are labelled A and B in an order drawn from
//!   the change id, and the key that says which is which stays beside the grades. The grader
//!   scores each answer against the rubric without knowing which side it came from.
//! - **The author never grades alone (D186).** The grader is named in the grades, and a grader
//!   who is the change's own author is refused. A grade by the owner gives an `owner` verdict;
//!   by anyone else, `check`.
//! - **The verdict (plan 05 metric 12):** the change holds when the after side scores at least
//!   as well as the before side on 90% of the tasks; otherwise it regressed. It's proposed for
//!   review like every verdict, never written on its own (D184).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Equal or better on at least this share of tasks (plan 05 metric 12).
pub const HOLD_SHARE: f64 = 0.9;
/// The answer each session writes at the root of its copy.
pub const ANSWER: &str = "REPLAY-ANSWER.md";

/// One task in the held-out set.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    pub request: String,
    /// What a good answer does, one criterion per line. Only the grader sees it.
    pub rubric: Vec<String>,
}

/// The held-out task set (`replay-tasks/1`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TaskSet {
    pub format: String,
    pub tasks: Vec<Task>,
}

impl TaskSet {
    pub fn parse(text: &str) -> Result<TaskSet, String> {
        let set: TaskSet = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if set.format != "replay-tasks/1" {
            return Err(format!("format is {:?}, not replay-tasks/1", set.format));
        }
        if set.tasks.is_empty() {
            return Err("the task set has no tasks".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for t in &set.tasks {
            if !ids.insert(t.id.as_str()) {
                return Err(format!("task id {} is used twice", t.id));
            }
            if t.request.trim().is_empty() || t.rubric.is_empty() {
                return Err(format!(
                    "task {} needs a request and at least one rubric line",
                    t.id
                ));
            }
        }
        Ok(set)
    }
}

/// Which side each task's A answer came from, by task id: true when A is the after side.
pub fn blind_order(change: &str, tasks: &[Task]) -> Vec<(String, bool)> {
    tasks
        .iter()
        .map(|t| {
            let h = blake3::hash(format!("{change}\u{0}{}", t.id).as_bytes());
            (t.id.clone(), h.as_bytes()[0] & 1 == 1)
        })
        .collect()
}

/// The isolation settings for a replay session: calibration's (D159), plus the replay's own
/// key, grades and task file out of reach.
pub fn isolation(
    memory_plugins: &[String],
    enabled: &serde_json::Map<String, Value>,
    out: &Path,
    tasks: &Path,
) -> Value {
    let mut v = crate::calibrate::isolation(memory_plugins, enabled);
    let extra = [
        format!("Read({})", rule_path(&out.join("key.json"))),
        format!("Read({})", rule_path(&out.join("grades.json"))),
        format!("Read({})", rule_path(tasks)),
    ];
    if let Some(deny) = v
        .pointer_mut("/permissions/deny")
        .and_then(Value::as_array_mut)
    {
        deny.extend(extra.into_iter().map(Value::String));
    }
    v["env"] = json!({"SY_REPLAY": "1"});
    v
}

/// An absolute path as Claude Code's permission rules write one: `//` and forward slashes, with a
/// Windows drive as `/c/…`. A rule starting with a single `/` is relative to the settings file.
fn rule_path(p: &Path) -> String {
    let s = p.display().to_string().replace('\\', "/");
    let drive = match s.as_bytes() {
        [d, b':', ..] if d.is_ascii_alphabetic() => Some(char::from(d.to_ascii_lowercase())),
        _ => None,
    };
    let s = match drive {
        Some(d) => format!("/{d}{}", &s[2..]),
        None => s,
    };
    format!("/{s}")
}

/// The prompt one replay session starts with: the task's request, never its rubric.
pub fn prompt(task: &Task) -> String {
    format!(
        "{} When you're done, write your answer to {ANSWER} at the root of this folder, then say only \"done\". Don't read held-out folders, sealed files, memory or other sessions.",
        task.request.trim()
    )
}

/// The blank grading sheet: each task's two answers as A and B, with the rubric.
pub fn grades_template(change: &str, set: &TaskSet) -> Value {
    json!({
        "format": "replay-grades/1",
        "change": change,
        "grader": "",
        "tasks": set.tasks.iter().map(|t| json!({
            "id": t.id, "rubric": t.rubric,
            "A": {"answer": format!("{}/A/{ANSWER}", t.id), "met": null},
            "B": {"answer": format!("{}/B/{ANSWER}", t.id), "met": null},
        })).collect::<Vec<_>>(),
    })
}

/// A replay's result for one change.
#[derive(Debug, Clone, PartialEq)]
pub struct Scored {
    pub verdict: String,
    pub evidence: String,
    /// `owner` when the owner graded, `check` otherwise.
    pub by: String,
}

/// Un-blinds the grades and decides. `author` is the change's author (its `surface` stamp);
/// `owner` is the name the owner grades under.
pub fn score(
    grades: &Value,
    key: &[(String, bool)],
    author: &str,
    owner: &str,
) -> Result<Scored, String> {
    if grades.get("format").and_then(Value::as_str) != Some("replay-grades/1") {
        return Err("the grades aren't replay-grades/1".into());
    }
    let grader = grades
        .get("grader")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if grader.is_empty() {
        return Err("the grades name no grader".into());
    }
    if grader == author {
        return Err(format!(
            "{grader} made the change and can't be its only grader (D186)"
        ));
    }
    let tasks = grades
        .get("tasks")
        .and_then(Value::as_array)
        .ok_or("the grades list no tasks")?;
    let (mut ok, mut n) = (0usize, 0usize);
    let mut worse = Vec::new();
    for (id, a_is_after) in key {
        let t = tasks
            .iter()
            .find(|t| t.get("id").and_then(Value::as_str) == Some(id))
            .ok_or_else(|| format!("task {id} isn't graded"))?;
        let met = |side: &str| {
            t.get(side)
                .and_then(|s| s.get("met"))
                .and_then(Value::as_u64)
        };
        let (Some(a), Some(b)) = (met("A"), met("B")) else {
            return Err(format!(
                "task {id} needs a count of rubric lines met for A and for B"
            ));
        };
        let (after, before) = if *a_is_after { (a, b) } else { (b, a) };
        n += 1;
        if after >= before {
            ok += 1;
        } else {
            worse.push(format!("{id} ({before} → {after})"));
        }
    }
    if n == 0 {
        return Err("no task was graded".into());
    }
    let share = ok as f64 / n as f64;
    let verdict = if share >= HOLD_SHARE {
        "holds"
    } else {
        "regressed"
    };
    let mut evidence =
        format!("task replay: equal or better on {ok} of {n} tasks, graded blind by {grader}");
    if !worse.is_empty() {
        evidence.push_str(&format!("; worse on {}", worse.join(", ")));
    }
    Ok(Scored {
        verdict: verdict.into(),
        evidence: evidence.chars().take(200).collect(),
        by: if grader == owner {
            "owner".into()
        } else {
            "check".into()
        },
    })
}

/// The two copies' folders inside a replay folder.
pub fn sides(out: &Path) -> (PathBuf, PathBuf) {
    (out.join("before"), out.join("after"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set() -> TaskSet {
        TaskSet::parse(
            r#"{"format":"replay-tasks/1","tasks":[
            {"id":"t1","request":"Pick a dark-mode palette.","rubric":["uses tokens","checks contrast"]},
            {"id":"t2","request":"Write the empty state.","rubric":["plain words"]}]}"#,
        )
        .unwrap()
    }

    fn grades(a1: u64, b1: u64, a2: u64, b2: u64, grader: &str) -> Value {
        json!({"format":"replay-grades/1","change":"c","grader":grader,"tasks":[
            {"id":"t1","A":{"met":a1},"B":{"met":b1}},{"id":"t2","A":{"met":a2},"B":{"met":b2}}]})
    }

    #[test]
    fn a_task_set_is_checked() {
        assert!(TaskSet::parse(r#"{"format":"replay-tasks/1","tasks":[]}"#).is_err());
        assert!(
            TaskSet::parse(r#"{"format":"x","tasks":[{"id":"a","request":"r","rubric":["x"]}]}"#)
                .is_err()
        );
        assert!(
            TaskSet::parse(
                r#"{"format":"replay-tasks/1","tasks":[{"id":"a","request":"r","rubric":[]}]}"#
            )
            .is_err()
        );
        assert!(TaskSet::parse(r#"{"format":"replay-tasks/1","tasks":[{"id":"a","request":"r","rubric":["x"],"extra":1}]}"#).is_err());
        assert_eq!(set().tasks.len(), 2);
    }

    #[test]
    fn the_prompt_never_carries_the_rubric() {
        let t = &set().tasks[0];
        let p = prompt(t);
        assert!(p.contains("dark-mode palette") && p.contains(ANSWER));
        assert!(!p.contains("checks contrast"));
    }

    #[test]
    fn the_blind_order_is_stable_and_not_all_one_side() {
        let tasks: Vec<Task> = (0..16)
            .map(|i| Task {
                id: format!("t{i}"),
                request: "r".into(),
                rubric: vec!["x".into()],
            })
            .collect();
        let a = blind_order("route-palette", &tasks);
        assert_eq!(a, blind_order("route-palette", &tasks));
        let after_first = a.iter().filter(|(_, x)| *x).count();
        assert!(after_first > 0 && after_first < 16, "{after_first}");
    }

    #[test]
    fn scoring_unblinds_and_decides() {
        let key = vec![("t1".to_owned(), true), ("t2".to_owned(), false)];
        // t1: A is after (2) vs before (1); t2: B is after (1) vs before (1): both equal or better.
        let r = score(&grades(2, 1, 1, 1, "sean"), &key, "claude-code", "sean").unwrap();
        assert_eq!((r.verdict.as_str(), r.by.as_str()), ("holds", "owner"));
        // t2's after side (B) scores 0 against 1: one of two is worse, under 90%.
        let r = score(
            &grades(2, 1, 1, 0, "second-session"),
            &key,
            "claude-code",
            "sean",
        )
        .unwrap();
        assert_eq!((r.verdict.as_str(), r.by.as_str()), ("regressed", "check"));
        assert!(r.evidence.contains("worse on t2 (1 → 0)"), "{}", r.evidence);
    }

    #[test]
    fn the_author_never_grades_alone_and_every_task_is_graded() {
        let key = vec![("t1".to_owned(), true), ("t2".to_owned(), false)];
        assert!(
            score(
                &grades(1, 1, 1, 1, "claude-code"),
                &key,
                "claude-code",
                "sean"
            )
            .is_err()
        );
        assert!(score(&grades(1, 1, 1, 1, ""), &key, "claude-code", "sean").is_err());
        let mut g = grades(1, 1, 1, 1, "sean");
        g["tasks"][1]["B"]["met"] = Value::Null;
        assert!(score(&g, &key, "claude-code", "sean").is_err());
    }

    #[test]
    fn isolation_denies_the_key_grades_and_tasks() {
        let v = isolation(
            &["claude-mem".into()],
            &serde_json::Map::new(),
            Path::new("/r"),
            Path::new("/t/tasks.json"),
        );
        let deny = v["permissions"]["deny"].to_string();
        assert!(
            deny.contains("Read(//r/key.json)")
                && deny.contains("Read(//r/grades.json)")
                && deny.contains("Read(//t/tasks.json)"),
            "{deny}"
        );
        assert!(deny.contains("held-out"));
        assert_eq!(v["env"]["SY_REPLAY"], "1");
        assert_eq!(rule_path(Path::new(r"C:\w\key.json")), "//c/w/key.json");
    }
}
