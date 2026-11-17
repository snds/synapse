//! Deterministic drafts: an L0 line and an L1 overview written from what the item already says
//! about itself, with no model.
//!
//! - **Markdown** (a note, a skill's `SKILL.md`): L0 is the frontmatter's `description`, else
//!   the first sentence of the first paragraph, else the first heading. L1 is the description and
//!   the first paragraph, then the section headings.
//! - **A script or other text file:** its leading comment or docstring.
//! - **A folder:** its `README.md`, if it has one, and what it holds, counted by kind.
//! - **Anything else** says what it is: its kind and name.
//!
//! The text is clipped at a word to the schema's limits (L0 200 characters, L1 1200).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use sy_index::parse::{Frontmatter, frontmatter_of, split_frontmatter};
use sy_model::sources::ItemKind;

use super::{L0_MAX, L1_MAX, Member, SELF};

/// What one Markdown or text file says about itself.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Said {
    pub description: Option<String>,
    pub first_paragraph: Option<String>,
    pub headings: Vec<String>,
}

/// Collapses whitespace to single spaces and drops control characters.
pub fn one_line(s: &str) -> String {
    s.split_whitespace()
        .map(|w| w.chars().filter(|c| !c.is_control()).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `s` cut at a word to at most `max` characters, with an ellipsis when cut.
pub fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let cut: String = s.chars().take(max.saturating_sub(1)).collect();
    let at = cut.rfind(' ').filter(|&i| i > max / 2).unwrap_or(cut.len());
    format!("{}…", cut[..at].trim_end_matches([' ', ',', ';', ':']))
}

/// The first sentence of a paragraph.
fn first_sentence(p: &str) -> &str {
    let b = p.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        if matches!(c, b'.' | b'!' | b'?') && b.get(i + 1).is_none_or(|n| *n == b' ') {
            return &p[..=i];
        }
    }
    p
}

/// Markdown's inline marks taken out of a line: emphasis, link targets, heading hashes.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' | '_' if out.ends_with(|p: char| p.is_alphanumeric()) && c == '_' => out.push(c),
            '*' | '_' => {}
            '[' if chars.peek() == Some(&'[') => {
                // A wikilink: [[target|label]] reads as its label.
                chars.next();
                let mut inner = String::new();
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                    inner.push(c);
                }
                if chars.peek() == Some(&']') {
                    chars.next();
                }
                out.push_str(inner.rsplit('|').next().unwrap_or(&inner));
            }
            ']' if chars.peek() == Some(&'(') => {
                for c in chars.by_ref() {
                    if c == ')' {
                        break;
                    }
                }
            }
            '[' => {}
            _ => out.push(c),
        }
    }
    out
}

/// Reads a Markdown text: its description, first paragraph and headings.
pub fn markdown(text: &str) -> Said {
    let description = match frontmatter_of(text) {
        Frontmatter::Ok(v) => v
            .get("description")
            .and_then(Value::as_str)
            .map(one_line)
            .filter(|s| !s.is_empty()),
        _ => None,
    };
    let (_, body) = split_frontmatter(text);
    let mut said = Said {
        description,
        ..Said::default()
    };
    let mut fence = false;
    let mut comment = false;
    let mut para: Vec<String> = Vec::new();
    let mut done_para = false;
    for raw in body.lines() {
        let line = raw.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if comment || line.starts_with("<!--") {
            comment = !line.contains("-->");
            continue;
        }
        if let Some(h) = line.strip_prefix('#') {
            let h = one_line(&plain(h.trim_start_matches('#')));
            if !h.is_empty() {
                said.headings.push(h);
            }
            done_para |= !para.is_empty();
            continue;
        }
        let skip = line.is_empty()
            || line.starts_with('|')
            || line.starts_with('>')
            || line.starts_with("---")
            || line.starts_with("![")
            || line.starts_with('<');
        if skip {
            done_para |= !para.is_empty();
            continue;
        }
        if !done_para {
            para.push(plain(line.trim_start_matches(['-', '*', '+', ' '])));
        }
    }
    let p = one_line(&para.join(" "));
    said.first_paragraph = (!p.is_empty()).then_some(p);
    said
}

