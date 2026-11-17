//! Frontmatter edits, line by line (D79): only the lines of the keys that change are rewritten, in
//! D74 form (the same in YAML 1.1 and 1.2 readers); every other byte stays, comments and key order
//! included. Reads use `serde-saphyr` elsewhere; writes never round-trip YAML.

/// A value to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FmValue {
    Text(String),
    /// A block list (`- item` lines), as D74 asks for.
    List(Vec<String>),
}

/// The frontmatter block: byte offsets of its first content line and of its closing `---` line.
fn block(text: &str) -> Option<(usize, usize)> {
    let first = text.find('\n')? + 1;
    if text[..first].trim_end_matches(['\r', '\n']) != "---" {
        return None;
    }
    let mut at = first;
    while at < text.len() {
        let end = text[at..].find('\n').map_or(text.len(), |i| at + i + 1);
        if text[at..end].trim_end_matches(['\r', '\n']) == "---" {
            return Some((first, at));
        }
        at = end;
    }
    None
}

/// True when `text` starts with a frontmatter block.
pub fn has_block(text: &str) -> bool {
    block(text).is_some()
}

/// Lines of `text[from..to]`, as (start, end) byte offsets including their line ending.
fn lines(text: &str, from: usize, to: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = from;
    while at < to {
        let end = text[at..to].find('\n').map_or(to, |i| at + i + 1);
        out.push((at, end));
        at = end;
    }
    out
}

/// The byte range of `key`'s lines: the `key:` line and the indented or list lines that follow it,
/// without trailing blank lines.
fn key_range(text: &str, key: &str) -> Option<(usize, usize)> {
    let (start, close) = block(text)?;
    let ls = lines(text, start, close);
    let prefix = format!("{key}:");
    let i = ls.iter().position(|&(a, b)| {
        let line = &text[a..b];
        line.starts_with(&prefix)
            && line[prefix.len()..]
                .chars()
                .next()
                .is_none_or(|c| c.is_whitespace())
    })?;
    let mut j = i + 1;
    while j < ls.len() {
        let line = &text[ls[j].0..ls[j].1];
        let continues = line.starts_with([' ', '\t'])
            || line.starts_with("- ")
            || line.trim().is_empty()
            || line.trim_end() == "-";
        if !continues {
            break;
        }
        j += 1;
    }
    while j > i + 1 && text[ls[j - 1].0..ls[j - 1].1].trim().is_empty() {
        j -= 1;
    }
    Some((ls[i].0, ls[j - 1].1))
}

/// A scalar in D74 form: plain when every YAML reader reads it as the same text, otherwise quoted.
pub fn scalar(s: &str) -> String {
    let lower = s.to_lowercase();
    let yaml11 = matches!(
        lower.as_str(),
        "y" | "n" | "yes" | "no" | "on" | "off" | "true" | "false" | "null" | "~"
    );
    let numberish = s.parse::<f64>().is_ok()
        || s.split(':').count() > 1
            && s.split(':')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        || s.starts_with('0') && s.len() > 1 && s.chars().all(|c| c.is_ascii_digit());
    let bare_date = s.len() == 10
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
        && s.chars().filter(|c| c.is_ascii_digit()).count() == 8;
    let special = s.is_empty()
        || s.starts_with([
            ' ', '\t', '[', ']', '{', '}', '>', '|', '*', '&', '!', '%', '@', '`', '\'', '"', '#',
            ',', '?', '-', ':',
        ])
        || s.ends_with([' ', '\t', ':'])
        || s.contains(": ")
        || s.contains(" #")
        || s.contains('\n')
        || s.contains("[[");
    if bare_date && !special {
        return s.to_owned(); // Obsidian's Date form stays plain (model §4.1)
    }
    if yaml11 || numberish || special {
        quote(s)
    } else {
        s.to_owned()
    }
}

/// A double-quoted scalar, read as the same text by every YAML reader.
pub fn quote(s: &str) -> String {
    let escaped = s
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\t', "\\t");
    format!("\"{escaped}\"")
}

