//! The name ledger (D37, D43), in the engine: the app's name is the first fact. Its one home is
//! `brand/brand.json`; this finds every other place the name, or a former name, appears,
//! classifies each appearance, and compares the result with `brand/name-ledger.json`. It is a port
//! of `scripts/name-ledger.py`, rule for rule (exit test E7).
//!
//! Classes:
//! - `slot`: inside `<!-- sy:fact <id>.name -->…<!-- /sy:fact -->`. Updated automatically.
//! - `mention`: the name in prose or user-facing text. A rename proposes an edit for review.
//! - `route`: a routing word (triggers, aliases). A rename adds the new word and keeps the old.
//! - `path`: other casings, in paths, repo and folder names. A rename is a manual step.
//! - `pinned`: history (decision-log rows, `## History`, sessions, archives, `sy:pinned`).
//! - identifiers: the name in a code identifier, a JSON key or a non-text JSON field. Always an
//!   error: identifiers use the neutral `sy` prefix (D37).
//!
//! Former names count as `former_mention`, `former_path` and `former_pinned`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const TEXT_KEYS: [&str; 13] = [
    "title",
    "label",
    "description",
    "notes",
    "note",
    "summary",
    "used_for",
    "why",
    "reason",
    "status",
    "watch",
    "what",
    "on_rename",
];
const ROUTE_KEYS: [&str; 3] = ["triggers", "aliases", "keywords"];
const PATH_KEYS: [&str; 8] = [
    "repo", "path", "url", "folder", "root", "file", "out", "value",
];
const CODE: [&str; 7] = [".py", ".js", ".ts", ".tsx", ".rs", ".sh", ".toml"];
const C_LIKE: [&str; 4] = [".js", ".ts", ".tsx", ".rs"];
/// Files the scan never reads.
pub const SKIP: [&str; 9] = [
    ".png", ".jpg", ".jpeg", ".gif", ".pdf", ".ico", ".woff", ".woff2", ".zip",
];

/// The name, and the names it had before.
#[derive(Debug, Clone)]
pub struct Terms {
    pub current: String,
    pub former: Vec<String>,
}

/// What one file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FileHits {
    pub kinds: BTreeMap<String, usize>,
    /// Slot texts that differ from the name.
    pub drift: Vec<String>,
    /// Identifiers that carry the name: always errors.
    pub identifiers: Vec<String>,
}

impl FileHits {
    fn add(&mut self, kind: &str) {
        *self.kinds.entry(kind.to_owned()).or_default() += 1;
    }
}

/// `brand/name-ledger.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    #[serde(default)]
    pub fact: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub pinned_paths: Vec<String>,
    #[serde(default)]
    pub files: Vec<LedgerFile>,
    #[serde(default)]
    pub unrelated: Vec<Unrelated>,
    #[serde(default)]
    pub external: Vec<External>,
}

/// A file whose matches are all another product with the same name. Listed by hand. Fields stay in
/// the file's order, so the ledger writes back byte for byte.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Unrelated {
    pub root: String,
    pub path: String,
    #[serde(default)]
    pub reason: String,
}

/// A place outside the scanned files that a rename must also change (a repo name, a folder).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct External {
    pub what: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub on_rename: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LedgerFile {
    pub root: String,
    pub path: String,
    pub kinds: BTreeMap<String, usize>,
}

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

