//! Calibration rounds (plan 15, D156–D160): the owner writes their notes first, fresh sessions
//! review without memory or other sessions, and the reports are scored against the notes.
//!
//! - **When** ([`due`], D158): on the owner's cadence (`calibration.cadence`: monthly by default;
//!   weekly, quarterly or off), counted from the last round on record.
//! - **Isolation** ([`isolation`], D159): the agent-app settings a calibration session starts with.
//!   Reading `held-out/` folders, sealed files, the trial documents and memory stores is denied, and
//!   the memory plugins the owner names are switched off. Starting the sessions waits on Stage 5's
//!   agent bridge; until then the owner starts each with `claude --settings <file>`.
//! - **Prompts** ([`prompts`]): one per surface, saying "calibration round" so the review
//!   procedure applies its isolated mode (D156).
//! - **Score** ([`score`], D160): a comparison names each of the owner's notes with its layer and
//!   whether the report raised it, partly raised it or missed it, plus any independence leaks. The
//!   comparison itself is sealed beside the notes; only the counts are kept here, so the trend can
//!   be shown without the answer key.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::checks::LAYERS;

/// How often a round is due.
pub const CADENCES: [&str; 4] = ["weekly", "monthly", "quarterly", "off"];
/// The default cadence (Sean, 2026-10-28: "perhaps monthly").
pub const DEFAULT_CADENCE: &str = "monthly";
/// What a note's result can be.
pub const RESULTS: [&str; 3] = ["raised", "partly", "missed"];
/// The memory plugins switched off in a calibration session unless the owner names others.
pub const DEFAULT_MEMORY_PLUGINS: [&str; 1] = ["claude-mem"];
/// Where a round's counts are kept, beside the run records (outside the workspace).
const HISTORY: &str = "calibration.json";

fn days(cadence: &str) -> Option<i64> {
    match cadence {
        "weekly" => Some(7),
        "monthly" => Some(30),
        "quarterly" => Some(91),
        _ => None,
    }
}

/// Days since the epoch for a `YYYY-MM-DD` date (civil calendar, no time zone).
fn day_number(date: &str) -> Option<i64> {
    let mut it = date.get(..10)?.split('-');
    let (y, m, d): (i64, i64, i64) = (
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    );
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Whether a round is due today, given the cadence and the last round's date. With no round on
/// record, one is due unless the cadence is off.
pub fn due(cadence: &str, last: Option<&str>, today: &str) -> bool {
    let Some(every) = days(cadence) else {
        return false;
    };
    match (last.and_then(day_number), day_number(today)) {
        (Some(l), Some(t)) => t - l >= every,
        _ => true,
    }
}

/// One note of the owner's, as the comparison scored it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub id: String,
    pub surface: String,
    /// One of the review layers ([`LAYERS`]).
    pub layer: String,
    /// `raised`, `partly` or `missed`.
    pub result: String,
}

/// A round's comparison (`calibration-comparison/1`): the plaintext is sealed beside the notes;
/// this is what [`score`] reads before it's sealed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub format: String,
    pub tool: String,
    /// The round's date, `YYYY-MM-DD`.
    pub date: String,
    pub notes: Vec<Note>,
    /// Ways the round's sessions weren't independent, in a sentence each.
    #[serde(default)]
    pub leaks: Vec<String>,
}

/// A round's counts: what's kept and shown, never the notes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub tool: String,
    pub date: String,
    pub raised: usize,
    pub partly: usize,
    pub missed: usize,
    /// Per layer: (raised, partly, missed).
    pub by_layer: BTreeMap<String, [usize; 3]>,
    /// The layer with the most notes missed or partly raised, when there is one.
    pub weakest: Option<String>,
    pub leaks: usize,
    /// The one line a project's page shows.
    pub line: String,
}

/// A layer as a person reads it.
fn layer_words(layer: &str) -> &str {
    match layer {
        "ia-content" => "IA and content",
        other => other,
    }
}

