//! Three-way merge (Stage 2 item 9): when a file changed on disk while it was open in the editor,
//! the edits on both sides are merged line by line from the text both started from.
//!
//! - **Lines keep their own endings,** so merged text is byte-exact on every side that agrees.
//! - **A region only one side changed** takes that side. A region both changed the same way takes
//!   it once. A region both changed differently is a conflict, left for the person to choose.

use serde::Serialize;

/// One stretch of the merge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Chunk {
    /// Settled: the same on both sides, or changed on one side only.
    Same { text: String },
    /// Changed differently on both sides.
    Conflict {
        base: String,
        mine: String,
        theirs: String,
    },
}

/// A merge: its chunks, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Merged {
    pub chunks: Vec<Chunk>,
}

impl Merged {
    /// The merged text, when nothing conflicts.
    pub fn clean(&self) -> Option<String> {
        self.chunks
            .iter()
            .map(|c| match c {
                Chunk::Same { text } => Some(text.as_str()),
                Chunk::Conflict { .. } => None,
            })
            .collect()
    }

    pub fn conflicts(&self) -> usize {
        self.chunks
            .iter()
            .filter(|c| matches!(c, Chunk::Conflict { .. }))
            .count()
    }
}

/// Lines with their endings: after `\r\n`, `\n` or a lone `\r`.
fn lines(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let end = match bytes[i] {
            b'\n' => Some(i + 1),
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => Some(i + 2),
            b'\r' => Some(i + 1),
            _ => None,
        };
        match end {
            Some(e) => {
                out.push(&text[start..e]);
                start = e;
                i = e;
            }
            None => i += 1,
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// For each base line, the line it matches on the other side, if any.
fn matches(base: &[&str], other: &[&str]) -> Vec<Option<usize>> {
    let mut map = vec![None; base.len()];
    let ops = similar::capture_diff_slices(similar::Algorithm::Myers, base, other);
    for op in ops {
        if let similar::DiffOp::Equal {
            old_index,
            new_index,
            len,
        } = op
        {
            for k in 0..len {
                map[old_index + k] = Some(new_index + k);
            }
        }
    }
    map
}

/// Merges `mine` and `theirs`, both edited from `base`.
pub fn merge(base: &str, mine: &str, theirs: &str) -> Merged {
    let (b, m, t) = (lines(base), lines(mine), lines(theirs));
    let (in_mine, in_theirs) = (matches(&b, &m), matches(&b, &t));
    let mut chunks: Vec<Chunk> = Vec::new();
    let push_same = |chunks: &mut Vec<Chunk>, s: String| {
        if s.is_empty() {
            return;
        }
        if let Some(Chunk::Same { text }) = chunks.last_mut() {
            text.push_str(&s);
        } else {
            chunks.push(Chunk::Same { text: s });
        }
    };
    let (mut bi, mut mi, mut ti) = (0, 0, 0);
    while bi < b.len() || mi < m.len() || ti < t.len() {
        if bi < b.len() && in_mine[bi] == Some(mi) && in_theirs[bi] == Some(ti) {
            push_same(&mut chunks, b[bi].to_owned());
            (bi, mi, ti) = (bi + 1, mi + 1, ti + 1);
            continue;
        }
        // The next base line both sides still have, at or after these positions.
        let next = (bi..b.len()).find(|&k| {
            in_mine[k].is_some_and(|x| x >= mi) && in_theirs[k].is_some_and(|x| x >= ti)
        });
        let (b2, m2, t2) = match next {
            Some(k) => (
                k,
                in_mine[k].unwrap_or(m.len()),
                in_theirs[k].unwrap_or(t.len()),
            ),
            None => (b.len(), m.len(), t.len()),
        };
        let (bc, mc, tc) = (b[bi..b2].concat(), m[mi..m2].concat(), t[ti..t2].concat());
        if mc == bc {
            push_same(&mut chunks, tc);
        } else if tc == bc || mc == tc {
            push_same(&mut chunks, mc);
        } else {
            chunks.push(Chunk::Conflict {
                base: bc,
                mine: mc,
                theirs: tc,
            });
        }
        (bi, mi, ti) = (b2, m2, t2);
    }
    Merged { chunks }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_their_endings() {
        assert_eq!(lines("a\r\nb\nc\rd"), ["a\r\n", "b\n", "c\r", "d"]);
        assert!(lines("").is_empty());
    }

    #[test]
    fn separate_edits_merge_cleanly() {
        let base = "one\ntwo\nthree\nfour\n";
        let mine = "ONE\ntwo\nthree\nfour\n";
        let theirs = "one\ntwo\nthree\nFOUR\nfive\n";
        let m = merge(base, mine, theirs);
        assert_eq!(m.clean().as_deref(), Some("ONE\ntwo\nthree\nFOUR\nfive\n"));
    }

    #[test]
    fn the_same_edit_on_both_sides_is_taken_once() {
        let m = merge("a\nb\n", "a\nB\n", "a\nB\n");
        assert_eq!(m.clean().as_deref(), Some("a\nB\n"));
    }

    #[test]
    fn different_edits_to_one_line_conflict() {
        let m = merge("a\nb\nc\n", "a\nmine\nc\n", "a\ntheirs\nc\n");
        assert_eq!(m.conflicts(), 1);
        assert_eq!(m.clean(), None);
        assert_eq!(
            m.chunks,
            [
                Chunk::Same { text: "a\n".into() },
                Chunk::Conflict {
                    base: "b\n".into(),
                    mine: "mine\n".into(),
                    theirs: "theirs\n".into()
                },
                Chunk::Same { text: "c\n".into() },
            ]
        );
    }

    #[test]
    fn merging_is_byte_exact() {
        // CRLF, a lone CR and no final newline all survive.
        let base = "a\r\nb\r\nc";
        let m = merge(base, "a\r\nB\r\nc", "x\ra\r\nb\r\nc");
        assert_eq!(m.clean().as_deref(), Some("x\ra\r\nB\r\nc"));
        for side in [base, "", "x"] {
            assert_eq!(merge(side, side, side).clean().as_deref(), Some(side));
        }
        assert_eq!(merge("", "new\n", "").clean().as_deref(), Some("new\n"));
        assert_eq!(merge("old\n", "old\n", "").clean().as_deref(), Some(""));
    }
}
