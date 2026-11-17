//! "Gather what I already know" (Stage L item L1.7, plan 18 §3.1; screen SY-03): the service's
//! half. It finds what the workspace already knows about a topic, drafts a note or a skill
//! through the compiler, has the connected agent write it through the bridge, and saves it as a
//! proposal.
//!
//! - **Local only.** The sources are the workspace's items and the enabled, unmuted sources'
//!   items, read from the one index ([`sy_index::items`], L3.2). Only live items count: a muted
//!   source's items never reach the agent (LS3). A source's item is read where it already sits on
//!   this machine (a local folder, or a local repository's working tree), and only when its bytes
//!   still have the hash the index holds. Nothing is fetched: no network, no checkout.
//! - **One search.** The workspace's text through the index's full-text search, and every live
//!   item's name, key and description. Up to [`LIMIT`] items, best first.
//! - **The compiler drafts, the agent writes.** [`sy_harness::compile::topic_draft`] gives the
//!   outline in the workspace's own conventions; the agent gets it with the numbered sources as
//!   data ([`sy_harness::gather::prompt`]), through [`Bridge::start_packed`].
//! - **Checked, then proposed.** When the run ends, [`sy_harness::gather::finish`] gates the
//!   answer and writes the Sources section (each source's path, where it came from and its hash).
//!   The file then goes through `propose_change`, the same as any agent's write: Synapse's own
//!   harness, the review context, the proposal store. Nothing here writes the workspace.
//!
//! The app reaches it through `gather_start` and `gather_run`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use serde_json::{Value, json};
use sy_harness::compile::TopicKind;
use sy_harness::gather::{Cited, Source};
use sy_index::Index;
use sy_index::items::{IndexItem, ItemQuery};
use sy_model::sources::{ItemKind, SourceKind};

use crate::bridge::{Bridge, RunState, Scope};
use crate::mcp::Surface;

/// The most sources one draft draws on.
pub const LIMIT: usize = 8;

/// What the search found, and what it left out with why.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub sources: Vec<Source>,
    pub notes: Vec<String>,
    /// The knowledge domain most of the found notes sit in, for where a note goes.
    pub domain: Option<String>,
}

fn words_query(words: &[String]) -> String {
    // Each word quoted, so nothing typed is read as search syntax; any word may match.
    words
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(" OR ")
}

/// The file a workspace item's text is in: a skill's `SKILL.md`, or the file itself.
fn item_file(i: &IndexItem) -> String {
    if i.kind == ItemKind::Skill && !i.path.ends_with(".md") {
        if i.path == "." {
            "SKILL.md".to_owned()
        } else {
            format!("{}/SKILL.md", i.path)
        }
    } else {
        i.path.clone()
    }
}

