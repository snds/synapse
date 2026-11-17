//! An issue sent to a connected agent, and its fix checked by Synapse (D194).
//!
//! An agent (Claude Code, Cursor, any app the gateway reaches) reads an issue and submits its fix
//! as edits: exact text found once in the file, and what replaces it. Synapse checks the fix as it
//! checks its own agent fixes: the issue is gone, nothing serious is added, no trigger is added,
//! and the file keeps its shape. A fix that passes is saved as a proposal for a person to review;
//! the agent never writes to the workspace. An issue Synapse can't check from the file alone is
//! refused before anything is spent, with why. "Copy as prompt" gives an agent that isn't connected
//! the same issue and the same rules.

use std::path::Path;

use crate::fixer::{self, Asked};
use serde_json::{Value, json};
use sy_check::{CheckReport, Issue};
use sy_model::layout::Layout;
use sy_write::store::{Saved, Store};

/// Each issue with the id the app gives it: its check and first file, numbered when they repeat
/// (the app's `withIds`).
pub fn with_ids(report: &CheckReport) -> Vec<(String, &Issue)> {
    let mut seen = std::collections::BTreeMap::<String, usize>::new();
    report
        .issues
        .iter()
        .map(|i| {
            let base = format!("{}:{}", i.check, i.nodes.first().map_or("", String::as_str));
            let n = seen.entry(base.clone()).or_default();
            let id = if *n == 0 {
                base.clone()
            } else {
                format!("{base}:{n}")
            };
            *n += 1;
            (id, i)
        })
        .collect()
}

/// One issue by its id.
pub fn find<'a>(report: &'a CheckReport, id: &str) -> Option<&'a Issue> {
    with_ids(report)
        .into_iter()
        .find(|(i, _)| i == id)
        .map(|(_, x)| x)
}

/// An issue as an agent reads it.
pub fn describe(id: &str, i: &Issue) -> Value {
    json!({
        "id": id,
        "check": i.check,
        "severity": i.severity,
        "summary": i.summary,
        "fix": i.fix,
        "file": i.nodes.first(),
        "files": i.count,
        "fixable_here": i.fix_kind == "edit" && i.count == 1,
    })
}

/// The rules every fix follows, in the prompt and the tool's description alike.
pub const RULES: &str = "Change only what the issue needs, in that one file. Keep every other byte as \
it is: the same frontmatter keys in the same order, the same headings and links. Don't add triggers \
(a phrase two skills share costs tokens; put detail in the body). Don't rename or move files. Synapse \
checks the fix before anyone sees it: the issue must be gone, and nothing serious may be added.";

/// "Copy as prompt": the issue, the file it's in, and how to hand the fix back.
pub fn prompt(workspace: &Path, id: &str, i: &Issue) -> String {
    let file = i.nodes.first().cloned().unwrap_or_default();
    format!(
        "Fix one issue Synapse found in the workspace at {ws}.\n\n\
         Issue {id} ({check}, {sev}): {summary}\nHow to fix it: {fix}\nFile: {file}\n\n\
         {RULES}\n\n\
         If the sy-health tool is connected, read the file, then call health_submit_fix with \
         issue \"{id}\" and your edits (each `find` is exact text that appears once in the file; \
         `replace` is what replaces it). Synapse checks it and saves it for review; you don't \
         write the file. If the tool isn't connected, make the edit and say what you changed.",
        ws = workspace.display(),
        check = i.check,
        sev = json!(i.severity).as_str().unwrap_or("").to_owned(),
        summary = i.summary,
        fix = i.fix,
    )
}

/// Checks an agent's fix for issue `id` and saves it as a proposal for review. Nothing is written
/// to the workspace. Refused, with why, when the issue isn't one file's edit, when Synapse can't
/// check it from the file alone, or when the fix doesn't fix it or adds anything serious.
#[allow(clippy::too_many_arguments)]
pub fn submit(
    root: &Path,
    layout: &Layout,
    report: &CheckReport,
    store: &Store,
    id: &str,
    edits: &[(String, String)],
    note: &str,
    created: &str,
) -> Result<Saved, String> {
    store.save(&draft(root, layout, report, id, edits, note)?, created)
}

