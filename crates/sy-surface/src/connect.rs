//! Connectors (Stage L item L5.2, plan 18 §6.2, D239, D266): `sy setup <surface>` wires an agent
//! app to Synapse, so each of its sessions registers with the hub and sees its notices at start.
//!
//! - **Hooks,** where an app has them: entries in the app's own hooks file that run `sy prime` at
//!   session start and `sy sessions hook <event>` after it. Each app's file has its own shape
//!   ([`Dialect`]). They are merged in as text ([`crate::json_text`]): every other byte of the file
//!   stays as the app wrote it.
//! - **Enforced or advised** (D266): an app whose hooks can stop a write (Claude Code's
//!   `PreToolUse`) is enforced; the others are advised, and the git pre-commit hook is their hard
//!   stop (L5.6).
//! - **The Surface installer does the writing** ([`crate::install`]): the plan is reviewed first,
//!   each write has a record (`merged-entry`, content `hooks`) and a backup, and uninstall puts the
//!   file back byte for byte while it is as Synapse left it. When the app has changed it since,
//!   uninstall takes out only Synapse's entries.
//! - **Every hook fails open** (LS11): if the hub can't be reached, the session goes on.
//!
//! Synapse's entries are known by what they run: `sy prime …` or `sy sessions hook …`.

use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::install::{InstallPlan, Planned, Skipped};
use crate::json_text::{items, members, push_item, remove_item, remove_member, set_member, top};
use crate::{Catalog, Env};

/// What a hook does on Synapse's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Event {
    /// `sy prime`: register with the hub and print the notice block.
    Start,
    /// A heartbeat while a person is there, and any paused writes.
    Prompt,
    /// Before a file write: a pause blocks it.
    PreTool,
    /// The agent stopped for now.
    Stop,
    /// The session ended; its claims are released.
    End,
}

impl Event {
    /// The event name `sy sessions hook` takes.
    pub fn hook_name(self) -> &'static str {
        match self {
            Event::Start => "session-start",
            Event::Prompt => "prompt",
            Event::PreTool => "pre-tool",
            Event::Stop => "stop",
            Event::End => "session-end",
        }
    }
}

/// How an app's hooks file is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    /// `{"hooks": {"<Event>": [{"matcher": …, "hooks": [{"type": "command", "command": …}]}]}}`
    /// (Claude Code, Codex).
    Grouped,
    /// `{"version": 1, "hooks": {"<event>": [{"command": …}]}}` (Cursor).
    Flat,
}

/// One app's hooks: its file's shape, which of its events run which of Synapse's, where its hook
/// input names the session, and whether a hook can stop a write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dialect {
    pub surface: &'static str,
    pub shape: Shape,
    /// The app's event, an optional tool matcher, and Synapse's event.
    pub events: &'static [(&'static str, Option<&'static str>, Event)],
    /// The hook input's members that hold the session id, first found wins.
    pub session_keys: &'static [&'static str],
    /// Put before the app's session id to make the hub's (`cc-…`).
    pub prefix: &'static str,
    /// A hook can stop a write here (D266): enforced. Otherwise advised.
    pub enforced: bool,
    /// Checked on a real device. The others follow the vendor's docs until someone checks them.
    pub verified: bool,
}

const EDITS: &str = "Edit|Write|MultiEdit|NotebookEdit";

/// The apps with a connector. Others are wired by their rules and MCP entry only, as advised.
pub const DIALECTS: &[Dialect] = &[
    Dialect {
        surface: "claude-code",
        shape: Shape::Grouped,
        events: &[
            ("SessionStart", None, Event::Start),
            ("UserPromptSubmit", None, Event::Prompt),
            ("PreToolUse", Some(EDITS), Event::PreTool),
            ("Stop", None, Event::Stop),
            ("SessionEnd", None, Event::End),
        ],
        session_keys: &["session_id"],
        prefix: "cc-",
        enforced: true,
        verified: true,
    },
    // Codex's file edits go through apply_patch, which its PreToolUse doesn't cover: advised.
    Dialect {
        surface: "codex",
        shape: Shape::Grouped,
        events: &[
            ("SessionStart", None, Event::Start),
            ("UserPromptSubmit", None, Event::Prompt),
            ("Stop", None, Event::Stop),
        ],
        session_keys: &["session_id", "thread_id"],
        prefix: "cx-",
        enforced: false,
        verified: false,
    },
    Dialect {
        surface: "cursor",
        shape: Shape::Flat,
        events: &[
            ("sessionStart", None, Event::Start),
            ("beforeSubmitPrompt", None, Event::Prompt),
            ("stop", None, Event::Stop),
        ],
        session_keys: &["conversation_id", "session_id"],
        prefix: "cu-",
        enforced: false,
        verified: false,
    },
];