/// A source item's text where it sits on this machine, checked against the index's hash.
fn source_text(i: &IndexItem, location: &str, root: &Path) -> Result<String, String> {
    let cx = sy_source::Context::new(root, std::env::temp_dir());
    let base = match sy_source::tree::Where::of(location, &cx) {
        Ok(sy_source::tree::Where::Folder(dir)) => dir,
        Ok(sy_source::tree::Where::Git(g)) if Path::new(&g).is_dir() => PathBuf::from(g),
        _ => return Err("isn't on this machine; nothing is fetched".to_owned()),
    };
    let at = i.dir.as_deref().unwrap_or(&i.path);
    let rel = sy_source::tree::safe_rel(at).ok_or("has a key that isn't a plain path")?;
    let hash = sy_index::items::item_hash(&base, at).map_err(|e| e.to_string())?;
    if i.hash.as_deref() != Some(hash.as_str()) {
        return Err("changed since its source was listed; list it again".to_owned());
    }
    let full = base.join(rel);
    let file = if full.is_dir() {
        full.join("SKILL.md")
    } else {
        full
    };
    let bytes = sy_model::text::read_capped(&file).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Finds what the workspace and its live sources hold on a topic's words, best first.
pub fn find(ix: &Index, root: &Path, words: &[String]) -> Result<Found, String> {
    let e = |e: sy_index::index::Error| e.to_string();
    let live = ix.items(&ItemQuery::live()).map_err(e)?;
    let mut score: BTreeMap<(String, String), (i64, u32)> = BTreeMap::new();
    // The workspace's text: the full-text search, best first.
    if !words.is_empty() {
        for (rank, (file, _)) in ix
            .search(&words_query(words), 40)
            .map_err(e)?
            .iter()
            .enumerate()
        {
            if let Some(i) = ix.item_for_file(file).map_err(e)?
                && i.live
                && i.path != "."
            {
                let s = score
                    .entry((i.source.clone(), i.path.clone()))
                    .or_insert((0, i.order));
                s.0 += 40 - rank as i64;
            }
        }
    }
    // Every live item's name, key and description.
    for i in &live {
        let hay = format!(
            "{} {} {}",
            i.name,
            i.path,
            i.description.as_deref().unwrap_or_default()
        )
        .to_lowercase();
        let hits = words.iter().filter(|w| hay.contains(w.as_str())).count() as i64;
        if hits > 0 {
            let s = score
                .entry((i.source.clone(), i.path.clone()))
                .or_insert((0, i.order));
            s.0 += 20 * hits;
        }
    }
    let mut ranked: Vec<((String, String), (i64, u32))> = score.into_iter().collect();
    ranked.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.1.1.cmp(&b.1.1)));
    let lock = ix.items_lock().map_err(e)?;
    let mut found = Found::default();
    let mut domains: BTreeMap<String, usize> = BTreeMap::new();
    for ((source, path), _) in ranked {
        if found.sources.len() >= LIMIT {
            break;
        }
        let Some(i) = live.iter().find(|i| i.source == source && i.path == path) else {
            continue;
        };
        let Some(hash) = i.hash.clone() else {
            found
                .notes
                .push(format!("{} · {}: no local copy to read", i.source, i.path));
            continue;
        };
        let text = if i.source_kind == SourceKind::Workspace {
            let file = item_file(i);
            if file.split('/').any(|p| p == ".git" || p == "..") {
                continue;
            }
            sy_model::text::read_capped(root.join(&file))
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .map_err(|e| e.to_string())
        } else {
            let location = lock
                .source(&i.source)
                .map(|s| s.location.clone())
                .unwrap_or_default();
            source_text(i, &location, root)
        };
        let text = match text {
            Ok(t) => t,
            Err(why) => {
                found
                    .notes
                    .push(format!("{} · {}: {why}", i.source, i.path));
                continue;
            }
        };
        if i.source_kind == SourceKind::Workspace && i.kind == ItemKind::Knowledge {
            let parts: Vec<&str> = i.path.split('/').collect();
            if parts.len() >= 3 {
                *domains.entry(parts[1].to_owned()).or_default() += 1;
            }
        }
        found.sources.push(Source {
            n: found.sources.len() + 1,
            source: i.source.clone(),
            path: i.path.clone(),
            hash,
            name: i.name.clone(),
            text,
        });
    }
    found.domain = domains
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(d, _)| d);
    Ok(found)
}

/// Where a gathering stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "GatherState")]
pub enum State {
    /// The agent is writing the draft.
    Drafting,
    /// Written, checked and saved as a proposal.
    Proposed,
    /// Nothing local is on the topic: no agent ran.
    NothingFound,
    /// The answer failed the checks, or Synapse's harness refused the proposal.
    Refused,
    /// The run failed or was stopped.
    Failed,
}

/// One source as the screen's table shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "GatherSource")]
pub struct SourceView {
    pub n: u32,
    /// Its source's id (`workspace` for the workspace's own items).
    pub source: String,
    pub path: String,
    pub hash: String,
    pub name: String,
    /// What the draft took from it, once written.
    pub took: Option<String>,
}

/// One gathering, as the app shows it (SY-03's main column).
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "Gathering")]
pub struct Gathering {
    pub id: String,
    pub topic: String,
    #[ts(type = "\"note\" | \"skill\"")]
    pub kind: TopicKind,
    pub state: State,
    /// Where the draft would go.
    pub path: Option<String>,
    /// The draft: the compiler's outline while the agent writes, then the finished file.
    pub text: Option<String>,
    pub sources: Vec<SourceView>,
    /// The bridge run writing it.
    pub run: Option<String>,
    /// The saved proposal, once it is one.
    pub proposal: Option<String>,
    /// Why it was refused or failed, each a short line.
    pub reasons: Vec<String>,
    /// What the search left out, and why.
    pub notes: Vec<String>,
}