/// The proposal [`submit`] saves, checked the same way and not saved: Synapse's MCP tools gate it
/// with Synapse's own harness and save it with its review context and evaluator record (Stage L
/// L1.5).
pub fn draft(
    root: &Path,
    layout: &Layout,
    report: &CheckReport,
    id: &str,
    edits: &[(String, String)],
    note: &str,
) -> Result<sy_write::Proposal, String> {
    let i = find(report, id).ok_or_else(|| format!("no open issue {id}; list them again"))?;
    if i.fix_kind != "edit" || i.count != 1 {
        return Err(format!(
            "{id} isn't one file's edit ({}, {} files); Synapse fixes it another way",
            i.fix_kind, i.count
        ));
    }
    let path = i.nodes.first().ok_or("the issue names no file")?;
    if edits.is_empty() {
        return Err("no edits".to_owned());
    }
    let asked = Asked {
        check: i.check.clone(),
        summary: i.summary.clone(),
        fix: i.fix.clone(),
        change: String::new(),
    };
    let (keep, left) = fixer::checkable(
        root,
        layout,
        vec![fixer::Ask {
            path: path.clone(),
            issues: vec![asked],
        }],
    );
    if let Some((_, _, why)) = left.first() {
        return Err(format!(
            "Synapse can't check this fix from the file alone ({why}), so it can't take it"
        ));
    }
    let ask = keep.into_iter().next().ok_or("nothing to check")?;
    let before = std::fs::read_to_string(root.join(path)).map_err(|e| e.to_string())?;
    let after = fixer::apply_edits(&before, edits)?;
    fixer::verify(path, &before, &after, &ask.issues, layout)?;
    let change = sy_write::Change::new(path, before.into_bytes(), after.into_bytes());
    let note = note.trim();
    Ok(sy_write::Proposal {
        title: format!("Agent fix for {path}"),
        why: format!(
            "sent to an agent from Health ({id}); Synapse checked it: the issue is gone, nothing serious added{}",
            if note.is_empty() {
                String::new()
            } else {
                format!(". The agent: {note}")
            }
        ),
        changes: vec![change],
    })
}

