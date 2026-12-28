//! Combine through chat (Stage L item L2.8; plan 18 §4.4, D233, T3): one item drafted from the
//! members of an overlap, quoting what it took from each.
//!
//! An agent writes the draft. Synapse runs no model, so the draft comes from a run through the
//! agent bridge (L1.2), started by the service. This module is everything around that run:
//!
//! 1. **The ask** ([`request`], [`context`]): the members' texts, numbered in ranked order and
//!    fenced as data by the caller's fence (the bridge's `<item-data>` bounds, LS1), and the shape
//!    the reply must take: the whole draft, then each passage it took, word for word, with the
//!    number of the item it came from.
//! 2. **The reply, read and checked** ([`parse`], [`check`]). Every quoted passage must be in its
//!    item and in the draft, or the draft is refused: a draft whose sources can't be shown isn't
//!    proposed (T3). At least two items must be quoted, or it isn't a combine. Each draft line is
//!    labelled with the items it came from, and each item's lines the draft dropped are listed, so
//!    a lost nuance shows before anything is written.
//! 3. **One proposal** ([`propose`]): it adds the combined item, switches every member off in
//!    `sources.lock` (L2.2) and adds the item's lock entry with `combined_from` (L0.6). Nothing is
//!    written until a person accepts it, and undo is exact: the new file goes and the lock gets its
//!    old bytes back.
//!
//! Reference: `docs/model/combine.md`.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;
use sy_model::sources::{ItemKind, ItemRef, LockEntry, Mode};
use sy_source::switches::{self, Set, Target as SwitchTarget};
use sy_write::{Change, Proposal};

use crate::{Kind, Overlap, State, Thresholds, signals, text};

/// The largest draft accepted, in bytes: the same as the most of an item `read` gives an agent.
pub const MAX_DRAFT: usize = 60_000;
/// The most of each item's dropped lines listed.
const MAX_LEFT_OUT: usize = 20;

/// One member of the cluster with its text, in the cluster's ranked order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub item: ItemRef,
    /// The text of its file (`SKILL.md` for a skill), frontmatter included.
    pub text: String,
}

/// Where the combined item goes in the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    /// Its key: a skill's folder, or the file itself.
    pub key: String,
    /// The file the draft is written to.
    pub file: String,
    pub kind: ItemKind,
}

/// The file that holds an item's text: `SKILL.md` in a skill's folder, the file itself for a
/// Markdown item, or none for an item with no Markdown text (a plugin by name, a hook).
pub fn text_file(item: &ItemRef) -> Option<String> {
    match item.kind {
        Some(ItemKind::Skill) => Some(if item.path == "." {
            "SKILL.md".to_owned()
        } else {
            format!("{}/SKILL.md", item.path.trim_end_matches('/'))
        }),
        _ if item.path.ends_with(".md") || item.path.ends_with(".mdc") => Some(item.path.clone()),
        _ => None,
    }
}

/// Checks the cluster can be combined: two or more duplicates, each with Markdown text.
fn combinable(overlap: &Overlap) -> Result<ItemKind, String> {
    if overlap.kind != Kind::Duplicate {
        return Err(format!(
            "{} is a pair of rules that contradict; combining them would hide the clash. Keep the first, or change one.",
            overlap.id
        ));
    }
    if overlap.members.len() < 2 {
        return Err(format!("{} has fewer than two items", overlap.id));
    }
    for m in &overlap.members {
        if text_file(&m.item).is_none() {
            return Err(format!(
                "{}:{} has no Markdown text to combine",
                m.item.source, m.item.path
            ));
        }
    }
    Ok(overlap.members[0].item.kind.unwrap_or(ItemKind::Skill))
}