struct Entry {
    view: Gathering,
    account: String,
    sources: Vec<Source>,
    draft: Option<sy_harness::compile::Draft>,
    /// The answer is being checked: one poll does it.
    finishing: bool,
    /// Repeated work this skill is drafted for (L7.3).
    grow: Option<Grow>,
}

/// Repeated work a skill is drafted for ("Make this a skill", Stage L item L7.3). The evidence
/// goes to the agent as source [1], fenced as data like every source, and the proposal is
/// recorded with origin `grow`, a route test and the note that names the candidate, so the same
/// steps are never offered twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grow {
    /// The candidate's key (`sy_check::make_skill::Candidate::key`).
    pub key: String,
    /// What the agent reads about the steps (`sy_check::make_skill::evidence_text`).
    pub evidence: String,
    /// How many steps, and in how many sessions.
    pub steps: usize,
    pub sessions: usize,
}

impl Grow {
    /// The evidence as the first source: named by the candidate's key, hashed like any source.
    fn source(&self) -> Source {
        Source {
            n: 1,
            source: "synapse".to_owned(),
            path: format!("repeated-steps/{}", self.key),
            hash: format!("blake3:{}", blake3::hash(self.evidence.as_bytes()).to_hex()),
            name: "Repeated steps".to_owned(),
            text: self.evidence.clone(),
        }
    }

    /// The effect a drafted skill is judged by: the route test the gathering gives a skill, with
    /// origin `grow`, its note and the growth loop's window.
    fn effect(&self, mut effect: Value, topic: &str) -> Value {
        effect["origin"] = json!("grow");
        effect["class"] = json!("spoke");
        effect["note"] = json!(sy_check::make_skill::note(&self.key));
        effect["window_days"] = json!(sy_check::growth::WINDOW_DAYS);
        let topic: String = topic.chars().take(120).collect();
        effect["guess"] = json!(format!(
            "Asking for {topic} loads one skill instead of {} steps done by hand.",
            self.steps
        ));
        effect
    }

    fn why(&self, why: &str) -> String {
        let w = format!(
            "Same {} steps done by hand in {} sessions this month. {why}",
            self.steps, self.sessions
        );
        w.chars().take(500).collect()
    }
}

/// Opens the tools a gathering searches and proposes through, on a workspace.
pub type OpenSurface = dyn Fn(&Path) -> Result<Surface, String> + Send + Sync;

/// Every gathering this service started, while it runs.
pub struct Gatherer {
    open: Box<OpenSurface>,
    now: fn() -> String,
    all: Mutex<BTreeMap<String, Entry>>,
    counter: Mutex<u64>,
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

impl Gatherer {
    pub fn new(open: Box<OpenSurface>) -> Gatherer {
        Gatherer {
            open,
            now: today,
            all: Mutex::new(BTreeMap::new()),
            counter: Mutex::new(0),
        }
    }

    /// Searches, drafts the outline, and starts the agent on it. With nothing local on the topic,
    /// no agent runs and the gathering says so.
    pub fn start(
        &self,
        bridge: &Bridge,
        account: &str,
        workspace: &Path,
        topic: &str,
        kind: TopicKind,
    ) -> Result<Gathering, String> {
        self.start_with(bridge, account, workspace, topic, kind, None)
    }

    /// Drafts a skill for repeated work (L7.3): the same gathering, with the steps' evidence as
    /// source [1] and the proposal recorded as the growth loop's.
    pub fn start_grow(
        &self,
        bridge: &Bridge,
        account: &str,
        workspace: &Path,
        topic: &str,
        grow: Grow,
    ) -> Result<Gathering, String> {
        self.start_with(
            bridge,
            account,
            workspace,
            topic,
            TopicKind::Skill,
            Some(grow),
        )
    }

