//! Copies in a tracker, phase A3 (plan 14 §6): a project's asks copied to GitHub, and their answers
//! read back. Off until the asks file's header names a repository:
//! `<!-- sy:asks copies="github:owner/name" logins="sean=snds" -->`.
//!
//! - **Decide and answer asks** become a Discussions Q&A thread (Sean, 2026-10-28). A repository
//!   without Discussions, or without an answerable category, gets no copy and a note saying so; it
//!   never falls back to an issue on its own. **Do asks** become an issue. **Wait asks** aren't
//!   copied.
//! - **The asks file stays the source of truth.** A copy's link is written to its ask (`copy=`) by a
//!   proposal, reviewed like any change. Copies already made are kept in a local record, so making
//!   copies again never makes a second one while that proposal waits.
//! - **An answer comes back** from the comment marked as the answer (Discussions), or from the
//!   ask's `who` closing the issue with a comment. Only `who`'s words count (Q4); anyone else's are
//!   reported, never taken. It's recorded word for word, with `via=github`.
//! - **Disagreements are shown, not settled.** An ask answered in the file whose copy holds a
//!   different answer is reported; neither side is changed.
//!
//! Every call to GitHub goes through a `gh` function the caller passes, so tests answer for it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::asks::{self, Answer, Ask, Asks};

/// Runs `gh` with these arguments and returns what it printed.
pub type Gh<'a> = &'a mut dyn FnMut(&[String]) -> Result<String, String>;

/// The real `gh`.
pub fn gh_cli(args: &[String]) -> Result<String, String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    crate::work::gh(&a)
}

/// A copy made on GitHub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Made {
    pub id: String,
    /// `discussion` or `issue`.
    pub kind: String,
    pub url: String,
    /// It was made before, and found in the local record rather than made again.
    pub recorded: bool,
}

/// What making copies did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct CopyReport {
    pub made: Vec<Made>,
    /// Why some asks have no copy, and anything else worth saying.
    pub notes: Vec<String>,
}

/// An answer found on a copy, by the ask's `who`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Found {
    pub id: String,
    /// Word for word, its line breaks made spaces.
    pub words: String,
    pub by: String,
    pub url: String,
}

/// What reading the copies found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SyncReport {
    pub found: Vec<Found>,
    /// Answers by someone else, disagreements, closes without a comment, copies that can't be read.
    pub notes: Vec<String>,
}

// ------------------------------------------------------------------ the local record

/// Copies made, by `<asks file>#<id>`, kept on this device so a copy is never made twice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub copies: BTreeMap<String, String>,
}

impl Record {
    pub fn default_path() -> Option<PathBuf> {
        Some(
            directories::ProjectDirs::from("design", "snds", "sy")?
                .data_local_dir()
                .join("asks-copies.json"),
        )
    }

    pub fn load(path: &Path) -> Record {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        let body = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, body).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn key(file: &str, id: &str) -> String {
        format!("{file}#{id}")
    }
}

// ------------------------------------------------------------------ where and what

/// The repository copies go to, from the header. An error says copies are off or unknown.
pub fn repo_of(asks: &Asks) -> Result<(String, String), String> {
    let Some(to) = &asks.copies else {
        return Err(format!(
            "copies are off for {}; turn them on with copies=\"github:owner/name\" in its \
             <!-- sy:asks --> header (plan 14 §6)",
            asks.from
        ));
    };
    let repo = to.strip_prefix("github:").ok_or_else(|| {
        format!(
            "{}: copies go to GitHub for now (github:owner/name), not {to}",
            asks.from
        )
    })?;
    match repo.split_once('/') {
        Some((o, n)) if !o.is_empty() && !n.is_empty() && !n.contains('/') => {
            Ok((o.to_owned(), n.to_owned()))
        }
        _ => Err(format!(
            "{}: copies=\"github:{repo}\" isn't owner/name",
            asks.from
        )),
    }
}

/// The login an ask's `who` uses on GitHub.
pub fn login_of<'a>(asks: &'a Asks, who: &'a str) -> &'a str {
    asks.logins.get(who).map(String::as_str).unwrap_or(who)
}