/// Checks a comparison and counts it (D160).
pub fn score(c: &Comparison) -> Result<Summary, Vec<String>> {
    let mut problems = Vec::new();
    if c.format != "calibration-comparison/1" {
        problems.push(format!(
            "format is {}, not calibration-comparison/1",
            c.format
        ));
    }
    if day_number(&c.date).is_none() {
        problems.push(format!("date {} isn't YYYY-MM-DD", c.date));
    }
    if c.notes.is_empty() {
        problems.push("no notes: a round scores the owner's notes".to_owned());
    }
    let mut by_layer: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    let mut ids = std::collections::BTreeSet::new();
    for n in &c.notes {
        if !ids.insert(n.id.as_str()) {
            problems.push(format!("note {} is listed twice", n.id));
        }
        if !LAYERS.contains(&n.layer.as_str()) {
            problems.push(format!(
                "note {}: layer {} isn't one of {LAYERS:?}",
                n.id, n.layer
            ));
        }
        let Some(i) = RESULTS.iter().position(|r| *r == n.result) else {
            problems.push(format!(
                "note {}: result {} isn't one of {RESULTS:?}",
                n.id, n.result
            ));
            continue;
        };
        by_layer.entry(n.layer.clone()).or_insert([0; 3])[i] += 1;
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let sum = |i: usize| by_layer.values().map(|v| v[i]).sum::<usize>();
    let (raised, partly, missed) = (sum(0), sum(1), sum(2));
    let weakest = by_layer
        .iter()
        .map(|(l, v)| (v[2] * 2 + v[1], l))
        .filter(|(w, _)| *w > 0)
        .max_by_key(|(w, _)| *w)
        .map(|(_, l)| l.clone());
    let mut line = format!(
        "{} notes: {raised} raised, {partly} partly, {missed} missed",
        c.notes.len()
    );
    if let Some(w) = &weakest {
        line.push_str(&format!("; weakest layer {}", layer_words(w)));
    }
    if !c.leaks.is_empty() {
        line.push_str(&format!(
            "; {} independence {}",
            c.leaks.len(),
            if c.leaks.len() == 1 { "leak" } else { "leaks" }
        ));
    }
    Ok(Summary {
        tool: c.tool.clone(),
        date: c.date.clone(),
        raised,
        partly,
        missed,
        by_layer,
        weakest,
        leaks: c.leaks.len(),
        line,
    })
}

/// Every round's counts on record, oldest first.
pub fn history(runs: &Path) -> Vec<Summary> {
    std::fs::read_to_string(runs.join(HISTORY))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Adds a round's counts; a second record for the same tool and date replaces the first.
pub fn record(runs: &Path, s: &Summary) -> Result<(), String> {
    let mut all = history(runs);
    all.retain(|x| !(x.tool == s.tool && x.date == s.date));
    all.push(s.clone());
    all.sort_by(|a, b| (a.date.as_str(), a.tool.as_str()).cmp(&(b.date.as_str(), b.tool.as_str())));
    std::fs::create_dir_all(runs).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(runs.join(HISTORY), text).map_err(|e| e.to_string())
}

/// The last round's date for a tool, if any.
pub fn last_round(runs: &Path, tool: &str) -> Option<String> {
    history(runs)
        .into_iter()
        .filter(|s| s.tool == tool)
        .map(|s| s.date)
        .max()
}

/// The agent-app settings a calibration session starts with (D159), for Claude Code's
/// `--settings`. `enabled` is the user's own `enabledPlugins` map, so each memory plugin is
/// switched off by its full id.
pub fn isolation(memory_plugins: &[String], enabled: &serde_json::Map<String, Value>) -> Value {
    let off: serde_json::Map<String, Value> = enabled
        .keys()
        .filter(|id| {
            let name = id.split('@').next().unwrap_or(id);
            memory_plugins.iter().any(|m| name == m)
        })
        .map(|id| (id.clone(), Value::Bool(false)))
        .collect();
    let deny: Vec<String> = [
        "**/held-out/**",
        "**/*.sealed",
        "**/visual-qa-trial.md",
        "~/.claude-mem/**",
        "~/.claude/projects/**",
    ]
    .iter()
    .map(|p| format!("Read({p})"))
    .collect();
    json!({
        "permissions": {"deny": deny},
        "enabledPlugins": off,
        "env": {"SY_CALIBRATION_ROUND": "1"},
    })
}

/// One prompt per surface: the request, said to be a calibration round, with what isolation means.
pub fn prompts(tool_request: &str, surfaces: &[String], round: &str) -> Vec<(String, String)> {
    surfaces
        .iter()
        .map(|s| {
            (
                s.clone(),
                format!(
                    "Calibration round {round}: {tool_request} {s}. Work as the review procedure's calibration mode says: don't read held-out folders, sealed files, the trial document, memory or other sessions; name only the step you're on while you work; write REPORT.md, then say only \"done\"."
                ),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: &str, layer: &str, result: &str) -> Note {
        Note {
            id: id.to_owned(),
            surface: "harnesses".to_owned(),
            layer: layer.to_owned(),
            result: result.to_owned(),
        }
    }

    fn comparison(notes: Vec<Note>) -> Comparison {
        Comparison {
            format: "calibration-comparison/1".to_owned(),
            tool: "vqa".to_owned(),
            date: "2026-10-28".to_owned(),
            notes,
            leaks: vec!["a memory plugin injected an earlier round".to_owned()],
        }
    }

    #[test]
    fn a_round_is_due_on_the_cadence_and_never_when_off() {
        assert!(due("monthly", None, "2026-10-29"), "no round yet");
        assert!(!due("monthly", Some("2026-10-28"), "2026-11-20"));
        assert!(due("monthly", Some("2026-10-28"), "2026-11-27"));
        assert!(
            due("weekly", Some("2026-12-28"), "2027-01-04"),
            "across a year"
        );
        assert!(!due("off", None, "2026-10-29"));
        assert!(!due("quarterly", Some("2026-10-28"), "2027-01-26"));
        assert!(due("quarterly", Some("2026-10-28"), "2027-01-27"));
    }

    #[test]
    fn a_comparison_scores_per_layer_and_names_the_weakest() {
        let s = score(&comparison(vec![
            note("n1", "ia-content", "missed"),
            note("n2", "ia-content", "partly"),
            note("n3", "fidelity", "raised"),
            note("n4", "state", "partly"),
        ]))
        .unwrap();
        assert_eq!((s.raised, s.partly, s.missed), (1, 2, 1));
        assert_eq!(s.weakest.as_deref(), Some("ia-content"));
        assert_eq!(
            s.line,
            "4 notes: 1 raised, 2 partly, 1 missed; weakest layer IA and content; 1 independence leak"
        );
    }

    #[test]
    fn a_bad_comparison_is_refused_with_each_problem() {
        let mut c = comparison(vec![
            note("n1", "vibes", "maybe"),
            note("n1", "state", "raised"),
        ]);
        c.date = "October".to_owned();
        let p = score(&c).unwrap_err();
        assert!(p.iter().any(|x| x.contains("vibes")));
        assert!(p.iter().any(|x| x.contains("maybe")));
        assert!(p.iter().any(|x| x.contains("twice")));
        assert!(p.iter().any(|x| x.contains("YYYY-MM-DD")));
        assert!(score(&comparison(vec![])).is_err());
    }

    #[test]
    fn the_history_keeps_counts_only_one_per_tool_and_date() {
        let dir = tempfile::tempdir().unwrap();
        let s = score(&comparison(vec![note("n1", "state", "raised")])).unwrap();
        record(dir.path(), &s).unwrap();
        record(dir.path(), &s).unwrap();
        let h = history(dir.path());
        assert_eq!(h.len(), 1);
        assert_eq!(last_round(dir.path(), "vqa").as_deref(), Some("2026-10-28"));
        let text = std::fs::read_to_string(dir.path().join(HISTORY)).unwrap();
        assert!(
            !text.contains("n1"),
            "no note ids, let alone notes, are kept"
        );
    }

    #[test]
    fn isolation_denies_the_answer_key_and_switches_off_memory_plugins() {
        let enabled: serde_json::Map<String, Value> = serde_json::from_value(json!({
            "claude-mem@thedotmack": true, "figma@claude-plugins": true
        }))
        .unwrap();
        let v = isolation(&["claude-mem".to_owned()], &enabled);
        assert_eq!(v["enabledPlugins"], json!({"claude-mem@thedotmack": false}));
        let deny = v["permissions"]["deny"].to_string();
        for p in ["held-out", ".sealed", "visual-qa-trial.md", ".claude-mem"] {
            assert!(deny.contains(p), "{p}");
        }
    }

    #[test]
    fn each_prompt_says_it_is_a_calibration_round() {
        let p = prompts(
            "Visually QA",
            &["the Harnesses screen".to_owned()],
            "2026-11",
        );
        assert!(
            p[0].1
                .starts_with("Calibration round 2026-11: Visually QA the Harnesses screen.")
        );
    }
}
