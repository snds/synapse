//! Looking inside a repository before anything is added from it (integrations plan, 2026-12-27):
//! what it holds that an agent could use, and what the checks found. It only reads files. Nothing
//! in the repository runs, nothing is installed, and nothing is connected.
//!
//! - **More than items.** [`crate::scan`] finds what the workspace can adopt: skills, plugins,
//!   agents, commands, hooks, MCP servers, rules. A repository that ships packages, a command-line
//!   tool, or docs has none of those, so it used to look empty. [`look`] lists these parts too.
//! - **Companions.** A README often says its agent skill lives in another repository
//!   (`npx skills add owner/repo`). One under the same owner is read too; one under another owner
//!   is only named, because nothing says the two makers know each other.
//! - **Each part has a group**, by what using it does: read, change files, run code, or send. A
//!   part nobody can place mechanically goes in the most cautious group that fits.
//! - **Some answers are online** ([`online`]): whether the published packages come from this
//!   repository, whether the version people would get has a known security problem, and whether the
//!   repository is archived or quiet. They go to npm, PyPI, OSV and GitHub, which see only public
//!   package and repository names.
//! - **Checks say what they saw.** Each has a state and the files behind it. One that can't be
//!   answered from the files is [`State::Unknown`], never a pass.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use sy_model::sources::ItemKind;

use self::rate::{Rating, Reason};
use crate::adopt::hidden;
use crate::catalog::licence;
use crate::scan::{Options, scan};
use crate::tree::{self, Where};
use crate::{Context, Item};

mod online;
pub mod rate;

pub use sy_model::sources::integration::{Group, PartKind};

/// The most files and folders one look walks.
const MAX_ENTRIES: usize = 50_000;

/// The most companion repositories one look reads.
const MAX_COMPANIONS: usize = 3;

/// One thing inside a repository that an agent could use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    /// Its name in this look, and in the integration when it is added, such as `skill-openui`.
    pub id: String,
    pub kind: PartKind,
    pub group: Group,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Its folder or file, relative to the repository it is in.
    pub path: String,
    /// The companion repository it is in; none for the one looked at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Where it is published: `npm:<name>` or `pypi:<name>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    /// Where a hosted connection answers. One without it runs on this device.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The commands a tool adds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
    /// Its own licence, as an SPDX expression, `NOASSERTION` or `NONE`.
    pub licence: String,
    /// How risky it is, by what its files show.
    pub rating: Rating,
    /// Why, with the proof, the worst first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<Reason>,
    /// Why it starts left out, from its reasons; none for most.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<Flag>,
}

/// Something wrong with one part. It is left out, and the rest of the repository can be added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flag {
    pub why: Why,
    /// Where it was seen, one each.
    pub seen: Vec<String>,
    /// Whether the person may add it anyway. A clear risk is only ever added as a locked copy
    /// ([`Part::lock`]).
    pub can: bool,
    /// Whether a clear risk may be added as a locked copy. One that hides instructions may not:
    /// reading it is the harm, and no lock helps with that.
    pub lock: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Its files have text a person can't see.
    Hidden,
    /// Something else that isn't safe, or that couldn't be read ([`rate::What`]).
    Security,
}

impl Part {
    /// The yes that adds this part though it is flagged, in [`crate::integrate::Add::consent`].
    pub fn anyway(id: &str) -> String {
        format!("{id}/anyway")
    }

    /// The yes that adds a clear risk as a locked copy, in [`crate::integrate::Add::consent`].
    pub fn lock(id: &str) -> String {
        format!("{id}/locked")
    }

