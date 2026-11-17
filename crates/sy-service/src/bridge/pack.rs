//! The chat's context packer (Stage L item L1.3, plan 18 §3.1): a chat scoped to an item starts
//! with that item and its directions, not the whole workspace.
//!
//! - **The item first, then its directions.** The packer lists the item's direction steps in the
//!   order an agent reads them, each with its hash, then packs the item's own text and as many of
//!   the steps' texts as fit the budget. A step that doesn't fit is named, so the agent can `read`
//!   it.
//! - **Within a token budget** ([`BUDGET`], about four bytes a token, as `directions` counts). The
//!   item gets the room first; if it alone is too big, it is cut and the cut is said.
//! - **Fenced as data (LS1).** Every text goes through [`crate::mcp::bounded`], the same bounds as
//!   the `read` tool: inside `<item-data>`, with a closing tag defused and hidden characters
//!   shown. The packer reads through the tools' own checks ([`Surface::item_texts`]), so a scope
//!   can't reach an excluded file or `.git`.
//! - **Directions are a seam** ([`Directions`]). [`SummaryDirections`] (L3.4) is
//!   `directions(item)`: the load chain with what only loads before the item read at L1 from its
//!   summary, which is packed in place of the file. [`ToolDirections`] asks the `directions` tool.
//!
//! Reference: `docs/stage-l/chat-context.md`.

use std::path::Path;

use serde_json::{Value, json};

use super::{Packer, Pointer, Scope};
use crate::mcp::{Surface, bounded};

/// The budget a packed context keeps within, in tokens.
pub const BUDGET: usize = 8_000;
/// About how many bytes make a token, as `directions` counts them.
const BYTES_PER_TOKEN: usize = 4;
/// The least room worth packing a cut item into, in bytes.
const MIN_CUT: usize = 400;

/// One step of an item's directions: a file to read, why, and the hash it had.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub path: String,
    pub hash: String,
    pub why: String,
    pub tokens: u64,
    /// For a step read at L0 or L1: the summary, packed in place of the file.
    pub summary: Option<String>,
}

/// Where an item's directions come from: [`SummaryDirections`] (L3.4) by default.
pub trait Directions: Send + Sync {
    fn steps(&self, surface: &Surface, item: &str) -> Result<Vec<Step>, String>;
}

/// `directions(item)` (L3.4, `sy_direct::directions`): each step hashed, what only loads before
/// the item read at L1 from its fresh summary.
pub struct SummaryDirections;

impl Directions for SummaryDirections {
    fn steps(&self, surface: &Surface, item: &str) -> Result<Vec<Step>, String> {
        let d = surface.item_directions(Some(item), None)?;
        Ok(d.direction
            .steps
            .into_iter()
            .map(|s| Step {
                summary: d.summaries.get(&s.path).cloned(),
                path: s.path,
                hash: s.hash,
                why: s.why.unwrap_or_default(),
                tokens: s.tokens.unwrap_or(0),
            })
            .collect())
    }
}

/// The directions through the `directions` tool, as an agent sees them (L1.1).
pub struct ToolDirections;

