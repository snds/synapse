//! `frontmatter.portable` (D74): frontmatter that reads the same in YAML 1.1 and 1.2 readers.
//! A port of the frontmatter half of `scripts/standards-lint.py`, rule for rule, keeping only
//! the rules model §4.1 makes portability rules:
//! - values a YAML 1.1 reader retypes: `yes`/`no`/`on`/`off`, base-60 like `1:30`, octal like
//!   `0755`, and unquoted versions (`1.10` loads as 1.1)
//! - unquoted `[[wikilinks]]`, which YAML reads as a list inside a list
//! - tab indentation and duplicate top-level keys
//!
//! Left to other checks: bare dates (Obsidian's Date form, which model §4.1 keeps), inline lists
//! (valid in notes; `skills.spec` rejects them in skills) and date-times without an offset
//! (`values.standard-form`).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use sy_model::text::split_lines;

use crate::{Issue, Severity, Snapshot};

/// Folders `standards-lint.py` never reads.
const SKIP_DIRS: [&str; 6] = [
    ".git",
    "node_modules",
    ".obsidian",
    "_archive",
    ".venv",
    "__pycache__",
];

static B11: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(y|Y|yes|Yes|YES|n|N|no|No|NO|on|On|ON|off|Off|OFF)$").expect("valid pattern")
});
static SEXA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[-+]?\d+(:[0-5]?\d)+$").expect("valid pattern"));
static OCT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0\d+$").expect("valid pattern"));
static DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").expect("valid pattern"));
static DATETIME_NO_OFFSET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(:\d{2}(\.\d+)?)?$").expect("valid pattern")
});
static VERSIONISH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+\.\d+(\.\d+)?$").expect("valid pattern"));
static KV: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Za-z_][\w.-]*):(?:\s+(.*))?$").expect("valid pattern"));
static ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*-\s+(.*)$").expect("valid pattern"));
static NESTED_WIKILINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[\s*\[\[").expect("valid pattern"));

/// The rules this check reports, with the words Health uses for each.
const RULES: [(&str, &str); 7] = [
    (
        "yaml11-bool",
        "a yes/no/on/off value a YAML 1.1 reader turns into true or false",
    ),
    (
        "yaml11-base60",
        "a value like 1:30 a YAML 1.1 reader turns into a number",
    ),
    (
        "yaml11-octal",
        "a value like 0755 a YAML 1.1 reader turns into an octal number",
    ),
    (
        "unquoted-version",
        "an unquoted version (1.10 loads as the number 1.1)",
    ),
    (
        "unquoted-wikilink",
        "an unquoted [[wikilink]] (YAML reads it as a list inside a list)",
    ),
    ("tab-indent", "a line indented with a tab"),
    ("duplicate-key", "a top-level key written twice"),
];

/// `split_frontmatter()` in `standards-lint.py`: the text must start with `---\n`, and the
/// block ends at the next `\n---`.
pub fn split(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("---\n")?;
    let end = text.get(4..)?.find("\n---")?;
    Some(&rest[..end])
}

/// `scalar()`: the plain value, or none when it's quoted, a block or tagged (read the same
/// everywhere).
fn scalar(v: &str) -> Option<&str> {
    let v = v.split(" #").next().unwrap_or(v).trim();
    match v.chars().next() {
        None => None,
        Some(c) if "\"'|>&*!".contains(c) => None,
        Some(_) => Some(v),
    }
}

/// `check_frontmatter()`: how often each rule fires in one frontmatter block. Rules this check
/// doesn't report (bare dates, inline lists, date-times) are still classified, so a value is
/// counted under the same rule as in Python.
pub fn hits(fm: &str) -> BTreeMap<&'static str, usize> {
    let mut hits: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut keys: BTreeMap<String, usize> = BTreeMap::new();
    for line in split_lines(fm) {
        let indent = &line[..line.len() - line.trim_start().len()];
        if indent.contains('\t') {
            *hits.entry("tab-indent").or_default() += 1;
        }
        let (key, value) = match KV.captures(line) {
            Some(m) => {
                let key = m[1].to_owned();
                *keys.entry(key.clone()).or_default() += 1;
                (Some(key), m.get(2).map(|v| v.as_str()))
            }
            None => (
                None,
                ITEM.captures(line)
                    .map(|m| m.get(1).map_or("", |v| v.as_str())),
            ),
        };
        let Some(v) = value else { continue };
        if v.trim_start().starts_with("[[") || NESTED_WIKILINK.is_match(v.trim()) {
            *hits.entry("unquoted-wikilink").or_default() += 1;
            continue;
        }
        let Some(s) = scalar(v) else { continue };
        let rule = if s.starts_with('[') {
            "flow-list"
        } else if B11.is_match(s) {
            "yaml11-bool"
        } else if SEXA.is_match(s) {
            "yaml11-base60"
        } else if OCT.is_match(s) {
            "yaml11-octal"
        } else if DATE.is_match(s) {
            "bare-date"
        } else if DATETIME_NO_OFFSET.is_match(s) {
            "datetime-no-offset"
        } else if VERSIONISH.is_match(s)
            && key
                .as_deref()
                .is_some_and(|k| k.to_lowercase().contains("version"))
        {
            "unquoted-version"
        } else {
            continue;
        };
        *hits.entry(rule).or_default() += 1;
    }
    let dup = keys.values().filter(|&&c| c > 1).count();
    if dup > 0 {
        *hits.entry("duplicate-key").or_default() += dup;
    }
    hits
}

/// What quoting fixes in one frontmatter line: the byte range of a value a YAML 1.1 reader
/// retypes (yes/no/on/off, base 60, octal, an unquoted version) or of an unquoted `[[wikilink]]`.
/// None for everything else, including a list of wikilinks (`[ [[a]], [[b]] ]`), whose items each
/// need their own quotes, and the rules quoting can't fix (tabs, duplicate keys).
pub fn retyped_span(line: &str) -> Option<(usize, usize)> {
    let (key, v, at) = if let Some(m) = KV.captures(line) {
        let g = m.get(2)?;
        (Some(m[1].to_lowercase()), g.as_str(), g.start())
    } else {
        let g = ITEM.captures(line)?.get(1)?;
        (None, g.as_str(), g.start())
    };
    let body = v.split(" #").next().unwrap_or(v);
    let lead = body.len() - body.trim_start().len();
    let s = body.trim();
    let span = Some((at + lead, at + lead + s.len()));
    if NESTED_WIKILINK.is_match(v.trim()) {
        return None;
    }
    if v.trim_start().starts_with("[[") {
        return span;
    }
    if scalar(v).is_none() || s.starts_with('[') {
        return None;
    }
    let retyped = B11.is_match(s)
        || SEXA.is_match(s)
        || OCT.is_match(s)
        || VERSIONISH.is_match(s) && key.is_some_and(|k| k.contains("version"));
    retyped.then_some(span?)
}

fn skipped(path: &str) -> bool {
    // The app's own copy: a fix there would read as a hand edit.
    if path.starts_with(sy_model::layout::APP_RULES) {
        return true;
    }
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    parts.iter().any(|p| SKIP_DIRS.contains(p))
}

/// True when `check` reads this file (`standards-lint.py`'s folders).
pub fn reads(path: &str) -> bool {
    path.ends_with(".md") && !skipped(path)
}

pub(crate) fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    for f in snap
        .files
        .iter()
        .filter(|f| f.path.ends_with(".md") && !skipped(&f.path))
    {
        let Ok(bytes) = sy_model::text::read_capped(snap.root.join(&f.path)) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let Some(fm) = split(&text) else { continue };
        let found = hits(fm);
        let parts: Vec<String> = RULES
            .iter()
            .filter_map(|(rule, words)| {
                found.get(rule).map(|n| {
                    if *n == 1 {
                        (*words).to_owned()
                    } else {
                        format!("{words} ({n} times)")
                    }
                })
            })
            .collect();
        if parts.is_empty() {
            continue;
        }
        issues.push(Issue::one(
            "frontmatter.portable",
            Severity::Medium,
            "frontmatter",
            &f.path,
            format!(
                "Frontmatter that YAML readers read differently: {}.",
                parts.join("; ")
            ),
            "Quote the value, indent with spaces, or keep one copy of the key (model §4.1).",
            "mechanical",
        ));
    }
}

/// The rules `standards-lint.py` names, with the ones this check reports, for the parity test.
pub fn reported_rules() -> impl Iterator<Item = &'static str> {
    RULES.iter().map(|(r, _)| *r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_yaml_11_retypes() {
        let h = hits(
            "published: yes\ntime: 1:30\nmode: 0755\nversion: 1.10\nmin_version: 2.0.1\ntitle: 1.10\n",
        );
        assert_eq!(h.get("yaml11-bool"), Some(&1));
        assert_eq!(h.get("yaml11-base60"), Some(&1));
        assert_eq!(h.get("yaml11-octal"), Some(&1));
        assert_eq!(
            h.get("unquoted-version"),
            Some(&2),
            "only keys that say version"
        );
    }

    #[test]
    fn quoted_block_and_tagged_values_are_safe() {
        let h = hits("version: \"1.10\"\nflag: 'yes'\ntext: |\n  yes\nref: &a 1\n");
        assert!(h.is_empty(), "{h:?}");
    }

    #[test]
    fn wikilinks_tabs_and_duplicates() {
        let h = hits(
            "related:\n  - [[a]]\n  - \"[[b]]\"\nnext: [[c]]\nlist: [ [[d]] ]\n\tnested: x\ntitle: a\ntitle: b\n",
        );
        assert_eq!(h.get("unquoted-wikilink"), Some(&3));
        assert_eq!(h.get("tab-indent"), Some(&1));
        assert_eq!(h.get("duplicate-key"), Some(&1));
    }

    #[test]
    fn dates_and_lists_are_classified_but_not_reported() {
        let h = hits("created: 2026-10-14\nwhen: 2026-10-14T09:30\ntags: [a, b]\n");
        assert_eq!(h.get("bare-date"), Some(&1));
        assert_eq!(h.get("datetime-no-offset"), Some(&1));
        assert_eq!(h.get("flow-list"), Some(&1));
        assert!(reported_rules().all(|r| !h.contains_key(r)));
    }

    #[test]
    fn frontmatter_is_split_like_the_linter() {
        assert_eq!(split("---\na: 1\n---\nbody"), Some("a: 1"));
        assert_eq!(
            split("---\r\na: 1\r\n---\r\n"),
            None,
            "the linter needs a plain newline"
        );
        assert_eq!(split("no frontmatter"), None);
        assert!(
            skipped("_archive/old.md") && skipped("x/node_modules/y.md") && !skipped("_archive.md")
        );
    }
}