/// Where the combined item goes by default: beside the first item's key, named after it with
/// `-combined` (then `-combined-2`, …) until `exists` says the file is free.
pub fn target(overlap: &Overlap, exists: &dyn Fn(&str) -> bool) -> Result<Target, String> {
    let kind = combinable(overlap)?;
    let first = &overlap.members[0].item;
    let key = first.path.trim_end_matches('/');
    let (stem, ext) = if kind == ItemKind::Skill {
        (key.to_owned(), "")
    } else if let Some(s) = key.strip_suffix(".mdc") {
        (s.to_owned(), ".mdc")
    } else {
        (key.trim_end_matches(".md").to_owned(), ".md")
    };
    let stem = if stem == "." {
        "combined".to_owned()
    } else {
        stem
    };
    for n in 1..100 {
        let suffix = if n == 1 {
            "-combined".to_owned()
        } else {
            format!("-combined-{n}")
        };
        let key = format!("{stem}{suffix}{ext}");
        let t = target_at(&key, kind)?;
        if !exists(&t.file) && !exists(&t.key) {
            return Ok(t);
        }
    }
    Err(format!("no free place beside {key} for the combined item"))
}

/// The target for a key the person chose.
pub fn target_at(key: &str, kind: ItemKind) -> Result<Target, String> {
    let item = ItemRef {
        source: String::new(),
        path: key.to_owned(),
        kind: Some(kind),
        name: None,
    };
    let file = text_file(&item)
        .ok_or_else(|| format!("{key}: a combined item is a skill folder or a Markdown file"))?;
    let p = Path::new(&file);
    if file.is_empty()
        || p.is_absolute()
        || p.components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
        || file.contains(['\n', '\r', '\\'])
    {
        return Err(format!("{key:?} isn't a plain path inside the workspace"));
    }
    Ok(Target {
        key: key.trim_end_matches('/').to_owned(),
        file,
        kind,
    })
}

fn label(item: &ItemRef) -> String {
    item.name.clone().unwrap_or_else(|| item.path.clone())
}

/// What the agent is asked: combine the numbered items into the target, and the reply's shape.
/// `extra` is what the person typed, if anything.
pub fn request(overlap: &Overlap, target: &Target, extra: &str) -> String {
    let n = overlap.members.len();
    let mut s = format!(
        "Combine the {n} items above into one {kind} at `{file}`. They do the same job (overlap {id}). \
Keep every instruction that matters from each of them; drop only what repeats. Item 1 comes first \
in the person's order, so where they disagree, item 1 wins.\n\
Don't call propose_change. Reply with the draft in exactly this shape, and Synapse turns it into \
one proposal the person reviews:\n\
<draft>\n\
the whole new file, frontmatter included\n\
</draft>\n\
<took from=\"1\">\n\
a passage copied word for word from item 1 that the draft keeps\n\
</took>\n\
Give one <took> for each passage you kept, from every item you took something from. A passage \
that isn't word for word in its item, or isn't in the draft, stops the draft from being proposed.",
        kind = target.kind.as_str(),
        file = target.file,
        id = overlap.id,
    );
    let extra = extra.trim();
    if !extra.is_empty() {
        s.push_str("\n\nThe person adds:\n");
        s.push_str(extra);
    }
    s
}

/// The members, numbered in ranked order, each fenced as data by `fence(label, text)`.
pub fn context(members: &[Source], fence: &dyn Fn(&str, &str) -> String) -> String {
    let mut s = format!(
        "This chat combines {} items that do the same job. Their texts follow, numbered in the person's order.",
        members.len()
    );
    for (i, m) in members.iter().enumerate() {
        let file = text_file(&m.item).unwrap_or_else(|| m.item.path.clone());
        s.push_str(&format!(
            "\n\nItem {}: {} from {}\n{}",
            i + 1,
            label(&m.item),
            m.item.source,
            fence(&format!("{}:{file}", m.item.source), &m.text)
        ));
    }
    s
}

/// One passage the draft took, and the item (1-based, as the ask numbers them) it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Took {
    pub from: usize,
    pub quote: String,
}

/// The agent's reply, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub text: String,
    pub took: Vec<Took>,
}

/// The text between `open` and the next `close` after `at`, and where it ended.
fn block<'a>(s: &'a str, at: usize, open: &str, close: &str) -> Option<(usize, &'a str, usize)> {
    let start = at + s[at..].find(open)?;
    let body = start + open.len();
    let end = body + s[body..].find(close)?;
    Some((start, &s[body..end], end + close.len()))
}

fn trim_block(t: &str) -> &str {
    let t = t
        .strip_prefix("\r\n")
        .or_else(|| t.strip_prefix('\n'))
        .unwrap_or(t);
    t.trim_end_matches(['\n', '\r', ' '])
}

