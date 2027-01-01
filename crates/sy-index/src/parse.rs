//! Parsing one file's bytes into what the index stores: identity, title, frontmatter, links and
//! typed edges, and searchable text. Pure functions, no I/O.
//!
//! Frontmatter that no YAML reader accepts is an issue, never a crash (Stage 1 plan, item 3).

use pulldown_cmark::{Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};
use serde_json::Value;
use sy_model::node::{EdgeKind, NodeType};

/// Text larger than this isn't put in the full-text index (it's still classified and hashed).
pub const FTS_MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum Frontmatter {
    /// The file has no frontmatter block.
    None,
    Ok(Value),
    /// A block exists but YAML rejects it; the message says where.
    Invalid(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The target as written, without `#heading` or `|alias`.
    pub target: String,
    /// `link` for a wikilink or relative Markdown link, `embed` for `![[...]]` or an image.
    pub kind: &'static str,
    /// A `[[wikilink]]`, which resolves by name; else a Markdown link, which is an address.
    pub wiki: bool,
    /// The heading (`#heading`) or block mark (`#^block`) it points at, and a wikilink's
    /// `|alias`.
    pub heading: Option<String>,
    pub block: Option<String>,
    pub alias: Option<String>,
    /// 1-based, in the file.
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldEdge {
    pub kind: EdgeKind,
    pub target: String,
    /// The frontmatter field that declared it, such as `metadata.prerequisites`.
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub id: Option<String>,
    pub title: Option<String>,
    /// Other names a link can use for the file (frontmatter `aliases`).
    pub aliases: Vec<String>,
    pub frontmatter: Frontmatter,
    pub links: Vec<Link>,
    pub edges: Vec<FieldEdge>,
    /// Text for full-text search, when the file is text and not too large.
    pub text: Option<String>,
    /// Not valid UTF-8: classified and hashed only.
    pub binary: bool,
}

impl Parsed {
    /// A file over the read limit: recorded by path and hash, with nothing read from it.
    pub fn unread() -> Parsed {
        Parsed {
            id: None,
            title: None,
            aliases: vec![],
            frontmatter: Frontmatter::None,
            links: vec![],
            edges: vec![],
            text: None,
            binary: false,
        }
    }
}

/// Splits a leading `---` frontmatter block off Markdown text. Handles a byte-order mark and
/// CRLF line endings. Returns `(yaml, body)`, or `(None, text)` when there's no complete block.
pub fn split_frontmatter(text: &str) -> (Option<&str>, &str) {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = t
        .strip_prefix("---\n")
        .or_else(|| t.strip_prefix("---\r\n"))
    else {
        return (None, text);
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            return (Some(&rest[..offset]), &rest[offset + line.len()..]);
        }
        offset += line.len();
    }
    (None, text)
}

/// A text's frontmatter, read the way the index reads it.
pub fn frontmatter_of(text: &str) -> Frontmatter {
    let (yaml, _) = split_frontmatter(text);
    match yaml {
        None => Frontmatter::None,
        Some(y) if y.trim().is_empty() => Frontmatter::Ok(Value::Object(Default::default())),
        Some(y) => match serde_saphyr::from_str::<Value>(y) {
            Ok(Value::Null) => Frontmatter::Ok(Value::Object(Default::default())),
            Ok(v) => Frontmatter::Ok(v),
            Err(e) => Frontmatter::Invalid(
                e.to_string()
                    .lines()
                    .next()
                    .unwrap_or("invalid YAML")
                    .chars()
                    .take(200)
                    .collect(),
            ),
        },
    }
}

/// Parses one file. `node_type` comes from the layout map and decides which fields are edges.
pub fn parse(path: &str, bytes: &[u8], node_type: Option<NodeType>) -> Parsed {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Parsed {
            id: None,
            title: None,
            aliases: vec![],
            frontmatter: Frontmatter::None,
            links: vec![],
            edges: vec![],
            text: None,
            binary: true,
        };
    };
    let lower = path.to_ascii_lowercase();
    let searchable = |s: &str| (s.len() <= FTS_MAX_BYTES).then(|| s.to_owned());
    if lower.ends_with(".json") {
        let v: Option<Value> = serde_json::from_str(text).ok();
        let field = |k: &str| {
            v.as_ref()
                .and_then(|v| v.get(k))
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        return Parsed {
            id: field("id").filter(|i| sy_model::id::is_valid(i)),
            title: field("title").or_else(|| field("name")),
            aliases: vec![],
            frontmatter: Frontmatter::None,
            links: vec![],
            edges: vec![],
            text: searchable(text),
            binary: false,
        };
    }
    if !(lower.ends_with(".md") || lower.ends_with(".mdc")) {
        return Parsed {
            id: None,
            title: None,
            aliases: vec![],
            frontmatter: Frontmatter::None,
            links: vec![],
            edges: vec![],
            text: searchable(text),
            binary: false,
        };
    }

    let (_, body) = split_frontmatter(text);
    let frontmatter = frontmatter_of(text);
    let fm = match &frontmatter {
        Frontmatter::Ok(v) => Some(v),
        _ => None,
    };
    let get = |k: &str| fm.and_then(|v| v.get(k));
    let meta = |k: &str| get("metadata").and_then(|m| m.get(k));
    let id = get("id")
        .or_else(|| meta("id"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let (links, h1) = body_links(text, text.len() - body.len());
    let title = get("title")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or(h1);
    let edges = fm.map(|v| field_edges(v, node_type)).unwrap_or_default();
    Parsed {
        id,
        title,
        aliases: crate::links::aliases_in(text),
        frontmatter,
        links,
        edges,
        text: searchable(body),
        binary: false,
    }
}

/// Wikilinks, relative Markdown links and embeds in a Markdown body (`text` from byte `start`), in
/// order, plus the first H1's text. Wikilinks are read by [`crate::links`], so the index, the
/// checks and the workspace's own tools agree on them.
fn body_links(text: &str, start: usize) -> (Vec<Link>, Option<String>) {
    let lines = crate::links::Lines::of(text);
    let mut links: Vec<(usize, Link)> = crate::links::wikilinks(text)
        .into_iter()
        .filter(|l| l.span.start >= start && !l.target.is_empty())
        .map(|l| {
            let link = Link {
                target: l.target,
                kind: if l.embed { "embed" } else { "link" },
                wiki: true,
                heading: l.heading,
                block: l.block,
                alias: l.alias,
                line: l.line,
            };
            (l.span.start, link)
        })
        .collect();
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES;
    let (mut h1, mut in_h1) = (String::new(), false);
    for (ev, at) in Parser::new_ext(&text[start..], opts).into_offset_iter() {
        let at = start + at.start;
        let mut push = |link_type, dest: &str, kind| {
            if let Some(l) = address(link_type, dest, kind, lines.at(at)) {
                links.push((at, l));
            }
        };
        match ev {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => push(link_type, &dest_url, "link"),
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                ..
            }) => push(link_type, &dest_url, "embed"),
            Event::Start(Tag::Heading {
                level: HeadingLevel::H1,
                ..
            }) if h1.is_empty() => in_h1 = true,
            Event::Text(t) | Event::Code(t) if in_h1 => h1.push_str(&t),
            Event::End(TagEnd::Heading(_)) => in_h1 = false,
            _ => {}
        }
    }
    links.sort_by_key(|(at, _)| *at);
    let links = links.into_iter().map(|(_, l)| l).collect();
    (links, (!h1.trim().is_empty()).then(|| h1.trim().to_owned()))
}

/// A Markdown link or image to something in the workspace.
fn address(link_type: LinkType, dest: &str, kind: &'static str, line: usize) -> Option<Link> {
    if matches!(link_type, LinkType::WikiLink { .. })
        || dest.is_empty()
        || dest.starts_with('#')
        || dest.contains("://")
        || dest.starts_with("mailto:")
    {
        return None; // in-page anchors and outside URLs aren't workspace links
    }
    let (target, anchor) = dest.split_once('#').unwrap_or((dest, ""));
    let target = target.split('|').next().unwrap_or("").trim();
    (!target.is_empty()).then(|| Link {
        target: target.to_owned(),
        kind,
        wiki: false,
        heading: (!anchor.is_empty()).then(|| anchor.to_owned()),
        block: None,
        alias: None,
        line,
    })
}

/// A Markdown link's address in a text: the bytes of its path, without the `#heading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub target: String,
    pub span: std::ops::Range<usize>,
}

