//! Organising checks on projects (`projects.*`; Stage L item L3.6, plan 18 §5.3).
//!
//! Synapse reads each project's context and checks its shape against the workspace's organising
//! rules. It never acts on project content: it says what's wrong, names the rule, and says who
//! fixes it. A fix inside a project is an **ask** for the project's owner or its agent (L3.9). A
//! fix that lands only on workspace files is a **correction** (L3.7), which Synapse may make with
//! a notice. These checks never write a file.
//!
//! What a project is comes from the layout, as the steward's fence reads it (L1.4): a folder that
//! holds a file the layout types as a project (its README or its baton). The **projects area** is
//! the folder a project rule's pattern puts projects in, such as `07-projects` for
//! `07-projects/*/SESSION-STATE.md` or `Projects` for PARA's `*Projects/*/README.md`.
//!
//! The checks:
//!
//! - `projects.baton`: a project folder with no baton, when the layout names one.
//! - `projects.readme`: a project folder with no README (or whatever file the layout types as the
//!   project), when the layout names one.
//!
//! Those two, `projects.name` and `projects.stray` check a convention only where the workspace
//! follows it: a rule no project in the area meets (no batons kept at all, or a dialect that
//! doesn't see the projects) raises nothing.
//! - `projects.name`: a folder in the projects area whose name doesn't follow the layout's
//!   project pattern, so its README isn't read as a project.
//! - `projects.next-action`: a baton whose Live handoff has no Next action, or only the
//!   template's placeholder. The baton schema requires it (`baton.schema.json`).
//! - `projects.stray`: a file loose in the projects area, outside every project.
//! - `projects.wrong-layer`: project context outside the projects (a baton, or a note that says
//!   it's a project), or a workspace-layer file inside a project (one that says it's a skill,
//!   knowledge, memory, a framework, a domain or a persona).
//!
//! Other checks already cover the rest of a project's shape: `batons.size` (the baton past its
//! limit, history not moved out), `batons.index` (history's links), `batons.template` (no Live
//! handoff), `links.resolve` (a dead link) and `coverage.accounted` (a file no rule types).
//! [`report`] gathers every issue, these and those, by project, each with the rule it serves,
//! who fixes it, and whether it goes out live or in the digest (D267). That is what the Projects
//! place (SY-33) and Findings (SY-50) read.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sy_model::layout::{Layout, Rule, full_match};
use sy_model::node::NodeType;

use crate::{Issue, Severity, Snapshot};

/// Who fixes a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FindingRoute {
    /// The fix is in project files, or is a choice only the owner can make: it goes to the
    /// project's asks (L3.9). Synapse tells the agent where to go; it doesn't do it.
    Ask,
    /// The fix lands only on workspace files: Synapse may make it as a course correction with a
    /// notice (L3.7).
    Correction,
}

/// How a finding reaches a person (D267).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FindingDelivery {
    /// It blocks or misleads agents, so it's shown as soon as it's found.
    Live,
    /// Everything else waits for the weekly digest.
    Digest,
}

/// One issue about a project, with the rule it serves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ProjectFinding {
    pub issue: Issue,
    /// The workspace rule the finding serves, in the form a correction names it (L1.4):
    /// `layout:<pattern>` for a rule of the layout, or a file path.
    pub rule: String,
    pub route: FindingRoute,
    pub delivery: FindingDelivery,
}

/// One project and what the checks found in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ProjectCheck {
    /// The project's folder, workspace-relative.
    pub folder: String,
    /// Its README's title, or the folder's name.
    pub title: String,
    /// Its baton, when it has one.
    pub baton: Option<String>,
    /// False for a group that isn't a project folder: a folder no layout rule reads as a
    /// project, files loose in the projects area, or project context outside it.
    pub project: bool,
    /// Most severe first.
    pub findings: Vec<ProjectFinding>,
}

