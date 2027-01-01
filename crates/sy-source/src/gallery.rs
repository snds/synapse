//! Integrations to suggest: public lists of repositories an agent can use, merged into one
//! gallery (integrations plan, 2026-12-27). It reads lists and file names. Nothing is downloaded
//! from a listed repository, and nothing is connected.
//!
//! - **Where they come from:** GitHub's topics, npm's keywords, and Anthropic's plugin marketplace.
//!   The MCP registry is only searched: it gains tens of thousands of servers a month and says
//!   nothing about which are any good. Each sees only the fixed queries here, or the words a
//!   person searched for. PyPI has no search, and skills.sh answers only apps hosted on Vercel.
//! - **A listing is a GitHub repository**, whichever list named it, because that is what gets
//!   added. One named by two lists is one listing.
//! - **A listing must hold up before it is suggested.** [`Listing::out`] says why one isn't: nothing
//!   usable in it, archived or left alone, published by someone else, or a look-alike.
//! - **What it holds is read from its file names**, a few repositories per refresh, because GitHub
//!   answers only 60 of those an hour without a sign-in. One not read yet stays out until it is.
//! - **A source that fails keeps its last good list**, and is asked again later, waiting longer
//!   each time or as long as it says.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http::{UNREACHED, WAIT};
use crate::look::owner_repo;
use crate::{Http, mcp_registry};

/// How long a refresh stays the answer.
pub const FRESH: Duration = Duration::minutes(15);

/// How old the lists get before they should be refreshed without being asked.
pub const DAILY: Duration = Duration::hours(24);

/// The most repositories one refresh reads the file names of.
const READS: usize = 40;

/// How long without a push reads as left alone.
const QUIET_DAYS: i64 = 730;

/// How many times more stars the original has than a look-alike.
const BETTER_KNOWN: u64 = 20;

/// The GitHub topics the lists are made from. The first of each pair is what it tells us.
const TOPICS: [(Kind, &str); 3] = [
    (Kind::Skill, "agent-skills"),
    (Kind::Skill, "claude-skills"),
    (Kind::Connection, "mcp-server"),
];

/// "New in": a month, six months, a year.
const NEW_IN: [i64; 3] = [30, 182, 365];

const KEYWORDS: [&str; 3] = ["agent-skill", "claude-skill", "mcp-server"];

const REGISTRY: &str = "https://registry.modelcontextprotocol.io";

const MARKETPLACE: &str = "https://raw.githubusercontent.com/anthropics/claude-plugins-official/main/.claude-plugin/marketplace.json";

/// Words that say what a repository is, not whose: `adobe/skills` copies nobody.
const PLAIN: [&str; 26] = [
    "agent",
    "agents",
    "ai",
    "app",
    "apps",
    "awesome",
    "claude",
    "cli",
    "code",
    "codex",
    "cursor",
    "editor",
    "for",
    "marketplace",
    "mcp",
    "official",
    "plugin",
    "plugins",
    "runtime",
    "sdk",
    "server",
    "servers",
    "skill",
    "skills",
    "tools",
    "toolkit",
];

/// Where a listing was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum From {
    Github,
    Npm,
    McpRegistry,
    Marketplace,
}

/// The ones a refresh asks.
const LISTS: [From; 3] = [From::Github, From::Npm, From::Marketplace];

/// What a listing gives an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Skill,
    Tool,
    Connection,
    Package,
}

/// Why a listing isn't suggested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Out {
    /// Its files haven't been read yet.
    Unread,
    /// No skill, tool, connection or package in it.
    NothingUsable,
    /// Archived, or no change in two years.
    LeftAlone,
    /// Shares the name of a much better known one, named here.
    LooksLike(String),
}

/// One repository in the gallery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    /// `owner/repo` in lowercase.
    pub id: String,
    pub name: String,
    pub location: String,
    /// Its maker's own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub kinds: BTreeSet<Kind>,
    pub from: BTreeSet<From>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub topics: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<u64>,
    /// Downloads a week of its most used npm package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pushed: Option<DateTime<Utc>>,
    /// An SPDX id, `NOASSERTION` or `NONE`; none when no list says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(default)]
    pub archived: bool,
    /// Why it isn't suggested; none when it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<Out>,
}