/// `term_rx(term).finditer(text)`: case-insensitive, and not inside a longer word of ASCII
/// letters. Returns (start, end, the text as written).
fn find_term<'a>(term: &str, text: &'a str) -> Vec<(usize, usize, &'a str)> {
    let rx = Regex::new(&format!("(?i){}", regex::escape(term))).expect("valid pattern");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(m) = rx.find_at(text, from) {
        let before = text[..m.start()].chars().next_back();
        let after = text[m.end()..].chars().next();
        if before.is_some_and(is_letter) || after.is_some_and(is_letter) {
            from = m.start() + text[m.start()..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        out.push((m.start(), m.end(), m.as_str()));
        from = m.end();
    }
    out
}

/// `fnmatch.fnmatch` on POSIX: `*` and `?` match anything, `/` included; case-sensitive.
pub fn fnmatch(path: &str, pattern: &str) -> bool {
    let mut rx = String::from("^");
    for c in pattern.chars() {
        match c {
            '*' => rx.push_str(".*"),
            '?' => rx.push('.'),
            c => rx.push_str(&regex::escape(&c.to_string())),
        }
    }
    rx.push('$');
    Regex::new(&format!("(?s){rx}")).is_ok_and(|r| r.is_match(path))
}

/// `code_ranges(line)`: inline code spans in a Markdown line, as the regex
/// `` (`+)(?!`).*?(?<!`)\1(?!`) `` finds them, tried at every position. Markers inside are text.
fn code_ranges(line: &str) -> Vec<(usize, usize)> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < b.len() {
        if b[pos] != b'`' {
            pos += 1;
            continue;
        }
        let mut n = 0;
        while pos + n < b.len() && b[pos + n] == b'`' {
            n += 1;
        }
        // The closing run: exactly n backticks, not touching another backtick.
        let mut k = pos + n;
        let mut found = None;
        while k + n <= b.len() {
            if b[k..k + n].iter().all(|&c| c == b'`')
                && b[k - 1] != b'`'
                && (k + n == b.len() || b[k + n] != b'`')
            {
                found = Some(k + n);
                break;
            }
            k += 1;
        }
        match found {
            Some(end) => {
                out.push((pos, end));
                pos = end;
            }
            None => pos += 1,
        }
    }
    out
}

static DECISION_ROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\| D\d+ ").expect("valid pattern"));
static ROUTE_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\btriggers?\b\s*:").expect("valid pattern"));

/// `classify_md()`: line by line, with fences, `## History`, `sy:pinned` regions and decision rows.
pub fn classify_md(
    rel: &str,
    text: &str,
    terms: &Terms,
    fact: &str,
    pinned_file: bool,
) -> FileHits {
    let mut hits = FileHits::default();
    let slot_rx = Regex::new(&format!(
        r"<!-- sy:fact {}(?: [^>]*)? -->(.*?)<!-- /sy:fact -->",
        regex::escape(fact)
    ))
    .expect("valid pattern");
    let (mut in_history, mut in_pin, mut in_fence) = (false, false, false);
    let is_decisions = rel.ends_with("decisions.md");
    for line in sy_model::text::split_lines(text) {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            in_fence = !in_fence;
        }
        if line.starts_with("## ") && !in_fence {
            in_history = line.trim().to_lowercase().starts_with("## history");
        }
        if line.contains("<!-- sy:pinned -->") {
            in_pin = true;
        }
        let pinned =
            pinned_file || in_history || in_pin || (is_decisions && DECISION_ROW.is_match(line));
        let code = code_ranges(line);
        let slots: Vec<(usize, usize, &str)> = if in_fence {
            Vec::new()
        } else {
            slot_rx
                .captures_iter(line)
                .filter(|c| {
                    let start = c.get(0).map_or(0, |m| m.start());
                    !code.iter().any(|&(a, b)| a <= start && start < b)
                })
                .filter_map(|c| c.get(1).map(|g| (g.start(), g.end(), g.as_str())))
                .collect()
        };
        for &(_, _, val) in &slots {
            if val != terms.current {
                hits.drift.push(val.to_owned());
            }
        }
        let route_line = ROUTE_LINE.is_match(line);
        let words: Vec<(&str, &str)> = std::iter::once(("", terms.current.as_str()))
            .chain(terms.former.iter().map(|f| ("former_", f.as_str())))
            .collect();
        for (prefix, word) in words {
            for (start, _, written) in find_term(word, line) {
                if prefix.is_empty() && slots.iter().any(|&(s0, s1, _)| s0 <= start && start < s1) {
                    hits.add("slot");
                } else if pinned {
                    hits.add(&format!("{prefix}pinned"));
                } else if route_line && prefix.is_empty() {
                    hits.add("route");
                } else if written == word {
                    hits.add(&format!("{prefix}mention"));
                } else {
                    hits.add(&format!("{prefix}path"));
                }
            }
        }
        if line.contains("<!-- /sy:pinned -->") {
            in_pin = false;
        }
    }
    hits
}

