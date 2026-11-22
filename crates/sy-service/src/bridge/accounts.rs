//! The bridge's accounts: which agent app runs on which account (LS9).
//!
//! An account is one agent app, signed in its own way. It names the app's own sign-in folder
//! (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `GEMINI_CLI_HOME`, `COPILOT_HOME`), or an identity whose token the access process places
//! through `sy run`, or neither (the app's usual sign-in). It never holds a token: a field that
//! looks like a key is refused, and so is a `sy://` reference anywhere but where `sy run` reads it.
//!
//! Accounts live in the service's data folder (`bridge/accounts.json`), never in git: an
//! identity's name can name an employer.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Kind;

/// One agent app on one account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "BridgeAccount")]
pub struct Account {
    /// `<kind>@<name>`: `claude-code@personal`, `codex@work`.
    pub id: String,
    pub kind: Kind,
    /// The app's program, when it isn't found on its own (Claude Code, Codex).
    #[serde(default)]
    pub program: Option<String>,
    /// The Agent SDK only: the program that runs your SDK script, and its arguments.
    #[serde(default)]
    pub command: Vec<String>,
    /// The app's own sign-in folder for this account (Claude Code, the Agent SDK, Codex).
    #[serde(default)]
    pub folder: Option<String>,
    /// An identity in the access process whose token `sy run` places for this account.
    #[serde(default)]
    pub identity: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// Ollama only: where it listens on this machine.
    #[serde(default)]
    pub endpoint: Option<String>,
    /// Who the app said it is signed in as, when the sign-in path connected it (an email or a
    /// plan's name). Never a token: a value that looks like one is refused.
    #[serde(default)]
    pub signed_in_as: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    accounts: Vec<Account>,
}

pub fn file(dir: &Path) -> PathBuf {
    dir.join("accounts.json")
}

/// The saved accounts; none saved is an empty list.
pub fn load(dir: &Path) -> Result<Vec<Account>, String> {
    match std::fs::read_to_string(file(dir)) {
        Ok(t) => serde_json::from_str::<File>(&t)
            .map(|f| f.accounts)
            .map_err(|e| format!("{}: {e}", file(dir).display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(format!("{}: {e}", file(dir).display())),
    }
}

fn save(dir: &Path, accounts: &[Account]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(&File {
        accounts: accounts.to_vec(),
    })
    .map_err(|e| e.to_string())?;
    let tmp = dir.join("accounts.json.tmp");
    std::fs::write(&tmp, text + "\n").map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file(dir)).map_err(|e| format!("{}: {e}", file(dir).display()))
}

fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether text looks like a credential: a provider key's prefix, a bearer header, or a `sy://`
/// reference (which belongs only where `sy run` reads it).
pub fn looks_secret(s: &str) -> bool {
    const PREFIXES: [&str; 10] = [
        "sk-",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "xoxb-",
        "xoxp-",
        "AKIA",
        "glpat-",
        "AIza",
    ];
    s.contains(run_scheme())
        || s.to_ascii_lowercase().contains("bearer ")
        || s.split(|c: char| c.is_whitespace() || "=:\"',".contains(c))
            .any(|w| {
                PREFIXES
                    .iter()
                    .any(|p| w.starts_with(p) && w.len() > p.len() + 8)
            })
}

fn run_scheme() -> &'static str {
    sy_access::run::SCHEME
}

