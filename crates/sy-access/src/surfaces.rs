//! The gateway's entries in each agent app (Stage 4, item 13): `linear-sy`, `jira-sy`,
//! `github-sy`, one per service the policy routes, each running `sy mcp <service>`, placed in the
//! user-level MCP config of every agent app found here.
//!
//! - **Plan first, a person applies.** [`plan`] reads each config and lists every change; it writes
//!   nothing. [`apply`] writes that plan and stops if a file changed since it was read. Like the
//!   doors, only a person's shell applies or undoes it (`install::agent_sign`).
//! - **Only our entries.** A JSON config is edited as text: our members are added to (or replaced
//!   in) the servers object and nothing else in the file moves, so `~/.claude.json`'s own state and
//!   key order stay as the app wrote them. Codex's TOML gets one marked block of tables at its end.
//!   A file that isn't plain JSON (comments, trailing commas) is skipped, never guessed at.
//! - **Never someone else's entry.** A server of the same name that isn't ours is left alone, and
//!   the plan says so.
//! - **Records** live in the access process's folder (`surfaces.json`), with a backup of each file.
//!   **Uninstall** restores the backup byte for byte when nothing else changed the file; when the
//!   app rewrote it since (Claude Code rewrites `~/.claude.json` all the time), it takes out only
//!   our entries, and only while they're still as written.
//! - **Drift** ([`drift`]): an entry that's gone, edited, or running another `sy` is a Watch
//!   finding. So is one whose `sy` was rebuilt since a person registered it: the access process
//!   refuses that build, and only a person registers it again.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const TOML_BEGIN: &str = "# >>> sy-gateway >>>";
pub const TOML_END: &str = "# <<< sy-gateway <<<";

fn sha(b: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(b))
}

/// How an app writes one stdio server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    /// `{"command": …, "args": […]}` (Claude desktop, Cursor, Gemini, Windsurf…).
    Plain,
    /// The same with `"type": "stdio"` (Claude Code, VS Code).
    Typed,
    /// Codex: `[mcp_servers.<name>]` with `command` and `args`.
    CodexToml,
}

impl Shape {
    /// The shape an app's MCP config takes, from the catalog's app id and file format; `None` for
    /// one not supported yet.
    pub fn for_app(app: &str, format: &str) -> Option<Shape> {
        match (app, format) {
            ("codex", "toml") => Some(Shape::CodexToml),
            ("claude-code" | "copilot-vscode", "json") => Some(Shape::Typed),
            (
                "claude-desktop" | "cursor" | "cursor-cli" | "gemini-cli" | "windsurf"
                | "copilot-cli" | "amazon-q",
                "json",
            ) => Some(Shape::Plain),
            _ => None,
        }
    }
}

/// One app's user-level MCP config, as the catalog names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// The catalog's app ids that read this file (Cursor's app and CLI share one).
    pub apps: Vec<String>,
    pub path: PathBuf,
    /// The member holding the servers (`mcpServers`, `servers`, `mcp_servers`).
    pub key: String,
    pub shape: Shape,
    /// The install this file belongs to, when instances are listed (item 14, D204). None: one
    /// install for every persona.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
}

/// Which install a write is for, and its persona (item 14, D204).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    /// `claude-desktop@work`.
    pub instance: String,
    pub persona: String,
    /// The persona's class: only services routed to identities of this class are placed.
    pub class: String,
}

/// A service written `health:<workspace>` is Synapse's own Health server for that workspace (D194),
/// not a gateway service: its entry is `sy-health`, running `sy health mcp <workspace>`.
pub const HEALTH: &str = "health:";

/// What an entry runs `sy` with: `mcp <service>`, or `health mcp <workspace>`.
pub fn args(service: &str) -> Vec<String> {
    match service.strip_prefix(HEALTH) {
        Some(ws) => vec!["health".into(), "mcp".into(), ws.into()],
        None => vec!["mcp".into(), service.into()],
    }
}

/// The entry for one service.
pub fn entry(sy: &Path, service: &str, shape: Shape) -> Value {
    let mut m = Map::new();
    if shape == Shape::Typed {
        m.insert("type".into(), Value::from("stdio"));
    }
    m.insert("command".into(), Value::from(sy.display().to_string()));
    m.insert("args".into(), Value::from(args(service)));
    Value::Object(m)
}