/// Reads a script's leading comment or docstring.
pub fn script(text: &str) -> Said {
    let mut lines = text.lines().peekable();
    if lines.peek().is_some_and(|l| l.starts_with("#!")) {
        lines.next();
    }
    let mut block = Vec::new();
    let mut doc: Option<&str> = None;
    for raw in lines {
        let l = raw.trim();
        if let Some(q) = doc {
            let (text, end) = match l.find(q) {
                Some(i) => (&l[..i], true),
                None => (l, false),
            };
            block.push(text.to_owned());
            if end {
                break;
            }
            continue;
        }
        if l.is_empty() && block.is_empty() {
            continue;
        }
        if block.is_empty()
            && let Some(q) = ["\"\"\"", "'''"].into_iter().find(|q| l.starts_with(q))
        {
            let rest = &l[3..];
            if let Some(i) = rest.find(q) {
                block.push(rest[..i].to_owned());
                break;
            }
            block.push(rest.to_owned());
            doc = Some(q);
            continue;
        }
        let stripped = ["///", "//!", "//", "#", "--", ";;", "rem ", "REM "]
            .into_iter()
            .find_map(|p| l.strip_prefix(p));
        match stripped {
            Some(s) if !s.starts_with('!') && !s.trim_start().starts_with("-*-") => {
                block.push(s.trim().to_owned());
            }
            _ => break,
        }
    }
    let p = one_line(&block.join(" "));
    Said {
        first_paragraph: (!p.is_empty()).then_some(p),
        ..Said::default()
    }
}

/// The file an item's words are read from: a skill's `SKILL.md`, or the item's own file.
fn source_file(m: &Member) -> String {
    if m.kind == ItemKind::Skill && !m.path.ends_with(".md") {
        format!("{}/SKILL.md", m.path)
    } else {
        m.path.clone()
    }
}

/// What a file at `rel` says about itself; empty when it can't be read as text.
pub fn said(root: &Path, rel: &str) -> Said {
    let Ok(path) = sy_write::proposal::inside(root, rel) else {
        return Said::default();
    };
    let Some(text) = sy_model::text::read_capped(path)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
    else {
        return Said::default();
    };
    let lower = rel.to_lowercase();
    if lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".mdx") {
        markdown(&text)
    } else {
        script(&text)
    }
}

fn kind_word(k: ItemKind, n: usize) -> String {
    let w = match k {
        ItemKind::McpServer => "MCP server",
        ItemKind::PlanItem => "plan item",
        other => other.as_str(),
    };
    match (n, k) {
        (1, _) | (_, ItemKind::Knowledge) => w.to_owned(),
        _ => format!("{w}s"),
    }
}

fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']) {
        "An"
    } else {
        "A"
    }
}

/// L0 and L1 for one item.
pub fn item(root: &Path, m: &Member) -> (String, String) {
    let mut s = said(root, &source_file(m));
    if s.description.is_none() {
        s.description = m
            .description
            .as_deref()
            .map(one_line)
            .filter(|d| !d.is_empty());
    }
    let kind = kind_word(m.kind, 1);
    let fallback = format!("{} {kind}: {}.", article(&kind), one_line(&m.name));
    let l0 = s
        .description
        .clone()
        .or_else(|| {
            s.first_paragraph
                .as_deref()
                .map(|p| first_sentence(p).to_owned())
        })
        .or_else(|| s.headings.first().cloned())
        .unwrap_or_else(|| fallback.clone());
    let mut l1 = String::new();
    for part in [s.description.as_deref(), s.first_paragraph.as_deref()]
        .into_iter()
        .flatten()
    {
        if !l1.contains(part) {
            if !l1.is_empty() {
                l1.push(' ');
            }
            l1.push_str(part);
        }
    }
    // The title heading usually repeats the name; the rest say what's inside.
    let sections: Vec<&str> = s
        .headings
        .iter()
        .skip(1)
        .map(String::as_str)
        .take(12)
        .collect();
    if !sections.is_empty() {
        if !l1.is_empty() {
            l1.push(' ');
        }
        l1.push_str(&format!("Sections: {}.", sections.join("; ")));
    }
    if l1.is_empty() {
        l1 = fallback;
    }
    (
        clip(&one_line(&l0), super::L0_MAX),
        clip(&l1, super::L1_MAX),
    )
}