    /// Adds these reasons, and everything that follows from them.
    fn told(&mut self, more: Vec<Reason>) {
        self.reasons.extend(more);
        self.reasons.sort_by_key(|r| std::cmp::Reverse(r.rating));
        self.rating = rate::worst(&self.reasons);
        let hidden = self.reasons.iter().any(|r| r.what.hidden());
        self.flag = (self.rating != Rating::NoConcern).then(|| Flag {
            why: if hidden { Why::Hidden } else { Why::Security },
            seen: self.reasons.iter().map(Reason::told).collect(),
            can: self.rating != Rating::ClearRisk,
            lock: self.rating == Rating::ClearRisk
                && !self
                    .reasons
                    .iter()
                    .any(|r| r.rating == Rating::ClearRisk && r.what.hidden()),
        });
    }

    fn never(&self) -> bool {
        self.flag.as_ref().is_some_and(|f| !f.can)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Ok,
    /// Something to know before adding.
    Warn,
    /// Nothing in it can be added.
    Stop,
    /// The files don't say.
    Unknown,
}

/// What a check looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckId {
    /// It holds a part an agent can use.
    Usable,
    /// Its packages name this repository as their home.
    Maker,
    /// It isn't archived, retired or left alone for years.
    Alive,
    Licence,
    /// Every file that matters could be read.
    Complete,
    /// It says it works on this kind of computer.
    WorksHere,
    /// No text a person can't see.
    Hidden,
    /// No known security problem in the versions people would get.
    Security,
    /// What runs by itself, or during an install.
    RunsByItself,
    /// Whether it mentions a key or a sign-in.
    Account,
    /// Whether it reports usage to its maker.
    Tracking,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub id: CheckId,
    pub state: State,
    /// What was seen, one fact each. For the log and for a details view.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seen: Vec<String>,
}

/// Another repository this one points to for its skills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Companion {
    pub location: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Whether it was read. One under another owner isn't, and one that failed says why.
    pub read: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What is inside a repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Look {
    pub location: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub licence: String,
    pub parts: Vec<Part>,
    /// What its packages say they are about, the most common first.
    #[serde(skip)]
    pub keywords: Vec<String>,
    pub companions: Vec<Companion>,
    pub checks: Vec<Check>,
    /// Whether it can be added: no check says stop.
    pub can_add: bool,
}

/// Repository names that say what is inside and not whose it is.
const PLAIN: &[&str] = &[
    "agents", "commands", "hooks", "mcp", "plugins", "prompts", "rules", "skills", "tools",
];

/// What a repository is called: its own name, with its maker's when that alone says little.
fn titled(owner: &str, repo: &str) -> String {
    if !PLAIN.contains(&repo.to_ascii_lowercase().as_str()) {
        return repo.to_owned();
    }
    let mut c = owner.chars();
    let first = c.next().map(|x| x.to_uppercase().to_string());
    format!("{}{} {repo}", first.unwrap_or_default(), c.as_str())
}