/// `classify_json()`: keys and non-text fields carrying the name are identifiers.
pub fn classify_json(rel: &str, text: &str, terms: &Terms, brand_file: bool) -> FileHits {
    let Ok(data) = serde_json::from_str::<Value>(text) else {
        return classify_text(rel, text, terms);
    };
    let mut hits = FileHits::default();
    let words: Vec<(&str, &str)> = std::iter::once(("", terms.current.as_str()))
        .chain(terms.former.iter().map(|f| ("former_", f.as_str())))
        .collect();
    fn walk(
        node: &Value,
        key: Option<&str>,
        trail: &str,
        words: &[(&str, &str)],
        brand_file: bool,
        hits: &mut FileHits,
    ) {
        match node {
            Value::Object(map) => {
                for (k, v) in map {
                    for (_, w) in words {
                        if !find_term(w, k).is_empty() {
                            hits.identifiers.push(format!("{trail}{k} (key)"));
                        }
                    }
                    walk(v, Some(k), &format!("{trail}{k}."), words, brand_file, hits);
                }
            }
            Value::Array(items) => {
                for v in items {
                    walk(v, key, trail, words, brand_file, hits);
                }
            }
            Value::String(s) => {
                for (prefix, w) in words {
                    for (_, _, written) in find_term(w, s) {
                        if brand_file {
                            continue; // the home itself
                        }
                        let key = key.unwrap_or("");
                        if ROUTE_KEYS.contains(&key) && prefix.is_empty() {
                            hits.add("route");
                        } else if TEXT_KEYS.contains(&key) {
                            hits.add(&format!(
                                "{prefix}{}",
                                if written == *w { "mention" } else { "path" }
                            ));
                        } else if PATH_KEYS.contains(&key) {
                            hits.add(&format!("{prefix}path"));
                        } else {
                            let short: String = s.chars().take(60).collect();
                            hits.identifiers
                                .push(format!("{} = {short:?}", trail.trim_end_matches('.')));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    walk(&data, None, "", &words, brand_file, &mut hits);
    hits
}

/// `code_spans()`: string and comment ranges for a whole file. Strings may span lines; Rust treats
/// `'` as a char or lifetime, and raw strings are handled.
pub fn code_spans(text: &str, suffix: &str) -> Vec<(usize, usize)> {
    let c_like = C_LIKE.contains(&suffix);
    let line_comment = if c_like { "//" } else { "#" };
    let quotes: &[&str] = if suffix == ".rs" {
        &["\""]
    } else if c_like {
        &["\"", "'", "`"]
    } else {
        &["\"\"\"", "'''", "\"", "'"]
    };
    let n = text.len();
    let next_char = |i: usize| text[i..].chars().next().map_or(1, char::len_utf8);
    let mut spans = Vec::new();
    let mut i = 0;
    while i < n {
        let rest = &text[i..];
        let j;
        if rest.starts_with(line_comment) {
            j = text[i..].find('\n').map_or(n, |k| i + k);
        } else if c_like && rest.starts_with("/*") {
            j = text[i + 2..].find("*/").map_or(n, |k| i + 2 + k + 2);
        } else if suffix == ".rs"
            && let Some(hashes) = raw_string_start(rest)
            && (i == 0
                || !text[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_'))
        {
            let close = format!("\"{}", "#".repeat(hashes));
            let open_len = 2 + hashes;
            j = text[i + open_len..]
                .find(&close)
                .map_or(n, |k| i + open_len + k + close.len());
        } else if let Some(q) = quotes.iter().find(|q| rest.starts_with(**q)) {
            let mut k = i + q.len();
            loop {
                if k >= n {
                    break;
                }
                let c = text[k..].chars().next().unwrap_or('\0');
                if c == '\\' {
                    k += 1;
                    if k < n {
                        k += next_char(k);
                    }
                    continue;
                }
                if text[k..].starts_with(*q) {
                    k += q.len();
                    break;
                }
                if q.len() == 1 && suffix == ".py" && c == '\n' {
                    break; // a one-quote Python string ends at the line
                }
                k += c.len_utf8();
            }
            j = k.min(n);
        } else {
            i += next_char(i);
            continue;
        }
        spans.push((i, j));
        i = j;
    }
    spans
}

/// `r"`, `r#"`, `r##"`…: the number of hashes when a Rust raw string starts here.
fn raw_string_start(rest: &str) -> Option<usize> {
    let tail = rest.strip_prefix('r')?;
    let hashes = tail.chars().take_while(|&c| c == '#').count();
    tail[hashes..].starts_with('"').then_some(hashes)
}

/// `classify_code()`: comments, docstrings and strings may hold the name; bare code may not.
pub fn classify_code(rel: &str, text: &str, terms: &Terms) -> FileHits {
    let mut hits = FileHits::default();
    let suffix = suffix_of(rel);
    let spans = code_spans(text, &suffix);
    let lines = sy_model::text::split_lines(text);
    let words: Vec<(&str, &str)> = std::iter::once(("", terms.current.as_str()))
        .chain(terms.former.iter().map(|f| ("former_", f.as_str())))
        .collect();
    for (prefix, w) in words {
        for (start, _, written) in find_term(w, text) {
            if spans.iter().any(|&(a, b)| a <= start && start < b) {
                hits.add(&format!(
                    "{prefix}{}",
                    if written == w { "mention" } else { "path" }
                ));
            } else {
                let line_no = text[..start].matches('\n').count() + 1;
                let line = lines.get(line_no - 1).map_or("", |l| l.trim());
                hits.identifiers.push(format!(
                    "line {line_no}: {}",
                    line.chars().take(70).collect::<String>()
                ));
            }
        }
    }
    hits
}

/// `classify_text()`: a name in a `#` comment line is a mention; anything else is a path.
pub fn classify_text(_rel: &str, text: &str, terms: &Terms) -> FileHits {
    let mut hits = FileHits::default();
    for line in sy_model::text::split_lines(text) {
        let comment = line.trim_start().starts_with('#');
        let words: Vec<(&str, &str)> = std::iter::once(("", terms.current.as_str()))
            .chain(terms.former.iter().map(|f| ("former_", f.as_str())))
            .collect();
        for (prefix, w) in words {
            for (_, _, written) in find_term(w, line) {
                hits.add(&format!(
                    "{prefix}{}",
                    if comment && written == w {
                        "mention"
                    } else {
                        "path"
                    }
                ));
            }
        }
    }
    hits
}

/// Python's `Path(rel).suffix.lower()`.
fn suffix_of(rel: &str) -> String {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name[i..].to_lowercase(),
        _ => String::new(),
    }
}

/// `scan()`: every listed file that mentions a name, classified.
pub fn scan(
    root_name: &str,
    root: &Path,
    files: &[String],
    terms: &Terms,
    fact: &str,
    pinned_paths: &[String],
) -> BTreeMap<(String, String), FileHits> {
    let mut out = BTreeMap::new();
    for rel in files {
        if SKIP.contains(&suffix_of(rel).as_str())
            || (root_name == "repo" && rel == "brand/name-ledger.json")
        {
            continue;
        }
        let Ok(text) = sy_model::text::read_to_string_capped(root.join(rel)) else {
            continue;
        };
        let any = std::iter::once(&terms.current)
            .chain(&terms.former)
            .any(|t| !find_term(t, &text).is_empty());
        if !any {
            continue;
        }
        let pinned_file = pinned_paths.iter().any(|p| fnmatch(rel, p));
        let suffix = suffix_of(rel);
        let mut hits = if suffix == ".md" {
            classify_md(rel, &text, terms, fact, pinned_file)
        } else if suffix == ".json" {
            classify_json(
                rel,
                &text,
                terms,
                root_name == "repo" && rel == "brand/brand.json",
            )
        } else if CODE.contains(&suffix.as_str()) {
            classify_code(rel, &text, terms)
        } else {
            classify_text(rel, &text, terms)
        };
        if pinned_file {
            let mut pinned = BTreeMap::new();
            for (k, v) in &hits.kinds {
                *pinned
                    .entry(
                        if k.starts_with("former_") {
                            "former_pinned"
                        } else {
                            "pinned"
                        }
                        .to_owned(),
                    )
                    .or_default() += v;
            }
            hits.kinds = pinned;
            hits.identifiers.clear();
        }
        out.insert((root_name.to_owned(), rel.clone()), hits);
    }
    out
}

/// What `check()` reports.
#[derive(Debug, Default, Serialize)]
pub struct Verdict {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub info: Vec<String>,
    pub totals: BTreeMap<String, usize>,
    pub files: usize,
}

fn unrelated_keys(ledger: &Ledger) -> BTreeSet<(String, String)> {
    ledger
        .unrelated
        .iter()
        .map(|u| (u.root.clone(), u.path.clone()))
        .collect()
}

/// Python's `repr()` of a string: single quotes, unless the text holds one and no double quote.
pub fn py_str(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// Python's `repr()` of a `{str: int}` dict, in its (sorted) order.
pub fn py_counts(kinds: &BTreeMap<String, usize>) -> String {
    let items: Vec<String> = kinds
        .iter()
        .map(|(k, v)| format!("{}: {v}", py_str(k)))
        .collect();
    format!("{{{}}}", items.join(", "))
}

/// `check()`: the scan against the ledger.
pub fn check(
    results: &BTreeMap<(String, String), FileHits>,
    ledger: &Ledger,
    roots: &[&str],
    terms: &Terms,
) -> Verdict {
    let known: BTreeMap<(String, String), &LedgerFile> = ledger
        .files
        .iter()
        .map(|f| ((f.root.clone(), f.path.clone()), f))
        .collect();
    let unrelated = unrelated_keys(ledger);
    let mut v = Verdict {
        files: results.len(),
        ..Verdict::default()
    };
    for (key, r) in results {
        if unrelated.contains(key) {
            continue;
        }
        if !known.contains_key(key) && !ledger.pinned_paths.iter().any(|p| fnmatch(&key.1, p)) {
            v.errors.push(format!(
                "untracked: {}:{} {}",
                key.0,
                key.1,
                py_counts(&r.kinds)
            ));
        }
        for i in &r.identifiers {
            v.errors
                .push(format!("identifier: {}:{}: {i}", key.0, key.1));
        }
        for d in &r.drift {
            v.errors.push(format!(
                "slot drift: {}:{} has {}, brand says {} (run --apply-slots)",
                key.0,
                key.1,
                py_str(d),
                py_str(&terms.current)
            ));
        }
        if let Some(k) = known.get(key)
            && k.kinds != r.kinds
        {
            v.info.push(format!(
                "counts changed: {}:{} {} -> {}",
                key.0,
                key.1,
                py_counts(&k.kinds),
                py_counts(&r.kinds)
            ));
        }
    }
    for key in known.keys() {
        if roots.contains(&key.0.as_str()) && !results.contains_key(key) {
            v.warnings.push(format!(
                "stale entry (no appearances now): {}:{}",
                key.0, key.1
            ));
        }
    }
    for (key, r) in results {
        if !unrelated.contains(key) {
            for (k, n) in &r.kinds {
                *v.totals.entry(k.clone()).or_default() += n;
            }
        }
    }
    v
}

/// `write()`: the ledger's new file list. Files under a vault root are kept as they were when only
/// the repo was scanned.
pub fn rewrite(
    results: &BTreeMap<(String, String), FileHits>,
    ledger: &Ledger,
    vault_scanned: bool,
    today: &str,
) -> Ledger {
    let unrelated = unrelated_keys(ledger);
    let mut files: Vec<LedgerFile> = ledger
        .files
        .iter()
        .filter(|f| !vault_scanned && f.root == "vault")
        .cloned()
        .collect();
    for (k, r) in results {
        if !unrelated.contains(k) && !ledger.pinned_paths.iter().any(|p| fnmatch(&k.1, p)) {
            files.push(LedgerFile {
                root: k.0.clone(),
                path: k.1.clone(),
                kinds: r.kinds.clone(),
            });
        }
    }
    files.sort_by(|a, b| (&a.root, &a.path).cmp(&(&b.root, &b.path)));
    Ledger {
        fact: ledger.fact.clone(),
        updated: today.to_owned(),
        pinned_paths: ledger.pinned_paths.clone(),
        files,
        unrelated: ledger.unrelated.clone(),
        external: ledger.external.clone(),
    }
}

/// The ledger as `json.dumps(indent=1, ensure_ascii=False)` writes it, plus a newline.
pub fn ledger_json(ledger: &Ledger) -> String {
    let mut buf = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    ledger.serialize(&mut ser).expect("a ledger serializes");
    let mut s = String::from_utf8(buf).expect("JSON is UTF-8");
    s.push('\n');
    s
}

/// `rename()`: the impact review of renaming the app, as Markdown.
pub fn rename_review(
    results: &BTreeMap<(String, String), FileHits>,
    ledger: &Ledger,
    terms: &Terms,
    new: &str,
) -> String {
    let unrelated = unrelated_keys(ledger);
    let mut by: BTreeMap<&str, Vec<(String, usize)>> = BTreeMap::new();
    for (key, r) in results {
        if unrelated.contains(key) {
            continue;
        }
        for (k, v) in &r.kinds {
            by.entry(k.as_str())
                .or_default()
                .push((format!("{}:{}", key.0, key.1), *v));
        }
    }
    let old = &terms.current;
    let plan: [(&str, String); 8] = [
        ("slot", "Updated automatically".to_owned()),
        (
            "mention",
            format!("Proposed edit, reviewed file by file ({old} -> {new})"),
        ),
        (
            "route",
            format!(
                "Add '{}' as a routing word; keep '{}' as an alias",
                new.to_lowercase(),
                old.to_lowercase()
            ),
        ),
        (
            "path",
            "Manual step: rename the folder or repo first, then re-point these".to_owned(),
        ),
        ("pinned", "Unchanged: history".to_owned()),
        (
            "former_mention",
            "Unchanged unless reviewed (they name an older name)".to_owned(),
        ),
        ("former_path", "Unchanged unless reviewed".to_owned()),
        ("former_pinned", "Unchanged: history".to_owned()),
    ];
    let (o, n) = (py_str(old), py_str(new));
    let mut out = format!("# Impact review: rename {o} to {n}\n\n");
    out.push_str(&format!(
        "1. brand/brand.json: name -> {n}; add {o} to former_names with today's date and the decision id.\n"
    ));
    out.push_str("2. Identifiers: none to change (D37 keeps them neutral).\n\n");
    out.push_str("| Class | Appearances | Files | What happens |\n|---|---|---|---|\n");
    for (k, what) in &plan {
        let rows = by.get(k).map_or(&[][..], |v| v.as_slice());
        out.push_str(&format!(
            "| {k} | {} | {} | {what} |\n",
            rows.iter().map(|r| r.1).sum::<usize>(),
            rows.len()
        ));
    }
    for k in ["mention", "route", "path"] {
        if let Some(rows) = by.get(k) {
            let mut rows = rows.clone();
            rows.sort_by_key(|r| std::cmp::Reverse(r.1));
            out.push_str(&format!("\n## {k}\n\n"));
            for (f, v) in rows {
                out.push_str(&format!("- {f} ({v})\n"));
            }
        }
    }
    if !ledger.external.is_empty() {
        out.push_str("\n## Outside the scanned files\n\n");
        for e in &ledger.external {
            out.push_str(&format!(
                "- **{}** `{}`: {}\n",
                e.what, e.value, e.on_rename
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Python self-test's cases, with a made-up product so the code carries no real name.
    fn terms() -> Terms {
        Terms {
            current: "Quokka".into(),
            former: vec!["Wombat".into()],
        }
    }
    const FACT: &str = "n-v1jhd2e8.name";

    #[test]
    fn json_keys_and_fields() {
        let h = classify_json(
            "x.json",
            r#"{"quokka_uses": "a", "title": "Quokka", "repo": "~/Projects/quokka", "mode": "quokka"}"#,
            &terms(),
            false,
        );
        assert!(
            h.identifiers.iter().any(|x| x.contains("(key)")),
            "{:?}",
            h.identifiers
        );
        assert!(
            h.identifiers.iter().any(|x| x.contains("mode")),
            "{:?}",
            h.identifiers
        );
        assert_eq!(
            (h.kinds.get("mention"), h.kinds.get("path")),
            (Some(&1), Some(&1))
        );
    }

    #[test]
    fn code_strings_and_comments_hold_the_name() {
        let h = classify_code(
            "x.py",
            "quokka_mode = 1\nOUT = \"~/Projects/quokka\"  # Quokka output\n",
            &terms(),
        );
        assert_eq!(h.identifiers.len(), 1);
        assert_eq!(
            (h.kinds.get("path"), h.kinds.get("mention")),
            (Some(&1), Some(&1))
        );
        let rs = "let note = format!(\n    \"first line\\n\\\n     sealed by Quokka, open it in Quokka\\n\"\n);\nlet quokka_mode = 1; // Quokka comment\nfn f<'a>(x: &'a str) {}\nlet raw = r#\"a \"Quokka\" b\"#;\n";
        let h = classify_code("x.rs", rs, &terms());
        assert_eq!(
            h.kinds.get("mention"),
            Some(&4),
            "a string spanning lines, a comment, a raw string"
        );
        assert_eq!(h.identifiers.len(), 1);
        assert!(h.identifiers[0].contains("quokka_mode"));
    }

    #[test]
    fn markdown_slots_pins_and_kinds() {
        let md = "# <!-- sy:fact n-v1jhd2e8.name -->Quokkas<!-- /sy:fact -->\n| D37 | Quokka |\n## History\n- Quokka began\n## Next\nQuokka at `~/Projects/quokka`, was Wombat.\n";
        let h = classify_md("docs/plan/decisions.md", md, &terms(), FACT, false);
        assert_eq!(h.drift, ["Quokkas"]);
        assert_eq!(h.kinds.get("pinned"), Some(&2), "{:?}", h.kinds);
        assert_eq!(
            (
                h.kinds.get("mention"),
                h.kinds.get("path"),
                h.kinds.get("former_mention")
            ),
            (Some(&1), Some(&1), Some(&1))
        );
        let h = classify_md(
            "x.md",
            "Example: `<!-- sy:fact n-v1jhd2e8.name -->Old<!-- /sy:fact -->`\n",
            &terms(),
            FACT,
            false,
        );
        assert!(
            h.drift.is_empty() && !h.kinds.contains_key("slot"),
            "a slot shown inside code is text"
        );
        let h = classify_md(
            "x.md",
            "triggers: [quokka, Quokka]\n",
            &terms(),
            FACT,
            false,
        );
        assert_eq!(h.kinds.get("route"), Some(&2));
    }

    #[test]
    fn helpers_match_python() {
        assert_eq!(code_ranges("a `b` c ``d`` e"), [(2, 5), (8, 13)]);
        assert_eq!(
            code_ranges("x ``y` z"),
            [(3, 6)],
            "an unmatched run tries again one step in"
        );
        assert!(fnmatch("06-context/sessions/a.md", "06-context/sessions/*"));
        assert!(fnmatch("_archive/x/y.md", "_archive/*"));
        assert!(!fnmatch("x/_archive/y.md", "_archive/*"));
        assert_eq!(suffix_of("a/b.TS"), ".ts");
        assert_eq!(suffix_of(".gitignore"), "");
        assert_eq!(
            find_term("quokka", "Quokkas quokka2 a-Quokka_b").len(),
            2,
            "digits and _ don't join a word; letters do"
        );
    }
}
