//! Making, editing and retiring a harness (Stage L item L4.6; plan 18 §5.4, screen SY-44): the
//! service's half. [`sy_harness::author`] holds the rules; this keeps each draft while the app is
//! open, runs the chat through the agent bridge, and saves every outcome as a proposal.
//!
//! - **A draft** starts from the form, from the chat, or from a harness to edit. It lives here
//!   until it's saved; nothing is written meanwhile.
//! - **The chat** sends the person's words with the draft so far (or nothing yet) to the connected
//!   agent ([`sy_harness::author::prompt`]). Its answer is read ([`sy_harness::author::answer`]):
//!   its words join the conversation and the harness it wrote becomes the draft, once the schema
//!   takes it. The agent never writes: its tools are Synapse's, and the prompt says not to.
//! - **Gaps** are filled with the compiler's own proposal, or accepted as they are.
//! - **Every write is a proposal** through [`Surface::propose_prepared`]: Synapse's own harness
//!   gates it (the rule it serves is the workspace's contract), then it is saved with its review
//!   context and an evaluator record (`origin: correct`). A harness proposal's review context
//!   names where it relaxes the gate. Applying it records the harness as reviewed.
//!
//! The app reaches it through `harness_author_*` and `harness_retire`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use serde_json::{Value, json};
use sy_harness::Harness;
use sy_harness::author::{self, DraftView, Form, GapStates};
use sy_harness::steward::Kind;

use crate::bridge::{Bridge, RunState, Scope};
use crate::mcp::Surface;

/// What a draft is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "HarnessAuthorMode")]
pub enum Mode {
    Create,
    Edit,
}

/// Where a draft stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "HarnessAuthorState")]
pub enum State {
    /// No harness yet: the chat or the form gives one.
    Empty,
    /// The agent is answering.
    Drafting,
    /// A harness to look at, change and save.
    Ready,
    /// Saved as a proposal.
    Saved,
}

/// One line of the conversation.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "HarnessAuthorTurn")]
pub struct Turn {
    /// `you` or `agent`.
    pub who: String,
    pub text: String,
    pub at: String,
    /// The agent app's name, on its turns.
    pub agent: Option<String>,
}

/// A draft as the app shows it (SY-44).
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "HarnessAuthoring")]
pub struct Authoring {
    /// The draft's own id, while the app is open.
    pub id: String,
    pub mode: Mode,
    pub state: State,
    pub turns: Vec<Turn>,
    /// The bridge run answering, while one does.
    pub run: Option<String>,
    pub draft: Option<DraftView>,
    /// The proposal it was saved as.
    pub proposal: Option<String>,
    /// Proposals that fill its gaps, by gap key.
    pub fills: BTreeMap<String, String>,
    /// Why the last step didn't take, each a short line.
    pub problems: Vec<String>,
}

struct Entry {
    mode: Mode,
    base: Option<Harness>,
    harness: Option<Harness>,
    reasons: BTreeMap<String, String>,
    states: GapStates,
    turns: Vec<Turn>,
    run: Option<(String, String)>,
    drafted_by: Option<String>,
    proposal: Option<String>,
    problems: Vec<String>,
}

/// Opens the tools a draft is gated and saved through, on a workspace.
pub type OpenSurface = dyn Fn(&Path) -> Result<Surface, String> + Send + Sync;

/// Every draft this service holds, while it runs.
pub struct Author {
    open: Box<OpenSurface>,
    now: fn() -> String,
    all: Mutex<BTreeMap<String, Entry>>,
    counter: Mutex<u64>,
}

fn local_now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

fn lock_err<T>(e: std::sync::PoisonError<T>) -> String {
    e.to_string()
}

impl Author {
    pub fn new(open: Box<OpenSurface>) -> Author {
        Author {
            open,
            now: local_now,
            all: Mutex::new(BTreeMap::new()),
            counter: Mutex::new(0),
        }
    }

    fn surface(&self, root: &Path) -> Result<Surface, String> {
        (self.open)(root)
    }