/// Frontmatter types that belong to a workspace layer, never inside a project.
const WORKSPACE_KINDS: [&str; 6] = [
    "skill",
    "knowledge",
    "memory",
    "framework",
    "domain",
    "persona",
];

/// Folder names in a projects area that aren't projects: tool state, archives, templates.
fn ignored_folder(name: &str) -> bool {
    name.starts_with('.') || name.starts_with('_') || name == "history"
}

/// Files that may sit loose in a projects area: its README and index notes.
fn area_note(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with('_') || n.starts_with('.') || matches!(n.as_str(), "readme.md" | "index.md")
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn literal(seg: &str) -> bool {
    !seg.contains(['*', '?', '['])
}

/// A project rule that places projects in an area: `<area…>/<folder>/<file>`, with no `**`
/// before the file.
#[derive(Debug, Clone)]
struct Placement<'a> {
    rule: &'a Rule,
    area: String,
    folder: String,
    file: String,
    baton: bool,
}

fn placements(layout: &Layout) -> Vec<Placement<'_>> {
    layout
        .rules
        .iter()
        .filter(|r| r.node_type == NodeType::Project)
        .filter_map(|r| {
            let segs: Vec<&str> = r.pattern.split('/').collect();
            if segs.len() < 3 || segs.contains(&"**") {
                return None;
            }
            let n = segs.len();
            Some(Placement {
                rule: r,
                area: segs[..n - 2].join("/"),
                folder: segs[n - 2].to_owned(),
                file: segs[n - 1].to_owned(),
                baton: r.subtype.as_deref() == Some("baton"),
            })
        })
        .collect()
}

/// The layout rule a path falls under: the first that matches, as the layout classifies.
fn rule_for<'a>(layout: &'a Layout, path: &str) -> Option<&'a Rule> {
    if layout.exclude.iter().any(|x| full_match(path, &x.pattern)) {
        return None;
    }
    layout.rules.iter().find(|r| full_match(path, &r.pattern))
}

/// A baton the layout types: the `baton` subtype, or a project-typed `SESSION-STATE.md`.
pub(crate) fn is_typed_baton(f: &sy_index::FileRow) -> bool {
    crate::batons::is_baton(&f.path)
        && (f.subtype.as_deref() == Some("baton") || f.node_type.as_deref() == Some("project"))
}

/// What the checks read about the workspace's projects.
struct Shape<'a> {
    layout: &'a Layout,
    placements: Vec<Placement<'a>>,
    /// Every project folder (the fence's): each folder holding a project-typed file.
    folders: BTreeSet<String>,
    /// The projects areas found in this workspace, each with the placements that put projects
    /// there.
    areas: BTreeMap<String, Vec<usize>>,
    paths: BTreeSet<&'a str>,
}

impl<'a> Shape<'a> {
    fn read(snap: &'a Snapshot, layout: &'a Layout) -> Shape<'a> {
        let placements = placements(layout);
        let folders: BTreeSet<String> = snap
            .files
            .iter()
            .filter(|f| f.class == "typed" && f.node_type.as_deref() == Some("project"))
            .map(|f| parent(&f.path).to_owned())
            .filter(|d| !d.is_empty())
            .collect();
        let paths: BTreeSet<&str> = snap.files.iter().map(|f| f.path.as_str()).collect();
        let mut areas: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for f in &snap.files {
            let segs: Vec<&str> = f.path.split('/').collect();
            for (k, p) in placements.iter().enumerate() {
                let depth = p.area.split('/').count();
                // A file inside the area, directly or in a folder.
                if segs.len() <= depth {
                    continue;
                }
                let dir = segs[..depth].join("/");
                if full_match(&dir, &p.area) {
                    let e = areas.entry(dir).or_default();
                    if !e.contains(&k) {
                        e.push(k);
                    }
                }
            }
        }
        Shape {
            layout,
            placements,
            folders,
            areas,
            paths,
        }
    }

    /// The outermost project folder holding `path`, if any.
    fn project_of(&self, path: &str) -> Option<&str> {
        let mut at = path;
        let mut found = None;
        while let Some((d, _)) = at.rsplit_once('/') {
            if let Some(f) = self.folders.get(d) {
                found = Some(f.as_str());
            }
            at = d;
        }
        found
    }

    /// True when `path` is project work: in a project folder, or typed by a layout rule for
    /// project work (projects, project notes, code). The steward's fence refuses the same paths.
    fn project_work(&self, path: &str) -> bool {
        self.project_of(path).is_some()
            || rule_for(self.layout, path).is_some_and(|r| {
                matches!(r.node_type, NodeType::Project | NodeType::Code)
                    || r.subtype
                        .as_deref()
                        .is_some_and(|s| s.starts_with("project"))
            })
    }
}

