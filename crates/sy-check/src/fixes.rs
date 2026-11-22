//! Fixes as proposals (Stage 1 item 9). Nothing here writes; the writer applies what it returns.
//! - **[`fixes`]** (`sy check --fix`): the mechanical fixes for what the checks found. A drifted
//!   slot takes its home's value, a stale view is regenerated, a frontmatter value a YAML 1.1
//!   reader would retype is quoted (D74), a baton over its size limit moves older history to
//!   `history/YYYY-MM.md` beside it, and a baton's long-term tier gets its missing links and a
//!   fresh index ([`crate::batons`]). Everything else is left for review, with why.
//! - **[`fact_update`]** (`sy facts impact <fact> <value>`): a fact's new value, written at its
//!   home, in every slot and in every view that shows it. Plain-text mentions are listed in the
//!   impact review, never edited.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sy_model::markers::{self, Kind};
use sy_write::frontmatter::{self, FmValue};
use sy_write::linter::Rules;
use sy_write::{Change, Proposal, edits, encoding};

use crate::facts::{self, Impact, Overrides, ViewDef};
use crate::{Issue, Snapshot, portable};

/// The checks whose mechanical fixes this pass makes.
pub const FIXABLE: [&str; 5] = [
    "facts.drift",
    "facts.view-current",
    "frontmatter.portable",
    "batons.size",
    "batons.index",
];

/// An issue the fix pass leaves for review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Left {
    pub check: String,
    pub path: String,
    /// How many files the issue covers.
    pub count: usize,
    pub why: String,
}

/// What `--fix` does for a report.
#[derive(Debug, Clone, Serialize)]
pub struct Fixes {
    pub proposal: Proposal,
    /// (check, path) for each issue the proposal fixes.
    pub fixed: Vec<(String, String)>,
    pub left: Vec<Left>,
}

/// One file being edited: its bytes as read, its encoding and its text so far.
struct Working {
    bytes: Vec<u8>,
    enc: encoding::Encoding,
    text: String,
}

fn open(snap: &Snapshot, path: &str) -> Result<Working, String> {
    let bytes =
        sy_model::text::read_capped(snap.root.join(path)).map_err(|e| format!("{path}: {e}"))?;
    let (text, enc) = encoding::decode(&bytes).map_err(|e| format!("{path}: {e}"))?;
    Ok(Working { bytes, enc, text })
}

fn changes(files: BTreeMap<String, Working>) -> Vec<Change> {
    files
        .into_iter()
        .filter_map(|(path, w)| {
            let after = encoding::encode(&w.text, w.enc);
            (after != w.bytes).then(|| Change::new(&path, w.bytes, after))
        })
        .collect()
}

/// Drifted slots take their home's value. Returns why any drifted slot is left.
fn fix_slots(snap: &Snapshot, text: &mut String) -> Vec<String> {
    let (regions, _) = markers::scan(text);
    let mut left = Vec::new();
    let mut wanted: BTreeSet<(String, String, String)> = BTreeSet::new();
    for r in &regions {
        let Kind::Fact { node, field } = &r.kind else {
            continue;
        };
        if let Ok(home) = facts::resolve(snap, node, field)
            && home.value != text[r.inner.0..r.inner.1]
        {
            if home.value.contains(['\n', '\r']) {
                left.push(format!(
                    "Line {}: {node}.{field} is more than one line, and a slot shows one line.",
                    r.line
                ));
            } else {
                wanted.insert((node.clone(), field.clone(), home.value));
            }
        }
    }
    for (node, field, value) in wanted {
        match edits::set_slots(text, &node, &field, &value) {
            Ok((t, _)) => *text = t,
            Err(e) => left.push(e),
        }
    }
    left
}

