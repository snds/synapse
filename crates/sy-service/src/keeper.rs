//! Synapse keeps its tools in every agent app (D197). With the one switch on (Settings → Agent
//! apps), the service places the gateway's entries and `sy-health` in each agent app it finds,
//! and puts them back when an app is newly installed, an entry goes missing, or one points at a
//! `sy` that's gone. It writes only its own entries, backs each file up first, never touches an
//! entry someone else made under the same name, and "Disconnect all" puts every file back. An
//! agent's shell still can't place them: this is the app's background service, on the person's
//! one-time OK.

use std::path::{Path, PathBuf};

use sy_access::surfaces::{self, Shape, Target};

/// The switch, in the app's own `settings.json`.
pub const KEY: &str = sy_access::uninstall::KEEP_KEY;

/// Whether the switch is on.
pub fn on() -> bool {
    crate::settings::flag(KEY, false)
}

/// What to place: each service the policy routes to a known MCP server, and `sy-health` for the
/// open workspace.
pub fn services(access: &Path, workspace: &Path) -> Vec<String> {
    let mut out: Vec<String> = sy_access::daemon::load_policy(access)
        .map(|p| {
            p.routes
                .iter()
                .filter_map(|r| r.service.clone())
                .filter(|s| sy_access::gateway::endpoint(access, s).is_some())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out.dedup();
    out.push(format!("{}{}", surfaces::HEALTH, workspace.display()));
    out
}

/// Every agent app's user-level MCP config on this device, in a format Synapse can edit. Apps that
/// share a file (Cursor's app and CLI) are one target.
pub fn targets() -> Vec<Target> {
    let Ok(catalog) = sy_surface::catalog() else {
        return vec![];
    };
    let env = sy_surface::Env::here(false);
    let mut out: Vec<Target> = vec![];
    for c in sy_surface::mcp_configs(&catalog, &env) {
        let Some(shape) = Shape::for_app(&c.app, &c.format) else {
            continue;
        };
        if let Some(t) = out.iter_mut().find(|t| t.path == c.path) {
            t.apps.push(c.app);
            continue;
        }
        out.push(Target {
            apps: vec![c.app],
            path: c.path,
            key: c.key,
            shape,
        });
    }
    out
}

/// `sy` beside this service, which every entry runs; none when it isn't there (a bare service).
pub fn sy_beside() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|e| e.with_file_name(if cfg!(windows) { "sy.exe" } else { "sy" }))
        .filter(|p| p.exists())
        .and_then(|p| std::fs::canonicalize(&p).ok().or(Some(p)))
}

/// One pass: places whatever's missing and answers what changed, one line per file, in plain
/// words. Nothing to do answers an empty list.
pub fn keep(
    access: &Path,
    workspace: &Path,
    targets: &[Target],
    sy: &Path,
) -> Result<Vec<String>, String> {
    let plan = surfaces::plan(access, targets, sy, &services(access, workspace));
    if plan.changes.is_empty() {
        return Ok(vec![]);
    }
    surfaces::apply(access, &plan, sy, &chrono::Local::now().to_rfc3339())?;
    Ok(plan
        .changes
        .iter()
        .map(|c| format!("{}: {} placed", c.apps.join(", "), c.entries.join(", ")))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_places_what_is_missing_and_a_second_pass_does_nothing() {
        let d = tempfile::tempdir().unwrap();
        let access = d.path().join("access");
        std::fs::create_dir_all(&access).unwrap();
        let sy = d.path().join("sy");
        std::fs::write(&sy, "#!/bin/sh\n").unwrap();
        let t = Target {
            apps: vec!["claude-code".into()],
            path: d.path().join(".claude.json"),
            key: "mcpServers".into(),
            shape: Shape::Typed,
        };
        let ws = d.path().join("workspace");
        let done = keep(&access, &ws, std::slice::from_ref(&t), &sy).unwrap();
        assert_eq!(done, ["claude-code: sy-health placed"]);
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&t.path).unwrap()).unwrap();
        assert_eq!(
            v["mcpServers"]["sy-health"]["args"][2],
            ws.display().to_string()
        );
        assert!(
            keep(&access, &ws, std::slice::from_ref(&t), &sy)
                .unwrap()
                .is_empty(),
            "nothing to do"
        );
        // The entry is taken out by hand: the next pass puts it back.
        std::fs::write(&t.path, "{\"mcpServers\": {}}").unwrap();
        assert_eq!(keep(&access, &ws, &[t], &sy).unwrap().len(), 1);
    }
}