/// Looks inside the repository or folder at `location`.
pub fn look(location: &str, git_ref: Option<&str>, cx: &Context) -> Result<Look, String> {
    let at = Where::of(location, cx)?;
    let (root, commit, _held) = open(&at, git_ref, cx)?;
    let mut f = Found::default();
    read_tree(&root, None, &mut f);
    let home = match &at {
        // A local clone belongs where it was cloned from.
        Where::Git(url) => {
            owner_repo(url).or_else(|| tree::origin(Path::new(url)).and_then(|o| owner_repo(&o)))
        }
        Where::Folder(_) => None,
    };
    let mut companions = Vec::new();
    for c in companions_in(&f.readme, home.as_deref()) {
        companions.push(companion(c, home.as_deref(), cx, &mut f));
    }
    let name = f
        .title
        .clone()
        .or_else(|| {
            let (owner, repo) = home.as_deref()?.split_once('/')?;
            Some(titled(owner, repo))
        })
        .unwrap_or_else(|| leaf(location.trim_end_matches('/')).to_owned());
    let own = licence::detect(&root, ".").spdx;
    f.parts
        .sort_by(|a, b| (a.kind, &a.name, &a.path).cmp(&(b.kind, &b.name, &b.path)));
    let mut taken = std::collections::BTreeSet::new();
    for p in &mut f.parts {
        let base = crate::slug(&format!("{}-{}", p.kind.as_str(), p.name));
        let mut id = base.clone();
        let mut n = 2;
        while !taken.insert(id.clone()) {
            // Two digits and a hyphen always fit in a slug's 64.
            let tail = format!("-{n}");
            id = format!("{}{tail}", &base[..base.len().min(64 - tail.len())]);
            n += 1;
        }
        p.id = id;
    }
    let asked = online::ask(&f.parts, home.as_deref(), cx.http.as_ref());
    // The version people would get, which the file here can be ahead of.
    for p in &mut f.parts {
        let id = p.published.as_deref();
        if let Some(got) = asked.published.iter().find(|g| Some(g.id.as_str()) == id) {
            p.version = Some(got.version.clone());
        }
    }
    flag_packages(&mut f.parts, &asked);
    let checks = checks(&f, home.as_deref(), &own, &asked);
    let can_add = checks.iter().all(|c| c.state != State::Stop);
    Ok(Look {
        location: location.trim().to_owned(),
        commit,
        name,
        description: f.about,
        licence: own,
        parts: f.parts,
        keywords: common(&f.keywords),
        companions,
        checks,
        can_add,
    })
}

/// Each keyword once, the most common first.
fn common(all: &[String]) -> Vec<String> {
    let mut seen: Vec<(&String, usize)> = Vec::new();
    for k in all {
        match seen.iter_mut().find(|(x, _)| *x == k) {
            Some((_, n)) => *n += 1,
            None => seen.push((k, 1)),
        }
    }
    seen.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    seen.into_iter().map(|(k, _)| k.clone()).collect()
}

type Opened = (std::path::PathBuf, Option<String>, Option<tree::Held>);

fn open(at: &Where, git_ref: Option<&str>, cx: &Context) -> Result<Opened, String> {
    Ok(match at {
        Where::Folder(p) => (p.clone(), None, None),
        Where::Git(url) => {
            let co = tree::checkout(url, git_ref, cx)?;
            (co.root, Some(co.commit), Some(co.held))
        }
    })
}

/// What reading the trees gathered.
#[derive(Default)]
struct Found {
    title: Option<String>,
    about: Option<String>,
    readme: String,
    parts: Vec<Part>,
    keywords: Vec<String>,
    /// The home each package names for itself: its name, then the address.
    homes: Vec<(String, String)>,
    /// What a package's own `os` list says: `name: darwin, linux`.
    systems: Vec<(String, Vec<String>)>,
    installs: Vec<String>,
    hidden_docs: Vec<String>,
    accounts: BTreeSet<String>,
    tracking: BTreeSet<String>,
    left_out: Vec<String>,
}

/// Folders whose packages aren't what the repository ships.
const NOT_SHIPPED: &[&str] = &[
    "examples",
    "example",
    "templates",
    "template",
    "test",
    "tests",
    "__tests__",
    "fixtures",
    "benchmarks",
    "docs",
    "website",
];

const SKIPPED: &[&str] = &[".git", "node_modules", "dist", "build", "target", ".venv"];

fn read_tree(root: &Path, from: Option<&str>, f: &mut Found) {
    let opts = Options {
        plugins: true,
        ..Options::default()
    };
    let found = scan(root, ".", &opts);
    f.left_out.extend(found.notes);
    for i in &found.items {
        item(root, i, from, f);
    }
    if from.is_some() {
        // A companion is read for the skills the README sent us there for.
        return;
    }
    let mut budget = MAX_ENTRIES;
    walk(root, "", f, &mut budget);
    if budget == 0 {
        f.left_out
            .push(format!("cut short after {MAX_ENTRIES} files and folders"));
    }
    f.readme = read(&root.join("README.md")).unwrap_or_default();
    for (names, kind, name) in [
        (["docs", "doc"], PartKind::Docs, "Docs"),
        (["examples", "example"], PartKind::Examples, "Examples"),
    ] {
        if let Some(d) = names.iter().find(|d| root.join(d).is_dir()) {
            f.parts.push(Part {
                id: String::new(),
                kind,
                group: kind.group(),
                name: name.to_owned(),
                description: None,
                version: None,
                path: (*d).to_owned(),
                from: None,
                published: None,
                url: None,
                commands: Vec::new(),
                licence: licence::detect(root, d).spdx,
                rating: Rating::NoConcern,
                reasons: Vec::new(),
                flag: None,
            });
        }
    }
}

