//! Agent apps (Stage 2 item 13): which agent apps are installed here, and what each one reads,
//! from the surface catalog (`catalog/surfaces.json`). A port of `scripts/surface-probe.py`, rule
//! for rule.
//!
//! **Read-only, and it never opens a config file.** It asks whether a path exists (and its size
//! or entry count), looks a command up on PATH, reads an app bundle's own `Info.plist` for its
//! version, and, only when asked, tries a TCP connection to a port on this machine without sending
//! or reading anything. Writing is the Surface installer's job, in Stage 3.

use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod chain;
#[cfg(test)]
mod chain_tests;
pub mod connect;
pub mod contract;
pub mod guard;
pub mod install;
pub mod instances;
#[cfg(test)]
mod instances_tests;
pub mod json_text;
pub mod obsidian;
pub mod rules;
pub mod wire;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The catalog, as shipped with the app.
pub const CATALOG: &str = include_str!("../../../catalog/surfaces.json");

/// This computer's operating system, in the catalog's words.
pub const OS: &str = if cfg!(target_os = "macos") {
    "macos"
} else if cfg!(windows) {
    "windows"
} else {
    "linux"
};

const APP_DIRS: [&str; 2] = ["/Applications", "~/Applications"];
const EXT_DIRS: [&str; 4] = [
    "~/.vscode/extensions",
    "~/.vscode-insiders/extensions",
    "~/.cursor/extensions",
    "~/.windsurf/extensions",
];

#[derive(Debug, Clone, Deserialize)]
pub struct Catalog {
    pub surfaces: Vec<Surface>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Surface {
    pub id: String,
    #[serde(default)]
    pub label: String,
    /// What sort of app: `cli`, `ide`, `desktop-chat`, `local-llm`, `human`…
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub detect: Vec<serde_json::Map<String, Value>>,
    #[serde(default)]
    pub reads: Vec<Read>,
}

/// A place an app reads.
#[derive(Debug, Clone, Deserialize)]
pub struct Read {
    pub level: String,
    #[serde(default = "any")]
    pub os: String,
    pub path: String,
    #[serde(default)]
    pub accepts: Vec<String>,
    pub format: String,
    #[serde(default)]
    pub limit_bytes: Option<u64>,
    /// `limit_bytes` covers every project file of this kind the app joins, not each one.
    #[serde(default)]
    pub limit_shared: bool,
    /// How the installer may write it: `file`, `merge`, `guided` or `never`.
    #[serde(default)]
    pub writable: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// For a merged config, the member it's merged into (`mcpServers`, `servers`, `mcp_servers`).
    #[serde(default)]
    pub key: Option<String>,
}

fn any() -> String {
    "any".to_owned()
}

/// One detection rule's answer.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Detection {
    /// The rule's kind: app, command, path, exe, extension or endpoint.
    pub kind: String,
    pub value: String,
    /// None when the rule wasn't tried (an endpoint without permission, or an unknown kind).
    pub found: Option<bool>,
    pub version: Option<String>,
    /// For an editor extension: the editors it's installed in.
    pub hosts: Vec<String>,
}

/// One read location, by existence and size only.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Location {
    pub level: String,
    pub path: String,
    pub accepts: Vec<String>,
    pub exists: bool,
    pub dir: bool,
    /// A file's size.
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
    /// A folder's entries.
    pub entries: Option<usize>,
    pub over_limit: bool,
}

/// One app on this computer.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct AgentApp {
    pub id: String,
    pub label: String,
    pub detected: bool,
    pub detect: Vec<Detection>,
    /// User and managed locations. Project locations are per workspace, so not here.
    pub locations: Vec<Location>,
}

/// Looks an environment variable up.
pub type Lookup = Box<dyn Fn(&str) -> Option<String>>;

/// Where to look: the home folder, and what to expand `~` and variables against.
pub struct Env {
    pub home: PathBuf,
    /// Variables for `$NAME`, `${NAME}` and `%NAME%`.
    pub var: Lookup,
    /// The folders on PATH.
    pub path: Vec<PathBuf>,
    /// Try connecting to localhost endpoints.
    pub endpoints: bool,
}

