//! Links: the one place that reads and resolves a workspace's `[[wikilinks]]`.
//!
//! These are the workspace's own rules, `09-tools/vault_links.py` in snds/workspace, ported rule
//! for rule so its checks and Synapse never disagree about where a link goes:
//! - **Read:** `[[target#heading|alias]]`, `[[target#^block]]`, `![[embed]]`, and `\|` (the pipe
//!   escaped inside a Markdown table). A link inside code isn't a link.
//! - **Resolve:** a path to a file (with or without `.md`), then a name: a file's base name, a
//!   `SKILL.md`'s folder name, or a frontmatter alias. Live notes win over generated copies and
//!   archives, and a note beside the linking note breaks a tie. Two or more left is ambiguous,
//!   none is broken; neither is ever guessed.
//! - **Anchor:** `#heading` matches a heading (case and spacing ignored); `#^id` a `^id` mark.
//!
//! Pure functions, no I/O. `scripts/links-parity.py` holds the two to the same answers
//! on a real workspace.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"(!?)\[\[([^\]\n]+?)\]\]"));
static FENCE: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)```.*?```"));
static INLINE_CODE: LazyLock<Regex> = LazyLock::new(|| re(r"`[^`\n]*`"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^#{1,6}[ \t]+(.+?)[ \t#]*$"));
static BLOCK_ID: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)(?:^|\s)\^([A-Za-z0-9-]+)[ \t]*$"));
static FRONT_MATTER: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?s)\A---[ \t]*\n(.*?\n)---[ \t]*(?:\n|\z)"));
static ALIASES_FLOW: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^aliases:[ \t]*\[(.*?)\]"));
static ALIASES_BLOCK: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^aliases:[ \t]*\n((?:[ \t]+-[ \t]+.+\n?)+)"));
static ALIAS_ITEM: LazyLock<Regex> = LazyLock::new(|| re(r"-[ \t]+(.+)"));

/// One `[[link]]` in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLink {
    /// Empty for `[[#heading]]`, a link inside its own note.
    pub target: String,
    /// The heading it points at. `[[note#A#B]]` points at sub-heading B.
    pub heading: Option<String>,
    /// The block mark it points at, without its `^`.
    pub block: Option<String>,
    /// The words shown in place of the target.
    pub alias: Option<String>,
    pub embed: bool,
    /// 1-based, over the whole text.
    pub line: usize,
    /// The whole link's bytes, from `[[` (or the `!` of an embed) to `]]`.
    pub span: Range<usize>,
    /// The target's own bytes, so a move can rewrite it and keep everything around it.
    pub target_span: Range<usize>,
}

/// CRLF read as LF, as Python's text mode reads it.
fn unix(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

/// Fenced and inline code replaced with spaces, byte for byte, so offsets and lines still hold.
fn strip_code(text: &str) -> String {
    let blank = |m: &regex::Captures<'_>| {
        m[0].bytes()
            .map(|b| {
                if matches!(b, b'\n' | b'\r') {
                    b as char
                } else {
                    ' '
                }
            })
            .collect::<String>()
    };
    let fenced = FENCE.replace_all(text, blank);
    INLINE_CODE.replace_all(&fenced, blank).into_owned()
}

/// Byte offsets to 1-based lines.
pub(crate) struct Lines(Vec<usize>);

impl Lines {
    pub(crate) fn of(text: &str) -> Lines {
        Lines(text.match_indices('\n').map(|(i, _)| i).collect())
    }

    pub(crate) fn at(&self, offset: usize) -> usize {
        self.0.partition_point(|&n| n < offset) + 1
    }
}

/// Every `[[link]]` outside code, in order.
pub fn wikilinks(text: &str) -> Vec<WikiLink> {
    if !text.contains("[[") {
        return Vec::new();
    }
    let scan = strip_code(text);
    let lines = Lines::of(&scan);
    let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    LINK.captures_iter(&scan)
        .filter_map(|m| {
            let whole = m.get(0)?;
            let inner = m.get(2)?;
            let raw = inner.as_str();
            // `\|` inside a table is the same divider as `|`.
            let (body, alias) = match raw.split_once('|') {
                Some((b, a)) => (b.strip_suffix('\\').unwrap_or(b), a.replace("\\|", "|")),
                None => (raw, String::new()),
            };
            let (before, anchor) = body.split_once('#').unwrap_or((body, ""));
            let target = before.trim().trim_end_matches('\\');
            if target.starts_with('<') {
                return None; // a template's placeholder
            }
            let start = inner.start() + (before.len() - before.trim_start().len());
            let anchor = anchor.trim();
            let (heading, block) = match anchor.strip_prefix('^') {
                Some(b) => (None, some(b)),
                None => (some(anchor.rsplit('#').next().unwrap_or(anchor)), None),
            };
            Some(WikiLink {
                target: target.to_owned(),
                heading,
                block,
                alias: some(alias.trim()),
                embed: &m[1] == "!",
                line: lines.at(whole.start()),
                span: whole.range(),
                target_span: start..start + target.len(),
            })
        })
        .collect()
}