    fn workspace(s: &Surface) -> Result<sy_harness::Workspace, String> {
        sy_harness::Workspace::open(&s.root, s.layout.clone())
    }

    fn view(&self, root: &Path, id: &str, e: &Entry) -> Authoring {
        let draft = e.harness.as_ref().and_then(|h| {
            let s = self.surface(root).ok()?;
            let ws = Self::workspace(&s).ok()?;
            let today = (self.now)();
            Some(author::view(
                h,
                &ws,
                e.base.as_ref(),
                &e.reasons,
                &e.states,
                today.get(..10).unwrap_or_default(),
                &|_| None,
            ))
        });
        Authoring {
            id: id.to_owned(),
            mode: e.mode,
            state: if e.proposal.is_some() {
                State::Saved
            } else if e.run.is_some() {
                State::Drafting
            } else if e.harness.is_some() {
                State::Ready
            } else {
                State::Empty
            },
            turns: e.turns.clone(),
            run: e.run.as_ref().map(|(r, _)| r.clone()),
            draft,
            proposal: e.proposal.clone(),
            fills: e.states.filling.clone(),
            problems: e.problems.clone(),
        }
    }

    fn insert(&self, root: &Path, e: Entry) -> Result<Authoring, String> {
        let id = {
            let mut n = self.counter.lock().map_err(lock_err)?;
            *n += 1;
            format!(
                "harness-draft-{}-{n}",
                chrono::Local::now().format("%Y%m%dT%H%M%S")
            )
        };
        let v = self.view(root, &id, &e);
        self.all.lock().map_err(lock_err)?.insert(id, e);
        Ok(v)
    }

    fn with<T>(
        &self,
        id: &str,
        f: impl FnOnce(&mut Entry) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut all = self.all.lock().map_err(lock_err)?;
        let e = all
            .get_mut(id)
            .ok_or_else(|| format!("no draft {id}; start again"))?;
        f(e)
    }

    /// One draft as it stands.
    pub fn get(&self, root: &Path, id: &str) -> Result<Authoring, String> {
        let all = self.all.lock().map_err(lock_err)?;
        let e = all
            .get(id)
            .ok_or_else(|| format!("no draft {id}; start again"))?;
        Ok(self.view(root, id, e))
    }

    /// A new harness: empty for the chat, or from a filled form.
    pub fn create(&self, root: &Path, form: Option<&Form>) -> Result<Authoring, String> {
        let mut e = Entry {
            mode: Mode::Create,
            base: None,
            harness: None,
            reasons: BTreeMap::new(),
            states: GapStates::default(),
            turns: Vec::new(),
            run: None,
            drafted_by: None,
            proposal: None,
            problems: Vec::new(),
        };
        if let Some(f) = form {
            match author::apply(None, f) {
                Ok(h) => e.harness = Some(h),
                Err(p) => return Err(p.join("; ")),
            }
        }
        self.insert(root, e)
    }

    /// An edit of the copy the gate uses now: the workspace's own, else the library's. Synapse's
    /// own harness is refused.
    pub fn edit(&self, root: &Path, harness: &str) -> Result<Authoring, String> {
        if harness == sy_harness::steward::HARNESS {
            return Err(format!(
                "{harness} is Synapse's own harness: it changes only by a person's hand"
            ));
        }
        let (base, _) = sy_harness::gate::harness_for(root, harness)?;
        self.insert(
            root,
            Entry {
                mode: Mode::Edit,
                harness: Some(base.clone()),
                base: Some(base),
                reasons: BTreeMap::new(),
                states: GapStates::default(),
                turns: Vec::new(),
                run: None,
                drafted_by: None,
                proposal: None,
                problems: Vec::new(),
            },
        )
    }