impl Env {
    /// This computer, as the signed-in user.
    pub fn here(endpoints: bool) -> Env {
        let home = directories::UserDirs::new()
            .map(|u| u.home_dir().to_path_buf())
            .unwrap_or_default();
        Env {
            home,
            var: Box::new(|k| std::env::var(k).ok()),
            path: std::env::var_os("PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default(),
            endpoints,
        }
    }

    /// `~` and environment variables, as Python's `expanduser` then `expandvars`.
    pub fn expand(&self, p: &str) -> PathBuf {
        let p = match p.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
                format!("{}{rest}", self.home.display())
            }
            _ => p.to_owned(),
        };
        let mut out = String::new();
        let chars: Vec<char> = p.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            let name_end = |from: usize, close: char| {
                chars[from..]
                    .iter()
                    .position(|&x| x == close)
                    .map(|n| from + n)
            };
            if c == '%'
                && cfg!(windows)
                && let Some(end) = name_end(i + 1, '%')
            {
                let name: String = chars[i + 1..end].iter().collect();
                if let Some(v) = (self.var)(&name) {
                    out.push_str(&v);
                    i = end + 1;
                    continue;
                }
            }
            if c == '$' {
                if chars.get(i + 1) == Some(&'{')
                    && let Some(end) = name_end(i + 2, '}')
                {
                    let name: String = chars[i + 2..end].iter().collect();
                    if let Some(v) = (self.var)(&name) {
                        out.push_str(&v);
                        i = end + 1;
                        continue;
                    }
                } else {
                    let len = chars[i + 1..]
                        .iter()
                        .take_while(|x| x.is_ascii_alphanumeric() || **x == '_')
                        .count();
                    if len > 0 {
                        let name: String = chars[i + 1..i + 1 + len].iter().collect();
                        if let Some(v) = (self.var)(&name) {
                            out.push_str(&v);
                            i += 1 + len;
                            continue;
                        }
                    }
                }
            }
            out.push(c);
            i += 1;
        }
        PathBuf::from(out)
    }

    /// Python's `shutil.which`: a file on PATH this user may run.
    fn which(&self, command: &str) -> bool {
        let exts: Vec<String> = if cfg!(windows) && Path::new(command).extension().is_none() {
            (self.var)("PATHEXT")
                .unwrap_or_else(|| ".COM;.EXE;.BAT;.CMD".into())
                .split(';')
                .map(str::to_owned)
                .collect()
        } else {
            vec![String::new()]
        };
        self.path.iter().any(|dir| {
            exts.iter().any(|ext| {
                let p = dir.join(format!("{command}{ext}"));
                p.is_file() && runnable(&p)
            })
        })
    }
}

#[cfg(unix)]
fn runnable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn runnable(_: &Path) -> bool {
    true
}

fn here(os: &str) -> bool {
    os == "any" || os == OS
}

/// Where app bundles are looked for: `/Applications` and `~/Applications`, or the folders in
/// `SY_APP_DIRS` (a PATH-style list) when it's set, so tests can use a fake home.
fn app_dirs(env: &Env) -> Vec<PathBuf> {
    match (env.var)("SY_APP_DIRS") {
        Some(v) if !v.is_empty() => std::env::split_paths(&v).collect(),
        _ => APP_DIRS.iter().map(|d| env.expand(d)).collect(),
    }
}

fn app_version(app: &Path) -> Option<String> {
    let v: plist::Value = plist::from_file(app.join("Contents/Info.plist")).ok()?;
    v.as_dictionary()?
        .get("CFBundleShortVersionString")?
        .as_string()
        .map(str::to_owned)
}

/// Only ever this computer.
fn port_open(url: &str) -> Option<bool> {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let authority = rest.split('/').next().unwrap_or("");
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.ends_with(']') || h.starts_with('[') => (h, p.parse().ok()?),
        _ => (authority, 80),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if !["localhost", "127.0.0.1", "::1"].contains(&host) {
        return None;
    }
    let ip = if host == "::1" { "[::1]" } else { "127.0.0.1" };
    let addr = format!("{ip}:{port}").parse().ok()?;
    Some(std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_ok())
}

