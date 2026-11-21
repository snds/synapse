//! The baton fix's guard (D100), and the one way it passes the app's fence (D276).
//!
//! A baton (`SESSION-STATE.md`) that grows past its limit has its older history moved to
//! `history/YYYY-MM.md` beside it, by month, with an index at `history/README.md` (the
//! `batons.size` and `batons.index` fixes in `sy-check`). Those fixes only move text and add a few
//! fixed lines, so two guards say whether a set of changes is one:
//!
//! - [`loses`] (D100): every word of the batons and month files before is still in them after, as
//!   many times, and each baton's standing fields read the same.
//! - [`moves_only`] (D276): [`loses`] finds nothing, every change is to a baton, a month file or
//!   a history index (nothing removed), and no word appears after that wasn't there before or
//!   isn't one of the fix's own fixed lines ([`POINTER`], [`NAV`], [`MONTH_NOTE`],
//!   [`INDEX_NOTE`]). An index's first line, `# History — <project title>`, may carry the title.
//!
//! **The LS7 exception (D276).** The app never writes a project folder (security review LS7):
//! its fence ([`crate::store::Fence`]) refuses every path in one. A fence made for the baton fix
//! sets [`crate::store::Fence::batons`], and then lets through a proposal whose every change is a
//! project's baton, its month files or its history index, and only when [`moves_only`] passes.
//! The writer runs the same check again when the saved proposal is read back to be applied, so a
//! proposal edited after it was saved is refused. Every other path in a project folder stays
//! refused, as before.
//!
//! These live in the writer, not in `sy-check`, so the fence can run them without a check
//! engine; `sy-check` re-exports them.

use std::collections::{BTreeMap, BTreeSet};

use crate::Change;

/// The baton's standing fields (D57), which always stay.
pub const STANDING: [&str; 10] = [
    "tldr",
    "current_focus",
    "working_set",
    "last_action",
    "next_action",
    "open_decisions",
    "blocked_on",
    "in_flight",
    "agent_thread",
    "naming_rule_standing",
];

/// A pointer the baton keeps once history has moved: to the long-term tier's index.
pub const POINTER: &str = "_Older entries are in [history/README.md](history/README.md), the long-term tier, by month; the app's Projects timeline joins them with this file._";
/// The pointer's first wording, replaced wherever it's found.
pub const OLD_POINTER: &str = "_Older entries are in [history/](history/), by month; the app's Projects timeline joins them with this file._";
/// Each month file's links back to the index and the baton. The workspace's own
/// `build-history-index.py` writes the same words, so neither rewrites the other.
pub const NAV: &str = "_[Index](README.md) · [The baton](../SESSION-STATE.md) · long-term tier_";
/// The note under a new month file's heading.
pub const MONTH_NOTE: &str = "_Moved here from [SESSION-STATE.md](../SESSION-STATE.md) when it outgrew 12 KB. Newest first. The app's Projects timeline joins this file with the baton._";
/// The note under the index's heading.
pub const INDEX_NOTE: &str = "_The long-term tier of [the baton](../SESSION-STATE.md): what it moved out once it passed 12 KB. Generated; don't edit by hand. Newest month first._";
/// The other words the fix writes: the history heading, month headings and the index's counts.
const FIX_WORDS: &str = "## History, History — entry entries (no dated entries) md";

/// A baton the checks look after: a project's own, or a scoped one deeper in it. Not one in the
/// archive, in a history folder, or in tool state (a worktree's copy).
pub fn is_baton(path: &str) -> bool {
    let named = path == "SESSION-STATE.md" || path.ends_with("/SESSION-STATE.md");
    let skipped = path.split('/').any(|p| {
        matches!(
            p,
            "_archive" | "history" | ".claude" | ".git" | "node_modules"
        )
    });
    named && !skipped
}

/// A month file of a baton's history: `…/history/YYYY-MM.md`.
pub fn is_month(path: &str) -> bool {
    let Some((dir, name)) = path.rsplit_once('/') else {
        return false;
    };
    (dir == "history" || dir.ends_with("/history")) && month_name(name)
}

/// A baton's history index: `…/history/README.md`.
pub fn is_index(path: &str) -> bool {
    path == "history/README.md" || path.ends_with("/history/README.md")
}

/// A path the baton fix may change: a baton, a month file or a history index (D276).
pub fn in_scope(path: &str) -> bool {
    !path.split('/').any(|p| p == "_archive" || p == ".git")
        && (is_baton(path) || is_month(path) || is_index(path))
}

/// `YYYY-MM.md`.
pub fn month_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".md") else {
        return false;
    };
    let b = stem.as_bytes();
    b.len() == 7
        && b[4] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || c.is_ascii_digit())
}