fn issue(
    check: &str,
    category: &str,
    path: &str,
    summary: String,
    fix: String,
    fix_kind: &str,
) -> Issue {
    Issue {
        check: check.to_owned(),
        severity: Severity::Low,
        category: category.to_owned(),
        nodes: vec![path.to_owned()],
        count: 1,
        line: None,
        summary,
        fix,
        fix_kind: fix_kind.to_owned(),
    }
}

/// A finding before it's an issue: the issue and the rule it serves.
struct Found {
    issue: Issue,
    rule: String,
    route: FindingRoute,
}

fn layout_rule(r: &Rule) -> String {
    format!("layout:{}", r.pattern)
}

/// The placeholder a template leaves in a field: `_(…)_`, `TBD`, `TODO`, `…`.
fn placeholder(value: &str) -> bool {
    let v = value.trim().trim_matches('*').trim();
    (v.starts_with("_(") && v.ends_with(")_"))
        || matches!(
            v.to_ascii_lowercase().as_str(),
            "tbd" | "todo" | "…" | "..."
        )
}

/// Every finding of the `projects.*` checks.
fn find(snap: &Snapshot, shape: &Shape) -> Vec<Found> {
    let mut out = Vec::new();
    folders(shape, &mut out);
    next_action(snap, shape, &mut out);
    wrong_layer(snap, shape, &mut out);
    out
}

