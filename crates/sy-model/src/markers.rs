//! Markers (model v1 §7.1): HTML comments that tie text to facts. The prefix is the neutral `sy:`
//! (D55), so a rebrand never touches user files.
//!
//! ```text
//! view-open   = "<!-- sy:view " view-id *( " " key "=" value ) " -->"
//! view-close  = "<!-- /sy:view -->"
//! slot-open   = "<!-- sy:fact " node-id "." field *( " " key "=" value ) " -->"
//! slot-close  = "<!-- /sy:fact -->"
//! sealed-open = "<!-- sy:sealed " node-id "." field " -->"
//! sealed-close= "<!-- /sy:sealed -->"
//! pin-open    = "<!-- sy:pinned -->"
//! pin-close   = "<!-- /sy:pinned -->"
//! key         = "fmt" / "locale"
//! ```
//!
//! Markers inside fenced code or inline code are text, not markers. Markers never nest.
//!
//! A project's work list and asks carry single notes of their own (`sy:goal`, `sy:item`, `sy:ask`,
//! `sy:asks`; see `sy-session`). They tie no text to a fact, so the scan passes over them.

use std::sync::LazyLock;

use regex::Regex;

/// What a region is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// A generated block from a `views.json` definition.
    View { id: String },
    /// One fact's value, inline.
    Fact { node: String, field: String },
    /// A sealed fact: the text inside is a generic stand-in, never the value.
    Sealed { node: String, field: String },
    /// History that fact changes never touch.
    Pinned,
}

/// A marker pair and what's between them. Offsets are bytes into the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub kind: Kind,
    /// `fmt` and `locale`, as written.
    pub params: Vec<(String, String)>,
    /// The text between the markers.
    pub inner: (usize, usize),
    /// From the opening marker's start to the closing marker's end.
    pub whole: (usize, usize),
    /// The 1-based line of the opening marker.
    pub line: usize,
}

/// A marker that breaks the grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub line: usize,
    pub message: String,
}

/// The single notes a project's work list and asks carry (`sy-session`'s `work` and `asks`): not
/// regions, and not grammar problems.
/// `begin` and `end` hold a block the app keeps in an instructions file (the session rules, the
/// pointer to the filing rules); what writes each one checks it.
pub const NOTES: [&str; 6] = ["goal", "item", "ask", "asks", "begin", "end"];

/// The views the engine renders into a baton itself (`sy-session`'s next items and open asks), which
/// `views.json` doesn't define.
pub const ENGINE_VIEWS: [&str; 2] = ["next-items", "open-asks"];

static MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<!--\s*(/?)sy:([a-z]+)([^>]*?)\s*-->").expect("valid pattern"));
static FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z_][a-z0-9_]*(\.[a-z_][a-z0-9_]*)*$").expect("valid pattern")
});
static SLUG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").expect("valid pattern"));

/// Byte ranges of fenced code blocks and inline code spans: markers there are only examples.
fn code_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut offset = 0;
    let mut fence_start: Option<usize> = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
        match (fence, fence_start) {
            (true, None) => fence_start = Some(offset),
            (true, Some(s)) => {
                out.push((s, offset + line.len()));
                fence_start = None;
            }
            (false, None) => {
                // Inline code: a run of backticks to the next run of the same length.
                let b = line.as_bytes();
                let mut i = 0;
                while i < b.len() {
                    if b[i] != b'`' {
                        i += 1;
                        continue;
                    }
                    let mut n = 0;
                    while i + n < b.len() && b[i + n] == b'`' {
                        n += 1;
                    }
                    let close = "`".repeat(n);
                    let mut k = i + n;
                    let mut end = None;
                    while let Some(p) = line[k..].find(&close) {
                        let at = k + p;
                        let longer = b.get(at + n) == Some(&b'`');
                        if !longer {
                            end = Some(at + n);
                            break;
                        }
                        k = at + n;
                        while k < b.len() && b[k] == b'`' {
                            k += 1;
                        }
                    }
                    match end {
                        Some(e) => {
                            out.push((offset + i, offset + e));
                            i = e;
                        }
                        None => i += n,
                    }
                }
            }
            (false, Some(_)) => {}
        }
        offset += line.len();
    }
    if let Some(s) = fence_start {
        out.push((s, text.len()));
    }
    out
}