/// How asking one source went.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// When it last answered.
    pub updated: Option<DateTime<Utc>>,
    /// Why the last try failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<Failed>,
    /// Its last good list.
    #[serde(default)]
    pub list: Vec<Listing>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failed {
    pub why: Why,
    /// The whole reason, for the log.
    pub detail: String,
    /// When it is asked again.
    pub again: DateTime<Utc>,
    /// Failures in a row.
    pub times: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// It asked to be left alone for a while.
    Busy,
    /// No answer at all.
    Unreached,
    /// An answer that can't be used.
    Broken,
}

/// The gallery as this device last saw it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gallery {
    /// When the sources were last asked.
    #[serde(default)]
    pub tried: Option<DateTime<Utc>>,
    #[serde(default)]
    pub sources: BTreeMap<From, Asked>,
    /// What each repository's file names showed, by listing id. Empty means nothing usable.
    #[serde(default)]
    pub read: BTreeMap<String, Read>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Read {
    pub kinds: BTreeSet<Kind>,
    /// When it was read. One changed since is read again after the ones never read.
    pub at: DateTime<Utc>,
}

impl Gallery {
    /// The stored gallery. None yet, or a file that doesn't read, is an empty one.
    pub fn load(path: &Path) -> Gallery {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn store(&self, path: &Path) -> Result<(), String> {
        let at = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(at)?;
        }
        let text = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(at)
    }

    /// When any source last answered.
    pub fn updated(&self) -> Option<DateTime<Utc>> {
        self.sources.values().filter_map(|a| a.updated).max()
    }

    /// Whether the lists are old enough to refresh without being asked.
    pub fn stale(&self, now: DateTime<Utc>) -> bool {
        !recent(self.tried, now, DAILY)
    }

    /// Asks every source that is due, then reads what a few more repositories hold. Within
    /// [`FRESH`] of the last time it asks nobody. Says whether it asked.
    pub fn refresh(&mut self, http: &dyn Http, now: DateTime<Utc>) -> bool {
        if recent(self.tried, now, FRESH) {
            return false;
        }
        self.tried = Some(now);
        for from in LISTS {
            let last = self.sources.entry(from).or_default();
            // A wait longer than a day is a clock that moved, not a promise.
            let waits = |f: &Failed| f.again > now && f.again - now < DAILY * 2;
            if last.failed.as_ref().is_some_and(waits) {
                continue;
            }
            match ask(from, http, now) {
                Ok(list) => {
                    *last = Asked {
                        updated: Some(now),
                        failed: None,
                        list,
                    };
                }
                Err(e) => {
                    let times = last.failed.as_ref().map_or(0, |f| f.times) + 1;
                    last.failed = Some(failed(e, times, now));
                }
            }
        }
        self.look(http, now);
        true
    }

    /// Reads the file names of the repositories most worth suggesting that weren't read yet, then
    /// of those that changed since.
    fn look(&mut self, http: &dyn Http, now: DateTime<Utc>) {
        let all = self.merged(now);
        let ids: BTreeSet<&str> = all.iter().map(|l| l.id.as_str()).collect();
        self.read.retain(|id, _| ids.contains(id.as_str()));
        let unread = all.iter().filter(|l| l.out == Some(Out::Unread));
        let changed = all.iter().filter(|l| {
            let at = self.read.get(&l.id).map(|r| r.at);
            at.is_some_and(|at| now - at > DAILY * 7 && l.pushed.is_some_and(|p| p > at))
        });
        let next: Vec<String> = spread(unread.collect(), now)
            .into_iter()
            .chain(changed)
            .take(READS)
            .map(|l| l.id.clone())
            .collect();
        let mut misses = 0;
        for id in next {
            let url = format!("https://api.github.com/repos/{id}/git/trees/HEAD?recursive=1");
            match get(&url, http) {
                Ok(v) => {
                    let kinds = holds(&v);
                    self.read.insert(id, Read { kinds, at: now });
                }
                // Gone, or empty.
                Err(e) if e.contains(" answered 404") || e.contains(" answered 409") => {
                    let kinds = BTreeSet::new();
                    self.read.insert(id, Read { kinds, at: now });
                }
                Err(e) if e.contains(WAIT) || e.starts_with(UNREACHED) => break,
                Err(_) if misses == 2 => break,
                Err(_) => misses += 1,
            }
        }
    }

