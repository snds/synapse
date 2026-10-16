//! Text helpers that must behave exactly like the workspace's Python tools, so ported checks
//! and routing give the same answers.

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

/// The largest file the engine reads (security review, Stage 1 item 11). A larger file is still
/// indexed by path and hash, but its text isn't read, so one huge generated file can't exhaust
/// memory or bloat the index.
pub const READ_MAX: u64 = 16 * 1024 * 1024;

/// Reads a file, refusing one larger than [`READ_MAX`].
pub fn read_capped(path: impl AsRef<std::path::Path>) -> std::io::Result<Vec<u8>> {
    let path = path.as_ref();
    let len = std::fs::metadata(path)?.len();
    if len > READ_MAX {
        return Err(std::io::Error::other(format!(
            "{} is {} MB, over the {} MB the engine reads",
            path.display(),
            len >> 20,
            READ_MAX >> 20
        )));
    }
    std::fs::read(path)
}

/// Reads a UTF-8 file, refusing one larger than [`READ_MAX`].
pub fn read_to_string_capped(path: impl AsRef<std::path::Path>) -> std::io::Result<String> {
    String::from_utf8(read_capped(path)?)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_split_like_python() {
        assert_eq!(
            split_lines("a\nb\r\nc\rd\u{2028}e\n"),
            ["a", "b", "c", "d", "e"]
        );
        assert_eq!(split_lines("a\n\nb"), ["a", "", "b"]);
    }
}