    /// The form's changes, and the reasons given for an edit's loosenings. A form the schema
    /// refuses leaves the draft as it was and says why.
    pub fn form(
        &self,
        root: &Path,
        id: &str,
        form: Option<&Form>,
        reasons: Option<BTreeMap<String, String>>,
    ) -> Result<Authoring, String> {
        self.with(id, |e| {
            if e.proposal.is_some() {
                return Err("this draft is saved already".to_owned());
            }
            e.problems.clear();
            if let Some(f) = form {
                match author::apply(e.base.as_ref(), f) {
                    Ok(h) => e.harness = Some(h),
                    Err(p) => e.problems = p,
                }
            }
            if let Some(r) = reasons {
                e.reasons = r;
            }
            Ok(())
        })?;
        self.get(root, id)
    }

    /// The person's words to the agent: a new run with the draft so far.
    pub fn say(
        &self,
        bridge: &Bridge,
        root: &Path,
        id: &str,
        account: &str,
        words: &str,
    ) -> Result<Authoring, String> {
        let words = words.trim();
        if words.is_empty() {
            return Err("say what the harness is for".to_owned());
        }
        if words.chars().count() > 2000 {
            return Err("keep it under 2,000 characters".to_owned());
        }
        let (current, editing) = {
            let all = self.all.lock().map_err(lock_err)?;
            let e = all
                .get(id)
                .ok_or_else(|| format!("no draft {id}; start again"))?;
            if e.run.is_some() {
                return Err("the agent is still answering".to_owned());
            }
            if e.proposal.is_some() {
                return Err("this draft is saved already".to_owned());
            }
            (e.harness.clone(), e.mode == Mode::Edit)
        };
        let library = sy_harness::library::harnesses()?;
        let context = author::prompt(current.as_ref(), &library, editing);
        let label = match &current {
            Some(h) if editing => format!("the harness {}", h.id),
            Some(h) => format!("a new harness, {} (draft)", h.title),
            None => "a new harness (draft)".to_owned(),
        };
        let run = bridge.start_packed(
            account,
            root,
            words,
            Scope {
                item: None,
                label: Some(label),
            },
            Some(context),
        )?;
        let now = (self.now)();
        self.with(id, |e| {
            e.problems.clear();
            e.turns.push(Turn {
                who: "you".to_owned(),
                text: words.to_owned(),
                at: now,
                agent: None,
            });
            e.run = Some((run.id.clone(), account.to_owned()));
            Ok(())
        })?;
        self.get(root, id)
    }

