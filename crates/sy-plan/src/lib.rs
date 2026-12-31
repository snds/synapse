//! The workspace plan (Stage 3 item 2): the shared middle of Create and Import.
//!
//! A plan is a JSON document (`schemas/v1/plan.schema.json`) listing a workspace's files, the
//! nodes and edges they are meant to make, and the adapters among them, each with its source:
//! your answers, a template, an imported file, or a finding. It is:
//!
//! - **Checked** before anything is written ([`validate`]): plain relative paths, each once,
//!   nodes on files the plan has, edges between nodes.
//! - **Diffed** against a folder ([`diff`]), file by file.
//! - **Written** into a new, empty folder ([`write`]) through the writer, all or nothing (D103):
//!   a folder that isn't empty is refused, and a write that fails leaves the folder as it was.
//!   The same plan always writes the same bytes.
//! - **Built from a folder** ([`from_folder`]): every file, as a copy with its hash, every link
//!   that stays inside, and the nodes and edges the index finds; anything else is listed as
//!   excluded with its reason, so every entry is accounted for (metric 1). Writing that plan
//!   reproduces the folder; it is the identity import the scorecard starts from.

pub mod author;
pub mod cleanup;
pub mod create;
pub mod defaults;
pub mod dialect;
pub mod draft;
pub mod filing;
pub mod fit;
pub mod fixback;
pub mod fixer;
pub mod handoff;
pub mod holding;
pub mod interview;
pub mod inventory;
pub mod merge;
mod phrases;
pub mod prepass;
pub mod preview;
pub mod project_asks;
pub mod registry;
pub mod research;
pub mod scaffold;
pub mod scan;
pub mod score;
pub mod snapshot;
pub mod start;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sy_index::Index;
use sy_model::layout::Layout;
use sy_write::{Change, Proposal};

/// The plan format's version.
pub const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// The format's version: [`FORMAT`].
    pub plan: u32,
    pub workspace: Workspace,
    pub origin: Origin,
    pub files: Vec<PlanFile>,
    #[serde(default)]
    pub nodes: Vec<PlanNode>,
    #[serde(default)]
    pub edges: Vec<PlanEdge>,
    #[serde(default)]
    pub adapters: Vec<Adapter>,
    /// Symbolic links, each pointing inside the workspace.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<PlanLink>,
    /// What the source held that the plan leaves out, each with its reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded: Vec<Excluded>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlanLink {
    pub path: String,
    /// Relative to the link's own folder, as the link holds it.
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Excluded {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
    /// The layout dialect the files follow, such as `snds-workspace`.
    pub dialect: String,
}

/// Where the plan came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// `create` or `import`.
    pub kind: String,
    /// A profile's name, or the source folder or snapshot.
    pub from: String,
    /// The source's commit, for an import of a git workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanFile {
    /// A plain path relative to the workspace, with `/` between parts.
    pub path: String,
    #[serde(flatten)]
    pub content: Content,
    pub source: Source,
    /// What the file is for (`skill`, `baton`, `adapter`, `view`…), when the plan knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