/// An entry's name.
pub fn name(service: &str) -> String {
    if service.starts_with(HEALTH) {
        return "sy-health".to_owned();
    }
    format!("{service}-sy")
}

// ---- JSON, edited as text (the editor lives in `sy_surface::json_text`) ----

use sy_surface::json_text::{members, remove_member, set_member, top};

/// The servers object's `{`, adding an empty one when the file has none.
fn servers_open(text: &str, key: &str) -> Result<(String, usize), String> {
    let t = top(text)?;
    let (ms, _) = members(text, t)?;
    if let Some(m) = ms.iter().find(|m| m.key == key) {
        if text.as_bytes()[m.value.0] != b'{' {
            return Err(format!("its {key} isn't an object"));
        }
        return Ok((text.to_owned(), m.value.0));
    }
    let with = set_member(text, t, key, &Value::Object(Map::new()))?;
    let t = top(&with)?;
    let (ms, _) = members(&with, t)?;
    let m = ms
        .iter()
        .find(|m| m.key == key)
        .ok_or("couldn't add the servers object")?;
    Ok((with, m.value.0))
}

/// The servers a JSON config holds now.
fn json_servers(text: &str, key: &str) -> Map<String, Value> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.get(key).and_then(Value::as_object).cloned())
        .unwrap_or_default()
}

// ---- TOML (Codex) ----

fn toml_block(sy: &Path, services: &[String]) -> String {
    let mut s = format!("{TOML_BEGIN}\n");
    for svc in services {
        let a: Vec<toml::Value> = args(svc).into_iter().map(toml::Value::from).collect();
        s.push_str(&format!(
            "[mcp_servers.{}]\ncommand = {}\nargs = {}\n",
            name(svc),
            toml::Value::from(sy.display().to_string()),
            toml::Value::Array(a)
        ));
    }
    s.push_str(&format!("{TOML_END}\n"));
    s
}

fn toml_span(text: &str) -> Option<(usize, usize)> {
    let a = text.find(TOML_BEGIN)?;
    let e = text[a..].find(TOML_END)? + a + TOML_END.len();
    Some((
        a,
        if text[e..].starts_with('\n') {
            e + 1
        } else {
            e
        },
    ))
}

fn toml_without(text: &str) -> String {
    match toml_span(text) {
        Some((a, e)) => {
            let before = text[..a]
                .strip_suffix("\n\n")
                .map(|s| format!("{s}\n"))
                .unwrap_or_else(|| text[..a].to_owned());
            format!("{before}{}", &text[e..])
        }
        None => text.to_owned(),
    }
}

fn toml_with(text: &str, block: &str) -> String {
    let rest = toml_without(text);
    if rest.is_empty() {
        block.to_owned()
    } else if rest.ends_with('\n') {
        format!("{rest}\n{block}")
    } else {
        format!("{rest}\n\n{block}")
    }
}

/// The server names a TOML config defines outside our block.
fn toml_servers_outside(text: &str) -> Result<Vec<String>, String> {
    let rest = toml_without(text);
    let v: toml::Table =
        toml::from_str(&rest).map_err(|e| format!("isn't valid TOML ({e}), so it's left alone"))?;
    Ok(v.get("mcp_servers")
        .and_then(toml::Value::as_table)
        .map(|t| t.keys().cloned().collect())
        .unwrap_or_default())
}

/// Takes the `[mcp_servers.<server>]` table out of the part of `text` outside our block, keeping
/// every other line as it was. Used when Codex rewrote its config and dropped our markers but kept
/// our tables (2026-11-22): those tables are still Synapse's, so they move back inside the block.
/// None when the table can't be found as its own header, or the rest wouldn't parse.
fn toml_drop_table(text: &str, server: &str) -> Option<String> {
    let heads = [
        format!("[mcp_servers.{server}]"),
        format!("[mcp_servers.\"{server}\"]"),
    ];
    let mut out = String::with_capacity(text.len());
    let mut skipping = false;
    let mut found = false;
    let mut inside_ours = false;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t == TOML_BEGIN {
            inside_ours = true;
        }
        if !inside_ours && t.starts_with('[') {
            skipping = heads.iter().any(|h| t == h)
                || (skipping && t.starts_with(&format!("[mcp_servers.{server}.")));
            found |= skipping;
        }
        if t == TOML_END {
            inside_ours = false;
        }
        if !skipping {
            out.push_str(line);
        }
    }
    if !found {
        return None;
    }
    // Two blank lines where the table was become one.
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    let parsed: toml::Table = toml::from_str(&toml_without(&out)).ok()?;
    let gone = parsed
        .get("mcp_servers")
        .and_then(toml::Value::as_table)
        .is_none_or(|t| !t.contains_key(server));
    gone.then_some(out)
}