/// Reads the reply: one `<draft>` block, then `<took from="N">` blocks.
pub fn parse(answer: &str) -> Result<Draft, String> {
    let Some((_, body, mut at)) = block(answer, 0, "<draft>", "</draft>") else {
        return Err(
            "The agent's reply has no <draft> block, so there is nothing to propose. Ask again."
                .to_owned(),
        );
    };
    let text = format!("{}\n", trim_block(body));
    let mut took = Vec::new();
    while let Some((start, _, _)) = block(answer, at, "<took from=\"", "\">") {
        let num_start = start + "<took from=\"".len();
        let num_end = num_start + answer[num_start..].find('"').unwrap_or(0);
        let from = answer[num_start..num_end]
            .trim()
            .parse::<usize>()
            .map_err(|_| {
                format!(
                    "A <took> names {:?}, not an item's number.",
                    &answer[num_start..num_end]
                )
            })?;
        let Some((_, quote, end)) = block(answer, num_end, "\">", "</took>") else {
            return Err("A <took> block isn't closed.".to_owned());
        };
        took.push(Took {
            from,
            quote: trim_block(quote).to_owned(),
        });
        at = end;
    }
    if text.trim().is_empty() {
        return Err("The draft is empty.".to_owned());
    }
    Ok(Draft { text, took })
}

/// Characters that change how text looks without showing: zero-width, joiners, direction marks.
fn hidden(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{00AD}')
}

/// Text as quotes are compared: hidden characters, and the `[U+200B]` marks the fence shows them
/// as, dropped; runs of white space made one space.
fn normal(t: &str) -> String {
    let mut s: String = t.chars().filter(|c| !hidden(*c)).collect();
    while let Some(i) = s.find("[U+") {
        match s[i..].find(']') {
            Some(j) if j <= 10 => s.replace_range(i..i + j + 1, ""),
            _ => break,
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One line of the draft, and the items it came from (0-based, in ranked order). A line no quote
/// covers is the agent's own words: no source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub text: String,
    pub from: Vec<usize>,
}

/// What the draft took from one item, and the item's lines it left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Taken {
    pub item: ItemRef,
    pub quotes: Vec<String>,
    /// Meaningful lines of the item that nothing in the draft lines up with (at most 20).
    pub left_out: Vec<String>,
    /// More dropped lines than are listed.
    pub more_left_out: usize,
}

/// A draft that passed the checks, labelled line by line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Checked {
    pub text: String,
    pub lines: Vec<Line>,
    /// One per member, in ranked order.
    pub taken: Vec<Taken>,
    pub notes: Vec<String>,
}