fn detect(rule: &serde_json::Map<String, Value>, env: &Env) -> Detection {
    let text = |k: &str| rule.get(k).and_then(Value::as_str);
    let mut d = Detection {
        kind: String::new(),
        value: String::new(),
        found: None,
        version: None,
        hosts: vec![],
    };
    let mut set = |kind: &str, value: &str| {
        d.kind = kind.to_owned();
        d.value = value.to_owned();
    };
    if let Some(app) = text("app") {
        set("app", app);
        d.found = Some(false);
        for dir in app_dirs(env) {
            let p = dir.join(app);
            if p.is_dir() {
                d.found = Some(true);
                d.version = app_version(&p);
                break;
            }
        }
    } else if let Some(command) = text("command") {
        set("command", command);
        d.found = Some(env.which(command));
    } else if let Some(path) = text("path").or_else(|| text("exe")) {
        set(
            if text("path").is_some() {
                "path"
            } else {
                "exe"
            },
            path,
        );
        d.found = Some(env.expand(path).exists());
    } else if let Some(ext) = text("extension") {
        set("extension", ext);
        let prefix = format!("{}-", ext.to_lowercase());
        let mut hosts = Vec::new();
        for dir in EXT_DIRS {
            let dir = env.expand(dir);
            let hit = std::fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with(&prefix));
            if hit && let Some(host) = dir.parent().and_then(|p| p.file_name()) {
                hosts.push(host.to_string_lossy().into_owned());
            }
        }
        hosts.sort();
        hosts.dedup();
        d.found = Some(!hosts.is_empty());
        d.hosts = hosts;
    } else if let Some(url) = text("endpoint") {
        set("endpoint", url);
        if env.endpoints {
            d.found = port_open(url);
        }
    }
    d
}

/// Existence and size only. Never opens the file.
fn location(read: &Read, env: &Env) -> Location {
    let p = env.expand(&read.path);
    let meta = std::fs::metadata(&p).ok();
    let dir = meta.as_ref().is_some_and(std::fs::Metadata::is_dir);
    let bytes = meta
        .as_ref()
        .filter(|m| m.is_file())
        .map(std::fs::Metadata::len);
    Location {
        level: read.level.clone(),
        path: read.path.clone(),
        accepts: read.accepts.clone(),
        exists: meta.is_some(),
        dir,
        bytes,
        entries: dir.then(|| std::fs::read_dir(&p).map(|r| r.count()).unwrap_or(0)),
        over_limit: matches!((read.limit_bytes, bytes), (Some(l), Some(b)) if b > l),
    }
}

/// Every app in the catalog, as found on this computer.
pub fn probe(catalog: &Catalog, env: &Env) -> Vec<AgentApp> {
    catalog
        .surfaces
        .iter()
        .map(|s| {
            let detect: Vec<Detection> = s
                .detect
                .iter()
                .filter(|r| here(r.get("os").and_then(Value::as_str).unwrap_or("any")))
                .map(|r| detect(r, env))
                .collect();
            let locations = s
                .reads
                .iter()
                .filter(|r| here(&r.os) && r.format != "app-ui" && r.level != "project")
                .map(|r| location(r, env))
                .collect();
            AgentApp {
                id: s.id.clone(),
                label: s.label.clone(),
                detected: detect.iter().any(|d| d.found == Some(true)),
                detect,
                locations,
            }
        })
        .collect()
}

/// One detected app's user-level MCP config: the app, the file, the member its servers live in,
/// and the file's format. Only places the installer may merge into; never admin-managed ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpConfig {
    pub app: String,
    pub path: PathBuf,
    pub key: String,
    pub format: String,
}

/// Every user-level MCP config of the apps found on this computer (Stage 4, item 13).
pub fn mcp_configs(catalog: &Catalog, env: &Env) -> Vec<McpConfig> {
    mcp_configs_at(catalog, env, "user", None)
}