fn render(key: &str, value: &FmValue, ending: &str) -> String {
    match value {
        FmValue::Text(s) => format!("{key}: {}{ending}", scalar(s)),
        FmValue::List(items) if items.is_empty() => format!("{key}: []{ending}"),
        FmValue::List(items) => {
            let mut out = format!("{key}:{ending}");
            for item in items {
                out.push_str(&format!("  - {}{ending}", scalar(item)));
            }
            out
        }
    }
}

/// Sets a top-level key: its lines are replaced, or a new line goes just before the closing
/// `---`. Errors when the text has no frontmatter block.
pub fn set(text: &str, key: &str, value: &FmValue, ending: &str) -> Result<String, String> {
    let (_, close) = block(text).ok_or("no frontmatter block")?;
    let line = render(key, value, ending);
    Ok(match key_range(text, key) {
        Some((a, b)) => format!("{}{}{}", &text[..a], line, &text[b..]),
        None => format!("{}{}{}", &text[..close], line, &text[close..]),
    })
}

/// Removes a top-level key and its lines. Unchanged when the key isn't there.
pub fn remove(text: &str, key: &str) -> String {
    match key_range(text, key) {
        Some((a, b)) => format!("{}{}", &text[..a], &text[b..]),
        None => text.to_owned(),
    }
}

/// Where a nested key is: its lines (none when it isn't set), the children's indent, and the end
/// of the parent mapping.
struct Child {
    lines: Option<(usize, usize)>,
    indent: String,
    end: usize,
}

/// The lines of `parent`'s child `key`, and the children's indent. None when `parent` isn't there.
fn child_range(text: &str, parent: &str, key: &str) -> Result<Option<Child>, String> {
    let Some((a, b)) = key_range(text, parent) else {
        return Ok(None);
    };
    let first_end = text[a..b].find('\n').map_or(b, |i| a + i + 1);
    let inline = text[a..first_end].trim_end()[parent.len() + 1..].trim();
    if !inline.is_empty() && !inline.starts_with('#') {
        return Err(format!(
            "`{parent}` is written on one line; edit it as text"
        ));
    }
    let ls = lines(text, first_end, b);
    let indent: String = ls
        .iter()
        .map(|&(x, y)| &text[x..y])
        .find(|l| !l.trim().is_empty())
        .map_or("  ".to_owned(), |l| {
            l.chars().take_while(|c| *c == ' ' || *c == '\t').collect()
        });
    let prefix = format!("{indent}{key}:");
    let Some(i) = ls.iter().position(|&(x, y)| {
        let line = &text[x..y];
        line.starts_with(&prefix)
            && line[prefix.len()..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace)
    }) else {
        return Ok(Some(Child {
            lines: None,
            indent,
            end: b,
        }));
    };
    // A child's own lines: deeper ones, and list items at the child's indent (`key:\n  - a`).
    let deeper = |l: &str| {
        !l.trim().is_empty()
            && (l.chars().take_while(|c| *c == ' ' || *c == '\t').count() > indent.len()
                || l.starts_with(&format!("{indent}- ")))
    };
    let mut j = i + 1;
    while j < ls.len() && deeper(&text[ls[j].0..ls[j].1]) {
        j += 1;
    }
    Ok(Some(Child {
        lines: Some((ls[i].0, ls[j - 1].1)),
        indent,
        end: b,
    }))
}

/// Sets `key` under the mapping `parent` (`metadata.tier`) to a text value: only that line
/// changes, a new key goes after the mapping's last line, and a missing mapping is added before
/// the closing `---`. Agent Skills metadata holds text only, so this writes scalars only.
pub fn set_in(
    text: &str,
    parent: &str,
    key: &str,
    value: &str,
    ending: &str,
) -> Result<String, String> {
    let (_, close) = block(text).ok_or("no frontmatter block")?;
    Ok(match child_range(text, parent, key)? {
        Some(Child {
            lines: Some((a, b)),
            indent,
            ..
        }) => {
            format!(
                "{}{indent}{key}: {}{ending}{}",
                &text[..a],
                scalar(value),
                &text[b..]
            )
        }
        Some(Child {
            lines: None,
            indent,
            end,
        }) => {
            // After the mapping's last line; give it an ending if it was the file's last line.
            let gap = if text[..end].ends_with('\n') {
                ""
            } else {
                ending
            };
            format!(
                "{}{gap}{indent}{key}: {}{ending}{}",
                &text[..end],
                scalar(value),
                &text[end..]
            )
        }
        None => format!(
            "{}{parent}:{ending}  {key}: {}{ending}{}",
            &text[..close],
            scalar(value),
            &text[close..]
        ),
    })
}