/// What a copy of this ask would be: `discussion`, `issue`, or none (a wait ask).
pub fn copy_kind(ask: &Ask) -> Option<&'static str> {
    match ask.kind.as_str() {
        "decide" | "answer" => Some("discussion"),
        "do" => Some("issue"),
        _ => None,
    }
}

/// Open asks with an id and a kind that's copied, and no copy yet.
pub fn wanting(asks: &Asks) -> Vec<&Ask> {
    asks.asks
        .iter()
        .filter(|a| a.open() && a.id.is_some() && a.copy.is_none() && copy_kind(a).is_some())
        .collect()
}

fn title(ask: &Ask) -> String {
    let q = ask.question.trim();
    if q.chars().count() <= 120 {
        q.to_owned()
    } else {
        format!("{}…", q.chars().take(119).collect::<String>().trim_end())
    }
}

/// The copy's text: the question, its options, who it's for, and where its truth lives.
pub fn body(asks: &Asks, ask: &Ask) -> String {
    let id = ask.id.as_deref().unwrap_or("");
    let who = ask.who.as_deref().unwrap_or("?");
    let login = login_of(asks, who);
    let mut out = vec![ask.question.trim().to_owned(), String::new()];
    if !ask.options.is_empty() {
        out.push(format!("**Options:** {}", ask.options.join(" · ")));
    }
    if let Some(r) = &ask.rec {
        out.push(format!("**Recommended:** {r}"));
    }
    if !ask.options.is_empty() || ask.rec.is_some() {
        out.push(String::new());
    }
    let asked = match (&ask.since, &ask.from) {
        (Some(d), Some(f)) => format!("Asked {d} by {f}."),
        (Some(d), None) => format!("Asked {d}."),
        _ => String::new(),
    };
    out.push(format!(
        "{asked} For @{login}. Kept in `{}` as `{id}`, which stays the source of truth.",
        asks.from
    ));
    out.push(match copy_kind(ask) {
        Some("issue") => format!(
            "To finish it, close this issue with a comment saying what was done. Only @{login}'s \
             comment is recorded."
        ),
        _ => format!(
            "To answer, write your answer and mark it as the answer. Only @{login}'s answer is \
             recorded."
        ),
    });
    out.join("\n").trim().to_owned()
}

// ------------------------------------------------------------------ talking to GitHub

fn graphql(gh: Gh, query: &str, vars: &[(&str, String)]) -> Result<Value, String> {
    let mut args = vec![
        "api".to_owned(),
        "graphql".to_owned(),
        "-f".to_owned(),
        format!("query={query}"),
    ];
    for (k, v) in vars {
        // -F types numbers; -f keeps everything else a string.
        let flag = if v.chars().all(|c| c.is_ascii_digit()) && !v.is_empty() {
            "-F"
        } else {
            "-f"
        };
        args.push(flag.to_owned());
        args.push(format!("{k}={v}"));
    }
    let out = gh(&args)?;
    let v: Value = serde_json::from_str(&out).map_err(|e| format!("gh api graphql: {e}"))?;
    if let Some(errs) = v.get("errors").and_then(Value::as_array)
        && let Some(first) = errs.first()
    {
        return Err(format!(
            "GitHub: {}",
            first
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("an error")
        ));
    }
    Ok(v)
}

const SETUP: &str = "query($owner:String!,$name:String!){repository(owner:$owner,name:$name){id \
    hasDiscussionsEnabled discussionCategories(first:25){nodes{id name isAnswerable}}}}";
const CREATE: &str = "mutation($repo:ID!,$cat:ID!,$title:String!,$body:String!){createDiscussion(\
    input:{repositoryId:$repo,categoryId:$cat,title:$title,body:$body}){discussion{url}}}";
const DISCUSSION: &str = "query($owner:String!,$name:String!,$n:Int!){repository(owner:$owner,\
    name:$name){discussion(number:$n){url answer{body url author{login}}}}}";
