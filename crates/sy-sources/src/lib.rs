//! The sources engine, on its own (skill sources design, 2026-12-21): every operation on
//! `sources.lock` as one method that takes JSON and answers JSON, for the `sy-sources` command
//! line, its MCP server, and Warpcore when Synapse isn't installed. Nothing here needs the Synapse
//! app or its service.
//!
//! - **The same methods as Synapse's service.** Each one has the name and parameters the service
//!   gives it (`sources_*`, `adopt_*`), so a caller talks to either the same way.
//! - **Every write is a proposal.** A method that would change the workspace saves a proposal
//!   and writes nothing; `apply` writes it and `undo` takes it back exactly.
//!   Agents propose; a person applies ([`METHODS`] marks which methods write, and which can't be
//!   taken back).
//! - **Proposals live where Synapse keeps them.** The store is the folder beside the workspace's
//!   index in Synapse's data folder, the same one the `sy` command and the service read. So a
//!   proposal made here shows in Synapse's review when Synapse is installed, and is kept in that
//!   folder, the engine's own, when it isn't.
//! - **No new tokens.** Git runs as the device's own git with its own credential helper; the
//!   marketplace and MCP registry reads are public HTTPS.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sy_harness::steward::archive_dir;
use sy_model::layout::Layout;
use sy_model::node::NodeType;
use sy_model::sources::integration::{Group, Held, Permission, held};
use sy_model::sources::locked::{self as marks, Locked};
use sy_model::sources::{SourceKind, SourcesLock};
use sy_source::adopt::{self, Adopted, Answer, Ask};
use sy_source::approved::{self, Approvals};
use sy_source::copies::{Copies, Place};
use sy_source::gallery::{self, Gallery, Listing};
use sy_source::integrate::hold::{self, Hold};
use sy_source::integrate::locked as locking;
use sy_source::integrate::wording::{self, Requests};
use sy_source::integrate::{self, Add, Added, Settings, update};
use sy_source::nightly::{self, Scans};
use sy_write::Proposal;
use sy_write::store::{Fence, Saved, State, Store};

mod checks;
pub mod mcp;
mod teach;
mod usable;

/// What a method does to the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Reads only.
    Reads,
    /// Saves a proposal; writes nothing in the workspace.
    Proposes,
    /// Writes the workspace (applying or undoing a proposal).
    Writes,
}

/// One method: its name, what it does, its effect, and its parameters (name, JSON type, required,
/// what it is).
pub struct Method {
    pub name: &'static str,
    pub about: &'static str,
    pub effect: Effect,
    pub params: &'static [(&'static str, &'static str, bool, &'static str)],
}

const SOURCE: (&str, &str, bool, &str) = ("source", "string", true, "The source's id.");
const ITEM: (&str, &str, bool, &str) = ("item", "string", true, "The item's key in its source.");

const LIMITS: (&str, &str, bool, &str) = (
    "limits",
    "boolean",
    false,
    "The app keeps a chat that reads a clear risk from saved keys, asks before anything is sent, and runs none of its scripts. Only then may it have a locked part.",
);

