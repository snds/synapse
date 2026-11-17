//! Graph derivation (Stage L item L4.2; plan 18 §5.4, D248): a harness's design view as nodes,
//! typed ports, typed edges and a layout, built from the files, never laid out by hand (X11).
//!
//! The graph reads left to right, as the SY-41 design draws it:
//!
//! - **Column 0, reads:** what the harness loads before the work (its load chain, foundations
//!   first), then each file a criterion reads, then what this workspace can't supply.
//! - **Column 1, steps:** "Make the …" (the work), then "Self-check" under it.
//! - **Column 2, gates, then tools:** each `must` and `must not`, in the harness's order, then the
//!   tools those gates call, under them.
//!
//! Edges are typed (the Graph Edge kinds): **context** (what a step reads, and the work handed to
//! the self-check), **check** (the self-check to each gate) and **tool** (a gate to the tool that
//! decides it). Each node lists its ports by edge kind, so it shows what it takes in and gives out.
//!
//! The same harness and workspace always give the same graph, byte for byte: ids come from paths
//! and criterion ids, and every order comes from the harness or its load set, never from a hash
//! map. The layout is a fixed grid in the design's sizes, so the app can draw it as it is, or hand
//! the `column` and `row` to ELK as a layered order. Large columns are split into groups the app
//! can collapse.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::brief::{plan, selector_words};
use crate::catalog::gates;
use crate::model::{Check, Harness};
use crate::resolve::{State, Workspace};

/// A node's width and height, as the Graph Node component draws it.
pub const NODE_W: u32 = 208;
pub const NODE_H: u32 = 62;
/// From one column's left edge to the next.
pub const COLUMN_PITCH: u32 = 264;
/// From one node's top to the next in a column.
pub const ROW_PITCH: u32 = 100;
/// The steps sit further apart, so the work's edge into the self-check shows.
pub const STEP_PITCH: u32 = 150;
/// Extra space between the last gate and the first tool under it.
pub const TOOL_GAP: u32 = 40;
/// More reads, gates or tools than this, and their groups start collapsed.
pub const COLLAPSE_AT: usize = 8;

pub const WORK: &str = "step:work";
pub const SELF_CHECK: &str = "step:self-check";

/// What a node is: the Graph Node component's `Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "HarnessNodeKind")]
pub enum NodeKind {
    Read,
    Step,
    Gate,
    Tool,
}

/// What an edge carries: the Graph Edge component's `Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "HarnessEdgeKind")]
pub enum EdgeKind {
    /// What a step reads.
    Context,
    /// A gate the work must pass.
    Check,
    /// A gate calling the tool that decides it.
    Tool,
}

/// Whether the workspace supplies what a node stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "HarnessSupply")]
pub enum Supply {
    /// It's here.
    Ready,
    /// This workspace doesn't have it: a reading gap, or a check with no tool.
    Missing,
    /// Bound when a task starts (the task's intent or plan).
    PerTask,
    /// Bound per project (the project's own values).
    PerProject,
}

/// One port: a node takes in or gives out one kind of edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "HarnessPort")]
pub struct Port {
    /// `in:<kind>` or `out:<kind>`, unique on its node.
    pub id: String,
    pub kind: EdgeKind,
}