/// Whether a Codex server table outside our block is one of ours that lost its markers: it runs a
/// program named `sy` with exactly the arguments Synapse writes for `service`.
fn toml_looks_like_ours(text: &str, service: &str) -> bool {
    let Ok(v) = toml::from_str::<toml::Table>(&toml_without(text)) else {
        return false;
    };
    let Some(t) = v
        .get("mcp_servers")
        .and_then(|m| m.get(name(service)))
        .and_then(toml::Value::as_table)
    else {
        return false;
    };
    let runs_sy = t
        .get("command")
        .and_then(toml::Value::as_str)
        .is_some_and(|c| Path::new(c).file_name().is_some_and(|f| f == "sy"));
    let same_args = t
        .get("args")
        .and_then(toml::Value::as_array)
        .is_some_and(|a| {
            a.iter().map(toml::Value::as_str).collect::<Vec<_>>()
                == args(service)
                    .iter()
                    .map(|s| Some(s.as_str()))
                    .collect::<Vec<_>>()
        });
    runs_sy && same_args
}

// ---- the plan ----

/// One file's change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub path: String,
    pub apps: Vec<String>,
    /// The entries added or replaced.
    pub entries: Vec<String>,
    #[serde(skip)]
    before: Option<Vec<u8>>,
    #[serde(skip)]
    after: Vec<u8>,
    #[serde(skip)]
    target: Target,
}

/// A file left alone, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub path: String,
    pub apps: Vec<String>,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub services: Vec<String>,
    pub changes: Vec<Change>,
    pub skipped: Vec<Skipped>,
    /// Apps whose config already holds every entry as planned.
    pub in_place: Vec<String>,
}

