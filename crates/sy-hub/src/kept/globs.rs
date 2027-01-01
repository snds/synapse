//! Path patterns: which files one names, and whether two can name the same one.

/// Whether two path patterns can name the same file: either matches the other, or one is a folder
/// prefix of the other.
pub fn overlaps(a: &str, b: &str) -> bool {
    glob(a, b) || glob(b, a) || under(a, b) || under(b, a)
}

fn under(pattern: &str, path: &str) -> bool {
    let dir = pattern.trim_end_matches("/**").trim_end_matches('/');
    !dir.contains('*') && path.starts_with(&format!("{dir}/"))
}

/// `*` matches within one folder, `**` across folders.
pub fn glob(pattern: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p {
            [] => s.is_empty(),
            [b'*', b'*', rest @ ..] => {
                let rest = rest.strip_prefix(b"/").unwrap_or(rest);
                (0..=s.len()).any(|i| go(rest, &s[i..]))
            }
            [b'*', rest @ ..] => (0..=s.len())
                .take_while(|i| !s[..*i].contains(&b'/'))
                .any(|i| go(rest, &s[i..])),
            [c, rest @ ..] => s.first() == Some(c) && go(rest, &s[1..]),
        }
    }
    go(pattern.as_bytes(), path.as_bytes())
}