/// Where each Markdown link or image to something in the workspace has its address, so a move can
/// rewrite it and nothing else. A reference (`[a][b]`) has its address where `[b]:` is defined.
pub fn addresses(text: &str) -> Vec<Address> {
    let start = text.len() - split_frontmatter(text).1.len();
    let body = &text[start..];
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES;
    let parser = Parser::new_ext(body, opts);
    let mut found: Vec<Address> = Vec::new();
    let mut push = |link_type, dest: &str, range: std::ops::Range<usize>, mark: &str| {
        let Some(link) = address(link_type, dest, "link", 0) else {
            return;
        };
        // The address follows the last `](` (or the definition's `]:`) that has it after it, so
        // the same words in the link's own text aren't taken for it.
        let raw = &body[range.clone()];
        let at = raw.rmatch_indices(mark).find_map(|(i, _)| {
            let after = i + mark.len();
            let lead = raw[after..]
                .find(|c: char| !c.is_whitespace() && c != '<')
                .unwrap_or(0);
            raw[after + lead..]
                .starts_with(&link.target)
                .then_some(after + lead)
        });
        if let Some(at) = at {
            let from = start + range.start + at;
            found.push(Address {
                span: from..from + link.target.len(),
                target: link.target,
            });
        }
    };
    for (_, def) in parser.reference_definitions().iter() {
        push(LinkType::Reference, &def.dest, def.span.clone(), "]:");
    }
    for (ev, at) in parser.into_offset_iter() {
        if let Event::Start(
            Tag::Link {
                link_type,
                dest_url,
                ..
            }
            | Tag::Image {
                link_type,
                dest_url,
                ..
            },
        ) = ev
            && link_type == LinkType::Inline
        {
            push(link_type, &dest_url, at, "](");
        }
    }
    found.sort_by_key(|a| a.span.start);
    found
}