const ISSUE: &str = "query($owner:String!,$name:String!,$n:Int!){repository(owner:$owner,\
    name:$name){issue(number:$n){url state comments(last:50){nodes{body url author{login}}} \
    timelineItems(last:1,itemTypes:[CLOSED_EVENT]){nodes{... on ClosedEvent{actor{login}}}}}}}";

/// The repository's id and its answerable (Q&A) category, or why there's none.
fn discussions_setup(gh: Gh, owner: &str, name: &str) -> Result<(String, String), String> {
    let v = graphql(
        gh,
        SETUP,
        &[("owner", owner.to_owned()), ("name", name.to_owned())],
    )?;
    let r = &v["data"]["repository"];
    let id = r["id"]
        .as_str()
        .ok_or("GitHub didn't name the repository")?;
    if r["hasDiscussionsEnabled"] != Value::Bool(true) {
        return Err(format!(
            "Discussions isn't turned on for {owner}/{name}, so its decide and answer asks have no \
             copy. Turn it on in the repository's settings; Synapse never uses an issue instead \
             (plan 14 §6)"
        ));
    }
    let cats = r["discussionCategories"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let answerable: Vec<&Value> = cats
        .iter()
        .filter(|c| c["isAnswerable"] == Value::Bool(true))
        .collect();
    let cat = answerable
        .iter()
        .find(|c| c["name"].as_str() == Some("Q&A"))
        .or_else(|| answerable.first())
        .and_then(|c| c["id"].as_str())
        .ok_or_else(|| {
            format!(
                "{owner}/{name} has Discussions but no Q&A category (one that takes a marked \
                 answer), so its decide and answer asks have no copy"
            )
        })?;
    Ok((id.to_owned(), cat.to_owned()))
}

/// `(kind, number)` from a copy's link in this repository.
fn number_of(url: &str, owner: &str, name: &str) -> Option<(&'static str, String)> {
    let rest = url
        .strip_prefix("https://github.com/")?
        .strip_prefix(&format!("{owner}/{name}/"))?;
    let (kind, n) = rest.split_once('/')?;
    let n: String = n.chars().take_while(char::is_ascii_digit).collect();
    if n.is_empty() {
        return None;
    }
    match kind {
        "discussions" => Some(("discussion", n)),
        "issues" => Some(("issue", n)),
        _ => None,
    }
}

fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ------------------------------------------------------------------ making copies

/// The asks file with links to new copies, and what was made. Copies in `record` are linked, not
/// made again; new ones are added to it, for the caller to save.
pub fn make(
    text: &str,
    file: &str,
    today: &str,
    record: &mut Record,
    gh: Gh,
) -> Result<(String, CopyReport), String> {
    let asks = asks::parse(text, file, today);
    let (owner, name) = repo_of(&asks)?;
    let mut report = CopyReport::default();
    let mut out = text.to_owned();
    let mut setup: Option<Result<(String, String), String>> = None;
    for ask in wanting(&asks) {
        let id = ask.id.clone().unwrap_or_default();
        let kind = copy_kind(ask).unwrap_or("issue");
        let key = Record::key(file, &id);
        if let Some(url) = record.copies.get(&key) {
            out = asks::set_copy(&out, &id, url, today)?;
            report.made.push(Made {
                id,
                kind: kind.to_owned(),
                url: url.clone(),
                recorded: true,
            });
            continue;
        }
        let url = if kind == "discussion" {
            let s = setup.get_or_insert_with(|| discussions_setup(&mut *gh, &owner, &name));
            let (repo_id, cat) = match s {
                Ok(x) => x.clone(),
                Err(why) => {
                    if !report.notes.contains(why) {
                        report.notes.push(why.clone());
                    }
                    continue;
                }
            };
            let v = graphql(
                &mut *gh,
                CREATE,
                &[
                    ("repo", repo_id),
                    ("cat", cat),
                    ("title", title(ask)),
                    ("body", body(&asks, ask)),
                ],
            );
            match v.map(|v| {
                v["data"]["createDiscussion"]["discussion"]["url"]
                    .as_str()
                    .map(str::to_owned)
            }) {
                Ok(Some(u)) => u,
                Ok(None) => {
                    report
                        .notes
                        .push(format!("{id}: GitHub made no discussion"));
                    continue;
                }
                Err(e) => {
                    report.notes.push(format!("{id}: {e}"));
                    continue;
                }
            }
        } else {
            let args: Vec<String> = [
                "issue",
                "create",
                "-R",
                &format!("{owner}/{name}"),
                "--title",
                &title(ask),
                "--body",
                &body(&asks, ask),
            ]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
            match gh(&args) {
                Ok(o) => match o.lines().rev().map(str::trim).find(|l| asks::is_web(l)) {
                    Some(u) => u.to_owned(),
                    None => {
                        report
                            .notes
                            .push(format!("{id}: gh made the issue but printed no link"));
                        continue;
                    }
                },
                Err(e) => {
                    report.notes.push(format!("{id}: {e}"));
                    continue;
                }
            }
        };
        record.copies.insert(key, url.clone());
        out = asks::set_copy(&out, &id, &url, today)?;
        report.made.push(Made {
            id,
            kind: kind.to_owned(),
            url,
            recorded: false,
        });
    }
    let waits = asks
        .asks
        .iter()
        .filter(|a| a.open() && a.kind == "wait")
        .count();
    if waits > 0 {
        report.notes.push(if waits == 1 {
            "1 wait ask isn't copied (plan 14 §6)".to_owned()
        } else {
            format!("{waits} wait asks aren't copied (plan 14 §6)")
        });
    }
    Ok((out, report))
}

// ------------------------------------------------------------------ reading answers back

/// What the copies say: answers by each ask's `who`, and notes on everything else. Reads only.
pub fn sync(text: &str, file: &str, today: &str, gh: Gh) -> Result<SyncReport, String> {
    let asks = asks::parse(text, file, today);
    let (owner, name) = repo_of(&asks)?;
    let mut report = SyncReport::default();
    for ask in asks
        .asks
        .iter()
        .filter(|a| a.copy.is_some() && a.id.is_some())
    {
        let id = ask.id.clone().unwrap_or_default();
        let url = ask.copy.clone().unwrap_or_default();
        let Some(who) = ask.who.clone() else { continue };
        let login = login_of(&asks, &who).to_owned();
        let Some((kind, n)) = number_of(&url, &owner, &name) else {
            report.notes.push(format!(
                "{id}: its copy {url} isn't in {owner}/{name}; not read"
            ));
            continue;
        };
        let vars = [("owner", owner.clone()), ("name", name.clone()), ("n", n)];
        // The copy's answer by `who`, if any: (words, link).
        let theirs: Option<(String, String)> = if kind == "discussion" {
            let v = match graphql(&mut *gh, DISCUSSION, &vars) {
                Ok(v) => v,
                Err(e) => {
                    report.notes.push(format!("{id}: {e}"));
                    continue;
                }
            };
            let a = &v["data"]["repository"]["discussion"]["answer"];
            if a.is_null() {
                None
            } else {
                let author = a["author"]["login"].as_str().unwrap_or("someone");
                if author.eq_ignore_ascii_case(&login) {
                    Some((
                        flat(a["body"].as_str().unwrap_or("")),
                        a["url"].as_str().unwrap_or(&url).to_owned(),
                    ))
                } else {
                    report.notes.push(format!(
                        "{id}: the answer marked on {url} is @{author}'s, not @{login}'s, so it isn't recorded"
                    ));
                    None
                }
            }
        } else {
            let v = match graphql(&mut *gh, ISSUE, &vars) {
                Ok(v) => v,
                Err(e) => {
                    report.notes.push(format!("{id}: {e}"));
                    continue;
                }
            };
            let issue = &v["data"]["repository"]["issue"];
            if issue["state"].as_str() != Some("CLOSED") {
                None
            } else {
                let closer = issue["timelineItems"]["nodes"]
                    .as_array()
                    .and_then(|n| n.last())
                    .and_then(|n| n["actor"]["login"].as_str())
                    .unwrap_or("someone");
                let last = issue["comments"]["nodes"]
                    .as_array()
                    .and_then(|c| {
                        c.iter().rev().find(|c| {
                            c["author"]["login"]
                                .as_str()
                                .is_some_and(|l| l.eq_ignore_ascii_case(&login))
                        })
                    })
                    .map(|c| {
                        (
                            flat(c["body"].as_str().unwrap_or("")),
                            c["url"].as_str().unwrap_or(&url).to_owned(),
                        )
                    });
                if !closer.eq_ignore_ascii_case(&login) {
                    report.notes.push(format!(
                        "{id}: {url} was closed by @{closer}, not @{login}, so it isn't recorded"
                    ));
                    None
                } else if last.is_none() {
                    report.notes.push(format!(
                        "{id}: @{login} closed {url} without a comment; nothing to record. Add a \
                         comment saying what was done"
                    ));
                    None
                } else {
                    last
                }
            }
        };
        let Some((words, link)) = theirs.filter(|(w, _)| !w.is_empty()) else {
            continue;
        };
        if ask.open() {
            report.found.push(Found {
                id,
                words,
                by: who,
                url: link,
            });
        } else if ask.answer.as_deref().map(flat) != Some(words.clone()) {
            report.notes.push(format!(
                "{id}: the file and its copy disagree. The file says \"{}\"; {link} says \"{words}\". \
                 Neither is changed; settle it in one place",
                ask.answer.as_deref().unwrap_or(&ask.status)
            ));
        }
    }
    Ok(report)
}

/// The asks file with the found answers recorded, each by its `who`, `via=github`.
pub fn apply(text: &str, found: &[Found], today: &str) -> Result<String, String> {
    let mut out = text.to_owned();
    for f in found {
        let a = Answer {
            words: f.words.clone(),
            by: f.by.clone(),
            via: "github".to_owned(),
        };
        out = asks::answer(&out, &f.id, &a, today)?;
    }
    Ok(out)
}

// ------------------------------------------------------------------ proposals

fn change(
    baton: &str,
    before: String,
    after: String,
    title: String,
    why: String,
) -> sy_write::Proposal {
    sy_write::Proposal {
        title,
        why,
        changes: vec![sy_write::Change::new(
            &asks::asks_path(baton),
            before.into_bytes(),
            after.into_bytes(),
        )],
    }
}

/// Copies made for the project's asks, and a proposal linking them (none when nothing changed).
pub fn propose_copies(
    root: &Path,
    baton: &str,
    today: &str,
    record: &mut Record,
    gh: Gh,
) -> Result<(Option<sy_write::Proposal>, CopyReport), String> {
    let before = asks::read(root, baton)?;
    let file = asks::asks_path(baton);
    let (after, report) = make(&before, &file, today, record, gh)?;
    if after == before {
        return Ok((None, report));
    }
    let n = report.made.len();
    Ok((
        Some(change(
            baton,
            before,
            after,
            if n == 1 {
                "Link 1 ask's copy on GitHub".to_owned()
            } else {
                format!("Link {n} asks' copies on GitHub")
            },
            "copies are on for this project (plan 14 §6); the asks file stays the source of truth"
                .to_owned(),
        )),
        report,
    ))
}

/// The answers found on the project's copies, and a proposal recording them.
pub fn propose_sync(
    root: &Path,
    baton: &str,
    today: &str,
    gh: Gh,
) -> Result<(Option<sy_write::Proposal>, SyncReport), String> {
    let before = asks::read(root, baton)?;
    let file = asks::asks_path(baton);
    let report = sync(&before, &file, today, gh)?;
    if report.found.is_empty() {
        return Ok((None, report));
    }
    let after = apply(&before, &report.found, today)?;
    let ids: Vec<&str> = report.found.iter().map(|f| f.id.as_str()).collect();
    Ok((
        Some(change(
            baton,
            before,
            after,
            format!(
                "Record {} from GitHub: {}",
                if ids.len() == 1 {
                    "1 answer".to_owned()
                } else {
                    format!("{} answers", ids.len())
                },
                ids.join(", ")
            ),
            "each was written on its copy by the ask's who (plan 14 §6, Q4)".to_owned(),
        )),
        report,
    ))
}