/// The frontmatter's `aliases`, as a list on one line or one item a line. An `aliases:` example in
/// the body doesn't count.
pub fn aliases_in(text: &str) -> Vec<String> {
    let text = unix(text);
    let Some(front) = FRONT_MATTER.captures(&text) else {
        return Vec::new();
    };
    let front = &front[1];
    let clean = |a: &str| a.trim().trim_matches(['"', '\'']).to_owned();
    let full = |a: &&str| !a.trim().is_empty();
    if let Some(m) = ALIASES_FLOW.captures(front) {
        return m[1].split(',').filter(full).map(clean).collect();
    }
    let Some(m) = ALIASES_BLOCK.captures(front) else {
        return Vec::new();
    };
    ALIAS_ITEM
        .captures_iter(&m[1])
        .filter_map(|c| c.get(1).map(|a| a.as_str()))
        .filter(full)
        .map(clean)
        .collect()
}

/// How two headings compare: case, spacing and link brackets don't count.
fn heading_key(h: &str) -> String {
    let h = h.replace("[[", "").replace("]]", "");
    h.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Every heading outside code, in order, as written.
pub fn headings(text: &str) -> Vec<String> {
    HEADING
        .captures_iter(&strip_code(&unix(text)))
        .map(|m| m[1].trim().to_owned())
        .collect()
}

pub fn has_heading(text: &str, heading: &str) -> bool {
    let want = heading_key(heading);
    HEADING
        .captures_iter(&strip_code(&unix(text)))
        .any(|m| heading_key(&m[1]) == want)
}

pub fn has_block(text: &str, block: &str) -> bool {
    BLOCK_ID.captures_iter(&unix(text)).any(|m| &m[1] == block)
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// The name a file answers to on its own: a `SKILL.md`'s folder, or the base name without its last
/// suffix (`.gitignore` keeps its name).
pub fn base_name(path: &str) -> &str {
    let name = file_name(path);
    if name == "SKILL.md" {
        return file_name(folder(path));
    }
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[..i],
        _ => name,
    }
}

/// Archives, logs and templates: a link lands there only when nothing live has the name.
fn set_aside(rel: &str) -> bool {
    let n = file_name(rel);
    rel.starts_with("_archive/")
        || rel.contains("/_archive/")
        || rel.ends_with("session-log.md")
        || rel.contains("templates/")
        || n.starts_with("_template")
        || n.ends_with("-template.md")
        || rel.contains("node_modules/")
}

/// A live note: Markdown, not set aside, and outside dot-folders (which hold generated copies).
pub fn live_note(rel: &str) -> bool {
    rel.ends_with(".md") && !set_aside(rel) && !folder(rel).split('/').any(|s| s.starts_with('.'))
}

/// Where a link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    One(String),
    /// Two or more files have the name; the person says which.
    Ambiguous(Vec<String>),
    Broken,
}

impl Resolved {
    pub fn one(self) -> Option<String> {
        match self {
            Resolved::One(p) => Some(p),
            _ => None,
        }
    }
}

/// Every file and the names it answers to.
#[derive(Debug, Default, Clone)]
pub struct Names {
    files: HashSet<String>,
    by_name: BTreeMap<String, BTreeSet<String>>,
    ids: HashMap<String, String>,
}

impl Names {
    /// Adds a file with its frontmatter aliases ([`aliases_in`]; none for a file that isn't
    /// Markdown).
    pub fn add(&mut self, path: &str, aliases: impl IntoIterator<Item = String>) {
        self.files.insert(path.to_owned());
        for name in std::iter::once(base_name(path).to_owned()).chain(aliases) {
            self.by_name
                .entry(name)
                .or_default()
                .insert(path.to_owned());
        }
    }

    /// The file's permanent ID, which a frontmatter field can name it by.
    pub fn add_id(&mut self, path: &str, id: String) {
        self.ids.entry(id).or_insert_with(|| path.to_owned());
    }

    /// The same names once the file at `from` is at `to`. `aliases` are its own ([`aliases_in`]),
    /// which move with it.
    pub fn moved(&self, from: &str, to: &str, aliases: impl IntoIterator<Item = String>) -> Names {
        let mut names = self.clone();
        names.files.remove(from);
        names.by_name.retain(|_, files| {
            files.remove(from);
            !files.is_empty()
        });
        names.add(to, aliases);
        for path in names.ids.values_mut().filter(|p| *p == from) {
            to.clone_into(path);
        }
        names
    }