/// How Synapse's pauses reach an app's sessions (D266): `enforced` when its hooks can stop a
/// write, else `advised` (a warning, with the git commit guard as the hard stop). Apps with no
/// connector are advised.
pub fn coordination(surface: &str) -> &'static str {
    if dialect(surface).is_some_and(|d| d.enforced) {
        "enforced"
    } else {
        "advised"
    }
}

/// The connector for an app, if it has one.
pub fn dialect(surface: &str) -> Option<&'static Dialect> {
    DIALECTS.iter().find(|d| d.surface == surface)
}

impl Dialect {
    /// The hub's id for the session a hook input is about.
    pub fn session_id(&self, input: &Value) -> Option<String> {
        let sid = self
            .session_keys
            .iter()
            .find_map(|k| input[*k].as_str().filter(|s| !s.is_empty()))?;
        Some(format!(
            "{}{}",
            self.prefix,
            sid.chars().take(36).collect::<String>()
        ))
    }

    /// What a hook prints for `event`, in the app's terms: plain text goes into the session's
    /// context for the grouped apps; Cursor reads JSON.
    pub fn output(&self, event: Event, text: &str) -> String {
        match (self.shape, event) {
            (Shape::Grouped, _) => text.to_owned(),
            (Shape::Flat, Event::Start) if text.is_empty() => String::new(),
            (Shape::Flat, Event::Start) => json!({ "additional_context": text }).to_string(),
            (Shape::Flat, Event::Prompt) => json!({ "continue": true }).to_string(),
            (Shape::Flat, _) => String::new(),
        }
    }

    /// The command one of the app's events runs.
    pub fn command(&self, event: Event, sy: &Path, workspace: &Path) -> String {
        let sy = quote(&sy.display().to_string());
        match event {
            Event::Start => format!(
                "{sy} prime {} {} --hook",
                self.surface,
                quote(&workspace.display().to_string())
            ),
            e => format!(
                "{sy} sessions hook {} --surface {}",
                e.hook_name(),
                self.surface
            ),
        }
    }

    /// The entry for one of the app's events.
    fn entry(&self, matcher: Option<&str>, command: &str) -> Value {
        match self.shape {
            Shape::Grouped => {
                let hook = json!([{ "type": "command", "command": command, "timeout": 30 }]);
                match matcher {
                    Some(m) => json!({ "matcher": m, "hooks": hook }),
                    None => json!({ "hooks": hook }),
                }
            }
            Shape::Flat => json!({ "command": command }),
        }
    }
}

