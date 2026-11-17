//! The work list, phase W2 (plan 13 §4): what a project is driving at and in what order, from its
//! tracker or, when it has none, Synapse's simple checklist.
//!
//! - **The checklist** is plain task-list markdown beside the baton (`checklist.md`). Synapse's
//!   fields sit in one HTML comment per item, so the file reads the same in Obsidian and on GitHub:
//!
//!   ```markdown
//!   ## Goal: Stage 3 exit tests pass <!-- sy:goal id=g-stage3 done="sy score passes C1–C12" -->
//!
//!   - [x] Snapshot importer <a name="i-snap"></a> <!-- sy:item id=i-snap pr=snds/synapse#5 -->
//!   - [ ] Library of finished skills <a name="i-lib"></a> <!-- sy:item id=i-lib needs=i-snap ask=sean -->
//!   ```
//!
//!   An item belongs to the goal heading above it unless it names another (`goal=`). Its status is
//!   the checkbox, or `status=doing|waiting|dropped`. A `needs` that isn't an item here (`bridge-v2`)
//!   is outside work the item waits on. `paths="app/src/**, crates/x"` names what it will change, so
//!   a session's claim on those paths shows on the asks that hold it up (plan 14 §12.4).
//! - **GitHub issues** are the list when the repo's tracker leads (P12): open issues oldest first,
//!   their dependencies from GitHub's own "blocked by" links and from "Blocked by #N" lines, and the
//!   pull requests that close them as evidence.
//! - **New items are placed by fixed rules** (§4.2): after what they need, before what needs them,
//!   then by goal order, then priority, then age. The result is a proposal, never a silent edit.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;

