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

/// A markdown text with a permanent ID added the way Create adds one: under a skill's `metadata`,
/// else first in its frontmatter, else in a new frontmatter block.
pub fn with_id(text: &str, id: &str) -> String {
    if let Some(rest) = text.strip_prefix("---\n") {
        if let Some(at) = rest.find("\nmetadata:\n") {
            let split = 4 + at + "\nmetadata:\n".len();
            return format!("{}  id: {id}\n{}", &text[..split], &text[split..]);
        }
        return format!("---\nid: {id}\n{rest}");
    }
    format!("---\nid: {id}\n---\n\n{text}")
}

/// The text before [`with_id`] added its ID line, and that ID: what an adopted copy's bytes were
/// before Create gave it a permanent ID (L2.5). None when the text has no such line. Each guess is
/// proved by adding the ID back, so only an exact undo of [`with_id`] counts.
pub fn without_id(text: &str) -> Option<(String, String)> {
    undo_with_id(text).into_iter().next()
}

/// Every text that [`with_id`] turns into `text`, with its ID; most likely first. There can be
/// two: an ID in a new block over a text with none looks like one added to an empty frontmatter.
pub fn undo_with_id(text: &str) -> Vec<(String, String)> {
    let take = |s: &str| -> Option<String> {
        let id = s.get(..10)?;
        (is_valid(id) && s[10..].starts_with('\n')).then(|| id.to_owned())
    };
    let mut guesses: Vec<(String, String)> = Vec::new();
    if let Some(rest) = text.strip_prefix("---\nid: ")
        && let Some(id) = take(rest)
    {
        let after = &rest[11..];
        // A new frontmatter block holding only the ID.
        if let Some(body) = after.strip_prefix("---\n\n") {
            guesses.push((body.to_owned(), id.clone()));
        }
        // The ID first in the frontmatter there was.
        guesses.push((format!("---\n{after}"), id));
    }
    // Under a skill's `metadata`.
    if let Some(rest) = text.strip_prefix("---\n")
        && let Some(at) = rest.find("\nmetadata:\n")
    {
        let split = 4 + at + "\nmetadata:\n".len();
        if let Some(line) = text[split..].strip_prefix("  id: ")
            && let Some(id) = take(line)
        {
            guesses.push((format!("{}{}", &text[..split], &line[11..]), id.to_owned()));
        }
    }
    guesses.retain(|(before, id)| with_id(before, id) == text);
    guesses
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn without_id_undoes_with_id_exactly() {
        let id = "n-7f3k9q2m";
        for text in [
            "# Plain\n\nNo frontmatter.\n",
            "---\nname: x\ndescription: y\n---\n\n# X\n",
            "---\nname: x\nmetadata:\n  tier: hub\n---\nBody\n",
            "---\n---\n\nEmpty frontmatter\n",
            "",
        ] {
            let added = with_id(text, id);
            let (before, found) = without_id(&added).expect("finds the ID it added");
            assert_eq!(found, id);
            assert_eq!(with_id(&before, id), added, "{text:?}");
        }
        // Text without an added ID line has nothing to undo.
        assert_eq!(without_id("---\nname: x\n---\n"), None);
        assert_eq!(without_id("---\nid: not-an-id\n---\n"), None);
        assert_eq!(without_id("# no frontmatter\n"), None);
    }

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
