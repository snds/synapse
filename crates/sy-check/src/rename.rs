//! Renaming or moving a note, with every link to it (Obsidian independence, item 4): one proposal
//! that moves the file and rewrites each link in the link's own style, so nothing is left pointing
//! at the old name.
//!
//! - **By name stays by name.** `[[plan]]` becomes `[[new-name]]`; a path stays a path, with or
//!   without its `.md`; a Markdown address stays relative to its file. Headings, blocks and shown
//!   words are never touched.
//! - **Only what has to change.** A link that still goes to the same file (an alias, a name that
//!   didn't change) is left as it is.
//! - **Other notes keep their links too.** When the new name is one another note already has, the
//!   links to that note become paths, so the move never makes a link ambiguous.
//! - **Checked, never guessed.** Each rewritten file is read again; if any link would go anywhere
//!   else than it did, there is no proposal, and the refusal says where.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use sy_index::links::{self, base_name, folder};
use sy_index::parse;
use sy_index::{Index, Names, Resolved};
use sy_model::node::NodeType;
use sy_write::edits::replace_ranges;
use sy_write::proposal::{Change, Proposal, inside};

/// One move, and the names before and after it.
struct Move<'a> {
    from: &'a str,
    to: &'a str,
    was: &'a Names,
    now: Names,
}

impl Move<'_> {
    /// A path once the move is made.
    fn at(&self, path: &str) -> String {
        if path == self.from { self.to } else { path }.to_owned()
    }

    /// The path a link should go to after the move, when leaving it as written would send it
    /// somewhere else. A link that already went nowhere, or to several files, isn't this move's.
    fn owed(&self, was: Resolved, now: Resolved) -> Option<String> {
        let want = self.at(&was.one()?);
        (now != Resolved::One(want.clone())).then_some(want)
    }

    /// `[[target]]` for `want`: by name when it was a name and that name is enough, else by path.
    fn wiki(&self, target: &str, want: &str, source: &str) -> String {
        let path = match want.strip_suffix(".md") {
            Some(bare) if !target.ends_with(".md") => bare,
            _ => want,
        };
        let name = base_name(want);
        let by_name = !target.contains('/') && !target.ends_with(".md");
        if by_name && self.now.resolve(name, source).one().as_deref() == Some(want) {
            name.to_owned()
        } else {
            path.to_owned()
        }
    }

    /// A Markdown address for `want`, from the file at `source`: relative stays relative, and one
    /// from the workspace's root stays that.
    fn address(&self, target: &str, want: &str, source_was: &str, source: &str) -> String {
        let bare = links::unescape(target);
        let want = match want.strip_suffix(".md") {
            Some(w) if !bare.ends_with(".md") => w,
            _ => want,
        };
        let beside = links::normalize(&format!("{}/{bare}", folder(source_was)));
        let relative =
            beside.is_some_and(|p| self.was.has_file(&p) || self.was.has_file(&format!("{p}.md")));
        let path = if bare.starts_with('/') {
            format!("/{want}")
        } else if relative {
            let path = relative_to(folder(source), want);
            if bare.starts_with("./") && !path.starts_with("../") {
                format!("./{path}")
            } else {
                path
            }
        } else {
            want.to_owned()
        };
        // Written with a space, it sits in `<…>` and stays plain; else what would end it is escaped.
        if target.contains(' ') {
            path
        } else {
            path.replace('%', "%25")
                .replace(' ', "%20")
                .replace('(', "%28")
                .replace(')', "%29")
        }
    }

    /// What to change in one file's text, which is at `was` now and at `now` after.
    fn edits(&self, text: &str, was: &str, node_type: Option<NodeType>) -> Vec<Edit> {
        let now = self.at(was);
        let mut edits = Vec::new();
        for l in links::wikilinks(text) {
            if l.target.is_empty() {
                continue;
            }
            let owed = self.owed(
                self.was.resolve(&l.target, was),
                self.now.resolve(&l.target, &now),
            );
            if let Some(want) = owed {
                edits.push((l.target_span, self.wiki(&l.target, &want, &now)));
            }
        }
        for a in parse::addresses(text) {
            let owed = self.owed(
                self.was.resolve_address(&a.target, was),
                self.now.resolve_address(&a.target, &now),
            );
            if let Some(want) = owed {
                edits.push((a.span, self.address(&a.target, &want, was, &now)));
            }
        }
        let yaml = text.len() - parse::split_frontmatter(text).1.len();
        let mut seen = BTreeSet::new();
        for e in parse::parse(was, text.as_bytes(), node_type).edges {
            let owed = self.owed(
                self.was.resolve_field(&e.target, was),
                self.now.resolve_field(&e.target, &now),
            );
            let Some(want) = owed else { continue };
            let key = e.origin.rsplit('.').next().unwrap_or(&e.origin);
            if !seen.insert((key.to_owned(), e.target.clone())) {
                continue;
            }
            let name = self.wiki(&e.target, &want, &now);
            for span in field_spans(&text[..yaml], key, &e.target) {
                // A `[[link]]` in a field was read with the text's links above.
                if !edits
                    .iter()
                    .any(|(s, _): &Edit| s.start < span.end && span.start < s.end)
                {
                    edits.push((span, name.clone()));
                }
            }
        }
        edits
    }

    /// Where every link in a text goes, in order.
    fn goes(names: &Names, text: &str, path: &str, node_type: Option<NodeType>) -> Vec<Goes> {
        let parsed = parse::parse(path, text.as_bytes(), node_type);
        let links = parsed.links.into_iter().map(|l| {
            let to = if l.wiki {
                names.resolve(&l.target, path)
            } else {
                names.resolve_address(&l.target, path)
            };
            (l.target, to.one())
        });
        let fields = parsed.edges.into_iter().map(|e| {
            let to = names.resolve_field(&e.target, path).one();
            (e.target, to)
        });
        links.chain(fields).collect()
    }
}