impl Directions for ToolDirections {
    fn steps(&self, surface: &Surface, item: &str) -> Result<Vec<Step>, String> {
        let (text, error) = surface.call("directions", &json!({ "item": item }), None);
        if error {
            return Err(text);
        }
        // The answer is one JSON value, then maybe a line naming steps that aren't there.
        let value: Value = serde_json::Deserializer::from_str(&text)
            .into_iter::<Value>()
            .next()
            .ok_or("the directions were empty")?
            .map_err(|e| format!("the directions don't read: {e}"))?;
        Ok(value["steps"]
            .as_array()
            .map(|steps| {
                steps
                    .iter()
                    .filter_map(|s| {
                        Some(Step {
                            path: s["path"].as_str()?.to_owned(),
                            hash: s["hash"].as_str().unwrap_or_default().to_owned(),
                            why: s["why"].as_str().unwrap_or_default().to_owned(),
                            tokens: s["tokens"].as_u64().unwrap_or(0),
                            summary: None,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}

/// Opens Synapse's tools on a workspace, for the packer.
pub type OpenSurface = dyn Fn(&Path) -> Result<Surface, String> + Send + Sync;

/// The packer the bridge uses: the item plus its directions, within a budget.
pub struct Context {
    /// In tokens.
    pub budget: usize,
    pub directions: Box<dyn Directions>,
    pub open: Box<OpenSurface>,
}

impl Default for Context {
    fn default() -> Context {
        Context {
            budget: BUDGET,
            directions: Box::new(SummaryDirections),
            open: Box::new(|ws: &Path| Surface::open(ws, None)),
        }
    }
}

impl Packer for Context {
    fn pack(&self, workspace: &Path, scope: &Scope) -> String {
        let Some(item) = scope.item.as_deref() else {
            return Pointer.pack(workspace, scope);
        };
        match (self.open)(workspace) {
            Ok(surface) => pack(
                &surface,
                self.directions.as_ref(),
                item,
                scope.label.as_deref(),
                self.budget,
            ),
            Err(why) => format!(
                "{} Its text couldn't be packed here: {why}.",
                Pointer.pack(workspace, scope)
            ),
        }
    }
}

/// One item's packed context: its directions as a list, then its text and the steps' texts as
/// bounded data, within `budget` tokens.
pub fn pack(
    surface: &Surface,
    directions: &dyn Directions,
    item: &str,
    label: Option<&str>,
    budget: usize,
) -> String {
    let item = item.trim_end_matches('/');
    let room = budget.saturating_mul(BYTES_PER_TOKEN);
    let named = match label {
        Some(l) => format!("`{item}` ({l})"),
        None => format!("`{item}`"),
    };
    let head = format!(
        "This chat is about one item: {named}. Its directions and texts are packed below, within about {budget} tokens."
    );
    let (steps, no_directions) = match directions.steps(surface, item) {
        Ok(s) => (s, None),
        Err(why) => (vec![], Some(why)),
    };
    // The item's own text first, then each step's that isn't the item.
    let mut wanted: Vec<String> = vec![item.to_owned()];
    for s in &steps {
        if !wanted.contains(&s.path) {
            wanted.push(s.path.clone());
        }
    }
    let mut texts = match surface.item_texts(&wanted) {
        Ok(t) => t,
        Err(why) => wanted.iter().map(|_| Err(why.clone())).collect(),
    };
    // A step read at L0 or L1 packs its summary, not the file.
    for (path, text) in wanted.iter().zip(texts.iter_mut()) {
        if let Some(sum) = steps
            .iter()
            .find(|s| &s.path == path)
            .and_then(|s| s.summary.as_ref())
        {
            *text = Ok(sum.clone());
        }
    }

    // The list of steps costs the same whatever is packed, so it is counted first.
    let list_room = steps
        .iter()
        .map(|s| s.path.len() + s.why.len() + 40)
        .sum::<usize>()
        + 200;
    let mut used = head.len() + list_room;
    let mut blocks: Vec<String> = Vec::new();
    let mut packed: Vec<&str> = Vec::new();
    let mut left: Vec<&str> = Vec::new();
    let mut item_note = None;

    for (path, text) in wanted.iter().zip(&texts) {
        let is_item = path == item;
        match text {
            Ok(text) => {
                let block = bounded(path, text);
                if used + block.len() <= room {
                    used += block.len() + 2;
                    blocks.push(block);
                    packed.push(path);
                } else if is_item && room.saturating_sub(used) >= MIN_CUT {
                    // The item comes first: cut it to what's left, and say so.
                    let mut at = room - used - MIN_CUT / 2;
                    while !text.is_char_boundary(at.min(text.len())) {
                        at -= 1;
                    }
                    let block = format!(
                        "{}\nIt was cut to fit the chat's budget: `read` it for the rest.",
                        bounded(path, &text[..at.min(text.len())])
                    );
                    used += block.len() + 2;
                    blocks.push(block);
                    packed.push(path);
                } else {
                    left.push(path);
                }
            }
            Err(why) if is_item => item_note = Some(why.clone()),
            Err(_) => left.push(path),
        }
    }

    let mut out = head;
    out.push_str("\n\n");
    match (&no_directions, steps.is_empty()) {
        (Some(why), _) => out.push_str(&format!("It has no directions yet: {why}\n")),
        (None, true) => out.push_str("It has no directions yet.\n"),
        (None, false) => {
            out.push_str(&format!(
                "Directions for `{item}`, in the order an agent reads them:\n"
            ));
            for (n, s) in steps.iter().enumerate() {
                let state = if packed.contains(&s.path.as_str()) {
                    "packed below"
                } else {
                    "not packed"
                };
                // The method and the first 12 of the digest: enough to tell a moved file.
                let hash = match s.hash.split_once(':') {
                    Some((how, digest)) => {
                        format!("{how}:{}", digest.chars().take(12).collect::<String>())
                    }
                    None => s.hash.chars().take(12).collect(),
                };
                out.push_str(&format!(
                    "{}. {} ({}) · about {} tokens · hash {hash} · {state}\n",
                    n + 1,
                    s.path,
                    s.why,
                    s.tokens
                ));
            }
        }
    }
    if let Some(why) = item_note {
        out.push_str(&format!("The item's own text isn't packed: {why}.\n"));
    }
    for b in blocks {
        out.push('\n');
        out.push_str(&b);
        out.push('\n');
    }
    if !left.is_empty() {
        out.push_str(&format!(
            "\nNot packed, to keep within the budget: {}. Read them with `read` when you need them.\n",
            left.join(", ")
        ));
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
pub(crate) mod tests;