    /// True when a file answers to this name (not a path).
    pub fn has_name(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    pub fn has_file(&self, path: &str) -> bool {
        self.files.contains(path)
    }

    /// Every name and the files that answer to it, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &BTreeSet<String>)> {
        self.by_name.iter().map(|(n, f)| (n.as_str(), f))
    }

    /// The file at a path, given with or without `.md`.
    fn at_path(&self, path: &str) -> Option<String> {
        if self.files.contains(path) {
            return Some(path.to_owned());
        }
        let md = format!("{path}.md");
        self.files.contains(&md).then_some(md)
    }

    /// Where `[[target]]`, written in the file `source`, goes.
    pub fn resolve(&self, target: &str, source: &str) -> Resolved {
        if let Some(p) = self.at_path(target) {
            return Resolved::One(p);
        }
        let Some(all) = self.by_name.get(target) else {
            return Resolved::Broken;
        };
        let mut hits: Vec<&String> = all.iter().filter(|p| live_note(p)).collect();
        if hits.is_empty() {
            hits = all.iter().collect();
        }
        if hits.len() > 1 {
            let mut beside = hits.iter().filter(|p| folder(p) == folder(source));
            if let (Some(p), None) = (beside.next(), beside.next()) {
                return Resolved::One((*p).clone());
            }
        }
        match hits.as_slice() {
            [p] => Resolved::One((*p).clone()),
            _ => Resolved::Ambiguous(hits.into_iter().cloned().collect()),
        }
    }

    /// Where a name in a frontmatter field goes. A field can also give a permanent ID, and where a
    /// skill and a note share the name it means the skill.
    pub fn resolve_field(&self, target: &str, source: &str) -> Resolved {
        match self.resolve(target, source) {
            Resolved::Broken => self
                .ids
                .get(target)
                .map_or(Resolved::Broken, |p| Resolved::One(p.clone())),
            Resolved::Ambiguous(files) => {
                let mut skills = files.iter().filter(|p| file_name(p) == "SKILL.md");
                match (skills.next(), skills.next()) {
                    (Some(p), None) => Resolved::One(p.clone()),
                    _ => Resolved::Ambiguous(files),
                }
            }
            r => r,
        }
    }

    /// Where a Markdown link's address goes: a path from the source's folder, or from the
    /// workspace's root.
    pub fn resolve_address(&self, address: &str, source: &str) -> Resolved {
        let address = unescape(address);
        let from_root = address.strip_prefix('/');
        [
            from_root.map_or_else(
                || normalize(&format!("{}/{address}", folder(source))),
                normalize,
            ),
            normalize(&address),
        ]
        .into_iter()
        .flatten()
        .find_map(|p| self.at_path(&p))
        .map_or(Resolved::Broken, Resolved::One)
    }
}