/// Every method, in the order a person meets them.
pub const METHODS: &[Method] = &[
    Method {
        name: "sources_lock",
        about: "sources.lock as it is: the connected sources and every adopted item, with its mode, lifecycle state and pin.",
        effect: Effect::Reads,
        params: &[],
    },
    Method {
        name: "sources_offered",
        about: "What one source offers, listed through its connector.",
        effect: Effect::Reads,
        params: &[SOURCE],
    },
    Method {
        name: "sources_look",
        about: "What is inside a repository or folder, before connecting it: its skills, tools, packages, connections and docs, and what the checks found. Nothing in it runs.",
        effect: Effect::Reads,
        params: &[
            (
                "location",
                "string",
                true,
                "A URL, owner/repo, or a folder.",
            ),
            ("ref", "string", false, "A branch or tag."),
        ],
    },
    Method {
        name: "sources_reach",
        about: "What the parts of a repository or folder reach for, such as the person's messages, clipboard or an address on the internet, beside what each says it does. Whether the two fit is for the reader to judge. Nothing in it runs.",
        effect: Effect::Reads,
        params: &[
            (
                "location",
                "string",
                true,
                "A URL, owner/repo, or a folder.",
            ),
            ("ref", "string", false, "A branch, tag or commit."),
        ],
    },
    Method {
        name: "sources_connect",
        about: "Connect a source (a git repository, a marketplace, a skills or APM lock, an MCP registry, or a folder). It starts muted.",
        effect: Effect::Proposes,
        params: &[
            (
                "location",
                "string",
                true,
                "A URL, owner/repo, or a folder.",
            ),
            (
                "kind",
                "string",
                false,
                "The kind of source; found from the location when left out.",
            ),
            ("ref", "string", false, "A branch or tag, for a git source."),
        ],
    },
    Method {
        name: "integrations_gallery",
        about: "Integrations to suggest, from public lists. Answers from the last refresh. With refresh it asks the lists again, at most every 15 minutes. With text it searches them, and says why a match isn't suggested.",
        effect: Effect::Reads,
        params: &[
            ("refresh", "boolean", false, "Ask the lists again."),
            ("text", "string", false, "Words to search for."),
        ],
    },
    Method {
        name: "integrations_approvals",
        about: "Versions the nightly scan read that wait for the person's approval: what is in each, how its parts are rated, and what changed since the version they approved.",
        effect: Effect::Reads,
        params: &[],
    },
    Method {
        name: "integrations_scan",
        about: "Read the next repository worth approving, and keep what was found on this device. Says which one it read; none when there is nothing left to do today.",
        effect: Effect::Reads,
        params: &[],
    },
    Method {
        name: "integrations_approve",
        about: "Approve one exact version of a repository, or skip it, as a proposal.",
        effect: Effect::Proposes,
        params: &[
            (
                "id",
                "string",
                true,
                "The repository, as integrations_approvals has it.",
            ),
            ("commit", "string", true, "The version it showed."),
            (
                "skip",
                "boolean",
                false,
                "Hide this version until there is a newer one.",
            ),
        ],
    },
    Method {
        name: "integrations_list",
        about: "The repositories added as integrations: their parts, where each is on, and what each part may do.",
        effect: Effect::Reads,
        params: &[],
    },
    Method {
        name: "integrations_add",
        about: "Add a repository as an integration, as one proposal. Licensed parts are copied in; parts with no licence are linked at their commit. Scripts and hooks inside a part come back as asks and need consent first.",
        effect: Effect::Proposes,
        params: &[
            (
                "location",
                "string",
                true,
                "A URL, owner/repo, or a folder.",
            ),
            ("ref", "string", false, "A branch or tag."),
            (
                "commit",
                "string",
                false,
                "The commit sources_look showed, so what was seen is what is added.",
            ),
            (
                "parts",
                "array",
                false,
                "The parts to switch on, by id; every part but hooks when left out.",
            ),
            (
                "consent",
                "array",
                false,
                "The asks the person said yes to, by id.",
            ),
            (
                "phrases",
                "array",
                false,
                "The phrases the person approved, each with text and parts, and origin when it isn't their own. sources_look offers some.",
            ),
        ],
    },
    Method {
        name: "integrations_set",
        about: "Change an integration's settings, as one proposal: on, projects (all, none, or project ids), chats, review, permissions by group, each part's switch and permission, and what makes it fit a request: lead_when_fits, names, name_is_everyday_word, phrases, not_for and covers.",
        effect: Effect::Proposes,
        params: &[
            ("id", "string", true, "The integration's id."),
            (
                "settings",
                "object",
                true,
                "Only what changes; the rest stays as it is.",
            ),
        ],
    },
    Method {
        name: "integrations_order",
        about: "Say which integration leads when several fit a request, as one proposal.",
        effect: Effect::Proposes,
        params: &[(
            "stack",
            "array",
            true,
            "Every integration's id, top first, in lists that load together. One id is workspace, for the workspace's own skills.",
        )],
    },
    Method {
        name: "integrations_check",
        about: "Look for updates to one integration, or all of them. Within 15 minutes of the last check it answers with that one. Proposes nothing.",
        effect: Effect::Reads,
        params: &[("id", "string", false, "One integration; all when left out.")],
    },
    Method {
        name: "integrations_update",
        about: "Update an integration, as one proposal. A change that needs an answer waits until choices has one: take, keep (a local fork), quarantine (its copy stays, unused), or remove. Also switches on a part whose files aren't here yet, or one that was removed (take).",
        effect: Effect::Proposes,
        params: &[
            ("id", "string", true, "The integration's id."),
            (
                "commit",
                "string",
                false,
                "The commit integrations_check found.",
            ),
            (
                "choices",
                "object",
                false,
                "By part id: take, keep, quarantine or remove. For a new part: take or off.",
            ),
            (
                "consent",
                "array",
                false,
                "The asks the person said yes to, by id.",
            ),
        ],
    },
    Method {
        name: "integrations_hold",
        about: "Take parts of an integration out of use, or bring them back, as one proposal. Needs no network. Quarantined keeps the copy unused; removed deletes it. A removed copy comes back with integrations_update instead.",
        effect: Effect::Proposes,
        params: &[
            ("id", "string", true, "The integration's id."),
            (
                "parts",
                "object",
                true,
                "By part id: quarantined, removed, or null to restore.",
            ),
        ],
    },
    Method {
        name: "integrations_copies",
        about: "Make this device's own copies of the parts that aren't in the workspace, so they work offline. Says which it couldn't. Nothing in the workspace changes, and nothing downloaded is run.",
        effect: Effect::Reads,
        params: &[
            (
                "id",
                "string",
                false,
                "With part: get a clean copy of that one.",
            ),
            ("part", "string", false, "The part's id."),
        ],
    },
    Method {
        name: "integrations_unlock",
        about: "Unlock a part that was added as a clear risk, as one proposal. Its own permission holds from then on, on every device. Only when the person asked for it.",
        effect: Effect::Proposes,
        params: &[
            ("id", "string", true, "The integration's id."),
            ("part", "string", true, "The part's id."),
        ],
    },
    Method {
        name: "integrations_fit",
        about: "Which integration fits a request, by fixed rules: what leads, what backs it up, and each skill to follow with its text. ask is a term that was probably meant and wasn't close enough; ask the person. leads is empty when none does, and fit is null when none is on there.",
        effect: Effect::Reads,
        params: &[
            (
                "request",
                "string",
                true,
                "What the person asked, word for word.",
            ),
            (
                "project",
                "string",
                false,
                "The project's id, or outside for a chat in none.",
            ),
            ("chat", "string", false, "The chat's id."),
            (
                "can_ask",
                "string",
                false,
                "How a question can be shown: card, line or none.",
            ),
            (
                "set_aside",
                "array",
                false,
                "Integration and phrase pairs this chat turned down.",
            ),
            (
                "employer",
                "boolean",
                false,
                "The work is in an employer's repository, or one nobody could identify.",
            ),
            LIMITS,
            (
                "before",
                "object",
                false,
                "The chat's last request and the integration and phrase pairs that led it: { request, led }. What the new request corrects is remembered on this device, and comes back in set_aside.",
            ),
        ],
    },
    Method {
        name: "integrations_answer",
        about: "Remember a near-miss question on this device: first none when it's shown, then what the person said. always makes the term stand for the phrase, once does so in this chat.",
        effect: Effect::Reads,
        params: &[
            (
                "term",
                "string",
                true,
                "The term asked about, as ask gave it.",
            ),
            ("phrase", "string", true, "The phrase it probably means."),
            ("integration", "string", true, "The integration's id."),
            ("chat", "string", true, "The chat's id."),
            ("answer", "string", true, "always, once, no or none."),
        ],
    },
    Method {
        name: "integrations_part",
        about: "What one part holds, from this device's copy: its text files and its hash, and one file's text. Works offline. A part that is paused, held or set to never isn't read.",
        effect: Effect::Reads,
        params: &[
            ("id", "string", true, "The integration's id."),
            ("part", "string", true, "The part's id."),
            (
                "file",
                "string",
                false,
                "A file in it; its own first page when left out.",
            ),
            LIMITS,
        ],
    },
    Method {
        name: "integrations_remove",
        about: "Remove an integration, as one proposal: its settings, links, and copies. A copy someone edited stays.",
        effect: Effect::Proposes,
        params: &[("id", "string", true, "The integration's id.")],
    },
    Method {
        name: "adopt_preview",
        about: "The adopt gate for one item: its licence, what it brings, where it lands, and its hash.",
        effect: Effect::Reads,
        params: &[
            SOURCE,
            ITEM,
            ("link", "boolean", false, "Link instead of copy."),
            (
                "place",
                "string",
                false,
                "Where to put the copy; the workspace's own place when left out.",
            ),
        ],
    },
    Method {
        name: "adopt_propose",
        about: "Adopt one item through the gate, as a proposal. Needs the gate's hash, and consent for each thing the gate asks about.",
        effect: Effect::Proposes,
        params: &[
            SOURCE,
            ITEM,
            (
                "hash",
                "string",
                true,
                "The hash the gate showed, so what was seen is what is written.",
            ),
            (
                "consent",
                "array",
                false,
                "What the gate asked consent for, each by name.",
            ),
            ("link", "boolean", false, "Link instead of copy."),
            ("place", "string", false, "Where to put the copy."),
        ],
    },
    Method {
        name: "sources_park",
        about: "Park an item: off, with no update checks; its files stay. What Remove does.",
        effect: Effect::Proposes,
        params: &[SOURCE, ITEM],
    },
    Method {
        name: "sources_unpark",
        about: "Make a parked item active again.",
        effect: Effect::Proposes,
        params: &[SOURCE, ITEM],
    },
    Method {
        name: "sources_archive",
        about: "Archive an item: its files move to the workspace's archive folder, logged with their origin.",
        effect: Effect::Proposes,
        params: &[SOURCE, ITEM],
    },
    Method {
        name: "sources_restore",
        about: "Bring an archived item back where it was.",
        effect: Effect::Proposes,
        params: &[SOURCE, ITEM],
    },
    Method {
        name: "sources_delete",
        about: "Delete an item's files; its entry stays as a tombstone, so it can be fetched again.",
        effect: Effect::Proposes,
        params: &[SOURCE, ITEM],
    },
    Method {
        name: "sources_refetch",
        about: "Fetch a deleted item again at its pin. Its source must be connected.",
        effect: Effect::Proposes,
        params: &[SOURCE, ITEM],
    },
    Method {
        name: "sources_forget",
        about: "Erase a deleted item's tombstone. Needs its name typed, as the person typed it.",
        effect: Effect::Proposes,
        params: &[
            SOURCE,
            ITEM,
            ("name", "string", true, "The item's name, typed."),
        ],
    },
    Method {
        name: "sources_disconnect_ask",
        about: "What disconnecting a source would do: which of its items are copies and which are links.",
        effect: Effect::Reads,
        params: &[SOURCE],
    },
    Method {
        name: "sources_disconnect",
        about: "Disconnect a source. Nothing is deleted: copies are detached, links are copied in at their pins (or archived), and the exports are written.",
        effect: Effect::Proposes,
        params: &[
            SOURCE,
            (
                "linked",
                "string",
                false,
                "snapshot (the default) or archive.",
            ),
        ],
    },
    Method {
        name: "sources_check",
        about: "Check sources for updates now. New changes go to the inbox; each adopted item whose upstream moved gets one update proposal.",
        effect: Effect::Proposes,
        params: &[(
            "all",
            "boolean",
            false,
            "Every listened source, not only those due.",
        )],
    },
    Method {
        name: "sources_drift",
        about: "Each adopted item checked against its pin and its copy. Reads only, offline.",
        effect: Effect::Reads,
        params: &[],
    },
    Method {
        name: "sources_export",
        about: "List adopted items in skills-lock.json, the Claude marketplace and apm.yml, so other tools keep working with them.",
        effect: Effect::Proposes,
        params: &[(
            "formats",
            "array",
            false,
            "Any of skills-lock, marketplace, apm; all when left out.",
        )],
    },
    Method {
        name: "sources_scan",
        about: "Record where an existing workspace's items came from, read from their own origin fields and Claude Code's plugin settings.",
        effect: Effect::Proposes,
        params: &[(
            "claude",
            "boolean",
            false,
            "Read Claude Code's plugin settings on this device (the default).",
        )],
    },
    Method {
        name: "proposals",
        about: "The saved proposals for this workspace, newest last.",
        effect: Effect::Reads,
        params: &[],
    },
    Method {
        name: "apply",
        about: "Apply a saved proposal: write its files. For a person to run, after reading it.",
        effect: Effect::Writes,
        params: &[("id", "string", true, "The proposal's id.")],
    },
    Method {
        name: "undo",
        about: "Take an applied proposal back exactly.",
        effect: Effect::Writes,
        params: &[("id", "string", true, "The proposal's id.")],
    },
];

