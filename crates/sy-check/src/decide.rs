//! Decisions made in the app: an issue only a person can settle, as a question with its choices,
//! and the change a choice makes (Sean, 2026-11-07: "An issue that needs a decision must let you
//! make it in the app, not only describe it").
//!
//! - **A link** that goes nowhere or to several notes: the note it should open, or no link. One to
//!   a heading the note doesn't have: a heading it has, or the whole note.
//! - **A file outside its project:** the project it belongs to; it moves there with its links.
//! - **A replaced note that's still live:** archive it, or keep it.
//!
//! A choice is one proposal, reviewed and undone like any other; nothing is written here. An issue
//! with no question here (one settled outside the workspace, or in Sources) has none.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use sy_index::links::{self, WikiLink, base_name, folder, live_note};
use sy_index::{Index, Names, Resolved};
use sy_write::archive::{Retire, retire};
use sy_write::edits::replace_ranges;
use sy_write::proposal::{Change, Proposal};

use crate::Issue;
use crate::integrity::{SUPERSEDED, adopted_copies, copied_from};

/// Notes and headings suggested for a link, closest names first.
const SUGGESTED: usize = 4;
/// Notes listed when several have the link's name; the rest are found by searching.
const LISTED: usize = 8;

/// What a person can answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "DecisionChoice")]
pub struct Choice {
    /// What [`decide`] takes: `note:<path>`, `heading:<text>`, `project:<folder>`, `whole`,
    /// `remove`, `archive` or `keep`.
    pub id: String,
    pub label: String,
}

/// An issue as a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "DecisionQuestion")]
pub struct Question {
    pub question: String,
    pub choices: Vec<Choice>,
    /// Any note in the workspace is an answer too (`note:<path>`).
    pub any_note: bool,
}

fn choice(id: impl Into<String>, label: impl Into<String>) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
    }
}

fn text_of(root: &Path, path: &str) -> Result<String, String> {
    let bytes = std::fs::read(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
    String::from_utf8(bytes).map_err(|_| format!("{path} isn't UTF-8 text"))
}

/// The words of a name, for telling how close two are.
fn words(name: &str) -> BTreeSet<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The `of` that share at least half of `wanted`'s words, closest first.
fn closest<'a>(wanted: &str, of: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<&'a str> {
    let want = words(wanted);
    let mut near: Vec<(usize, usize, &str)> = of
        .filter_map(|(name, id)| {
            let has = words(name);
            let shared = want.intersection(&has).count();
            (shared > 0 && shared * 2 >= want.len()).then(|| (shared, want.len() + has.len(), id))
        })
        .collect();
    near.sort_by(|a, b| (b.0, a.1, a.2).cmp(&(a.0, b.1, b.2)));
    near.into_iter().map(|n| n.2).take(SUGGESTED).collect()
}

/// What is after a link's `#`: its heading, or its block mark with the `^`.
fn anchor(l: &WikiLink) -> Option<String> {
    match (&l.heading, &l.block) {
        (Some(h), _) => Some(h.clone()),
        (None, Some(b)) => Some(format!("^{b}")),
        (None, None) => None,
    }
}

/// The links an issue is about: every one in its file written as the one its summary names.
struct Links {
    text: String,
    target: String,
    links: Vec<WikiLink>,
}

fn links_of(root: &Path, i: &Issue, path: &str) -> Result<Option<Links>, String> {
    let Some(named) = links::wikilinks(&i.summary.replace('`', ""))
        .into_iter()
        .next()
    else {
        return Ok(None);
    };
    let text = text_of(root, path)?;
    let by_anchor = i.check == "links.anchor";
    let links: Vec<WikiLink> = links::wikilinks(&text)
        .into_iter()
        .filter(|l| l.target == named.target && (!by_anchor || anchor(l) == anchor(&named)))
        .collect();
    Ok((!links.is_empty()).then_some(Links {
        text,
        target: named.target,
        links,
    }))
}

/// The projects' folders, by their batons, without the one `path` is in.
fn projects(ix: &Index, path: &str) -> Result<BTreeSet<String>, String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    Ok(ix
        .files()
        .map_err(|e| e.to_string())?
        .iter()
        .filter(|f| crate::projects::is_typed_baton(f) && f.path != path)
        .map(|f| folder(&f.path).to_owned())
        .filter(|p| !p.is_empty() && !ix.root().join(p).join(name).exists())
        .collect())
}

