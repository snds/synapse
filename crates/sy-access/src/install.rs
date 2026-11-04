//! Installing the doors (Stage 4, item 11): the `gh` stand-in, the PATH lines that put it first,
//! and git's credential helper for github.com, each written with a backup and a record, and
//! `uninstall` putting every one back byte for byte (A11).
//!
//! - **Plan first.** [`plan`] reads what's there and lists every change; it writes nothing.
//!   [`apply`] writes exactly that plan, and stops if a file changed since it was read.
//! - **Only a person applies or undoes it.** An agent may preview, never write: [`agent_sign`]
//!   refuses when the environment shows an agent app (the same signs the workspace uses).
//! - **Records** live in the access process's folder (`installs.json`), never in the workspace.
//! - **Uninstall** restores each file from its backup when nothing else touched it since; when
//!   something did, it takes out only what the install added and keeps your later edits. Open
//!   terminals keep the old PATH until reopened, and it says so (SP5's lesson).
//!
//! Shells: SP5 found Codex's non-interactive zsh reads only `.zshenv`, and a login shell reorders
//! PATH after it, so the block goes in `.zshenv` and again at the end of `.zshrc`.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const BEGIN: &str = "# >>> sy-doors >>>";
pub const END: &str = "# <<< sy-doors <<<";
const GIT_HELPER_KEY: &str = "credential.https://github.com.helper";
const GIT_PATH_KEY: &str = "credential.https://github.com.useHttpPath";

/// Environment variables an agent app sets. Seeing any of them, the installer only previews.
pub const AGENT_SIGNS: [&str; 7] = [
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_PROJECT_DIR",
    "CLAUDE_PLUGIN_ROOT",
    "CURSOR_AGENT",
    "CODEX_SANDBOX",
    "CODEX_SANDBOX_NETWORK_DISABLED",
];

/// The first agent sign in `env`, if any.
pub fn agent_sign(env: &dyn Fn(&str) -> Option<String>) -> Option<&'static str> {
    AGENT_SIGNS
        .iter()
        .copied()
        .find(|k| env(k).is_some_and(|v| !v.is_empty()))
}

fn sha(b: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(b))
}

/// Where everything goes, so tests can point it all at a temporary home.
#[derive(Debug, Clone)]
pub struct Places {
    pub home: PathBuf,
    /// The access process's folder: records, backups, and the stand-in's folder.
    pub access: PathBuf,
    /// The `sy` program the helper and the stand-in run.
    pub sy: PathBuf,
    /// The git program, with `HOME` set to `home` when it runs.
    pub git: String,
}

impl Places {
    pub fn shim_dir(&self) -> PathBuf {
        self.access.join("shim")
    }
    fn startup_files(&self) -> [PathBuf; 2] {
        [self.home.join(".zshenv"), self.home.join(".zshrc")]
    }
    fn git_cmd(&self) -> std::process::Command {
        let mut c = std::process::Command::new(&self.git);
        c.env("HOME", &self.home)
            .env_remove("GIT_CONFIG_GLOBAL")
            .stdin(std::process::Stdio::null());
        c
    }
    fn git_get_all(&self, key: &str) -> Vec<String> {
        self.git_cmd()
            .args(["config", "--global", "--get-all", key])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// One change, before it's made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub path: String,
    /// `generated-file`, `marked-block` or `git-config`.
    pub mode: String,
    /// What it does, in a sentence.
    pub what: String,
    #[serde(skip)]
    before: Option<Vec<u8>>,
    #[serde(skip)]
    after: Vec<u8>,
    /// For git config: the values the two keys had, to put back if the file changed since.
    #[serde(skip)]
    git_before: Vec<(String, Vec<String>)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub changes: Vec<Change>,
    /// Nothing to do: already installed as planned.
    pub installed: bool,
}

/// One write, after it's made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub path: String,
    pub mode: String,
    /// The file as the install left it (for a block, the block itself).
    pub fingerprint: String,
    /// A copy of the file as it was, or None when the install created it.
    pub backup: Option<String>,
    #[serde(default)]
    pub git_before: Vec<(String, Vec<String>)>,
    pub written_at: String,
}

fn block(shim: &Path) -> String {
    format!("{BEGIN}\nexport PATH=\"{}:$PATH\"\n{END}\n", shim.display())
}

fn span(text: &str) -> Option<(usize, usize)> {
    let a = text.find(BEGIN)?;
    let e = text[a..].find(END)? + a + END.len();
    let e = if text[e..].starts_with('\n') {
        e + 1
    } else {
        e
    };
    Some((a, e))
}

/// The text with the block in place: replaced where it is, else appended after a blank line.
fn with_block(text: &str, b: &str) -> String {
    match span(text) {
        Some((a, e)) => format!("{}{b}{}", &text[..a], &text[e..]),
        None if text.is_empty() => b.to_owned(),
        None if text.ends_with('\n') => format!("{text}\n{b}"),
        None => format!("{text}\n\n{b}"),
    }
}

