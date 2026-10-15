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

/// A new random ID. Each of the 8 characters takes 5 bits of one random byte; 256 is a multiple
/// of 32, so every character is equally likely. Randomness comes from the operating system.
pub fn generate() -> String {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the operating system's random source is available");
    let alphabet = ALPHABET.as_bytes();
    let mut id = String::with_capacity(10);
    id.push_str("n-");
    id.extend(bytes.iter().map(|b| alphabet[(b & 31) as usize] as char));
    id
}

/// A new ID that collides with none of `existing`. The writer checks the whole workspace before
/// saving (model v1 §2), and passes every ID it knows here.
pub fn generate_unique(existing: &std::collections::HashSet<String>) -> String {
    loop {
        let id = generate();
        if !existing.contains(&id) {
            return id;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn generated_ids_are_valid_and_distinct() {
        let ids: HashSet<String> = (0..10_000).map(|_| generate()).collect();
        assert!(ids.iter().all(|id| is_valid(id)));
        assert!(
            ids.len() > 9_990,
            "32^8 is about 10^12, so collisions in 10,000 should be near zero"
        );
    }

    #[test]
    fn unique_ids_avoid_existing_ones() {
        let existing: HashSet<String> = (0..1_000).map(|_| generate()).collect();
        for _ in 0..1_000 {
            assert!(!existing.contains(&generate_unique(&existing)));
        }
    }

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
