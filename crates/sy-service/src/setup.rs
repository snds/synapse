//! Runs one of the workspace's installers in a terminal you type into (D146). The installer itself
//! refuses without a terminal and a person, shows a diff and asks before writing; this only opens
//! the window. Nothing here answers for you, and the window starts from the OS, not the service.

use crate::resume::{open_terminal, private, sh_quote};
use std::path::Path;
use sy_access::setup;

/// Opens a terminal at the workspace that runs `workspace-doctor.sh --<action>-<name>[=arg]`.
/// Returns the command, so the window can show it for running by hand.
pub fn open(
    root: &Path,
    data: &Path,
    name: &str,
    action: &str,
    arg: Option<&str>,
) -> Result<String, String> {
    let source = std::fs::read_to_string(root.join(setup::INSTALLERS))
        .map_err(|_| "this workspace has no installers".to_owned())?;
    if !setup::names(&source).iter().any(|n| n == name) {
        return Err(format!("{name}: not one of the workspace's installers"));
    }
    if !matches!(action, "install" | "uninstall") {
        return Err("action is install or uninstall".to_owned());
    }
    if let Some(a) = arg
        && !setup::valid_arg(a)
    {
        return Err(format!("{a}: not a plain installer argument"));
    }
    let command = setup::command(name, action, arg);
    if cfg!(windows) {
        // The doctor is a bash script; Windows runs it from Git Bash, which this can't open yet.
        return Err(format!("open Git Bash in the workspace and run: {command}"));
    }
    let dir = data.join("setup");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    private(&dir, 0o700).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let script_file = dir.join(format!("{stamp}-{name}.command"));
    std::fs::write(&script_file, script(root, &command)).map_err(|e| e.to_string())?;
    private(&script_file, 0o700).map_err(|e| e.to_string())?;
    open_terminal(&script_file)?;
    Ok(command)
}

fn script(root: &Path, command: &str) -> String {
    format!(
        "#!/bin/bash\ncd {} || exit 1\necho 'Synapse opened this window for one installer. It shows each change and asks before writing.'\necho\n{command}\necho\nread -r -n 1 -p 'Done. Press any key to close.' _\n",
        sh_quote(&root.display().to_string())
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_workspaces_own_installers_open() {
        let ws = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(ws.path().join("00-bootstrap/doctor")).unwrap();
        std::fs::write(
            ws.path().join(sy_access::setup::INSTALLERS),
            "NAMES = (\"pin\",)\n",
        )
        .unwrap();
        let data = tempfile::tempdir().unwrap();
        let open =
            |n: &str, a: &str, arg: Option<&str>| super::open(ws.path(), data.path(), n, a, arg);
        assert!(
            open("rm", "install", None)
                .unwrap_err()
                .contains("not one of")
        );
        assert!(
            open("pin", "erase", None)
                .unwrap_err()
                .contains("install or uninstall")
        );
        assert!(
            open("pin", "install", Some("x; rm -rf /"))
                .unwrap_err()
                .contains("not a plain")
        );
        assert!(
            std::fs::read_dir(data.path()).unwrap().next().is_none(),
            "nothing written for a refusal"
        );
    }

    #[test]
    fn the_script_runs_the_installer_from_the_workspace_and_waits() {
        let s = super::script(std::path::Path::new("/w/it's"), "bash x --install-pin");
        assert!(s.contains("cd '/w/it'\\''s' || exit 1"));
        assert!(s.contains("\nbash x --install-pin\n"));
        assert!(s.contains("read -r -n 1"));
    }
}