struct Open {
    kind: Kind,
    name: String,
    params: Vec<(String, String)>,
    start: usize,
    inner_start: usize,
    line: usize,
}

/// Every marker region in a Markdown text, and every grammar problem.
pub fn scan(text: &str) -> (Vec<Region>, Vec<Problem>) {
    let code = code_ranges(text);
    let line_of = |at: usize| text[..at].matches('\n').count() + 1;
    let mut regions = Vec::new();
    let mut problems = Vec::new();
    let mut open: Option<Open> = None;
    for m in MARKER.captures_iter(text) {
        let whole = m.get(0).expect("match");
        if code
            .iter()
            .any(|&(a, b)| a <= whole.start() && whole.start() < b)
        {
            continue;
        }
        let line = line_of(whole.start());
        let closing = &m[1] == "/";
        let name = m[2].to_owned();
        let rest = m[3].trim();
        let problem = |message: String| Problem { line, message };
        if !closing && NOTES.contains(&name.as_str()) {
            continue;
        }
        if !matches!(name.as_str(), "view" | "fact" | "sealed" | "pinned") {
            problems.push(problem(format!("Unknown marker sy:{name}.")));
            continue;
        }
        if closing {
            match open.take() {
                Some(o) if o.name == name => regions.push(Region {
                    kind: o.kind,
                    params: o.params,
                    inner: (o.inner_start, whole.start()),
                    whole: (o.start, whole.end()),
                    line: o.line,
                }),
                Some(o) => {
                    problems.push(problem(format!(
                        "/sy:{name} closes sy:{} (opened on line {}).",
                        o.name, o.line
                    )));
                }
                None => problems.push(problem(format!("/sy:{name} has no opening marker."))),
            }
            if !rest.is_empty() {
                problems.push(problem(format!("/sy:{name} takes nothing after its name.")));
            }
            continue;
        }
        if let Some(o) = &open {
            problems.push(problem(format!(
                "sy:{name} opens inside sy:{} (line {}); markers don't nest.",
                o.name, o.line
            )));
            continue;
        }
        let mut words = rest.split_whitespace();
        let target = words.next().unwrap_or("");
        let mut params = Vec::new();
        for w in words {
            match w.split_once('=') {
                Some((k, v))
                    if (k == "fmt" || k == "locale")
                        && !v.is_empty()
                        && name != "sealed"
                        && name != "pinned" =>
                {
                    params.push((k.to_owned(), v.to_owned()));
                }
                _ => problems.push(problem(format!(
                    "sy:{name}: `{w}` isn't fmt=… or locale=…."
                ))),
            }
        }
        let kind = match name.as_str() {
            "view" => {
                if !SLUG.is_match(target) {
                    problems.push(problem(format!(
                        "sy:view needs a view id (a slug), not `{target}`."
                    )));
                }
                Kind::View {
                    id: target.to_owned(),
                }
            }
            "fact" | "sealed" => {
                let (node, field) = target.split_once('.').unwrap_or((target, ""));
                if !crate::id::is_valid(node) || !FIELD.is_match(field) {
                    problems.push(problem(format!(
                        "sy:{name} needs <node-id>.<field>, not `{target}`."
                    )));
                }
                if name == "fact" {
                    Kind::Fact {
                        node: node.to_owned(),
                        field: field.to_owned(),
                    }
                } else {
                    Kind::Sealed {
                        node: node.to_owned(),
                        field: field.to_owned(),
                    }
                }
            }
            _ => {
                if !target.is_empty() {
                    problems.push(problem(
                        "sy:pinned takes nothing after its name.".to_owned(),
                    ));
                }
                Kind::Pinned
            }
        };
        open = Some(Open {
            kind,
            name,
            params,
            start: whole.start(),
            inner_start: whole.end(),
            line,
        });
    }
    if let Some(o) = open {
        problems.push(Problem {
            line: o.line,
            message: format!("sy:{} is never closed.", o.name),
        });
    }
    (regions, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_and_their_text() {
        let t = "The repo lives at <!-- sy:fact n-7f3k9q2m.repo -->~/Projects/x<!-- /sy:fact -->.\n\n<!-- sy:view projects-active fmt=short -->\n- one\n<!-- /sy:view -->\n";
        let (r, p) = scan(t);
        assert!(p.is_empty(), "{p:?}");
        assert_eq!(r.len(), 2);
        assert_eq!(
            r[0].kind,
            Kind::Fact {
                node: "n-7f3k9q2m".into(),
                field: "repo".into()
            }
        );
        assert_eq!(&t[r[0].inner.0..r[0].inner.1], "~/Projects/x");
        assert_eq!(
            r[1].kind,
            Kind::View {
                id: "projects-active".into()
            }
        );
        assert_eq!(r[1].params, [("fmt".to_owned(), "short".to_owned())]);
        assert_eq!(&t[r[1].inner.0..r[1].inner.1], "\n- one\n");
        assert_eq!(r[1].line, 3);
    }

    #[test]
    fn markers_in_code_are_examples() {
        let t = "Use `<!-- sy:fact n-7f3k9q2m.repo -->x<!-- /sy:fact -->` like this.\n```\n<!-- sy:view a -->\n```\n";
        let (r, p) = scan(t);
        assert!(r.is_empty() && p.is_empty(), "{r:?} {p:?}");
    }

    #[test]
    fn a_work_list_and_its_asks_are_not_problems() {
        let t = "## Goal: ship <!-- sy:goal id=g-ship -->\n- [ ] a <a name=\"i-a\"></a> <!-- sy:item id=i-a -->\n<!-- sy:asks decisions=\"checkout:d.md\" -->\n- [ ] q\n  <!-- sy:ask id=a-q kind=decide who=sean since=2026-11-01\n       options=\"one | two\" -->\n";
        let (r, p) = scan(t);
        assert!(r.is_empty() && p.is_empty(), "{r:?} {p:?}");
    }

    #[test]
    fn a_block_the_app_keeps_is_not_a_problem() {
        let t = "<!-- sy:begin contract sha256:0 (generated) -->\n- a\n<!-- sy:end contract -->\n";
        let (r, p) = scan(t);
        assert!(r.is_empty() && p.is_empty(), "{r:?} {p:?}");
    }

    #[test]
    fn grammar_problems() {
        let cases = [
            (
                "<!-- sy:fact n-7f3k9q2m.repo -->a<!-- sy:fact n-7f3k9q2m.x -->b<!-- /sy:fact -->",
                "don't nest",
            ),
            ("<!-- sy:view projects -->\n- a\n", "never closed"),
            ("<!-- /sy:fact -->", "no opening"),
            (
                "<!-- sy:fact repo -->x<!-- /sy:fact -->",
                "<node-id>.<field>",
            ),
            ("<!-- sy:view Projects -->x<!-- /sy:view -->", "view id"),
            (
                "<!-- sy:fact n-7f3k9q2m.repo color=red -->x<!-- /sy:fact -->",
                "fmt=… or locale=…",
            ),
            ("<!-- sy:view a -->x<!-- /sy:fact -->", "closes sy:view"),
            ("<!-- sy:widget -->", "Unknown marker"),
            ("<!-- /sy:item -->", "Unknown marker"),
        ];
        for (text, want) in cases {
            let (_, p) = scan(text);
            assert!(p.iter().any(|x| x.message.contains(want)), "{text}: {p:?}");
        }
    }
}