/// Typed edges declared in frontmatter (model v1 §5). Values may be lists, single strings,
/// comma-separated strings (D51 puts skill lists in `metadata` as text) or `[[wikilinks]]`.
fn field_edges(fm: &Value, node_type: Option<NodeType>) -> Vec<FieldEdge> {
    let mut out = Vec::new();
    let mut add = |kind: EdgeKind, origin: &str, v: Option<&Value>| {
        for target in targets(v) {
            out.push(FieldEdge {
                kind,
                target,
                origin: origin.to_owned(),
            });
        }
    };
    if node_type == Some(NodeType::Skill) {
        for (key, kind) in [
            ("hub", EdgeKind::Hub),
            ("prerequisites", EdgeKind::Prerequisite),
            ("related", EdgeKind::Related),
            ("uses", EdgeKind::Uses),
            ("governed_by", EdgeKind::GovernedBy),
            ("defers_to", EdgeKind::DefersTo),
        ] {
            let in_metadata = fm.get("metadata").and_then(|m| m.get(key));
            let names_skills = |v: &&Value| key != "hub" || !is_flag(v);
            add(kind, key, fm.get(key).filter(names_skills));
            add(
                kind,
                &format!("metadata.{key}"),
                in_metadata.filter(names_skills),
            );
        }
    } else {
        add(EdgeKind::Related, "related", fm.get("related"));
    }
    add(
        EdgeKind::Related,
        "related_skills",
        fm.get("related_skills"),
    );
    if let Some(Value::Object(rel)) = fm.get("relations") {
        for (key, v) in rel {
            if let Ok(kind) = key.parse::<EdgeKind>()
                && kind.strength() == sy_model::node::Strength::Typed
            {
                add(kind, &format!("relations.{key}"), Some(v));
            }
        }
    }
    for key in ["domain", "area", "project", "persona"] {
        add(EdgeKind::BelongsTo, key, fm.get(key));
    }
    out
}