    /// Every listing once, best known first, each with why it isn't suggested when it isn't.
    pub fn listings(&self, now: DateTime<Utc>) -> Vec<Listing> {
        self.merged(now)
    }

    fn merged(&self, now: DateTime<Utc>) -> Vec<Listing> {
        judge(
            self.sources.values().flat_map(|a| a.list.iter().cloned()),
            &self.read,
            now,
        )
    }

    /// The listings that match these words: the ones already here and what GitHub finds, the
    /// closest name first. "Open ui", "open-ui" and "openui" find the same ones. Ones that aren't
    /// suggested are kept, because the person asked for them by name. The error is GitHub's, when
    /// only the saved ones could be searched.
    pub fn search(
        &self,
        words: &str,
        http: &dyn Http,
        now: DateTime<Utc>,
    ) -> (Vec<Listing>, Option<Failed>) {
        let words: Vec<String> = words
            .split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '/')))
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect();
        if words.is_empty() {
            return (Vec::new(), None);
        }
        let q = format!("{} in:name,description,topics", words.join(" "));
        let (found, failed) = match github(&q, None, http) {
            Ok(l) => (l, None),
            Err(e) => (Vec::new(), Some(failed(e, 1, now))),
        };
        let mut found = found;
        let joined = plain(&words.concat());
        // GitHub matches whole words, so a name typed with a space misses one written without.
        if (words.len() > 1 || joined != words[0]) && failed.is_none() {
            let q = format!("{joined} in:name");
            found.extend(github(&q, None, http).unwrap_or_default());
        }
        found.extend(registry(&words.join(" "), http));
        let named: BTreeSet<String> = found.iter().map(|l| l.id.clone()).collect();
        let saved = self.sources.values().flat_map(|a| a.list.iter().cloned());
        let mut all = judge(saved.chain(found), &self.read, now);
        all.retain(|l| {
            let text = format!(
                "{} {} {}",
                l.id,
                l.description.as_deref().unwrap_or_default(),
                l.topics.iter().cloned().collect::<Vec<_>>().join(" ")
            )
            .to_lowercase();
            named.contains(&l.id)
                || plain(&l.id).contains(&joined)
                || words.iter().all(|w| starts_a_word(&text, w))
        });
        // Stable, so the best known still comes first among equally close ones.
        all.sort_by_key(|l| far(&l.id, &words, &joined));
        (all, failed)
    }
}

/// A name's letters and digits alone, so its spacing and hyphens don't matter.
fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// `ui` starts a word in "agent-ui", and not in "build".
fn starts_a_word(text: &str, w: &str) -> bool {
    text.match_indices(w).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        !before.is_some_and(char::is_alphanumeric)
    })
}

/// How far a repository's name is from what was typed; 0 is the same name.
fn far(id: &str, words: &[String], joined: &str) -> u8 {
    let (owner, own) = id.split_once('/').unwrap_or(("", id));
    let name = plain(own);
    // `anthropics/skills`, or "anthropic skills".
    if name == joined || plain(id) == joined || (generic(own) && plain(owner) == joined) {
        0
    } else if name.starts_with(joined) {
        1
    } else if name.contains(joined) {
        2
    } else if words.iter().all(|w| starts_a_word(id, w)) {
        3
    } else {
        4
    }
}