/// The method called `name`.
pub fn method(name: &str) -> Option<&'static Method> {
    METHODS.iter().find(|m| m.name == name)
}

/// The engine over one workspace.
pub struct Engine {
    pub root: PathBuf,
    pub cx: sy_source::Context,
    pub store: Store,
    /// Where the listener keeps its inbox and what it saw last.
    pub state: PathBuf,
    /// Where this device keeps what the workspace's other tools read too: `usable-parts/` and
    /// `copies/`. [`Engine::open`] uses the real one.
    pub device: PathBuf,
    /// How long a file must have been still before applying writes over it.
    pub quiet: std::time::Duration,
}

impl Engine {
    /// The engine for the workspace at `root`, with Synapse's folders on this device.
    pub fn open(root: &Path) -> Result<Engine, String> {
        let root = root
            .canonicalize()
            .map_err(|e| format!("{}: {e}", root.display()))?;
        let db = sy_index::Index::default_path(&root).ok_or("no data folder on this device")?;
        let cache = sy_source::Context::default_cache().ok_or("no cache folder on this device")?;
        let state = sy_source::listen::state_path(&root).ok_or("no data folder on this device")?;
        let mut e = Engine::with(
            &root,
            cache,
            Store::at(&db.with_extension("proposals")),
            state,
        );
        e.device = sy_source::copies::device_dir().ok_or("no home folder on this device")?;
        Ok(e)
    }

    /// The engine with its folders named, for tests and for a caller that keeps its own.
    pub fn with(root: &Path, cache: PathBuf, store: Store, state: PathBuf) -> Engine {
        Engine {
            root: root.to_path_buf(),
            cx: sy_source::Context::new(root, cache),
            store,
            device: state.with_extension("device"),
            state,
            quiet: sy_write::proposal::QUIET,
        }
    }

    fn lock(&self) -> Result<SourcesLock, String> {
        sy_write::sources::read(&self.root)?
            .ok_or_else(|| "There's no sources.lock yet. Connect a source first.".to_owned())
    }

    fn lock_or_new(&self) -> Result<SourcesLock, String> {
        Ok(sy_write::sources::read(&self.root)?.unwrap_or_default())
    }

    fn layout(&self) -> Result<Layout, String> {
        sy_plan::dialect::layout(&sy_plan::dialect::detect(&self.root).dialect)
    }

    fn save(&self, p: &Proposal) -> Result<Value, String> {
        Ok(saved_json(&self.store.save(p, &now())?))
    }

    fn save_or_null(&self, p: Option<&Proposal>) -> Result<Value, String> {
        p.map_or(Ok(Value::Null), |p| self.save(p))
    }

    /// Where the last check of each integration is kept, beside the listener's state.
    fn checks_path(&self) -> PathBuf {
        self.state.with_extension("integrations.json")
    }

    fn key(&self) -> String {
        sy_source::copies::key(&self.root)
    }

    /// This device's own copies of this workspace's integrations.
    pub fn copies(&self) -> Copies {
        Copies::at(self.device.join("copies").join(self.key()))
    }

    /// Brings this device's usable-parts file up to date with the lock and the last check. Called
    /// after either changes. A failure here doesn't undo what was done, so it is only returned.
    pub fn note_usable(&self) -> Result<(), String> {
        let lock = self.lock_or_new()?;
        let parts = usable::parts(&lock, &checks::read(&self.checks_path()), &self.copies());
        let at = self.device.join("usable-parts");
        usable::write(
            &at.join(format!("{}.json", self.key())),
            &parts,
            &ledger_now(),
        )
    }