/// An item the scan found, as a part.
fn item(root: &Path, i: &Item, from: Option<&str>, f: &mut Found) {
    let kind = match i.kind {
        ItemKind::Skill => PartKind::Skill,
        ItemKind::Agent => PartKind::Agent,
        ItemKind::Command => PartKind::Command,
        ItemKind::Rule => PartKind::Rule,
        ItemKind::Hook => PartKind::Hook,
        ItemKind::McpServer => PartKind::Connection,
        // A plugin's own parts are listed one by one; a harness is a workspace's own file.
        _ => return,
    };
    let at = root.join(i.bytes_at());
    if kind == PartKind::Hook {
        f.installs.push(format!("{}: a hook", i.path));
    }
    let mut part = Part {
        id: String::new(),
        kind,
        group: kind.group(),
        name: i.name.clone(),
        description: i.description.clone(),
        version: i.version.clone(),
        path: i.path.clone(),
        from: from.map(str::to_owned),
        published: None,
        url: (kind == PartKind::Connection)
            .then(|| only_url(&at))
            .flatten(),
        commands: Vec::new(),
        licence: licence::detect(root, i.bytes_at()).spdx,
        rating: Rating::NoConcern,
        reasons: Vec::new(),
        flag: None,
    };
    part.told(rate::rate(&at, i.bytes_at()));
    f.parts.push(part);
}

/// One line can hold many of the same, and says it once.
fn note(all: &mut Vec<String>, seen: String) {
    if all.last() != Some(&seen) {
        all.push(seen);
    }
}

fn walk(root: &Path, rel: &str, f: &mut Found, budget: &mut usize) {
    let here = root.join(rel);
    let all = entries(&here);
    let shipped = !rel.split('/').any(|p| NOT_SHIPPED.contains(&p));
    for (name, is_dir) in all {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let path = join(rel, &name);
        if is_dir {
            if !SKIPPED.contains(&name.as_str()) {
                walk(root, &path, f, budget);
            }
            continue;
        }
        match name.as_str() {
            "package.json" if shipped => npm(root, rel, &path, f),
            "pyproject.toml" if shipped => python(root, rel, &path, f),
            "server.json" if shipped => server(root, rel, &path, f),
            "README.md" if shipped => signs(&root.join(&path), &path, f),
            _ if !shipped && (name.ends_with(".md") || name.ends_with(".mdx")) => {
                // Docs are read as reference, so hidden text there is told, not refused.
                if let Some(t) = read(&root.join(&path)) {
                    for h in hidden::scan(&path, &t) {
                        note(&mut f.hidden_docs, format!("{path}:{}: {}", h.line, h.name));
                    }
                }
            }
            _ => {}
        }
    }
}