/// A tool's edits from its JSON arguments: `[{find, replace}]`.
pub fn edits_of(v: &Value) -> Result<Vec<(String, String)>, String> {
    v.as_array()
        .ok_or("edits must be a list of {find, replace}")?
        .iter()
        .map(|e| match (e["find"].as_str(), e["replace"].as_str()) {
            (Some(f), Some(r)) => Ok((f.to_owned(), r.to_owned())),
            _ => Err("each edit needs find and replace".to_owned()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUT: &str =
        r#"{"name": "t", "layout": [{"match": "03-skills/*/SKILL.md", "type": "skill"}]}"#;
    const PATH: &str = "03-skills/tidy/SKILL.md";

    fn skill(desc: &str) -> String {
        format!("---\nname: tidy\ndescription: {desc}\n---\n# Tidy\n\nBody.\n")
    }

    fn world(desc: &str) -> (tempfile::TempDir, Layout, CheckReport) {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("03-skills/tidy")).unwrap();
        std::fs::write(d.path().join(PATH), skill(desc)).unwrap();
        let layout = Layout::from_json(LAYOUT).unwrap();
        let mut ix = sy_index::Index::open_in_memory(d.path(), layout.clone()).unwrap();
        ix.refresh().unwrap();
        let report = sy_check::run(&ix).unwrap();
        (d, layout, report)
    }

    #[test]
    fn a_fix_that_fixes_it_is_saved_for_review_and_nothing_is_written() {
        let long = format!("\"{}\"", "word ".repeat(260));
        let (d, layout, report) = world(&long);
        let (id, issue) = with_ids(&report)
            .into_iter()
            .find(|(_, i)| i.check == "skills.description-length")
            .expect("a long description");
        assert_eq!(id, format!("skills.description-length:{PATH}"));
        let p = prompt(d.path(), &id, issue);
        assert!(
            p.contains("health_submit_fix") && p.contains("Don't add triggers"),
            "{p}"
        );
        let store = Store::at(&d.path().join("proposals"));
        let edits = vec![(
            long.clone(),
            "\"Keeps things tidy. Use for tidying.\"".to_owned(),
        )];
        let saved = submit(
            d.path(),
            &layout,
            &report,
            &store,
            &id,
            &edits,
            "shortened it",
            "2026-11-07T10:00:00Z",
        )
        .unwrap();
        assert_eq!(saved.title, format!("Agent fix for {PATH}"));
        assert!(saved.why.contains("The agent: shortened it"));
        assert_eq!(
            std::fs::read_to_string(d.path().join(PATH)).unwrap(),
            skill(&long),
            "nothing written"
        );
        // An edit that leaves it is refused, with why; so is one that isn't in the file.
        let worse = vec![(long.clone(), format!("\"{}\"", "word ".repeat(300)))];
        let why = submit(d.path(), &layout, &report, &store, &id, &worse, "", "t").unwrap_err();
        assert!(why.contains("still there"), "{why}");
        assert!(
            submit(
                d.path(),
                &layout,
                &report,
                &store,
                &id,
                &[("nowhere".into(), "x".into())],
                "",
                "t"
            )
            .is_err()
        );
        assert!(
            submit(
                d.path(),
                &layout,
                &report,
                &store,
                "no-such",
                &edits,
                "",
                "t"
            )
            .unwrap_err()
            .contains("no open issue")
        );
    }

    #[test]
    fn edits_come_from_find_and_replace_pairs() {
        assert_eq!(
            edits_of(&json!([{"find": "a", "replace": "b"}])).unwrap(),
            [("a".to_owned(), "b".to_owned())]
        );
        assert!(edits_of(&json!([{"find": "a"}])).is_err());
        assert!(edits_of(&json!("a")).is_err());
    }
}

/// The MCP server agents reach Health through (`sy health mcp <workspace>`): list the issues,
/// read one with its file, and submit a fix for Synapse to check and save for review.
pub struct HealthMcp<'a> {
    pub root: &'a Path,
    pub layout: &'a Layout,
    /// The index the app keeps, read fresh for each call.
    pub db: &'a Path,
    pub store: &'a Store,
    pub now: fn() -> String,
}

fn tool(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({"name": name, "description": description,
           "inputSchema": {"type": "object", "properties": props, "required": required}})
}

/// The tools the server lists.
pub fn tools() -> Value {
    json!([
        tool(
            "health_issues",
            "The workspace's open issues from Synapse's Health: id, check, severity, what's wrong, how to fix it, its file, and whether a fix can be handed back here.",
            json!({"severity": {"type": "string", "description": "only this severity or worse: critical, high, medium, low or info"}}),
            &[]
        ),
        tool(
            "health_issue",
            "One issue by id, with the file's text and the rules a fix follows.",
            json!({"id": {"type": "string"}}),
            &["id"]
        ),
        tool(
            "health_submit_fix",
            &format!(
                "Hand back a fix for one issue. Synapse checks it and saves it as a proposal for a person to review; nothing is written to the workspace. {RULES}"
            ),
            json!({
                "id": {"type": "string", "description": "the issue's id from health_issues"},
                "edits": {"type": "array", "description": "each {find, replace}: find is exact text that appears once in the file",
                          "items": {"type": "object", "properties": {"find": {"type": "string"}, "replace": {"type": "string"}}, "required": ["find", "replace"]}},
                "note": {"type": "string", "description": "one sentence: what you changed"},
            }),
            &["id", "edits"]
        ),
    ])
}

impl HealthMcp<'_> {
    fn report(&self) -> Result<CheckReport, String> {
        let mut ix = sy_index::Index::open(self.db, self.root, self.layout.clone())
            .map_err(|e| e.to_string())?;
        ix.refresh().map_err(|e| e.to_string())?;
        sy_check::run(&ix).map_err(|e| e.to_string())
    }

    /// One tool call: its text, and whether it's an error.
    pub fn call(&self, name: &str, args: &Value) -> (String, bool) {
        let out = (|| -> Result<String, String> {
            let report = self.report()?;
            match name {
                "health_issues" => {
                    // The severities, most severe first; "high" keeps critical and high.
                    let order = ["critical", "high", "medium", "low", "info"];
                    let floor = args["severity"]
                        .as_str()
                        .and_then(|s| order.iter().position(|o| *o == s));
                    let rank = |i: &Issue| {
                        order
                            .iter()
                            .position(|o| json!(i.severity) == json!(o))
                            .unwrap_or(order.len())
                    };
                    let list: Vec<Value> = with_ids(&report)
                        .into_iter()
                        .filter(|(_, i)| !i.is_pending() && floor.is_none_or(|f| rank(i) <= f))
                        .map(|(id, i)| describe(&id, i))
                        .collect();
                    Ok(serde_json::to_string_pretty(&list).unwrap_or_default())
                }
                "health_issue" => {
                    let id = args["id"].as_str().ok_or("give the issue's id")?;
                    let i = find(&report, id).ok_or_else(|| format!("no open issue {id}"))?;
                    let file = i
                        .nodes
                        .first()
                        .map(|p| std::fs::read_to_string(self.root.join(p)).unwrap_or_default());
                    Ok(serde_json::to_string_pretty(
                        &json!({"issue": describe(id, i), "rules": RULES, "text": file}),
                    )
                    .unwrap_or_default())
                }
                "health_submit_fix" => {
                    let id = args["id"].as_str().ok_or("give the issue's id")?;
                    let edits = edits_of(&args["edits"])?;
                    let saved = submit(
                        self.root,
                        self.layout,
                        &report,
                        self.store,
                        id,
                        &edits,
                        args["note"].as_str().unwrap_or(""),
                        &(self.now)(),
                    )?;
                    Ok(format!(
                        "Checked and saved for review as {} ({}). A person accepts it in Synapse; nothing was written yet.",
                        saved.id, saved.title
                    ))
                }
                other => Err(format!("no tool {other}")),
            }
        })();
        match out {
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
                "serverInfo": {"name": "sy-health", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Fix workspace issues through Synapse: read one with health_issue, then hand the fix back with health_submit_fix. Synapse checks it and a person reviews it; don't edit the workspace's files for these issues yourself.",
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
                return Some(
                    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("no method {method}")}}),
                );
            }
        };
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    /// Serves JSON-RPC, one message per line, until the input ends.
    pub fn serve(
        &self,
        input: impl std::io::BufRead,
        mut output: impl std::io::Write,
    ) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let reply = match serde_json::from_str::<Value>(&line) {
                Ok(msg) => self.handle(&msg),
                Err(e) => Some(
                    json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}),
                ),
            };
            if let Some(r) = reply {
                writeln!(output, "{r}")?;
                output.flush()?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod mcp_tests {
    use super::*;

    #[test]
    fn an_agent_lists_reads_and_hands_back_a_fix_over_mcp() {
        let d = tempfile::tempdir().unwrap();
        let path = "03-skills/tidy/SKILL.md";
        let long = format!("\"{}\"", "word ".repeat(260));
        std::fs::create_dir_all(d.path().join("03-skills/tidy")).unwrap();
        std::fs::write(
            d.path().join(path),
            format!("---\nname: tidy\ndescription: {long}\n---\n# Tidy\n"),
        )
        .unwrap();
        let layout = Layout::from_json(
            r#"{"name": "t", "layout": [{"match": "03-skills/*/SKILL.md", "type": "skill"}]}"#,
        )
        .unwrap();
        let db = d.path().join("ix.sqlite");
        let store = Store::at(&d.path().join("proposals"));
        let mcp = HealthMcp {
            root: d.path(),
            layout: &layout,
            db: &db,
            store: &store,
            now: || "2026-11-07T10:00:00Z".to_owned(),
        };
        let listed = mcp
            .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
            .unwrap();
        assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 3);
        let (list, err) = mcp.call("health_issues", &json!({"severity": "high"}));
        assert!(!err && list.contains("skills.description-length"), "{list}");
        let id = format!("skills.description-length:{path}");
        let (one, err) = mcp.call("health_issue", &json!({"id": id}));
        assert!(
            !err && one.contains("Don't add triggers") && one.contains("word word"),
            "{one}"
        );
        let (done, err) = mcp.call("health_submit_fix", &json!({"id": id, "edits": [{"find": long, "replace": "\"Keeps things tidy.\""}], "note": "shortened"}));
        assert!(!err, "{done}");
        assert!(done.contains("saved for review"), "{done}");
        let (bad, err) = mcp.call(
            "health_submit_fix",
            &json!({"id": id, "edits": [{"find": "nowhere", "replace": "x"}]}),
        );
        assert!(err, "{bad}");
    }
}