/// Checks the draft against the texts the agent was given. Refuses a draft with any passage that
/// isn't word for word in its item and in the draft, or that quotes fewer than two items (T3).
pub fn check(draft: &Draft, members: &[Source]) -> Result<Checked, String> {
    if members.len() < 2 {
        return Err("A combine needs at least two items.".to_owned());
    }
    if draft.text.len() > MAX_DRAFT {
        return Err(format!(
            "The draft is over {MAX_DRAFT} bytes; ask for a shorter one."
        ));
    }
    let lower = draft.text.to_lowercase();
    if lower.contains("<item-data") || lower.contains("</item-data") {
        return Err(
            "The draft holds the <item-data> bounds the items were given in. Ask again.".to_owned(),
        );
    }
    if let sy_index::parse::Frontmatter::Invalid(e) = sy_index::parse::frontmatter_of(&draft.text) {
        return Err(format!("The draft's frontmatter doesn't read: {e}"));
    }
    let draft_n = normal(&draft.text);
    let texts: Vec<String> = members.iter().map(|m| normal(&m.text)).collect();
    let mut bad = Vec::new();
    let mut quotes: Vec<Vec<String>> = vec![Vec::new(); members.len()];
    for t in &draft.took {
        let q = normal(&t.quote);
        let shown = text::clip(&q, 80);
        if t.from == 0 || t.from > members.len() {
            bad.push(format!(
                "\"{shown}\" names item {}, which isn't one of them",
                t.from
            ));
        } else if q.is_empty() {
            continue;
        } else if !texts[t.from - 1].contains(&q) {
            bad.push(format!(
                "\"{shown}\" isn't word for word in item {} ({})",
                t.from,
                label(&members[t.from - 1].item)
            ));
        } else if !draft_n.contains(&q) {
            bad.push(format!("\"{shown}\" isn't in the draft"));
        } else if !quotes[t.from - 1].contains(&q) {
            quotes[t.from - 1].push(q);
        }
    }
    if !bad.is_empty() {
        let more = bad.len().saturating_sub(5);
        bad.truncate(5);
        let mut why = format!(
            "The draft wasn't proposed: its sources can't all be shown.\n- {}",
            bad.join("\n- ")
        );
        if more > 0 {
            why.push_str(&format!("\n- and {more} more"));
        }
        return Err(why);
    }
    let quoted = quotes.iter().filter(|q| !q.is_empty()).count();
    if quoted < 2 {
        return Err(format!(
            "The draft quotes {} of the {} items, so it isn't a combine. Ask again, or keep the first instead.",
            quoted,
            members.len()
        ));
    }

    let lines: Vec<Line> = draft
        .text
        .lines()
        .map(|l| {
            let n = normal(l);
            let from = if n.chars().filter(|c| c.is_alphanumeric()).count() < 3 {
                Vec::new()
            } else {
                (0..members.len())
                    .filter(|&i| {
                        quotes[i]
                            .iter()
                            .any(|q| q.contains(&n) || (q.len() >= 12 && n.contains(q.as_str())))
                    })
                    .collect()
            };
            Line {
                text: l.to_owned(),
                from,
            }
        })
        .collect();

    let line_at = Thresholds::default().line;
    let draft_lines = text::lines(sy_index::parse::split_frontmatter(&draft.text).1);
    let mut notes = Vec::new();
    let taken: Vec<Taken> = members
        .iter()
        .zip(quotes)
        .map(|(m, quotes)| {
            let mine = text::lines(sy_index::parse::split_frontmatter(&m.text).1);
            let al = signals::align(&mine, &draft_lines, line_at);
            let dropped: Vec<String> = mine
                .iter()
                .zip(&al.a_to_b)
                .filter(|(_, to)| to.is_none())
                .map(|(l, _)| l.text.clone())
                .collect();
            if quotes.is_empty() {
                notes.push(format!("Nothing was taken from {}.", label(&m.item)));
            }
            let more = dropped.len().saturating_sub(MAX_LEFT_OUT);
            Taken {
                item: m.item.clone(),
                quotes,
                left_out: dropped.into_iter().take(MAX_LEFT_OUT).collect(),
                more_left_out: more,
            }
        })
        .collect();
    Ok(Checked {
        text: draft.text.clone(),
        lines,
        taken,
        notes,
    })
}

/// The combine's proposal, and what review shows beside it.
#[derive(Debug, Clone)]
pub struct Combined {
    pub proposal: Proposal,
    pub checked: Checked,
    pub entry: LockEntry,
    pub target: Target,
}

/// The licence of the combined item: the members' licences from their lock entries, joined with
/// `AND`. Items of the workspace's own source carry none. An item from another source with no
/// entry makes it `NOASSERTION`, and so does a combine of the workspace's own items alone.
fn licence(lock: &sy_model::sources::SourcesLock, workspace: &str, members: &[Source]) -> String {
    let mut found = BTreeSet::new();
    for m in members {
        let entry = lock
            .entries
            .iter()
            .find(|e| e.item.source == m.item.source && e.item.path == m.item.path);
        match entry {
            Some(e) if e.licence != "NOASSERTION" => {
                found.insert(e.licence.clone());
            }
            None if m.item.source == workspace => {}
            _ => return "NOASSERTION".to_owned(),
        }
    }
    if found.is_empty() {
        return "NOASSERTION".to_owned();
    }
    let parts: Vec<String> = found
        .into_iter()
        .map(|l| if l.contains(' ') { format!("({l})") } else { l })
        .collect();
    parts.join(" AND ")
}

