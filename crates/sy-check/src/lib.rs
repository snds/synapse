//! Checks: the model's built-in checks (model v1 §12), plus, later, the tool runner (D78, D80)
//! that runs workspace tools from their tool.json manifests and collects their results.
//!
//! Every check reads the index, never the disk directly, except where a rule is about the
//! frontmatter's text rather than its values (inline lists). Issues use the finding schema's
//! shape (`schemas/v1/finding.schema.json`), so Health shows one kind of issue (D84).
//!
//! **Before migration (D88):** a workspace without a `workspace.json` still uses
//! today's (v2) frontmatter. Rules that exist only in model v1 (an ID on every node, v3 skill
//! fields, the v3 schemas) are reported as one "migration pending" issue each, with a count,
//! instead of one error per file. Real defects keep their full severity either way.
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, items 5 and 6.

pub mod batons;
pub mod change;
pub mod changes;
pub mod cleanup;
pub mod decide;
pub mod directions;
pub mod facts;
pub mod fixes;
pub mod growth;
mod integrity;
pub mod make_skill;
pub mod names;
pub mod obsidian;
pub mod portable;
pub mod projects;
pub mod proposals;
mod provenance;
pub mod rename;
pub mod rules;
mod skills;
pub mod sources;
pub mod tools;
pub mod validity;
mod values;

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use sy_index::{FileRow, Index};
use sy_model::schema::Schemas;

/// The severity scale Health and the finding schema share. Model §12 says "error" (here `High`)
/// and "warning" (`Medium`). `Critical` is kept for walls and secrets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

/// One issue, in the finding schema's terms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Issue {
    /// The model §12 check that found it, such as `identity.unique`.
    pub check: String,
    pub severity: Severity,
    /// A finding-schema category, such as `frontmatter` or `broken-chain`.
    pub category: String,
    /// The files involved. A grouped issue lists the first few as examples.
    pub nodes: Vec<String>,
    /// How many files the issue covers (at least `nodes.len()`).
    pub count: usize,
    /// The first line it's about in `nodes[0]`, 1-based, when the check reads line by line.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line: Option<usize>,
    pub summary: String,
    pub fix: String,
    /// A finding-schema fix kind, such as `mechanical` or `edit`.
    pub fix_kind: String,
}

/// Examples a grouped issue lists.
const EXAMPLES: usize = 5;

/// A count with its words: `1 file doesn't`, `2 files don't`.
pub(crate) fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// How a migration-pending issue's summary starts (D88).
const PENDING: &str = "Migration pending:";

impl Issue {
    /// True for a D88 group: a model v1 rule the migration fixes everywhere at once.
    pub fn is_pending(&self) -> bool {
        self.summary.starts_with(PENDING)
    }

    fn one(
        check: &str,
        severity: Severity,
        category: &str,
        path: &str,
        summary: String,
        fix: &str,
        fix_kind: &str,
    ) -> Issue {
        Issue {
            check: check.to_owned(),
            severity,
            category: category.to_owned(),
            nodes: vec![path.to_owned()],
            count: 1,
            line: None,
            summary,
            fix: fix.to_owned(),
            fix_kind: fix_kind.to_owned(),
        }
    }

    /// The issue, at a line of its file.
    fn at(self, line: usize) -> Issue {
        Issue {
            line: Some(line),
            ..self
        }
    }

    /// D88: one issue for a v3 rule that the migration fixes everywhere at once. Its summary
    /// starts with "Migration pending:".
    fn pending(check: &str, paths: &[String], summary: String, fix: &str) -> Issue {
        debug_assert!(summary.starts_with(PENDING), "{summary}");
        Issue {
            check: check.to_owned(),
            severity: Severity::Info,
            category: "frontmatter".to_owned(),
            nodes: paths.iter().take(EXAMPLES).cloned().collect(),
            count: paths.len(),
            line: None,
            summary,
            fix: fix.to_owned(),
            fix_kind: "mechanical".to_owned(),
        }
    }
}

/// Everything one run of the checks found.
#[derive(Debug, Clone, Default, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct CheckReport {
    /// Most severe first, then by check and path.
    pub issues: Vec<Issue>,
    /// True when the workspace declares a model version (`workspace.json`), so v3 rules apply
    /// file by file (D88).
    pub migrated: bool,
    /// Files the checks looked at.
    pub files: usize,
}

