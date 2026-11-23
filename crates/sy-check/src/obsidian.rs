//! `obsidian.agent-runner` (Stage L item L8.14): Obsidian Copilot's agent can write the
//! workspace on its own, beside Synapse.
//!
//! Copilot's autonomous agent and its Agent Mode (Claude Code, Codex or OpenCode over ACP) write
//! files directly, so their changes skip Synapse's proposals, and Warpcore can't see their
//! sessions. Its saved memory is a second memory store beside the workspace's own. The check reads
//! Copilot's settings file and reports what is on. It never changes them: turning them off is the
//! person's call, made in Obsidian.

use std::path::Path;

use serde_json::Value;

use crate::{Issue, Severity, Snapshot};

/// Where Obsidian keeps Copilot's settings, from the workspace root.
pub const COPILOT_SETTINGS: &str = ".obsidian/plugins/copilot/data.json";

/// Copilot's agent tools that write the vault.
const WRITE_TOOLS: [&str; 3] = ["writeFile", "editFile", "updateMemory"];

pub fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    issues.extend(agent_runner(&snap.root));
}

/// The issues for the workspace at `root`; none when Copilot isn't installed or its settings
/// can't be read.
pub fn agent_runner(root: &Path) -> Vec<Issue> {
    let Ok(text) = std::fs::read_to_string(root.join(COPILOT_SETTINGS)) else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let writes: Vec<&str> = v["autonomousAgentEnabledToolIds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|t| WRITE_TOOLS.contains(t))
        .collect();
    if v["enableAutonomousAgent"] == true && !writes.is_empty() {
        out.push(Issue::one(
            "obsidian.agent-runner",
            Severity::Medium,
            "other",
            COPILOT_SETTINGS,
            format!(
                "Obsidian Copilot's agent is on and can change files on its own ({}). Its changes skip review, and Warpcore can't see its sessions.",
                writes.join(", ")
            ),
            "In Obsidian, open Copilot's settings and turn off the autonomous agent, or remove its write tools. To keep an agent in Obsidian, point it at Synapse's MCP server instead.",
            "edit",
        ));
    }
    let backend = v["agentMode"]["activeBackend"].as_str().unwrap_or("");
    let backends = v["agentMode"]["backends"]
        .as_object()
        .is_some_and(|b| !b.is_empty());
    if backends {
        out.push(Issue::one(
            "obsidian.agent-runner",
            Severity::Medium,
            "other",
            COPILOT_SETTINGS,
            format!(
                "Obsidian Copilot's Agent Mode has a coding agent set up{}. It runs in this folder outside Warpcore and writes files directly.",
                if backend.is_empty() {
                    String::new()
                } else {
                    format!(" ({backend})")
                }
            ),
            "In Obsidian, remove the Agent Mode backends in Copilot's settings, and start coding agents from Warpcore.",
            "edit",
        ));
    }
    if v["enableSavedMemory"] == true {
        let folder = v["memoryFolderName"].as_str().unwrap_or("copilot/memory");
        out.push(Issue::one(
            "obsidian.agent-runner",
            Severity::Low,
            "other",
            COPILOT_SETTINGS,
            format!(
                "Obsidian Copilot saves its own memory in {folder}, a second memory store beside the workspace's."
            ),
            "In Obsidian, turn off Copilot's saved memory, and keep that folder out of git.",
            "edit",
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(settings: &str) -> Vec<Issue> {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join(COPILOT_SETTINGS);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, settings).unwrap();
        agent_runner(d.path())
    }

    #[test]
    fn an_agent_with_write_tools_is_reported_with_the_tools_it_has() {
        let found = with(
            r#"{"enableAutonomousAgent": true, "autonomousAgentEnabledToolIds": ["localSearch", "writeFile", "editFile"]}"#,
        );
        assert_eq!(found.len(), 1);
        assert!(
            found[0].summary.contains("writeFile, editFile"),
            "{}",
            found[0].summary
        );
        assert_eq!(found[0].severity, Severity::Medium);
    }

    #[test]
    fn a_read_only_agent_and_an_empty_agent_mode_say_nothing() {
        assert!(
            with(r#"{"enableAutonomousAgent": true, "autonomousAgentEnabledToolIds": ["localSearch", "readNote"], "agentMode": {"activeBackend": "opencode", "backends": {}}}"#)
                .is_empty()
        );
    }

    #[test]
    fn agent_mode_with_a_backend_and_saved_memory_are_reported() {
        let found = with(
            r#"{"agentMode": {"activeBackend": "claude-code", "backends": {"claude-code": {}}}, "enableSavedMemory": true, "memoryFolderName": "copilot/memory"}"#,
        );
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|i| i.summary.contains("(claude-code)")));
        assert!(found.iter().any(|i| i.summary.contains("copilot/memory")));
    }

    #[test]
    fn no_copilot_or_unreadable_settings_say_nothing() {
        let d = tempfile::tempdir().unwrap();
        assert!(agent_runner(d.path()).is_empty());
        assert!(with("not json").is_empty());
    }
}