fn npm(root: &Path, dir: &str, path: &str, f: &mut Found) {
    let Some(v) = read(&root.join(path)).and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        f.left_out.push(format!("{path} doesn't read as JSON"));
        return;
    };
    let text = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    if dir.is_empty() {
        f.title = f.title.take().or_else(|| text("displayName"));
        f.about = text("description");
        // An unscoped private root is a monorepo's own name, which people read as its title.
        if f.title.is_none() && v.get("private").and_then(Value::as_bool) == Some(true) {
            f.title = text("name").filter(|n| n.chars().any(char::is_uppercase));
        }
    }
    let Some(name) = text("name") else { return };
    // A private package is never published, so nobody can install it.
    if v.get("private").and_then(Value::as_bool) == Some(true) {
        return;
    }
    let commands: Vec<String> = match v.get("bin") {
        Some(Value::String(_)) => vec![leaf(&name).to_owned()],
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => Vec::new(),
    };
    // `mcpName` is how a package tells the MCP registry it is a server.
    let kind = if v.get("mcpName").is_some() {
        PartKind::Connection
    } else if commands.is_empty() {
        PartKind::Package
    } else {
        PartKind::Tool
    };
    let home = match v.get("repository") {
        Some(Value::String(s)) => Some(s.clone()),
        Some(r) => r.get("url").and_then(Value::as_str).map(str::to_owned),
        None => None,
    };
    if let Some(h) = home {
        f.homes.push((name.clone(), h));
    }
    let words = v.get("keywords").and_then(Value::as_array);
    let words = words.into_iter().flatten().filter_map(Value::as_str);
    f.keywords.extend(words.map(str::to_owned));
    if let Some(os) = v.get("os").and_then(Value::as_array) {
        let os = os
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        f.systems.push((name.clone(), os));
    }
    for s in ["preinstall", "install", "postinstall"] {
        if let Some(run) = v.pointer(&format!("/scripts/{s}")).and_then(Value::as_str) {
            f.installs.push(format!("{name}: {s} runs {run}"));
        }
    }
    let detected = licence::detect(root, if dir.is_empty() { "." } else { dir }).spdx;
    f.parts.push(Part {
        id: String::new(),
        kind,
        group: kind.group(),
        description: text("description"),
        version: text("version"),
        path: if dir.is_empty() { "." } else { dir }.to_owned(),
        from: None,
        published: Some(format!("npm:{name}")),
        url: None,
        name,
        commands,
        // What the package states wins over the repository's: it is what ships in it.
        licence: text("license").unwrap_or(detected),
        rating: Rating::NoConcern,
        reasons: Vec::new(),
        flag: None,
    });
}

fn python(root: &Path, dir: &str, path: &str, f: &mut Found) {
    let Some(v) = read(&root.join(path)).and_then(|t| toml::from_str::<toml::Value>(&t).ok())
    else {
        f.left_out.push(format!("{path} doesn't read as TOML"));
        return;
    };
    let Some(p) = v.get("project") else { return };
    let text = |k: &str| {
        p.get(k)
            .and_then(toml::Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
    };
    let Some(name) = text("name") else { return };
    // PyPI's own way to say "never publish this".
    let private = p
        .get("classifiers")
        .and_then(toml::Value::as_array)
        .is_some_and(|c| {
            c.iter()
                .filter_map(toml::Value::as_str)
                .any(|c| c.starts_with("Private ::"))
        });
    if private {
        return;
    }
    let commands: Vec<String> = p
        .get("scripts")
        .and_then(toml::Value::as_table)
        .map(|t| t.keys().cloned().collect())
        .unwrap_or_default();
    if let Some(urls) = p.get("urls").and_then(toml::Value::as_table) {
        let home = urls.iter().find(|(k, _)| {
            ["repository", "source", "source code", "github"]
                .contains(&k.to_ascii_lowercase().as_str())
        });
        if let Some(h) = home.and_then(|(_, u)| u.as_str()) {
            f.homes.push((name.clone(), h.to_owned()));
        }
    }
    let kind = if commands.is_empty() {
        PartKind::Package
    } else {
        PartKind::Tool
    };
    let detected = licence::detect(root, if dir.is_empty() { "." } else { dir }).spdx;
    f.parts.push(Part {
        id: String::new(),
        kind,
        group: kind.group(),
        description: text("description"),
        version: text("version"),
        path: if dir.is_empty() { "." } else { dir }.to_owned(),
        from: None,
        published: Some(format!("pypi:{name}")),
        url: None,
        name,
        commands,
        licence: text("license").unwrap_or(detected),
        rating: Rating::NoConcern,
        reasons: Vec::new(),
        flag: None,
    });
}

/// An MCP registry manifest. Any other `server.json` is somebody's own config.
fn server(root: &Path, dir: &str, path: &str, f: &mut Found) {
    let Some(v) = read(&root.join(path)).and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return;
    };
    let schema = v.get("$schema").and_then(Value::as_str).unwrap_or("");
    if !schema.contains("modelcontextprotocol") {
        return;
    }
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    let Some(name) = text("title").or_else(|| text("name")) else {
        return;
    };
    f.parts.push(Part {
        id: String::new(),
        kind: PartKind::Connection,
        group: PartKind::Connection.group(),
        name,
        description: text("description"),
        version: text("version"),
        path: path.to_owned(),
        from: None,
        published: None,
        url: remote_url(&v),
        commands: Vec::new(),
        licence: licence::detect(root, if dir.is_empty() { "." } else { dir }).spdx,
        rating: Rating::NoConcern,
        reasons: Vec::new(),
        flag: None,
    });
}