    /// Makes this device's missing copies, and says which it couldn't.
    fn make_copies(&self, lock: &SourcesLock) -> Result<Value, String> {
        /// One at a time: two would download the same thing.
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ONE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let failed = self.copies().sync(
            lock,
            &Locked::read(&self.root),
            &self.cx,
            &sy_source::copies::Installed,
        );
        self.copies().mark(lock);
        self.note_usable()?;
        Ok(json!(failed))
    }

    /// The daily look at the integrations: checks each one last tried a day ago, and makes any
    /// copy this device is missing, then or when the lock has changed. Does nothing on a workspace with none.
    pub fn daily(&self) -> Result<(), String> {
        let lock = self.lock_or_new()?;
        if lock.integrations.is_empty() {
            return Ok(());
        }
        let now = chrono::Utc::now();
        let day = chrono::Duration::days(1);
        let aimed = self.aimed(lock.clone())?;
        let seen = checks::read(&self.checks_path());
        let due: Vec<&str> = lock
            .integrations
            .iter()
            .filter(|i| {
                let tried = seen.get(&i.id).and_then(|l| l.tried);
                tried.is_none_or(|t| now - t >= day)
            })
            .map(|i| i.id.as_str())
            .collect();
        for id in &due {
            checks::run(&aimed, Some(id), &self.cx, &self.checks_path(), now)?;
        }
        if !due.is_empty() || !self.copies().marked(&lock) {
            self.make_copies(&lock)?;
        }
        Ok(())
    }

    /// The gallery, kept beside the listener's state, one for every workspace.
    fn gallery(&self, refresh: bool, now: DateTime<Utc>) -> Result<Gallery, String> {
        /// One refresh at a time: a second waits, then finds the first one's answer fresh.
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let path = self.state.with_file_name("gallery.json");
        if !refresh {
            return Ok(Gallery::load(&path));
        }
        let _one = ONE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut g = Gallery::load(&path);
        if g.refresh(&*self.cx.http, now) {
            g.store(&path)?;
        }
        Ok(g)
    }

    /// Where this device keeps what the nightly scan found, one for every workspace.
    fn scans_path(&self) -> PathBuf {
        self.state.with_file_name("scans.json")
    }

    /// Reads the next repository worth approving. Returns its id.
    fn scan_next(&self) -> Result<Option<String>, String> {
        /// One at a time: two would read the same one.
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ONE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = chrono::Utc::now();
        let approvals = Approvals::read(&self.root)?;
        let used = added(&self.lock_or_new()?);
        let kept = self.gallery(false, now)?;
        let g = if kept.stale(now) {
            self.gallery(true, now)?
        } else {
            kept
        };
        let all = approvals.listed(g.listings(now));
        let path = self.scans_path();
        let mut scans = Scans::load(&path);
        let Some(l) = nightly::next(&scans, &approvals, &all, &used, now) else {
            return Ok(None);
        };
        scans.scan(l, &approvals, &self.cx, now);
        scans.store(&path)?;
        Ok(Some(l.id.clone()))
    }

    /// The lock with each integration that was added at an approved version looking at the version
    /// approved now. One added by hand follows its repository.
    fn aimed(&self, mut lock: SourcesLock) -> Result<SourcesLock, String> {
        let approvals = Approvals::read(&self.root)?;
        let ids: Vec<&String> = lock.integrations.iter().map(|i| &i.id).collect();
        for s in lock.sources.iter_mut().filter(|s| ids.contains(&&s.id)) {
            let pinned = s.git_ref.as_deref().is_some_and(sy_source::tree::is_commit);
            if let Some(a) = approvals.get(&repo_id(&s.location)).filter(|_| pinned) {
                s.git_ref = Some(a.pin.commit.clone());
            }
        }
        Ok(lock)
    }

    /// Saves an add or an update with the fence its adopted parts need.
    fn save_added(&self, a: &Added, layout: &Layout, now: &str) -> Result<Value, String> {
        let saved = match &a.proposal {
            None => Value::Null,
            Some(p) => {
                let fence = adopt_fence(&self.root, layout, p, &a.adopted, now)?;
                fence.check(p.effective().map(|c| c.path.as_str()))?;
                saved_json(&self.store.save_fenced(p, now, &fence)?)
            }
        };
        Ok(json!({ "proposal": saved, "integration": a.integration, "asks": a.asks }))
    }

