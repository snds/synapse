//! The layout map (model v1 §3.1): how one model fits many folder styles. Rules are globs matched
//! against workspace-relative paths, exclusions first, then the first matching rule wins.
//!
//! Matching follows Python 3.13's `PurePosixPath.full_match`, which the Stage 0 scripts used:
//! `**` as a whole segment matches zero or more segments, except a final `**`, which needs at
//! least one (`a/**` doesn't match `a`); `*`, `?` and `[...]` (with `!` to
//! negate) match within one segment; matching is case-sensitive.

use serde::Deserialize;

use crate::node::NodeType;

/// A layout map, such as `docs/model/dialects/snds-workspace.layout.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct Layout {
    pub name: String,
    #[serde(default)]
    pub default_persona: Option<String>,
    #[serde(rename = "layout")]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub exclude: Vec<Exclusion>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    #[serde(rename = "match")]
    pub pattern: String,
    #[serde(rename = "type")]
    pub node_type: NodeType,
    #[serde(default)]
    pub subtype: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Exclusion {
    #[serde(rename = "match")]
    pub pattern: String,
    pub reason: String,
}

/// What the layout says about one path. Unknown files are reported, never dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class<'a> {
    Typed {
        node_type: NodeType,
        subtype: Option<&'a str>,
    },
    Excluded {
        reason: &'a str,
    },
    Unknown,
}

impl Layout {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    /// Classifies a workspace-relative path that uses `/` separators.
    pub fn classify(&self, path: &str) -> Class<'_> {
        if let Some(x) = self.exclude.iter().find(|x| full_match(path, &x.pattern)) {
            return Class::Excluded { reason: &x.reason };
        }
        if let Some(c) = app_rules(path) {
            return c;
        }
        match self.rules.iter().find(|r| full_match(path, &r.pattern)) {
            Some(r) => Class::Typed {
                node_type: r.node_type,
                subtype: r.subtype.as_deref(),
            },
            None => Class::Unknown,
        }
    }
}

/// Where the app installs rules in a workspace. They are the same files in every layout, so no
/// layout has to name them, and a fix never edits them.
pub const APP_RULES: &str = ".sy/rules/";

/// An installed rule's type: a check is a tool, and the rest is data.
fn app_rules(path: &str) -> Option<Class<'static>> {
    path.starts_with(APP_RULES).then(|| Class::Typed {
        node_type: if path.ends_with(".py") || path.ends_with(".tool.json") {
            NodeType::Tool
        } else {
            NodeType::Data
        },
        subtype: None,
    })
}

/// True when the whole `path` matches `pattern`, segment by segment.
pub fn full_match(path: &str, pattern: &str) -> bool {
    let p: Vec<&str> = path.split('/').collect();
    let g: Vec<&str> = pattern.split('/').collect();
    segments(&p, &g)
}

fn segments(path: &[&str], pat: &[&str]) -> bool {
    match pat.split_first() {
        None => path.is_empty(),
        // A final ** needs at least one segment (a/** doesn't match a); elsewhere it may match none.
        Some((&"**", [])) => !path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| segments(&path[skip..], rest)),
        Some((seg, rest)) => {
            !path.is_empty()
                && segment(path[0].as_bytes(), seg.as_bytes())
                && segments(&path[1..], rest)
        }
    }
}

/// fnmatch within one segment: `*`, `?` and `[...]` (with `!` for "not"). A `**` inside a segment
/// acts like `*`, as it does in Python.
fn segment(s: &[u8], p: &[u8]) -> bool {
    match p.first() {
        None => s.is_empty(),
        Some(b'*') => (0..=s.len()).any(|i| segment(&s[i..], &p[1..])),
        Some(b'?') => !s.is_empty() && segment(&s[1..], &p[1..]),
        Some(b'[') => match class(p) {
            Some((matches, len)) => !s.is_empty() && matches(s[0]) && segment(&s[1..], &p[len..]),
            None => s.first() == Some(&b'[') && segment(&s[1..], &p[1..]), // an unclosed [ is literal
        },
        Some(c) => s.first() == Some(c) && segment(&s[1..], &p[1..]),
    }
}