    fn start_with(
        &self,
        bridge: &Bridge,
        account: &str,
        workspace: &Path,
        topic: &str,
        kind: TopicKind,
        grow: Option<Grow>,
    ) -> Result<Gathering, String> {
        let topic = topic.trim();
        let words = sy_harness::compile::topic_words(topic);
        if words.is_empty() {
            return Err("say what to gather: a few words on the topic".to_owned());
        }
        if topic.chars().count() > 200 || topic.contains(['\n', '\r']) {
            return Err("a topic is one line of up to 200 characters".to_owned());
        }
        let surface = (self.open)(workspace)?;
        let mut ix = Index::open(&surface.db, &surface.root, surface.layout.clone())
            .map_err(|e| e.to_string())?;
        let (_, delta) = ix.refresh_delta().map_err(|e| e.to_string())?;
        ix.sync_items(Some(&delta)).map_err(|e| e.to_string())?;
        let mut found = find(&ix, &surface.root, &words)?;
        drop(ix);
        if let Some(g) = &grow {
            // The evidence leads; the workspace's own sources follow it, renumbered.
            found.sources.truncate(LIMIT - 1);
            for s in &mut found.sources {
                s.n += 1;
            }
            found.sources.insert(0, g.source());
        }
        let id = {
            let mut n = self.counter.lock().map_err(|e| e.to_string())?;
            *n += 1;
            format!(
                "gather-{}-{n}",
                chrono::Local::now().format("%Y%m%dT%H%M%S")
            )
        };
        let mut view = Gathering {
            id: id.clone(),
            topic: topic.to_owned(),
            kind,
            state: State::NothingFound,
            path: None,
            text: None,
            sources: found
                .sources
                .iter()
                .map(|s| SourceView {
                    n: s.n as u32,
                    source: s.source.clone(),
                    path: s.path.clone(),
                    hash: s.hash.clone(),
                    name: s.name.clone(),
                    took: None,
                })
                .collect(),
            run: None,
            proposal: None,
            reasons: vec![],
            notes: found.notes.clone(),
        };
        let mut draft = None;
        if !found.sources.is_empty() {
            let ws = sy_harness::Workspace::open(&surface.root, surface.layout.clone())?;
            let domain = found.domain.clone().unwrap_or_else(|| "general".to_owned());
            let d = sy_harness::compile::topic_draft(&ws, kind, topic, &domain, &(self.now)())
                .ok_or("this workspace's layout has no place for a new one")?;
            let context = sy_harness::gather::prompt(kind, topic, &d, &found.sources);
            let what = match kind {
                TopicKind::Note => "note",
                TopicKind::Skill => "skill",
            };
            let request = if grow.is_some() {
                format!(
                    "Make this a skill: the steps in source [1] keep being done by hand. Write the skill \"{topic}\" that does them, from the sources above."
                )
            } else {
                format!(
                    "Gather what I already know about \"{topic}\": write the {what} from the sources above."
                )
            };
            let scope = Scope {
                item: None,
                label: Some(format!("a new {what} on {}", words.join(" "))),
            };
            let run =
                bridge.start_packed(account, &surface.root, &request, scope, Some(context))?;
            view.state = State::Drafting;
            view.path = Some(d.path.clone());
            view.text = Some(d.content.clone());
            view.run = Some(run.id);
            draft = Some(d);
        }
        let entry = Entry {
            view: view.clone(),
            account: account.to_owned(),
            sources: found.sources,
            draft,
            finishing: false,
            grow,
        };
        self.all
            .lock()
            .map_err(|e| e.to_string())?
            .insert(id, entry);
        Ok(view)
    }

    /// One gathering as it stands. When its run has ended, the first call checks the answer and
    /// saves the proposal.
    pub fn get(&self, bridge: &Bridge, workspace: &Path, id: &str) -> Result<Gathering, String> {
        let (answer, draft, sources, account, topic, kind, grow) = {
            let mut all = self.all.lock().map_err(|e| e.to_string())?;
            let e = all
                .get_mut(id)
                .ok_or_else(|| format!("no gathering {id}"))?;
            if e.view.state != State::Drafting || e.finishing {
                return Ok(e.view.clone());
            }
            let Some(run_id) = e.view.run.clone() else {
                return Ok(e.view.clone());
            };
            let Some(run) = bridge.run(&run_id) else {
                return Ok(e.view.clone());
            };
            match run.state {
                RunState::Running => return Ok(e.view.clone()),
                RunState::Failed | RunState::Stopped => {
                    e.view.state = State::Failed;
                    e.view.reasons = run
                        .events
                        .iter()
                        .rev()
                        .find_map(|ev| match ev {
                            crate::bridge::Event::Failed { why } => Some(vec![why.clone()]),
                            _ => None,
                        })
                        .unwrap_or_else(|| vec!["the run was stopped".to_owned()]);
                    return Ok(e.view.clone());
                }
                RunState::Done => {}
            }
            e.finishing = true;
            (
                run.answer.unwrap_or_default(),
                e.draft.clone(),
                e.sources.clone(),
                e.account.clone(),
                e.view.topic.clone(),
                e.view.kind,
                e.grow.clone(),
            )
        };
        let outcome = self.conclude(
            workspace,
            &answer,
            draft,
            &sources,
            &account,
            &topic,
            kind,
            grow.as_ref(),
        );
        let mut all = self.all.lock().map_err(|e| e.to_string())?;
        let e = all
            .get_mut(id)
            .ok_or_else(|| format!("no gathering {id}"))?;
        e.finishing = false;
        match outcome {
            Ok((text, cited, proposal)) => {
                e.view.state = State::Proposed;
                e.view.text = Some(text);
                e.view.proposal = Some(proposal);
                for s in &mut e.view.sources {
                    s.took = cited
                        .iter()
                        .find(|c| c.n as u32 == s.n)
                        .map(|c| c.took.clone());
                }
                // A source the draft didn't draw on isn't one it used.
                e.view.sources.retain(|s| s.took.is_some());
            }
            Err(reasons) => {
                e.view.state = State::Refused;
                e.view.reasons = reasons;
            }
        }
        Ok(e.view.clone())
    }