/// The checklist's file name, beside the project's baton.
pub const CHECKLIST: &str = "checklist.md";
/// The view in a baton that shows the next items (§4.3).
pub const NEXT_VIEW: &str = "next-items";
/// How many next items the view shows.
pub const NEXT_SHOWN: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Goal {
    pub id: String,
    pub title: String,
    /// Its done test, as written.
    pub done: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct WorkItem {
    /// `i-lib` in a checklist, `#12` on GitHub; none for a checklist line without one.
    pub id: Option<String>,
    pub title: String,
    /// `open`, `doing`, `waiting`, `done` or `dropped`.
    pub status: String,
    pub goal: Option<String>,
    pub needs: Vec<String>,
    /// Lower comes first; none sorts after any number.
    pub priority: Option<u32>,
    /// The pull request that is its evidence.
    pub pr: Option<String>,
    /// Who it waits on, such as `sean`.
    pub ask: Option<String>,
    /// Paths it will touch, as claim patterns (`app/src/**`), so a session's claim on them shows
    /// as a collision before the item starts (plan 14 §12.4).
    pub paths: Vec<String>,
    /// Where it opens: the issue on GitHub, or none for a checklist item.
    pub url: Option<String>,
    /// Its line in the checklist, from 1; zero for an issue.
    pub line: usize,
    /// What it still waits on: open items it needs, and outside work.
    pub blocked_by: Vec<String>,
    /// Whether it's among the next things to do: open, and nothing to wait on.
    pub next: bool,
    /// How many open items wait on it, directly or through others: its critical path.
    pub dependents: u32,
}

impl WorkItem {
    pub fn open(&self) -> bool {
        matches!(self.status.as_str(), "open" | "doing" | "waiting")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Problem {
    /// `error` (the order can't be worked out), `warning` or `note`.
    pub level: String,
    pub what: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct WorkList {
    /// `checklist` or `github`.
    pub source: String,
    /// The checklist's path in the workspace, or the GitHub repository.
    pub from: String,
    pub goals: Vec<Goal>,
    /// In order.
    pub items: Vec<WorkItem>,
    pub problems: Vec<Problem>,
}

impl WorkList {
    pub fn next(&self) -> impl Iterator<Item = &WorkItem> {
        self.items.iter().filter(|i| i.next)
    }
}

// ------------------------------------------------------------------ the checklist

/// `key=value` pairs in a `sy:item` or `sy:goal` comment; a value may be in double quotes.
pub(crate) fn fields(comment: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut rest = comment.trim();
    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else { break };
        let key = rest[..eq].trim().to_owned();
        rest = &rest[eq + 1..];
        let value;
        if let Some(r) = rest.strip_prefix('"') {
            let end = r.find('"').unwrap_or(r.len());
            value = r[..end].to_owned();
            rest = r.get(end + 1..).unwrap_or("");
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            value = rest[..end].to_owned();
            rest = &rest[end..];
        }
        if !key.is_empty() && !key.contains(char::is_whitespace) {
            out.insert(key, value);
        }
        rest = rest.trim_start();
    }
    out
}

/// The text before an HTML comment, and the comment's inside after `sy:<kind>`.
fn split_comment<'a>(line: &'a str, kind: &str) -> (&'a str, Option<&'a str>) {
    let marker = format!("<!-- sy:{kind}");
    match line.find(&marker) {
        Some(at) => {
            let inner = &line[at + marker.len()..];
            let end = inner.find("-->").unwrap_or(inner.len());
            (&line[..at], Some(&inner[..end]))
        }
        None => (line, None),
    }
}

/// A title without its `<a name>` anchor and trailing space.
pub(crate) fn clean_title(s: &str) -> String {
    let mut t = s.to_owned();
    while let Some(a) = t.find("<a name=") {
        let end = t[a..].find("</a>").map_or(t.len(), |e| a + e + 4);
        t.replace_range(a..end, "");
    }
    t.trim().to_owned()
}

/// Reads a checklist. Lines that aren't goal headings or task items are left alone.
pub fn parse(text: &str, from: &str) -> WorkList {
    let mut goals = Vec::new();
    let mut items = Vec::new();
    let mut problems = Vec::new();
    let mut current: Option<String> = None;
    for (n, line) in text.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with('#') {
            let heading = t.trim_start_matches('#').trim_start();
            if let Some(rest) = heading.strip_prefix("Goal:") {
                let (title, comment) = split_comment(rest, "goal");
                let f = comment.map(fields).unwrap_or_default();
                let title = clean_title(title);
                let id = f.get("id").cloned().unwrap_or_else(|| slug("g", &title));
                current = Some(id.clone());
                goals.push(Goal {
                    id,
                    title,
                    done: f.get("done").cloned(),
                });
            } else {
                current = None;
            }
            continue;
        }
        let Some(rest) = t.strip_prefix("- [").or_else(|| t.strip_prefix("* [")) else {
            continue;
        };
        let mut chars = rest.chars();
        let (Some(mark), Some(']')) = (chars.next(), chars.next()) else {
            continue;
        };
        let (title, comment) = split_comment(chars.as_str(), "item");
        let f = comment.map(fields).unwrap_or_default();
        let checked = matches!(mark, 'x' | 'X');
        let status = match (checked, f.get("status").map(String::as_str)) {
            (true, _) => "done",
            (false, Some(s @ ("doing" | "waiting" | "dropped"))) => s,
            _ => "open",
        };
        let list = |k: &str| {
            f.get(k)
                .map(|v| {
                    v.split(',')
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        if let Some(p) = f.get("priority")
            && p.parse::<u32>().is_err()
        {
            problems.push(Problem {
                level: "warning".into(),
                what: format!("line {}: priority {p} isn't a whole number", n + 1),
            });
        }
        items.push(WorkItem {
            id: f.get("id").cloned(),
            title: clean_title(title),
            status: status.to_owned(),
            goal: f.get("goal").cloned().or_else(|| current.clone()),
            needs: list("needs"),
            priority: f.get("priority").and_then(|p| p.parse().ok()),
            pr: f.get("pr").cloned(),
            ask: f.get("ask").cloned(),
            paths: list("paths"),
            url: None,
            line: n + 1,
            blocked_by: Vec::new(),
            next: false,
            dependents: 0,
        });
    }
    finish(WorkList {
        source: "checklist".into(),
        from: from.to_owned(),
        goals,
        items,
        problems,
    })
}

/// Works out what each item waits on, which are next, each one's critical path, and problems:
/// repeated ids, needs that loop, items listed before what they need, items with no id.
pub fn finish(mut w: WorkList) -> WorkList {
    let mut seen = BTreeSet::new();
    for i in &w.items {
        if let Some(id) = &i.id
            && !seen.insert(id.clone())
        {
            w.problems.push(Problem {
                level: "error".into(),
                what: format!("{id} is used by more than one item"),
            });
        }
    }
    let unnamed = w.items.iter().filter(|i| i.id.is_none()).count();
    if unnamed > 0 && w.source == "checklist" {
        w.problems.push(Problem {
            level: "note".into(),
            what: format!("{unnamed} item(s) have no id, so nothing can need them or link to them"),
        });
    }
    // An id used twice means its first item; the repeat is already an error above.
    let mut at: BTreeMap<String, usize> = BTreeMap::new();
    for (n, i) in w.items.iter().enumerate() {
        if let Some(id) = &i.id {
            at.entry(id.clone()).or_insert(n);
        }
    }
    if let Some(cycle) = cycle(&w.items, &at) {
        w.problems.push(Problem {
            level: "error".into(),
            what: format!(
                "these items need each other in a loop: {}",
                cycle.join(" → ")
            ),
        });
    }
    for (n, i) in w.items.iter().enumerate() {
        for need in &i.needs {
            if let Some(&m) = at.get(need)
                && m > n
                && w.items[m].open()
            {
                w.problems.push(Problem {
                    level: "warning".into(),
                    what: format!(
                        "{} is listed before {need}, which it needs",
                        i.id.as_deref().unwrap_or(&i.title)
                    ),
                });
            }
        }
    }
    let blocked: Vec<Vec<String>> = w
        .items
        .iter()
        .map(|i| {
            i.needs
                .iter()
                .filter(|need| at.get(*need).is_none_or(|&m| w.items[m].open()))
                .cloned()
                .collect()
        })
        .collect();
    let dependents: Vec<u32> = (0..w.items.len())
        .map(|n| match &w.items[n].id {
            Some(id) => waiting_on(&w.items, &at, id),
            None => 0,
        })
        .collect();
    for (n, i) in w.items.iter_mut().enumerate() {
        i.blocked_by.clone_from(&blocked[n]);
        i.next = matches!(i.status.as_str(), "open" | "doing") && i.blocked_by.is_empty();
        i.dependents = dependents[n];
    }
    w
}

/// Open items that need `id`, directly or through others.
fn waiting_on(items: &[WorkItem], at: &BTreeMap<String, usize>, id: &str) -> u32 {
    let mut found = BTreeSet::new();
    let mut todo = vec![id.to_owned()];
    while let Some(x) = todo.pop() {
        for i in items.iter().filter(|i| i.open() && i.needs.contains(&x)) {
            if let Some(iid) = &i.id
                && at.contains_key(iid)
                && found.insert(iid.clone())
            {
                todo.push(iid.clone());
            }
        }
    }
    found.len() as u32
}

/// A loop in the needs, if there is one, as the ids around it.
fn cycle(items: &[WorkItem], at: &BTreeMap<String, usize>) -> Option<Vec<String>> {
    fn visit(
        n: usize,
        items: &[WorkItem],
        at: &BTreeMap<String, usize>,
        state: &mut [u8],
        path: &mut Vec<usize>,
    ) -> Option<Vec<String>> {
        state[n] = 1;
        path.push(n);
        for need in &items[n].needs {
            let Some(&m) = at.get(need) else { continue };
            if state[m] == 1 {
                let from = path.iter().position(|&p| p == m).unwrap_or(0);
                let mut ids: Vec<String> = path[from..]
                    .iter()
                    .filter_map(|&p| items[p].id.clone())
                    .collect();
                ids.push(need.clone());
                return Some(ids);
            }
            if state[m] == 0
                && let Some(c) = visit(m, items, at, state, path)
            {
                return Some(c);
            }
        }
        path.pop();
        state[n] = 2;
        None
    }
    let mut state = vec![0u8; items.len()];
    for n in 0..items.len() {
        if state[n] == 0
            && let Some(c) = visit(n, items, at, &mut state, &mut Vec::new())
        {
            return Some(c);
        }
    }
    None
}

/// A new item for the checklist.
#[derive(Debug, Clone, Default)]
pub struct NewItem {
    pub title: String,
    /// Made from the title when none is given.
    pub id: Option<String>,
    pub goal: Option<String>,
    pub needs: Vec<String>,
    pub priority: Option<u32>,
    pub ask: Option<String>,
}

/// The checklist with a new item placed by the rules (§4.2), and the item's id. A new checklist
/// starts with a title and the item's goal heading.
pub fn add(text: &str, project: &str, new: &NewItem) -> Result<(String, String), String> {
    let title = new.title.trim();
    if title.is_empty() || title.contains('\n') || title.contains("<!--") {
        return Err("an item's title is one plain line".to_owned());
    }
    let list = parse(text, CHECKLIST);
    if let Some(p) = list.problems.iter().find(|p| p.level == "error") {
        return Err(format!("fix the checklist first: {}", p.what));
    }
    let taken: BTreeSet<String> = list.items.iter().filter_map(|i| i.id.clone()).collect();
    let id = match &new.id {
        Some(id) if taken.contains(id) => return Err(format!("{id} is already an item")),
        Some(id) if !valid_id(id) => {
            return Err(format!("{id}: an id is letters, digits and dashes"));
        }
        Some(id) => id.clone(),
        None => unique(slug("i", title), &taken),
    };
    if let Some(g) = &new.goal
        && !list.goals.iter().any(|x| &x.id == g)
        && !text.trim().is_empty()
    {
        return Err(format!(
            "{g} isn't a goal in the checklist; its goals are {}",
            list.goals
                .iter()
                .map(|x| x.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    // No goal named: the first goal that still has open work, else the first goal.
    let goal = new.goal.clone().or_else(|| {
        list.goals
            .iter()
            .find(|g| {
                list.items
                    .iter()
                    .any(|i| i.open() && i.goal.as_ref() == Some(&g.id))
            })
            .or_else(|| list.goals.first())
            .map(|g| g.id.clone())
    });
    let line = item_line(title, &id, goal.as_deref(), new);
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    if text.trim().is_empty() {
        let mut out = format!("# Checklist — {project}{ending}{ending}");
        if let Some(g) = &goal {
            out.push_str(&format!(
                "## Goal: {g} <!-- sy:goal id={g} -->{ending}{ending}"
            ));
        }
        out.push_str(&line);
        out.push_str(ending);
        return Ok((out, id));
    }

    // Where it may go: after what it needs, before anything that already needs it.
    let items = &list.items;
    let pos_of = |want: &str| items.iter().position(|i| i.id.as_deref() == Some(want));
    let lo = new
        .needs
        .iter()
        .filter_map(|n| pos_of(n))
        .map(|p| p + 1)
        .max()
        .unwrap_or(0);
    let hi = items
        .iter()
        .position(|i| i.needs.contains(&id))
        .unwrap_or(items.len());
    if lo > hi {
        return Err(format!(
            "{id} would need {} but come before {}, which needs it",
            items[lo - 1].id.as_deref().unwrap_or("an item"),
            items[hi].id.as_deref().unwrap_or("an item")
        ));
    }
    // Then goal order, then priority; ties keep the order items were added (the new one last).
    let rank = |g: &Option<String>| {
        g.as_ref()
            .and_then(|g| list.goals.iter().position(|x| &x.id == g))
            .unwrap_or(usize::MAX)
    };
    let key = |g: &Option<String>, p: Option<u32>| (rank(g), p.unwrap_or(u32::MAX));
    let mine = key(&goal, new.priority);
    let p = (lo..hi)
        .find(|&k| items[k].open() && key(&items[k].goal, items[k].priority) > mine)
        .unwrap_or(hi);

    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let at_line = if p > 0 && (p == items.len() || items[p - 1].goal == goal) {
        items[p - 1].line // after the item before it, in its section
    } else if p < items.len() {
        items[p].line - 1 // before the item after it
    } else if let Some(g) = &goal {
        // No items yet: under its goal heading, or at the end.
        text.lines()
            .position(|l| l.contains("sy:goal") && l.contains(&format!("id={g}")))
            .map_or(lines.len(), |h| h + 1)
    } else {
        lines.len()
    };
    let mut out = String::new();
    for (n, l) in lines.iter().enumerate() {
        if n == at_line {
            out.push_str(&line);
            out.push_str(ending);
        }
        out.push_str(l);
    }
    if at_line >= lines.len() {
        if !out.ends_with('\n') && !out.is_empty() {
            out.push_str(ending);
        }
        out.push_str(&line);
        out.push_str(ending);
    }
    Ok((out, id))
}

fn item_line(title: &str, id: &str, goal: Option<&str>, new: &NewItem) -> String {
    let mut f = vec![format!("id={id}")];
    if let Some(g) = goal {
        f.push(format!("goal={g}"));
    }
    if !new.needs.is_empty() {
        f.push(format!("needs={}", new.needs.join(",")));
    }
    if let Some(p) = new.priority {
        f.push(format!("priority={p}"));
    }
    if let Some(a) = &new.ask {
        f.push(format!("ask={a}"));
    }
    format!(
        "- [ ] {title} <a name=\"{id}\"></a> <!-- sy:item {} -->",
        f.join(" ")
    )
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `i-library-of-finished` from "Library of finished skills": a prefix and the first words.
pub fn slug(prefix: &str, title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(4)
        .map(str::to_ascii_lowercase)
        .collect();
    if words.is_empty() {
        format!("{prefix}-item")
    } else {
        format!("{prefix}-{}", words.join("-"))
    }
}

pub(crate) fn unique(base: String, taken: &BTreeSet<String>) -> String {
    if !taken.contains(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|c| !taken.contains(c))
        .unwrap_or(base)
}

/// The lines of the baton's next-items view: the next few items, each linking to its line.
/// `link` turns an item into its link: a checklist anchor, or the issue's address.
pub fn next_lines(list: &WorkList, link: impl Fn(&WorkItem) -> Option<String>) -> String {
    let mut out: Vec<String> = list
        .next()
        .take(NEXT_SHOWN)
        .map(|i| match link(i) {
            Some(href) => format!("- [{}]({href})", i.title.replace(['[', ']'], "")),
            None => format!("- {}", i.title),
        })
        .collect();
    let more = list.next().count().saturating_sub(NEXT_SHOWN);
    if more > 0 {
        out.push(format!("- …and {more} more ready to start"));
    }
    if out.is_empty() {
        out.push("- Nothing is ready to start: every open item waits on something.".to_owned());
    }
    out.join("\n")
}

// ------------------------------------------------------------------ GitHub issues

/// The work list from a GitHub repository's open issues, through your own `gh` (plan 13 §4.1):
/// oldest first, dependencies from GitHub's "blocked by" links and "Blocked by #N" lines, and the
/// open pull requests that close each one.
pub fn github(repo: &str) -> Result<WorkList, String> {
    let Some((owner, name)) = repo.split_once('/') else {
        return Err(format!("{repo}: not an owner/repo name"));
    };
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    if !ok(owner) || !ok(name) {
        return Err(format!("{repo}: not an owner/repo name"));
    }
    let query = "query($owner:String!,$name:String!){repository(owner:$owner,name:$name){\
        issues(first:100,states:OPEN,orderBy:{field:CREATED_AT,direction:ASC}){nodes{\
        number title url body labels(first:10){nodes{name}} milestone{title}\
        blockedBy(first:20){nodes{number state}}}}}}";
    let issues = gh(&[
        "api",
        "graphql",
        "-f",
        &format!("query={query}"),
        "-F",
        &format!("owner={owner}"),
        "-F",
        &format!("name={name}"),
    ])?;
    let prs = gh(&[
        "pr",
        "list",
        "-R",
        repo,
        "--state",
        "open",
        "--limit",
        "100",
        "--json",
        "number,url,closingIssuesReferences",
    ])?;
    from_github(repo, &issues, &prs)
}

/// Builds the work list from `gh`'s answers, kept apart from the calls so it can be tested.
pub fn from_github(repo: &str, issues: &str, prs: &str) -> Result<WorkList, String> {
    let v: serde_json::Value =
        serde_json::from_str(issues).map_err(|e| format!("GitHub's answer: {e}"))?;
    if let Some(err) = v["errors"].as_array().and_then(|e| e.first()) {
        return Err(format!(
            "GitHub: {}",
            err["message"].as_str().unwrap_or("an error")
        ));
    }
    let prs: serde_json::Value =
        serde_json::from_str(prs).map_err(|e| format!("GitHub's answer: {e}"))?;
    let mut closes: BTreeMap<u64, String> = BTreeMap::new();
    for p in prs.as_array().into_iter().flatten() {
        for i in p["closingIssuesReferences"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let (Some(n), Some(url)) = (i["number"].as_u64(), p["url"].as_str()) {
                closes.entry(n).or_insert_with(|| url.to_owned());
            }
        }
    }
    let nodes = v["data"]["repository"]["issues"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut goals: Vec<Goal> = Vec::new();
    let mut items = Vec::new();
    for n in &nodes {
        let Some(num) = n["number"].as_u64() else {
            continue;
        };
        let mut needs: BTreeSet<String> = n["blockedBy"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|b| b["state"].as_str() != Some("CLOSED"))
            .filter_map(|b| b["number"].as_u64())
            .map(|b| format!("#{b}"))
            .collect();
        needs.extend(blocked_lines(n["body"].as_str().unwrap_or("")));
        // A milestone is the nearest thing GitHub has to a goal.
        let goal = n["milestone"]["title"].as_str().map(|t| {
            if !goals.iter().any(|g| g.title == t) {
                goals.push(Goal {
                    id: slug("m", t),
                    title: t.to_owned(),
                    done: None,
                });
            }
            slug("m", t)
        });
        let labels: Vec<&str> = n["labels"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| l["name"].as_str())
            .collect();
        items.push(WorkItem {
            id: Some(format!("#{num}")),
            title: n["title"].as_str().unwrap_or("").to_owned(),
            status: if labels
                .iter()
                .any(|l| l.eq_ignore_ascii_case("blocked") || l.eq_ignore_ascii_case("waiting"))
            {
                "waiting"
            } else if closes.contains_key(&num) {
                "doing"
            } else {
                "open"
            }
            .to_owned(),
            goal,
            needs: needs.into_iter().collect(),
            priority: None,
            pr: closes.get(&num).cloned(),
            ask: None,
            paths: Vec::new(),
            url: n["url"].as_str().map(str::to_owned),
            line: 0,
            blocked_by: Vec::new(),
            next: false,
            dependents: 0,
        });
    }
    // Needs on issues that are closed or elsewhere are already met: keep only open ones here.
    let open: BTreeSet<String> = items.iter().filter_map(|i| i.id.clone()).collect();
    for i in &mut items {
        i.needs.retain(|n| open.contains(n));
    }
    Ok(finish(WorkList {
        source: "github".into(),
        from: repo.to_owned(),
        goals,
        items,
        problems: Vec::new(),
    }))
}

/// `#N` from "Blocked by #N" and "Depends on #N" lines in an issue's body.
fn blocked_lines(body: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in body.lines() {
        let l = line
            .trim()
            .trim_start_matches(['-', '*', ' '])
            .to_ascii_lowercase();
        let Some(rest) = l
            .strip_prefix("blocked by")
            .or_else(|| l.strip_prefix("depends on"))
        else {
            continue;
        };
        for word in rest.split(|c: char| c == ',' || c.is_whitespace()) {
            if let Some(n) = word.strip_prefix('#')
                && !n.is_empty()
                && n.chars().all(|c| c.is_ascii_digit())
            {
                out.insert(format!("#{n}"));
            }
        }
    }
    out
}

pub(crate) fn gh(args: &[&str]) -> Result<String, String> {
    let mut child = Command::new("gh")
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "GitHub's gh isn't installed here".to_owned()
            } else {
                format!("gh: {e}")
            }
        })?;
    let limit = Duration::from_secs(30);
    let start = Instant::now();
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if start.elapsed() > limit {
            let _ = child.kill();
            return Err(format!("gh: no answer within {} s", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "gh: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

// ------------------------------------------------------------------ proposals

/// The project's checklist path in the workspace, beside its baton.
pub fn checklist_path(baton: &str) -> String {
    match baton.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{CHECKLIST}"),
        None => CHECKLIST.to_owned(),
    }
}

/// A proposal that adds an item to the project's checklist, placed by the rules.
pub fn propose_add(
    root: &Path,
    baton: &str,
    project: &str,
    new: &NewItem,
) -> Result<(sy_write::Proposal, String), String> {
    let rel = checklist_path(baton);
    let path = sy_write::proposal::inside(root, &rel).map_err(|e| e.to_string())?;
    let before = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("{rel}: {e}")),
    };
    let text = String::from_utf8(before.clone()).map_err(|_| format!("{rel}: not UTF-8"))?;
    let (after, id) = add(&text, project, new)?;
    Ok((
        sy_write::Proposal {
            title: format!("Add {id} to {rel}"),
            why: format!(
                "requested: \"{}\", placed after what it needs, then by goal and priority (plan 13 §4.2)",
                new.title.trim()
            ),
            changes: vec![sy_write::Change::new(&rel, before, after.into_bytes())],
        },
        id,
    ))
}

/// A proposal that brings the baton's next-items view up to date, or none when it already is.
/// The baton needs the view's markers once, placed by a person.
pub fn propose_view(
    root: &Path,
    baton: &str,
    list: &WorkList,
) -> Result<Option<sy_write::Proposal>, String> {
    let text = std::fs::read_to_string(root.join(baton)).map_err(|e| format!("{baton}: {e}"))?;
    if !text.contains(&format!("<!-- sy:view {NEXT_VIEW} -->")) {
        return Err(format!(
            "{baton} has no next-items view yet. Put these two lines where its next action should \
             show, once:\n<!-- sy:view {NEXT_VIEW} -->\n<!-- /sy:view -->"
        ));
    }
    let checklist = checklist_path(baton);
    let link = |i: &WorkItem| match (&i.url, &i.id) {
        (Some(u), _) => Some(u.clone()),
        (None, Some(id)) if list.source == "checklist" => Some(format!(
            "{}#{id}",
            checklist.rsplit('/').next().unwrap_or(CHECKLIST)
        )),
        _ => None,
    };
    let lines = next_lines(list, link);
    let rules = sy_write::linter::Rules::load(root);
    Ok(
        sy_write::set_view(root, baton, NEXT_VIEW, &lines, &rules)?.map(|c| sy_write::Proposal {
            title: format!("Update the next items in {baton}"),
            why: format!(
                "the {} work list changed (plan 13 §4.3: the baton's next action is a view of it)",
                list.source
            ),
            changes: vec![c],
        }),
    )
}
