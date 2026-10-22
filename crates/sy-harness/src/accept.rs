//! Accepting a supply plan (Stage H item 21, D128): each requirement becomes one proposal, so a
//! person applies, rejects or undoes each on its own through the proposal flow (`sy apply`,
//! `sy undo`). A wire is a frontmatter edit made in the file's own encoding and line endings; a
//! draft is a new file. The writer's rules hold: compare and swap, all or nothing, inside the
//! workspace only.

use std::path::Path;

use sy_write::encoding;
use sy_write::proposal::{Change, Proposal, inside};

use crate::compile::{Requirement, SupplyPlan, wire_text};

/// One requirement's proposal, with what must be accepted before it.
#[derive(Debug, Clone)]
pub struct Accepted {
    pub requirement: String,
    /// Requirements whose drafts this one leans on (a spoke's new hub): accept those first.
    pub needs: Vec<String>,
    pub proposal: Proposal,
}

/// The requirements a requirement's draft leans on: the drafted hub its spokes or foundation
/// hang from, and the drafted foundation a drafted hub loads first.
pub(crate) fn needs(plan: &SupplyPlan, r: &Requirement) -> Vec<String> {
    let drafted = |node: &str| {
        plan.requirements
            .iter()
            .filter(|o| {
                o.id != r.id && o.node == node && o.area == r.area && o.fill.draft.is_some()
            })
            .map(|o| o.id.clone())
            .collect::<Vec<_>>()
    };
    match r.node.as_str() {
        "spokes" | "foundation" if r.fill.draft.is_some() || !r.fill.wires.is_empty() => {
            drafted("hub")
        }
        _ => Vec::new(),
    }
}

/// A wire's edit to one file, made on its current bytes.
fn wired(root: &Path, path: &str, wires: &[&crate::compile::Wire]) -> Result<Change, String> {
    let at = inside(root, path).map_err(|e| e.to_string())?;
    let bytes = sy_model::text::read_capped(&at).map_err(|e| format!("{path}: {e}"))?;
    let (text, enc) = encoding::decode(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let mut out = text.replace("\r\n", "\n");
    for w in wires {
        out = wire_text(&out, w);
    }
    if enc.ending == "\r\n" {
        out = out.replace('\n', "\r\n");
    }
    Ok(Change::new(path, bytes, encoding::encode(&out, enc)))
}

/// The plan's proposals, one per requirement in plan order, for the requirement ids in `only` (all
/// when it's empty). A draft over a file that exists is refused: the plan is stale.
pub fn proposals(plan: &SupplyPlan, root: &Path, only: &[String]) -> Result<Vec<Accepted>, String> {
    let mut out = Vec::new();
    for r in &plan.requirements {
        if !only.is_empty() && !only.contains(&r.id) {
            continue;
        }
        let mut changes = Vec::new();
        let mut files: Vec<&str> = r.fill.wires.iter().map(|w| w.path.as_str()).collect();
        files.dedup();
        for f in files {
            let ws: Vec<_> = r.fill.wires.iter().filter(|w| w.path == f).collect();
            changes.push(wired(root, f, &ws)?);
        }
        if let Some(d) = &r.fill.draft {
            let at = inside(root, &d.path).map_err(|e| e.to_string())?;
            if at.exists() {
                return Err(format!(
                    "{}: {} exists now; compile the plan again",
                    r.id, d.path
                ));
            }
            changes.push(Change::new(
                &d.path,
                Vec::new(),
                d.content.clone().into_bytes(),
            ));
        }
        if changes.is_empty() {
            continue;
        }
        let needs = needs(plan, r);
        let what = match (&r.fill.draft, r.fill.wires.first()) {
            (Some(d), _) => d.path.clone(),
            (None, Some(w)) => format!("{} in {}", w.field, w.path),
            _ => String::new(),
        };
        let serves: Vec<String> = r
            .needed_by
            .iter()
            .map(|n| format!("{} {}", n.harness, n.criterion))
            .collect();
        let mut why = format!(
            "Harness compiler, role {} v{}: {} {} [{}] serves {}.",
            plan.role.id,
            plan.role.version,
            r.fill.action,
            r.node,
            r.words.join(", "),
            serves.join(", ")
        );
        if !needs.is_empty() {
            why.push_str(&format!(" Accept {} first.", needs.join(", ")));
        }
        out.push(Accepted {
            requirement: r.id.clone(),
            needs,
            proposal: Proposal {
                title: format!("Supply {}: {} {}", r.id, r.fill.action, what),
                why,
                changes,
            },
        });
    }
    Ok(out)
}