/// Checks one account against the others it would sit beside. `folder_of` gives an account's
/// sign-in folder, its own or its install's (`instances.toml`).
pub fn check(
    a: &Account,
    others: &[Account],
    folder_of: &dyn Fn(&Account) -> Option<String>,
) -> Result<(), String> {
    let kind = a.kind;
    let Some((prefix, name)) = a.id.split_once('@') else {
        return Err(format!(
            "{}: an account is <app>@<name>, like {}@personal",
            a.id,
            kind.id()
        ));
    };
    if prefix != kind.id() || !is_name(name) {
        return Err(format!(
            "{}: name it {}@<name>, in lowercase letters, digits and dashes",
            a.id,
            kind.id()
        ));
    }
    let mut fields: Vec<&str> = vec![];
    fields.extend(a.program.as_deref());
    fields.extend(a.command.iter().map(String::as_str));
    fields.extend(a.folder.as_deref());
    fields.extend(a.identity.as_deref());
    fields.extend(a.model.as_deref());
    fields.extend(a.endpoint.as_deref());
    fields.extend(a.signed_in_as.as_deref());
    if fields.iter().any(|f| looks_secret(f)) {
        return Err(format!(
            "{}: that looks like a key. Keys stay in the access process; name the identity instead",
            a.id
        ));
    }
    let not_for = |field: &str| format!("{}: {} doesn't take {field}", a.id, kind.label());
    if a.program.is_some() && !kind.has_program() {
        return Err(not_for("a program"));
    }
    if let Some(p) = &a.program
        && !Path::new(p).is_absolute()
    {
        return Err(format!("{}: give the program's full path", a.id));
    }
    if !a.command.is_empty() && kind != Kind::AgentSdk {
        return Err(not_for("a command"));
    }
    if kind == Kind::AgentSdk && a.command.is_empty() {
        return Err(format!(
            "{}: give the command that runs your Agent SDK script, like [\"node\", \"/path/agent.mjs\"]",
            a.id
        ));
    }
    if a.folder.is_some() && kind.folder_var().is_none() {
        return Err(not_for("a sign-in folder"));
    }
    if let Some(f) = &a.folder
        && !(Path::new(f).is_absolute() || f.starts_with("~/"))
    {
        return Err(format!("{}: give the sign-in folder's full path", a.id));
    }
    if let Some(i) = &a.identity {
        if kind.token_var().is_none() {
            return Err(format!(
                "{}: {} takes no identity: the bridge would have to hold its token",
                a.id,
                kind.label()
            ));
        }
        if !sy_access::policy::is_slug(i) {
            return Err(format!("{}: {i:?} isn't an identity's id", a.id));
        }
    }
    if a.endpoint.is_some() && kind != Kind::Ollama {
        return Err(not_for("an endpoint"));
    }
    if let Some(e) = &a.endpoint
        && !super::ollama::is_local(e)
    {
        return Err(format!(
            "{}: Ollama's endpoint must be on this machine (http://127.0.0.1:<port> or http://localhost:<port>)",
            a.id
        ));
    }
    if kind == Kind::Ollama && a.model.as_deref().is_none_or(str::is_empty) {
        return Err(format!("{}: name the Ollama model to use", a.id));
    }
    if kind == Kind::McpClient && (a.model.is_some() || a.identity.is_some()) {
        return Err(format!(
            "{}: an MCP client runs on its own; Synapse only gives it the tools",
            a.id
        ));
    }
    // Two accounts of one app on one sign-in are one account under two names (LS9).
    if kind.folder_var().is_some() {
        let mine = (folder_of(a), a.identity.clone());
        if let Some(o) = others
            .iter()
            .find(|o| o.id != a.id && o.kind == kind && (folder_of(o), o.identity.clone()) == mine)
        {
            return Err(format!(
                "{} and {} would run on one account; give one its own sign-in folder or identity",
                o.id, a.id
            ));
        }
    }
    Ok(())
}

/// Adds or replaces an account, after checking it.
pub fn connect(
    dir: &Path,
    a: Account,
    folder_of: &dyn Fn(&Account) -> Option<String>,
) -> Result<Account, String> {
    let mut all = load(dir)?;
    check(&a, &all, folder_of)?;
    match all.iter_mut().find(|o| o.id == a.id) {
        Some(o) => *o = a.clone(),
        None => all.push(a.clone()),
    }
    save(dir, &all)?;
    Ok(a)
}

/// Removes an account; whether there was one.
pub fn disconnect(dir: &Path, id: &str) -> Result<bool, String> {
    let mut all = load(dir)?;
    let before = all.len();
    all.retain(|a| a.id != id);
    if all.len() == before {
        return Ok(false);
    }
    save(dir, &all)?;
    Ok(true)
}