/// `hub: "true"` says the skill is itself a hub; it doesn't name a parent skill. YAML `true` is
/// already no target, but `metadata` values are text, so the flag arrives as a string.
pub fn is_flag(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        let s = s.trim();
        s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("false")
    })
}

fn targets(v: Option<&Value>) -> Vec<String> {
    let clean = |s: &str| {
        let s = s.trim();
        let s = s
            .strip_prefix("[[")
            .and_then(|x| x.strip_suffix("]]"))
            .unwrap_or(s);
        s.split(['|', '#']).next().unwrap_or("").trim().to_owned()
    };
    match v {
        Some(Value::String(s)) => s.split(',').map(clean).filter(|t| !t.is_empty()).collect(),
        Some(Value::Array(a)) => a
            .iter()
            .flat_map(|x| match x {
                Value::String(s) => vec![clean(s)],
                // Unquoted [[x]] in YAML reads as a list inside a list (D74); keep the target anyway.
                Value::Array(inner) => inner
                    .iter()
                    .flat_map(|y| y.as_array().cloned().unwrap_or_else(|| vec![y.clone()]))
                    .filter_map(|y| y.as_str().map(clean))
                    .collect(),
                _ => vec![],
            })
            .filter(|t| !t.is_empty())
            .collect(),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_blocks() {
        assert_eq!(
            split_frontmatter("---\na: 1\n---\nbody"),
            (Some("a: 1\n"), "body")
        );
        assert_eq!(
            split_frontmatter("---\r\na: 1\r\n---\r\nbody"),
            (Some("a: 1\r\n"), "body")
        );
        assert_eq!(
            split_frontmatter("\u{feff}---\na: 1\n---\n"),
            (Some("a: 1\n"), "")
        );
        assert_eq!(split_frontmatter("no block"), (None, "no block"));
        assert_eq!(
            split_frontmatter("---\nnever closed\n"),
            (None, "---\nnever closed\n")
        );
        assert_eq!(split_frontmatter("---\n---\nbody"), (Some(""), "body"));
    }

    #[test]
    fn addresses_have_their_own_bytes() {
        let t = "---\na: 1\n---\n[a.md](a.md#x) ![i](<my pic.png>) [r][d] [out](https://x.y/a.md) `[c](c.md)`\n[t]( b.md \"b.md\")\n\n[d]: ../d.md\n";
        let found = addresses(t);
        assert_eq!(
            found.iter().map(|a| a.target.as_str()).collect::<Vec<_>>(),
            ["a.md", "my pic.png", "b.md", "../d.md"]
        );
        for a in &found {
            assert_eq!(&t[a.span.clone()], a.target);
        }
        assert_eq!(found[0].span.start, t.find("](a.md").unwrap() + 2);
    }

    #[test]
    fn invalid_yaml_is_an_issue_not_a_crash() {
        let p = parse(
            "06-context/memory/x.md",
            b"---\ndescription: a: b: c\n---\n# X\n",
            None,
        );
        assert!(
            matches!(p.frontmatter, Frontmatter::Invalid(_)),
            "{:?}",
            p.frontmatter
        );
        assert_eq!(p.title.as_deref(), Some("X"), "the body still parses");
    }

    #[test]
    fn identity_and_title() {
        let p = parse(
            "a.md",
            b"---\nid: n-7f3k9q2m\ntitle: Hello\n---\n# Other\n",
            None,
        );
        assert_eq!(
            (p.id.as_deref(), p.title.as_deref()),
            (Some("n-7f3k9q2m"), Some("Hello"))
        );
        let skill = parse(
            "03-skills/x/SKILL.md",
            b"---\nname: x\nmetadata:\n  id: n-v1jhd2e8\n---\n",
            Some(NodeType::Skill),
        );
        assert_eq!(
            skill.id.as_deref(),
            Some("n-v1jhd2e8"),
            "skills keep the id in metadata"
        );
        let json = parse(
            "brand/brand.json",
            br#"{"id": "n-v1jhd2e8", "title": "Brand"}"#,
            None,
        );
        assert_eq!(
            (json.id.as_deref(), json.title.as_deref()),
            (Some("n-v1jhd2e8"), Some("Brand"))
        );
    }

    #[test]
    fn body_links_and_embeds() {
        let body = "See [[note-a]], [[note-b#Part|shown]], ![[image.png]] and [spec](../spec.md#top).\n\
                    Outside: [site](https://example.com), [anchor](#here). `[[in code]]`\n";
        let p = parse("x.md", body.as_bytes(), None);
        let got: Vec<(&str, &str)> = p
            .links
            .iter()
            .map(|l| (l.target.as_str(), l.kind))
            .collect();
        assert_eq!(
            got,
            [
                ("note-a", "link"),
                ("note-b", "link"),
                ("image.png", "embed"),
                ("../spec.md", "link")
            ]
        );
    }

    #[test]
    fn skill_edges_from_lists_text_and_metadata() {
        let fm = "---\nname: x\nhub: lead-ui-designer\nprerequisites: [design-foundations, found-color]\nmetadata:\n  related: \"qa, a11y-visual\"\n  uses: computer-vision\n---\n";
        let p = parse("03-skills/x/SKILL.md", fm.as_bytes(), Some(NodeType::Skill));
        let got: Vec<(EdgeKind, &str)> = p
            .edges
            .iter()
            .map(|e| (e.kind, e.target.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                (EdgeKind::Hub, "lead-ui-designer"),
                (EdgeKind::Prerequisite, "design-foundations"),
                (EdgeKind::Prerequisite, "found-color"),
                (EdgeKind::Related, "qa"),
                (EdgeKind::Related, "a11y-visual"),
                (EdgeKind::Uses, "computer-vision"),
            ]
        );
    }

    #[test]
    fn a_hub_flag_is_not_a_parent_skill() {
        let hubs = |fm: &str| -> Vec<String> {
            parse("03-skills/x/SKILL.md", fm.as_bytes(), Some(NodeType::Skill))
                .edges
                .into_iter()
                .filter(|e| e.kind == EdgeKind::Hub)
                .map(|e| e.target)
                .collect()
        };
        for flag in ["\"true\"", "\"false\"", "\"True\"", "true"] {
            assert!(hubs(&format!("---\nname: x\nhub: {flag}\n---\n")).is_empty());
            assert!(hubs(&format!("---\nname: x\nmetadata:\n  hub: {flag}\n---\n")).is_empty());
        }
        assert_eq!(
            hubs("---\nname: x\nmetadata:\n  hub: \"lead-ui-designer\"\n---\n"),
            ["lead-ui-designer"]
        );
    }

    #[test]
    fn note_relations_and_belonging() {
        let fm = "---\nrelated:\n  - \"[[note-a]]\"\nrelations:\n  builds-on:\n    - \"[[note-b]]\"\n  refutes: \"[[old-note]]\"\n  not-a-relation: x\nproject: 26-example\n---\n";
        let p = parse(
            "08-knowledge/x.md",
            fm.as_bytes(),
            Some(NodeType::Knowledge),
        );
        let got: Vec<(EdgeKind, &str, &str)> = p
            .edges
            .iter()
            .map(|e| (e.kind, e.target.as_str(), e.origin.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                (EdgeKind::Related, "note-a", "related"),
                (EdgeKind::BuildsOn, "note-b", "relations.builds-on"),
                (EdgeKind::Refutes, "old-note", "relations.refutes"),
                (EdgeKind::BelongsTo, "26-example", "project"),
            ]
        );
    }

    #[test]
    fn unquoted_wikilink_lists_still_yield_targets() {
        let p = parse("n.md", b"---\nrelated: [[note-x]]\n---\n", None);
        assert_eq!(
            p.edges
                .iter()
                .map(|e| e.target.as_str())
                .collect::<Vec<_>>(),
            ["note-x"]
        );
    }

    #[test]
    fn binary_files() {
        let p = parse("img.png", &[0xff, 0xd8, 0xff, 0x00, 0x80], None);
        assert!(p.binary && p.text.is_none());
    }
}