/// Turns a checked draft into one proposal: add the combined item at `target`, switch every member
/// off, and record the item in `sources.lock` with `combined_from`. `workspace` is the id of the
/// workspace's own source in the lock; `today` is `YYYY-MM-DD`.
pub fn propose(
    root: &Path,
    workspace: &str,
    overlap: &Overlap,
    members: &[Source],
    draft: &Draft,
    target: &Target,
    today: &str,
) -> Result<Combined, String> {
    combinable(overlap)?;
    let same = members.len() == overlap.members.len()
        && members
            .iter()
            .zip(&overlap.members)
            .all(|(a, b)| a.item.source == b.item.source && a.item.path == b.item.path);
    if !same {
        return Err(format!(
            "the texts given aren't {}'s items in its order",
            overlap.id
        ));
    }
    let checked = check(draft, members)?;
    let full = sy_write::proposal::inside(root, &target.file).map_err(|e| e.to_string())?;
    if full.exists() || root.join(&target.key).exists() {
        return Err(format!(
            "{} is already there; choose another place",
            target.key
        ));
    }
    let mut lock = sy_write::sources::read(root)?.ok_or(
        "There's no sources.lock, so the items can't be switched off. Connect the sources first.",
    )?;
    if lock
        .entries
        .iter()
        .any(|e| e.item.source == workspace && e.item.path == target.key)
    {
        return Err(format!("{} already has a lock entry", target.key));
    }
    for m in members {
        let edit = switches::switch(
            &lock,
            &m.item.source,
            SwitchTarget::Item(&m.item.path),
            Set::Off,
        )?;
        lock = edit.lock;
    }
    let bytes = checked.text.clone().into_bytes();
    let hash = if target.kind == ItemKind::Skill {
        sy_model::sources::folder_hash(&[("SKILL.md", &bytes)])
    } else {
        sy_model::sources::bytes_hash(&bytes)
    };
    let name = match sy_index::parse::frontmatter_of(&checked.text) {
        sy_index::parse::Frontmatter::Ok(v) => {
            v.get("name").and_then(|n| n.as_str()).map(str::to_owned)
        }
        _ => None,
    }
    .unwrap_or_else(|| label(&members[0].item));
    let entry = LockEntry {
        item: ItemRef {
            source: workspace.to_owned(),
            path: target.key.clone(),
            kind: Some(target.kind),
            name: Some(name.clone()),
        },
        kind: target.kind,
        commit: None,
        // A combined item has no source commit; the overlap it came from stands as its version.
        version: Some(overlap.id.clone()),
        hash,
        licence: licence(&lock, workspace, members),
        adopted: today.to_owned(),
        mode: Mode::Copy,
        path: Some(target.key.clone()),
        combined_from: Some(members.iter().map(|m| m.item.clone()).collect()),
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    };
    lock.entries.push(entry.clone());

    let names: Vec<String> = members.iter().map(|m| label(&m.item)).collect();
    let title = text::clip(
        &format!("Combine {} into {}", join(&names), target.key),
        120,
    );
    let mut why = format!(
        "Overlap {}: one item from {} items that do the same job. Each of them is switched off; undo brings them back and removes the new item.",
        overlap.id,
        members.len()
    );
    for t in &checked.taken {
        let n = t.quotes.len();
        why.push_str(&format!(
            "\n- From {} ({}): {} {}",
            label(&t.item),
            t.item.source,
            n,
            if n == 1 { "passage" } else { "passages" }
        ));
        for q in t.quotes.iter().take(3) {
            why.push_str(&format!(", \"{}\"", text::clip(q, 100)));
        }
        let dropped = t.left_out.len() + t.more_left_out;
        if dropped > 0 {
            why.push_str(&format!(
                ". Left out: {dropped} {}",
                if dropped == 1 { "line" } else { "lines" }
            ));
        }
    }
    let lock_change =
        sy_write::sources::propose(root, &lock, &title, &why)?.ok_or("the lock wouldn't change")?;
    let mut changes = vec![Change::new(&target.file, Vec::new(), bytes)];
    changes.extend(lock_change.changes);
    Ok(Combined {
        proposal: Proposal {
            title,
            why,
            changes,
        },
        checked,
        entry,
        target: target.clone(),
    })
}

fn join(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Marks the cluster as proposed, naming the saved proposal: only a person moves it on from here.
pub fn mark(overlap: &mut Overlap, proposal: &str) {
    overlap.state = State::Proposed;
    overlap.proposal = Some(proposal.to_owned());
}

#[cfg(test)]
mod tests;