/// Sets `key` under the mapping `parent` (`relations.contradicts`) to a text or a block list: only
/// that key's lines change, a new key goes after the mapping's last line, and a missing mapping is
/// added before the closing `---`. List items sit two spaces deeper than the key (D74).
pub fn set_value_in(
    text: &str,
    parent: &str,
    key: &str,
    value: &FmValue,
    ending: &str,
) -> Result<String, String> {
    if let FmValue::Text(s) = value {
        return set_in(text, parent, key, s, ending);
    }
    let (_, close) = block(text).ok_or("no frontmatter block")?;
    let lines = |indent: &str| {
        render(key, value, ending)
            .split_inclusive(ending)
            .map(|l| format!("{indent}{l}"))
            .collect::<String>()
    };
    Ok(match child_range(text, parent, key)? {
        Some(Child {
            lines: Some((a, b)),
            indent,
            ..
        }) => format!("{}{}{}", &text[..a], lines(&indent), &text[b..]),
        Some(Child {
            lines: None,
            indent,
            end,
        }) => {
            let gap = if text[..end].ends_with('\n') {
                ""
            } else {
                ending
            };
            format!("{}{gap}{}{}", &text[..end], lines(&indent), &text[end..])
        }
        None => format!(
            "{}{parent}:{ending}{}{}",
            &text[..close],
            lines("  "),
            &text[close..]
        ),
    })
}

