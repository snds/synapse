//! The Obsidian CLI, side by side (Stage L item L8.14).
//!
//! Obsidian's own `obsidian` command controls the running app over a local socket. Some of its
//! commands only read (`tabs`, `search`, `base:query`). Others write straight into the vault
//! (`append`, `property:set`) or run anything (`eval`, `command`, `plugin:install`, `dev:cdp`).
//! The writing ones would skip Synapse's proposals and race Obsidian's own editor. So Synapse
//! calls the CLI only through [`check`], an allow-list of read-only commands. Anything else is
//! refused, including a command this build doesn't know. Warpcore's research report on Obsidian
//! (2026-11-21, conflicts 5 and 6) is where the list comes from.

use std::path::Path;
use std::process::Command;

/// The commands Synapse may run. Each one only reads.
pub const READ_ONLY: [&str; 3] = ["tabs", "search", "base:query"];

/// Commands that are refused by name, so the refusal can say why. Anything not in
/// [`READ_ONLY`] is refused either way.
const WRITES_OR_RUNS_CODE: [&str; 7] = [
    "eval",
    "command",
    "append",
    "property:set",
    "plugin:install",
    "dev:cdp",
    "create",
];

/// Whether `args` (the CLI's arguments, command first) may run. The command must be on the
/// allow-list, and no later argument may smuggle in a second command.
pub fn check(args: &[&str]) -> Result<(), String> {
    let Some(cmd) = args.first().copied() else {
        return Err("no Obsidian command given".into());
    };
    if WRITES_OR_RUNS_CODE.contains(&cmd) {
        return Err(format!(
            "obsidian {cmd} writes the vault or runs code, so Synapse never calls it; changes go through a proposal"
        ));
    }
    if !READ_ONLY.contains(&cmd) {
        return Err(format!(
            "obsidian {cmd} isn't on Synapse's read-only list ({})",
            READ_ONLY.join(", ")
        ));
    }
    if let Some(bad) = args[1..]
        .iter()
        .find(|a| a.contains(['\n', '\r', '\0']) || WRITES_OR_RUNS_CODE.contains(a))
    {
        return Err(format!(
            "the argument {bad:?} isn't allowed after obsidian {cmd}"
        ));
    }
    Ok(())
}

/// Runs an allowed command with the `obsidian` program at `program` and returns what it printed.
/// The program is named, not looked up, so a different `obsidian` on the path is never run.
pub fn run(program: &Path, args: &[&str]) -> Result<String, String> {
    check(args)?;
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "obsidian {} failed: {}",
            args[0],
            err.lines().next().unwrap_or("no reason given")
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_commands_pass() {
        assert!(check(&["tabs"]).is_ok());
        assert!(check(&["search", "query=design tokens"]).is_ok());
        assert!(check(&["base:query", "file=Projects.base"]).is_ok());
    }

    #[test]
    fn writing_and_code_running_commands_are_refused_by_name() {
        for cmd in [
            "eval",
            "command",
            "append",
            "property:set",
            "plugin:install",
            "dev:cdp",
        ] {
            let e = check(&[cmd]).unwrap_err();
            assert!(e.contains("proposal"), "{cmd}: {e}");
        }
    }

    #[test]
    fn unknown_commands_and_empty_calls_are_refused() {
        assert!(check(&[]).is_err());
        assert!(
            check(&["daily:append"])
                .unwrap_err()
                .contains("read-only list")
        );
    }

    #[test]
    fn a_second_command_or_a_newline_in_the_arguments_is_refused() {
        assert!(check(&["search", "eval"]).is_err());
        assert!(check(&["search", "query=x\neval code=1"]).is_err());
    }

    #[test]
    fn run_refuses_before_starting_anything() {
        let e = run(Path::new("/nonexistent/obsidian"), &["eval", "code=1"]).unwrap_err();
        assert!(e.contains("never calls it"), "{e}");
    }
}