/// A clock set back must not stop refreshes until it catches up.
fn recent(at: Option<DateTime<Utc>>, now: DateTime<Utc>, within: Duration) -> bool {
    at.is_some_and(|t| now >= t && now - t < within)
}

fn failed(detail: String, times: u32, now: DateTime<Utc>) -> Failed {
    let asked = detail
        .split_once(WAIT)
        .and_then(|(_, s)| s.parse::<i64>().ok());
    let why = if asked.is_some() || detail.ends_with(" answered 429") {
        Why::Busy
    } else if detail.starts_with(UNREACHED) {
        Why::Unreached
    } else {
        Why::Broken
    };
    // 15 minutes, 30, an hour, and so on up to a day.
    let backoff = (FRESH * 2_i32.pow(times.saturating_sub(1).min(7))).min(DAILY);
    let wait = asked.map_or(backoff, |s| {
        Duration::seconds(s.clamp(1, DAILY.num_seconds()))
    });
    Failed {
        why,
        detail,
        again: now + wait,
        times,
    }
}

/// Takes turns between the best known and the newest, so new ones are read on the first day too.
pub(crate) fn spread(all: Vec<&Listing>, now: DateTime<Utc>) -> Vec<&Listing> {
    let (new, known): (Vec<&Listing>, Vec<&Listing>) = all
        .into_iter()
        .partition(|l| recent(l.created, now, Duration::days(NEW_IN[0])));
    let mut out = Vec::new();
    let (mut a, mut b) = (known.into_iter(), new.into_iter());
    loop {
        let two = [a.next(), b.next()];
        if two == [None, None] {
            return out;
        }
        out.extend(two.into_iter().flatten());
    }
}

/// One listing per repository, best known first, each judged.
fn judge(
    all: impl Iterator<Item = Listing>,
    read: &BTreeMap<String, Read>,
    now: DateTime<Utc>,
) -> Vec<Listing> {
    let mut by: BTreeMap<String, Listing> = BTreeMap::new();
    for l in all {
        match by.get_mut(&l.id) {
            None => {
                by.insert(l.id.clone(), l);
            }
            Some(had) => {
                had.kinds.extend(l.kinds);
                had.from.extend(l.from);
                had.topics.extend(l.topics);
                had.description = had.description.take().or(l.description);
                had.stars = had.stars.max(l.stars);
                had.downloads = had.downloads.max(l.downloads);
                had.created = had.created.or(l.created);
                had.pushed = had.pushed.max(l.pushed);
                had.licence = had.licence.take().or(l.licence);
                had.archived |= l.archived;
            }
        }
    }
    let mut out: Vec<Listing> = by.into_values().collect();
    out.sort_by_key(|l| (std::cmp::Reverse((l.stars, l.downloads)), l.id.clone()));
    // Best known first, so an original comes before its look-alikes.
    let mut names: BTreeMap<String, (u64, String)> = BTreeMap::new();
    for l in &mut out {
        // A topic is only its maker's word, so what the files show replaces it. The registries
        // checked theirs.
        let vouched = l.from.iter().any(|f| *f != From::Github);
        if let Some(r) = read.get(&l.id) {
            if !vouched {
                l.kinds.clear();
            }
            l.kinds.extend(&r.kinds);
        }
        let stars = l.stars.unwrap_or(0);
        let own = l.id.split('/').nth(1).unwrap_or_default();
        let known = names
            .entry(plain(own))
            .or_insert_with(|| (stars, l.id.clone()));
        let copies = known.1 != l.id
            && !generic(own)
            && !l.from.contains(&From::Marketplace)
            && known.0 >= 1000
            && known.0 / BETTER_KNOWN >= stars.max(1);
        let quiet = l.pushed.is_some_and(|p| (now - p).num_days() > QUIET_DAYS);
        l.out = if l.archived || quiet {
            Some(Out::LeftAlone)
        } else if copies {
            Some(Out::LooksLike(known.1.clone()))
        } else if !vouched && !read.contains_key(&l.id) {
            Some(Out::Unread)
        } else if l.kinds.is_empty() {
            Some(Out::NothingUsable)
        } else {
            None
        };
    }
    out
}

