//! JSON edits in place: the byte range of one value, found by a small scanner, so a fact whose
//! home is a JSON field (`brand.json`'s `name`) changes without reformatting the file. Writes
//! never round-trip JSON, as frontmatter writes never round-trip YAML (D79).

/// Skips whitespace from `i`.
fn ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    i
}

/// The end of the string that starts at `i` (just past its closing quote).
fn string_end(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            b'"' => return Some(j + 1),
            _ => j += 1,
        }
    }
    None
}

/// The end of the value that starts at `i`.
fn value_end(b: &[u8], i: usize) -> Option<usize> {
    match *b.get(i)? {
        b'"' => string_end(b, i),
        b'{' | b'[' => {
            let mut depth = 0usize;
            let mut j = i;
            while j < b.len() {
                match b[j] {
                    b'"' => {
                        j = string_end(b, j)?;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            None
        }
        _ => {
            let mut j = i;
            while j < b.len() && !matches!(b[j], b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r')
            {
                j += 1;
            }
            (j > i).then_some(j)
        }
    }
}

/// The byte range of the value at `path` (object keys, outermost first), quotes included.
pub fn value_span(text: &str, path: &[&str]) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let mut i = ws(b, 0);
    for (depth, key) in path.iter().enumerate() {
        if b.get(i) != Some(&b'{') {
            return None;
        }
        i = ws(b, i + 1);
        loop {
            if b.get(i) != Some(&b'"') {
                return None;
            }
            let key_end = string_end(b, i)?;
            let name: String = serde_json::from_str(&text[i..key_end]).ok()?;
            i = ws(b, key_end);
            if b.get(i) != Some(&b':') {
                return None;
            }
            let start = ws(b, i + 1);
            let end = value_end(b, start)?;
            if name == *key {
                if depth + 1 == path.len() {
                    return Some((start, end));
                }
                i = start;
                break;
            }
            i = ws(b, end);
            match b.get(i) {
                Some(b',') => i = ws(b, i + 1),
                _ => return None,
            }
        }
    }
    None
}

/// Sets the text value at `path`. Only a value that is already text is replaced; anything else
/// is an error, so a number or a list never silently becomes text.
pub fn set_string(text: &str, path: &[&str], value: &str) -> Result<String, String> {
    let (a, b) = value_span(text, path).ok_or_else(|| format!("no field {}", path.join(".")))?;
    if !text[a..b].starts_with('"') {
        return Err(format!(
            "{} isn't text here ({}); change it by hand",
            path.join("."),
            &text[a..b]
        ));
    }
    let quoted = serde_json::to_string(value).map_err(|e| e.to_string())?;
    crate::edits::replace_ranges(text, &[(a, b, quoted)])
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "{\n  \"id\": \"brand\",\n  \"tags\": [\"a\", {\"b\": \"}\"}],\n  \"nested\": { \"name\": \"Old \\\"one\\\"\" },\n  \"name\": \"Quokka\",\n  \"n\": 3\n}\n";

    #[test]
    fn finds_values_and_sets_only_their_bytes() {
        let (a, b) = value_span(DOC, &["name"]).unwrap();
        assert_eq!(&DOC[a..b], "\"Quokka\"");
        let (a, b) = value_span(DOC, &["nested", "name"]).unwrap();
        assert_eq!(&DOC[a..b], "\"Old \\\"one\\\"\"");
        assert_eq!(
            set_string(DOC, &["name"], "Wombat \"two\"").unwrap(),
            DOC.replace("\"Quokka\"", "\"Wombat \\\"two\\\"\"")
        );
        assert!(
            set_string(DOC, &["n"], "4")
                .unwrap_err()
                .contains("isn't text")
        );
        assert!(set_string(DOC, &["missing"], "x").is_err());
        assert!(
            set_string(DOC, &["tags", "b"], "x").is_err(),
            "lists aren't walked"
        );
    }
}