/// A file's bytes: written out in the plan, or copied from the source with their hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Content {
    Text { text: String },
    Copy { copy: CopyFrom },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyFrom {
    /// The path in the source folder.
    pub from: String,
    /// The BLAKE3 hash of its bytes, checked before anything is written.
    pub blake3: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// `answer`, `template`, `import`, `finding` or `generated`.
    pub kind: String,
    /// What exactly: a profile field, a template's name, the imported path, a finding's ID.
    #[serde(rename = "ref")]
    pub reference: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlanNode {
    pub id: String,
    /// The node type: `skill`, `knowledge`, `memory`…
    #[serde(rename = "type")]
    pub kind: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlanEdge {
    /// The file the edge starts in.
    pub from: String,
    /// `hub`, `prerequisite`, `link`…
    pub kind: String,
    /// What it points to, as written: a node's name, an ID, a link target.
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adapter {
    /// The agent app: `claude-code`, `cursor`, `codex`…
    pub app: String,
    pub files: Vec<String>,
}

fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Whether a path is a plain relative path: `/`-separated normal parts, no `..`, no root.
pub fn plain(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && !path.contains('\0')
        && !path.starts_with('/')
        && !path.ends_with('/')
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        && !path
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
}

/// Whether a link at `path` pointing at `target` stays inside the workspace: a relative target
/// that, resolved from the link's folder, never climbs above the root.
pub fn link_inside(path: &str, target: &str) -> bool {
    if target.is_empty() || target.starts_with('/') || target.contains('\\') || target.contains(':')
    {
        return false;
    }
    let mut depth: i64 = path.split('/').count() as i64 - 1;
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => depth += 1,
        }
    }
    true
}

/// What's wrong with a plan, if anything.
pub fn validate(plan: &Plan) -> Vec<String> {
    let mut problems = Vec::new();
    if plan.plan != FORMAT {
        problems.push(format!("plan format {} isn't {FORMAT}", plan.plan));
    }
    let mut seen = BTreeSet::new();
    for f in &plan.files {
        if !plain(&f.path) {
            problems.push(format!("{}: not a plain relative path", f.path));
        }
        // Case-insensitive file systems (macOS, Windows) would merge two names that differ only in case.
        if !seen.insert(f.path.to_lowercase()) {
            problems.push(format!(
                "{}: listed twice (paths are compared without case)",
                f.path
            ));
        }
        if let Content::Copy { copy } = &f.content
            && (!plain(&copy.from) || copy.blake3.len() != 64)
        {
            problems.push(format!(
                "{}: a copy needs a plain source path and its BLAKE3 hash",
                f.path
            ));
        }
    }
    for l in &plan.links {
        if !plain(&l.path) {
            problems.push(format!("{}: not a plain relative path", l.path));
        }
        if !seen.insert(l.path.to_lowercase()) {
            problems.push(format!(
                "{}: listed twice (paths are compared without case)",
                l.path
            ));
        }
        if !link_inside(&l.path, &l.target) {
            problems.push(format!(
                "{}: its link to {} leaves the workspace",
                l.path, l.target
            ));
        }
    }
    let paths: BTreeSet<&str> = plan.files.iter().map(|f| f.path.as_str()).collect();
    let mut ids = BTreeSet::new();
    for n in &plan.nodes {
        if !paths.contains(n.path.as_str()) {
            problems.push(format!(
                "node {}: its file {} isn't in the plan",
                n.id, n.path
            ));
        }
        if !ids.insert(n.id.as_str()) {
            problems.push(format!("node {}: listed twice", n.id));
        }
    }
    for e in &plan.edges {
        if !paths.contains(e.from.as_str()) {
            problems.push(format!(
                "edge {} → {}: its file {} isn't in the plan",
                e.kind, e.to, e.from
            ));
        }
    }
    for a in &plan.adapters {
        for f in &a.files {
            if !paths.contains(f.as_str()) {
                problems.push(format!("adapter {}: its file {f} isn't in the plan", a.app));
            }
        }
    }
    problems
}

/// The plan in its one written form: files, nodes and edges sorted, so the same workspace always
/// gives the same plan.
pub fn normalize(mut plan: Plan) -> Plan {
    plan.files.sort_by(|a, b| a.path.cmp(&b.path));
    plan.nodes.sort();
    plan.edges.sort();
    plan.edges.dedup();
    plan.adapters.sort_by(|a, b| a.app.cmp(&b.app));
    plan.links.sort();
    plan.excluded.sort();
    plan
}

/// A file's bytes as the plan gives them: its text, or the source file, checked against its hash.
fn bytes(file: &PlanFile, source: Option<&Path>) -> Result<Vec<u8>, String> {
    match &file.content {
        Content::Text { text } => Ok(text.as_bytes().to_vec()),
        Content::Copy { copy } => {
            let root =
                source.ok_or_else(|| format!("{}: a copy needs the source folder", file.path))?;
            let at = sy_write::proposal::inside(root, &copy.from).map_err(|e| e.to_string())?;
            let b = std::fs::read(&at)
                .map_err(|e| format!("{}: can't read {}: {e}", file.path, copy.from))?;
            if hash(&b) != copy.blake3 {
                return Err(format!(
                    "{}: {} changed since the plan was made",
                    file.path, copy.from
                ));
            }
            Ok(b)
        }
    }
}

/// What writing a plan did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub files: usize,
    pub bytes: u64,
}

fn empty_or_missing(dest: &Path) -> Result<bool, String> {
    match std::fs::read_dir(dest) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(format!("{}: {e}", dest.display())),
    }
}

/// Removes what a failed write left in a folder that was empty, keeping the folder.
fn clear(dest: &Path) {
    if let Ok(entries) = std::fs::read_dir(dest) {
        for e in entries.flatten() {
            let p = e.path();
            let _ = if p.is_dir() && !p.is_symlink() {
                std::fs::remove_dir_all(&p)
            } else {
                std::fs::remove_file(&p)
            };
        }
    }
}