/// A hosted connection's address: https, on a named host, with nothing to fill in and no sign-in
/// in it. Anything else isn't one an app can open for the person.
fn hosted(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split('/').next()?;
    let plain =
        !rest.contains(['{', '}', '$', '@', '?', '#', '\\']) && !rest.contains(char::is_whitespace);
    (plain && host.contains('.') && url.len() <= 2048).then(|| url.to_owned())
}

/// An MCP registry manifest's first hosted address.
fn remote_url(v: &Value) -> Option<String> {
    let remotes = v.get("remotes")?.as_array()?;
    // The older `sse` way of answering is left out: apps speak the current one.
    let mut now = remotes
        .iter()
        .filter(|r| r.get("type").and_then(Value::as_str) == Some("streamable-http"));
    now.find_map(|r| hosted(r.get("url")?.as_str()?))
}

/// The address in a `.mcp.json` that lists one server. With several, no single one is the part's.
fn only_url(file: &Path) -> Option<String> {
    let v: Value = serde_json::from_str(&read(file)?).ok()?;
    let servers = v.get("mcpServers").unwrap_or(&v).as_object()?;
    let one = servers.values().next().filter(|_| servers.len() == 1)?;
    hosted(one.get("url")?.as_str()?)
}

/// What a README says about keys, sign-ins and usage reports.
fn signs(file: &Path, path: &str, f: &mut Found) {
    let Some(t) = read(file) else { return };
    for (n, line) in t.lines().enumerate() {
        let l = line.to_ascii_lowercase();
        if [
            "api key",
            "api-key",
            "_api_key",
            "access token",
            "sign in",
            "log in",
        ]
        .iter()
        .any(|w| l.contains(w))
        {
            f.accounts.insert(format!("{path}:{}", n + 1));
        }
        if l.contains("telemetry") || l.contains("do_not_track") || l.contains("usage analytics") {
            f.tracking.insert(format!("{path}:{}", n + 1));
        }
    }
}

/// The `owner/repo` of each repository a README installs skills from, in the order it names them.
fn companions_in(readme: &str, home: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in readme.lines() {
        let Some((_, rest)) = line.split_once("skills add ") else {
            continue;
        };
        let word = rest
            .split_whitespace()
            .find(|w| !w.starts_with('-'))
            .unwrap_or("")
            .trim_matches(|c: char| matches!(c, '`' | '"' | '\''));
        let Some(r) = owner_repo(word) else { continue };
        if home.is_none_or(|h| !h.eq_ignore_ascii_case(&r)) && !out.contains(&r) {
            out.push(r);
        }
    }
    out.truncate(MAX_COMPANIONS);
    out
}