/// Stale views are regenerated. Returns why any stale view is left.
fn fix_views(
    snap: &Snapshot,
    text: &mut String,
    ending: &str,
    views: &BTreeMap<String, ViewDef>,
    rules: &Rules,
) -> Vec<String> {
    let (regions, _) = markers::scan(text);
    let mut left = Vec::new();
    let mut wanted: BTreeMap<String, String> = BTreeMap::new();
    for r in &regions {
        let Kind::View { id } = &r.kind else {
            continue;
        };
        let Some(def) = views.get(id) else { continue };
        let want = facts::render(snap, def);
        if facts::view_matches(&text[r.inner.0..r.inner.1], &want) {
            continue;
        }
        if rules.is_clean(&want) {
            wanted.insert(id.clone(), want);
        } else {
            left.push(format!(
                "Line {}: the view {id} as rendered isn't Linter-clean; fix its template in views.json.",
                r.line
            ));
        }
    }
    for (id, want) in wanted {
        match edits::set_view(text, &id, &want, ending) {
            Ok((t, _)) => *text = t,
            Err(e) => left.push(e),
        }
    }
    left
}

/// Quotes the frontmatter values a YAML 1.1 reader would retype. Returns what quoting can't fix.
fn fix_portable(text: &mut String) -> Vec<String> {
    let Some(fm) = portable::split(text) else {
        return vec![];
    };
    let mut quotes = Vec::new();
    let mut at = 4; // after the opening `---\n`
    for line in fm.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let line = line.trim_end_matches(['\n', '\r']);
        if let Some((a, b)) = portable::retyped_span(line) {
            quotes.push((start + a, start + b, frontmatter::quote(&line[a..b])));
        }
    }
    match edits::replace_ranges(text, &quotes) {
        Ok(t) => *text = t,
        Err(e) => return vec![e],
    }
    let rest = portable::split(text)
        .map(portable::hits)
        .unwrap_or_default();
    let mut left = Vec::new();
    for (rule, words) in [
        ("tab-indent", "A line indented with a tab."),
        (
            "duplicate-key",
            "A top-level key written twice: keep one copy.",
        ),
        (
            "unquoted-wikilink",
            "A list of [[wikilinks]]: quote each item.",
        ),
    ] {
        if rest.contains_key(rule) {
            left.push(words.to_owned());
        }
    }
    left
}