/// Every user-level MCP config, per install (item 14, D204): an app with instances listed gets
/// one config per instance, each in that instance's own folder, with the instance beside it; an
/// app without any is one install for every persona (`None`). A place an instance shares with the
/// usual install (outside the folder it replaces) is left out for it.
pub fn instance_mcp_configs(
    catalog: &Catalog,
    env: &Env,
    instances: &[instances::Instance],
) -> Vec<(McpConfig, Option<instances::Instance>)> {
    let mut out = vec![];
    for c in mcp_configs(catalog, env) {
        let mine: Vec<&instances::Instance> =
            instances.iter().filter(|i| i.surface() == c.app).collect();
        // The usual install, when it's listed as an instance, is that instance's alone.
        if instances::usual(instances, &c.app).is_none() {
            out.push((c.clone(), None));
        }
        for i in mine {
            if let Some(path) = i.place(env, &c.path)
                && (i.folder.is_none() || path != c.path)
            {
                out.push((McpConfig { path, ..c.clone() }, Some(i.clone())));
            }
        }
    }
    // A file another app shares with an instance (Cursor's CLI reads Cursor's file) is that
    // instance's too: one file can't serve two personas.
    let owned: Vec<(PathBuf, instances::Instance)> = out
        .iter()
        .filter_map(|(c, i)| Some((c.path.clone(), i.clone()?)))
        .collect();
    for (c, i) in &mut out {
        if i.is_none()
            && let Some((_, o)) = owned.iter().find(|(p, _)| *p == c.path)
        {
            *i = Some(o.clone());
        }
    }
    out
}

/// Every project-level MCP config (`.mcp.json`, `.cursor/mcp.json`, `.vscode/mcp.json`…) the
/// apps found on this computer read in the project at `root` (Stage 4, item 13).
pub fn project_mcp_configs(catalog: &Catalog, env: &Env, root: &Path) -> Vec<McpConfig> {
    mcp_configs_at(catalog, env, "project", Some(root))
}

fn mcp_configs_at(
    catalog: &Catalog,
    env: &Env,
    level: &str,
    root: Option<&Path>,
) -> Vec<McpConfig> {
    let found: Vec<String> = probe(catalog, env)
        .into_iter()
        .filter(|a| a.detected)
        .map(|a| a.id)
        .collect();
    catalog
        .surfaces
        .iter()
        .filter(|s| found.contains(&s.id))
        .flat_map(|s| {
            s.reads.iter().filter_map(move |r| {
                let ok = here(&r.os)
                    && r.level == level
                    && r.accepts.iter().any(|a| a == "mcp")
                    && r.writable.as_deref() == Some("merge");
                if !ok {
                    return None;
                }
                Some(McpConfig {
                    app: s.id.clone(),
                    path: match root {
                        Some(root) => root.join(&r.path),
                        None => env.expand(&r.path),
                    },
                    key: r.key.clone()?,
                    format: r.format.clone(),
                })
            })
        })
        .collect()
}