    /// A draft as it stands; when its run has ended, the first call reads the answer.
    pub fn poll(&self, bridge: &Bridge, root: &Path, id: &str) -> Result<Authoring, String> {
        let Some((run_id, account)) = self.with(id, |e| Ok(e.run.clone()))? else {
            return self.get(root, id);
        };
        let Some(run) = bridge.run(&run_id) else {
            return self.get(root, id);
        };
        let now = (self.now)();
        let agent = account.split('@').next().unwrap_or(&account).to_owned();
        match run.state {
            RunState::Running => {}
            RunState::Failed | RunState::Stopped => {
                let why = run
                    .events
                    .iter()
                    .rev()
                    .find_map(|ev| match ev {
                        crate::bridge::Event::Failed { why } => Some(why.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "the run was stopped".to_owned());
                self.with(id, |e| {
                    e.run = None;
                    e.problems = vec![why];
                    Ok(())
                })?;
            }
            RunState::Done => {
                let text = run.answer.unwrap_or_default();
                self.with(id, |e| {
                    e.run = None;
                    match author::answer(&text) {
                        Ok(a) => {
                            if let Some(h) = a.harness {
                                match &e.base {
                                    Some(b) if b.id != h.id => {
                                        e.problems = vec![format!(
                                            "the agent's draft is {}, not {}; ask it to keep the id",
                                            h.id, b.id
                                        )];
                                    }
                                    _ => {
                                        e.harness = Some(h);
                                        e.drafted_by = Some(agent.clone());
                                    }
                                }
                            }
                            e.turns.push(Turn {
                                who: "agent".to_owned(),
                                text: if a.words.is_empty() {
                                    "Drafted.".to_owned()
                                } else {
                                    a.words
                                },
                                at: now.clone(),
                                agent: Some(agent.clone()),
                            });
                        }
                        Err(p) => {
                            e.turns.push(Turn {
                                who: "agent".to_owned(),
                                text: text.chars().take(600).collect(),
                                at: now.clone(),
                                agent: Some(agent.clone()),
                            });
                            e.problems = p;
                        }
                    }
                    Ok(())
                })?;
            }
        }
        self.get(root, id)
    }

    /// Fills a gap with the compiler's proposal (`fill`, or `own` for a file you already have),
    /// accepts it as it is (`accept`), or opens it again (`reopen`).
    pub fn gap(&self, root: &Path, id: &str, key: &str, action: &str) -> Result<Authoring, String> {
        let (h, drafted_by) = self.with(id, |e| {
            if e.proposal.is_some() {
                return Err("this draft is saved already".to_owned());
            }
            e.harness
                .clone()
                .map(|h| (h, e.drafted_by.clone()))
                .ok_or_else(|| "there's no draft yet".to_owned())
        })?;
        match action {
            "accept" => self.with(id, |e| {
                e.states.accepted.insert(key.to_owned());
                Ok(())
            })?,
            "reopen" => self.with(id, |e| {
                e.states.accepted.remove(key);
                Ok(())
            })?,
            "fill" | "own" => {
                let s = self.surface(root)?;
                let ws = Self::workspace(&s)?;
                let today = (self.now)();
                let today = today.get(..10).unwrap_or_default();
                let v = author::view(
                    &h,
                    &ws,
                    None,
                    &BTreeMap::new(),
                    &GapStates::default(),
                    today,
                    &|_| None,
                );
                let gap = v
                    .gaps
                    .iter()
                    .find(|g| g.key == key)
                    .ok_or_else(|| format!("no gap {key} in this draft"))?;
                let plan = author::plan(&h, &ws, today);
                let p = author::fill(&plan, key, action == "own", root)?;
                let first = p
                    .changes
                    .first()
                    .map(|c| c.path.clone())
                    .unwrap_or_default();
                let args = json!({
                    "rule": rule(&s)?,
                    "effect": author::gap_effect(&h.id, gap, &first),
                });
                let saved = s.propose_prepared(&p, &args, Kind::Change, drafted_by.as_deref())?;
                self.with(id, |e| {
                    e.states.filling.insert(key.to_owned(), saved.id.clone());
                    e.states.accepted.remove(key);
                    Ok(())
                })?;
            }
            other => return Err(format!("{other} isn't fill, own, accept or reopen")),
        }
        self.get(root, id)
    }

    /// Saves the draft as one proposal: a new harness file, or the workspace's copy one version
    /// up through the intent gate. Refused while a gap is open or a loosening is unexplained.
    pub fn save(&self, root: &Path, id: &str) -> Result<Authoring, String> {
        let v = self.get(root, id)?;
        if v.proposal.is_some() {
            return Ok(v);
        }
        let draft = v.draft.ok_or("there's no draft yet")?;
        if !draft.blocking.is_empty() {
            return Err(format!("not yet: {}", draft.blocking.join("; ")));
        }
        let (mode, base, h, reasons, drafted_by) = self.with(id, |e| {
            Ok((
                e.mode,
                e.base.clone(),
                e.harness.clone().ok_or("there's no draft yet")?,
                e.reasons.clone(),
                e.drafted_by.clone(),
            ))
        })?;
        let s = self.surface(root)?;
        let (p, action) = match (mode, &base) {
            (Mode::Edit, Some(b)) => (
                author::edit(b, &h, &reasons, root).map_err(|p| p.join("; "))?,
                "edit",
            ),
            _ => (
                author::create(&h, root, &sy_harness::library::harnesses()?)?,
                "create",
            ),
        };
        let args = json!({"rule": rule(&s)?, "effect": author::effect(action, &h.id)});
        let saved = match s.propose_prepared(&p, &args, Kind::Change, drafted_by.as_deref()) {
            Ok(saved) => saved,
            Err(why) => {
                self.with(id, |e| {
                    e.problems = vec![why.clone()];
                    Ok(())
                })?;
                return Err(why);
            }
        };
        self.with(id, |e| {
            e.proposal = Some(saved.id.clone());
            e.problems.clear();
            Ok(())
        })?;
        self.get(root, id)
    }

    /// Retires the workspace's copy of a harness to the archive, with provenance, as a proposal.
    pub fn retire(&self, root: &Path, harness: &str, reason: &str) -> Result<String, String> {
        let s = self.surface(root)?;
        let archive = sy_harness::steward::archive_dir(&s.layout, root);
        let today = (self.now)();
        let in_library = sy_harness::library::harnesses()?
            .iter()
            .any(|h| h.id == harness);
        let p = author::retire(
            harness,
            reason,
            root,
            &archive,
            today.get(..10).unwrap_or_default(),
            in_library,
        )?;
        let args = json!({"rule": rule(&s)?, "effect": author::effect("retire", harness)});
        Ok(s.propose_prepared(&p, &args, Kind::Retire, None)?.id)
    }
}

/// The workspace rule an authored harness serves: the workspace's contract, which says how its
/// work is held to a standard.
fn rule(s: &Surface) -> Result<String, String> {
    if s.root.join(&s.contract).is_file() {
        Ok(s.contract.clone())
    } else {
        Err(format!(
            "this workspace has no {}: a harness change names the rule it serves",
            s.contract
        ))
    }
}

static HERE: OnceLock<Author> = OnceLock::new();

/// This service's drafts: the tools on the workspace with the app's defaults.
pub fn here() -> &'static Author {
    HERE.get_or_init(|| Author::new(Box::new(|ws: &Path| Surface::open(ws, None))))
}

fn param<'a>(params: &'a Value, name: &str) -> Result<&'a str, String> {
    params
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing parameter {name}"))
}

