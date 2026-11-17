//! JSON config files edited as text (moved here from `sy_access::surfaces` for L5.2, so the gateway's
//! MCP entries and the connectors' hook entries share one editor): a member or an array item is
//! added, replaced or taken out, and every other byte of the file stays as the app wrote it. Only
//! plain JSON is edited; a file with comments or trailing commas is refused, never guessed at.

use serde_json::Value;

/// One member of a JSON object: its key, where it starts (the key's quote) and where its value ends.
#[derive(Debug, Clone)]
pub struct Member {
    pub key: String,
    pub start: usize,
    pub value: (usize, usize),
}

pub fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// The end of the JSON value starting at `i` (strings, numbers, literals, nested containers).
pub fn value_end(b: &[u8], i: usize) -> Result<usize, String> {
    match b.get(i) {
        Some(b'"') => {
            let mut j = i + 1;
            while j < b.len() {
                match b[j] {
                    b'\\' => j += 2,
                    b'"' => return Ok(j + 1),
                    _ => j += 1,
                }
            }
            Err("a string never ends".into())
        }
        Some(b'{' | b'[') => {
            let mut depth = 0i32;
            let mut j = i;
            while j < b.len() {
                match b[j] {
                    b'"' => {
                        j = value_end(b, j)?;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Ok(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            Err("a bracket never closes".into())
        }
        Some(_) => {
            let mut j = i;
            while j < b.len() && !matches!(b[j], b',' | b'}' | b']') && !b[j].is_ascii_whitespace()
            {
                j += 1;
            }
            Ok(j)
        }
        None => Err("the file ends early".into()),
    }
}

/// The members of the object whose `{` is at `open`, and where its `}` is.
pub fn members(text: &str, open: usize) -> Result<(Vec<Member>, usize), String> {
    let b = text.as_bytes();
    let mut out = vec![];
    let mut i = skip_ws(b, open + 1);
    if b.get(i) == Some(&b'}') {
        return Ok((out, i));
    }
    loop {
        if b.get(i) != Some(&b'"') {
            return Err("an object key isn't a string".into());
        }
        let kend = value_end(b, i)?;
        let key: String = serde_json::from_str(&text[i..kend]).map_err(|e| e.to_string())?;
        let colon = skip_ws(b, kend);
        if b.get(colon) != Some(&b':') {
            return Err("a key has no colon".into());
        }
        let vstart = skip_ws(b, colon + 1);
        let vend = value_end(b, vstart)?;
        out.push(Member {
            key,
            start: i,
            value: (vstart, vend),
        });
        let next = skip_ws(b, vend);
        match b.get(next) {
            Some(b',') => i = skip_ws(b, next + 1),
            Some(b'}') => return Ok((out, next)),
            _ => return Err("a member isn't followed by a comma or the end".into()),
        }
    }
}

/// The indent of the line `pos` sits on.
pub fn indent_at(text: &str, pos: usize) -> String {
    let line = text[..pos].rfind('\n').map_or(0, |n| n + 1);
    text[line..pos]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

/// `v`, pretty-printed for a place `indent` deep.
pub fn pretty_at(v: &Value, indent: &str) -> String {
    let s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.lines()
        .enumerate()
        .map(|(n, l)| {
            if n == 0 {
                l.to_owned()
            } else {
                format!("{indent}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Sets member `key` of the object at `open` to `value`: replaced in place, or added at the end.
pub fn set_member(text: &str, open: usize, key: &str, value: &Value) -> Result<String, String> {
    let (ms, close) = members(text, open)?;
    if let Some(m) = ms.iter().find(|m| m.key == key) {
        let ind = indent_at(text, m.start);
        return Ok(format!(
            "{}{}{}",
            &text[..m.value.0],
            pretty_at(value, &ind),
            &text[m.value.1..]
        ));
    }
    let key_json = serde_json::to_string(key).unwrap_or_default();
    match ms.last() {
        Some(last) => {
            let ind = indent_at(text, last.start);
            Ok(format!(
                "{},\n{ind}{key_json}: {}{}",
                &text[..last.value.1],
                pretty_at(value, &ind),
                &text[last.value.1..]
            ))
        }
        None => {
            let outer = indent_at(text, open);
            let ind = format!("{outer}  ");
            Ok(format!(
                "{}{{\n{ind}{key_json}: {}\n{outer}}}{}",
                &text[..open],
                pretty_at(value, &ind),
                &text[close + 1..]
            ))
        }
    }
}

/// Takes member `key` out of the object at `open`, with its comma.
pub fn remove_member(text: &str, open: usize, key: &str) -> Result<String, String> {
    let (ms, close) = members(text, open)?;
    let Some(i) = ms.iter().position(|m| m.key == key) else {
        return Ok(text.to_owned());
    };
    let m = &ms[i];
    Ok(if let Some(next) = ms.get(i + 1) {
        format!("{}{}", &text[..m.start], &text[next.start..])
    } else if i > 0 {
        format!("{}{}", &text[..ms[i - 1].value.1], &text[m.value.1..])
    } else {
        format!("{}{{}}{}", &text[..open], &text[close + 1..])
    })
}

/// The top-level object's `{`, after checking the text is plain JSON.
pub fn top(text: &str) -> Result<usize, String> {
    serde_json::from_str::<Value>(text)
        .map_err(|e| format!("isn't plain JSON ({e}), so it's left alone"))?;
    let i = skip_ws(text.as_bytes(), 0);
    if text.as_bytes().get(i) == Some(&b'{') {
        Ok(i)
    } else {
        Err("isn't a JSON object".into())
    }
}

/// The items of the array whose `[` is at `open`, each as where it starts and ends, and where its
/// `]` is.
pub fn items(text: &str, open: usize) -> Result<(Vec<(usize, usize)>, usize), String> {
    let b = text.as_bytes();
    if b.get(open) != Some(&b'[') {
        return Err("isn't an array".into());
    }
    let mut out = vec![];
    let mut i = skip_ws(b, open + 1);
    if b.get(i) == Some(&b']') {
        return Ok((out, i));
    }
    loop {
        let end = value_end(b, i)?;
        out.push((i, end));
        let next = skip_ws(b, end);
        match b.get(next) {
            Some(b',') => i = skip_ws(b, next + 1),
            Some(b']') => return Ok((out, next)),
            _ => return Err("an item isn't followed by a comma or the end".into()),
        }
    }
}

/// Adds `value` as the last item of the array at `open`, indented like the items before it.
pub fn push_item(text: &str, open: usize, value: &Value) -> Result<String, String> {
    let (its, close) = items(text, open)?;
    match its.last() {
        Some(&(start, end)) => {
            let ind = indent_at(text, start);
            // Items one per line stay so; items on one line stay on one.
            let sep = if text[open..its[0].0].contains('\n') {
                format!(",\n{ind}")
            } else {
                ", ".to_owned()
            };
            Ok(format!(
                "{}{sep}{}{}",
                &text[..end],
                pretty_at(value, &ind),
                &text[end..]
            ))
        }
        None => {
            let outer = indent_at(text, open);
            let ind = format!("{outer}  ");
            Ok(format!(
                "{}[\n{ind}{}\n{outer}]{}",
                &text[..open],
                pretty_at(value, &ind),
                &text[close + 1..]
            ))
        }
    }
}

/// Takes item `n` out of the array at `open`, with its comma.
pub fn remove_item(text: &str, open: usize, n: usize) -> Result<String, String> {
    let (its, close) = items(text, open)?;
    let Some(&(start, end)) = its.get(n) else {
        return Ok(text.to_owned());
    };
    Ok(if let Some(&(next, _)) = its.get(n + 1) {
        format!("{}{}", &text[..start], &text[next..])
    } else if n > 0 {
        format!("{}{}", &text[..its[n - 1].1], &text[end..])
    } else {
        format!("{}[]{}", &text[..open], &text[close + 1..])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn items_are_added_and_taken_out_leaving_every_other_byte() {
        let text = "{\n  \"a\": [\n    1,\n    {\"b\": 2}\n  ],\n  \"z\": []\n}\n";
        let t = top(text).unwrap();
        let (ms, _) = members(text, t).unwrap();
        let a = ms[0].value.0;
        let added = push_item(text, a, &json!({"c": 3})).unwrap();
        assert_eq!(
            added,
            "{\n  \"a\": [\n    1,\n    {\"b\": 2},\n    {\n      \"c\": 3\n    }\n  ],\n  \"z\": []\n}\n"
        );
        let (its, _) = items(&added, a).unwrap();
        assert_eq!(its.len(), 3);
        assert_eq!(remove_item(&added, a, 2).unwrap(), text, "byte for byte");
        let z = members(text, t).unwrap().0[1].value.0;
        let one = push_item(text, z, &json!(1)).unwrap();
        assert!(one.ends_with("\"z\": [\n    1\n  ]\n}\n"), "{one}");
        assert_eq!(remove_item(&one, z, 0).unwrap(), text);
        assert!(items(text, t).is_err(), "an object isn't an array");
    }
}