/// One link, written as the plan holds it (checked by [`validate`] to stay inside).
fn make_link(dest: &Path, l: &PlanLink) -> Result<(), String> {
    let at = sy_write::proposal::inside(dest, &l.path).map_err(|e| e.to_string())?;
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", l.path))?;
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&l.target, &at).map_err(|e| format!("{}: {e}", l.path))
    }
    #[cfg(not(unix))]
    {
        // Windows makes links only for administrators or in developer mode.
        let _ = at;
        Err(format!(
            "{}: links can't be written on this system yet",
            l.path
        ))
    }
}

/// Writes a plan into `dest`, which must be missing or empty (D103), all or nothing. Copies are
/// read from `source` and checked against their hashes before anything is written.
pub fn write(plan: &Plan, source: Option<&Path>, dest: &Path) -> Result<Written, String> {
    let problems = validate(plan);
    if !problems.is_empty() {
        return Err(format!("the plan isn't valid: {}", problems.join("; ")));
    }
    if !empty_or_missing(dest)? {
        return Err(format!(
            "{} isn't empty: a plan is written only into a new, empty folder",
            dest.display()
        ));
    }
    // Every byte first: a copy that changed stops the write before it starts.
    let mut all = Vec::with_capacity(plan.files.len());
    for f in &plan.files {
        all.push((f.path.clone(), bytes(f, source)?));
    }
    // Empty files are written past the writer below, so the whole plan's names are checked here.
    if let Some((path, there)) = sy_write::names::clash(dest, all.iter().map(|(p, _)| p.as_str())) {
        return Err(sy_write::names::clash_text(&path, &there));
    }
    let created = !dest.exists();
    std::fs::create_dir_all(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let total: u64 = all.iter().map(|(_, b)| b.len() as u64).sum();
    let proposal = Proposal {
        title: format!("Write {} ({} files)", plan.workspace.name, all.len()),
        why: format!(
            "a workspace plan ({} from {})",
            plan.origin.kind, plan.origin.from
        ),
        changes: all
            .iter()
            .filter(|(_, b)| !b.is_empty())
            .map(|(p, b)| Change::new(p, Vec::new(), b.clone()))
            .collect(),
    };
    let mut done = sy_write::apply(dest, &proposal, Duration::ZERO).map_err(|e| e.to_string());
    // The writer skips a change whose bytes are the same before and after, so empty files are made here.
    if done.is_ok() {
        for l in &plan.links {
            if let Err(e) = make_link(dest, l) {
                done = Err(e);
                break;
            }
        }
    }
    if done.is_ok() {
        for (p, _) in all.iter().filter(|(_, b)| b.is_empty()) {
            let made = sy_write::proposal::inside(dest, p)
                .map_err(|e| e.to_string())
                .and_then(|at| {
                    if let Some(dir) = at.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    std::fs::write(&at, b"").map_err(|e| format!("{p}: {e}"))
                });
            if let Err(e) = made {
                done = Err(e);
                break;
            }
        }
    }
    match done {
        Ok(_) => Ok(Written {
            files: all.len(),
            bytes: total,
        }),
        Err(e) => {
            if created {
                let _ = std::fs::remove_dir_all(dest);
            } else {
                clear(dest);
            }
            Err(format!("nothing written: {e}"))
        }
    }
}

/// How one file of the plan compares with a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// In the plan, not in the folder.
    Added,
    /// In both, with different bytes.
    Changed,
    /// In both, the same.
    Same,
    /// In the folder, not in the plan.
    Extra,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileDiff {
    pub path: String,
    pub state: State,
    /// A unified diff, for a changed file whose bytes the plan has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// Every file in a folder, relative and `/`-separated, never inside `.git`, never through a link.
pub fn folder_files(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                if e.file_name() != ".git" {
                    walk(root, &p, out);
                }
            } else if (t.is_file() || t.is_symlink())
                && let Ok(rel) = p.strip_prefix(root)
            {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// The plan against a folder: each of the plan's files added, changed or the same, then the
/// folder's files the plan doesn't have.
pub fn diff(plan: &Plan, source: Option<&Path>, folder: &Path) -> Result<Vec<FileDiff>, String> {
    let mut out = Vec::new();
    let planned: BTreeSet<&str> = plan
        .files
        .iter()
        .map(|f| f.path.as_str())
        .chain(plan.links.iter().map(|l| l.path.as_str()))
        .collect();
    for f in &plan.files {
        let at = folder.join(&f.path);
        let Ok(have) = std::fs::read(&at) else {
            out.push(FileDiff {
                path: f.path.clone(),
                state: State::Added,
                diff: None,
            });
            continue;
        };
        let want_hash = match &f.content {
            Content::Text { text } => hash(text.as_bytes()),
            Content::Copy { copy } => copy.blake3.clone(),
        };
        if hash(&have) == want_hash {
            out.push(FileDiff {
                path: f.path.clone(),
                state: State::Same,
                diff: None,
            });
            continue;
        }
        let shown = match &f.content {
            Content::Text { text } => {
                Some(Change::new(&f.path, have, text.as_bytes().to_vec()).diff())
            }
            Content::Copy { .. } => bytes(f, source)
                .ok()
                .map(|want| Change::new(&f.path, have, want).diff()),
        };
        out.push(FileDiff {
            path: f.path.clone(),
            state: State::Changed,
            diff: shown,
        });
    }
    for p in folder_files(folder) {
        if !planned.contains(p.as_str()) {
            out.push(FileDiff {
                path: p,
                state: State::Extra,
                diff: None,
            });
        }
    }
    Ok(out)
}

/// A folder as a plan: every file the index walks, as a copy with its hash, and the nodes and
/// edges the index finds. Writing it into an empty folder reproduces those files byte for byte.
pub fn from_folder(root: &Path, layout: Layout, name: &str, dialect: &str) -> Result<Plan, String> {
    let mut ix = Index::open_in_memory(root, layout).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    let rows = ix.files().map_err(|e| e.to_string())?;
    let mut files = Vec::with_capacity(rows.len());
    let mut nodes = Vec::new();
    for r in &rows {
        let b = std::fs::read(root.join(&r.path)).map_err(|e| format!("{}: {e}", r.path))?;
        files.push(PlanFile {
            path: r.path.clone(),
            content: Content::Copy {
                copy: CopyFrom {
                    from: r.path.clone(),
                    blake3: hash(&b),
                },
            },
            source: Source {
                kind: "import".to_owned(),
                reference: r.path.clone(),
            },
            purpose: r.node_type.clone(),
        });
        if let (Some(id), Some(kind)) = (&r.id, &r.node_type) {
            nodes.push(PlanNode {
                id: id.clone(),
                kind: kind.clone(),
                path: r.path.clone(),
            });
        }
    }
    // What the index doesn't walk: links, and files its ignore rules skip. A snapshot holds only
    // tracked files, so each one counts: links that stay inside are kept, the rest excluded.
    let indexed: BTreeSet<String> = rows.iter().map(|r| r.path.clone()).collect();
    let mut links = Vec::new();
    let mut excluded = Vec::new();
    for rel in folder_files(root) {
        if indexed.contains(&rel) {
            continue;
        }
        let at = root.join(&rel);
        let meta = std::fs::symlink_metadata(&at).map_err(|e| format!("{rel}: {e}"))?;
        if meta.file_type().is_symlink() {
            let target = std::fs::read_link(&at)
                .map_err(|e| format!("{rel}: {e}"))?
                .to_string_lossy()
                .replace('\\', "/");
            if link_inside(&rel, &target) {
                links.push(PlanLink { path: rel, target });
            } else {
                excluded.push(Excluded {
                    path: rel,
                    reason: format!("a link to {target}, outside the workspace"),
                });
            }
        } else if plain(&rel) {
            let b = std::fs::read(&at).map_err(|e| format!("{rel}: {e}"))?;
            files.push(PlanFile {
                path: rel.clone(),
                content: Content::Copy {
                    copy: CopyFrom {
                        from: rel.clone(),
                        blake3: hash(&b),
                    },
                },
                source: Source {
                    kind: "import".to_owned(),
                    reference: rel,
                },
                purpose: None,
            });
        } else {
            excluded.push(Excluded {
                path: rel,
                reason: "its name isn't a plain path".to_owned(),
            });
        }
    }
    let edges = ix
        .edges()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|e| PlanEdge {
            from: e.source,
            kind: e.kind,
            to: e.target,
        })
        .collect();
    // An ID found on two files is reported by the checks; the plan keeps the first.
    let mut first: BTreeMap<String, PlanNode> = BTreeMap::new();
    for n in nodes {
        first.entry(n.id.clone()).or_insert(n);
    }
    Ok(normalize(Plan {
        plan: FORMAT,
        workspace: Workspace {
            name: name.to_owned(),
            dialect: dialect.to_owned(),
        },
        origin: Origin {
            kind: "import".to_owned(),
            from: root.display().to_string(),
            commit: None,
        },
        files,
        nodes: first.into_values().collect(),
        edges,
        adapters: Vec::new(),
        links,
        excluded,
    }))
}

#[cfg(test)]
mod tests;