/// The question an issue asks, or none when it can't be answered here.
pub fn question(ix: &Index, i: &Issue) -> Result<Option<Question>, String> {
    let (Some(path), 1) = (i.nodes.first(), i.count) else {
        return Ok(None);
    };
    let root = ix.root();
    // A copy kept as its source has it isn't changed here.
    if copied_from(&adopted_copies(root), path).is_some() {
        return Ok(None);
    }
    match i.check.as_str() {
        "links.resolve" | "links.ambiguous" => {
            let Some(l) = links_of(root, i, path)? else {
                return Ok(None);
            };
            let names = ix.names().map_err(|e| e.to_string())?;
            let notes: Vec<String> = match names.resolve(&l.target, path) {
                Resolved::Ambiguous(files) => files.into_iter().take(LISTED).collect(),
                _ => {
                    let all = ix.paths().map_err(|e| e.to_string())?;
                    let live = all.iter().filter(|p| live_note(p) && *p != path);
                    closest(
                        base_name(&l.target),
                        live.map(|p| (base_name(p), p.as_str())),
                    )
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
                }
            };
            let mut choices: Vec<Choice> = notes
                .into_iter()
                .map(|p| choice(format!("note:{p}"), p))
                .collect();
            choices.push(choice("remove", "Remove the link, keep its words"));
            Ok(Some(Question {
                question: format!("Which note should [[{}]] open?", l.target),
                choices,
                any_note: true,
            }))
        }
        "links.anchor" => {
            let Some(l) = links_of(root, i, path)? else {
                return Ok(None);
            };
            let names = ix.names().map_err(|e| e.to_string())?;
            let Some(to) = names.resolve(&l.target, path).one() else {
                return Ok(None);
            };
            let there = links::headings(&text_of(root, &to)?);
            let was = anchor(&l.links[0]).unwrap_or_default();
            let mut choices: Vec<Choice> =
                closest(&was, there.iter().map(|h| (h.as_str(), h.as_str())))
                    .into_iter()
                    .filter(|h| !h.contains(['|', ']', '[', '#']))
                    .map(|h| choice(format!("heading:{h}"), h))
                    .collect();
            choices.dedup();
            choices.push(choice("whole", "The whole note"));
            choices.push(choice("remove", "Remove the link, keep its words"));
            Ok(Some(Question {
                question: format!("Where in {} should the link go?", base_name(&to)),
                choices,
                any_note: false,
            }))
        }
        "projects.stray" | "projects.wrong-layer" => {
            let choices: Vec<Choice> = projects(ix, path)?
                .into_iter()
                .map(|p| choice(format!("project:{p}"), base_name(&p)))
                .collect();
            Ok((!choices.is_empty()).then_some(Question {
                question: "Which project does it belong to?".to_owned(),
                choices,
                any_note: false,
            }))
        }
        "lifecycle.superseded" if i.fix_kind == "retire" => Ok(Some(Question {
            question: "It was replaced. Archive it?".to_owned(),
            choices: vec![
                choice("archive", "Archive it"),
                choice("keep", "Keep it, it wasn't replaced"),
            ],
            any_note: false,
        })),
        _ => Ok(None),
    }
}

/// How a link in `source` names the file at `want`: by name when that's enough, else by path.
fn written(names: &Names, want: &str, source: &str) -> String {
    let name = base_name(want);
    if names.resolve(name, source).one().as_deref() == Some(want) {
        name.to_owned()
    } else {
        want.strip_suffix(".md").unwrap_or(want).to_owned()
    }
}

/// The words a link shows.
fn shown(l: &WikiLink) -> String {
    l.alias
        .clone()
        .unwrap_or_else(|| base_name(&l.target).to_owned())
}

/// Where a link's target and anchor end: at the `|` before its words, or its `]]`.
fn body_end(text: &str, l: &WikiLink) -> usize {
    let from = l.target_span.end;
    let rest = &text[from..l.span.end - 2];
    let end = rest.find('|').map_or(rest.len(), |n| {
        // `\|`, inside a table, is the same divider.
        n - usize::from(rest[..n].ends_with('\\'))
    });
    from + end
}

fn one_file(path: &str, before: String, after: String, title: String, why: &str) -> Proposal {
    Proposal {
        title,
        why: format!("Your decision. {why}"),
        changes: vec![Change::new(path, before.into_bytes(), after.into_bytes())],
    }
}

