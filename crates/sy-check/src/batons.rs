//! Batons that outgrow a quick read (`batons.size`; Sean's UI review, F9, approved 2026-10-18).
//!
//! An agent reads a project's baton (`SESSION-STATE.md`) at the start of every session, so its
//! size is a cost paid each time. Past [`LIMIT`] bytes the check flags it, and its mechanical fix
//! moves what's history into `history/YYYY-MM.md` beside it, by month:
//!
//! - **The history section** (`## … history …`): every entry but the newest [`KEEP`] by date, in
//!   either form batons use (`### date — title` blocks, or `- **date** — text` bullets).
//! - **The Live handoff's log:** a bullet that isn't one of the baton's standing fields, is dated
//!   in its first line, and says it's finished (DONE, landed, merged, released, shipped, closed,
//!   complete). An `Earlier` bullet is history by name. Open notes and standing fields stay.
//! - **Dated entries elsewhere:** a `### 2026-07-23 — …` block outside the history section counts
//!   as a history entry (older batons left some between sections).
//! - **Finished sections:** a `##` section whose heading is dated and says it's finished
//!   (`## ✅ v0.2 ROADMAP COMPLETE (2026-07-27)`) moves whole, its inner headings one level down.
//!
//! Nothing is dropped: each entry moves whole, as a `### date — title` block the Projects
//! timeline reads, and the baton keeps a pointer to `history/`. What's still over the limit after
//! that is left for a person or an agent to trim, with the sizes of each part. The same check runs
//! on every workspace the app watches, so an imported workspace gets it too.
//!
//! Two more checks keep the convention whole:
//!
//! - **`batons.index`** (mechanical): the long-term tier's links. A baton with month files beside
//!   it points to `history/README.md`, each month file links back, and the index lists what the
//!   month files hold. Whoever moved history by hand may have missed one; the fix writes them.
//! - **`batons.template`** (an edit): a baton with no Live handoff, so no agent can find where to
//!   pick up.
//!
//! [`loses`] is the guard on every baton fix the service applies by itself (D100): each word of
//! the baton and its month files is still there after, and the baton's standing fields read the
//! same.

use std::collections::BTreeMap;

use crate::facts::label_key;
use crate::{Issue, Severity, Snapshot};

/// A baton's size limit in bytes: about three thousand tokens, a quick read.
pub const LIMIT: usize = 12 * 1024;
/// History entries the baton keeps (the newest by date).
pub const KEEP: usize = 5;

/// The baton's standing fields (D57), which always stay.
const STANDING: [&str; 10] = [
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

/// Words that say a log entry is finished.
const DONE: [&str; 9] = [
    "done",
    "landed",
    "merged",
    "released",
    "shipped",
    "closed",
    "complete",
    "completed",
    "finished",
];

/// A pointer the baton keeps once history has moved: to the long-term tier's index.
pub const POINTER: &str = "_Older entries are in [history/README.md](history/README.md), the long-term tier, by month; the app's Projects timeline joins them with this file._";
/// The pointer's first wording, replaced wherever it's found.
const OLD_POINTER: &str = "_Older entries are in [history/](history/), by month; the app's Projects timeline joins them with this file._";
/// Each month file's links back to the index and the baton. The workspace's own
/// `build-history-index.py` writes the same words, so neither rewrites the other.
pub const NAV: &str = "_[Index](README.md) · [The baton](../SESSION-STATE.md) · long-term tier_";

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

/// `YYYY-MM.md`.
fn month_name(name: &str) -> bool {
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

/// The first `YYYY-MM-DD` in a line.
fn date_in(s: &str) -> Option<String> {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(9)).find_map(|i| {
        let w = &b[i..i + 10];
        let ok = w.iter().enumerate().all(|(k, c)| match k {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        });
        let edge = i + 10 == b.len() || !b[i + 10].is_ascii_digit();
        (ok && edge && (i == 0 || !b[i - 1].is_ascii_digit())).then(|| s[i..i + 10].to_owned())
    })
}

/// One moved entry: its date and its text as a `### date — title` block.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Moved {
    date: String,
    block: String,
}

/// What the split does to one baton.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Split {
    /// The baton's new text.
    pub baton: String,
    /// The entries for each month's file (`YYYY-MM`), newest first, as `### date — title` blocks.
    pub months: BTreeMap<String, Vec<String>>,
    pub moved: usize,
}

/// A run of lines: the text and its byte range in the baton.
#[derive(Debug, Clone)]
struct Run {
    start: usize,
    end: usize,
}

/// The lines of `text` with their byte offsets (each line keeps its ending).
fn lines(text: &str) -> Vec<(usize, &str)> {
    let mut at = 0;
    text.split_inclusive('\n')
        .map(|l| {
            let s = at;
            at += l.len();
            (s, l)
        })
        .collect()
}

fn heading_level(line: &str) -> usize {
    let n = line.chars().take_while(|&c| c == '#').count();
    if n > 0 && line[n..].starts_with(' ') {
        n
    } else {
        0
    }
}

/// Top-level bullets (`- ` at the margin) with their continuation lines, between `from` and `to`.
fn bullets(ls: &[(usize, &str)], from: usize, to: usize, end: usize) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut open: Option<usize> = None;
    for (k, &(at, line)) in ls.iter().enumerate().take(to).skip(from) {
        let bare = line.trim_end_matches(['\n', '\r']);
        let top = bare.starts_with("- ");
        let blank = bare.trim().is_empty();
        let indented = bare.starts_with(' ') || bare.starts_with('\t');
        if top {
            if let Some(s) = open.take() {
                out.push(Run { start: s, end: at });
            }
            open = Some(at);
        } else if !(indented
            || (!blank && open.is_some() && heading_level(bare) == 0 && !bare.starts_with('|')))
            && let Some(s) = open.take()
        {
            out.push(Run { start: s, end: at });
        }
        let _ = k;
    }
    if let Some(s) = open {
        let stop = ls.get(to).map_or(end, |&(at, _)| at);
        out.push(Run {
            start: s,
            end: stop,
        });
    }
    out
}