/// Reads each target and lists the changes that place an entry per service. Writes nothing. The
/// records in `access` say which existing entries Synapse wrote itself.
pub fn plan(access: &Path, targets: &[Target], sy: &Path, services: &[String]) -> Plan {
    let records = load_records(access);
    let mut out = Plan {
        services: services.to_vec(),
        changes: vec![],
        skipped: vec![],
        in_place: vec![],
    };
    for t in targets {
        let before = std::fs::read(&t.path).ok();
        let text = before
            .as_deref()
            .map(String::from_utf8_lossy)
            .unwrap_or_default()
            .into_owned();
        let skip = |why: String| Skipped {
            path: t.path.display().to_string(),
            apps: t.apps.clone(),
            why,
        };
        let mut theirs = vec![];
        let after = match t.shape {
            Shape::CodexToml => match toml_servers_outside(&text) {
                Err(e) => {
                    out.skipped.push(skip(e));
                    continue;
                }
                Ok(outside) => {
                    let mine: Vec<&String> = records
                        .iter()
                        .filter(|r| Path::new(&r.path) == t.path)
                        .flat_map(|r| r.entries.keys())
                        .collect();
                    // Codex can rewrite its config and drop our markers, leaving our tables
                    // outside the block. A table we wrote, or one that is exactly ours, moves
                    // back inside; anyone else's stays theirs.
                    let mut text = text.clone();
                    let ours: Vec<String> = services
                        .iter()
                        .filter(|s| {
                            let n = name(s);
                            if !outside.contains(&n) {
                                return true;
                            }
                            if (mine.contains(&&n) || toml_looks_like_ours(&text, s))
                                && let Some(rest) = toml_drop_table(&text, &n)
                            {
                                text = rest;
                                return true;
                            }
                            theirs.push(n);
                            false
                        })
                        .cloned()
                        .collect();
                    if ours.is_empty() {
                        toml_without(&text)
                    } else {
                        toml_with(&text, &toml_block(sy, &ours))
                    }
                }
            },
            Shape::Plain | Shape::Typed => {
                let base = if text.trim().is_empty() {
                    "{}\n".to_owned()
                } else {
                    text.clone()
                };
                let mine: Vec<&String> = records
                    .iter()
                    .filter(|r| Path::new(&r.path) == t.path)
                    .flat_map(|r| r.entries.keys())
                    .collect();
                let now = json_servers(&base, &t.key);
                let mut work = match servers_open(&base, &t.key) {
                    Ok((w, _)) => w,
                    Err(e) => {
                        out.skipped.push(skip(e));
                        continue;
                    }
                };
                let mut failed = None;
                for s in services {
                    let n = name(s);
                    let want = entry(sy, s, t.shape);
                    // Someone else's server of that name: theirs, unless it's exactly ours or we wrote it.
                    if let Some(have) = now.get(&n)
                        && have != &want
                        && !mine.contains(&&n)
                    {
                        theirs.push(n);
                        continue;
                    }
                    let r = servers_open(&work, &t.key)
                        .and_then(|(w, open)| set_member(&w, open, &n, &want));
                    match r {
                        Ok(w) => work = w,
                        Err(e) => {
                            failed = Some(e);
                            break;
                        }
                    }
                }
                if let Some(e) = failed {
                    out.skipped.push(skip(e));
                    continue;
                }
                // A file we'd only create to hold nothing: leave it unmade.
                if before.is_none() && json_servers(&work, &t.key).is_empty() {
                    continue;
                }
                work
            }
        };
        for n in &theirs {
            out.skipped.push(skip(format!(
                "{n} is already there and isn't Synapse's, so it's left as it is; rename or remove it to let Synapse place its own"
            )));
        }
        if before.as_deref() == Some(after.as_bytes()) || (before.is_none() && after.is_empty()) {
            out.in_place.extend(t.apps.iter().cloned());
            continue;
        }
        let entries = services
            .iter()
            .map(|s| name(s))
            .filter(|n| !theirs.contains(n))
            .collect();
        out.changes.push(Change {
            path: t.path.display().to_string(),
            apps: t.apps.clone(),
            entries,
            before,
            after: after.into_bytes(),
            target: t.clone(),
        });
    }
    out
}

// ---- records, apply, uninstall ----

/// One file's write, after it's made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub path: String,
    pub apps: Vec<String>,
    pub key: String,
    pub shape: Shape,
    /// The entries written, with what each was.
    pub entries: Map<String, Value>,
    /// The file as the install left it.
    pub fingerprint: String,
    /// A copy of the file as it was, or None when the install created it.
    pub backup: Option<String>,
    pub written_at: String,
    /// The project folder, for a project's own config (`.mcp.json`…); None for a user-level one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The repo's `info/exclude` file, when Synapse listed this config there so git leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excluded: Option<String>,
    /// The install and persona this write is for (item 14); None: every persona's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
}