/// The change a person's choice makes. `archive` is the workspace's archive folder, `today` the
/// date its log takes.
pub fn decide(
    ix: &Index,
    i: &Issue,
    picked: &str,
    archive: &str,
    today: &str,
) -> Result<Proposal, String> {
    let q = question(ix, i)?.ok_or("This one can't be decided here.")?;
    let path = i.nodes.first().ok_or("The issue names no file.")?;
    let root = ix.root();
    let (kind, value) = picked.split_once(':').unwrap_or((picked, ""));
    let any = q.any_note && kind == "note";
    if !any && !q.choices.iter().any(|c| c.id == picked) {
        return Err("That isn't one of the choices any more. Look again.".to_owned());
    }
    match kind {
        "project" => {
            let name = path.rsplit('/').next().unwrap_or(path);
            crate::rename::rename(ix, path, &format!("{value}/{name}")).map(|r| r.proposal)
        }
        "archive" => {
            // A skill is its whole folder.
            let item = if path.ends_with("/SKILL.md") {
                folder(path)
            } else {
                path
            };
            let changes = retire(
                root,
                &Retire {
                    path: item,
                    archive,
                    today,
                    valid_until: Some(today),
                    superseded_by: None,
                    reason: "replaced by a newer file",
                },
            )?;
            Ok(Proposal {
                title: format!("Archive {}", base_name(path)),
                why: format!(
                    "Your decision. It moves to {archive} with a line in its log; nothing is deleted."
                ),
                changes,
            })
        }
        "keep" => {
            let text = text_of(root, path)?;
            let line = SUPERSEDED.find(&text).ok_or("It isn't marked replaced.")?;
            let mut end = line.end();
            end += text[end..].find('\n').map_or(0, |n| n + 1);
            let after = replace_ranges(&text, &[(line.start(), end, String::new())])?;
            Ok(one_file(
                path,
                text,
                after,
                format!("Keep {}", base_name(path)),
                "It's no longer marked replaced.",
            ))
        }
        _ => relink(ix, i, path, kind, value),
    }
}

/// Every link the issue is about, pointed where the person said.
fn relink(ix: &Index, i: &Issue, path: &str, kind: &str, value: &str) -> Result<Proposal, String> {
    let root = ix.root();
    let l = links_of(root, i, path)?.ok_or("The link isn't there any more.")?;
    let names = ix.names().map_err(|e| e.to_string())?;
    if kind == "note" && !ix.contains(value).map_err(|e| e.to_string())? {
        return Err(format!("There's no {value} here."));
    }
    let there = match kind {
        "note" if value.ends_with(".md") => text_of(root, value)?,
        _ => String::new(),
    };
    let mut edits = Vec::new();
    for link in &l.links {
        let end = body_end(&l.text, link);
        edits.push(match kind {
            "remove" => (link.span.start, link.span.end, shown(link)),
            "whole" => (link.target_span.end, end, String::new()),
            "heading" => (link.target_span.end, end, format!("#{value}")),
            _ => {
                // The heading it named stays when the note has it.
                let kept = match (&link.heading, &link.block) {
                    (Some(h), _) if links::has_heading(&there, h) => format!("#{h}"),
                    (None, Some(b)) if links::has_block(&there, b) => format!("#^{b}"),
                    _ => String::new(),
                };
                let to = written(&names, value, path);
                (link.target_span.start, end, format!("{to}{kept}"))
            }
        });
    }
    let after = replace_ranges(&l.text, &edits)?;
    // Read again: every link still there, and each changed one goes where it was sent.
    let count = |t: &str| {
        let mut n = BTreeMap::<Option<String>, usize>::new();
        for x in links::wikilinks(t) {
            *n.entry(names.resolve(&x.target, path).one()).or_default() += 1;
        }
        n
    };
    let (was, now) = (count(&l.text), count(&after));
    let n = l.links.len();
    let total = |m: &BTreeMap<Option<String>, usize>| m.values().sum::<usize>();
    let right = match kind {
        "remove" => total(&now) + n == total(&was),
        "note" => {
            let to = Some(value.to_owned());
            now.get(&to).copied().unwrap_or(0) == was.get(&to).copied().unwrap_or(0) + n
        }
        _ => now == was,
    };
    if !right {
        return Err("The change would move another link too, so nothing was drafted.".to_owned());
    }
    let title = match kind {
        "remove" => format!("Remove the link to {}", l.target),
        "note" => format!("Point {} at {}", l.target, base_name(value)),
        _ => format!("Fix the link to {}", l.target),
    };
    Ok(one_file(
        path,
        l.text,
        after,
        title,
        "Only that link changes.",
    ))
}

#[cfg(test)]
#[path = "decide_tests.rs"]
mod tests;