/// A word for the shell the app runs hooks with.
pub(crate) fn quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-:+@%".contains(c))
    {
        return s.to_owned();
    }
    if cfg!(windows) {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Whether a hook command is Synapse's: it runs a program named `sy` with `prime` or
/// `sessions hook`.
pub fn is_ours(command: &str) -> bool {
    let (program, rest) = match command.strip_prefix(['\'', '"']) {
        Some(q) => {
            let close = command.as_bytes()[0] as char;
            match q.find(close) {
                Some(i) => (&q[..i], &q[i + 1..]),
                None => return false,
            }
        }
        None => command.split_once(' ').unwrap_or((command, "")),
    };
    let name = program
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(program)
        .trim_end_matches(".exe");
    let rest = rest.trim_start();
    name == "sy" && (rest.starts_with("prime ") || rest.starts_with("sessions hook "))
}

/// Whether one item of an event's list is Synapse's.
fn item_is_ours(v: &Value) -> bool {
    let commands: Vec<&str> = match v.get("hooks").and_then(Value::as_array) {
        Some(hooks) => hooks.iter().filter_map(|h| h["command"].as_str()).collect(),
        None => v["command"].as_str().into_iter().collect(),
    };
    !commands.is_empty() && commands.iter().all(|c| is_ours(c))
}

/// The open brace of the `hooks` object, adding an empty one when the file has none.
fn hooks_open(text: &str) -> Result<(String, usize), String> {
    let t = top(text)?;
    let (ms, _) = members(text, t)?;
    if let Some(m) = ms.iter().find(|m| m.key == "hooks") {
        if text.as_bytes()[m.value.0] != b'{' {
            return Err("its hooks isn't an object".into());
        }
        return Ok((text.to_owned(), m.value.0));
    }
    let with = set_member(text, t, "hooks", &json!({}))?;
    hooks_open(&with)
}

/// The text with Synapse's entries in place for every event of `d`: added where missing, an older
/// one of ours (another `sy`, other arguments) replaced, everything else untouched.
pub fn with_hooks(text: &str, d: &Dialect, sy: &Path, workspace: &Path) -> Result<String, String> {
    let mut work = if text.trim().is_empty() {
        match d.shape {
            Shape::Grouped => "{}\n".to_owned(),
            Shape::Flat => "{\n  \"version\": 1\n}\n".to_owned(),
        }
    } else {
        text.to_owned()
    };
    for (event, matcher, ours) in d.events {
        let want = d.entry(*matcher, &d.command(*ours, sy, workspace));
        let (w, open) = hooks_open(&work)?;
        work = w;
        let (ms, _) = members(&work, open)?;
        let Some(m) = ms.iter().find(|m| m.key == *event) else {
            work = set_member(&work, open, event, &json!([want]))?;
            continue;
        };
        let at = m.value.0;
        let (its, _) = items(&work, at).map_err(|_| format!("its hooks.{event} isn't a list"))?;
        let values: Vec<Value> = its
            .iter()
            .map(|&(a, b)| serde_json::from_str(&work[a..b]).unwrap_or(Value::Null))
            .collect();
        if values.contains(&want) {
            continue;
        }
        // An older entry of ours for this event (the same matcher) gives way to the new one.
        for (n, v) in values.iter().enumerate().rev() {
            if item_is_ours(v) && v.get("matcher").and_then(Value::as_str) == *matcher {
                work = remove_item(&work, at, n)?;
            }
        }
        work = push_item(&work, at, &want)?;
    }
    Ok(work)
}

/// The text with every entry of Synapse's taken out, and an event list or `hooks` object left
/// empty by that taken out too.
pub fn without_hooks(text: &str) -> Result<String, String> {
    let mut work = text.to_owned();
    let t = top(&work)?;
    let (ms, _) = members(&work, t)?;
    let Some(h) = ms.iter().find(|m| m.key == "hooks") else {
        return Ok(work);
    };
    if work.as_bytes()[h.value.0] != b'{' {
        return Ok(work);
    }
    let events: Vec<String> = members(&work, h.value.0)?
        .0
        .into_iter()
        .map(|m| m.key)
        .collect();
    for event in events {
        let (_, open) = hooks_open(&work)?;
        let (ms, _) = members(&work, open)?;
        let Some(m) = ms.iter().find(|m| m.key == event) else {
            continue;
        };
        let at = m.value.0;
        let Ok((its, _)) = items(&work, at) else {
            continue;
        };
        let ours: Vec<usize> = its
            .iter()
            .enumerate()
            .filter(|(_, (a, b))| {
                serde_json::from_str::<Value>(&work[*a..*b]).is_ok_and(|v| item_is_ours(&v))
            })
            .map(|(n, _)| n)
            .collect();
        if ours.is_empty() {
            continue;
        }
        let all = ours.len() == its.len();
        for n in ours.into_iter().rev() {
            work = remove_item(&work, at, n)?;
        }
        if all {
            let (_, open) = hooks_open(&work)?;
            work = remove_member(&work, open, &event)?;
        }
    }
    let (_, open) = hooks_open(&work)?;
    if members(&work, open)?.0.is_empty() {
        let t = top(&work)?;
        work = remove_member(&work, t, "hooks")?;
    }
    Ok(work)
}

/// Whether every one of `d`'s events has an entry of Synapse's in the text.
pub fn has_hooks(text: &str, d: Option<&Dialect>) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    let hooks = &v["hooks"];
    let has = |event: &str| {
        hooks[event]
            .as_array()
            .is_some_and(|a| a.iter().any(item_is_ours))
    };
    match d {
        Some(d) => d.events.iter().all(|(e, _, _)| has(e)),
        None => hooks.as_object().is_some_and(|o| o.keys().any(|e| has(e))),
    }
}