/// A bullet's label (`- **Label**…`) and its first line.
fn label_of(text: &str) -> (Option<String>, &str) {
    let first = text.lines().next().unwrap_or("");
    let label = first
        .strip_prefix("- **")
        .and_then(|r| r.split_once("**"))
        .map(|(l, _)| l.to_owned());
    (label, first)
}

/// A bullet as a `### date — title` block: the label as the title, the rest as the body.
fn as_block(date: &str, text: &str) -> String {
    let (label, first) = label_of(text);
    let rest_of_first = first
        .strip_prefix("- **")
        .and_then(|r| r.split_once("**"))
        .map_or(first.trim_start_matches("- "), |(_, r)| r)
        .trim_start_matches(':')
        .trim();
    let title = label
        .as_deref()
        .map(|l| l.trim().trim_end_matches(':').to_owned())
        .unwrap_or_else(|| rest_of_first.chars().take(80).collect());
    let mut body: Vec<String> = Vec::new();
    if label.is_some() && !rest_of_first.is_empty() {
        body.push(rest_of_first.to_owned());
    }
    // Continuation lines lose the bullet's two-space indent, so nested lists stay lists.
    for l in text.lines().skip(1) {
        body.push(l.strip_prefix("  ").unwrap_or(l).to_owned());
    }
    let body = body.join("\n").trim_end().to_owned();
    format!("### {date} — {title}\n\n{body}\n")
}

/// The Live handoff's range: its heading line to the next heading at its level or above.
fn live_handoff(ls: &[(usize, &str)]) -> Option<(usize, usize)> {
    let start = ls
        .iter()
        .position(|(_, l)| heading_level(l) > 0 && l.to_lowercase().contains("live handoff"))?;
    let level = heading_level(ls[start].1);
    let end = ls
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, (_, l))| {
            let h = heading_level(l);
            h > 0 && h <= level
        })
        .map_or(ls.len(), |(k, _)| k);
    Some((start + 1, end))
}

/// The history section's range: after its `## … history …` heading to the next `##` or `#`.
fn history_section(ls: &[(usize, &str)]) -> Option<(usize, usize)> {
    let start = ls
        .iter()
        .position(|(_, l)| heading_level(l) == 2 && l.to_lowercase().contains("history"))?;
    let end = ls
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, (_, l))| matches!(heading_level(l), 1 | 2))
        .map_or(ls.len(), |(k, _)| k);
    Some((start + 1, end))
}

/// `### …` blocks in a range.
fn h3_blocks(ls: &[(usize, &str)], from: usize, to: usize, end: usize) -> Vec<Run> {
    let mut out = Vec::new();
    let mut open: Option<usize> = None;
    for &(at, line) in ls.iter().take(to).skip(from) {
        if line.starts_with("### ") {
            if let Some(s) = open.take() {
                out.push(Run { start: s, end: at });
            }
            open = Some(at);
        }
    }
    if let Some(s) = open {
        out.push(Run {
            start: s,
            end: ls.get(to).map_or(end, |&(at, _)| at),
        });
    }
    out
}

/// Whether a line says it's finished.
fn says_done(line: &str) -> bool {
    let lower = line.to_lowercase();
    DONE.iter().any(|w| {
        lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word == *w)
    })
}

/// `### date — …` blocks outside the given ranges, each ending at the next heading of level 1–3.
fn dated_h3_elsewhere(ls: &[(usize, &str)], skip: &[(usize, usize)], end: usize) -> Vec<Run> {
    let mut out = Vec::new();
    let mut open: Option<usize> = None;
    for (k, &(at, line)) in ls.iter().enumerate() {
        let level = heading_level(line);
        if (1..=3).contains(&level) {
            if let Some(s) = open.take() {
                out.push(Run { start: s, end: at });
            }
            let inside = skip.iter().any(|&(a, b)| k + 1 >= a && k < b);
            // `get`, not slicing: a heading can start with a multi-byte character (✅).
            let starts_dated = level == 3
                && line
                    .get(4..)
                    .and_then(|r| r.trim_start().get(..10))
                    .is_some_and(|h| date_in(h).as_deref() == Some(h));
            if level == 3 && !inside && starts_dated {
                open = Some(at);
            }
        }
    }
    if let Some(s) = open {
        out.push(Run { start: s, end });
    }
    out
}

/// `##` sections whose heading is dated and says it's finished, to the next `#` or `##`.
fn finished_sections(ls: &[(usize, &str)], end: usize) -> Vec<(String, Run)> {
    let mut out = Vec::new();
    for (k, &(at, line)) in ls.iter().enumerate() {
        if heading_level(line) != 2 || !says_done(line) {
            continue;
        }
        let Some(date) = date_in(line) else { continue };
        let stop = ls
            .iter()
            .skip(k + 1)
            .find(|(_, l)| matches!(heading_level(l), 1 | 2))
            .map_or(end, |&(a, _)| a);
        out.push((
            date,
            Run {
                start: at,
                end: stop,
            },
        ));
    }
    out
}

