//! "Contradicts" links from conflicting rules (Stage L item L7.4; plan 18 §4.4 and §5.5, D61).
//!
//! A conflicting-rules cluster says two rules pull against each other. [`propose`] turns it into a
//! proposal that writes the model's own typed relation, `relations.contradicts`, into each rule
//! that lives in the workspace, naming every other rule in the cluster:
//!
//! - **Through the writer only.** The result is an `sy_write::Proposal`. Nothing is written until
//!   a person accepts it; undo is exact.
//! - **Only the workspace is written.** A rule from another source (a git checkout, a plugin) is
//!   read-only. It is named from the workspace side as `<source id>:<item key>`, since a wikilink
//!   can't reach outside the workspace. A rule in the workspace is named by a wikilink.
//! - **Nothing is lost.** Targets already in the list stay, in their order; new ones go after.
//!   A rule already linked gives no change, so asking twice proposes nothing new.
//! - **A rule with no frontmatter** gets a new block at the top holding only the link.

use std::path::Path;

use sy_model::validity::{self, CONTRADICTS, RELATIONS};
use sy_write::Proposal;
use sy_write::frontmatter::FmValue;

use crate::{Kind, Overlap, text};

/// What [`propose`] made: the proposal, when there is anything to write, and what it left out.
#[derive(Debug, Clone)]
pub struct Linked {
    pub proposal: Option<Proposal>,
    /// Members it couldn't or needn't write, each with the reason.
    pub notes: Vec<String>,
}

/// The rule files a link can go in: Markdown, including Cursor's `.mdc`.
fn writable(path: &str) -> bool {
    path.ends_with(".md") || path.ends_with(".mdc")
}

/// Proposes `contradicts` links between the members of a conflicting-rules cluster. `root` is the
/// workspace, and `workspace` the id its own source has in `sources.lock`; members of that source
/// are keyed by their path from `root`.
pub fn propose(root: &Path, workspace: &str, overlap: &Overlap) -> Result<Linked, String> {
    if overlap.kind != Kind::ConflictingRules {
        return Err(format!(
            "{} isn't a conflicting-rules cluster, so there's nothing to mark as contradicting",
            overlap.id
        ));
    }
    let members: Vec<_> = overlap.members.iter().map(|m| &m.item).collect();
    let mut notes = Vec::new();
    let mut changes = Vec::new();
    for (i, m) in members.iter().enumerate() {
        if m.source != workspace {
            notes.push(format!(
                "{}:{} is in another source, which Synapse doesn't write; the link is kept on the workspace side.",
                m.source, m.path
            ));
            continue;
        }
        if !writable(&m.path) {
            notes.push(format!(
                "{}: not a Markdown file, so it can't hold a link.",
                m.path
            ));
            continue;
        }
        let want: Vec<String> = members
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, o)| {
                if o.source == workspace {
                    validity::file_link(&o.path)
                } else {
                    validity::item_target(&o.source, &o.path)
                }
            })
            .collect();
        let text = sy_model::text::read_to_string_capped(root.join(&m.path))
            .map_err(|e| format!("{}: {e}", m.path))?;
        let have = match sy_index::parse::frontmatter_of(&text) {
            sy_index::parse::Frontmatter::Ok(v) => validity::relation(&v, CONTRADICTS),
            sy_index::parse::Frontmatter::None => Vec::new(),
            sy_index::parse::Frontmatter::Invalid(e) => {
                notes.push(format!(
                    "{}: its frontmatter doesn't read ({e}), so no link was added.",
                    m.path
                ));
                continue;
            }
        };
        let known: Vec<String> = have.iter().map(|t| validity::target_of(t)).collect();
        let new: Vec<String> = want
            .into_iter()
            .filter(|t| !known.contains(&validity::target_of(t)))
            .collect();
        if new.is_empty() {
            notes.push(format!("{}: already linked.", m.path));
            continue;
        }
        let list = FmValue::List(have.into_iter().chain(new).collect());
        match sy_write::set_frontmatter_in(root, &m.path, RELATIONS, CONTRADICTS, &list) {
            Ok(c) => changes.push(c),
            Err(e) => notes.push(format!("{e}; no link was added.")),
        }
    }
    let proposal = (!changes.is_empty()).then(|| {
        let names: Vec<String> = members
            .iter()
            .map(|m| m.name.clone().unwrap_or_else(|| m.path.clone()))
            .collect();
        let why = match &overlap.contradicts {
            Some(c) => format!(
                "Overlap {}: \"{}\" against \"{}\".",
                overlap.id,
                text::clip(&c.lines[0], 100),
                text::clip(&c.lines[1], 100)
            ),
            None => format!("Overlap {}: these rules contradict.", overlap.id),
        };
        Proposal {
            title: text::clip(
                &format!("Mark {} as contradicting", names.join(" and ")),
                120,
            ),
            why,
            changes,
        }
    });
    Ok(Linked { proposal, notes })
}
