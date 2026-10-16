//! A file's bytes as text, and back, exactly (editor round-trip spike, rules 1, 3 and 4): strict
//! UTF-8, the byte-order mark kept, and the file's own line ending used for any line the writer
//! adds. Nothing is normalized.

/// How a text file is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encoding {
    /// Starts with a UTF-8 byte-order mark.
    pub bom: bool,
    /// The most common line ending; CRLF wins a tie. LF when the file has none.
    pub ending: &'static str,
}

const BOM: &[u8] = b"\xEF\xBB\xBF";

/// Decodes strictly. Invalid UTF-8 is refused, never repaired: such a file is read-only.
pub fn decode(bytes: &[u8]) -> Result<(String, Encoding), String> {
    let (bom, body) = match bytes.strip_prefix(BOM) {
        Some(rest) => (true, rest),
        None => (false, bytes),
    };
    let text = std::str::from_utf8(body)
        .map_err(|e| {
            format!(
                "not valid UTF-8 (at byte {}); the writer never changes such a file",
                e.valid_up_to()
            )
        })?
        .to_owned();
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    let cr = text.matches('\r').count() - crlf;
    let ending = if crlf == 0 && lf == 0 && cr == 0 {
        "\n"
    } else if crlf >= lf && crlf >= cr {
        "\r\n"
    } else if lf >= cr {
        "\n"
    } else {
        "\r"
    };
    Ok((text, Encoding { bom, ending }))
}

/// The bytes for `text` in this encoding.
pub fn encode(text: &str, enc: Encoding) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 3);
    if enc.bom {
        out.extend_from_slice(BOM);
    }
    out.extend_from_slice(text.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_endings() {
        for bytes in [
            &b"a\nb\n"[..],
            b"a\r\nb\r\n",
            b"a\rb\r",
            b"\xEF\xBB\xBFa\r\nb",
            b"mixed\r\n\nlines\r\n",
            b"",
        ] {
            let (t, e) = decode(bytes).unwrap();
            assert_eq!(encode(&t, e), bytes, "{bytes:?}");
        }
        assert_eq!(decode(b"a\r\nb\r\nc\n").unwrap().1.ending, "\r\n");
        assert_eq!(decode(b"a\r\nb\nc\n").unwrap().1.ending, "\n");
        assert_eq!(
            decode(b"a\r\nb\n").unwrap().1.ending,
            "\r\n",
            "CRLF wins a tie"
        );
        assert!(decode(b"bad \xFF byte").is_err());
    }
}