pub fn records_path(access: &Path) -> PathBuf {
    access.join("surfaces.json")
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

fn backup(access: &Path, path: &str, bytes: &[u8], now: &str) -> Result<String, String> {
    let dir = access.join("backups");
    crate::daemon::private_dir(&dir)?;
    let b = dir.join(format!(
        "{}-{}",
        &sha(path.as_bytes())[7..23],
        now.replace([':', '+'], "-")
    ));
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

/// Writes the plan, each file with a backup and a record. Stops at the first file that changed
/// since the plan read it.
pub fn apply(access: &Path, plan: &Plan, sy: &Path, now: &str) -> Result<Vec<Record>, String> {
    let mut records = load_records(access);
    let mut done = vec![];
    for c in &plan.changes {
        let path = Path::new(&c.path);
        if std::fs::read(path).ok() != c.before {
            save_records(access, &records)?;
            return Err(format!(
                "{} changed since the plan was made; run it again",
                c.path
            ));
        }
        // An earlier backup of this file is kept: it's the one from before Synapse ever wrote it.
        let earlier = records.iter().find(|r| r.path == c.path).cloned();
        let backup = match (&earlier, &c.before) {
            (Some(e), _) => e.backup.clone(),
            (None, Some(b)) => Some(backup(access, &c.path, b, now)?),
            (None, None) => None,
        };
        write_atomic(path, &c.after)?;
        let entries = c
            .entries
            .iter()
            .filter_map(|n| {
                let svc = plan.services.iter().find(|s| name(s) == *n)?;
                Some((n.clone(), entry(sy, svc, c.target.shape)))
            })
            .collect();
        let r = Record {
            path: c.path.clone(),
            apps: c.apps.clone(),
            key: c.target.key.clone(),
            shape: c.target.shape,
            entries,
            fingerprint: sha(&c.after),
            backup,
            written_at: now.to_owned(),
            project: earlier.as_ref().and_then(|e| e.project.clone()),
            excluded: earlier.as_ref().and_then(|e| e.excluded.clone()),
            placement: c.target.placement.clone(),
        };
        records.retain(|x| x.path != r.path);
        records.push(r.clone());
        done.push(r);
    }
    save_records(access, &records)?;
    Ok(done)
}

/// What uninstalling did, file by file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Removed {
    pub restored: Vec<String>,
    /// Only Synapse's entries taken out; everything else the app wrote since is kept.
    pub entries_removed: Vec<String>,
    pub deleted: Vec<String>,
    pub kept: Vec<(String, String)>,
}

/// Undoes every recorded write.
pub fn uninstall(access: &Path) -> Removed {
    uninstall_only(access, &|_| true)
}

/// Undoes the recorded writes `only` picks; the others stay recorded as they are.
pub fn uninstall_only(access: &Path, only: &dyn Fn(&Record) -> bool) -> Removed {
    let mut out = Removed::default();
    let mut left = vec![];
    for r in load_records(access) {
        if !only(&r) {
            left.push(r);
            continue;
        }
        let path = Path::new(&r.path);
        let Some(now) = std::fs::read(path).ok() else {
            out.kept.push((r.path.clone(), "already gone".into()));
            continue;
        };
        let original = r.backup.as_ref().and_then(|b| std::fs::read(b).ok());
        let res: Result<&str, String> = if sha(&now) == r.fingerprint {
            // Nothing else touched it: as it was, byte for byte.
            match &original {
                Some(o) => std::fs::write(path, o)
                    .map(|()| "restored")
                    .map_err(|e| e.to_string()),
                None => std::fs::remove_file(path)
                    .map(|()| "deleted")
                    .map_err(|e| e.to_string()),
            }
        } else {
            let text = String::from_utf8_lossy(&now).into_owned();
            match r.shape {
                Shape::CodexToml => std::fs::write(path, toml_without(&text))
                    .map(|()| "entries")
                    .map_err(|e| e.to_string()),
                Shape::Plain | Shape::Typed => {
                    let have = json_servers(&text, &r.key);
                    let mut work = text.clone();
                    let mut err = None;
                    for (n, wrote) in &r.entries {
                        if have.get(n) != Some(wrote) {
                            continue; // gone, or edited since: yours now
                        }
                        match servers_open(&work, &r.key)
                            .and_then(|(w, open)| remove_member(&w, open, n))
                        {
                            Ok(w) => work = w,
                            Err(e) => err = Some(e),
                        }
                    }
                    match err {
                        Some(e) => Err(e),
                        None => std::fs::write(path, work)
                            .map(|()| "entries")
                            .map_err(|e| e.to_string()),
                    }
                }
            }
        };
        if res.is_ok()
            && let Some(ex) = &r.excluded
        {
            unexclude(Path::new(ex), &r);
        }
        match res {
            Ok("restored") => out.restored.push(r.path.clone()),
            Ok("deleted") => out.deleted.push(r.path.clone()),
            Ok(_) => out.entries_removed.push(r.path.clone()),
            Err(why) => {
                out.kept.push((r.path.clone(), why));
                left.push(r);
            }
        }
    }
    let _ = save_records(access, &left);
    out
}

/// One entry that isn't as Synapse placed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Drifted {
    pub path: String,
    pub entry: String,
    /// `missing`, `edited`, `old-sy` (it runs a `sy` that isn't there any more), or `rebuilt-sy`
    /// (its `sy` changed since it was registered, so the access process refuses it).
    pub how: String,
    /// The `sy` the entry runs, when that program is the problem (`rebuilt-sy`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// The project folder, when the config is a project's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

/// Every recorded entry that's gone, was edited, runs a `sy` that no longer exists, or runs one
/// rebuilt since it was registered. The last reads the registry and the program, as the access
/// process's caller check does; it decides nothing and registers nothing.
pub fn drift(access: &Path) -> Vec<Drifted> {
    let mut out = vec![];
    let registry = crate::daemon::Registry::load(access).unwrap_or_default();
    for r in load_records(access) {
        let text = std::fs::read_to_string(&r.path).unwrap_or_default();
        let have: Map<String, Value> = match r.shape {
            Shape::CodexToml => toml::from_str::<toml::Table>(&text)
                .ok()
                .and_then(|t| t.get("mcp_servers").cloned())
                .and_then(|v| serde_json::to_value(v).ok())
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default(),
            _ => json_servers(&text, &r.key),
        };
        for (n, wrote) in &r.entries {
            let how = match have.get(n) {
                None => "missing",
                Some(v) if v["command"] != wrote["command"] || v["args"] != wrote["args"] => {
                    "edited"
                }
                Some(v) if !Path::new(v["command"].as_str().unwrap_or("")).exists() => "old-sy",
                // Only the gateway's entries ask the access process; `sy-health` doesn't.
                Some(v)
                    if v["args"][0] == "mcp"
                        && registry.changed(Path::new(v["command"].as_str().unwrap_or(""))) =>
                {
                    "rebuilt-sy"
                }
                _ => continue,
            };
            out.push(Drifted {
                path: r.path.clone(),
                entry: n.clone(),
                program: (how == "rebuilt-sy")
                    .then(|| have[n]["command"].as_str().unwrap_or_default().to_owned()),
                how: how.into(),
                project: r.project.clone(),
            });
        }
    }
    out
}

// ---- project configs (`.mcp.json`, `.cursor/mcp.json`, `.vscode/mcp.json`…) ----

/// What `git` says about one path in a project.
fn git(root: &Path, args: &[&str]) -> Option<std::process::Output> {
    std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()
}

fn rel<'a>(root: &Path, path: &'a Path) -> Option<&'a Path> {
    path.strip_prefix(root).ok()
}