/// `projects.baton`, `projects.readme`, `projects.name` and `projects.stray`: each projects
/// area's folders and loose files.
fn folders(shape: &Shape, out: &mut Vec<Found>) {
    for (area, ks) in &shape.areas {
        let ps: Vec<&Placement> = ks.iter().map(|&k| &shape.placements[k]).collect();
        let depth = area.split('/').count();
        let mut subfolders: BTreeSet<&str> = BTreeSet::new();
        let mut loose: Vec<&str> = Vec::new();
        for p in shape
            .paths
            .iter()
            .filter(|p| p.starts_with(area.as_str()) && p[area.len()..].starts_with('/'))
        {
            let segs: Vec<&str> = p.split('/').collect();
            if segs.len() == depth + 1 {
                loose.push(p);
            } else {
                subfolders.insert(segs[depth]);
            }
        }
        // A convention the workspace follows: some folder here has the file the rule names.
        // A rule nobody here follows (a workspace that keeps no batons, or one whose dialect
        // doesn't see its projects) would only raise noise, so its checks wait.
        let in_use = |p: &Placement| {
            subfolders.iter().any(|sub| {
                full_match(sub, &p.folder)
                    && shape
                        .paths
                        .contains(format!("{area}/{sub}/{}", p.file).as_str())
            })
        };
        let ps: Vec<&Placement> = ps.into_iter().filter(|p| in_use(p)).collect();
        if ps.is_empty() {
            continue;
        }
        // The rules that say a folder's name: the project's own file (its README), or, when the
        // layout has none, its baton.
        let naming: Vec<&&Placement> = {
            let own: Vec<&&Placement> = ps.iter().filter(|p| !p.baton).collect();
            if own.is_empty() {
                ps.iter().collect()
            } else {
                own
            }
        };
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for sub in subfolders.into_iter().filter(|s| !ignored_folder(s)) {
            let folder = format!("{area}/{sub}");
            let named = naming.iter().any(|p| full_match(sub, &p.folder));
            if !named {
                let p = naming[0];
                out.push(Found {
                    issue: issue(
                        "projects.name",
                        "structure",
                        &folder,
                        format!(
                            "This folder is in the projects area, but its name doesn't follow the layout's pattern for a project ({}), so the engine doesn't read it as one.",
                            p.folder
                        ),
                        format!(
                            "Ask the owner: rename it to fit {}, or move it out of {area} if it isn't a project.",
                            p.folder
                        ),
                        "decide",
                    ),
                    rule: layout_rule(p.rule),
                    route: FindingRoute::Ask,
                });
                continue;
            }
            // The project's own file can be any one the layout names for this folder (a README,
            // or wsx's PROJECT.md): having one of them is enough.
            let has_own = ps.iter().any(|p| {
                !p.baton
                    && literal(&p.file)
                    && full_match(sub, &p.folder)
                    && shape
                        .paths
                        .contains(format!("{folder}/{}", p.file).as_str())
            });
            for p in ps
                .iter()
                .filter(|p| literal(&p.file) && full_match(sub, &p.folder))
            {
                let want = format!("{folder}/{}", p.file);
                // One finding per missing file, even when two rules name it; and only one for a
                // missing project file, naming the layout's first.
                let key = if p.baton {
                    want.clone()
                } else {
                    format!("{folder}/<own>")
                };
                if (!p.baton && has_own) || shape.paths.contains(want.as_str()) || !seen.insert(key)
                {
                    continue;
                }
                let (check, summary, fix) = if p.baton {
                    (
                        "projects.baton",
                        format!(
                            "This project has no baton ({}), so an agent starting here can't find where to pick up.",
                            p.file
                        ),
                        format!(
                            "Ask the project's agent to start {} from the baton template, with a Live handoff and a Next action.",
                            p.file
                        ),
                    )
                } else {
                    (
                        "projects.readme",
                        format!(
                            "This project has no {}, so nothing says what it is or gives it an ID.",
                            p.file
                        ),
                        format!(
                            "Ask the project's agent to write {}: what the project is, its status and its ID.",
                            p.file
                        ),
                    )
                };
                out.push(Found {
                    issue: issue(check, "structure", &folder, summary, fix, "edit"),
                    rule: layout_rule(p.rule),
                    route: FindingRoute::Ask,
                });
            }
        }
        for path in loose.into_iter().filter(|p| !area_note(name(p))) {
            let route = if shape.project_work(path) {
                FindingRoute::Ask
            } else {
                FindingRoute::Correction
            };
            out.push(Found {
                issue: issue(
                    "projects.stray",
                    "should-move",
                    path,
                    format!("This file is loose in the projects area ({area}), outside every project."),
                    match route {
                        FindingRoute::Ask => "Ask the owner which project it belongs to; its agent moves it there.".to_owned(),
                        FindingRoute::Correction => "Move it to the project it belongs to, or to the archive, with a notice.".to_owned(),
                    },
                    "move",
                ),
                rule: layout_rule(naming[0].rule),
                route,
            });
        }
    }
}

