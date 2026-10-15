//! The matching rules of the workspace's routers, rule for rule. Each function names the Python
//! it mirrors (`09-tools/prompt_route.py` at the T1 snapshot), because routing answers must stay
//! identical (exit test E2).

use serde_json::Value;

/// Python's `\w` for text: a letter, digit or number, or `_`. Rust's alphanumeric test also
/// counts a few combining marks as letters (Unicode's Other_Alphabetic); Python doesn't. That
/// only matters for a mark right at a match's edge, which no oracle request has.
pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `term.lower().strip()`: how both routers compare a trigger with a request.
pub fn normalize(term: &str) -> String {
    term.to_lowercase().trim().to_owned()
}

fn bounded(text: &str, start: usize, end: usize) -> bool {
    !text[..start].chars().next_back().is_some_and(is_word)
        && !text[end..].chars().next().is_some_and(is_word)
}

/// `re.finditer(r"(?<!\w)" + re.escape(t) + r"(?!\w)", text)`: the term as a whole word, left
/// to right, without overlaps. Offsets are bytes; they're only compared with each other.
pub fn spans(term: &str, text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if term.is_empty() {
        return out;
    }
    let mut from = 0;
    while let Some(i) = text[from..].find(term) {
        let start = from + i;
        let end = start + term.len();
        if bounded(text, start, end) {
            out.push((start, end));
            from = end;
        } else {
            from = start + text[start..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// `term_matches(term, prompt)`: a normalized term appears in the lowercased request as a whole
/// word. One-character terms never match: `a` and `i` fire inside ordinary English.
pub fn term_matches(term: &str, lowered: &str) -> bool {
    term.chars().count() >= 2 && !spans(term, lowered).is_empty()
}

/// `len(re.findall(r"[A-Za-z0-9]{4,}", text))`: the hint router answers only requests with at
/// least two such words.
pub fn long_words(text: &str) -> usize {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 4)
        .count()
}

/// `len(text.split())`: words separated by whitespace.
pub fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Python's `str(value)` for a JSON value, as the routers apply it to triggers and names.
pub fn python_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        other => other.to_string(),
    }
}

/// `for x in (value or [])`: a list gives its items, a string its characters, an object its
/// keys, and anything empty or false nothing.
pub fn python_iter(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(items)) => items.iter().map(python_str).collect(),
        Some(Value::String(s)) => s.chars().map(String::from).collect(),
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

/// `_trigger_terms(raw)`: registry triggers must be a list. A string means a YAML parser
/// collapsed a wrapped list, and iterating it would match every letter.
pub fn trigger_terms(raw: Option<&Value>) -> Vec<String> {
    match raw {
        Some(Value::Array(items)) => items
            .iter()
            .map(python_str)
            .filter(|t| !t.trim().is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// `str.splitlines()`: every line boundary Python knows, not only `\n`.
pub fn split_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let boundary = matches!(
            c,
            '\n' | '\r'
                | '\u{0b}'
                | '\u{0c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if !boundary {
            continue;
        }
        out.push(&text[start..i]);
        let mut next = i + c.len_utf8();
        if c == '\r' && chars.peek().is_some_and(|&(_, n)| n == '\n') {
            chars.next();
            next += 1;
        }
        start = next;
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn whole_words_only() {
        assert!(term_matches("audit", "run an audit now"));
        assert!(term_matches("audit", "audit."));
        assert!(!term_matches("audit", "auditing"));
        assert!(!term_matches("audit", "pre_audit"));
        assert!(term_matches("dark-mode", "a dark-mode palette"));
        assert!(term_matches("c++", "write c++ code"));
        assert!(
            !term_matches("a", "a cat"),
            "one-character terms never match"
        );
    }

    #[test]
    fn a_failed_spot_doesnt_hide_a_later_match() {
        // "aa" fails at 0 (a letter follows) and at 1 (a letter precedes), then matches
        // after the space.
        assert_eq!(spans("aa", "aaa aa"), [(4, 6)]);
        assert_eq!(spans("ab", "xab ab ab"), [(4, 6), (7, 9)]);
    }

    #[test]
    fn unicode_words_count_as_words() {
        assert!(!term_matches("caf", "café"));
        assert!(term_matches("café", "un café noir"));
        assert_eq!(normalize("  Zero Vector "), "zero vector");
    }

    #[test]
    fn the_two_long_words_rule_is_ascii() {
        assert_eq!(long_words("audit"), 1);
        assert_eq!(long_words("audit this screen"), 3);
        assert_eq!(
            long_words("dark-mode palette"),
            3,
            "the hyphen splits dark and mode"
        );
        assert_eq!(long_words("ab cd ef"), 0);
        assert_eq!(long_words("naïve résumé"), 0, "only ASCII runs count");
    }

    #[test]
    fn python_conversions() {
        assert_eq!(python_str(&json!(null)), "None");
        assert_eq!(python_str(&json!(true)), "True");
        assert_eq!(python_str(&json!(3)), "3");
        assert_eq!(trigger_terms(Some(&json!("a, b"))), Vec::<String>::new());
        assert_eq!(trigger_terms(Some(&json!(["x", " ", "y"]))), ["x", "y"]);
        assert_eq!(python_iter(Some(&json!("ab"))), ["a", "b"]);
        assert_eq!(python_iter(Some(&json!(null))), Vec::<String>::new());
    }

    #[test]
    fn lines_split_like_python() {
        assert_eq!(
            split_lines("a\nb\r\nc\rd\u{2028}e\n"),
            ["a", "b", "c", "d", "e"]
        );
        assert_eq!(split_lines("a\n\nb"), ["a", "", "b"]);
    }
}