    #[allow(clippy::too_many_arguments)]
    fn conclude(
        &self,
        workspace: &Path,
        answer: &str,
        draft: Option<sy_harness::compile::Draft>,
        sources: &[Source],
        account: &str,
        topic: &str,
        kind: TopicKind,
        grow: Option<&Grow>,
    ) -> Result<(String, Vec<Cited>, String), Vec<String>> {
        let draft = draft.ok_or_else(|| vec!["no draft".to_owned()])?;
        let done = sy_harness::gather::finish(&draft, answer, sources)?;
        let (title, why) =
            sy_harness::gather::proposal_words(kind, topic, &draft.path, done.cited.len());
        let surface = (self.open)(workspace).map_err(|e| vec![e])?;
        let rule = sy_harness::gather::rule_for(&surface.layout, &draft.path)
            .ok_or_else(|| vec![format!("no layout rule types {}", draft.path)])?;
        let mut effect = sy_harness::gather::effect(kind, topic, &draft.name, done.cited.len());
        let mut why = why;
        if let Some(g) = grow {
            effect = g.effect(effect, topic);
            why = g.why(&why);
        }
        let args = json!({
            "title": title,
            "why": why,
            "files": [{"path": draft.path, "text": done.text}],
            "rule": rule,
            "effect": effect,
        });
        // The same door as any agent's write: Synapse's harness, review context, the store.
        let agent = account.split('@').next().unwrap_or(account);
        let (said, is_error) = surface.call("propose_change", &args, Some(agent));
        if is_error {
            return Err(vec![said]);
        }
        let id = said
            .strip_prefix("Saved for review as ")
            .and_then(|r| r.split(':').next())
            .ok_or_else(|| vec![format!("the proposal wasn't saved: {said}")])?;
        Ok((done.text, done.cited, id.to_owned()))
    }
}

static HERE: OnceLock<Gatherer> = OnceLock::new();

/// This service's gatherer: the tools on the workspace with the app's defaults.
pub fn here() -> &'static Gatherer {
    HERE.get_or_init(|| Gatherer::new(Box::new(|ws: &Path| Surface::open(ws, None))))
}

fn param<'a>(params: &'a Value, name: &str) -> Result<&'a str, String> {
    params
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing parameter {name}"))
}

/// The local-API methods (`gather_*`) for SY-03.
pub fn api(
    g: &Gatherer,
    bridge: &Bridge,
    method: &str,
    params: &Value,
    workspace: &Path,
) -> Result<Value, String> {
    let to = |v: Gathering| serde_json::to_value(v).map_err(|e| e.to_string());
    match method {
        // Searches, drafts and starts the agent: `id` is the account, `kind` is note or skill.
        "gather_start" => {
            let kind = match params.get("kind").and_then(Value::as_str).unwrap_or("note") {
                "note" => TopicKind::Note,
                "skill" => TopicKind::Skill,
                other => return Err(format!("{other} isn't note or skill")),
            };
            to(g.start(
                bridge,
                param(params, "id")?,
                workspace,
                param(params, "topic")?,
                kind,
            )?)
        }
        "gather_run" => to(g.get(bridge, workspace, param(params, "id")?)?),
        other => Err(format!("no method {other}")),
    }
}

#[cfg(all(test, unix))]
mod tests;