/// The text with the block and the blank line `with_block` added taken out.
fn without_block(text: &str) -> String {
    let Some((a, e)) = span(text) else {
        return text.to_owned();
    };
    let before = text[..a]
        .strip_suffix("\n\n")
        .map(|s| format!("{s}\n"))
        .unwrap_or_else(|| text[..a].to_owned());
    format!("{before}{}", &text[e..])
}

fn stand_in(p: &Places) -> String {
    format!(
        "#!/bin/sh\n# The gh stand-in (sy-doors): asks the access process, then runs the real gh.\nexec \"{}\" gh --shim-dir \"{}\" -- \"$@\"\n",
        p.sy.display(),
        p.shim_dir().display()
    )
}

fn helper_line(p: &Places) -> String {
    format!("!'{}' git-credential", p.sy.display())
}

fn global_config_path(p: &Places) -> PathBuf {
    p.home.join(".gitconfig")
}

/// Reads what's there and lists every change. Writes nothing.
pub fn plan(p: &Places) -> Plan {
    let mut changes = vec![];
    // The stand-in.
    let shim = p.shim_dir().join("gh");
    let want = stand_in(p);
    let now = std::fs::read(&shim).ok();
    if now.as_deref() != Some(want.as_bytes()) {
        changes.push(Change {
            path: shim.display().to_string(),
            mode: "generated-file".into(),
            what: "the gh stand-in, which asks the access process and runs the real gh".into(),
            before: now,
            after: want.into_bytes(),
            git_before: vec![],
        });
    }
    // The PATH block in each startup file.
    let b = block(&p.shim_dir());
    for f in p.startup_files() {
        let now = std::fs::read(&f).ok();
        let text = now
            .as_deref()
            .map(String::from_utf8_lossy)
            .unwrap_or_default()
            .into_owned();
        let after = with_block(&text, &b);
        if after != text {
            changes.push(Change {
                path: f.display().to_string(),
                mode: "marked-block".into(),
                what: format!("put the stand-in's folder first on PATH (a `{BEGIN}` block)"),
                before: now,
                after: after.into_bytes(),
                git_before: vec![],
            });
        }
    }
    // git's helper for github.com: only `sy`, with the repo's path.
    let helpers = p.git_get_all(GIT_HELPER_KEY);
    let use_path = p.git_get_all(GIT_PATH_KEY);
    let want_helpers = vec![String::new(), helper_line(p)];
    if helpers != want_helpers || use_path != ["true"] {
        let cfg = global_config_path(p);
        changes.push(Change {
            path: cfg.display().to_string(),
            mode: "git-config".into(),
            what: format!(
                "git asks only `sy` for github.com's credentials, with the repo's path (replacing {})",
                if helpers.iter().all(String::is_empty) { "nothing".to_owned() } else { helpers.iter().filter(|h| !h.is_empty()).cloned().collect::<Vec<_>>().join(", ") }
            ),
            before: std::fs::read(&cfg).ok(),
            after: vec![],
            git_before: vec![(GIT_HELPER_KEY.into(), helpers), (GIT_PATH_KEY.into(), use_path)],
        });
    }
    let installed = changes.is_empty();
    Plan { changes, installed }
}

fn backup(p: &Places, path: &str, bytes: &[u8], now: &str) -> Result<String, String> {
    let dir = p.access.join("backups");
    crate::daemon::private_dir(&dir)?;
    let name = format!(
        "{}-{}",
        &sha(path.as_bytes())[7..23],
        now.replace([':', '+'], "-")
    );
    let b = dir.join(name);
    std::fs::write(&b, bytes).map_err(|e| format!("{}: {e}", b.display()))?;
    Ok(b.display().to_string())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let tmp = path.with_extension("sy-tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

fn git_set(p: &Places, args: &[&str]) -> Result<(), String> {
    let ok = p
        .git_cmd()
        .arg("config")
        .arg("--global")
        .args(args)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err(format!("git config --global {} failed", args.join(" ")))
    }
}

pub fn records_path(access: &Path) -> PathBuf {
    access.join("installs.json")
}

pub fn load_records(access: &Path) -> Vec<Record> {
    std::fs::read_to_string(records_path(access))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_records(access: &Path, r: &[Record]) -> Result<(), String> {
    crate::daemon::private_dir(access)?;
    if r.is_empty() {
        let _ = std::fs::remove_file(records_path(access));
        return Ok(());
    }
    let text = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    std::fs::write(records_path(access), text + "\n").map_err(|e| e.to_string())
}

/// Writes the plan, each change with a backup and a record. Stops at the first file that changed
/// since the plan read it; what was already written stays recorded, so uninstall still works.
pub fn apply(p: &Places, plan: &Plan, now: &str) -> Result<Vec<Record>, String> {
    let mut records = load_records(&p.access);
    let mut done = vec![];
    for c in &plan.changes {
        let path = Path::new(&c.path);
        let current = std::fs::read(path).ok();
        if current != c.before {
            save_records(&p.access, &records)?;
            return Err(format!(
                "{} changed since the plan was made; run it again",
                c.path
            ));
        }
        let backup = match &c.before {
            Some(b) => Some(backup(p, &c.path, b, now)?),
            None => None,
        };
        let fingerprint = match c.mode.as_str() {
            "git-config" => {
                git_set(p, &["--replace-all", GIT_HELPER_KEY, ""])?;
                git_set(p, &["--add", GIT_HELPER_KEY, &helper_line(p)])?;
                git_set(p, &["--replace-all", GIT_PATH_KEY, "true"])?;
                sha(&std::fs::read(path).unwrap_or_default())
            }
            "generated-file" => {
                write_atomic(path, &c.after)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
                        .map_err(|e| e.to_string())?;
                }
                sha(&c.after)
            }
            _ => {
                write_atomic(path, &c.after)?;
                sha(block(&p.shim_dir()).as_bytes())
            }
        };
        let r = Record {
            path: c.path.clone(),
            mode: c.mode.clone(),
            fingerprint,
            backup,
            git_before: c.git_before.clone(),
            written_at: now.to_owned(),
        };
        records.retain(|x| x.path != r.path);
        records.push(r.clone());
        done.push(r);
    }
    save_records(&p.access, &records)?;
    Ok(done)
}

/// What uninstalling did, file by file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Removed {
    /// Put back exactly as it was before the install.
    pub restored: Vec<String>,
    /// Only what the install added taken out; your later edits kept.
    pub unblocked: Vec<String>,
    /// Files the install made, gone.
    pub deleted: Vec<String>,
    /// Left as they are, with why.
    pub kept: Vec<(String, String)>,
}

