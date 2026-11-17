//! Open decisions, phase A0 (plan 14): each project's questions waiting on a person, kept in a plain
//! file beside its baton (`asks.md`) instead of a paragraph in the baton.
//!
//! - **The file** is task-list markdown, in the checklist's style (plan 13 §4). Synapse's fields sit
//!   in one HTML comment per ask, which may run onto the indented lines below it:
//!
//!   ```markdown
//!   - [ ] Where are updates published? <a name="a-updates"></a>
//!     <!-- sy:ask id=a-updates kind=decide who=sean since=2026-10-18 blocks=i-updater
//!          options="public releases repo | Cloudflare bucket" rec="public releases repo" -->
//!   ```
//!
//! - **Four kinds** (§2): `decide` (a choice that ends in a D-number), `answer` (a fact, a go or a
//!   sign-off), `do` (a task with a real output) and `wait` (on someone outside).
//! - **An answer is quoted word for word**, with who gave it, how it arrived and when (§4.1). Only
//!   the ask's `who` may answer or drop it (Q4). Every change is a proposal, never a silent edit.
//! - **References** (plan 14 §12.5): every markdown link in the question, and any more in a
//!   `refs="path#anchor | path"` field. A workspace or repo file opens in place at its anchor; a web
//!   link stays external. [`check_refs`] reports a file that isn't there or an anchor it lacks.
//! - **Order** (§12.4): an ask sits above the first item it `blocks`; one that blocks nothing open
//!   goes at the end of its goal (`goal=`), as [`crate::order`] places it.
//! - Inside a quoted value, `&`, `"`, `<` and `>` are written as HTML entities, so an answer can hold
//!   any words without ending its comment.
//! - **Copies** (§6, phase A3) are off until the header names a tracker:
//!   `<!-- sy:asks copies="github:owner/name" logins="sean=snds" -->`. An ask's copy is its `copy=`
//!   link; [`crate::copies`] makes and reads them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::work::{Problem, WorkList, clean_title, fields, slug, unique, valid_id};

/// The asks file's name, beside the project's baton.
pub const ASKS: &str = "asks.md";
/// The kinds an ask can be.
pub const KINDS: [&str; 4] = ["decide", "answer", "do", "wait"];
/// An open ask older than this many days is flagged as stale.
pub const STALE_DAYS: i64 = 14;
/// An answered or dropped ask older than this many days is ready to move to `history/` (§4.2).
pub const KEEP_DAYS: i64 = 30;
/// The view in a baton that shows the open asks (§5), in place of its Open decisions field.
pub const ASKS_VIEW: &str = "open-asks";
/// How many asks the view shows (Sean, 2026-10-28).
pub const ASKS_SHOWN: usize = 7;