/// What the checks need, read once from the index.
pub struct Snapshot {
    pub files: Vec<FileRow>,
    pub edges: Vec<sy_index::EdgeRow>,
    pub nested_repos: Vec<String>,
    pub root: std::path::PathBuf,
    pub migrated: bool,
    /// Git's tracked files, when the workspace is a git repository and git runs. Links resolve
    /// against these, as today's validators do: they include files the index doesn't read
    /// (inside a nested repository, D86, or tracked despite a `.gitignore` rule).
    pub tracked: Option<Vec<String>>,
}

/// `git ls-files`: the tracked paths, or none when this isn't a repository or git can't run.
pub fn git_tracked(root: &std::path::Path) -> Option<Vec<String>> {
    if !root.join(".git").exists() {
        return None;
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(
        out.stdout
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect(),
    )
}

impl Snapshot {
    pub fn read(index: &Index) -> Result<Snapshot, String> {
        let root = index.root().to_path_buf();
        let migrated = std::fs::read_to_string(root.join("workspace.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .is_some_and(|v| v.get("model_version").is_some());
        Ok(Snapshot {
            files: index.files().map_err(|e| e.to_string())?,
            edges: index.edges().map_err(|e| e.to_string())?,
            nested_repos: index.nested_repos().map_err(|e| e.to_string())?,
            tracked: git_tracked(&root),
            root,
            migrated,
        })
    }
}

/// Runs every built-in check over a refreshed index.
pub fn run(index: &Index) -> Result<CheckReport, String> {
    let snap = Snapshot::read(index)?;
    let schemas = Schemas::load()?;
    let mut report = run_on(&snap, &schemas);
    // Needs the layout, which a snapshot doesn't carry (L3.6).
    projects::check(&snap, index.layout(), &mut report.issues);
    Ok(report)
}

/// Runs each checking tool's read-only, offline run (`tools::check_run`) and turns failures into
/// issues. Writing and networked runs never run here.
pub fn run_tools(
    index: &Index,
    policy: tools::Policy,
) -> Result<(Vec<Issue>, Vec<tools::RunResult>), String> {
    let snap = Snapshot::read(index)?;
    let schemas = Schemas::load()?;
    let (found, _) = tools::discover(&snap, &schemas);
    let mut issues = Vec::new();
    let mut results = Vec::new();
    for t in &found {
        let Some(plan) = tools::check_run(t) else {
            continue;
        };
        match tools::execute(&snap.root, &plan, policy) {
            Ok(r) => {
                issues.extend(tools::issues_from(t, &r));
                results.push(r);
            }
            Err(why) => issues.push(Issue::one(
                "tools.run",
                Severity::Medium,
                "other",
                &t.manifest_path,
                why,
                "Run it by hand, or fix its manifest.",
                "edit",
            )),
        }
    }
    Ok((issues, results))
}

/// `coverage.too-large`: files over the read limit, indexed by path and hash only.
fn too_large(snap: &Snapshot, issues: &mut Vec<Issue>) {
    for f in snap
        .files
        .iter()
        .filter(|f| f.class != "excluded" && f.size > sy_model::text::READ_MAX)
    {
        issues.push(Issue::one(
            "coverage.too-large",
            Severity::Low,
            "other",
            &f.path,
            format!(
                "This file is {} MB, over the {} MB the engine reads: it's indexed by path, but its frontmatter, links and text aren't read.",
                f.size >> 20,
                sy_model::text::READ_MAX >> 20
            ),
            "Move large generated files out of the workspace, or exclude them in the layout with a reason.",
            "edit",
        ));
    }
}

/// Runs every built-in check over a snapshot.
pub fn run_on(snap: &Snapshot, schemas: &Schemas) -> CheckReport {
    let mut issues = Vec::new();
    coverage(snap, &mut issues);
    too_large(snap, &mut issues);
    parse_errors(snap, &mut issues);
    schema(snap, schemas, &mut issues);
    identity(snap, &mut issues);
    skills::check(snap, &mut issues);
    batons::check(snap, &mut issues);
    portable::check(snap, &mut issues);
    integrity::check(snap, &mut issues);
    values::check(snap, &mut issues);
    facts::check(snap, &mut issues);
    changes::check(snap, schemas, &mut issues);
    rules::check(snap, &mut issues);
    validity::check(snap, &mut issues);
    directions::check(snap, &mut issues);
    sources::check(snap, &mut issues);
    provenance::check(snap, &mut issues);
    obsidian::check(snap, &mut issues);
    let (found, broken) = tools::discover(snap, schemas);
    issues.extend(broken);
    tools::manifest_coverage(snap, &found, &mut issues);
    tools::honesty(snap, &found, &mut issues);
    issues.sort_by(|a, b| (a.severity, &a.check, &a.nodes).cmp(&(b.severity, &b.check, &b.nodes)));
    CheckReport {
        issues,
        migrated: snap.migrated,
        files: snap.files.len(),
    }
}

fn is_markdown(path: &str) -> bool {
    path.ends_with(".md")
}

/// A template holds placeholders until it's filled, so value and identity rules don't apply.
/// The same names `validate-integrity.py` treats as templates, plus the layout's `template` type.
pub(crate) fn is_template(f: &FileRow) -> bool {
    f.node_type.as_deref() == Some("template") || is_template_path(&f.path)
}

/// A template by its path alone: under a `templates/` folder, or named as one. Create uses it
/// too, so it never stamps a template (a note made from one would copy the stamp; L6.8).
pub fn is_template_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.contains("templates/")
        || name.starts_with("_template")
        || name.ends_with("-template.md")
        || name == "_ADAPTER-TEMPLATE.md"
}

/// `coverage.accounted`: every file is typed or excluded with a reason. Nested repositories are
/// separate projects that belong in the Projects folder (D62, D86).
fn coverage(snap: &Snapshot, issues: &mut Vec<Issue>) {
    for f in snap.files.iter().filter(|f| f.class == "unknown") {
        issues.push(Issue::one(
            "coverage.accounted",
            Severity::High,
            "other",
            &f.path,
            "No layout rule types this file, and no exclude rule names it.".to_owned(),
            "Add a layout rule for it, or exclude it with a reason.",
            "edit",
        ));
    }
    for path in &snap.nested_repos {
        issues.push(Issue::one(
            "coverage.should-move",
            Severity::Medium,
            "should-move",
            path,
            "A separate project inside the workspace: it has its own git repository, so it isn't indexed (D86).".to_owned(),
            "Move it to the Projects folder (D62).",
            "move",
        ));
    }
}

/// Frontmatter no YAML reader accepts. Part of `structure.schema`: there's nothing to validate.
/// Templates hold placeholders until they're filled, so theirs is information only.
fn parse_errors(snap: &Snapshot, issues: &mut Vec<Issue>) {
    for f in snap
        .files
        .iter()
        .filter(|f| f.fm_status.as_deref() == Some("invalid"))
    {
        let template = is_template(f);
        issues.push(Issue::one(
            "structure.schema",
            if template {
                Severity::Info
            } else {
                Severity::High
            },
            "frontmatter",
            &f.path,
            format!(
                "{}: {}",
                if template {
                    "A template's frontmatter isn't valid YAML until it's filled"
                } else {
                    "Frontmatter no YAML reader accepts"
                },
                f.fm_error.as_deref().unwrap_or("unreadable")
            ),
            if template {
                "Expected for templates: they hold placeholders."
            } else {
                "Quote the value the message points at."
            },
            "edit",
        ));
    }
}

/// The model v1 schema a markdown file's frontmatter follows, by node type.
pub fn schema_for(f: &FileRow) -> Option<&'static str> {
    if !is_markdown(&f.path) || is_template(f) {
        return None;
    }
    match f.node_type.as_deref()? {
        "skill" if f.path.ends_with("/SKILL.md") => Some("skill"),
        "memory" => Some("memory"),
        "knowledge" => Some("knowledge"),
        "framework" => Some("framework"),
        "domain" => Some("domain"),
        "persona" => Some("persona"),
        "project" if f.path.ends_with("/README.md") => Some("project"),
        "note" => Some("note"),
        _ => None,
    }
}

/// `structure.schema`: frontmatter matches its node type's schema. Before migration (D88) the
/// failures are counted per schema in one issue; after it, each file is an error.
fn schema(snap: &Snapshot, schemas: &Schemas, issues: &mut Vec<Issue>) {
    let mut failing: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for f in &snap.files {
        let Some(name) = schema_for(f) else { continue };
        if f.fm_status.as_deref() == Some("invalid") {
            continue; // already reported as unreadable
        }
        let fm = f
            .frontmatter
            .clone()
            .unwrap_or(Value::Object(Default::default()));
        let Err(errors) = schemas.validate(name, &fm) else {
            continue;
        };
        if snap.migrated {
            let shown: Vec<&str> = errors.iter().take(3).map(String::as_str).collect();
            issues.push(Issue::one(
                "structure.schema",
                Severity::High,
                "frontmatter",
                &f.path,
                format!("Doesn't match the {name} schema: {}", shown.join("; ")),
                "Fix the fields the message names.",
                "edit",
            ));
        } else {
            failing.entry(name).or_default().push(f.path.clone());
        }
    }
    if !failing.is_empty() {
        let paths: Vec<String> = failing.values().flatten().cloned().collect();
        let by_type: Vec<String> = failing
            .iter()
            .map(|(k, v)| format!("{} {k}", v.len()))
            .collect();
        issues.push(Issue::pending(
            "structure.schema",
            &paths,
            format!(
                "Migration pending: {} match the model v1 schemas yet ({}).",
                counted(paths.len(), "file doesn't", "files don't"),
                by_type.join(", ")
            ),
            "The v2 → v3 frontmatter migration (model §13) fixes these by script.",
        ));
    }
}

/// Markdown nodes that carry an ID (model §2). Code, data and assets are tracked by path or by
/// their tool.json; templates and archives aren't nodes of their own.
fn needs_id(f: &FileRow) -> bool {
    f.class == "typed"
        && is_markdown(&f.path)
        && !is_template(f)
        // Unreadable frontmatter is reported once, by structure.schema.
        && f.fm_status.as_deref() != Some("invalid")
        && !matches!(
            f.node_type.as_deref(),
            Some(
                "skill-resource"
                    | "asset"
                    | "data"
                    | "code"
                    | "app-config"
                    | "archive"
                    | "adapter"
                    | "unknown"
            ) | None
        )
}

/// `identity.present` and `identity.unique` (model §2).
fn identity(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let mut missing = Vec::new();
    let mut malformed = Vec::new();
    let mut by_id: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for f in snap.files.iter().filter(|f| needs_id(f)) {
        match f.id.as_deref() {
            None => missing.push(f.path.clone()),
            Some(id) => {
                if !sy_model::id::is_valid(id) {
                    malformed.push(f.path.clone());
                }
                by_id.entry(id).or_default().push(&f.path);
            }
        }
    }
    let fix = "The migration (model §13) adds a permanent ID to each node; the writer checks for collisions.";
    if snap.migrated {
        for path in &missing {
            issues.push(Issue::one(
                "identity.present",
                Severity::High,
                "frontmatter",
                path,
                "This node has no permanent ID.".to_owned(),
                "Add one through a proposal (the writer generates it).",
                "mechanical",
            ));
        }
        for path in &malformed {
            issues.push(Issue::one(
                "identity.present",
                Severity::High,
                "frontmatter",
                path,
                "This ID isn't in the model's form (n- and 8 characters).".to_owned(),
                "Replace it through a proposal; links follow by ID.",
                "mechanical",
            ));
        }
    } else {
        if !missing.is_empty() {
            issues.push(Issue::pending(
                "identity.present",
                &missing,
                format!(
                    "Migration pending: {} no permanent ID yet.",
                    counted(missing.len(), "node has", "nodes have")
                ),
                fix,
            ));
        }
        if !malformed.is_empty() {
            issues.push(Issue::pending(
                "identity.present",
                &malformed,
                format!(
                    "Migration pending: {} an `id` that isn't a model ID.",
                    counted(malformed.len(), "node has", "nodes have")
                ),
                fix,
            ));
        }
    }
    for (id, paths) in by_id.into_iter().filter(|(_, p)| p.len() > 1) {
        issues.push(Issue {
            check: "identity.unique".to_owned(),
            severity: Severity::High,
            category: "duplicate".to_owned(),
            nodes: paths.iter().map(|p| p.to_string()).collect(),
            count: paths.len(),
            line: None,
            summary: format!("{} files share the ID {id}.", paths.len()),
            fix: "Keep the ID on the original and give the copies new ones; links follow by ID."
                .to_owned(),
            fix_kind: "edit".to_owned(),
        });
    }
}

#[cfg(test)]
mod tests;
