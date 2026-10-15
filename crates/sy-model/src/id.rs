//! Permanent node IDs (model v1 §2, D59): `n-` followed by 8 characters from the lowercase
//! Crockford base-32 alphabet, which leaves out `i`, `l`, `o` and `u`. Random, never built from a
//! name, and never changed by a rename or a move.

/// The 32 characters an ID may use after `n-`.
pub const ALPHABET: &str = "0123456789abcdefghjkmnpqrstvwxyz";

/// True when `s` is a well-formed node ID, such as `n-7f3k9q2m`.
pub fn is_valid(s: &str) -> bool {
    match s.strip_prefix("n-") {
        Some(rest) => rest.len() == 8 && rest.bytes().all(|b| ALPHABET.as_bytes().contains(&b)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_real_ids() {
        assert!(is_valid("n-7f3k9q2m")); // the model's example
        assert!(is_valid("n-v1jhd2e8")); // the brand file's fact
    }

    #[test]
    fn rejects_malformed_ids() {
        for bad in [
            "",
            "n-",
            "7f3k9q2m",
            "n-7f3k9q2",
            "n-7f3k9q2mm",
            "N-7f3k9q2m",
            "n-7F3K9Q2M",
        ] {
            assert!(!is_valid(bad), "{bad} should be invalid");
        }
    }

    #[test]
    fn rejects_the_four_left_out_letters() {
        for c in ['i', 'l', 'o', 'u'] {
            assert!(
                !is_valid(&format!("n-{c}7f3k9q2")),
                "{c} is not in the alphabet"
            );
        }
    }

    #[test]
    fn alphabet_has_32_distinct_characters() {
        let mut chars: Vec<char> = ALPHABET.chars().collect();
        chars.dedup();
        assert_eq!(chars.len(), 32);
    }
}