/// What a folder holds, counted by kind: "3 skills and 1 tool".
pub fn counts(members: &[Member]) -> String {
    let mut by: BTreeMap<ItemKind, usize> = BTreeMap::new();
    for m in members {
        *by.entry(m.kind).or_default() += 1;
    }
    let parts: Vec<String> = by
        .into_iter()
        .map(|(k, n)| match k {
            ItemKind::Knowledge => {
                format!("{n} knowledge {}", if n == 1 { "note" } else { "notes" })
            }
            _ => format!("{n} {}", kind_word(k, n)),
        })
        .collect();
    match parts.as_slice() {
        [] => "nothing yet".to_owned(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// L0 and L1 for a folder: its README's words, if it has one, and what it holds.
pub fn folder(root: &Path, folder: &str, members: &[Member]) -> (String, String) {
    let readme = if folder == SELF {
        "README.md".to_owned()
    } else {
        format!("{folder}/README.md")
    };
    let s = said(root, &readme);
    let name = if folder == SELF {
        "The workspace root".to_owned()
    } else {
        folder.rsplit('/').next().unwrap_or(folder).to_owned()
    };
    let held = counts(members);
    let own = s.description.clone().or_else(|| {
        s.first_paragraph
            .as_deref()
            .map(|p| first_sentence(p).to_owned())
    });
    let l0 = match &own {
        Some(o) => o.clone(),
        None => format!("{name}: {held}."),
    };
    let names: Vec<String> = members.iter().map(|m| one_line(&m.name)).collect();
    let mut l1 = String::new();
    for part in [s.description.as_deref(), s.first_paragraph.as_deref()]
        .into_iter()
        .flatten()
    {
        if !l1.contains(part) {
            l1.push_str(part);
            l1.push(' ');
        }
    }
    l1.push_str(&format!("It holds {held}: {}.", names.join(", ")));
    (clip(&one_line(&l0), L0_MAX), clip(l1.trim(), L1_MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_gives_its_description_paragraph_and_headings() {
        let s = markdown(
            "---\nname: qa\ndescription: >-\n  Check work\n  before it ships.\n---\n# QA\n\n<!-- note -->\nRun the **checks** in [order](x.md). Then ask.\nMore of the first.\n\n```\n# not a heading\n```\n## Steps\nSecond paragraph.\n## Gates\n",
        );
        assert_eq!(
            s.description.as_deref(),
            Some("Check work before it ships.")
        );
        assert_eq!(
            s.first_paragraph.as_deref(),
            Some("Run the checks in order. Then ask. More of the first.")
        );
        assert_eq!(s.headings, ["QA", "Steps", "Gates"]);
    }

    #[test]
    fn a_script_gives_its_leading_comment_or_docstring() {
        let s = script(
            "#!/usr/bin/env python3\n\"\"\"Build the registry.\n\nFrom frontmatter.\n\"\"\"\nimport os\n",
        );
        assert_eq!(
            s.first_paragraph.as_deref(),
            Some("Build the registry. From frontmatter.")
        );
        let s = script("#!/bin/sh\n# Sync the vault.\n# Twice a day.\nset -e\n");
        assert_eq!(
            s.first_paragraph.as_deref(),
            Some("Sync the vault. Twice a day.")
        );
        assert_eq!(script("fn main() {}\n").first_paragraph, None);
    }

    #[test]
    fn clipping_keeps_whole_words_and_the_limit() {
        let long = "word ".repeat(100);
        let c = clip(long.trim(), 200);
        assert!(c.chars().count() <= 200, "{}", c.chars().count());
        assert!(c.ends_with("word…"));
        assert_eq!(clip("short", 200), "short");
    }

    #[test]
    fn counts_read_as_words() {
        let m = |k| Member {
            item: "x".into(),
            path: "x".into(),
            kind: k,
            name: "x".into(),
            description: None,
            hash: None,
        };
        assert_eq!(
            counts(&[m(ItemKind::Skill), m(ItemKind::Skill), m(ItemKind::Tool)]),
            "2 skills and 1 tool"
        );
        assert_eq!(counts(&[m(ItemKind::Knowledge)]), "1 knowledge note");
    }
}