/// Undoes every recorded write, newest first.
pub fn uninstall(p: &Places) -> Removed {
    let records = load_records(&p.access);
    let mut out = Removed::default();
    let mut left = vec![];
    for r in records.iter().rev() {
        let path = Path::new(&r.path);
        let now = std::fs::read(path).ok();
        let original = r.backup.as_ref().and_then(|b| std::fs::read(b).ok());
        let result: Result<&str, String> = match (r.mode.as_str(), &now) {
            (_, None) if r.mode != "git-config" => Ok("gone"),
            ("generated-file", Some(n)) if sha(n) == r.fingerprint => match &original {
                Some(o) => std::fs::write(path, o)
                    .map(|()| "restored")
                    .map_err(|e| e.to_string()),
                None => std::fs::remove_file(path)
                    .map(|()| "deleted")
                    .map_err(|e| e.to_string()),
            },
            ("generated-file", Some(_)) => {
                Err("changed since it was written, so it's yours now".into())
            }
            ("marked-block", Some(n)) => {
                let text = String::from_utf8_lossy(n).into_owned();
                let rest = without_block(&text);
                match &original {
                    // Nothing else changed: the backup, byte for byte.
                    Some(o)
                        if with_block(&String::from_utf8_lossy(o), &block(&p.shim_dir()))
                            .as_bytes()
                            == n.as_slice() =>
                    {
                        std::fs::write(path, o)
                            .map(|()| "restored")
                            .map_err(|e| e.to_string())
                    }
                    None if rest.is_empty() => std::fs::remove_file(path)
                        .map(|()| "deleted")
                        .map_err(|e| e.to_string()),
                    _ if span(&text).is_none() => Ok("gone"),
                    _ => std::fs::write(path, rest)
                        .map(|()| "unblocked")
                        .map_err(|e| e.to_string()),
                }
            }
            ("git-config", _) => {
                let unchanged = now.as_deref().map(sha).as_deref() == Some(r.fingerprint.as_str());
                match (&original, unchanged) {
                    (Some(o), true) => std::fs::write(path, o)
                        .map(|()| "restored")
                        .map_err(|e| e.to_string()),
                    (None, true) => std::fs::remove_file(path)
                        .map(|()| "deleted")
                        .map_err(|e| e.to_string()),
                    // The file changed since: put the two keys back as they were, keep the rest.
                    _ => {
                        let mut res = Ok("unblocked");
                        for (key, values) in &r.git_before {
                            let _ = git_set(p, &["--unset-all", key]);
                            for v in values {
                                if let Err(e) = git_set(p, &["--add", key, v]) {
                                    res = Err(e);
                                }
                            }
                        }
                        res
                    }
                }
            }
            (other, _) => Err(format!("no uninstall for {other}")),
        };
        match result {
            Ok("restored") => out.restored.push(r.path.clone()),
            Ok("deleted") => out.deleted.push(r.path.clone()),
            Ok("unblocked") => out.unblocked.push(r.path.clone()),
            Ok(_) => out.kept.push((r.path.clone(), "already gone".into())),
            Err(why) => {
                out.kept.push((r.path.clone(), why));
                left.push(r.clone());
            }
        }
    }
    let _ = std::fs::remove_dir(p.shim_dir());
    left.reverse();
    let _ = save_records(&p.access, &left);
    out
}

/// What to tell a person after an install or uninstall.
pub const REOPEN: &str =
    "Open a new terminal: shells already open keep the PATH they started with.";