/// `a/b/../c` → `a/c`; none when it climbs out of the workspace.
pub fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// `%20` and the like, as a Markdown address writes them. Anything that isn't valid stays as it is.
pub fn unescape(s: &str) -> Cow<'_, str> {
    if !s.contains('%') {
        return Cow::Borrowed(s);
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && let (Some(h), Some(l)) = (
                b.get(i + 1).copied().and_then(hex),
                b.get(i + 2).copied().and_then(hex),
            )
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_or(Cow::Borrowed(s), Cow::Owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_form_with_its_line_and_bytes() {
        let t = "a [[x#H 1|X]] b ![[img.png]] `[[code]]`\n```\n[[fenced]]\n```\n| [[t/README\\|t]] |\n[[n#^b1]] [[n#A#B]] [[#here]] [[<name>]]";
        let l = wikilinks(t);
        assert_eq!(
            l.iter().map(|l| l.target.as_str()).collect::<Vec<_>>(),
            ["x", "img.png", "t/README", "n", "n", ""]
        );
        assert_eq!(
            (l[0].heading.as_deref(), l[0].alias.as_deref(), l[0].line),
            (Some("H 1"), Some("X"), 1)
        );
        assert!(l[1].embed && !l[0].embed);
        assert_eq!((l[2].alias.as_deref(), l[2].line), (Some("t"), 5));
        assert_eq!((l[3].block.as_deref(), l[3].line), (Some("b1"), 6));
        assert_eq!(l[4].heading.as_deref(), Some("B"));
        assert_eq!(l[5].heading.as_deref(), Some("here"));
        assert_eq!(&t[l[0].span.clone()], "[[x#H 1|X]]");
        assert_eq!(&t[l[1].span.clone()], "![[img.png]]");
        for l in &l {
            assert_eq!(&t[l.target_span.clone()], l.target);
        }
    }

    #[test]
    fn bytes_hold_past_code_that_is_not_ascii() {
        let t = "`é→` [[ñandú]]\r\n```\r\n→\r\n```\r\n[[ b ]]";
        let l = wikilinks(t);
        assert_eq!(&t[l[0].target_span.clone()], "ñandú");
        assert_eq!(&t[l[1].target_span.clone()], "b");
        assert_eq!(l[1].line, 5);
    }

    #[test]
    fn aliases_count_only_in_frontmatter() {
        assert_eq!(
            aliases_in("---\naliases: [a, \"b c\", ]\n---\n"),
            ["a", "b c"]
        );
        assert_eq!(
            aliases_in("---\r\nname: x\r\naliases:\r\n  - a\r\n  - 'b'\r\n---\r\n"),
            ["a", "b"]
        );
        assert!(aliases_in("# Spec\n```yaml\naliases:\n  - ds\n```\n").is_empty());
    }

    #[test]
    fn base_names_follow_python() {
        let got = [
            "a/note.md",
            "llms.txt",
            ".gitignore",
            "a.tar.gz",
            "s/x/SKILL.md",
        ]
        .map(base_name);
        assert_eq!(got, ["note", "llms", ".gitignore", "a.tar", "x"]);
    }

    #[test]
    fn anchors() {
        let t = "# DS\r\n## Tokens  Tier ##\r\nx ^tok\r\n```\n# not this\n```\n";
        assert!(has_heading(t, "tokens tier") && has_heading(t, "ds"));
        assert!(!has_heading(t, "not this"));
        assert!(has_block(t, "tok") && !has_block(t, "to"));
    }

    fn names(files: &[(&str, &[&str])]) -> Names {
        let mut n = Names::default();
        for (p, a) in files {
            n.add(p, a.iter().map(|a| (*a).to_owned()));
        }
        n
    }

    #[test]
    fn resolves_by_path_then_name_and_never_guesses() {
        let n = names(&[
            (".claude/skills/ds/SKILL.md", &[]),
            ("09-tools/ds.py", &[]),
            ("03-skills/ds/SKILL.md", &["design-system"]),
            ("a/note.md", &[]),
            ("b/note.md", &[]),
            ("_archive/old.md", &[]),
            ("page.md", &[]),
        ]);
        let one = |t: &str, s: &str| n.resolve(t, s).one();
        assert_eq!(
            one("ds", "page.md").as_deref(),
            Some("03-skills/ds/SKILL.md")
        );
        assert_eq!(
            one("design-system", "page.md").as_deref(),
            Some("03-skills/ds/SKILL.md")
        );
        assert_eq!(one("a/note", "page.md").as_deref(), Some("a/note.md"));
        assert_eq!(one("old", "page.md").as_deref(), Some("_archive/old.md"));
        assert_eq!(one("note", "b/other.md").as_deref(), Some("b/note.md"));
        assert_eq!(
            n.resolve("note", "page.md"),
            Resolved::Ambiguous(vec!["a/note.md".into(), "b/note.md".into()])
        );
        assert_eq!(n.resolve("gone", "page.md"), Resolved::Broken);
    }

    #[test]
    fn a_field_can_mean_a_skill_or_an_id() {
        let mut n = names(&[("s/qa/SKILL.md", &[]), ("notes/qa.md", &[])]);
        n.add_id("notes/qa.md", "n-7f3k9q2m".into());
        assert!(matches!(n.resolve("qa", "x.md"), Resolved::Ambiguous(_)));
        let one = |t: &str| n.resolve_field(t, "x.md").one();
        assert_eq!(one("qa").as_deref(), Some("s/qa/SKILL.md"));
        assert_eq!(one("n-7f3k9q2m").as_deref(), Some("notes/qa.md"));
    }

    #[test]
    fn markdown_addresses_start_at_the_file() {
        let n = names(&[("a/my note.md", &[]), ("top.md", &[])]);
        let one = |t: &str, s: &str| n.resolve_address(t, s).one();
        assert_eq!(
            one("my%20note.md", "a/x.md").as_deref(),
            Some("a/my note.md")
        );
        assert_eq!(one("../top", "a/x.md").as_deref(), Some("top.md"));
        assert_eq!(one("/top.md", "a/x.md").as_deref(), Some("top.md"));
        assert_eq!(one("../../top.md", "a/x.md"), None);
        assert_eq!(unescape("50%"), "50%");
    }
}