/// Parses a `[...]` class at the start of `p`. Returns a matcher and the class's length.
fn class(p: &[u8]) -> Option<(impl Fn(u8) -> bool + '_, usize)> {
    let negate = p.get(1) == Some(&b'!');
    let start = if negate { 2 } else { 1 };
    // A ] right after [ or [! is part of the set, as in fnmatch.
    let end = p
        .iter()
        .skip(start + 1)
        .position(|&c| c == b']')
        .map(|i| i + start + 1)?;
    let set = &p[start..end];
    let matches = move |c: u8| {
        let mut i = 0;
        let mut hit = false;
        while i < set.len() {
            if i + 2 < set.len() && set[i + 1] == b'-' {
                hit |= set[i] <= c && c <= set[i + 2];
                i += 3;
            } else {
                hit |= set[i] == c;
                i += 1;
            }
        }
        hit != negate
    };
    Some((matches, end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(rel: &str) -> String {
        format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"))
    }

    fn snds() -> Layout {
        Layout::from_json(
            &std::fs::read_to_string(repo("docs/model/dialects/snds-workspace.layout.json"))
                .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn globs() {
        assert!(
            full_match(".gitignore", "**/.gitignore"),
            "** matches zero segments"
        );
        assert!(full_match("a/b/.gitignore", "**/.gitignore"));
        assert!(full_match("03-skills/x/SKILL.md", "03-skills/*/SKILL.md"));
        assert!(
            !full_match("03-skills/x/y/SKILL.md", "03-skills/*/SKILL.md"),
            "* stays in one segment"
        );
        assert!(full_match(
            "03-skills/x/y/SKILL.md",
            "03-skills/**/SKILL.md"
        ));
        assert!(full_match("notes/a1.md", "notes/a[0-9].md"));
        assert!(!full_match("notes/ab.md", "notes/a[0-9].md"));
        assert!(full_match("notes/ab.md", "notes/a[!0-9].md"));
        assert!(!full_match("README.MD", "README.md"), "case-sensitive");
        assert!(full_match(".obsidian/app.json", ".obsidian/**"));
        // Python 3.14's full_match, checked case by case:
        assert!(
            !full_match(".agents", ".agents/**"),
            "a final ** needs a segment"
        );
        assert!(full_match("a/b", "a/**/b"), "a middle ** may match none");
        assert!(
            full_match("a", "**") && !full_match("a", "a/**/**") && full_match("a/b", "a/**/**")
        );
        assert!(!full_match("x/a", "**/a/**") && full_match("a/q", "**/a/**"));
    }

    #[test]
    fn installed_rules_are_typed_in_every_layout() {
        for f in ["snds-workspace", "plain", "agents-md"] {
            let text =
                std::fs::read_to_string(repo(&format!("docs/model/dialects/{f}.layout.json")))
                    .unwrap();
            let l = Layout::from_json(&text).unwrap();
            for name in ["filing-rules.md", "filing-check.py", "installed.json"] {
                let got = l.classify(&format!(".sy/rules/filing/{name}"));
                assert!(matches!(got, Class::Typed { .. }), "{f}: {name}: {got:?}");
            }
        }
    }

    fn check_against(file: &str) -> usize {
        let layout = snds();
        let mut n = 0;
        for line in std::fs::read_to_string(file).unwrap().lines() {
            let v: serde_json::Value = serde_json::from_str(line).unwrap();
            let path = v["path"].as_str().unwrap();
            let got = layout.classify(path);
            let want = match v["class"].as_str().unwrap() {
                "excluded" => Class::Excluded {
                    reason: v["reason"].as_str().unwrap(),
                },
                "unknown" => Class::Unknown,
                _ => Class::Typed {
                    node_type: v["type"].as_str().unwrap().parse().unwrap(),
                    subtype: v["subtype"].as_str(),
                },
            };
            assert_eq!(got, want, "{path}");
            n += 1;
        }
        n
    }

    /// Committed sample paths, classified by scripts/layout-classify.py (the Stage 0 logic).
    #[test]
    fn matches_python_on_samples() {
        assert!(check_against(&repo("corpus/layout/snds-samples.jsonl")) > 300);
    }

    /// Every file in the local T1 snapshot. Runs only where the snapshot exists:
    /// SY_T1_LAYOUT=<path to t1-layout-expected.jsonl> cargo test -- --ignored
    #[test]
    #[ignore = "needs the local T1 snapshot"]
    fn matches_python_on_t1() {
        let file = std::env::var("SY_T1_LAYOUT").expect("set SY_T1_LAYOUT");
        assert_eq!(check_against(&file), 2161);
    }
}