type Edit = (Range<usize>, String);
/// A link as written, and the one file it goes to.
type Goes = (String, Option<String>);

/// `want` as reached from the folder `from`.
fn relative_to(from: &str, want: &str) -> String {
    let dirs: Vec<&str> = from.split('/').filter(|p| !p.is_empty()).collect();
    let parts: Vec<&str> = want.split('/').collect();
    let shared = dirs
        .iter()
        .zip(&parts[..parts.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    std::iter::repeat_n("..", dirs.len() - shared)
        .chain(parts[shared..].iter().copied())
        .collect::<Vec<_>>()
        .join("/")
}

/// Every place a field's own lines name `target`: from `key:` to the next key at its depth.
fn field_spans(yaml: &str, key: &str, target: &str) -> Vec<Range<usize>> {
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/');
    let mut out = Vec::new();
    let mut depth = None;
    let mut at = 0;
    for line in yaml.split_inclusive('\n') {
        let indent = line.len() - line.trim_start().len();
        let rest = line.trim_start();
        let mut from = 0;
        if rest.starts_with(key) && rest[key.len()..].starts_with(':') {
            depth = Some(indent);
            from = indent + key.len() + 1;
        } else if depth
            .is_some_and(|d| indent <= d && !rest.starts_with('-') && !rest.trim().is_empty())
        {
            depth = None;
        }
        if depth.is_some() {
            for (i, _) in line[from..].match_indices(target) {
                let (a, b) = (from + i, from + i + target.len());
                if !line[..a].ends_with(part) && !line[b..].starts_with(part) {
                    out.push(at + a..at + b);
                }
            }
        }
        at += line.len();
    }
    out
}

/// What a rename would do, and the proposal that does it.
#[derive(Debug)]
pub struct Rename {
    pub proposal: Proposal,
    /// Links rewritten, and in how many files (the moved note's own count too).
    pub links: usize,
    pub files: usize,
}

/// Plans moving the file at `from` to `to`, with every link to it. Nothing is written.
pub fn rename(ix: &Index, from: &str, to: &str) -> Result<Rename, String> {
    let root = ix.root();
    let to = to.trim();
    if from == to {
        return Err("That's its name already.".into());
    }
    if !ix.contains(from).map_err(|e| e.to_string())? {
        return Err(format!("There's no {from} here."));
    }
    if base_name(from) != file_stem(from) || to.ends_with("/SKILL.md") {
        return Err("A skill goes by its folder's name; rename it in Skills.".into());
    }
    if from.ends_with(".md") != to.ends_with(".md") {
        return Err("Keep the .md at the end, or links to it stop working.".into());
    }
    // On a disk that ignores case, a new case is the same file, so the move would remove it.
    if from.eq_ignore_ascii_case(to) {
        return Err("Changing only the case isn't safe on every computer. Pick another name, then change it back.".into());
    }
    let target = inside(root, to).map_err(|e| e.to_string())?;
    if target.symlink_metadata().is_ok() {
        return Err(format!("There's already a {to}."));
    }
    // The nearest folder that's there already must be one Synapse reads, or the note goes missing.
    let mut near = folder(to);
    while !near.is_empty() && !root.join(near).exists() {
        near = folder(near);
    }
    if !near.is_empty() && !ix.walkable(near) {
        return Err(format!(
            "{near} isn't a folder Synapse reads. Pick another."
        ));
    }

    let bytes = read(root, from)?;
    let own = String::from_utf8(bytes.clone()).ok();
    let was = ix.names().map_err(|e| e.to_string())?;
    let aliases = own.as_deref().map(links::aliases_in).unwrap_or_default();
    let m = Move {
        from,
        to,
        now: was.moved(from, to, aliases),
        was: &was,
    };

    // The files with a link that would go somewhere else, and the moved one, which may only need moving.
    let mut sources = BTreeSet::from([from.to_owned()]);
    for e in ix.edges().map_err(|e| e.to_string())? {
        let mut after = e.clone();
        after.source = m.at(&e.source);
        if m.owed(e.resolve(&was), after.resolve(&m.now)).is_some() {
            sources.insert(e.source);
        }
    }
    let types: BTreeMap<String, Option<NodeType>> = ix
        .files()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|f| sources.contains(&f.path))
        .map(|f| (f.path, f.node_type.and_then(|t| t.parse().ok())))
        .collect();

    let (mut changes, mut count, mut files) = (Vec::new(), 0, 0);
    for source in &sources {
        let moved = source == from;
        let before = if moved {
            bytes.clone()
        } else {
            read(root, source)?
        };
        let after = match std::str::from_utf8(&before) {
            Err(_) => before.clone(),
            Ok(text) => {
                let node_type = types.get(source).copied().flatten();
                let mut edits: Vec<(usize, usize, String)> = m
                    .edits(text, source, node_type)
                    .into_iter()
                    .map(|(s, with)| (s.start, s.end, with))
                    .collect();
                edits.sort();
                edits.dedup();
                let after = replace_ranges(text, &edits)?;
                verify(&m, text, &after, source, node_type)?;
                count += edits.len();
                files += usize::from(!edits.is_empty());
                after.into_bytes()
            }
        };
        if moved {
            changes.push(Change::new(to, Vec::new(), after));
            changes.push(Change::remove(from, before));
        } else {
            changes.push(Change::new(source, before, after));
        }
    }
    let verb = if folder(from) == folder(to) {
        "Rename"
    } else {
        "Move"
    };
    let many = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    Ok(Rename {
        proposal: Proposal {
            title: format!("{verb} {from} to {to}"),
            why: if count == 0 {
                "No link needs changing.".into()
            } else {
                format!(
                    "It also points {} in {} at the new place.",
                    many(count, "link"),
                    many(files, "file")
                )
            },
            changes,
        },
        links: count,
        files,
    })
}

fn file_stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

fn read(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    let path = inside(root, rel).map_err(|e| e.to_string())?;
    std::fs::read(path).map_err(|e| format!("{rel}: {e}"))
}

/// Every link in the rewritten text goes where it went before, or there's no proposal.
fn verify(
    m: &Move,
    before: &str,
    after: &str,
    source: &str,
    t: Option<NodeType>,
) -> Result<(), String> {
    let was = Move::goes(m.was, before, source, t);
    let now = Move::goes(&m.now, after, &m.at(source), t);
    if was.len() != now.len() {
        return Err(format!(
            "{source} can't be rewritten safely. Change its links by hand first."
        ));
    }
    for ((written, a), (_, b)) in was.iter().zip(&now) {
        let Some(a) = a else { continue };
        if b.as_deref() != Some(m.at(a).as_str()) {
            return Err(format!(
                "The link to {written} in {source} can't be rewritten safely. Change it by hand first."
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use sy_model::layout::Layout;

    const LAYOUT: &str = r#"{"name":"test","layout":[
        {"match":"AGENTS.md","type":"workspace"},
        {"match":"skills/*/SKILL.md","type":"skill"},
        {"match":"notes/**/*.md","type":"memory"}],"exclude":[]}"#;

    fn space(files: &[(&str, &str)]) -> (tempfile::TempDir, Index) {
        let dir = tempfile::tempdir().unwrap();
        for (p, t) in files {
            let p = dir.path().join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, t).unwrap();
        }
        let mut ix = Index::open_in_memory(dir.path(), Layout::from_json(LAYOUT).unwrap()).unwrap();
        ix.refresh().unwrap();
        (dir, ix)
    }

    fn after<'a>(r: &'a Rename, path: &str) -> &'a str {
        let c = r
            .proposal
            .changes
            .iter()
            .find(|c| c.path == path && !c.removes);
        std::str::from_utf8(&c.unwrap_or_else(|| panic!("{path} isn't changed")).after).unwrap()
    }

    #[test]
    fn each_link_keeps_its_own_style() {
        let (_d, ix) = space(&[
            (
                "notes/plan.md",
                "---\naliases: [the plan]\n---\n# Plan\nSee [d](../docs/d.md) and [[plan#Plan]].\n",
            ),
            (
                "docs/d.md",
                "[p](../notes/plan.md#Plan) [q](/notes/plan) [r][x]\n\n[x]: ../notes/plan.md\n",
            ),
            (
                "AGENTS.md",
                "[[plan]] [[plan#Plan|the words]] [[notes/plan]] [[notes/plan.md]] ![[plan]] [[the plan]]\n`[[plan]]` | [[plan\\|t]]\n",
            ),
            (
                "notes/n.md",
                "---\nrelated: [plan, other]\n---\n- [[plan]]\n",
            ),
        ]);
        let r = rename(&ix, "notes/plan.md", "docs/2026/road map.md").unwrap();
        assert_eq!(
            after(&r, "AGENTS.md"),
            "[[road map]] [[road map#Plan|the words]] [[docs/2026/road map]] [[docs/2026/road map.md]] ![[road map]] [[the plan]]\n`[[plan]]` | [[road map\\|t]]\n"
        );
        assert_eq!(
            after(&r, "docs/d.md"),
            "[p](2026/road%20map.md#Plan) [q](/docs/2026/road%20map) [r][x]\n\n[x]: 2026/road%20map.md\n"
        );
        assert_eq!(
            after(&r, "notes/n.md"),
            "---\nrelated: [road map, other]\n---\n- [[road map]]\n"
        );
        // The note's own links are read from where it now is.
        assert_eq!(
            after(&r, "docs/2026/road map.md"),
            "---\naliases: [the plan]\n---\n# Plan\nSee [d](../d.md) and [[road map#Plan]].\n"
        );
        assert!(
            r.proposal
                .changes
                .iter()
                .any(|c| c.removes && c.path == "notes/plan.md")
        );
        assert_eq!(
            r.proposal.title,
            "Move notes/plan.md to docs/2026/road map.md"
        );
        assert_eq!((r.links, r.files), (13, 4));
    }

    #[test]
    fn a_name_another_note_has_makes_links_to_both_paths() {
        let (_d, ix) = space(&[
            ("notes/a/plan.md", "x\n"),
            ("notes/b/draft.md", "x\n"),
            ("AGENTS.md", "[[plan]] and [[draft]]\n"),
        ]);
        let r = rename(&ix, "notes/b/draft.md", "notes/b/plan.md").unwrap();
        assert_eq!(
            after(&r, "AGENTS.md"),
            "[[notes/a/plan]] and [[notes/b/plan]]\n"
        );
    }

    #[test]
    fn only_what_has_to_change_changes() {
        let (_d, ix) = space(&[
            ("notes/plan.md", "x\n"),
            ("AGENTS.md", "[[plan]] [[gone]]\n"),
        ]);
        let r = rename(&ix, "notes/plan.md", "notes/old/plan.md").unwrap();
        assert_eq!((r.links, r.proposal.changes.len()), (0, 2));
    }

    #[test]
    fn it_refuses_in_words() {
        let (_d, ix) = space(&[
            ("notes/plan.md", "x\n"),
            ("notes/b.md", "x\n"),
            ("skills/qa/SKILL.md", "---\nname: qa\n---\n"),
        ]);
        let no = |from: &str, to: &str| rename(&ix, from, to).unwrap_err();
        assert_eq!(
            no("notes/plan.md", "notes/b.md"),
            "There's already a notes/b.md."
        );
        assert!(no("notes/plan.md", "notes/plan").contains(".md"));
        assert!(no("skills/qa/SKILL.md", "skills/q/SKILL.md").contains("Skills"));
        assert!(no("gone.md", "x.md").contains("no gone.md"));
        assert!(!no("notes/plan.md", "../out.md").is_empty());
        assert!(no("notes/plan.md", "notes/Plan.md").contains("case"));
    }
}