/// The order fields are written in; any others follow, as they were.
const ORDER: [&str; 18] = [
    "id", "kind", "status", "who", "since", "from", "blocks", "goal", "refs", "options", "rec",
    "answer", "by", "via", "answered", "decision", "reason", "copy",
];
/// Fields that get a line of their own when written, since they hold sentences.
const LONG: [&str; 4] = ["options", "rec", "answer", "reason"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Ask {
    pub id: Option<String>,
    pub question: String,
    /// `decide`, `answer`, `do` or `wait`.
    pub kind: String,
    /// `open`, `answered`, `done` (a do or wait ask that's closed) or `dropped`.
    pub status: String,
    /// Who must answer it; for `wait`, the outside party.
    pub who: Option<String>,
    /// The date it was asked, `YYYY-MM-DD`.
    pub since: Option<String>,
    /// The session or agent that asked.
    pub from: Option<String>,
    /// Work items it holds up.
    pub blocks: Vec<String>,
    /// The goal it belongs to when it blocks nothing open, so it sits at that goal's end.
    pub goal: Option<String>,
    /// What it's about: the question's links, then its `refs`, each once, as written
    /// (`path#anchor`, `#anchor` in the asks file itself, or a web address).
    pub refs: Vec<String>,
    pub options: Vec<String>,
    pub rec: Option<String>,
    /// The answer, word for word.
    pub answer: Option<String>,
    pub by: Option<String>,
    pub via: Option<String>,
    /// The date it was answered, done or dropped.
    pub answered: Option<String>,
    /// Why it was dropped.
    pub reason: Option<String>,
    /// The decision its answer became, such as `D156` (§4.1).
    pub decision: Option<String>,
    /// Its copy in a tracker, when copies are on (§6): a Discussions thread or an issue.
    pub copy: Option<String>,
    /// Its first line in the file, from 1.
    pub line: usize,
    /// How many lines it takes.
    #[serde(skip)]
    #[ts(skip)]
    pub lines: usize,
    /// Days since it was asked, when `since` is a date.
    #[ts(type = "number | null")]
    pub age_days: Option<i64>,
    #[serde(skip)]
    #[ts(skip)]
    fields: BTreeMap<String, String>,
}

impl Ask {
    pub fn open(&self) -> bool {
        self.status == "open"
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Asks {
    /// The file's path in the workspace.
    pub from: String,
    /// In the file's order.
    pub asks: Vec<Ask>,
    pub problems: Vec<Problem>,
    /// Where a decide answer's row goes, as the file's header names it
    /// (`<!-- sy:asks decisions="…" -->`): a path in the workspace, or `checkout:<path>` for a file
    /// in the project's repository.
    pub decisions: Option<String>,
    /// The tracker its asks are copied to (§6), as the header names it: `github:owner/name`. None
    /// means copies are off, the default.
    pub copies: Option<String>,
    /// Each `who`'s login on that tracker, from the header's `logins="sean=snds | …"`. A `who` with
    /// no entry is taken to be the login itself.
    pub logins: BTreeMap<String, String>,
}

impl Asks {
    pub fn get(&self, id: &str) -> Option<&Ask> {
        self.asks.iter().find(|a| a.id.as_deref() == Some(id))
    }
}

// ------------------------------------------------------------------ reading

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Days since 1970-01-01 for a `YYYY-MM-DD` date (H. Hinnant's days-from-civil).
fn day_number(date: &str) -> Option<i64> {
    let mut parts = date.get(..10)?.split('-');
    let (y, m, d): (i64, i64, i64) = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    if date.len() < 10 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

fn days_between(from: &str, to: &str) -> Option<i64> {
    Some(day_number(to)? - day_number(from)?)
}

/// Reads an asks file. `today` (`YYYY-MM-DD`) dates each ask's age. Lines that aren't asks are
/// left alone.
pub fn parse(text: &str, from: &str, today: &str) -> Asks {
    let lines: Vec<&str> = text.lines().collect();
    let mut asks = Vec::new();
    let mut problems = Vec::new();
    let mut n = 0;
    while n < lines.len() {
        let t = lines[n].trim_start();
        let Some(rest) = t.strip_prefix("- [").or_else(|| t.strip_prefix("* [")) else {
            n += 1;
            continue;
        };
        let mut chars = rest.chars();
        let (Some(mark), Some(']')) = (chars.next(), chars.next()) else {
            n += 1;
            continue;
        };
        let body = chars.as_str();
        // The comment starts on this line, or on the indented line just below it.
        let (question, mut comment, mut end) = match body.find("<!-- sy:ask") {
            Some(at) => (&body[..at], body[at..].to_owned(), n),
            None => match lines.get(n + 1).map(|l| l.trim_start()) {
                Some(next) if next.starts_with("<!-- sy:ask") => (body, next.to_owned(), n + 1),
                _ => (body, String::new(), n),
            },
        };
        if !comment.is_empty() {
            while !comment.contains("-->") && end + 1 < lines.len() {
                end += 1;
                comment.push(' ');
                comment.push_str(lines[end].trim());
            }
        }
        if comment.is_empty() {
            // A task line with no ask comment isn't an ask; leave it be.
            n += 1;
            continue;
        }
        let inner = comment
            .trim_start_matches("<!-- sy:ask")
            .split("-->")
            .next()
            .unwrap_or("");
        let raw = fields(inner);
        let f: BTreeMap<String, String> =
            raw.iter().map(|(k, v)| (k.clone(), unescape(v))).collect();
        let checked = matches!(mark, 'x' | 'X');
        let kind = f.get("kind").cloned().unwrap_or_default();
        let status = match (f.get("status").map(String::as_str), checked) {
            (Some("dropped"), _) => "dropped",
            (_, true) if matches!(kind.as_str(), "do" | "wait") => "done",
            (_, true) => "answered",
            _ => "open",
        };
        let list = |k: &str, sep: char| -> Vec<String> {
            f.get(k)
                .map(|v| {
                    v.split(sep)
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        let since = f.get("since").cloned();
        asks.push(Ask {
            id: f.get("id").cloned(),
            question: clean_title(question),
            kind,
            status: status.to_owned(),
            who: f.get("who").cloned(),
            age_days: since.as_deref().and_then(|s| days_between(s, today)),
            since,
            from: f.get("from").cloned(),
            blocks: list("blocks", ','),
            goal: f.get("goal").cloned(),
            refs: {
                let mut r = links_in(question);
                for x in list("refs", '|') {
                    if !r.contains(&x) {
                        r.push(x);
                    }
                }
                r
            },
            options: list("options", '|'),
            rec: f.get("rec").cloned(),
            answer: f.get("answer").cloned(),
            by: f.get("by").cloned(),
            via: f.get("via").cloned(),
            answered: f.get("answered").cloned(),
            reason: f.get("reason").cloned(),
            decision: f.get("decision").cloned(),
            copy: f.get("copy").cloned(),
            line: n + 1,
            lines: end - n + 1,
            fields: f,
        });
        n = end + 1;
    }
    let header: BTreeMap<String, String> = lines
        .iter()
        .find_map(|l| {
            let inner = l.trim().strip_prefix("<!-- sy:asks")?;
            Some(fields(inner.split("-->").next().unwrap_or("")))
        })
        .unwrap_or_default()
        .into_iter()
        .map(|(k, v)| (k, unescape(&v)))
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let logins = header
        .get("logins")
        .map(|v| {
            v.split('|')
                .filter_map(|pair| {
                    let (who, login) = pair.split_once('=')?;
                    let (who, login) = (who.trim(), login.trim().trim_start_matches('@'));
                    (!who.is_empty() && !login.is_empty())
                        .then(|| (who.to_owned(), login.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut out = Asks {
        from: from.to_owned(),
        asks,
        problems: Vec::new(),
        decisions: header.get("decisions").cloned(),
        copies: header.get("copies").cloned(),
        logins,
    };
    problems.extend(problems_in(&out, today));
    out.problems = problems;
    out
}

/// What's wrong with the file: repeated or missing ids, unknown kinds, no one to answer, missing
/// or stale dates, answers without words, drops without reasons.
fn problems_in(asks: &Asks, today: &str) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut p = |level: &str, what: String| {
        out.push(Problem {
            level: level.into(),
            what,
        })
    };
    let mut seen = BTreeSet::new();
    for a in &asks.asks {
        let name = match &a.id {
            Some(id) => id.clone(),
            None => format!("line {}", a.line),
        };
        match &a.id {
            Some(id) if !seen.insert(id.clone()) => {
                p("error", format!("{id} is used by more than one ask"));
            }
            Some(id) if !valid_id(id) => {
                p(
                    "error",
                    format!("{id}: an id is letters, digits and dashes"),
                );
            }
            None => p("error", format!("{name}: the ask has no id")),
            _ => {}
        }
        if !KINDS.contains(&a.kind.as_str()) {
            p(
                "error",
                format!(
                    "{name}: kind {:?} isn't one of {}",
                    a.kind,
                    KINDS.join(", ")
                ),
            );
        }
        if a.who.as_deref().is_none_or(str::is_empty) {
            p(
                "warning",
                format!("{name}: no one is named to answer it (who=)"),
            );
        }
        match &a.since {
            None => p("warning", format!("{name}: no date it was asked (since=)")),
            Some(s) if day_number(s).is_none() => {
                p(
                    "warning",
                    format!("{name}: since={s} isn't a YYYY-MM-DD date"),
                );
            }
            _ => {}
        }
        match a.status.as_str() {
            "open" => {
                if let Some(age) = a.age_days
                    && age > STALE_DAYS
                {
                    p(
                        "warning",
                        format!("{name}: open for {age} days, more than {STALE_DAYS}"),
                    );
                }
                if a.kind == "decide" && a.options.is_empty() {
                    p("note", format!("{name}: a decision with no options listed"));
                }
            }
            "answered" if a.answer.as_deref().is_none_or(str::is_empty) => {
                p(
                    "error",
                    format!("{name}: checked as answered, but no answer is recorded"),
                );
            }
            "dropped" if a.reason.as_deref().is_none_or(str::is_empty) => {
                p("error", format!("{name}: dropped with no reason"));
            }
            _ => {}
        }
        if !a.open()
            && let Some(age) = a.answered.as_deref().and_then(|d| days_between(d, today))
            && age > KEEP_DAYS
        {
            p(
                "note",
                format!("{name}: closed {age} days ago; ready to move to history (§4.2)"),
            );
        }
    }
    out
}

/// Problems with the asks against the project's work list: a `blocks` that names no item.
pub fn check_blocks(asks: &Asks, work: &WorkList) -> Vec<Problem> {
    let items: BTreeSet<&str> = work.items.iter().filter_map(|i| i.id.as_deref()).collect();
    asks.asks
        .iter()
        .flat_map(|a| {
            a.blocks
                .iter()
                .filter(|b| !items.contains(b.as_str()))
                .map(move |b| Problem {
                    level: "warning".into(),
                    what: format!(
                        "{}: blocks {b}, which isn't an item in {}",
                        a.id.as_deref().unwrap_or("an ask"),
                        work.from
                    ),
                })
        })
        .collect()
}

// ------------------------------------------------------------------ references

/// The targets of a text's markdown links, `[words](target)`, each once.
pub fn links_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        let Some(end) = rest.find(')') else { break };
        let target = rest[..end].trim();
        // A link may carry a title: `(path "title")`.
        let target = target.split_whitespace().next().unwrap_or("");
        if !target.is_empty() && !out.iter().any(|t| t == target) {
            out.push(target.to_owned());
        }
        rest = &rest[end..];
    }
    out
}

/// Whether a reference is a web address (or mail), which stays outside the app.
pub fn is_web(r: &str) -> bool {
    r.contains("://") || r.starts_with("mailto:")
}

/// A reference's file and anchor: `docs/a.md#six` is (`docs/a.md`, `six`). The file is empty for
/// an anchor in the asks file itself.
pub fn split_ref(r: &str) -> (&str, Option<&str>) {
    match r.split_once('#') {
        Some((f, a)) if !a.is_empty() => (f, Some(a)),
        Some((f, _)) => (f, None),
        None => (r, None),
    }
}

/// A heading's anchor as GitHub makes it: lower case, punctuation dropped, each space a dash.
pub fn heading_anchor(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// Whether a markdown file has this anchor: a heading's, an `<a name>` or an `id`.
pub fn has_anchor(text: &str, anchor: &str) -> bool {
    anchor_line(text, anchor).is_some()
}

/// The line (from 1) where a markdown file has this anchor, or none.
pub fn anchor_line(text: &str, anchor: &str) -> Option<usize> {
    let want = anchor.to_lowercase();
    let mut fenced = false;
    for (n, l) in text.lines().enumerate() {
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if t.starts_with('#') {
            let h = t.trim_start_matches('#');
            if (h.is_empty() || h.starts_with(' ')) && heading_anchor(&strip_tags(h)) == want {
                return Some(n + 1);
            }
        }
        for key in ["name=\"", "id=\""] {
            let mut rest = l;
            while let Some(at) = rest.find(key) {
                rest = &rest[at + key.len()..];
                if rest
                    .split('"')
                    .next()
                    .is_some_and(|v| v.eq_ignore_ascii_case(anchor))
                {
                    return Some(n + 1);
                }
            }
        }
    }
    None
}

/// A heading's words without inline HTML, such as an `<a name>` placed in it.
fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// Problems with the asks' references: a file that isn't there, or an anchor it lacks. `read`
/// finds a reference's file (as written, or the asks file itself for an empty path) and returns
/// its text. Web links aren't checked; answered and dropped asks aren't either.
pub fn check_refs(asks: &Asks, read: impl Fn(&str) -> Option<String>) -> Vec<Problem> {
    let own = asks.from.rsplit('/').next().unwrap_or(ASKS);
    let mut out = Vec::new();
    for a in asks.asks.iter().filter(|a| a.open()) {
        let name = a.id.clone().unwrap_or_else(|| format!("line {}", a.line));
        for r in a.refs.iter().filter(|r| !is_web(r)) {
            let (file, anchor) = split_ref(r);
            let file = if file.is_empty() { own } else { file };
            match read(file) {
                None => out.push(Problem {
                    level: "warning".into(),
                    what: format!("{name}: refers to {file}, which isn't there"),
                }),
                Some(text) => {
                    if let Some(anchor) = anchor
                        && !has_anchor(&text, anchor)
                    {
                        out.push(Problem {
                            level: "warning".into(),
                            what: format!("{name}: {file} has no anchor #{anchor}"),
                        });
                    }
                }
            }
        }
    }
    out
}

/// Every check on a project's asks file beyond its own: `blocks` against the checklist, and each
/// reference against the files it names, beside the asks file, in the workspace or in a checkout.
pub fn check_all(asks: &Asks, root: &Path, baton: &str) -> Vec<Problem> {
    let mut out = Vec::new();
    let checklist = crate::work::checklist_path(baton);
    if let Ok(t) = std::fs::read_to_string(root.join(&checklist)) {
        let work = crate::work::parse(&t, &checklist);
        if !work.items.is_empty() {
            out.extend(check_blocks(asks, &work));
        }
    }
    let checkouts = crate::home::project_checkouts(root, baton);
    out.extend(check_refs(asks, |file| {
        let f = crate::home::find_ref(root, &asks.from, &checkouts, file)?;
        crate::home::read_found(root, &f)
    }));
    out
}

// ------------------------------------------------------------------ writing

/// An ask's lines: the question, then its comment, long fields each on a line of their own.
fn render(question: &str, done: bool, f: &BTreeMap<String, String>) -> Vec<String> {
    let id = f.get("id").map(String::as_str).unwrap_or("");
    let value = |k: &str, v: &str| {
        let simple = !v.is_empty()
            && !v.contains(char::is_whitespace)
            && !v.contains(['"', '<', '>', '&', '|']);
        if simple && !LONG.contains(&k) {
            format!("{k}={v}")
        } else {
            format!("{k}=\"{}\"", escape(v))
        }
    };
    let keys: Vec<&str> = ORDER
        .iter()
        .copied()
        .filter(|k| f.contains_key(*k))
        .chain(f.keys().map(String::as_str).filter(|k| !ORDER.contains(k)))
        .collect();
    let short: Vec<String> = keys
        .iter()
        .filter(|k| !LONG.contains(k))
        .map(|k| value(k, &f[*k]))
        .collect();
    let long: Vec<String> = keys
        .iter()
        .filter(|k| LONG.contains(k))
        .map(|k| value(k, &f[*k]))
        .collect();
    let mark = if done { 'x' } else { ' ' };
    let mut out = vec![format!("- [{mark}] {question} <a name=\"{id}\"></a>")];
    let mut comment = format!("  <!-- sy:ask {}", short.join(" "));
    for l in long {
        out.push(comment);
        comment = format!("       {l}");
    }
    comment.push_str(" -->");
    out.push(comment);
    out
}

/// A new ask for the file.
#[derive(Debug, Clone, Default)]
pub struct NewAsk {
    pub question: String,
    /// Made from the question when none is given.
    pub id: Option<String>,
    pub kind: String,
    pub who: String,
    pub from: Option<String>,
    pub blocks: Vec<String>,
    /// Docs it's about beyond the question's own links: `path#anchor`.
    pub refs: Vec<String>,
    pub options: Vec<String>,
    pub rec: Option<String>,
}

fn one_line(what: &str, s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() || s.contains('\n') || s.contains("<!--") || s.contains("-->") {
        return Err(format!("{what} is one plain line"));
    }
    Ok(s.to_owned())
}

/// The file with a new ask at its end, and the ask's id. A new file starts with a title.
pub fn add(
    text: &str,
    project: &str,
    new: &NewAsk,
    today: &str,
) -> Result<(String, String), String> {
    let question = one_line("a question", &new.question)?;
    if !KINDS.contains(&new.kind.as_str()) {
        return Err(format!(
            "kind {:?} isn't one of {}",
            new.kind,
            KINDS.join(", ")
        ));
    }
    let who = one_line("who answers", &new.who)?;
    if who.contains(char::is_whitespace) {
        return Err("who answers is one name, such as sean".to_owned());
    }
    let asks = parse(text, ASKS, today);
    if let Some(p) = asks.problems.iter().find(|p| p.level == "error") {
        return Err(format!("fix {ASKS} first: {}", p.what));
    }
    let taken: BTreeSet<String> = asks.asks.iter().filter_map(|a| a.id.clone()).collect();
    let id = match &new.id {
        Some(id) if taken.contains(id) => return Err(format!("{id} is already an ask")),
        Some(id) if !valid_id(id) => {
            return Err(format!("{id}: an id is letters, digits and dashes"));
        }
        Some(id) => id.clone(),
        None => unique(slug("a", &question), &taken),
    };
    let mut f = BTreeMap::new();
    f.insert("id".to_owned(), id.clone());
    f.insert("kind".to_owned(), new.kind.clone());
    f.insert("who".to_owned(), who);
    f.insert("since".to_owned(), today.to_owned());
    if let Some(from) = &new.from {
        f.insert("from".to_owned(), one_line("from", from)?);
    }
    if !new.blocks.is_empty() {
        f.insert("blocks".to_owned(), new.blocks.join(","));
    }
    if !new.refs.is_empty() {
        let refs: Result<Vec<String>, String> = new
            .refs
            .iter()
            .map(|r| one_line("a reference", r))
            .collect();
        let refs = refs?;
        if let Some(r) = refs.iter().find(|r| r.contains('|')) {
            return Err(format!("{r}: a reference has no |"));
        }
        f.insert("refs".to_owned(), refs.join(" | "));
    }
    if !new.options.is_empty() {
        let options: Result<Vec<String>, String> = new
            .options
            .iter()
            .map(|o| one_line("an option", o))
            .collect();
        f.insert("options".to_owned(), options?.join(" | "));
    }
    if let Some(r) = &new.rec {
        f.insert("rec".to_owned(), one_line("a recommendation", r)?);
    }
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = if text.trim().is_empty() {
        format!("# Asks — {project}{ending}{ending}")
    } else {
        let mut t = text.to_owned();
        if !t.ends_with('\n') {
            t.push_str(ending);
        }
        t
    };
    for l in render(&question, false, &f) {
        out.push_str(&l);
        out.push_str(ending);
    }
    Ok((out, id))
}

/// The file with one ask's lines replaced.
fn replace(text: &str, ask: &Ask, new_lines: &[String]) -> String {
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::new();
    for (n, l) in lines.iter().enumerate() {
        if n + 1 == ask.line {
            for nl in new_lines {
                out.push_str(nl);
                out.push_str(ending);
            }
        }
        if n + 1 >= ask.line && n + 1 < ask.line + ask.lines {
            continue;
        }
        out.push_str(l);
    }
    out
}

/// The open ask, for answering or dropping, checked against who may close it.
fn closable<'a>(asks: &'a Asks, id: &str, by: &str) -> Result<&'a Ask, String> {
    let ask = asks
        .get(id)
        .ok_or_else(|| format!("{id} isn't an ask in {}", asks.from))?;
    if !ask.open() {
        return Err(format!("{id} is already {}", ask.status));
    }
    match &ask.who {
        Some(who) if who == by => Ok(ask),
        Some(who) => Err(format!(
            "{id} is {who}'s to answer, not {by}'s. An agent records {who}'s own words with \
             --by {who} and says where they came from with --via (plan 14 Q4)"
        )),
        None => Err(format!("{id} names no one to answer it; add who= first")),
    }
}

/// How an answer arrives: who gave it, how it reached the file, and when.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The words, quoted as given.
    pub words: String,
    pub by: String,
    /// `app`, `cli`, `session:<id>`, `github`; plain words otherwise.
    pub via: String,
}

/// The file with an ask answered: checked, its words quoted, with who, how and when.
pub fn answer(text: &str, id: &str, a: &Answer, today: &str) -> Result<String, String> {
    answer_as(text, id, a, None, today)
}

/// `answer`, noting the decision the answer became.
pub fn answer_as(
    text: &str,
    id: &str,
    a: &Answer,
    decision: Option<&str>,
    today: &str,
) -> Result<String, String> {
    let asks = parse(text, ASKS, today);
    let ask = closable(&asks, id, &a.by)?;
    let words = a.words.trim();
    if words.is_empty() || words.contains("\n\n") {
        return Err("an answer is its words, one paragraph".to_owned());
    }
    let mut f = ask.fields.clone();
    f.insert("answer".to_owned(), words.replace(['\r', '\n'], " "));
    f.insert("by".to_owned(), a.by.clone());
    f.insert("via".to_owned(), one_line("via", &a.via)?);
    f.insert("answered".to_owned(), today.to_owned());
    if let Some(d) = decision {
        f.insert("decision".to_owned(), d.to_owned());
    }
    Ok(replace(text, ask, &render(&ask.question, true, &f)))
}

/// The file with an ask dropped, with its reason. Nothing leaves the file without one.
pub fn drop_ask(
    text: &str,
    id: &str,
    reason: &str,
    by: &str,
    today: &str,
) -> Result<String, String> {
    let asks = parse(text, ASKS, today);
    let ask = closable(&asks, id, by)?;
    let mut f = ask.fields.clone();
    f.insert("status".to_owned(), "dropped".to_owned());
    f.insert("reason".to_owned(), one_line("a reason", reason)?);
    f.insert("by".to_owned(), by.to_owned());
    f.insert("answered".to_owned(), today.to_owned());
    Ok(replace(text, ask, &render(&ask.question, false, &f)))
}

/// The file with an ask's tracker copy linked (§6). Only a web link, and only once.
pub fn set_copy(text: &str, id: &str, url: &str, today: &str) -> Result<String, String> {
    let asks = parse(text, ASKS, today);
    let ask = asks
        .get(id)
        .ok_or_else(|| format!("{id} isn't an ask in {}", asks.from))?;
    if !is_web(url) {
        return Err(format!("a copy is a web link, not {url}"));
    }
    if let Some(had) = &ask.copy {
        return Err(format!("{id} already has its copy: {had}"));
    }
    let mut f = ask.fields.clone();
    f.insert("copy".to_owned(), one_line("a copy's link", url)?);
    Ok(replace(
        text,
        ask,
        &render(&ask.question, !ask.open() && ask.status != "dropped", &f),
    ))
}

// ------------------------------------------------------------------ proposals

/// The project's asks file in the workspace, beside its baton.
pub fn asks_path(baton: &str) -> String {
    match baton.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{ASKS}"),
        None => ASKS.to_owned(),
    }
}

/// The asks file's text, or empty when there's none yet.
pub fn read(root: &Path, baton: &str) -> Result<String, String> {
    let rel = asks_path(baton);
    let path = sy_write::proposal::inside(root, &rel).map_err(|e| e.to_string())?;
    match std::fs::read(&path) {
        Ok(b) => String::from_utf8(b).map_err(|_| format!("{rel}: not UTF-8")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{rel}: {e}")),
    }
}

fn proposal(
    root: &Path,
    baton: &str,
    title: String,
    why: String,
    change: impl FnOnce(&str) -> Result<String, String>,
) -> Result<sy_write::Proposal, String> {
    let rel = asks_path(baton);
    let before = read(root, baton)?;
    let after = change(&before)?;
    Ok(sy_write::Proposal {
        title,
        why,
        changes: vec![sy_write::Change::new(
            &rel,
            before.into_bytes(),
            after.into_bytes(),
        )],
    })
}

/// A proposal that files a new ask.
pub fn propose_add(
    root: &Path,
    baton: &str,
    project: &str,
    new: &NewAsk,
    today: &str,
) -> Result<(sy_write::Proposal, String), String> {
    let mut id = String::new();
    let p = proposal(
        root,
        baton,
        String::new(),
        format!(
            "asked: \"{}\" ({}, for {}; plan 14 §4)",
            new.question.trim(),
            new.kind,
            new.who.trim()
        ),
        |text| {
            let (after, made) = add(text, project, new, today)?;
            id = made;
            Ok(after)
        },
    )?;
    let rel = asks_path(baton);
    Ok((
        sy_write::Proposal {
            title: format!("Add {id} to {rel}"),
            ..p
        },
        id,
    ))
}

/// A proposal that records an answer.
pub fn propose_answer(
    root: &Path,
    baton: &str,
    id: &str,
    a: &Answer,
    today: &str,
) -> Result<sy_write::Proposal, String> {
    proposal(
        root,
        baton,
        format!("Answer {id} in {}", asks_path(baton)),
        format!(
            "answered by {} via {}, quoted word for word (plan 14 §4.1)",
            a.by, a.via
        ),
        |text| answer(text, id, a, today),
    )
}

/// A proposal that drops an ask, with its reason.
pub fn propose_drop(
    root: &Path,
    baton: &str,
    id: &str,
    reason: &str,
    by: &str,
    today: &str,
) -> Result<sy_write::Proposal, String> {
    proposal(
        root,
        baton,
        format!("Drop {id} in {}", asks_path(baton)),
        format!("dropped by {by}: \"{}\" (plan 14 §4.1)", reason.trim()),
        |text| drop_ask(text, id, reason, by, today),
    )
}

// ------------------------------------------------------------------ the baton's view

/// The open asks that need a person, in the view's order: those that block work first, then the
/// oldest. A `wait` ask is on someone outside, so it isn't shown.
pub fn needing(asks: &Asks) -> Vec<&Ask> {
    let mut v: Vec<&Ask> = asks
        .asks
        .iter()
        .filter(|a| a.open() && a.kind != "wait")
        .collect();
    // Stable: equal asks keep the file's order. An ask with no date sorts after dated ones.
    v.sort_by_key(|a| {
        (
            a.blocks.is_empty(),
            a.since.as_deref().and_then(day_number).unwrap_or(i64::MAX),
        )
    });
    v
}

/// The lines of the baton's open-asks view: up to seven asks, each one line linking to its line in
/// the asks file, then how many more there are.
pub fn open_lines(asks: &Asks, file: &str) -> String {
    let all = needing(asks);
    let mut out: Vec<String> = all
        .iter()
        .take(ASKS_SHOWN)
        .map(|a| {
            let mut facts = vec![a.kind.clone()];
            if let Some(w) = &a.who {
                facts.push(format!("for {w}"));
            }
            if let Some(d) = a.age_days {
                facts.push(match d {
                    0 => "asked today".to_owned(),
                    1 => "1 day".to_owned(),
                    d => format!("{d} days"),
                });
            }
            if !a.blocks.is_empty() {
                facts.push(format!("blocks {}", a.blocks.join(", ")));
            }
            let q = a.question.replace(['[', ']'], "");
            match &a.id {
                Some(id) => format!("- [{q}]({file}#{id}) — {}", facts.join(" · ")),
                None => format!("- {q} — {}", facts.join(" · ")),
            }
        })
        .collect();
    let more = all.len().saturating_sub(ASKS_SHOWN);
    if more > 0 {
        out.push(format!("- …and {more} more in [{file}]({file})"));
    }
    let waiting = asks
        .asks
        .iter()
        .filter(|a| a.open() && a.kind == "wait")
        .count();
    if waiting > 0 {
        out.push(format!(
            "- {waiting} waiting on someone outside, in [{file}]({file})"
        ));
    }
    if all.is_empty() && waiting == 0 {
        out.push("- Nothing is waiting on an answer.".to_owned());
    }
    out.join("\n")
}

/// A proposal that brings the baton's open-asks view up to date, or none when it already is. The
/// baton needs the view's markers once, placed by a person where its Open decisions field was.
pub fn propose_view(
    root: &Path,
    baton: &str,
    today: &str,
) -> Result<Option<sy_write::Proposal>, String> {
    let text = std::fs::read_to_string(root.join(baton)).map_err(|e| format!("{baton}: {e}"))?;
    if !text.contains(&format!("<!-- sy:view {ASKS_VIEW} -->")) {
        return Err(format!(
            "{baton} has no open-asks view yet. Put these two lines where its open decisions \
             should show, once:\n<!-- sy:view {ASKS_VIEW} -->\n<!-- /sy:view -->"
        ));
    }
    let rel = asks_path(baton);
    let asks = parse(&read(root, baton)?, &rel, today);
    if let Some(p) = asks.problems.iter().find(|p| p.level == "error") {
        return Err(format!("fix {rel} first: {}", p.what));
    }
    let lines = open_lines(&asks, rel.rsplit('/').next().unwrap_or(ASKS));
    let rules = sy_write::linter::Rules::load(root);
    Ok(
        sy_write::set_view(root, baton, ASKS_VIEW, &lines, &rules)?.map(|c| sy_write::Proposal {
            title: format!("Update the open asks in {baton}"),
            why: "the asks file changed (plan 14 §5: the baton's open decisions are a view of it)"
                .to_owned(),
            changes: vec![c],
        }),
    )
}

// ------------------------------------------------------------------ a decision from an answer

/// One cell of a markdown table: no line breaks, and a `|` that can't end the cell.
fn cell(s: &str) -> String {
    s.replace(['\r', '\n'], " ").replace('|', "\\|")
}

/// The decision log's row for a decide ask's answer (§4.1), in its columns: ID, date, decision,
/// why, rejected. Options the answer doesn't name are listed as rejected.
pub fn decision_row(decision: &str, ask: &Ask, a: &Answer, today: &str) -> String {
    let anchor = decision.to_ascii_lowercase();
    let words = a.words.trim();
    let said = words.to_lowercase();
    let rejected: Vec<&str> = ask
        .options
        .iter()
        .map(String::as_str)
        .filter(|o| !said.contains(&o.to_lowercase()))
        .collect();
    let mut why = format!("Asked {}", ask.since.as_deref().unwrap_or("earlier"));
    if let Some(id) = &ask.id {
        why.push_str(&format!(" (ask `{id}`)"));
    }
    if let Some(r) = &ask.rec {
        why.push_str(&format!("; recommended: {r}"));
    }
    why.push('.');
    format!(
        "| {decision} <a name=\"{anchor}\"></a> | {today} | **Decided by {by} {today}, via {via}:** {q} \"{w}\" | {why} | {rej} |",
        by = cell(&a.by),
        via = cell(&a.via),
        q = if ask.question.ends_with('?') {
            cell(&ask.question)
        } else {
            format!("{}:", cell(&ask.question))
        },
        w = cell(words),
        why = cell(&why),
        rej = if rejected.is_empty() {
            "—".to_owned()
        } else {
            cell(&rejected.join("; "))
        },
    )
}

/// The decision log with a row added after its last decision row. Refuses a log with no table.
pub fn append_row(log: &str, row: &str) -> Result<String, String> {
    let lines: Vec<&str> = log.split_inclusive('\n').collect();
    let last = lines
        .iter()
        .rposition(|l| {
            l.trim_start()
                .strip_prefix('|')
                .map(str::trim_start)
                .is_some_and(|c| {
                    let t: String = c.chars().take_while(char::is_ascii_alphanumeric).collect();
                    let letters = t.chars().take_while(char::is_ascii_uppercase).count();
                    (1..=3).contains(&letters)
                        && t.len() > letters
                        && t[letters..].chars().all(|c| c.is_ascii_digit())
                })
        })
        .ok_or_else(|| "the decision log has no decision rows to follow".to_owned())?;
    let ending = if log.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::new();
    for (n, l) in lines.iter().enumerate() {
        out.push_str(l);
        if n == last {
            if !l.ends_with('\n') {
                out.push_str(ending);
            }
            out.push_str(row);
            out.push_str(ending);
        }
    }
    Ok(out)
}