/// What's left after taking Synapse's entries out holds nothing of anyone's: `{}`, or Cursor's
/// `{"version": 1}` alone.
pub fn nothing_else(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|v| {
        v.as_object()
            .is_some_and(|o| o.iter().all(|(k, v)| k == "version" && v == &json!(1)))
    })
}

/// Where an app reads its user-level hooks.
fn hooks_file(catalog: &Catalog, surface: &str, env: &Env) -> Option<(String, std::path::PathBuf)> {
    let s = catalog.surfaces.iter().find(|s| s.id == surface)?;
    s.reads
        .iter()
        .find(|r| {
            (r.os == "any" || r.os == crate::OS)
                && r.level == "user"
                && r.accepts.iter().any(|a| a == "hooks")
                && r.writable.as_deref() == Some("merge")
                && r.format == "json"
        })
        .map(|r| (r.path.clone(), env.expand(&r.path)))
}

/// What `sy setup <surface>` would do, for the review: the Surface installer's plan for the app
/// (its rules block; no skills), with the hooks write added where the app has a connector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Setup {
    pub plan: InstallPlan,
    /// The app has a connector here (hooks Synapse writes).
    pub connector: bool,
    /// A hook can stop a write (D266). False: advised.
    pub enforced: bool,
    /// The connector's hook format was checked on a device.
    pub verified: bool,
    /// The app's events Synapse hooks, in order.
    pub events: Vec<String>,
}

/// Plans one app's wiring. Writes nothing; [`crate::install::apply`] writes the plan.
pub fn plan(
    catalog: &Catalog,
    surface: &str,
    env: &Env,
    workspace: &Path,
    sy: &Path,
    records: &[crate::install::Record],
) -> Result<Setup, String> {
    let mut plan = crate::install::plan(catalog, surface, env, workspace, &[], records)?;
    // The installer leaves hooks and MCP entries to the connector; say what happens to each here.
    plan.skipped
        .retain(|s| !s.why.starts_with("settings, hooks and MCP entries"));
    let Some(d) = dialect(surface) else {
        plan.skipped.push(Skipped {
            path: "hooks".to_owned(),
            why: "no connector for this app yet: it joins as advised, through its rules and its MCP entry"
                .to_owned(),
        });
        return Ok(Setup {
            plan,
            connector: false,
            enforced: false,
            verified: false,
            events: vec![],
        });
    };
    let events = d.events.iter().map(|(e, _, _)| (*e).to_owned()).collect();
    let Some((raw, path)) = hooks_file(catalog, surface, env) else {
        plan.skipped.push(Skipped {
            path: "hooks".to_owned(),
            why: "the catalog lists no hooks file Synapse may merge into on this system".to_owned(),
        });
        return Ok(Setup {
            plan,
            connector: false,
            enforced: false,
            verified: d.verified,
            events,
        });
    };
    let before = std::fs::read(&path).ok();
    let text = before
        .as_deref()
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();
    match with_hooks(&text, d, sy, workspace) {
        Err(e) => plan.skipped.push(Skipped {
            path: path.display().to_string(),
            why: format!("{e}; left alone ({raw})"),
        }),
        Ok(after) if before.as_deref() == Some(after.as_bytes()) => plan.skipped.push(Skipped {
            path: path.display().to_string(),
            why: "already in place".to_owned(),
        }),
        Ok(after) => {
            let shown = d
                .events
                .iter()
                .map(|(e, _, ev)| format!("{e}: {}\n", d.command(*ev, sy, workspace)))
                .collect();
            plan.writes.push(Planned {
                path: path.display().to_string(),
                level: "user".to_owned(),
                mode: "merged-entry".to_owned(),
                content: vec!["hooks".to_owned()],
                before,
                after: after.into_bytes(),
                shown,
            });
        }
    }
    Ok(Setup {
        plan,
        connector: true,
        enforced: d.enforced,
        verified: d.verified,
        events,
    })
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