/// The shipped catalog.
pub fn catalog() -> Result<Catalog, String> {
    serde_json::from_str(CATALOG).map_err(|e| format!("catalog/surfaces.json: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(home: &Path) -> Env {
        let vars = [("APPDATA".to_owned(), format!("{}/AppData", home.display()))];
        Env {
            home: home.to_path_buf(),
            var: Box::new(move |k| vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())),
            path: vec![home.join("bin")],
            endpoints: false,
        }
    }

    #[test]
    fn expands_like_python() {
        let e = env(Path::new("/home/me"));
        assert_eq!(e.expand("~/.claude"), PathBuf::from("/home/me/.claude"));
        assert_eq!(e.expand("$APPDATA/x"), PathBuf::from("/home/me/AppData/x"));
        assert_eq!(
            e.expand("${APPDATA}/x"),
            PathBuf::from("/home/me/AppData/x")
        );
        assert_eq!(
            e.expand("$NOPE/x"),
            PathBuf::from("$NOPE/x"),
            "unknown stays"
        );
        assert_eq!(e.expand("~user/x"), PathBuf::from("~user/x"));
    }

    #[test]
    fn project_mcp_configs_sit_in_the_project_and_only_for_apps_found_here() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        std::fs::create_dir_all(h.join(".claude")).unwrap();
        let cat: Catalog = serde_json::from_str(r#"{"surfaces": [{"id": "claude-code", "label": "Claude Code",
          "detect": [{"os": "any", "path": "~/.claude"}],
          "reads": [{"level": "user", "os": "any", "path": "~/.claude.json", "accepts": ["mcp"], "format": "json", "writable": "merge", "key": "mcpServers"},
                    {"level": "project", "os": "any", "path": ".mcp.json", "accepts": ["mcp"], "format": "json", "writable": "merge", "key": "mcpServers"},
                    {"level": "project", "os": "any", "path": "CLAUDE.md", "accepts": ["rules"], "format": "markdown", "writable": "file"}]},
          {"id": "absent", "detect": [{"os": "any", "path": "~/.nope"}],
           "reads": [{"level": "project", "os": "any", "path": ".nope/mcp.json", "accepts": ["mcp"], "format": "json", "writable": "merge", "key": "servers"}]}]}"#).unwrap();
        let root = Path::new("/work/app");
        let p = project_mcp_configs(&cat, &env(h), root);
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(
            (p[0].app.as_str(), p[0].path.clone(), p[0].key.as_str()),
            ("claude-code", root.join(".mcp.json"), "mcpServers")
        );
        let u = mcp_configs(&cat, &env(h));
        assert_eq!(u.len(), 1);
        assert_eq!(u[0].path, h.join(".claude.json"));
    }

    #[test]
    fn detects_and_never_reads() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        std::fs::create_dir_all(h.join(".claude/skills/a")).unwrap();
        std::fs::write(h.join(".claude/CLAUDE.md"), "x".repeat(40)).unwrap();
        std::fs::create_dir_all(h.join(".cursor/extensions/anthropic.claude-code-1.0.0")).unwrap();
        std::fs::create_dir_all(h.join("bin")).unwrap();
        std::fs::write(h.join("bin/claude"), "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(h.join("bin/claude"), std::fs::Permissions::from_mode(0o755))
                .unwrap();
        }
        let cat: Catalog = serde_json::from_str(r#"{"surfaces": [{"id": "claude-code", "label": "Claude Code",
          "detect": [{"os": "any", "command": "claude"}, {"os": "any", "extension": "anthropic.claude-code"},
                     {"os": "any", "endpoint": "http://localhost:1"}, {"os": "plan9", "path": "~/x"}],
          "reads": [{"level": "user", "os": "any", "path": "~/.claude/CLAUDE.md", "accepts": ["rules"], "format": "markdown", "limit_bytes": 32},
                    {"level": "user", "os": "any", "path": "~/.claude/skills/", "accepts": ["skills"], "format": "skill-folder"},
                    {"level": "user", "os": "any", "path": "~/.missing", "format": "json"},
                    {"level": "project", "os": "any", "path": "AGENTS.md", "format": "markdown"}]},
          {"id": "absent", "detect": [{"os": "any", "command": "nope"}]}]}"#).unwrap();
        let apps = probe(&cat, &env(h));
        let a = &apps[0];
        assert!(a.detected);
        assert_eq!(a.detect.len(), 3, "the plan9 rule isn't for this system");
        assert_eq!(a.detect[1].hosts, [".cursor"]);
        assert_eq!(a.detect[2].found, None, "endpoints only when asked");
        assert_eq!(a.locations.len(), 3, "project locations are per workspace");
        assert_eq!(
            (a.locations[0].bytes, a.locations[0].over_limit),
            (Some(40), true)
        );
        assert_eq!(
            (a.locations[1].dir, a.locations[1].entries),
            (true, Some(1))
        );
        assert!(!a.locations[2].exists);
        assert!(!apps[1].detected);
        assert!(catalog().unwrap().surfaces.len() >= 39);
    }
}