    /// Runs one method.
    pub fn call(&self, name: &str, params: &Value) -> Result<Value, String> {
        let s = |k: &str| {
            params
                .get(k)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("missing parameter {k}"))
        };
        let opt = |k: &str| {
            params
                .get(k)
                .and_then(Value::as_str)
                .filter(|v| !v.trim().is_empty())
        };
        let root = self.root.as_path();
        let day = today();
        match name {
            "sources_lock" => {
                let lock = self.lock_or_new()?;
                Ok(json!({ "sources": lock.sources, "entries": lock.entries }))
            }
            "sources_offered" => {
                let lock = self.lock()?;
                let id = s("source")?;
                let source = lock
                    .source(id)
                    .ok_or_else(|| format!("{id} isn't connected"))?;
                let l = sy_source::list(source, &self.cx).map_err(|e| e.to_string())?;
                Ok(json!({ "items": l.items, "notes": l.notes, "commit": l.commit }))
            }
            "sources_look" => {
                let l = sy_source::look::look(s("location")?.trim(), opt("ref"), &self.cx)?;
                // The phrases its own words offer, for the person to approve when adding it.
                let phrases = wording::offered(&l, &Requests::read(root));
                Ok(json!({ "look": l, "phrases": phrases }))
            }
            "sources_reach" => {
                let r = sy_source::reach::reach(s("location")?.trim(), opt("ref"), &self.cx)?;
                Ok(json!(r))
            }
            "sources_connect" => {
                let location = s("location")?.trim();
                let kind: SourceKind = match opt("kind") {
                    Some(k) => serde_json::from_value(Value::String(k.to_owned()))
                        .map_err(|_| format!("{k} isn't a kind of source"))?,
                    None => sy_source::detect(location, &self.cx).map_err(|e| e.to_string())?,
                };
                let lock = self.lock_or_new()?;
                let (new, source) = sy_source::connect(&lock, kind, location, opt("ref"), &day)?;
                let title = format!("Connect {}, muted", source.id);
                let why = "A new source starts muted: nothing from it reaches an agent until you adopt it.";
                let p = sy_write::sources::propose(root, &new, &title, why)?;
                Ok(json!({ "proposal": self.save_or_null(p.as_ref())?, "source": source.id }))
            }
            "integrations_list" => {
                let lock = self.lock_or_new()?;
                let seen = checks::read(&self.checks_path());
                let all = integrations_json(&lock, &Locked::read(root), &seen, &self.copies());
                Ok(json!({ "integrations": all, "stack": lock.stack }))
            }
            "integrations_add" => {
                let layout = self.layout()?;
                let now = now();
                let what: Add =
                    serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
                let lock = self.lock_or_new()?;
                let a = integrate::add(root, &self.cx, &lock, Some(&layout), &what, &day)?;
                self.save_added(&a, &layout, &now)
            }
            "integrations_update" => {
                let layout = self.layout()?;
                let what: update::Update =
                    serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
                let lock = self.aimed(self.lock()?)?;
                let archive = archive_dir(&layout, root);
                let a =
                    update::update(root, &self.cx, &lock, Some(&layout), &what, &archive, &day)?;
                self.save_added(&a, &layout, &now())
            }
            "integrations_gallery" => {
                let now = chrono::Utc::now();
                let refresh = params.get("refresh").and_then(Value::as_bool) == Some(true);
                let g = self.gallery(refresh, now)?;
                // A list that doesn't read approves nothing.
                let approvals = Approvals::read(root).unwrap_or_default();
                let (listings, failed) = match opt("text") {
                    Some(t) => g.search(t, &*self.cx.http, now),
                    None => {
                        let mut all = approvals.listed(g.listings(now));
                        all.retain(|l| l.out.is_none() || approvals.get(&l.id).is_some());
                        (all, None)
                    }
                };
                let lock = self.lock_or_new()?;
                let mut v = gallery_json(&g, &listings, failed.as_ref(), &lock, now);
                for l in v["listings"].as_array_mut().into_iter().flatten() {
                    let pin = l["id"].as_str().and_then(|id| approvals.get(id));
                    l["approved"] = json!(pin.map(|a| &a.pin));
                }
                Ok(v)
            }
            "integrations_scan" => Ok(json!({ "scanned": self.scan_next()? })),
            "integrations_approvals" => {
                let approvals = Approvals::read(root)?;
                let used = added(&self.lock_or_new()?);
                let scans = Scans::load(&self.scans_path());
                let mut waiting = Vec::new();
                for scan in scans.waiting(&approvals) {
                    let (has, had) = (used.contains(&scan.id), approvals.get(&scan.id));
                    // One added by hand before anyone approved it needs no approval now.
                    if has && had.is_none() {
                        continue;
                    }
                    let mut v = json!(scan);
                    v["approved"] = json!(had.map(|a| &a.pin));
                    v["used"] = json!(has);
                    waiting.push(v);
                }
                Ok(json!({
                    "waiting": waiting,
                    "scanned": scans.last(),
                    "approved": approvals.approved.len(),
                }))
            }
            "integrations_approve" => {
                let (id, commit) = (s("id")?, s("commit")?);
                let scans = Scans::load(&self.scans_path());
                let scan = scans.by.get(id).filter(|x| x.not.is_none());
                let scan = scan
                    .filter(|x| x.commit == commit)
                    .ok_or("It changed since it was shown. Look again.")?;
                let skip = params.get("skip").and_then(Value::as_bool) == Some(true);
                let p = approved::decide(root, scan, !skip, &day)?;
                Ok(json!({ "proposal": self.save(&p)? }))
            }
            "integrations_check" => {
                let lock = self.lock_or_new()?;
                let one = opt("id");
                if let Some(id) = one
                    && !lock.integrations.iter().any(|i| i.id == id)
                {
                    return Err(format!("no integration {id}"));
                }
                let now = chrono::Utc::now();
                let aimed = self.aimed(lock.clone())?;
                let seen = checks::run(&aimed, one, &self.cx, &self.checks_path(), now)?;
                self.note_usable()?;
                let mut all = integrations_json(&lock, &Locked::read(root), &seen, &self.copies());
                all.retain(|v| one.is_none_or(|id| v["id"] == id));
                Ok(json!({ "integrations": all }))
            }
            "integrations_remove" => {
                let archive = archive_dir(&self.layout()?, root);
                let (p, stays) = update::remove(root, &self.lock()?, s("id")?, &archive, &day)?;
                Ok(json!({ "proposal": self.save(&p)?, "kept": stays }))
            }
            "integrations_hold" => {
                let what: Hold =
                    serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
                let archive = archive_dir(&self.layout()?, root);
                let p = hold::hold(root, &self.lock()?, &what, &archive, &day)?;
                Ok(json!({ "proposal": self.save_or_null(p.as_ref())? }))
            }
            "integrations_unlock" => {
                let archive = archive_dir(&self.layout()?, root);
                let lock = self.lock()?;
                let p = locking::unlock(root, &lock, s("id")?, s("part")?, &archive, &day)?;
                Ok(json!({ "proposal": self.save(&p)? }))
            }
            "integrations_copies" => {
                let lock = self.lock_or_new()?;
                if let (Some(id), Some(part)) = (opt("id"), opt("part")) {
                    let i = lock.integrations.iter().find(|i| i.id == id);
                    let p = i.and_then(|i| Some((i, i.parts.iter().find(|p| p.id == part)?)));
                    let (i, p) = p.ok_or("no such part")?;
                    self.copies().forget(&lock, i, p);
                }
                let failed = self.make_copies(&lock)?;
                let seen = checks::read(&self.checks_path());
                let all = integrations_json(&lock, &Locked::read(root), &seen, &self.copies());
                Ok(json!({ "integrations": all, "failed": failed }))
            }
            "integrations_fit" => {
                let asking: sy_route::integrations::Asking =
                    serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
                let (project, caller) = asking.split();
                let router = sy_route::Router::load_on(root, &self.device);
                let request = s("request")?;
                let mut now = teach::Now {
                    device: &self.device,
                    root,
                    day: &day,
                    chat: caller.chat.clone(),
                    employer: caller.employer,
                    events: Vec::new(),
                };
                let mut caller = caller;
                if let Some(before) = params.get("before").filter(|b| !b.is_null()) {
                    let before: teach::Before =
                        serde_json::from_value(before.clone()).map_err(|e| e.to_string())?;
                    let said = router.said(request, &project, &caller);
                    let earlier = teach::Earlier {
                        said: router.said(&before.request, &project, &caller),
                        held: router.held(&before.request, &project, &caller),
                    };
                    let aside = now.corrected(request, &before, &earlier, &said);
                    caller.set_aside.extend(aside);
                }
                let aside = caller.set_aside.clone();
                let route = router.route_for(request, &project, &caller);
                if let Some(i) = &route.integrated {
                    now.led(&i.order.leads, &i.parts);
                }
                // A choice the person can still use beats a note about it.
                let _ = now.save();
                let fit = route.integrated.map(|i| fit_json(root, &i));
                Ok(json!({ "fit": fit, "set_aside": aside }))
            }
            "integrations_answer" => {
                let answer: teach::Said = serde_json::from_value(json!(s("answer")?))
                    .map_err(|_| "answer is always, once, no or none")?;
                let means = (s("integration")?.to_owned(), s("phrase")?.to_owned());
                teach::answered(
                    &self.device,
                    root,
                    s("term")?,
                    answer,
                    means,
                    s("chat")?,
                    &day,
                )?;
                Ok(json!({ "ok": true }))
            }
            "integrations_part" => {
                let lock = self.lock_or_new()?;
                let i = lock
                    .integrations
                    .iter()
                    .find(|i| Some(i.id.as_str()) == opt("id"))
                    .ok_or("no such integration")?;
                let p = i
                    .parts
                    .iter()
                    .find(|p| Some(p.id.as_str()) == opt("part"))
                    .ok_or("no such part")?;
                let seen = checks::read(&self.checks_path());
                let all = integrations_json(&lock, &Locked::read(root), &seen, &self.copies());
                let mut here = all.iter().filter(|v| v["id"] == json!(i.id));
                let mut parts = here
                    .next()
                    .and_then(|v| v["parts"].as_array())
                    .into_iter()
                    .flatten();
                let now = parts.find(|v| v["id"] == json!(p.id));
                let copies = self.copies();
                let shut = Locked::read(root).is_locked(&lock, &i.id, p);
                if shut {
                    if params.get("limits") != Some(&json!(true)) {
                        return Err(format!("{} is a clear risk, and locked", p.name));
                    }
                    if copies.found(&lock, i, p).is_some() && !copies.intact(&lock, i, p) {
                        return Err(format!("{} was changed on this device", p.name));
                    }
                }
                let key = if shut { "limited" } else { "allowed" };
                if !p.on || now.is_none_or(|v| v[key] == json!(Permission::Never)) {
                    return Err(format!("{} isn't in use", p.name));
                }
                let at = match copies.place(&lock, i, p) {
                    Place::Workspace(at) => Some(root.join(at)),
                    _ => copies.found(&lock, i, p),
                };
                let at = at.ok_or("its copy isn't on this device yet")?;
                read_part(&at, opt("file"))
            }
            "integrations_set" => {
                let to: Settings = serde_json::from_value(
                    params
                        .get("settings")
                        .cloned()
                        .ok_or("missing parameter settings")?,
                )
                .map_err(|e| format!("settings: {e}"))?;
                let (lock, id) = (self.lock()?, s("id")?);
                let marks = Locked::read(root);
                for p in lock
                    .integrations
                    .iter()
                    .filter(|i| i.id == id)
                    .flat_map(|i| &i.parts)
                {
                    let on = to.parts.get(&p.id).is_some_and(|x| x.on == Some(true));
                    if on && marks.left_out(id, p) {
                        return Err(format!("{} is a clear risk, so it was left out", p.name));
                    }
                }
                let e = integrate::set(&lock, id, &to, &Requests::read(root))?;
                let p = sy_write::sources::propose(root, &e.lock, &e.title, &e.why)?;
                Ok(json!({ "proposal": self.save_or_null(p.as_ref())? }))
            }
            "integrations_order" => {
                let stack: Vec<Vec<String>> =
                    serde_json::from_value(params.get("stack").cloned().unwrap_or_default())
                        .map_err(|e| format!("stack: {e}"))?;
                let e = wording::arrange(&self.lock()?, &stack)?;
                let p = sy_write::sources::propose(root, &e.lock, &e.title, &e.why)?;
                Ok(json!({ "proposal": self.save_or_null(p.as_ref())? }))
            }
            "adopt_preview" => {
                let g = adopt::preview(
                    root,
                    &self.cx,
                    &self.lock()?,
                    Some(&self.layout()?),
                    &ask_of(params)?,
                )?;
                Ok(json!({ "gate": g }))
            }
            "adopt_propose" => {
                let layout = self.layout()?;
                let now = now();
                let a = adopt::propose(
                    root,
                    &self.cx,
                    &self.lock()?,
                    Some(&layout),
                    &ask_of(params)?,
                    &answer_of(params)?,
                    &day,
                )?;
                let fence =
                    adopt_fence(root, &layout, &a.proposal, std::slice::from_ref(&a), &now)?;
                fence.check(a.proposal.effective().map(|c| c.path.as_str()))?;
                let saved = self.store.save_fenced(&a.proposal, &now, &fence)?;
                Ok(json!({ "proposal": saved_json(&saved), "entry": a.entry }))
            }
            "sources_park" | "sources_unpark" | "sources_archive" | "sources_restore"
            | "sources_delete" | "sources_forget" => {
                use sy_write::lifecycle as life;
                let lock = self.lock()?;
                let item = life::Item {
                    source: s("source")?,
                    path: s("item")?,
                };
                let p = match name {
                    "sources_park" => life::park(root, &lock, item, &day)?,
                    "sources_unpark" => life::unpark(root, &lock, item)?,
                    "sources_archive" => {
                        let archive = sy_harness::steward::archive_dir(&self.layout()?, root);
                        life::archive(root, &lock, item, &archive, &day)?
                    }
                    "sources_restore" => life::restore(root, &lock, item)?,
                    "sources_delete" => life::purge(root, &lock, item, &day)?,
                    _ => life::forget(root, &lock, item, s("name")?)?,
                };
                Ok(json!({ "proposal": self.save(&p)? }))
            }
            "sources_refetch" => {
                let p = sy_source::disconnect::refetch(
                    root,
                    &self.lock()?,
                    s("source")?,
                    s("item")?,
                    &self.cx,
                )?;
                Ok(json!({ "proposal": self.save(&p)? }))
            }
            "sources_disconnect_ask" => {
                let a = sy_source::disconnect::ask(&self.lock()?, s("source")?)?;
                serde_json::to_value(a).map_err(|e| e.to_string())
            }
            "sources_disconnect" => {
                use sy_source::disconnect::{self as d, Linked};
                let linked = match opt("linked") {
                    None => Linked::Snapshot,
                    Some(l) => Linked::parse(l).ok_or("linked is snapshot or archive")?,
                };
                let layout = self.layout().ok();
                let plan = d::disconnect(
                    root,
                    &self.lock()?,
                    s("source")?,
                    linked,
                    layout.as_ref(),
                    &day,
                    &self.cx,
                )?;
                Ok(json!({
                    "proposal": self.save(&plan.proposal)?,
                    "detached": plan.detached,
                    "snapshotted": plan.snapshotted,
                    "archived": plan.archived,
                    "kept": plan.kept,
                    "exported": plan.export,
                }))
            }
            "sources_check" => {
                let all = params.get("all").and_then(Value::as_bool).unwrap_or(false);
                let pass = sy_source::listen::run(
                    root,
                    &self.cx,
                    &self.state,
                    &self.store,
                    chrono::Utc::now(),
                    all,
                )?;
                self.daily()?;
                serde_json::to_value(pass).map_err(|e| e.to_string())
            }
            "sources_drift" => {
                let (drift, note) = sy_source::drift::audit_saved(root, &self.lock_or_new()?);
                Ok(json!({ "drift": drift, "note": note }))
            }
            "sources_export" => {
                use sy_source::export::{self as x, Format};
                let formats = match params.get("formats").and_then(Value::as_array) {
                    None => Format::ALL.to_vec(),
                    Some(a) => a
                        .iter()
                        .map(|f| {
                            f.as_str()
                                .and_then(Format::parse)
                                .ok_or_else(|| format!("{f} isn't skills-lock, marketplace or apm"))
                        })
                        .collect::<Result<_, _>>()?,
                };
                let plan = x::export(root, &self.lock_or_new()?, &formats)?;
                Ok(json!({
                    "proposal": self.save_or_null(plan.proposal.as_ref())?,
                    "added": plan.report.added,
                    "left_out": plan.report.left_out,
                }))
            }
            "sources_scan" => {
                let claude = match params.get("claude").and_then(Value::as_bool) {
                    Some(false) => None,
                    _ => claude_plugins(),
                };
                let plan = sy_source::readback::scan(
                    root,
                    &self.lock_or_new()?,
                    claude.as_ref(),
                    &day,
                    &self.cx,
                )?;
                Ok(json!({
                    "proposal": self.save_or_null(plan.proposal.as_ref())?,
                    "found": plan.found,
                    "connected": plan.connected,
                    "unknown": plan.unknown,
                    "no_commit": plan.no_commit,
                    "hints": plan.hints,
                    "notes": plan.notes,
                }))
            }
            "proposals" => {
                let list = self.store.list()?;
                Ok(json!({ "proposals": list.iter().map(saved_json).collect::<Vec<_>>() }))
            }
            "apply" => {
                let id = s("id")?;
                let mut saved = self.store.load(id)?;
                if saved.state != State::Proposed {
                    return Err(format!("{id} isn't waiting to be applied"));
                }
                let done = sy_write::ledger::apply(root, &mut saved, self.quiet, &ledger_now())
                    .map_err(|e| format!("nothing written: {e}"))?;
                saved.state = State::Applied;
                saved.written = done.written.iter().map(|c| c.path.clone()).collect();
                saved.created_dirs = done.created_dirs.clone();
                self.store
                    .update(&saved)
                    .map_err(|e| format!("applied, but the record wasn't saved: {e}"))?;
                let _ = self.note_usable();
                Ok(json!({ "proposal": saved_json(&saved) }))
            }
            "undo" => {
                let id = s("id")?;
                let mut saved = self.store.load(id)?;
                if saved.state != State::Applied {
                    return Err(format!("{id} isn't applied"));
                }
                sy_write::ledger::undo(root, &saved, &ledger_now())
                    .map_err(|e| format!("nothing written: {e}"))?;
                saved.state = State::Undone;
                self.store
                    .update(&saved)
                    .map_err(|e| format!("undone, but the record wasn't saved: {e}"))?;
                let _ = self.note_usable();
                Ok(json!({ "proposal": saved_json(&saved) }))
            }
            other => Err(format!("no method {other}")),
        }
    }
}