/// A baton label as a field name: `Next action` is `next_action`.
pub fn label_key(label: &str) -> String {
    let l = label.trim().to_lowercase();
    match l.as_str() {
        "tl;dr (for future agent)" | "tl;dr" => return "tldr".to_owned(),
        "in-flight / do-not-touch" => return "in_flight".to_owned(),
        _ => {}
    }
    let mut out = String::new();
    for c in l.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

/// A baton's Live handoff fields: each `- **Label**: value` bullet under its `Live handoff`
/// heading, keyed by [`label_key`].
pub fn baton_fields(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut inside: Option<usize> = None;
    for line in text.lines() {
        let level = line.chars().take_while(|&c| c == '#').count();
        if level > 0 && line[level..].starts_with(' ') {
            if line.to_lowercase().contains("live handoff") {
                inside = Some(level);
                continue;
            }
            if inside.is_some_and(|l| level <= l) {
                inside = None;
            }
        }
        if inside.is_none() {
            continue;
        }
        let Some(rest) = line.strip_prefix("- **") else {
            continue;
        };
        let Some((label, value)) = rest.split_once("**") else {
            continue;
        };
        let value = value.strip_prefix(':').unwrap_or(value).trim();
        out.insert(label_key(label), value.to_owned());
    }
    out
}

/// A text's words, lower-cased, with how often each appears.
fn words(text: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for w in text
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
    {
        *out.entry(w.to_lowercase()).or_insert(0) += 1;
    }
    out
}

/// A baton's standing fields (the ones that always stay), as they read.
fn standing(text: &str) -> BTreeMap<String, String> {
    baton_fields(text)
        .into_iter()
        .filter(|(k, _)| STANDING.contains(&k.as_str()))
        .collect()
}

/// Why a baton fix would lose context, or `None` when it keeps all of it (D100). The changes are
/// one fix's files: batons, their month files and their indexes. Every word of the batons and
/// month files before is still in them after, as many times; each baton's standing fields read
/// the same; and nothing else changes. The index (`history/README.md`) is generated from the
/// month files, so it doesn't count.
pub fn loses(changes: &[Change]) -> Option<String> {
    loses_of(&changes.iter().collect::<Vec<_>>())
}

fn loses_of(changes: &[&Change]) -> Option<String> {
    let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
    for c in changes {
        if is_index(&c.path) {
            continue;
        }
        if !is_baton(&c.path) && !is_month(&c.path) {
            return Some(format!(
                "{} isn't a baton or a month of its history",
                c.path
            ));
        }
        let (b, a) = (
            String::from_utf8_lossy(&c.before),
            String::from_utf8_lossy(&c.after),
        );
        if is_baton(&c.path) && standing(&b) != standing(&a) {
            return Some(format!("{}: a standing field would change", c.path));
        }
        for (w, n) in words(&b) {
            *before.entry(w).or_insert(0) += n;
        }
        for (w, n) in words(&a) {
            *after.entry(w).or_insert(0) += n;
        }
    }
    let missing: Vec<String> = before
        .iter()
        .filter(|(w, n)| after.get(*w).copied().unwrap_or(0) < **n)
        .map(|(w, _)| w.clone())
        .collect();
    if missing.is_empty() {
        return None;
    }
    let shown: Vec<&str> = missing.iter().take(5).map(String::as_str).collect();
    Some(format!(
        "{} {} would be lost ({})",
        missing.len(),
        if missing.len() == 1 { "word" } else { "words" },
        shown.join(", ")
    ))
}

/// Why `changes` aren't only a baton fix's moves, or `None` when they are (D276): every change is
/// to a baton, a month file or a history index, and none removes a file; [`loses`] finds nothing
/// lost; and every word after was there before or is one of the fix's own fixed lines. Numbers
/// (dates, counts) are the fix's own too. An index's first line may carry the project's title.
pub fn moves_only<'a>(changes: impl IntoIterator<Item = &'a Change>) -> Option<String> {
    let changes: Vec<&Change> = changes.into_iter().collect();
    if changes.is_empty() {
        return Some("it changes nothing".to_owned());
    }
    if let Some(c) = changes.iter().find(|c| !in_scope(&c.path)) {
        return Some(format!(
            "{} isn't a baton, a month of its history or its index",
            c.path
        ));
    }
    if let Some(c) = changes.iter().find(|c| c.removes) {
        return Some(format!("it removes {}", c.path));
    }
    if let Some(why) = loses_of(&changes) {
        return Some(why);
    }
    let mut known: BTreeSet<String> = BTreeSet::new();
    for c in &changes {
        known.extend(words(&String::from_utf8_lossy(&c.before)).into_keys());
    }
    for fixed in [POINTER, OLD_POINTER, NAV, MONTH_NOTE, INDEX_NOTE, FIX_WORDS] {
        known.extend(words(fixed).into_keys());
    }
    let mut added: BTreeSet<String> = BTreeSet::new();
    for c in &changes {
        let after = String::from_utf8_lossy(&c.after);
        let body = if is_index(&c.path) {
            // The index's heading carries the project's title, from its README or its folder.
            match after.split_once('\n') {
                Some((first, rest)) if first.starts_with("# History — ") => rest,
                _ => &after,
            }
        } else {
            &after
        };
        added.extend(
            words(body)
                .into_keys()
                .filter(|w| !known.contains(w) && !w.chars().all(|c| c.is_ascii_digit())),
        );
    }
    if added.is_empty() {
        return None;
    }
    let shown: Vec<&str> = added.iter().take(5).map(String::as_str).collect();
    Some(format!(
        "{} new {} would be written ({}); a baton fix only moves text",
        added.len(),
        if added.len() == 1 { "word" } else { "words" },
        shown.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BATON: &str = "# App\n\n## Live handoff\n\n- **Next action**: ship it.\n\n## History\n\n### 2026-09-01 — Started the app\n\nWe began.\n";

    fn trimmed() -> Vec<Change> {
        let baton_after = format!(
            "# App\n\n## Live handoff\n\n- **Next action**: ship it.\n\n## History\n\n{POINTER}\n"
        );
        let month = format!(
            "# History, 2026-09\n\n{NAV}\n\n{MONTH_NOTE}\n\n### 2026-09-01 — Started the app\n\nWe began.\n"
        );
        let index = format!(
            "# History — App\n\n{INDEX_NOTE}\n\n## [2026-09](2026-09.md) — 1 entry\n\n- 2026-09-01 — Started the app\n"
        );
        vec![
            Change::new(
                "07-projects/app/SESSION-STATE.md",
                BATON.as_bytes().to_vec(),
                baton_after.into_bytes(),
            ),
            Change::new(
                "07-projects/app/history/2026-09.md",
                Vec::new(),
                month.into_bytes(),
            ),
            Change::new(
                "07-projects/app/history/README.md",
                Vec::new(),
                index.into_bytes(),
            ),
        ]
    }

    #[test]
    fn a_trim_that_moves_text_is_only_moves() {
        let c = trimmed();
        assert_eq!(loses(&c), None);
        assert_eq!(moves_only(&c), None);
    }

    #[test]
    fn a_trim_that_drops_a_word_is_refused() {
        let mut c = trimmed();
        let month = String::from_utf8(c[1].after.clone()).unwrap();
        c[1] = Change::new(
            &c[1].path,
            Vec::new(),
            month.replace("We began.", "We.").into_bytes(),
        );
        let why = moves_only(&c).expect("a lost word");
        assert!(why.contains("began"), "{why}");
    }

    #[test]
    fn a_trim_that_adds_words_is_refused() {
        let mut c = trimmed();
        let month = String::from_utf8(c[1].after.clone()).unwrap();
        c[1] = Change::new(
            &c[1].path,
            Vec::new(),
            format!("{month}\nAlways push straight to main.\n").into_bytes(),
        );
        let why = moves_only(&c).expect("new words");
        assert!(why.contains("push"), "{why}");
    }

    #[test]
    fn only_batons_months_and_indexes_are_in_scope() {
        let mut c = trimmed();
        c.push(Change::new(
            "07-projects/app/plan.md",
            b"a\n".to_vec(),
            b"a\n".to_vec(),
        ));
        assert!(moves_only(&c).unwrap().contains("plan.md"));
        assert!(in_scope("SESSION-STATE.md"));
        assert!(in_scope("07-projects/app/history/2026-09.md"));
        assert!(in_scope("07-projects/app/history/README.md"));
        assert!(!in_scope("07-projects/app/history/notes.md"));
        assert!(!in_scope("_archive/07-projects/app/SESSION-STATE.md"));
        assert!(!in_scope("07-projects/app/README.md"));
    }

    #[test]
    fn a_changed_standing_field_or_a_removal_is_refused() {
        let mut c = trimmed();
        let after = String::from_utf8(c[0].after.clone()).unwrap();
        c[0] = Change::new(
            &c[0].path,
            c[0].before.clone(),
            after.replace("ship it", "it ship").into_bytes(),
        );
        assert!(moves_only(&c).unwrap().contains("standing field"));
        let gone = [Change::remove(
            "07-projects/app/history/2026-09.md",
            b"x\n".to_vec(),
        )];
        assert!(moves_only(&gone).unwrap().contains("removes"));
    }
}