/// The mechanical fixes for a report's issues, as one proposal that changes each file once.
pub fn fixes(snap: &Snapshot, issues: &[Issue], rules: &Rules) -> Fixes {
    let mut wanted: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    let mut left = Vec::new();
    for i in issues.iter().filter(|i| i.fix_kind == "mechanical") {
        let first = i.nodes.first().cloned().unwrap_or_default();
        if !FIXABLE.contains(&i.check.as_str()) {
            let why = if i.is_pending() {
                "The migration fixes these everywhere at once (D88)."
            } else {
                "No automatic fix yet; the issue says what to change."
            };
            left.push(Left {
                check: i.check.clone(),
                path: first,
                count: i.count,
                why: why.to_owned(),
            });
            continue;
        }
        for path in &i.nodes {
            wanted.entry(path.clone()).or_default().insert(
                FIXABLE
                    .iter()
                    .find(|c| **c == i.check)
                    .copied()
                    .unwrap_or(""),
            );
        }
    }
    let views = facts::load_views(snap, &mut Vec::new());
    let allowed = crate::batons::allowances(&snap.root);
    let mut files = BTreeMap::new();
    let mut fixed = Vec::new();
    let mut created: BTreeMap<String, Working> = BTreeMap::new();
    // History folders whose index this pass writes.
    let mut indexed: BTreeSet<String> = BTreeSet::new();
    for (path, checks) in wanted {
        let mut w = match open(snap, &path) {
            Ok(w) => w,
            Err(e) => {
                for check in checks {
                    left.push(Left {
                        check: check.to_owned(),
                        path: path.clone(),
                        count: 1,
                        why: e.clone(),
                    });
                }
                continue;
            }
        };
        for check in checks {
            let before = w.text.clone();
            let reasons = match check {
                "batons.index" => {
                    for (rel, text) in crate::batons::links(&snap.root, &path, &w.text) {
                        if rel == path {
                            w.text = text;
                        } else if crate::batons::is_month(&rel) {
                            let file = match created.remove(&rel) {
                                Some(f) => f,
                                None => match open(snap, &rel) {
                                    Ok(f) => f,
                                    Err(_) => continue,
                                },
                            };
                            let text = text.replace("\r\n", "\n").replace('\n', file.enc.ending);
                            created.insert(rel, Working { text, ..file });
                        }
                    }
                    indexed.insert(crate::batons::history_dir(&path));
                    vec![]
                }
                // Within its limit (a named allowance can raise it), a baton keeps every entry.
                "batons.size" if w.text.len() <= crate::batons::limit_for(&allowed, &path) => {
                    vec![]
                }
                "batons.size" => {
                    let s = crate::batons::split(&w.text);
                    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
                    for (month, entries) in &s.months {
                        let rel = if dir.is_empty() {
                            format!("history/{month}.md")
                        } else {
                            format!("{dir}/history/{month}.md")
                        };
                        let file = match created.remove(&rel) {
                            Some(f) => f,
                            None => open(snap, &rel).unwrap_or(Working {
                                bytes: Vec::new(),
                                enc: w.enc,
                                text: String::new(),
                            }),
                        };
                        let existing = (!file.bytes.is_empty()).then_some(file.text.as_str());
                        // A new month file takes the baton's line ending.
                        let text = crate::batons::month_file(existing, month, entries)
                            .replace("\r\n", "\n")
                            .replace('\n', w.enc.ending);
                        created.insert(rel, Working { text, ..file });
                    }
                    w.text = s.baton;
                    if w.text.len() > crate::batons::limit_for(&allowed, &path) && s.moved > 0 {
                        vec![format!(
                            "Still {:.1} KB after moving history: trim the Live handoff by hand.",
                            w.text.len() as f64 / 1024.0
                        )]
                    } else {
                        vec![]
                    }
                }
                "facts.drift" => fix_slots(snap, &mut w.text),
                "facts.view-current" => fix_views(snap, &mut w.text, w.enc.ending, &views, rules),
                _ if portable::reads(&path) => fix_portable(&mut w.text),
                _ => vec![],
            };
            if w.text != before {
                fixed.push((check.to_owned(), path.clone()));
            }
            for why in reasons {
                left.push(Left {
                    check: check.to_owned(),
                    path: path.clone(),
                    count: 1,
                    why,
                });
            }
        }
        files.insert(path, w);
    }
    // Each touched history folder gets its index: the months on disk, with this fix's changes.
    let dirs: BTreeSet<String> = created
        .keys()
        .filter(|p| crate::batons::is_month(p))
        .filter_map(|p| p.rsplit_once('/').map(|(d, _)| d.to_owned()))
        .chain(indexed)
        .collect();
    for dir in dirs {
        let mut months = crate::batons::months_on_disk(&snap.root, &dir);
        for (path, w) in &created {
            if let Some(stem) = path
                .strip_prefix(&format!("{dir}/"))
                .and_then(|n| n.strip_suffix(".md"))
                .filter(|s| s.len() == 7)
            {
                months.insert(stem.to_owned(), w.text.replace("\r\n", "\n"));
            }
        }
        if months.is_empty() {
            continue;
        }
        let text = crate::batons::index_for(&snap.root, &dir, &months);
        let rel = format!("{dir}/README.md");
        let file = open(snap, &rel).unwrap_or(Working {
            bytes: Vec::new(),
            enc: encoding::Encoding {
                bom: false,
                ending: "\n",
            },
            text: String::new(),
        });
        created.insert(rel, Working { text, ..file });
    }
    files.extend(created);
    let changes = changes(files);
    let proposal = Proposal {
        title: format!(
            "Fix {} {} in {} {}",
            fixed.len(),
            if fixed.len() == 1 { "issue" } else { "issues" },
            changes.len(),
            if changes.len() == 1 { "file" } else { "files" }
        ),
        why: "sy check --fix: the checks' mechanical fixes".to_owned(),
        changes,
    };
    Fixes {
        proposal,
        fixed,
        left,
    }
}