/// `projects.next-action`: each typed baton's Live handoff names a Next action.
fn next_action(snap: &Snapshot, shape: &Shape, out: &mut Vec<Found>) {
    for f in snap.files.iter().filter(|f| is_typed_baton(f)) {
        let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join(&f.path)) else {
            continue;
        };
        let fields = crate::facts::baton_fields(&text);
        // No Live handoff at all is `batons.template`'s.
        let has_handoff = text.lines().any(|l| {
            let n = l.chars().take_while(|&c| c == '#').count();
            n > 0 && l[n..].starts_with(' ') && l.to_lowercase().contains("live handoff")
        });
        if !has_handoff {
            continue;
        }
        let next = fields
            .iter()
            .find(|(k, _)| *k == "next" || k.starts_with("next_action"));
        let summary = match next {
            None => {
                "This baton's Live handoff has no Next action, so the next agent doesn't know what to do first."
            }
            Some((_, v)) if placeholder(v) => {
                "This baton's Next action is still the template's placeholder, so the next agent doesn't know what to do first."
            }
            Some(_) => continue,
        };
        let rule = rule_for(shape.layout, &f.path).map_or_else(|| "layout".to_owned(), layout_rule);
        out.push(Found {
            issue: issue(
                "projects.next-action",
                "structure",
                &f.path,
                summary.to_owned(),
                "Ask the project's owner or agent for the very next step, and set it as the Live handoff's Next action.".to_owned(),
                "decide",
            ),
            rule,
            route: FindingRoute::Ask,
        });
    }
}

/// `projects.wrong-layer`: project context outside the projects, and workspace-layer files
/// inside one.
fn wrong_layer(snap: &Snapshot, shape: &Shape, out: &mut Vec<Found>) {
    // The rule that says where projects live: the first placement's, or a project rule.
    let Some(home) = shape.placements.first().map(|p| p.rule).or_else(|| {
        shape
            .layout
            .rules
            .iter()
            .find(|r| r.node_type == NodeType::Project)
    }) else {
        return;
    };
    for f in snap.files.iter().filter(|f| f.class == "typed") {
        if crate::is_template(f) || matches!(f.node_type.as_deref(), Some("archive" | "template")) {
            continue;
        }
        let said = f
            .frontmatter
            .as_ref()
            .and_then(|fm| fm.get("type"))
            .and_then(|v| v.as_str())
            .map(str::to_ascii_lowercase);
        let inside = shape.project_of(&f.path);
        let (summary, fix) = match inside {
            Some(project) => {
                let Some(kind) = said.as_deref().filter(|k| WORKSPACE_KINDS.contains(k)) else {
                    continue;
                };
                (
                    format!(
                        "This file says it's {} {kind}, but it sits inside the project {project}, where agents loading {kind}s don't look.",
                        if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
                            "an"
                        } else {
                            "a"
                        }
                    ),
                    format!(
                        "Ask the owner: move it to the workspace's {kind} layer, or change its type if it's the project's own note."
                    ),
                )
            }
            None => {
                let baton = crate::batons::is_baton(&f.path);
                let project = said.as_deref() == Some("project");
                if !(baton || project) || f.node_type.as_deref() == Some("project") {
                    continue;
                }
                (
                    if baton {
                        "This baton sits outside every project, so no project's agent finds it.".to_owned()
                    } else {
                        "This note says it's a project, but it sits outside the projects area, so the engine doesn't read it as one.".to_owned()
                    },
                    "Ask the owner which project it belongs to; its agent moves it into that project's folder.".to_owned(),
                )
            }
        };
        out.push(Found {
            issue: issue(
                "projects.wrong-layer",
                "project-mixed",
                &f.path,
                summary,
                fix,
                "move",
            ),
            rule: layout_rule(home),
            route: FindingRoute::Ask,
        });
    }
}

/// Adds the `projects.*` issues to a run's issues, in the report's order. `sy_check::run` calls
/// it with the index's layout.
pub fn check(snap: &Snapshot, layout: &Layout, issues: &mut Vec<Issue>) {
    let shape = Shape::read(snap, layout);
    issues.extend(find(snap, &shape).into_iter().map(|f| f.issue));
    issues.sort_by(|a, b| (a.severity, &a.check, &a.nodes).cmp(&(b.severity, &b.check, &b.nodes)));
}