fn companion(location: String, home: Option<&str>, cx: &Context, f: &mut Found) -> Companion {
    let owner = |r: &str| r.split('/').next().unwrap_or("").to_ascii_lowercase();
    let why = match home {
        None => Some("this folder's own owner isn't known"),
        Some(h) if owner(h) != owner(&location) => Some("another owner"),
        _ => None,
    };
    if let Some(why) = why {
        return Companion {
            location,
            commit: None,
            read: false,
            why: Some(why.to_owned()),
        };
    }
    let opened = Where::of(&location, cx).and_then(|at| open(&at, None, cx));
    match opened {
        Ok((root, commit, _held)) => {
            read_tree(&root, Some(&location), f);
            Companion {
                location,
                commit,
                read: true,
                why: None,
            }
        }
        Err(e) => Companion {
            location,
            commit: None,
            read: false,
            why: Some(e),
        },
    }
}

/// Rates each package whose published version has a known problem.
fn flag_packages(parts: &mut [Part], asked: &online::Asked) {
    for p in parts {
        let Some(id) = p.published.clone() else {
            continue;
        };
        let known = asked.problems_of(Some(&id));
        // `npm:x 1.2: GHSA-…`
        let known = known.iter().filter_map(|s| s.rsplit_once(": "));
        let known: Vec<Reason> = known.map(|(_, r)| Reason::reported(&id, r)).collect();
        if !known.is_empty() {
            p.told(known);
        }
    }
}

fn checks(f: &Found, home: Option<&str>, own: &str, asked: &online::Asked) -> Vec<Check> {
    let check = |id, state, seen: Vec<String>| Check { id, state, seen };
    let flag = |id, seen: Vec<String>, bad| {
        let state = if seen.is_empty() { State::Ok } else { bad };
        Check { id, state, seen }
    };
    // The registry's own record is what its publisher said, so it wins over the file here, which
    // a copy can keep word for word.
    let mut elsewhere = Vec::new();
    let mut confirmed = false;
    if let Some(h) = home {
        let ours = |url: &str| owner_repo(url).is_some_and(|r| r.eq_ignore_ascii_case(h));
        for (name, url) in &f.homes {
            if !ours(url) {
                elsewhere.push(format!("{name} names {url}"));
            }
        }
        for p in &asked.published {
            match &p.home {
                Some(url) if ours(url) => confirmed = true,
                Some(url) => elsewhere.push(format!("{} is published from {url}", p.id)),
                None => {}
            }
        }
    }
    let maker = if !elsewhere.is_empty() {
        State::Warn
    } else if confirmed {
        State::Ok
    } else {
        State::Unknown
    };
    let mut unlicensed: Vec<String> = f
        .parts
        .iter()
        .filter(|p| p.licence == "NONE" || p.licence == "NOASSERTION")
        .map(|p| format!("{}: {}", p.name, p.licence))
        .collect();
    if own == "NONE" || own == "NOASSERTION" {
        unlicensed.insert(0, format!("the repository: {own}"));
    }
    let here = node_os(std::env::consts::OS);
    let not_here: Vec<String> = f
        .systems
        .iter()
        .filter(|(_, os)| !runs_on(os, here))
        .map(|(n, os)| format!("{n}: {}", os.join(", ")))
        .collect();
    // One flagged part is left out. The repository stops only when nothing else is left.
    let usable = |p: &&Part| !matches!(p.kind, PartKind::Docs | PartKind::Examples);
    let none_left = f.parts.iter().filter(usable).all(Part::never);
    let of = |why: Why| {
        let all = f.parts.iter().filter_map(|p| p.flag.as_ref());
        let all = all.filter(|x| x.why == why);
        all.flat_map(|x| x.seen.iter().cloned()).collect::<Vec<_>>()
    };
    let hidden = of(Why::Hidden);
    let hidden = if none_left && !hidden.is_empty() {
        check(CheckId::Hidden, State::Stop, hidden)
    } else {
        flag(CheckId::Hidden, f.hidden_docs.clone(), State::Warn)
    };
    let mut security = asked.security.clone();
    let other = of(Why::Security);
    if none_left && !other.is_empty() {
        security = check(CheckId::Security, State::Stop, other);
    }
    // Whoever publishes malware gets nothing added, not only the package that is reported.
    let malware = |r: &Reason| r.what == rate::What::Malware;
    if f.parts.iter().any(|p| p.reasons.iter().any(malware)) {
        security.state = State::Stop;
    }
    vec![
        check(
            CheckId::Usable,
            // Docs or examples alone are something to read, not something to use.
            if f.parts.iter().any(|p| usable(&p)) {
                State::Ok
            } else {
                State::Stop
            },
            Vec::new(),
        ),
        check(CheckId::Maker, maker, elsewhere),
        asked.alive.clone(),
        flag(CheckId::Licence, unlicensed, State::Warn),
        flag(CheckId::Complete, f.left_out.clone(), State::Warn),
        // Most packages say nothing, so silence isn't a pass.
        if f.systems.is_empty() {
            check(CheckId::WorksHere, State::Unknown, Vec::new())
        } else {
            flag(CheckId::WorksHere, not_here, State::Warn)
        },
        hidden,
        security,
        flag(CheckId::RunsByItself, f.installs.clone(), State::Warn),
        flag(
            CheckId::Account,
            f.accounts.iter().cloned().collect(),
            State::Warn,
        ),
        flag(
            CheckId::Tracking,
            f.tracking.iter().cloned().collect(),
            State::Warn,
        ),
    ]
}