/// A repository's id as the gallery has it, `owner/repo` in lowercase; its address when it isn't on
/// GitHub.
fn repo_id(location: &str) -> String {
    sy_source::look::owner_repo(location)
        .unwrap_or_else(|| location.to_owned())
        .to_lowercase()
}

/// The repositories this workspace has added.
fn added(lock: &SourcesLock) -> BTreeSet<String> {
    let of = lock.integrations.iter();
    of.filter_map(|i| lock.source(&i.id))
        .map(|s| repo_id(&s.location))
        .collect()
}

/// The gallery for a screen: `added` marks what this workspace already has, and `stale` says it's
/// time to refresh without being asked.
fn gallery_json(
    g: &Gallery,
    listings: &[Listing],
    search_failed: Option<&gallery::Failed>,
    lock: &SourcesLock,
    now: DateTime<Utc>,
) -> Value {
    let has: Vec<String> = lock
        .integrations
        .iter()
        .filter_map(|i| lock.source(&i.id))
        .map(|s| s.location.trim_end_matches(".git").to_lowercase())
        .collect();
    let listings: Vec<Value> = listings
        .iter()
        .map(|l| {
            let mut v = json!(l);
            let at = l.location.to_lowercase();
            v["added"] = json!(has.iter().any(|h| *h == at || *h == l.id));
            v
        })
        .collect();
    let sources: Vec<Value> = g
        .sources
        .iter()
        .map(|(id, a)| json!({ "id": id, "updated": a.updated, "failed": a.failed }))
        .collect();
    json!({
        "listings": listings,
        "sources": sources,
        "updated": g.updated(),
        "stale": g.stale(now),
        "search_failed": search_failed,
    })
}

