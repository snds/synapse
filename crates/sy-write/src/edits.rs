//! Text edits that can't touch other bytes: each replaces exact byte ranges and keeps everything
//! else as it was. Slot and view updates (model §7) are built on them.

use sy_model::markers::{self, Kind};

/// Replaces byte ranges. Ranges must not overlap; they're applied from the end so offsets hold.
pub fn replace_ranges(text: &str, edits: &[(usize, usize, String)]) -> Result<String, String> {
    let mut sorted: Vec<&(usize, usize, String)> = edits.iter().collect();
    sorted.sort_by_key(|e| e.0);
    for w in sorted.windows(2) {
        if w[0].1 > w[1].0 {
            return Err(format!(
                "edits overlap at bytes {}..{} and {}..{}",
                w[0].0, w[0].1, w[1].0, w[1].1
            ));
        }
    }
    let mut out = text.to_owned();
    for (a, b, with) in sorted.iter().rev() {
        if *b > out.len() || !out.is_char_boundary(*a) || !out.is_char_boundary(*b) {
            return Err(format!("bytes {a}..{b} aren't a text range in this file"));
        }
        out.replace_range(*a..*b, with);
    }
    Ok(out)
}

fn pinned(regions: &[markers::Region]) -> Vec<(usize, usize)> {
    regions
        .iter()
        .filter(|r| r.kind == Kind::Pinned)
        .map(|r| r.whole)
        .collect()
}

/// Sets every slot of `<node>.<field>` to `value`, except in pinned regions (history never
/// changes). Returns the new text and how many slots changed.
pub fn set_slots(
    text: &str,
    node: &str,
    field: &str,
    value: &str,
) -> Result<(String, usize), String> {
    let (regions, _) = markers::scan(text);
    let pins = pinned(&regions);
    let edits: Vec<(usize, usize, String)> = regions
        .iter()
        .filter(|r| matches!(&r.kind, Kind::Fact { node: n, field: f } if n == node && f == field))
        .filter(|r| !pins.iter().any(|&(a, b)| a < r.whole.0 && r.whole.1 <= b))
        .filter(|r| &text[r.inner.0..r.inner.1] != value)
        .map(|r| (r.inner.0, r.inner.1, value.to_owned()))
        .collect();
    let n = edits.len();
    Ok((replace_ranges(text, &edits)?, n))
}

/// Replaces the body of every `<id>` view with `lines` (joined with the file's line ending),
/// leaving the markers on their own lines.
pub fn set_view(
    text: &str,
    id: &str,
    lines: &str,
    ending: &str,
) -> Result<(String, usize), String> {
    let (regions, _) = markers::scan(text);
    let pins = pinned(&regions);
    let body = if lines.is_empty() {
        ending.to_owned()
    } else {
        format!(
            "{ending}{}{ending}",
            lines.split('\n').collect::<Vec<_>>().join(ending)
        )
    };
    let edits: Vec<(usize, usize, String)> = regions
        .iter()
        .filter(|r| matches!(&r.kind, Kind::View { id: v } if v == id))
        .filter(|r| !pins.iter().any(|&(a, b)| a < r.whole.0 && r.whole.1 <= b))
        .filter(|r| text[r.inner.0..r.inner.1] != body)
        .map(|r| (r.inner.0, r.inner.1, body.clone()))
        .collect();
    let n = edits.len();
    Ok((replace_ranges(text, &edits)?, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_exact() {
        assert_eq!(
            replace_ranges("abcdef", &[(1, 2, "X".into()), (4, 4, "Y".into())]).unwrap(),
            "aXcdYef"
        );
        assert!(replace_ranges("abc", &[(0, 2, "".into()), (1, 3, "".into())]).is_err());
        assert!(
            replace_ranges("é", &[(1, 1, "x".into())]).is_err(),
            "never splits a character"
        );
    }

    #[test]
    fn slots_change_and_history_stays() {
        let t = "Name: <!-- sy:fact n-7f3k9q2m.name -->Old<!-- /sy:fact -->.\r\n<!-- sy:pinned -->Was <!-- sy:fact n-7f3k9q2m.name -->Older<!-- /sy:fact --><!-- /sy:pinned -->\r\n";
        let (out, n) = set_slots(t, "n-7f3k9q2m", "name", "New").unwrap();
        assert_eq!(n, 1);
        assert_eq!(out, t.replacen("-->Old<", "-->New<", 1));
        assert_eq!(
            set_slots(&out, "n-7f3k9q2m", "name", "New").unwrap().1,
            0,
            "already current"
        );
    }

    #[test]
    fn views_keep_their_markers_and_endings() {
        let t = "Intro\r\n<!-- sy:view projects -->\r\n- old\r\n<!-- /sy:view -->\r\nEnd\r\n";
        let (out, n) = set_view(t, "projects", "- a\n- b", "\r\n").unwrap();
        assert_eq!(n, 1);
        assert_eq!(
            out,
            "Intro\r\n<!-- sy:view projects -->\r\n- a\r\n- b\r\n<!-- /sy:view -->\r\nEnd\r\n"
        );
    }
}