/// What the fix would move, and the baton without it.
pub fn split(text: &str) -> Split {
    let ls = lines(text);
    let end = text.len();
    let mut cut: Vec<Run> = Vec::new();
    let mut moved: Vec<Moved> = Vec::new();

    // The Live handoff's finished log entries and its `Earlier` bullet.
    if let Some((from, to)) = live_handoff(&ls) {
        for b in bullets(&ls, from, to, end) {
            let t = &text[b.start..b.end];
            let (label, first) = label_of(t);
            let Some(label) = label else { continue };
            let key = label_key(&label);
            if STANDING.contains(&key.as_str()) {
                continue;
            }
            let earlier = key == "earlier" || key.starts_with("earlier_");
            let lower = first.to_lowercase();
            let done = DONE.iter().any(|w| {
                lower
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|word| word == *w)
            });
            let date = if earlier {
                // The newest date inside it, so it files with the last thing it says.
                t.lines().filter_map(date_in).max()
            } else {
                date_in(first)
            };
            if let Some(date) = date.filter(|_| earlier || done) {
                moved.push(Moved {
                    date: date.clone(),
                    block: as_block(&date, t.trim_end()),
                });
                cut.push(b);
            }
        }
    }

    // Finished sections move whole.
    let finished = finished_sections(&ls, end);
    for (date, run) in &finished {
        let t = text[run.start..run.end].trim_end();
        let mut body = t.lines();
        let heading = body.next().unwrap_or("").trim_start_matches('#').trim();
        let rest: Vec<String> = body
            .map(|l| {
                if heading_level(l) > 0 {
                    format!("#{l}")
                } else {
                    l.to_owned()
                }
            })
            .collect();
        moved.push(Moved {
            date: date.clone(),
            block: format!("### {date} — {heading}\n\n{}\n", rest.join("\n").trim()),
        });
        cut.push(run.clone());
    }
    let in_finished = |r: &Run| {
        finished
            .iter()
            .any(|(_, f)| f.start <= r.start && r.end <= f.end)
    };

    // History: all but the newest KEEP dated entries, wherever an older baton left them.
    let hist = history_section(&ls);
    let mut entries: Vec<(String, Run, bool)> = Vec::new();
    let mut skip = Vec::new();
    if let Some(r) = live_handoff(&ls) {
        skip.push(r);
    }
    if let Some(r) = hist {
        skip.push(r);
    }
    for b in dated_h3_elsewhere(&ls, &skip, end) {
        if in_finished(&b) {
            continue;
        }
        let head = text[b.start..b.end].lines().next().unwrap_or("");
        if let Some(d) = date_in(head) {
            entries.push((d, b, true));
        }
    }
    if let Some((from, to)) = hist {
        for b in h3_blocks(&ls, from, to, end) {
            let head = text[b.start..b.end].lines().next().unwrap_or("");
            if let Some(d) = date_in(head) {
                entries.push((d, b, true));
            }
        }
        for b in bullets(&ls, from, to, end) {
            let t = &text[b.start..b.end];
            let head = t.lines().next().unwrap_or("");
            // A dated bullet: `- **2026-10-16** — …`.
            let dated = head
                .strip_prefix("- **")
                .and_then(|r| r.split_once("**"))
                .and_then(|(l, _)| date_in(l));
            if let Some(d) = dated {
                // A bullet inside a `###` block belongs to that block.
                if !entries
                    .iter()
                    .any(|(_, r, h3)| *h3 && r.start <= b.start && b.end <= r.end)
                {
                    entries.push((d, b, false));
                }
            }
        }
    }
    {
        let mut order: Vec<usize> = (0..entries.len()).collect();
        order.sort_by(|&a, &b| {
            entries[b]
                .0
                .cmp(&entries[a].0)
                .then(entries[a].1.start.cmp(&entries[b].1.start))
        });
        for &k in order.iter().skip(KEEP) {
            let (date, run, h3) = &entries[k];
            let t = text[run.start..run.end].trim_end();
            let block = if *h3 {
                format!("{t}\n")
            } else {
                // `- **2026-10-16** — text` becomes `### 2026-10-16 — <first sentence>` with the text.
                let body = t
                    .strip_prefix("- **")
                    .and_then(|r| r.split_once("**"))
                    .map_or(t, |(_, r)| r)
                    .trim_start_matches([' ', '—', '–', '-', ':'])
                    .trim();
                let first: String = body
                    .split_inclusive(". ")
                    .next()
                    .unwrap_or(body)
                    .trim()
                    .trim_end_matches('.')
                    .chars()
                    .take(100)
                    .collect();
                let rest: Vec<String> = body
                    .lines()
                    .map(|l| l.strip_prefix("  ").unwrap_or(l).to_owned())
                    .collect();
                format!("### {date} — {first}\n\n{}\n", rest.join("\n").trim_end())
            };
            moved.push(Moved {
                date: date.clone(),
                block,
            });
            cut.push(run.clone());
        }
    }

    if moved.is_empty() {
        return Split {
            baton: text.to_owned(),
            ..Split::default()
        };
    }
    // Cut from the end so earlier offsets stay right.
    cut.sort_by_key(|r| std::cmp::Reverse(r.start));
    let mut baton = text.to_owned();
    for r in &cut {
        baton.replace_range(r.start..r.end, "");
    }
    // Collapse the blank lines a cut can leave behind.
    while baton.contains("\n\n\n") {
        baton = baton.replace("\n\n\n", "\n\n");
    }
    baton = baton.replace(OLD_POINTER, POINTER);
    if !baton.contains(POINTER) {
        let ls2 = lines(&baton);
        let at =
            history_section(&ls2).map(|(from, _)| ls2.get(from).map_or(baton.len(), |&(a, _)| a));
        match at {
            Some(a) => baton.insert_str(a, &format!("\n{POINTER}\n")),
            None => {
                if !baton.ends_with('\n') {
                    baton.push('\n');
                }
                baton.push_str(&format!("\n## History\n\n{POINTER}\n"));
            }
        }
        while baton.contains("\n\n\n") {
            baton = baton.replace("\n\n\n", "\n\n");
        }
    }
    let mut months: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for m in &moved {
        months
            .entry(m.date[..7].to_owned())
            .or_default()
            .push((m.date.clone(), m.block.clone()));
    }
    let months = months
        .into_iter()
        .map(|(k, mut v)| {
            v.sort_by(|a, b| b.0.cmp(&a.0));
            (k, v.into_iter().map(|(_, b)| b).collect())
        })
        .collect();
    Split {
        baton,
        months,
        moved: moved.len(),
    }
}