fn generic(name: &str) -> bool {
    let mut words = name.split(['-', '_', '.']);
    words.all(|w| PLAIN.contains(&w.to_lowercase().as_str()))
}

/// What a repository's file names show it holds.
fn holds(tree: &Value) -> BTreeSet<Kind> {
    let mut out = BTreeSet::new();
    let list = tree.get("tree").and_then(Value::as_array);
    for p in list
        .into_iter()
        .flatten()
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("blob"))
        .filter_map(|e| e.get("path").and_then(Value::as_str))
    {
        // An example's or a test's own files aren't what the repository offers.
        let aside = |d: &str| {
            matches!(
                d,
                "node_modules" | "test" | "tests" | "examples" | "fixtures"
            )
        };
        let (dir, name) = p.rsplit_once('/').unwrap_or(("", p));
        if dir.split('/').any(aside) {
            continue;
        }
        match name {
            "SKILL.md" => {
                out.insert(Kind::Skill);
            }
            "server.json" | ".mcp.json" => {
                out.insert(Kind::Connection);
            }
            "plugin.json" if dir.ends_with(".claude-plugin") => {
                out.insert(Kind::Tool);
            }
            _ => {}
        }
    }
    out
}

fn get(url: &str, http: &dyn Http) -> Result<Value, String> {
    serde_json::from_slice(&http.get(url)?).map_err(|e| format!("{url}: {e}"))
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn text(v: &Value, at: &str) -> Option<String> {
    let s = v.pointer(at)?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn day(v: &Value, at: &str) -> Option<DateTime<Utc>> {
    let t = DateTime::parse_from_rfc3339(v.pointer(at)?.as_str()?);
    t.ok().map(|t| t.to_utc())
}

fn listing(repo: &str, from: From, kind: Option<Kind>) -> Listing {
    let (owner, own) = repo.split_once('/').unwrap_or((repo, repo));
    Listing {
        id: repo.to_lowercase(),
        // "skills" tells nobody whose they are.
        name: if generic(own) { owner } else { own }.to_owned(),
        location: format!("https://github.com/{repo}"),
        description: None,
        kinds: kind.into_iter().collect(),
        from: BTreeSet::from([from]),
        topics: BTreeSet::new(),
        stars: None,
        downloads: None,
        created: None,
        pushed: None,
        licence: None,
        archived: false,
        out: None,
    }
}

fn ask(from: From, http: &dyn Http, now: DateTime<Utc>) -> Result<Vec<Listing>, String> {
    let mut out = Vec::new();
    match from {
        From::Github => {
            // Nine searches: GitHub allows ten a minute without a sign-in.
            for (kind, topic) in TOPICS {
                out.extend(github(
                    &format!("topic:{topic} archived:false"),
                    Some(kind),
                    http,
                )?);
            }
            for (kind, topic) in [TOPICS[0], TOPICS[2]] {
                for days in NEW_IN {
                    let since = (now - Duration::days(days)).format("%Y-%m-%d");
                    let q = format!("topic:{topic} archived:false created:>={since}");
                    out.extend(github(&q, Some(kind), http)?);
                }
            }
        }
        From::Npm => {
            for word in KEYWORDS {
                let url =
                    format!("https://registry.npmjs.org/-/v1/search?text=keywords:{word}&size=100");
                out.extend(npm(&get(&url, http)?, word).ok_or_else(|| unfit(&url))?);
            }
        }
        // Only searched.
        From::McpRegistry => {}
        From::Marketplace => {
            let v = get(MARKETPLACE, http)?;
            let list = v.get("plugins").and_then(Value::as_array);
            out.extend(
                list.ok_or_else(|| unfit(MARKETPLACE))?
                    .iter()
                    .filter_map(plugin),
            );
        }
    }
    Ok(out)
}

/// The MCP registry's servers for these words. It adds to what GitHub finds, so one that doesn't
/// answer is only a shorter list.
fn registry(words: &str, http: &dyn Http) -> Vec<Listing> {
    let mut url = mcp_registry::page_url(REGISTRY, None);
    url.push_str(&format!("&version=latest&search={}", encode(words)));
    let page = http.get(&url).and_then(|b| mcp_registry::parse_page(&b));
    let servers = page.map(|p| p.servers).unwrap_or_default();
    servers.iter().filter_map(|(s, _)| server(s)).collect()
}

fn unfit(url: &str) -> String {
    format!("{url}: an answer that doesn't fit")
}

fn github(q: &str, kind: Option<Kind>, http: &dyn Http) -> Result<Vec<Listing>, String> {
    let url = format!(
        "https://api.github.com/search/repositories?q={}&sort=stars&per_page=50",
        encode(q)
    );
    let v = get(&url, http)?;
    let items = v.get("items").and_then(Value::as_array);
    let items = items.ok_or_else(|| unfit(&url))?;
    Ok(items
        .iter()
        .filter_map(|i| {
            let mut l = listing(&text(i, "/full_name")?, From::Github, kind);
            l.description = text(i, "/description");
            l.stars = i.get("stargazers_count").and_then(Value::as_u64);
            l.created = day(i, "/created_at");
            l.pushed = day(i, "/pushed_at");
            l.archived = i.get("archived").and_then(Value::as_bool) == Some(true);
            l.licence = Some(text(i, "/license/spdx_id").unwrap_or_else(|| "NONE".to_owned()));
            let topics = i.get("topics").and_then(Value::as_array);
            l.topics = topics
                .into_iter()
                .flatten()
                .filter_map(|t| t.as_str().map(str::to_owned))
                .collect();
            Some(l)
        })
        .collect())
}

/// npm lets anyone name any repository as a package's home, so a package counts only when its
/// scope or one of its maintainers has the repository owner's name.
fn npm(v: &Value, word: &str) -> Option<Vec<Listing>> {
    let list = v.get("objects")?.as_array()?;
    let kind = if word == "mcp-server" {
        Kind::Connection
    } else {
        Kind::Skill
    };
    let one = |o: &Value| {
        let name = text(o, "/package/name")?;
        let repo = owner_repo(&text(o, "/package/links/repository")?)?;
        let owner = repo.split('/').next()?.to_lowercase();
        let scope = name.strip_prefix('@').and_then(|n| n.split('/').next());
        let people = o.pointer("/package/maintainers").and_then(Value::as_array);
        let mut makers = people
            .into_iter()
            .flatten()
            .filter_map(|m| m.get("username").and_then(Value::as_str))
            .chain(scope);
        if !makers.any(|m| m.eq_ignore_ascii_case(&owner)) {
            return None;
        }
        let mut l = listing(&repo, From::Npm, Some(kind));
        l.kinds.insert(Kind::Package);
        l.description = text(o, "/package/description");
        l.downloads = o.pointer("/downloads/weekly").and_then(Value::as_u64);
        Some(l)
    };
    Some(list.iter().filter_map(one).collect())
}

/// The registry checked who may use `io.github.<owner>/`; the repository is only the publisher's
/// word, so its owner has to be the same.
fn server(s: &Value) -> Option<Listing> {
    let repo = owner_repo(&text(s, "/repository/url")?)?;
    let name = text(s, "/name")?;
    let owner = name.strip_prefix("io.github.")?.split('/').next()?;
    if !repo.split('/').next()?.eq_ignore_ascii_case(owner) {
        return None;
    }
    let mut l = listing(&repo, From::McpRegistry, Some(Kind::Connection));
    l.description = text(s, "/description");
    Some(l)
}

fn plugin(p: &Value) -> Option<Listing> {
    let repo = owner_repo(&text(p, "/source/url")?)?;
    let mut l = listing(&repo, From::Marketplace, Some(Kind::Tool));
    l.description = text(p, "/description");
    l.topics = text(p, "/category").into_iter().collect();
    Some(l)
}

#[cfg(test)]
mod tests;