/// Where a node sits: its layered order and its box, top-left origin, in the design's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "HarnessPlace")]
pub struct Place {
    pub column: u32,
    /// Its order in its column, from the top.
    pub row: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// One node in the diagram.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "HarnessNode")]
pub struct Node {
    /// Stable: `read:<path>`, `need:<words>`, `step:work`, `step:self-check`, `gate:<criterion>`,
    /// `tool:<check or manifest>`.
    pub id: String,
    pub kind: NodeKind,
    pub title: String,
    /// A line under the title: the file's path, a gate's statement, a tool's rule.
    pub detail: String,
    /// The file behind it, in the workspace, when there is one.
    pub path: Option<String>,
    /// Where it comes from: a source id, `workspace`, `built in`, or none.
    pub from: Option<String>,
    /// A read's place in the load chain (`foundation`, `hub`, `spoke`, `skill`) or the kind of
    /// file it is (`knowledge`, `framework`, …); a gate's class (`measured`, `judged`, `person`,
    /// `unbound`); a tool's (`built-in`, `workspace`, `none`).
    pub role: String,
    /// A gate's level: `must` or `must-not`.
    pub level: Option<String>,
    /// A gate's verdict counts toward pass or fail today.
    pub counts: Option<bool>,
    pub supply: Supply,
    /// Read before the work: in the load set.
    pub loaded: bool,
    /// The criteria it serves: a read's, the self-check's (all of them), a gate's own, a tool's.
    pub criteria: Vec<String>,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    /// The group it collapses into, when it has one.
    pub group: Option<String>,
    pub place: Place,
}

/// One typed edge, from a node's output port to another's input port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "HarnessEdge")]
pub struct Edge {
    /// `<from>><to>`.
    pub id: String,
    pub kind: EdgeKind,
    pub from: String,
    pub from_port: String,
    pub to: String,
    pub to_port: String,
}

/// Nodes of one kind in one column that collapse into one Graph Node (`Kind=Group`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "HarnessGroup")]
pub struct Group {
    /// `group:<kind>:<role>`.
    pub id: String,
    pub kind: NodeKind,
    pub title: String,
    pub members: Vec<String>,
    /// Starts collapsed: there are more than [`COLLAPSE_AT`] nodes of its kind, and it holds more
    /// than one.
    pub collapsed: bool,
}

/// A harness's design-view graph.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "HarnessGraph")]
pub struct Graph {
    pub harness: String,
    pub version: u32,
    /// The harness's hash: a graph drawn from another hash is stale.
    pub hash: String,
    pub title: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
    /// The canvas the layout fills.
    pub width: u32,
    pub height: u32,
}

impl Graph {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

fn port(dir: &str, kind: EdgeKind) -> Port {
    let k = match kind {
        EdgeKind::Context => "context",
        EdgeKind::Check => "check",
        EdgeKind::Tool => "tool",
    };
    Port {
        id: format!("{dir}:{k}"),
        kind,
    }
}

fn blank(id: String, kind: NodeKind, title: String) -> Node {
    Node {
        id,
        kind,
        title,
        detail: String::new(),
        path: None,
        from: None,
        role: String::new(),
        level: None,
        counts: None,
        supply: Supply::Ready,
        loaded: false,
        criteria: Vec::new(),
        inputs: Vec::new(),
        outputs: Vec::new(),
        group: None,
        place: Place {
            column: 0,
            row: 0,
            x: 0,
            y: 0,
            width: NODE_W,
            height: NODE_H,
        },
    }
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_owned()
}

/// A read's title: a skill by its name, any other file by its name.
fn read_title(ws: &Workspace, path: &str) -> String {
    if let Some(s) = ws.skills.iter().find(|s| s.path == path) {
        return format!("{} skill", s.name);
    }
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// A read's place in the load chain, or the kind of file it is.
fn read_role(ws: &Workspace, path: &str) -> String {
    if let Some(s) = ws.skills.iter().find(|s| s.path == path) {
        let tier = s
            .tier
            .clone()
            .or_else(|| ws.router.tier(&s.name).map(str::to_owned));
        return match tier.as_deref() {
            Some(t @ ("foundation" | "hub" | "spoke")) => t.to_owned(),
            _ if ws.is_hub(s) => "hub".to_owned(),
            _ => "skill".to_owned(),
        };
    }
    ws.docs
        .iter()
        .find(|d| d.path == path)
        .map(|d| d.kind.clone())
        .filter(|k| !k.is_empty())
        .unwrap_or_else(|| "file".to_owned())
}

/// The step that makes the output: "Make the component spec".
fn work_title(h: &Harness) -> String {
    let words = h.scope.output.replace(['-', '_', '.'], " ");
    let words = words.trim();
    if words.is_empty() {
        "Do the work".to_owned()
    } else {
        format!("Make the {words}")
    }
}

fn push_edge(edges: &mut Vec<Edge>, kind: EdgeKind, from: &str, to: &str) {
    let id = format!("{from}>{to}");
    if edges.iter().any(|e| e.id == id) {
        return;
    }
    edges.push(Edge {
        id,
        kind,
        from: from.to_owned(),
        from_port: port("out", kind).id,
        to: to.to_owned(),
        to_port: port("in", kind).id,
    });
}

/// The design-view graph of `h` bound to `ws`. `source_of` names the source a workspace path was
/// adopted from (none for the workspace's own files), as the catalog does.
pub fn graph(h: &Harness, ws: &Workspace, source_of: &dyn Fn(&str) -> Option<String>) -> Graph {
    let p = plan(h, ws, "");
    let from = |path: &str| source_of(path).unwrap_or_else(|| "workspace".to_owned());
    let mut nodes: Vec<Node> = Vec::new();
    let mut edges: Vec<Edge> = Vec::new();

    // Reads: the load set first, in its order (foundations first), then what criteria name.
    let mut reads: Vec<Node> = Vec::new();
    let read_node = |path: &str| {
        let mut n = blank(format!("read:{path}"), NodeKind::Read, read_title(ws, path));
        n.detail = path.to_owned();
        n.path = Some(path.to_owned());
        n.from = Some(from(path));
        n.role = read_role(ws, path);
        n
    };
    for path in &p.load_set {
        if reads.iter().any(|r| r.path.as_deref() == Some(path)) {
            continue;
        }
        let mut n = read_node(path);
        n.loaded = true;
        reads.push(n);
    }
    let mut needs: Vec<Node> = Vec::new();
    for c in &p.resolution.criteria {
        for b in &c.supply {
            match b.state {
                State::Resolved => {
                    for path in &b.paths {
                        let i = match reads.iter().position(|r| r.path.as_deref() == Some(path)) {
                            Some(i) => i,
                            None => {
                                reads.push(read_node(path));
                                reads.len() - 1
                            }
                        };
                        if !reads[i].criteria.contains(&c.id) {
                            reads[i].criteria.push(c.id.clone());
                        }
                    }
                }
                State::Gap | State::TaskBound | State::ProjectBound => {
                    let words = selector_words(&b.selector, false);
                    let id = format!("need:{}", slug(&words));
                    let i = match needs.iter().position(|n| n.id == id) {
                        Some(i) => i,
                        None => {
                            let mut n = blank(id, NodeKind::Read, words);
                            n.detail = b.note.clone();
                            n.supply = match b.state {
                                State::TaskBound => Supply::PerTask,
                                State::ProjectBound => Supply::PerProject,
                                _ => Supply::Missing,
                            };
                            n.role = match n.supply {
                                Supply::Missing => "missing",
                                Supply::PerTask => "per-task",
                                _ => "per-project",
                            }
                            .to_owned();
                            needs.push(n);
                            needs.len() - 1
                        }
                    };
                    if !needs[i].criteria.contains(&c.id) {
                        needs[i].criteria.push(c.id.clone());
                    }
                }
            }
        }
    }
    reads.extend(needs);
    for r in &mut reads {
        r.outputs.push(port("out", EdgeKind::Context));
    }

    // The two steps.
    let mut work = blank(WORK.to_owned(), NodeKind::Step, work_title(h));
    work.detail = h.summary.clone().unwrap_or_default();
    work.role = "work".to_owned();
    work.inputs.push(port("in", EdgeKind::Context));
    work.outputs.push(port("out", EdgeKind::Context));
    let mut check = blank(
        SELF_CHECK.to_owned(),
        NodeKind::Step,
        "Self-check".to_owned(),
    );
    check.detail = "Checks the work against every criterion before it claims done.".to_owned();
    check.role = "self-check".to_owned();
    check.criteria = h.criteria.iter().map(|c| c.id.clone()).collect();
    check.inputs.push(port("in", EdgeKind::Context));
    check.outputs.push(port("out", EdgeKind::Check));

    for r in &reads {
        if r.loaded {
            push_edge(&mut edges, EdgeKind::Context, &r.id, WORK);
        }
        if !r.criteria.is_empty() {
            push_edge(&mut edges, EdgeKind::Context, &r.id, SELF_CHECK);
        }
    }
    push_edge(&mut edges, EdgeKind::Context, WORK, SELF_CHECK);

    // Gates, in the harness's order, and the tools that decide the measured ones.
    let mut gate_nodes: Vec<Node> = Vec::new();
    let mut tools: Vec<Node> = Vec::new();
    for g in gates(h) {
        let id = format!("gate:{}", g.id);
        let mut n = blank(id.clone(), NodeKind::Gate, g.statement.clone());
        n.detail = format!("{}: {}", g.id, g.by);
        n.role = g.class.clone();
        n.level = Some(g.level.clone());
        n.counts = Some(g.counts);
        n.criteria = vec![g.id.clone()];
        n.inputs.push(port("in", EdgeKind::Check));
        push_edge(&mut edges, EdgeKind::Check, SELF_CHECK, &id);
        let measured = h
            .criteria
            .iter()
            .find(|c| c.id == g.id)
            .and_then(|c| match &c.check {
                Check::Measured { check, .. } => Some(check.clone()),
                _ => None,
            });
        if let Some(check_id) = measured {
            let mut deciders: Vec<Node> = Vec::new();
            if let Some(b) = crate::checks::bind(&check_id) {
                let mut t = blank(
                    format!("tool:{check_id}"),
                    NodeKind::Tool,
                    format!("sy check {check_id}"),
                );
                t.detail = b.rule.to_owned();
                t.from = Some("built in".to_owned());
                t.role = "built-in".to_owned();
                deciders.push(t);
            }
            for tool in ws
                .tools()
                .iter()
                .filter(|t| t.manifest.implements.contains(&check_id))
            {
                let mut t = blank(
                    format!("tool:{}", tool.manifest_path),
                    NodeKind::Tool,
                    tool.manifest.name.clone(),
                );
                t.detail = tool.manifest.description.clone().unwrap_or_default();
                t.path = Some(tool.manifest_path.clone());
                t.from = Some(from(&tool.manifest_path));
                t.role = "workspace".to_owned();
                deciders.push(t);
            }
            if deciders.is_empty() {
                let mut t = blank(format!("tool:{check_id}"), NodeKind::Tool, check_id.clone());
                t.detail = "No tool here decides this check.".to_owned();
                t.role = "none".to_owned();
                t.supply = Supply::Missing;
                deciders.push(t);
            }
            n.outputs.push(port("out", EdgeKind::Tool));
            for mut t in deciders {
                push_edge(&mut edges, EdgeKind::Tool, &id, &t.id);
                match tools.iter_mut().find(|x| x.id == t.id) {
                    Some(x) => x.criteria.push(g.id.clone()),
                    None => {
                        t.criteria.push(g.id.clone());
                        t.inputs.push(port("in", EdgeKind::Tool));
                        tools.push(t);
                    }
                }
            }
        }
        gate_nodes.push(n);
    }

    let groups = group(&mut reads, &mut gate_nodes, &mut tools);
    let (width, height) = lay_out(
        &mut reads,
        &mut work,
        &mut check,
        &mut gate_nodes,
        &mut tools,
    );

    nodes.extend(reads);
    nodes.push(work);
    nodes.push(check);
    nodes.extend(gate_nodes);
    nodes.extend(tools);
    Graph {
        harness: h.id.clone(),
        version: h.version,
        hash: h.hash(),
        title: h.title.clone(),
        nodes,
        edges,
        groups,
        width,
        height,
    }
}

/// A role's words for a group's title.
fn group_title(kind: NodeKind, role: &str) -> String {
    match (kind, role) {
        (NodeKind::Read, "foundation") => "Foundations".to_owned(),
        (NodeKind::Read, "hub") => "Hub".to_owned(),
        (NodeKind::Read, "spoke") => "Spokes".to_owned(),
        (NodeKind::Read, "skill") => "Other skills".to_owned(),
        (NodeKind::Read, "missing") => "Missing here".to_owned(),
        (NodeKind::Read, "per-task") => "Bound per task".to_owned(),
        (NodeKind::Read, "per-project") => "Bound per project".to_owned(),
        (NodeKind::Read, other) => format!("Reading: {other}"),
        (NodeKind::Gate, class) => format!("Gates: {class}"),
        (NodeKind::Tool, _) => "Tools".to_owned(),
        (NodeKind::Step, _) => "Steps".to_owned(),
    }
}

/// Groups reads and gates by role and tools as one, in first-seen order.
fn group(reads: &mut [Node], gates: &mut [Node], tools: &mut [Node]) -> Vec<Group> {
    let mut out = Vec::new();
    let long = reads.len() > COLLAPSE_AT;
    out.extend(group_column(reads, NodeKind::Read, long, |n| {
        n.role.clone()
    }));
    let long = gates.len() > COLLAPSE_AT;
    out.extend(group_column(gates, NodeKind::Gate, long, |n| {
        n.role.clone()
    }));
    let long = tools.len() > COLLAPSE_AT;
    out.extend(group_column(tools, NodeKind::Tool, long, |_| {
        "tools".to_owned()
    }));
    out
}

fn group_column(
    nodes: &mut [Node],
    kind: NodeKind,
    long: bool,
    key: impl Fn(&Node) -> String,
) -> Vec<Group> {
    let k = match kind {
        NodeKind::Read => "read",
        NodeKind::Step => "step",
        NodeKind::Gate => "gate",
        NodeKind::Tool => "tool",
    };
    let mut groups: Vec<Group> = Vec::new();
    for n in nodes.iter_mut() {
        let role = key(n);
        let id = format!("group:{k}:{}", slug(&role));
        match groups.iter_mut().find(|g| g.id == id) {
            Some(g) => g.members.push(n.id.clone()),
            None => groups.push(Group {
                id: id.clone(),
                kind,
                title: group_title(kind, &role),
                members: vec![n.id.clone()],
                collapsed: false,
            }),
        }
        n.group = Some(id);
    }
    for g in &mut groups {
        g.collapsed = long && g.members.len() > 1;
    }
    groups
}

/// Places every node on the design's grid: reads in column 0; the work, then the self-check, in
/// column 1; gates, then their tools, in column 2. Each column is centred on the tallest.
fn lay_out(
    reads: &mut [Node],
    work: &mut Node,
    check: &mut Node,
    gates: &mut [Node],
    tools: &mut [Node],
) -> (u32, u32) {
    // Each column's nodes with their y before centring.
    let mut columns: BTreeMap<u32, Vec<(&mut Node, u32)>> = BTreeMap::new();
    let mut y = 0;
    for n in reads.iter_mut() {
        columns.entry(0).or_default().push((n, y));
        y += ROW_PITCH;
    }
    columns.entry(1).or_default().push((work, 0));
    columns.entry(1).or_default().push((check, STEP_PITCH));
    let mut y = 0;
    for n in gates.iter_mut() {
        columns.entry(2).or_default().push((n, y));
        y += ROW_PITCH;
    }
    if !tools.is_empty() && y > 0 {
        y += TOOL_GAP;
    }
    for n in tools.iter_mut() {
        columns.entry(2).or_default().push((n, y));
        y += ROW_PITCH;
    }
    let tall = |col: &Vec<(&mut Node, u32)>| col.last().map_or(0, |(_, y)| y + NODE_H);
    let height = columns.values().map(tall).max().unwrap_or(NODE_H);
    let width = columns.keys().max().map_or(0, |c| c * COLUMN_PITCH) + NODE_W;
    for (c, col) in columns.iter_mut() {
        let shift = (height - tall(col)) / 2;
        for (row, (n, y)) in col.iter_mut().enumerate() {
            n.place = Place {
                column: *c,
                row: row as u32,
                x: c * COLUMN_PITCH,
                y: *y + shift,
                width: NODE_W,
                height: NODE_H,
            };
        }
    }
    (width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_plain() {
        assert_eq!(
            slug("knowledge on tokens, colour"),
            "knowledge-on-tokens-colour"
        );
        assert_eq!(slug("the task's intent"), "the-task-s-intent");
    }
}