/// Removes `key` under `parent`, and `parent` too when nothing is left in it.
pub fn remove_in(text: &str, parent: &str, key: &str) -> Result<String, String> {
    let Some(Child {
        lines: Some((a, b)),
        ..
    }) = child_range(text, parent, key)?
    else {
        return Ok(text.to_owned());
    };
    let out = format!("{}{}", &text[..a], &text[b..]);
    let empty = key_range(&out, parent).is_some_and(|(x, y)| {
        let body = &out[x..y];
        body.lines().skip(1).all(|l| l.trim().is_empty())
    });
    Ok(if empty { remove(&out, parent) } else { out })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str =
        "---\n# kept comment\ntitle: Old\ntags:\n  - a\n  - b\n\nversion: \"1.0\"\n---\nBody\n";

    #[test]
    fn only_the_key_lines_change() {
        let out = set(NOTE, "title", &FmValue::Text("New: title".into()), "\n").unwrap();
        assert_eq!(out, NOTE.replace("title: Old\n", "title: \"New: title\"\n"));
        let out = set(
            NOTE,
            "tags",
            &FmValue::List(vec!["x".into(), "[[note]]".into()]),
            "\n",
        )
        .unwrap();
        assert_eq!(
            out,
            NOTE.replace("tags:\n  - a\n  - b\n", "tags:\n  - x\n  - \"[[note]]\"\n"),
            "the blank line after the list stays"
        );
        let out = set(NOTE, "status", &FmValue::Text("active".into()), "\n").unwrap();
        assert_eq!(
            out,
            NOTE.replace(
                "version: \"1.0\"\n---",
                "version: \"1.0\"\nstatus: active\n---"
            )
        );
        assert_eq!(
            remove(&out, "status"),
            NOTE,
            "set then remove is the original, byte for byte"
        );
    }

    #[test]
    fn crlf_and_missing_blocks() {
        let crlf = NOTE.replace('\n', "\r\n");
        let out = set(&crlf, "status", &FmValue::Text("on".into()), "\r\n").unwrap();
        assert!(out.contains("status: \"on\"\r\n---\r\n"), "{out:?}");
        assert_eq!(remove(&out, "status"), crlf);
        assert!(set("No frontmatter\n", "a", &FmValue::Text("b".into()), "\n").is_err());
    }

    #[test]
    fn nested_keys_change_one_line() {
        let skill = "---\nname: a\nmetadata:\n  id: s-a\n  tier: hub\n  # kept\n\nlicense: MIT\n---\nBody\n";
        let out = set_in(skill, "metadata", "tier", "spoke", "\n").unwrap();
        assert_eq!(out, skill.replace("tier: hub", "tier: spoke"));
        let out = set_in(skill, "metadata", "domain", "design", "\n").unwrap();
        assert_eq!(
            out,
            skill.replace("  # kept\n", "  # kept\n  domain: design\n")
        );
        assert_eq!(remove_in(&out, "metadata", "domain").unwrap(), skill);
        let bare = "---\nname: a\n---\n";
        let out = set_in(bare, "metadata", "tier", "hub", "\n").unwrap();
        assert_eq!(out, "---\nname: a\nmetadata:\n  tier: hub\n---\n");
        assert_eq!(
            remove_in(&out, "metadata", "tier").unwrap(),
            bare,
            "set then remove"
        );
        assert!(set_in("---\nmetadata: {a: b}\n---\n", "metadata", "a", "c", "\n").is_err());
        let crlf = skill.replace('\n', "\r\n");
        let out = set_in(&crlf, "metadata", "tier", "spoke", "\r\n").unwrap();
        assert_eq!(out, crlf.replace("tier: hub", "tier: spoke"));
    }

    #[test]
    fn nested_lists_change_only_their_lines() {
        let note = "---\ntitle: A\nrelations:\n  builds-on:\n    - \"[[b]]\"\n---\nBody\n";
        let list = FmValue::List(vec!["[[c]]".into(), "team:rules/x.md".into()]);
        let out = set_value_in(note, "relations", "contradicts", &list, "\n").unwrap();
        assert_eq!(
            out,
            note.replace(
                "    - \"[[b]]\"\n",
                "    - \"[[b]]\"\n  contradicts:\n    - \"[[c]]\"\n    - team:rules/x.md\n"
            )
        );
        // Setting it again replaces only its own lines, list items at the key's indent included.
        let one = FmValue::List(vec!["[[d]]".into()]);
        let again = set_value_in(&out, "relations", "contradicts", &one, "\n").unwrap();
        assert_eq!(
            again,
            note.replace(
                "    - \"[[b]]\"\n",
                "    - \"[[b]]\"\n  contradicts:\n    - \"[[d]]\"\n"
            )
        );
        let flat = "---\nrelations:\n  contradicts:\n  - \"[[c]]\"\n  refutes: \"[[o]]\"\n---\n";
        let out = set_value_in(flat, "relations", "contradicts", &one, "\n").unwrap();
        assert_eq!(
            out,
            "---\nrelations:\n  contradicts:\n    - \"[[d]]\"\n  refutes: \"[[o]]\"\n---\n"
        );
        let bare = "---\ntitle: A\n---\n";
        let out = set_value_in(bare, "relations", "contradicts", &one, "\n").unwrap();
        assert_eq!(
            out,
            "---\ntitle: A\nrelations:\n  contradicts:\n    - \"[[d]]\"\n---\n"
        );
        let crlf = bare.replace('\n', "\r\n");
        let out = set_value_in(&crlf, "relations", "contradicts", &one, "\r\n").unwrap();
        assert_eq!(
            out,
            "---\r\ntitle: A\r\nrelations:\r\n  contradicts:\r\n    - \"[[d]]\"\r\n---\r\n"
        );
    }

    #[test]
    fn d74_scalars() {
        for (input, want) in [
            ("plain words", "plain words"),
            ("yes", "\"yes\""),
            ("1.10", "\"1.10\""),
            ("0755", "\"0755\""),
            ("1:30", "\"1:30\""),
            ("2026-10-15", "2026-10-15"),
            ("[[note]]", "\"[[note]]\""),
            ("a: b", "\"a: b\""),
            ("say \"hi\"", "say \"hi\""),
            ("", "\"\""),
            ("- item", "\"- item\""),
        ] {
            assert_eq!(scalar(input), want, "{input}");
        }
    }
}