/// Whether git tracks `path` (a file someone committed).
pub fn tracked(root: &Path, path: &Path) -> bool {
    let Some(r) = rel(root, path) else {
        return false;
    };
    git(
        root,
        &[
            "ls-files",
            "--error-unmatch",
            "--",
            &r.display().to_string(),
        ],
    )
    .is_some_and(|o| o.status.success())
}

/// Whether git already ignores `path`.
fn ignored(root: &Path, path: &Path) -> bool {
    let Some(r) = rel(root, path) else {
        return false;
    };
    git(
        root,
        &["check-ignore", "-q", "--", &r.display().to_string()],
    )
    .is_some_and(|o| o.status.success())
}

/// The repo's `info/exclude` (a worktree's is its main repo's).
fn exclude_file(root: &Path) -> Option<PathBuf> {
    let o = git(root, &["rev-parse", "--git-path", "info/exclude"])?;
    if !o.status.success() {
        return None;
    }
    let p = PathBuf::from(String::from_utf8_lossy(&o.stdout).trim());
    Some(if p.is_absolute() { p } else { root.join(p) })
}

/// The services whose route covers one of `repos`: a service route with no `where`, or one whose
/// `where` matches. Only these go in a project's config, so a personal repo's `.mcp.json` never
/// names an employer service, and the other way round. In a `workspace` with a class, that class
/// decides, as in [`crate::engine::decide_in`].
pub fn services_for_repos(
    access: &Path,
    policy: &crate::policy::Policy,
    repos: &[crate::policy::RepoRef],
    workspace: Option<&str>,
) -> Vec<String> {
    let class = match crate::engine::classify(policy, repos)
        .and_then(|c| crate::engine::stricter(c, workspace))
    {
        Ok(c) => workspace.and(c),
        Err(_) => return vec![],
    };
    let mut out: Vec<String> = policy
        .routes
        .iter()
        .filter(|r| {
            r.service.is_some()
                && if let Some(c) = &class {
                    policy.identity(&r.identity).is_some_and(|i| i.class == *c)
                } else {
                    match &r.within {
                        None => true,
                        Some(w) => crate::policy::parse_within(w)
                            .is_ok_and(|p| repos.iter().any(|x| p.matches(x))),
                    }
                }
        })
        .filter_map(|r| r.service.clone())
        .filter(|s| crate::gateway::endpoint(access, s).is_some())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// A project's plan: [`plan`] for its configs, except that a config git tracks is left alone. It
/// would carry this machine's path to `sy` into the repo, for everyone who clones it; the user-level
/// entries serve the project already.
pub fn plan_project(
    access: &Path,
    root: &Path,
    targets: &[Target],
    sy: &Path,
    services: &[String],
) -> Plan {
    let (mine, theirs): (Vec<Target>, Vec<Target>) = targets
        .iter()
        .cloned()
        .partition(|t| !tracked(root, &t.path));
    let mut p = plan(access, &mine, sy, services);
    for t in theirs {
        p.skipped.push(Skipped {
            path: t.path.display().to_string(),
            apps: t.apps,
            why: "git tracks it, so Synapse's entries (with this machine's path to sy) would go to everyone who clones the repo; the user-level entries already serve this project".into(),
        });
    }
    p
}

/// Writes a project's plan like [`apply`], then lists each config Synapse made or changed in the
/// repo's `info/exclude`, unless git already ignores it, so it's never committed by accident.
/// Uninstall takes the line out again.
pub fn apply_project(
    access: &Path,
    root: &Path,
    plan: &Plan,
    sy: &Path,
    now: &str,
) -> Result<Vec<Record>, String> {
    let done = apply(access, plan, sy, now)?;
    let ex = exclude_file(root);
    let mut records = load_records(access);
    let mut out = vec![];
    for d in done {
        let Some(r) = records.iter_mut().find(|r| r.path == d.path) else {
            continue;
        };
        r.project = Some(root.display().to_string());
        let path = PathBuf::from(&r.path);
        if r.excluded.is_none()
            && !ignored(root, &path)
            && let (Some(ex), Some(line)) = (&ex, rel(root, &path))
        {
            exclude(ex, &format!("/{}", line.display()))?;
            r.excluded = Some(ex.display().to_string());
        }
        out.push(r.clone());
    }
    save_records(access, &records)?;
    Ok(out)
}

/// The lines Synapse keeps in `info/exclude`, between [`TOML_BEGIN`] and [`TOML_END`].
fn exclude_lines(text: &str) -> Vec<String> {
    toml_span(text)
        .map(|(a, e)| {
            text[a..e]
                .lines()
                .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn write_exclude(ex: &Path, text: &str, lines: &[String]) -> Result<(), String> {
    let rest = toml_without(text);
    let next = if lines.is_empty() {
        rest
    } else {
        let block = format!("{TOML_BEGIN}\n{}\n{TOML_END}\n", lines.join("\n"));
        if rest.is_empty() || rest.ends_with('\n') {
            format!("{rest}{block}")
        } else {
            format!("{rest}\n{block}")
        }
    };
    if let Some(d) = ex.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    std::fs::write(ex, next).map_err(|e| format!("{}: {e}", ex.display()))
}

fn exclude(ex: &Path, line: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(ex).unwrap_or_default();
    let mut lines = exclude_lines(&text);
    if !lines.iter().any(|l| l == line) {
        lines.push(line.to_owned());
    }
    write_exclude(ex, &text, &lines)
}

fn unexclude(ex: &Path, r: &Record) {
    let (Some(root), Ok(text)) = (&r.project, std::fs::read_to_string(ex)) else {
        return;
    };
    let Some(line) = rel(Path::new(root), Path::new(&r.path)) else {
        return;
    };
    let line = format!("/{}", line.display());
    let lines: Vec<String> = exclude_lines(&text)
        .into_iter()
        .filter(|l| *l != line)
        .collect();
    let _ = write_exclude(ex, &text, &lines);
}

/// Servers in these configs that reach a routed service's own endpoint directly, so agents there
/// skip the gateway's rules and audit: `(path, apps, server name, service)`.
pub fn direct(targets: &[Target], endpoints: &[(String, String)]) -> Vec<Skipped> {
    let host = |u: &str| {
        u.split("://")
            .nth(1)
            .and_then(|r| r.split(['/', ':', '?']).next())
            .map(str::to_ascii_lowercase)
    };
    let mut out = vec![];
    for t in targets {
        let text = std::fs::read_to_string(&t.path).unwrap_or_default();
        let servers = match t.shape {
            Shape::CodexToml => toml::from_str::<toml::Table>(&text)
                .ok()
                .and_then(|v| v.get("mcp_servers").cloned())
                .and_then(|v| serde_json::to_value(v).ok())
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default(),
            _ => json_servers(&text, &t.key),
        };
        for (n, v) in &servers {
            let Some(h) = v
                .get("url")
                .or_else(|| v.get("serverUrl"))
                .and_then(Value::as_str)
                .and_then(host)
            else {
                continue;
            };
            if let Some((svc, _)) = endpoints
                .iter()
                .find(|(_, e)| host(e).as_deref() == Some(h.as_str()))
            {
                out.push(Skipped {
                    path: t.path.display().to_string(),
                    apps: t.apps.clone(),
                    why: format!(
                        "{n} reaches {h} directly, so agents there use {svc} without the gateway's rules and audit; take it out and use {}",
                        name(svc)
                    ),
                });
            }
        }
    }
    out
}

// ---- persona-aware placement (item 14, D204) ----

/// Each routed service's classes: the classes of the identities its routes use.
pub fn service_classes(
    policy: &crate::policy::Policy,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let mut out: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> =
        Default::default();
    for r in &policy.routes {
        if let (Some(svc), Some(i)) = (&r.service, policy.identity(&r.identity)) {
            out.entry(svc.clone()).or_default().insert(i.class.clone());
        }
    }
    out
}

/// The services one install gets: all of them for an install every persona shares; for one tied
/// to a persona, Health and only the services routed to an identity of its class.
pub fn services_for(
    placement: Option<&Placement>,
    services: &[String],
    classes: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
) -> Vec<String> {
    let Some(p) = placement else {
        return services.to_vec();
    };
    services
        .iter()
        .filter(|s| s.starts_with(HEALTH) || classes.get(*s).is_some_and(|c| c.contains(&p.class)))
        .cloned()
        .collect()
}

/// [`plan`], install by install: each target gets [`services_for`] its placement.
pub fn plan_placed(
    access: &Path,
    targets: &[Target],
    sy: &Path,
    services: &[String],
    classes: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
) -> Plan {
    let mut out = Plan {
        services: services.to_vec(),
        changes: vec![],
        skipped: vec![],
        in_place: vec![],
    };
    let mut groups: Vec<(Option<Placement>, Vec<Target>)> = vec![];
    for t in targets {
        match groups.iter_mut().find(|(p, _)| *p == t.placement) {
            Some((_, g)) => g.push(t.clone()),
            None => groups.push((t.placement.clone(), vec![t.clone()])),
        }
    }
    for (placement, group) in groups {
        let mine = services_for(placement.as_ref(), services, classes);
        let p = plan(access, &group, sy, &mine);
        out.changes.extend(p.changes);
        out.skipped.extend(p.skipped);
        out.in_place.extend(p.in_place);
    }
    out
}

/// Adds one app's config to `targets`: apps that share a file and an install (Cursor's app and
/// CLI) are one target. False when the app's MCP format isn't supported yet.
pub fn add_target(
    targets: &mut Vec<Target>,
    app: String,
    path: PathBuf,
    key: String,
    format: &str,
    placement: Option<Placement>,
) -> bool {
    let Some(shape) = Shape::for_app(&app, format) else {
        return false;
    };
    if let Some(t) = targets
        .iter_mut()
        .find(|t| t.path == path && t.placement == placement)
    {
        t.apps.push(app);
        return true;
    }
    targets.push(Target {
        apps: vec![app],
        path,
        key,
        shape,
        placement,
    });
    true
}