/// The local-API methods (`harness_author_*`, `harness_retire`) for SY-44.
pub fn api(
    a: &Author,
    bridge: Option<&Bridge>,
    method: &str,
    params: &Value,
    root: &Path,
) -> Result<Value, String> {
    let to = |v: Authoring| serde_json::to_value(v).map_err(|e| e.to_string());
    let form = |v: &Value| -> Result<Option<Form>, String> {
        match v.get("form") {
            None | Some(Value::Null) => Ok(None),
            Some(f) => serde_json::from_value(f.clone())
                .map(Some)
                .map_err(|e| format!("the form: {e}")),
        }
    };
    let bridge = || bridge.ok_or_else(|| "the agent bridge isn't running".to_owned());
    match method {
        // A new draft: `form` fills it; without one the chat will.
        "harness_author_new" => to(a.create(root, form(params)?.as_ref())?),
        // Edit a harness by its id.
        "harness_author_edit" => to(a.edit(root, param(params, "harness")?)?),
        "harness_author_get" => match bridge() {
            Ok(b) => to(a.poll(b, root, param(params, "draft")?)?),
            Err(_) => to(a.get(root, param(params, "draft")?)?),
        },
        // The form's changes and the reasons for an edit's loosenings.
        "harness_author_form" => {
            let reasons = match params.get("reasons") {
                None | Some(Value::Null) => None,
                Some(r) => Some(
                    serde_json::from_value(r.clone()).map_err(|e| format!("the reasons: {e}"))?,
                ),
            };
            to(a.form(
                root,
                param(params, "draft")?,
                form(params)?.as_ref(),
                reasons,
            )?)
        }
        // The person's words to the agent: `id` is the account.
        "harness_author_say" => to(a.say(
            bridge()?,
            root,
            param(params, "draft")?,
            param(params, "id")?,
            param(params, "say")?,
        )?),
        "harness_author_gap" => to(a.gap(
            root,
            param(params, "draft")?,
            param(params, "gap")?,
            param(params, "action")?,
        )?),
        "harness_author_save" => to(a.save(root, param(params, "draft")?)?),
        "harness_retire" => Ok(json!({
            "proposal": a.retire(root, param(params, "harness")?, param(params, "reason")?)?
        })),
        other => Err(format!("no method {other}")),
    }
}

#[cfg(all(test, unix))]
mod tests;