/// Node's name for an operating system, as a package's `os` list writes it.
fn node_os(rust: &str) -> &str {
    match rust {
        "macos" => "darwin",
        "windows" => "win32",
        o => o,
    }
}

/// Whether a package's `os` list allows `here`: `!x` refuses x and allows the rest.
fn runs_on(os: &[String], here: &str) -> bool {
    if os.iter().any(|o| o.strip_prefix('!') == Some(here)) {
        return false;
    }
    let allowed: Vec<_> = os.iter().filter(|o| !o.starts_with('!')).collect();
    allowed.is_empty() || allowed.iter().any(|o| *o == here)
}

/// `owner/repo` from a GitHub address in any of the ways people write one, or from itself.
pub fn owner_repo(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches("git+");
    let rest = [
        "https://github.com/",
        "http://github.com/",
        "https://www.github.com/",
        "git://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
        "github:",
    ]
    .iter()
    .find_map(|p| s.strip_prefix(p))
    .unwrap_or(s);
    if rest.contains(':') {
        return None;
    }
    let mut parts = rest.split(['/', '#', '?']);
    let owner = parts.next()?;
    let repo = parts.next()?.trim_end_matches(".git");
    // A bare word pair with more after it is a path, not a repository.
    if rest == s && parts.next().is_some() {
        return None;
    }
    let r = format!("{owner}/{repo}");
    tree::is_owner_repo(&r).then_some(r)
}

fn entries(dir: &Path) -> Vec<(String, bool)> {
    let mut out: BTreeMap<String, bool> = BTreeMap::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // A symlink could point outside the repository.
        if let Ok(t) = e.file_type()
            && !t.is_symlink()
        {
            out.insert(e.file_name().to_string_lossy().into_owned(), t.is_dir());
        }
    }
    out.into_iter().collect()
}

fn read(p: &Path) -> Option<String> {
    let m = std::fs::symlink_metadata(p).ok()?;
    if !m.is_file() {
        return None;
    }
    sy_model::text::read_to_string_capped(p).ok()
}

fn join(a: &str, b: &str) -> String {
    if a.is_empty() || a == "." {
        b.to_owned()
    } else {
        format!("{a}/{b}")
    }
}

fn leaf(s: &str) -> &str {
    s.rsplit('/').next().unwrap_or(s)
}

#[cfg(test)]
mod tests;