/// How each check's findings reach a person (D267): live when it blocks or misleads agents.
/// The scheduled lint and the weekly digest (L7.2) mark every finding with it.
pub fn delivery(check: &str) -> FindingDelivery {
    match check {
        "projects.baton"
        | "projects.next-action"
        | "projects.wrong-layer"
        | "batons.template"
        | "links.resolve"
        | "links.ambiguous"
        | "editors.changed" => FindingDelivery::Live,
        c if c.starts_with("facts.") => FindingDelivery::Live,
        _ => FindingDelivery::Digest,
    }
}

/// Every project, with every issue the run found in it (`issues`: a run's report, which already
/// holds the `projects.*` issues) and the rule each serves. Issues about a project's folder or
/// its files belong to it; a stray or a misnamed folder belongs to the folder it names.
pub fn report(snap: &Snapshot, layout: &Layout, issues: &[Issue]) -> Vec<ProjectCheck> {
    let shape = Shape::read(snap, layout);
    let found = find(snap, &shape);
    let rules: BTreeMap<(&str, &str), (&str, FindingRoute)> = found
        .iter()
        .map(|f| {
            (
                (f.issue.check.as_str(), f.issue.nodes[0].as_str()),
                (f.rule.as_str(), f.route),
            )
        })
        .collect();
    let readme_title = |folder: &str| -> Option<String> {
        snap.files
            .iter()
            .find(|f| {
                parent(&f.path) == folder
                    && f.node_type.as_deref() == Some("project")
                    && !crate::batons::is_baton(&f.path)
            })
            .and_then(|f| f.title.clone())
    };
    let mut by: BTreeMap<String, ProjectCheck> = BTreeMap::new();
    let new = |folder: &str| -> ProjectCheck {
        ProjectCheck {
            folder: folder.to_owned(),
            title: readme_title(folder).unwrap_or_else(|| name(folder).to_owned()),
            baton: snap
                .files
                .iter()
                .find(|f| parent(&f.path) == folder && is_typed_baton(f))
                .map(|f| f.path.clone()),
            project: shape.folders.contains(folder),
            findings: Vec::new(),
        }
    };
    for folder in shape
        .folders
        .iter()
        .filter(|d| shape.project_of(&format!("{d}/x")) == Some(d.as_str()))
    {
        by.insert(folder.clone(), new(folder));
    }
    for i in issues {
        let Some(node) = i.nodes.first() else {
            continue;
        };
        let own = rules.get(&(i.check.as_str(), node.as_str()));
        let folder = match (shape.project_of(node), own) {
            (Some(p), _) => p.to_owned(),
            // A folder finding names the folder itself.
            (None, Some(_)) if !shape.paths.contains(node.as_str()) => node.clone(),
            // A stray or a project note outside: it's the workspace's, filed under its area.
            (None, Some(_)) => parent(node).to_owned(),
            (None, None) => continue,
        };
        let (rule, route) = match own {
            Some((r, route)) => ((*r).to_owned(), *route),
            None => (
                rule_for(layout, node)
                    .or_else(|| shape.placements.first().map(|p| p.rule))
                    .map_or_else(|| "layout".to_owned(), layout_rule),
                FindingRoute::Ask,
            ),
        };
        by.entry(folder.clone())
            .or_insert_with(|| new(&folder))
            .findings
            .push(ProjectFinding {
                issue: i.clone(),
                rule,
                route,
                delivery: delivery(&i.check),
            });
    }
    let mut out: Vec<ProjectCheck> = by.into_values().collect();
    for p in &mut out {
        p.findings.sort_by(|a, b| {
            (a.issue.severity, &a.issue.check, &a.issue.nodes).cmp(&(
                b.issue.severity,
                &b.issue.check,
                &b.issue.nodes,
            ))
        });
    }
    out
}

/// [`report`] over an index: runs the checks, then sorts their issues by project.
pub fn report_for(index: &sy_index::Index) -> Result<Vec<ProjectCheck>, String> {
    let snap = Snapshot::read(index)?;
    let run = crate::run(index)?;
    Ok(report(&snap, index.layout(), &run.issues))
}

#[cfg(test)]
mod tests;