/// A month's history file: what was there, then the moved entries it doesn't already hold.
pub fn month_file(existing: Option<&str>, month: &str, entries: &[String]) -> String {
    let mut out = existing.map(str::to_owned).unwrap_or_else(|| {
        format!(
            "# History, {month}\n\n{NAV}\n\n_Moved here from [SESSION-STATE.md](../SESSION-STATE.md) when it outgrew {} KB. Newest first. The app's Projects timeline joins this file with the baton._\n",
            LIMIT / 1024
        )
    });
    for e in entries {
        if out.contains(e.trim()) {
            continue;
        }
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
        out.push_str(e);
    }
    out
}

/// The three biggest sections (by `##` or `###` heading) other than the history section, so
/// whoever trims knows where to start. A section that holds a bigger-than-half part of itself
/// gives way to that part, so "Current state" isn't listed beside the Live handoff inside it.
fn biggest(ls: &[(usize, &str)], end: usize) -> Vec<(String, usize)> {
    let heads: Vec<(usize, &str)> = ls
        .iter()
        .filter(|(_, l)| matches!(heading_level(l), 2 | 3))
        .map(|&(at, l)| (at, l))
        .collect();
    let mut all: Vec<(String, usize, usize)> = heads
        .iter()
        .enumerate()
        .filter(|(_, (_, l))| !(heading_level(l) == 2 && l.to_lowercase().contains("history")))
        .map(|(i, &(at, l))| {
            let level = heading_level(l);
            // A section runs to the next heading at its level or above.
            let stop = heads[i + 1..]
                .iter()
                .find(|(_, h)| heading_level(h) <= level)
                .map_or(end, |&(a, _)| a);
            let full = l.trim_start_matches('#').trim();
            let name: String = if full.chars().count() > 48 {
                full.chars().take(47).collect::<String>() + "…"
            } else {
                full.to_owned()
            };
            (name, at, stop)
        })
        .collect();
    let holds_most = |s: &(String, usize, usize)| {
        all.iter()
            .any(|o| o.1 > s.1 && o.2 <= s.2 && (o.2 - o.1) * 2 > s.2 - s.1)
    };
    let keep: Vec<bool> = all.iter().map(|s| !holds_most(s)).collect();
    let mut k = 0;
    all.retain(|_| {
        k += 1;
        keep[k - 1]
    });
    let mut out: Vec<(String, usize)> = all
        .into_iter()
        .map(|(n, a, s)| (n, s - a))
        .filter(|(_, n)| *n >= 1024)
        .collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.1));
    out.truncate(3);
    out
}

/// `date — title` for each `### date …` entry of a month file, in file order.
fn entries(month: &str) -> Vec<String> {
    month
        .lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("### ")?.trim_start();
            let date = rest
                .get(..10)
                .filter(|d| date_in(d).as_deref() == Some(*d))?;
            let after = &rest[10..];
            if after
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric())
            {
                return None;
            }
            let title = after.trim().trim_start_matches(['—', '–', '-', ':']).trim();
            Some(if title.is_empty() {
                date.to_owned()
            } else {
                format!("{date} — {title}")
            })
        })
        .collect()
}

/// A project's title for its index: its README's `title:` or first heading, else its folder.
pub fn project_title(readme: Option<&str>, folder: &str) -> String {
    let Some(text) = readme else {
        return folder.to_owned();
    };
    if let Some(t) = text.lines().find_map(|l| l.strip_prefix("title:")) {
        return t.trim().trim_matches('"').to_owned();
    }
    text.lines()
        .find_map(|l| l.strip_prefix("# "))
        .map_or_else(|| folder.to_owned(), |h| h.trim().to_owned())
}

/// `history/README.md`, the long-term tier's index: each month newest first, with its entries.
/// The workspace's `build-history-index.py` writes the same text, byte for byte.
pub fn index(title: &str, months: &BTreeMap<String, String>) -> String {
    let mut lines = vec![
        format!("# History — {title}"),
        String::new(),
        "_The long-term tier of [the baton](../SESSION-STATE.md): what it moved out once it passed 12 KB. Generated; don't edit by hand. Newest month first._".to_owned(),
    ];
    for (month, text) in months.iter().rev() {
        let found = entries(text);
        lines.push(String::new());
        lines.push(format!(
            "## [{month}]({month}.md) — {} {}",
            found.len(),
            if found.len() == 1 { "entry" } else { "entries" }
        ));
        lines.push(String::new());
        if found.is_empty() {
            lines.push("- (no dated entries)".to_owned());
        }
        lines.extend(found.into_iter().map(|e| format!("- {e}")));
    }
    lines.join("\n") + "\n"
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
    crate::facts::baton_fields(text)
        .into_iter()
        .filter(|(k, _)| STANDING.contains(&k.as_str()))
        .collect()
}