/// A fact's new value as one proposal: its home, every slot and every view that shows it. The
/// impact review comes with it; its plain-text mentions are for review, not edited.
pub fn fact_update(
    snap: &Snapshot,
    node: &str,
    field: &str,
    value: &str,
    rules: &Rules,
) -> Result<(Impact, Proposal), String> {
    if value.contains(['\n', '\r']) {
        return Err("a fact's value is one line".to_owned());
    }
    let impact = facts::impact(snap, node, field)?;
    let home = &impact.home;
    let key = field.strip_prefix("baton.").unwrap_or(field);
    let mut files: BTreeMap<String, Working> = BTreeMap::new();
    let mut w = open(snap, &home.path)?;
    let at_home = |e: String| format!("{}: {e}", home.path);
    w.text = match home.home {
        "json" => sy_write::json::set_string(&w.text, &field.split('.').collect::<Vec<_>>(), value)
            .map_err(at_home)?,
        "frontmatter" => {
            let current = snap
                .files
                .iter()
                .find(|f| f.path == home.path)
                .and_then(|f| f.frontmatter.as_ref())
                .and_then(|fm| fm.get(field));
            if field.contains('.') || current.is_some_and(|v| !v.is_string() && !v.is_null()) {
                return Err(at_home(format!(
                    "{field} isn't a top-level text field; change it by hand"
                )));
            }
            frontmatter::set(
                &w.text,
                field,
                &FmValue::Text(value.to_owned()),
                w.enc.ending,
            )
            .map_err(at_home)?
        }
        _ => {
            let (a, b) = facts::baton_value_span(&w.text, key)
                .ok_or_else(|| at_home(format!("no Live handoff bullet for {key}")))?;
            edits::replace_ranges(&w.text, &[(a, b, value.to_owned())]).map_err(at_home)?
        }
    };
    files.insert(home.path.clone(), w);
    let slot_files: BTreeSet<&String> = impact.slots.iter().map(|s| &s.0).collect();
    for path in slot_files {
        if !files.contains_key(path) {
            files.insert(path.clone(), open(snap, path)?);
        }
        if let Some(w) = files.get_mut(path) {
            w.text = edits::set_slots(&w.text, node, field, value)
                .map_err(|e| format!("{path}: {e}"))?
                .0;
        }
    }
    let views = facts::load_views(snap, &mut Vec::new());
    let mut overrides = Overrides::new();
    overrides.insert((node.to_owned(), key.to_owned()), value.to_owned());
    for (path, _, id) in &impact.views {
        let Some(def) = views.get(id) else { continue };
        let want = facts::render_with(snap, def, &overrides);
        if !rules.is_clean(&want) {
            return Err(format!(
                "{path}: the view {id} with the new value isn't Linter-clean; fix its template in views.json"
            ));
        }
        if !files.contains_key(path) {
            files.insert(path.clone(), open(snap, path)?);
        }
        if let Some(w) = files.get_mut(path) {
            w.text = edits::set_view(&w.text, id, &want, w.enc.ending)
                .map_err(|e| format!("{path}: {e}"))?
                .0;
        }
    }
    let proposal = Proposal {
        title: format!("Set {node}.{field} to {value:?}"),
        why: format!(
            "fact update: its home, {} slots and {} views; {} files that mention the old value are for review",
            impact.slots.len(),
            impact.views.len(),
            impact.mentions.len()
        ),
        changes: changes(files),
    };
    Ok((impact, proposal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_values_are_quoted_and_nothing_else_moves() {
        let mut t = "---\ndraft: yes\nversion: 1.10 # pinned\nmode: 0755\nat: 1:30\nlink: [[Note]]\nlinks: [ [[a]], [[b]] ]\ntags:\n  - on\n  - fine\nok: \"yes\"\n---\nBody yes\n".to_owned();
        let left = fix_portable(&mut t);
        assert_eq!(
            t,
            "---\ndraft: \"yes\"\nversion: \"1.10\" # pinned\nmode: \"0755\"\nat: \"1:30\"\nlink: \"[[Note]]\"\nlinks: [ [[a]], [[b]] ]\ntags:\n  - \"on\"\n  - fine\nok: \"yes\"\n---\nBody yes\n"
        );
        assert_eq!(left, vec!["A list of [[wikilinks]]: quote each item."]);
        let again = t.clone();
        assert!(
            fix_portable(&mut t).len() == 1 && t == again,
            "a fixed point"
        );
    }
}