/// The integrations as `integrations_list` answers them: each part with the permission that holds
/// for it, its group, and whether its files are copied or linked. `update` is its last check, with
/// the changes still open. A part whose licence changed, or that its source dropped, is `paused`
/// until the person answers; one they took out of use is `held`. `copy` is where it works from:
/// `here`, `missing` or `online`; none for a part that was never taken.
fn integrations_json(
    lock: &SourcesLock,
    locked: &Locked,
    seen: &checks::Checks,
    copies: &Copies,
) -> Vec<Value> {
    let one = |i: &sy_model::sources::integration::Integration| {
        let mut v = json!(i);
        let last = seen.get(&i.id);
        let open = last.and_then(|l| l.found.as_ref());
        let open = open.map_or_else(Vec::new, |c| update::pending(lock, i, c));
        for (p, out) in i
            .parts
            .iter()
            .zip(v["parts"].as_array_mut().into_iter().flatten())
        {
            out["group"] = json!(p.kind.group());
            let paused = open.iter().any(|c| c.part == p.id && c.decide.is_some());
            out["paused"] = json!(paused);
            let held = held(lock, p);
            out["held"] = json!(held);
            // Whatever runs the part reads this, so a pause holds even for one set to always.
            let allowed = if paused || held.is_some() {
                Permission::Never
            } else {
                i.permission(p)
            };
            out["allowed"] = json!(allowed);
            let entry = lock
                .entries
                .iter()
                .find(|e| e.item.source == p.source && e.item.path == p.path);
            if let Some(e) = entry.filter(|_| p.kind.item().is_some()) {
                out["mode"] = json!(e.mode);
            }
            let there = |yes: bool| Some(if yes { "here" } else { "missing" });
            let copy = match copies.place(lock, i, p) {
                _ if held == Some(Held::Removed) => None,
                Place::Unpicked => None,
                Place::Online => Some("online"),
                Place::Workspace(_) => there(true),
                Place::Device(at) => there(at.is_dir()),
                Place::Npm { have, .. } => there(have.is_file()),
            };
            out["copy"] = json!(copy);
            if let Some((m, state)) = locked.mark(lock, &i.id, p) {
                out["lock"] = json!(state);
                out["reasons"] = m.reasons.clone();
                if state == marks::State::Locked {
                    // What it may do for a caller that enforces the limits. Any other sees it held.
                    let most = match i.permission(p) {
                        Permission::Always if p.kind.group() != Group::Reads => {
                            Permission::AskFirst
                        }
                        own => own,
                    };
                    out["limited"] = json!(most);
                    if copy == Some("here") && !copies.intact(lock, i, p) {
                        out["copy"] = json!("changed");
                    }
                }
            }
        }
        if let Some(l) = last {
            v["update"] = json!({
                "checked": l.checked,
                "commit": l.found.as_ref().and_then(|c| c.commit.as_deref()),
                "changes": open,
                "failed": l.failed,
            });
        }
        v["location"] = json!(lock.source(&i.id).map(|s| s.location.as_str()));
        v
    };
    lock.integrations.iter().map(one).collect()
}