/// Why a baton fix would lose context, or `None` when it keeps all of it (D100). The changes are
/// one fix's files: batons, their month files and their indexes. Every word of the batons and
/// month files before is still in them after, as many times; each baton's standing fields read
/// the same; and nothing else changes. The index (`history/README.md`) is generated from the
/// month files, so it doesn't count.
pub fn loses(changes: &[sy_write::Change]) -> Option<String> {
    let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
    for c in changes {
        let is_index = c.path.ends_with("/history/README.md") || c.path == "history/README.md";
        if is_index {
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

/// A month file with its back-links under its first heading, once. `build-history-index.py`
/// does the same.
pub fn with_nav(text: &str) -> String {
    if text.contains(NAV) {
        return text.to_owned();
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    let at = lines.iter().position(|l| l.starts_with("# "));
    let at = at.map_or(0, |i| i + 1);
    lines.insert(at, "");
    lines.insert(at + 1, NAV);
    let mut out = lines.join("\n");
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out
}

/// A baton with its pointer to the index: the old wording replaced, or the pointer added under
/// its history heading (or a new `## History`). `build-history-index.py` does the same.
pub fn with_pointer(text: &str) -> String {
    let text = text.replace(OLD_POINTER, POINTER);
    if text.contains(POINTER) {
        return text;
    }
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if bare.starts_with("## ") && (bare.contains("History") || bare.contains("history")) {
            let end = at + bare.len();
            return format!("{}\n\n{POINTER}{}", &text[..end], &text[end..]);
        }
        at += line.len();
    }
    format!(
        "{}\n\n## History\n\n{POINTER}\n",
        text.trim_end_matches('\n')
    )
}

/// The month files beside a baton (`YYYY-MM` → text), read from disk.
pub fn months_on_disk(root: &std::path::Path, history: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Ok(list) = std::fs::read_dir(root.join(history)) {
        for e in list.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if month_name(&name)
                && let Ok(text) = sy_model::text::read_to_string_capped(e.path())
            {
                out.insert(name[..7].to_owned(), text);
            }
        }
    }
    out
}

/// A baton's history folder, relative to the workspace.
pub fn history_dir(baton: &str) -> String {
    match baton.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/history"),
        None => "history".to_owned(),
    }
}

/// The index a history folder should have: its project's title and its months.
pub fn index_for(
    root: &std::path::Path,
    history: &str,
    months: &BTreeMap<String, String>,
) -> String {
    let project = history.strip_suffix("/history").unwrap_or("");
    let readme = sy_model::text::read_to_string_capped(root.join(project).join("README.md")).ok();
    let folder = project.rsplit('/').next().unwrap_or(project);
    index(&project_title(readme.as_deref(), folder), months)
}

/// What `batons.index` would write for a baton (path → new text), each only where it differs:
/// the baton's pointer, the month files' back-links, the index. Empty when there are no month
/// files beside it, or nothing is out of date.
pub fn links(root: &std::path::Path, baton: &str, text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let history = history_dir(baton);
    let mut months = months_on_disk(root, &history);
    if months.is_empty() {
        return out;
    }
    let pointed = with_pointer(text);
    if pointed != text {
        out.insert(baton.to_owned(), pointed);
    }
    for (month, body) in months.iter_mut() {
        let nav = with_nav(body);
        if nav != *body {
            out.insert(format!("{history}/{month}.md"), nav.clone());
            *body = nav;
        }
    }
    let want = index_for(root, &history, &months);
    let rel = format!("{history}/README.md");
    let have = sy_model::text::read_to_string_capped(root.join(&rel)).ok();
    if have.as_deref() != Some(want.as_str()) {
        out.insert(rel, want);
    }
    out
}

/// The size of each part, in KB with one decimal.
fn kb(n: usize) -> String {
    format!("{:.1} KB", n as f64 / 1024.0)
}

pub fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    for f in snap.files.iter().filter(|f| is_baton(&f.path)) {
        let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join(&f.path)) else {
            continue;
        };
        links_check(snap, &f.path, &text, issues);
        if text.len() <= LIMIT {
            if live_handoff(&lines(&text)).is_none() {
                issues.push(Issue {
                    check: "batons.template".to_owned(),
                    severity: Severity::Low,
                    category: "structure".to_owned(),
                    nodes: vec![f.path.clone()],
                    count: 1,
                    summary: "This baton has no Live handoff section, so the next agent can't find where to pick up.".to_owned(),
                    fix: "Add a Live handoff heading with the standing fields (TL;DR, Current focus, Working set, Last action, Next action, Open decisions, Blocked on, In-flight, Agent thread); an agent can do this.".to_owned(),
                    fix_kind: "edit".to_owned(),
                });
            }
            continue;
        }
        let ls = lines(&text);
        let part = |r: Option<(usize, usize)>| {
            r.map_or(0, |(a, b)| {
                let s = ls.get(a).map_or(text.len(), |&(x, _)| x);
                let e = ls.get(b).map_or(text.len(), |&(x, _)| x);
                e.saturating_sub(s)
            })
        };
        let live = part(live_handoff(&ls));
        let history = part(history_section(&ls));
        let s = split(&text);
        let after = s.baton.len();
        let live_part = if live_handoff(&ls).is_some() {
            format!("{} is the Live handoff", kb(live))
        } else {
            "it has no Live handoff section (an older template)".to_owned()
        };
        let mut summary = format!(
            "This baton is {}, over the {} a quick read allows: {live_part}, {} its history.",
            kb(text.len()),
            kb(LIMIT),
            kb(history)
        );
        let big = biggest(&ls, text.len());
        if !big.is_empty() {
            summary.push_str(" Biggest parts: ");
            summary.push_str(
                &big.iter()
                    .map(|(h, n)| format!("“{h}” {}", kb(*n)))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            summary.push('.');
        }
        let (fix, kind) = if live_handoff(&ls).is_none() {
            (
                "Rewrite it to the baton template: a short Live handoff, with the rest moved to history/ by month (an agent can do this).".to_owned(),
                "edit",
            )
        } else if s.moved == 0 {
            (
                "Trim the Live handoff by hand: keep each standing field to what the next agent needs, move finished notes to history/, and move standing reference text (a roadmap, a long spec) to reference.md beside the baton, linked from the handoff.".to_owned(),
                "edit",
            )
        } else if after > LIMIT {
            (
                format!(
                    "Move {} finished {} to history/ (mechanical), then trim the Live handoff by hand: it would still be {}.",
                    s.moved,
                    if s.moved == 1 { "entry" } else { "entries" },
                    kb(after)
                ),
                "mechanical",
            )
        } else {
            (
                format!(
                    "Move {} older {} to history/, by month (mechanical); the baton becomes {}.",
                    s.moved,
                    if s.moved == 1 { "entry" } else { "entries" },
                    kb(after)
                ),
                "mechanical",
            )
        };
        issues.push(Issue {
            check: "batons.size".to_owned(),
            severity: Severity::Low,
            category: "size".to_owned(),
            nodes: vec![f.path.clone()],
            count: 1,
            summary,
            fix,
            fix_kind: kind.to_owned(),
        });
    }
}

