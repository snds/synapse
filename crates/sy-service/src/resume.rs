//! Resuming a project with an agent (Sean's UI review, F9).
//!
//! The window composes a resume prompt, you read it, and then one of these starts the agent:
//!
//! - **`local`:** Claude Code in a new terminal window, in the project's folder.
//! - **`cloud`:** a Claude Code cloud session (`claude --cloud`), started from the project's folder
//!   so it works on that repository. This is the "send to a remote agent" route.
//!
//! The prompt travels in a file, never through a shell, so no text in it can run as a command. The
//! folder must exist. The script and the prompt are written to the app's own data folder, readable
//! by you only, and the terminal is the system's own. Nothing is sent anywhere until you press the
//! button in the window, and the agent does the rest in its own app.

use std::path::{Path, PathBuf};

/// Where a resume goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Local,
    Cloud,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "local" => Some(Mode::Local),
            "cloud" => Some(Mode::Cloud),
            _ => None,
        }
    }
}

/// Claude Code's `claude` command: on the PATH, else where its installers put it.
pub fn claude() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".claude/local"));
        dirs.push(home.join(".npm-global/bin"));
    }
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// A string as one single-quoted POSIX shell word.
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// A string as one single-quoted PowerShell word.
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// The script that starts the agent: in the folder, with the prompt read from its file.
fn script(mode: Mode, claude: &Path, cwd: &Path, prompt_file: &Path) -> String {
    let flag = if mode == Mode::Cloud { " --cloud" } else { "" };
    if cfg!(windows) {
        format!(
            "Set-Location -LiteralPath {}\n& {}{} (Get-Content -Raw -LiteralPath {})\n",
            ps_quote(&cwd.display().to_string()),
            ps_quote(&claude.display().to_string()),
            flag,
            ps_quote(&prompt_file.display().to_string()),
        )
    } else {
        format!(
            "#!/bin/sh\ncd {} || exit 1\nexec {}{} \"$(cat {})\"\n",
            sh_quote(&cwd.display().to_string()),
            sh_quote(&claude.display().to_string()),
            flag,
            sh_quote(&prompt_file.display().to_string()),
        )
    }
}

#[cfg(unix)]
fn private(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

#[cfg(windows)]
fn private(_path: &Path, _mode: u32) -> std::io::Result<()> {
    Ok(())
}

/// Starts the agent in a new terminal window. Returns the folder it started in.
pub fn launch(data: &Path, mode: Mode, cwd: &Path, prompt: &str) -> Result<String, String> {
    if !cwd.is_dir() {
        return Err(format!("{}: no such folder here", cwd.display()));
    }
    if prompt.trim().is_empty() {
        return Err("the prompt is empty".to_owned());
    }
    let claude = claude().ok_or("Claude Code's claude command isn't installed here")?;
    let dir = data.join("resume");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    private(&dir, 0o700).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let prompt_file = dir.join(format!("{stamp}.txt"));
    std::fs::write(&prompt_file, prompt).map_err(|e| e.to_string())?;
    private(&prompt_file, 0o600).map_err(|e| e.to_string())?;
    let ext = if cfg!(windows) { "ps1" } else { "command" };
    let script_file = dir.join(format!("{stamp}.{ext}"));
    std::fs::write(&script_file, script(mode, &claude, cwd, &prompt_file))
        .map_err(|e| e.to_string())?;
    private(&script_file, 0o700).map_err(|e| e.to_string())?;

    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.args(["-a", "Terminal"]).arg(&script_file);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args([
            "/c",
            "start",
            "",
            "powershell",
            "-NoExit",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_file);
        c
    } else {
        let mut c = std::process::Command::new("x-terminal-emulator");
        c.arg("-e").arg(&script_file);
        c
    };
    let status = cmd
        .status()
        .map_err(|e| format!("couldn't open a terminal: {e}"))?;
    if !status.success() {
        return Err(format!("couldn't open a terminal ({status})"));
    }
    Ok(cwd.display().to_string())
}

/// Opens a web address in your default browser: a project's repository, ticket or tracker (F9).
/// Only `http` and `https` addresses, and the link that opens a new chat in Warpcore's app, where
/// the words wait to be sent. No spaces or control characters, so nothing else (a file, another
/// app's scheme) can be opened this way.
pub fn open_url(url: &str) -> Result<(), String> {
    let ok_scheme = url.starts_with("https://")
        || url.starts_with("http://")
        || url
            .strip_prefix(crate::connected::APP_LINK)
            .is_some_and(|rest| rest.starts_with("/ask?"));
    let clean = !url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '"');
    if !ok_scheme || !clean || url.len() > 2048 {
        return Err(format!(
            "{url}: only web addresses and a new Warpcore chat open, up to 2,048 characters"
        ));
    }
    let status = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).status()
    } else if cfg!(windows) {
        // Not `cmd /c start`, which would read `&` in an address as a second command.
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .status()
    } else {
        std::process::Command::new("xdg-open").arg(url).status()
    }
    .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("couldn't open {url} ({status})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_never_reaches_a_shell() {
        let s = script(
            Mode::Cloud,
            Path::new("/opt/bin/claude"),
            Path::new("/Users/a b/Projects/it's"),
            Path::new("/data/resume/1.txt"),
        );
        if cfg!(windows) {
            assert!(s.contains("--cloud (Get-Content -Raw -LiteralPath '/data/resume/1.txt')"));
        } else {
            assert_eq!(
                s,
                "#!/bin/sh\ncd '/Users/a b/Projects/it'\\''s' || exit 1\nexec '/opt/bin/claude' --cloud \"$(cat '/data/resume/1.txt')\"\n"
            );
        }
    }

    #[test]
    fn local_has_no_cloud_flag() {
        let s = script(
            Mode::Local,
            Path::new("/c"),
            Path::new("/w"),
            Path::new("/p"),
        );
        assert!(!s.contains("--cloud"));
    }

    #[test]
    fn only_web_addresses_open() {
        assert!(open_url("file:///etc/passwd").is_err());
        assert!(open_url("javascript:alert(1)").is_err());
        assert!(open_url("https://example.com/a b").is_err());
        assert!(open_url("https://example.com/\"x").is_err());
        for no in [
            "warpcore://open",
            "warpcore://open/settings?q=x",
            "warpcore://open/ask",
            "warpcore://elsewhere/ask?q=x",
            "warpcore://open/ask?q=a b",
            "other://open/ask?q=x",
        ] {
            let said = open_url(no).unwrap_err();
            assert!(said.contains("only web addresses"), "{no}: {said}");
        }
        let long = format!("warpcore://open/ask?q={}", "a".repeat(2048));
        assert!(open_url(&long).unwrap_err().contains("2,048"));
    }

    #[test]
    fn a_missing_folder_or_prompt_is_refused() {
        let data = std::env::temp_dir();
        assert!(launch(&data, Mode::Local, Path::new("/no/such/folder/here"), "hi").is_err());
        assert!(launch(&data, Mode::Local, &data, "  ").is_err());
        assert_eq!(Mode::parse("cloud"), Some(Mode::Cloud));
        assert_eq!(Mode::parse("rm"), None);
    }
}
