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
    let (links, h1) = body_links(body);
    let title = get("title")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or(h1);
    let edges = fm.map(|v| field_edges(v, node_type)).unwrap_or_default();
    Parsed {
        id,
        title,
        frontmatter,
        links,
        edges,
        text: searchable(body),
        binary: false,
    }
}

/// Wikilinks, relative Markdown links and embeds in a Markdown body, plus the first H1's text.
fn body_links(body: &str) -> (Vec<Link>, Option<String>) {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES;
    let mut links = Vec::new();
    let (mut h1, mut in_h1) = (String::new(), false);
    for ev in Parser::new_ext(body, opts) {
        match ev {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => push_link(&mut links, link_type, &dest_url, "link"),
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                ..
            }) => push_link(&mut links, link_type, &dest_url, "embed"),
            Event::Start(Tag::Heading {
                level: HeadingLevel::H1,
                ..
            }) if h1.is_empty() => in_h1 = true,
            Event::Text(t) | Event::Code(t) if in_h1 => h1.push_str(&t),
            Event::End(TagEnd::Heading(_)) => in_h1 = false,
            _ => {}
        }
    }
    (links, (!h1.trim().is_empty()).then(|| h1.trim().to_owned()))
}

fn push_link(links: &mut Vec<Link>, link_type: LinkType, dest: &str, kind: &'static str) {
    let wiki = matches!(link_type, LinkType::WikiLink { .. });
    if !wiki
        && (dest.is_empty()
            || dest.starts_with('#')
            || dest.contains("://")
            || dest.starts_with("mailto:"))
    {
        return; // in-page anchors and outside URLs aren't workspace links
    }
    let target = dest.split(['#', '|']).next().unwrap_or("").trim();
    if !target.is_empty() {
        links.push(Link {
            target: target.to_owned(),
            kind,
        });
    }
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
            add(kind, key, fm.get(key));
            add(
                kind,
                &format!("metadata.{key}"),
                fm.get("metadata").and_then(|m| m.get(key)),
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