/// The most text one answer carries for a file: enough for any skill, and little enough to send.
const MAX_TEXT: u64 = 200_000;

/// A file's text, when it is text and not too big.
fn text_of(at: &Path) -> Option<String> {
    let small = std::fs::metadata(at).is_ok_and(|m| m.is_file() && m.len() <= MAX_TEXT);
    small.then(|| std::fs::read_to_string(at).ok()).flatten()
}

/// What `integrations_fit` answers: the order, and each part with a skill's text.
fn fit_json(root: &Path, i: &sy_route::integrations::Integrated) -> Value {
    let part = |p: &sy_route::integrations::Loaded| {
        let mut v = json!(p);
        let skill = p.path.as_deref().filter(|_| p.kind == "skill");
        v["text"] = json!(skill.and_then(|at| text_of(&root.join(at))));
        v
    };
    json!({
        "leads": i.order.leads,
        "load": i.order.load,
        "suggest": i.order.suggest,
        "ask": i.order.ask,
        "lines": i.lines,
        "parts": i.parts.iter().map(part).collect::<Vec<_>>(),
    })
}

/// The text files under a folder, by path inside it.
fn text_files(dir: &Path, under: &str, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let rel = format!("{under}{}", e.file_name().to_string_lossy());
        let path = e.path();
        // The entry's own type, which doesn't follow a link.
        match e.file_type() {
            Ok(t) if t.is_dir() => text_files(&path, &format!("{rel}/"), out),
            Ok(t) if t.is_file() => {
                let kind = path.extension().and_then(|x| x.to_str());
                if kind.is_some_and(|x| TEXT_FILES.contains(&x)) {
                    out.push(rel);
                }
            }
            _ => {}
        }
    }
}

/// A part's text files, its hash, and one of the files. Links are left out: what they lead to isn't
/// the part's.
fn read_part(at: &Path, file: Option<&str>) -> Result<Value, String> {
    let hash = sy_model::sources::content_hash(at).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    if at.is_file() {
        files.extend(at.file_name().map(|n| n.to_string_lossy().into_owned()));
    } else {
        text_files(at, "", &mut files);
        files.sort();
    }
    let first = ["SKILL.md", "README.md", "index.md"];
    let named = first.iter().find(|n| files.iter().any(|f| f == *n));
    let file = match file {
        // Only a file the walk listed is read, so no path leads out of the part.
        Some(f) if !files.iter().any(|x| x == f) => return Err(format!("it has no file {f}")),
        Some(f) => Some(f.to_owned()),
        None => named.map(|n| (*n).to_owned()).or(files.first().cloned()),
    };
    let text = file.as_ref().and_then(|f| {
        let one = if at.is_file() {
            at.to_path_buf()
        } else {
            at.join(f)
        };
        text_of(&one)
    });
    Ok(json!({ "hash": hash, "files": files, "file": file, "text": text }))
}

/// Files a chat can read as words.
const TEXT_FILES: [&str; 8] = ["md", "mdx", "mdc", "txt", "json", "yaml", "yml", "toml"];

/// The fence a proposal that adopts items is saved with: Synapse's own, less what the gate grants
/// each of them. Synapse's service saves its adoptions with the same one.
pub fn adopt_fence(
    root: &Path,
    layout: &Layout,
    proposal: &Proposal,
    adopted: &[Adopted],
    now: &str,
) -> Result<Fence, String> {
    let mut f = sy_harness::steward::Steward::open(root, layout.clone(), None, &[], now)?.fence();
    // Code files typed by the routing map are project work, unless they sit inside the item the
    // person adopts: those are its scripts, each listed at the gate.
    let code: Vec<&str> = layout
        .rules
        .iter()
        .filter(|r| r.node_type == NodeType::Code)
        .map(|r| r.pattern.as_str())
        .collect();
    let inside = |p: &str| {
        let mut places = adopted.iter().filter_map(|a| a.gate.place.as_deref());
        places.any(|pl| p == pl || p.starts_with(&format!("{pl}/")))
    };
    let consents: Vec<&String> = adopted.iter().flat_map(|a| &a.consented).collect();
    let changed: Vec<&str> = proposal.effective().map(|c| c.path.as_str()).collect();
    f.refuse.retain(|fenced| {
        let only_inside_item = code.contains(&fenced.glob.as_str())
            && changed
                .iter()
                .filter(|p| sy_model::layout::full_match(p, &fenced.glob))
                .all(|p| inside(p));
        // An agent config changes through this gate's consent (L1.4's floor says so).
        let consented = consents
            .iter()
            .any(|p| sy_model::layout::full_match(p, &fenced.glob))
            && changed
                .iter()
                .filter(|p| sy_model::layout::full_match(p, &fenced.glob))
                .all(|p| consents.iter().any(|c| c == p));
        !(only_inside_item || consented)
    });
    f.by = "The adopt gate".to_owned();
    Ok(f)
}

/// A saved proposal as the methods answer it: what it is, and the files it changes.
pub fn saved_json(s: &Saved) -> Value {
    json!({
        "id": s.id,
        "title": s.title,
        "why": s.why,
        "created": s.created,
        "state": format!("{:?}", s.state).to_lowercase(),
        "files": s.changes.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(),
    })
}

fn ask_of(params: &Value) -> Result<Ask, String> {
    let s = |k: &str| params.get(k).and_then(Value::as_str);
    Ok(Ask {
        source: s("source").ok_or("missing parameter source")?.to_owned(),
        item: s("item").ok_or("missing parameter item")?.to_owned(),
        link: params.get("link").and_then(Value::as_bool).unwrap_or(false),
        place: s("place")
            .filter(|p| !p.trim().is_empty())
            .map(str::to_owned),
        hidden_seen: false,
    })
}

fn answer_of(params: &Value) -> Result<Answer, String> {
    Ok(Answer {
        hash: params
            .get("hash")
            .and_then(Value::as_str)
            .ok_or("missing parameter hash: the gate's hash, so what you saw is what is written")?
            .to_owned(),
        consent: params
            .get("consent")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// Claude Code's plugin settings on this device, or none when it has neither file.
pub fn claude_plugins() -> Option<sy_model::sources::migrate::ClaudePlugins> {
    let home = directories::UserDirs::new()?.home_dir().join(".claude");
    let read = |p: PathBuf| {
        sy_model::text::read_to_string_capped(p)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    };
    let settings = read(home.join("settings.json"));
    let known = read(home.join("plugins").join("known_marketplaces.json"));
    (settings.is_some() || known.is_some()).then(|| {
        sy_model::sources::migrate::ClaudePlugins::from_files(settings.as_ref(), known.as_ref())
    })
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

fn ledger_now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[cfg(test)]
mod tests;