/// `batons.index`: the long-term tier's links, for one baton.
fn links_check(snap: &Snapshot, path: &str, text: &str, issues: &mut Vec<Issue>) {
    let history = history_dir(path);
    let stale = links(&snap.root, path, text);
    let mut parts = Vec::new();
    if stale.contains_key(path) {
        parts.push("the baton doesn't point to history/README.md".to_owned());
    }
    let navs = stale.keys().filter(|p| is_month(p)).count();
    if navs > 0 {
        parts.push(format!(
            "{navs} month {} don't link back",
            if navs == 1 { "file" } else { "files" }
        ));
    }
    if stale.contains_key(&format!("{history}/README.md")) {
        parts.push("the index (history/README.md) is missing or out of date".to_owned());
    }
    if !parts.is_empty() {
        issues.push(Issue {
            check: "batons.index".to_owned(),
            severity: Severity::Low,
            category: "links".to_owned(),
            nodes: vec![path.to_owned()],
            count: 1,
            summary: format!("This baton's long-term tier isn't fully linked: {}.", parts.join("; ")),
            fix: "Write the missing links and regenerate the index (mechanical; nothing in the entries changes).".to_owned(),
            fix_kind: "mechanical".to_owned(),
        });
    } else if text.contains(POINTER) && months_on_disk(&snap.root, &history).is_empty() {
        issues.push(Issue {
            check: "batons.index".to_owned(),
            severity: Severity::Low,
            category: "links".to_owned(),
            nodes: vec![path.to_owned()],
            count: 1,
            summary: "This baton points to history/README.md, but there are no month files beside it.".to_owned(),
            fix: "Put back the history/ folder (git has it), or remove the pointer if the history was never moved.".to_owned(),
            fix_kind: "edit".to_owned(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn baton(live: &str, history: &str) -> String {
        format!(
            "# SESSION-STATE\n\n## Current state\n\n### Live handoff\n\n{live}\n### Environment\n- **Context profile**: `personal-solo`\n\n## Session history (append-only)\n\n{history}"
        )
    }

    #[test]
    fn dates_are_found_whole() {
        assert_eq!(date_in("x 2026-10-17 y"), Some("2026-10-17".to_owned()));
        assert_eq!(date_in("v12026-10-17"), None);
        assert_eq!(date_in("no date"), None);
    }

    #[test]
    fn history_keeps_the_newest_and_moves_the_rest_by_month() {
        let mut h = String::new();
        for d in 1..=8 {
            h.push_str(&format!("### 2026-09-{d:02} — entry {d}\n\nbody {d}\n\n"));
        }
        let t = baton("- **Next action**: ship\n", &h);
        let s = split(&t);
        assert_eq!(s.moved, 3, "8 entries, keep 5");
        assert!(s.baton.contains("### 2026-09-08 — entry 8"));
        assert!(s.baton.contains("### 2026-09-04 — entry 4"));
        assert!(!s.baton.contains("entry 3\n"));
        assert!(s.baton.contains(POINTER));
        assert!(s.baton.contains("- **Next action**: ship"));
        assert!(s.baton.contains("- **Context profile**"));
        let sep = &s.months["2026-09"];
        assert_eq!(sep.len(), 3);
        assert!(
            sep[0].starts_with("### 2026-09-03 — entry 3"),
            "newest first"
        );
    }

    #[test]
    fn bullet_history_moves_as_headed_entries() {
        let mut h = String::new();
        for d in 1..=6 {
            h.push_str(&format!(
                "- **2026-08-{d:02}** — Bullet entry {d}. With more.\n  continued {d}\n"
            ));
        }
        let s = split(&baton("- **Next action**: ship\n", &h));
        assert_eq!(s.moved, 1, "6 entries, keep 5");
        assert!(!s.baton.contains("Bullet entry 1."));
        assert!(s.baton.contains("Bullet entry 2."));
        let aug = &s.months["2026-08"];
        assert!(aug[0].starts_with("### 2026-08-01 — Bullet entry 1\n"));
        assert!(aug[0].contains("continued 1"));
    }

    #[test]
    fn the_live_handoff_moves_only_finished_dated_notes_and_earlier() {
        let live = "- **Next action**: ship it (landed? no, standing)\n\
- **Inbound 2026-10-17 · the bump — DONE in #65**: details\n  more details\n\
- **Inbound 2026-10-18 · still open**: do this next\n\
- **unicron 0.8.0 slice landed**: no date, stays\n\
- **Earlier**: older work\n  - 2026-10-14: the start\n  - 2026-10-16: the middle\n";
        let s = split(&baton(live, ""));
        assert_eq!(s.moved, 2);
        assert!(s.baton.contains("- **Next action**: ship it"));
        assert!(s.baton.contains("still open"));
        assert!(s.baton.contains("no date, stays"));
        assert!(!s.baton.contains("the bump"));
        assert!(!s.baton.contains("- **Earlier**"));
        let oct = &s.months["2026-10"];
        assert!(oct.iter().any(|b| b.starts_with(
            "### 2026-10-17 — Inbound 2026-10-17 · the bump — DONE in #65\n\ndetails\nmore details"
        )));
        assert!(oct.iter().any(|b| {
            b.starts_with("### 2026-10-16 — Earlier\n\nolder work\n- 2026-10-14: the start")
        }));
    }

    #[test]
    fn older_batons_give_up_dated_entries_and_finished_sections() {
        let t = "# SESSION-STATE\n\n### Live handoff\n\n- **Next action**: x\n\n### 2026-07-23 — colleague feedback\n\nfour asks\n\n## v0.2 roadmap\n\nplan text\n\n## ✅ v0.2 ROADMAP COMPLETE (2026-07-27)\n\n### Phase 1\n\ndone\n\n## Current state\n\n### Environment\n\nenv\n\n## Session history\n\n### 2026-08-05 — e5\n\nx\n\n### 2026-08-04 — e4\n\nx\n\n### 2026-08-03 — e3\n\nx\n\n### 2026-08-02 — e2\n\nx\n\n### 2026-08-01 — e1\n\nx\n";
        let s = split(t);
        assert_eq!(s.moved, 2);
        assert!(!s.baton.contains("colleague feedback"));
        assert!(!s.baton.contains("ROADMAP COMPLETE"));
        assert!(
            s.baton.contains("## v0.2 roadmap\n\nplan text"),
            "an unfinished section stays"
        );
        assert!(s.baton.contains("### Environment"));
        let jul = &s.months["2026-07"];
        assert!(jul.iter().any(|b| b.starts_with(
            "### 2026-07-27 — ✅ v0.2 ROADMAP COMPLETE (2026-07-27)\n\n#### Phase 1\n\ndone"
        )));
        assert!(
            jul.iter()
                .any(|b| b.starts_with("### 2026-07-23 — colleague feedback"))
        );
    }

    #[test]
    fn the_report_names_the_biggest_parts() {
        let big = "x".repeat(3000);
        let t = format!(
            "# S\n\n## Roadmap\n\n{big}\n\n## Notes\n\n{}\n\n## Session history\n\n{big}{big}\n",
            "y".repeat(1500)
        );
        let ls = lines(&t);
        let parts = biggest(&ls, t.len());
        assert_eq!(parts[0].0, "Roadmap");
        assert_eq!(parts[1].0, "Notes");
        assert!(parts.iter().all(|(h, _)| h != "Session history"));
    }

    #[test]
    fn the_index_lists_months_newest_first_and_links_both_ways() {
        let mut months = BTreeMap::new();
        months.insert(
            "2026-09".to_owned(),
            month_file(None, "2026-09", &["### 2026-09-02 — b\n\nx\n".to_owned()]),
        );
        months.insert("2026-10".to_owned(), "# History, 2026-10\n\n### 2026-10-17 — Earlier\n\nx\n### 2026-10-15 21:20 — checkpoint\n".to_owned());
        let idx = index("The App", &months);
        assert_eq!(
            idx,
            "# History — The App\n\n_The long-term tier of [the baton](../SESSION-STATE.md): what it moved out once it passed 12 KB. Generated; don't edit by hand. Newest month first._\n\n## [2026-10](2026-10.md) — 2 entries\n\n- 2026-10-17 — Earlier\n- 2026-10-15 — 21:20 — checkpoint\n\n## [2026-09](2026-09.md) — 1 entry\n\n- 2026-09-02 — b\n"
        );
        assert!(
            months["2026-09"].contains(NAV),
            "a new month file links back"
        );
        let old = baton("- **Next action**: x\n", &format!("{OLD_POINTER}\n"));
        let mut h = String::new();
        for d in 1..=6 {
            h.push_str(&format!("### 2026-08-{d:02} — e{d}\n\nx\n\n"));
        }
        let s = split(&(old + &h));
        assert!(
            s.baton.contains(POINTER) && !s.baton.contains(OLD_POINTER),
            "the old pointer is replaced"
        );
        assert_eq!(
            project_title(Some("---\ntitle: Synthetic\n---\n# Other"), "26-x"),
            "Synthetic"
        );
        assert_eq!(project_title(Some("# Heading"), "26-x"), "Heading");
        assert_eq!(project_title(None, "26-x"), "26-x");
    }

    fn change(path: &str, before: &str, after: &str) -> sy_write::Change {
        sy_write::Change::new(path, before.as_bytes().to_vec(), after.as_bytes().to_vec())
    }

    #[test]
    fn the_guard_passes_a_split_and_stops_any_loss() {
        let mut h = String::new();
        for d in 1..=7 {
            h.push_str(&format!(
                "### 2026-09-{d:02} — entry {d}\n\nbody {d} words\n\n"
            ));
        }
        let before = baton("- **Next action**: ship\n- **Blocked on**: nothing\n", &h);
        let s = split(&before);
        let month = month_file(None, "2026-09", &s.months["2026-09"]);
        let ok = [
            change("07-projects/x/SESSION-STATE.md", &before, &s.baton),
            change("07-projects/x/history/2026-09.md", "", &month),
            change("07-projects/x/history/README.md", "", "# generated\n"),
        ];
        assert_eq!(loses(&ok), None, "a split keeps every word");

        let dropped = [change("07-projects/x/SESSION-STATE.md", &before, &s.baton)];
        let why = loses(&dropped).expect("entries cut without their month file");
        assert!(why.contains("would be lost"), "{why}");

        let edited = before.replace("- **Next action**: ship", "- **Next action**: ship it all");
        let why = loses(&[change("07-projects/x/SESSION-STATE.md", &before, &edited)]).unwrap();
        assert!(why.contains("standing field"), "{why}");

        let elsewhere = [change("notes/a.md", "a", "a b")];
        assert!(loses(&elsewhere).unwrap().contains("isn't a baton"));
    }

    #[test]
    fn batons_and_months_are_where_the_checks_look() {
        assert!(is_baton("SESSION-STATE.md"));
        assert!(is_baton("07-projects/x/SESSION-STATE.md"));
        assert!(
            is_baton("07-projects/x/docs/lab/SESSION-STATE.md"),
            "a scoped baton"
        );
        assert!(!is_baton("_archive/07-projects/x/SESSION-STATE.md"));
        assert!(!is_baton(
            "07-projects/x/.claude/worktrees/w/SESSION-STATE.md"
        ));
        assert!(!is_baton("07-projects/x/history/SESSION-STATE.md"));
        assert!(!is_baton("07-projects/x/SESSION-STATE.md.bak"));
        assert!(is_month("07-projects/x/history/2026-09.md"));
        assert!(is_month("history/2026-09.md"));
        assert!(!is_month("07-projects/x/history/README.md"));
        assert!(!is_month("07-projects/x/notes/2026-09.md"));
        assert!(!is_month("07-projects/x/history/2026-9.md"));
    }

    #[test]
    fn links_are_added_once_as_the_workspace_tool_writes_them() {
        let b = "# B\n\n## Session history\n\n### 2026-09-01 — a\n";
        let once = with_pointer(b);
        assert_eq!(
            once,
            format!("# B\n\n## Session history\n\n{POINTER}\n\n### 2026-09-01 — a\n")
        );
        assert_eq!(with_pointer(&once), once, "a fixed point");
        assert_eq!(
            with_pointer("# B\n\nno history\n"),
            format!("# B\n\nno history\n\n## History\n\n{POINTER}\n")
        );
        let m = "# History, 2026-09\n\n_Moved here._\n\n### 2026-09-01 — a\n";
        let nav = with_nav(m);
        assert_eq!(
            nav,
            format!("# History, 2026-09\n\n{NAV}\n\n_Moved here._\n\n### 2026-09-01 — a\n")
        );
        assert_eq!(with_nav(&nav), nav, "a fixed point");
    }

    #[test]
    fn a_hand_moved_history_gets_its_links_and_index() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        let dir = r.join("07-projects/x/history");
        std::fs::create_dir_all(&dir).unwrap();
        let baton_text = "# B\n\n### Live handoff\n\n- **Next action**: x\n\n## Session history\n\n- **2026-10-01** — kept\n";
        std::fs::write(r.join("07-projects/x/SESSION-STATE.md"), baton_text).unwrap();
        std::fs::write(
            dir.join("2026-09.md"),
            "# History, 2026-09\n\n### 2026-09-02 — moved by hand\n\nx\n",
        )
        .unwrap();
        let out = links(r, "07-projects/x/SESSION-STATE.md", baton_text);
        assert_eq!(out.len(), 3, "{:?}", out.keys().collect::<Vec<_>>());
        assert!(out["07-projects/x/SESSION-STATE.md"].contains(POINTER));
        assert!(out["07-projects/x/history/2026-09.md"].contains(NAV));
        assert!(out["07-projects/x/history/README.md"].contains("- 2026-09-02 — moved by hand"));
        // Written, nothing is left to do.
        for (p, text) in &out {
            std::fs::write(r.join(p), text).unwrap();
        }
        let now = std::fs::read_to_string(r.join("07-projects/x/SESSION-STATE.md")).unwrap();
        assert!(links(r, "07-projects/x/SESSION-STATE.md", &now).is_empty());
        // No month files: nothing to link.
        assert!(links(r, "07-projects/y/SESSION-STATE.md", baton_text).is_empty());
    }

    /// The workspace's `build-history-index.py` and this write the same index, byte for byte:
    /// `SY_LIVE_ROOT=<workspace> cargo test -p sy-check live_index -- --ignored`.
    #[test]
    #[ignore]
    fn live_index_matches_the_workspace_tool() {
        let Some(root) = std::env::var_os("SY_LIVE_ROOT").map(std::path::PathBuf::from) else {
            return;
        };
        // Every baton under 07-projects, scoped ones too: after the workspace tool has run, the
        // engine has nothing to write — the same pointer, back-links and index, byte for byte.
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.file_name().is_some_and(|n| n == "SESSION-STATE.md") {
                    out.push(p);
                }
            }
        }
        let mut found = Vec::new();
        walk(&root.join("07-projects"), &mut found);
        let mut compared = 0;
        for path in found {
            let rel = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if !is_baton(&rel) || !root.join(history_dir(&rel)).join("README.md").is_file() {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let stale = links(&root, &rel, &text);
            assert!(
                stale.is_empty(),
                "{rel}: {:?}",
                stale.keys().collect::<Vec<_>>()
            );
            compared += 1;
        }
        assert!(compared > 0, "no history indexes found");
        println!("{compared} indexes identical");
    }

    #[test]
    fn nothing_to_move_leaves_the_baton_alone() {
        let t = baton("- **Next action**: ship\n", "### 2026-10-01 — one\n\nx\n");
        let s = split(&t);
        assert_eq!(s.moved, 0);
        assert_eq!(s.baton, t);
    }

    #[test]
    fn a_month_file_takes_new_entries_once() {
        let first = month_file(None, "2026-09", &["### 2026-09-02 — b\n\nx\n".to_owned()]);
        assert!(first.starts_with("# History, 2026-09\n"));
        let again = month_file(
            Some(&first),
            "2026-09",
            &[
                "### 2026-09-02 — b\n\nx\n".to_owned(),
                "### 2026-09-01 — a\n\ny\n".to_owned(),
            ],
        );
        assert_eq!(again.matches("— b").count(), 1);
        assert!(again.contains("### 2026-09-01 — a"));
    }

    #[test]
    fn the_split_text_keeps_every_word() {
        let mut h = String::new();
        for d in 1..=9 {
            h.push_str(&format!("### 2026-07-{d:02} — t{d}\n\nword{d}\n\n"));
        }
        let t = baton("- **Inbound 2026-07-20 · x — merged**: wordX\n", &h);
        let s = split(&t);
        let joined: String = s
            .months
            .values()
            .flatten()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
            + &s.baton;
        for d in 1..=9 {
            assert!(joined.contains(&format!("word{d}")), "word{d}");
        }
        assert!(joined.contains("wordX"));
    }
}
