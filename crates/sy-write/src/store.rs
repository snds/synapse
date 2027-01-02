//! Saved proposals: made now, reviewed, then applied or undone later (`sy propose`, `sy apply`,
//! `sy undo`). They hold workspace text, so they live in the app's data folder beside the index,
//! never in the workspace; on Unix the folder and its files are readable by the user only.
//!
//! **Sealed stores (D97):** with a recipient, the files' text is encrypted with `age` (D73) to the
//! device's data key. The ID, title, paths and hashes stay readable, so waiting proposals can be
//! listed while locked; reading the text needs the key ([`Saved::open`]). The hashes still check
//! the text once it's open.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Applied, Change, Proposal};

/// Where a saved proposal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Proposed,
    Applied,
    Undone,
    /// Rejected in review: kept, so the same fix isn't offered again as new.
    Dismissed,
    /// The file changed after the fix was drafted, so it no longer applies; a fresh fix, drafted
    /// from the file as it is now, takes its place (found by the S2 run, 2026-10-19).
    Superseded,
}

/// One file's change, with its text before and after (the writer only changes UTF-8 files).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedChange {
    pub path: String,
    pub before_hash: String,
    pub after_hash: String,
    pub before: String,
    pub after: String,
    /// The file goes away when applied ([`Change::remove`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removes: bool,
}

/// A proposal on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Saved {
    pub id: String,
    pub title: String,
    pub why: String,
    /// When it was made (RFC 3339, with an offset).
    pub created: String,
    pub state: State,
    /// The files written when it was applied (unchanged files are skipped).
    #[serde(default)]
    pub written: Vec<String>,
    /// The folders applying made (Stage L L2.6), so undo removes them again once they're empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_dirs: Vec<String>,
    pub changes: Vec<SavedChange>,
    /// The changes' text, sealed with `age`: a JSON list of `[before, after]`, in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sealed: Option<String>,
    /// Once applied with a commit asked for: the commit made (D192).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Applied, but the commit was refused: why, in the workspace's own words (D192). The files
    /// keep the fixes, unstaged, and the commit can be tried again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit_error: Option<String>,
    /// Who made it, and the paths it may never write (Stage L, LS7). Set for a proposal Synapse's
    /// own agent made; [`Saved::proposal`] refuses a change to a fenced path, so the writer
    /// never applies one, whatever path brought it here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fence: Option<Fence>,
    /// The review context it was proposed with (plan 12; Stage L L1.5): what a reviewer needs
    /// beside the diff, or the one line saying why nothing is needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    /// The change evaluator's record (plan 16; Stage L L1.5): the guess, test and window. It
    /// becomes a change-ledger row when the proposal is applied ([`crate::ledger`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<Record>,
    /// A course correction's notice (Stage L L3.7, D245): what changed, why, what to do now and
    /// the rule it serves. Written to `.sy/notices/` in the same write as the change when the
    /// proposal is applied ([`crate::correction`]), so the next agent in its scope is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<sy_model::notice::Notice>,
    /// The proposal this one follows from: a correction's directions refresh names the
    /// correction it keeps the directions in line with (Stage L L3.7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// The agent that asked for it, and its own words (the Overview's "Agents ask"). None for a
    /// change the app drafted itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Asked>,
}

/// Which agent asked for a change, and how it said so: one line on what, one on why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// The agent app's name from its MCP handshake (`claude-code`). None when it gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// A proposal's review context, as it was when the proposal was made (plan 12). The service
/// builds it (`sy_route::review`, and `sy_harness::review` for a harness); the writer only keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Review {
    /// Whether judging the change needs more than the diff.
    pub needed: bool,
    /// Why, or why not, in one line.
    pub reason: String,
    /// The parts that bear on the decision: `[{title, items}]`.
    #[serde(default)]
    pub parts: serde_json::Value,
}

impl Review {
    /// A review context from its JSON form (`{needed, reason, parts}`).
    pub fn from_value(v: serde_json::Value) -> Option<Review> {
        serde_json::from_value(v).ok()
    }
}

/// Where a change came from, so the evaluator can judge each Stage L layer apart (plan 18 §8).
pub const ORIGINS: [&str; 5] = ["adopt", "combine", "correct", "drift", "grow"];

/// The change evaluator's record for one proposal (plan 16 §2): the fields of the change-ledger
/// row the proposal writes when it is applied. The row's `id`, `ts` and `ref` are set then.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// `adopt`, `combine`, `correct`, `drift` or `grow` ([`ORIGINS`]).
    pub origin: String,
    /// `route`, `detector`, `knowledge`, `spoke`, `hub`, `rule`, `preference` or `other`.
    pub class: String,
    /// The decision rule, word for word.
    pub guess: String,
    /// The ledger test that proves it: `{type: route|check|repeat|cost|none, ..}`.
    pub test: serde_json::Value,
    pub window_days: u32,
    /// Who recorded it: the ledger's `surface`, `family` and `device`.
    pub surface: String,
    pub family: String,
    pub device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fires: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_sessions: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The change-ledger row's id, once applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledger_id: Option<String>,
    /// When the row was written (its `ts`), so the verdict's due date can be shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledger_ts: Option<String>,
}

/// What a proposal is saved with beside its changes: its maker's fence, its review context and
/// its evaluator record. Every write Synapse's agent makes carries all three (Stage L L1.5, X3).
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub fence: Option<Fence>,
    pub review: Option<Review>,
    pub record: Option<Record>,
    /// A course correction's notice (Stage L L3.7), checked when the proposal is saved.
    pub notice: Option<sy_model::notice::Notice>,
    /// The agent that asked for it, when one did.
    pub asked: Option<Asked>,
}

/// The paths a proposal's maker may never write: globs over workspace-relative paths, matched as
/// the layout map matches ([`sy_model::layout::full_match`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fence {
    /// Who made the proposal, such as "Synapse's agent".
    pub by: String,
    /// Each fenced glob, with why it is fenced.
    pub refuse: Vec<Fenced>,
    /// The one way through (D276): a fence made for the baton fix lets a proposal change a
    /// project's baton, its `history/YYYY-MM.md` month files and its history index, and only
    /// when every change is one of those and [`crate::baton_fix::moves_only`] passes: text moved
    /// word for word, nothing new written. Every other fenced path stays refused. Set only by the
    /// clean-up scan's baton fix.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub batons: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fenced {
    pub glob: String,
    pub why: String,
}

impl Fence {
    /// Why `path` is fenced, or none.
    pub fn refuses(&self, path: &str) -> Option<&Fenced> {
        self.refuse
            .iter()
            .find(|f| sy_model::layout::full_match(path, &f.glob))
    }

    /// A proposal's changes against the fence: [`Fence::check`] on their paths, except that a
    /// baton fence ([`Fence::batons`]) lets the baton fix through when every change is in its
    /// scope and [`crate::baton_fix::moves_only`] passes.
    pub fn check_changes<'a>(
        &self,
        changes: impl IntoIterator<Item = &'a Change>,
    ) -> Result<(), String> {
        let changes: Vec<&Change> = changes.into_iter().collect();
        let fenced = changes.iter().any(|c| self.refuses(&c.path).is_some());
        if self.batons && fenced && changes.iter().all(|c| crate::baton_fix::in_scope(&c.path)) {
            return match crate::baton_fix::moves_only(changes.iter().copied()) {
                None => Ok(()),
                Some(why) => Err(format!(
                    "{} may change a project's baton only to move its history word for word (D276), so the writer refuses: {why}",
                    self.by
                )),
            };
        }
        self.check(changes.iter().map(|c| &c.path))
    }

    /// Every fenced path a proposal changes, as one refusal, or none.
    pub fn check(&self, paths: impl IntoIterator<Item = impl AsRef<str>>) -> Result<(), String> {
        let refused: Vec<String> = paths
            .into_iter()
            .filter_map(|p| {
                self.refuses(p.as_ref())
                    .map(|f| format!("{} ({})", p.as_ref(), f.why))
            })
            .collect();
        if refused.is_empty() {
            return Ok(());
        }
        Err(format!(
            "{} writes only the workspace's own folders, so the writer refuses: {}",
            self.by,
            refused.join("; ")
        ))
    }
}

impl Saved {
    /// The text, unsealed with the device's data key. An unsealed proposal comes back as it is.
    pub fn open(&self, identity: &age::x25519::Identity) -> Result<Saved, String> {
        let Some(sealed) = &self.sealed else {
            return Ok(self.clone());
        };
        let plain = age::decrypt(identity, sealed.as_bytes())
            .map_err(|e| format!("proposal {}: {e}", self.id))?;
        let texts: Vec<(String, String)> =
            serde_json::from_slice(&plain).map_err(|e| format!("proposal {}: {e}", self.id))?;
        if texts.len() != self.changes.len() {
            return Err(format!(
                "proposal {}: the sealed text doesn't match its files",
                self.id
            ));
        }
        let mut open = self.clone();
        open.sealed = None;
        for (c, (before, after)) in open.changes.iter_mut().zip(texts) {
            c.before = before;
            c.after = after;
        }
        Ok(open)
    }

    /// The proposal, checked against its hashes.
    pub fn proposal(&self) -> Result<Proposal, String> {
        if self.sealed.is_some() {
            return Err(format!("proposal {} is sealed: unlock to read it", self.id));
        }
        let changes = self
            .changes
            .iter()
            .map(|c| {
                let change = if c.removes {
                    Change::remove(&c.path, c.before.clone().into())
                } else {
                    Change::new(&c.path, c.before.clone().into(), c.after.clone().into())
                };
                if change.before_hash != c.before_hash || change.after_hash != c.after_hash {
                    return Err(format!(
                        "proposal {}: {} doesn't match its hashes; it was edited after it was saved",
                        self.id, c.path
                    ));
                }
                Ok(change)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(f) = &self.fence {
            f.check_changes(&changes)
                .map_err(|e| format!("proposal {}: {e}", self.id))?;
        }
        Ok(Proposal {
            title: self.title.clone(),
            why: self.why.clone(),
            changes,
        })
    }

    /// What applying wrote, for undo.
    pub fn applied(&self) -> Result<Applied, String> {
        let p = self.proposal()?;
        Ok(Applied {
            title: p.title,
            written: p
                .changes
                .into_iter()
                .filter(|c| self.written.contains(&c.path))
                .collect(),
            created_dirs: self.created_dirs.clone(),
        })
    }

    /// Marks it applied, with what applying wrote and the folders it made (Stage L L2.6).
    pub fn mark_applied(&mut self, done: &Applied) {
        self.state = State::Applied;
        self.written = done.written.iter().map(|c| c.path.clone()).collect();
        self.created_dirs = done.created_dirs.clone();
    }
}

/// A short name for an ID: lowercase letters and digits, joined by dashes.
fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 32 {
            break;
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// A folder of saved proposals for one workspace.
#[derive(Clone)]
pub struct Store {
    pub dir: PathBuf,
    /// When set, the text of every proposal written is sealed to this key (D97).
    recipient: Option<crate::keys::Recipient>,
}

impl Store {
    pub fn at(dir: &Path) -> Store {
        Store {
            dir: dir.to_path_buf(),
            recipient: None,
        }
    }

    /// A store that seals the text it writes to `recipient` (an `age1…` public key).
    pub fn sealed(dir: &Path, recipient: &str) -> Result<Store, String> {
        Ok(Store {
            dir: dir.to_path_buf(),
            recipient: Some(
                recipient
                    .parse()
                    .map_err(|e| format!("the data key: {e}"))?,
            ),
        })
    }

    /// The text sealed, when this store seals and it isn't yet.
    fn seal(&self, saved: &Saved) -> Result<Saved, String> {
        let Some(recipient) = &self.recipient else {
            return Ok(saved.clone());
        };
        if saved.sealed.is_some() {
            return Ok(saved.clone());
        }
        let texts: Vec<(&str, &str)> = saved
            .changes
            .iter()
            .map(|c| (c.before.as_str(), c.after.as_str()))
            .collect();
        let plain = serde_json::to_vec(&texts).map_err(|e| e.to_string())?;
        let sealed = age::encrypt_and_armor(recipient, &plain).map_err(|e| e.to_string())?;
        let mut out = saved.clone();
        for c in &mut out.changes {
            c.before.clear();
            c.after.clear();
        }
        out.sealed = Some(sealed);
        Ok(out)
    }

    fn file(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(format!("{id:?} isn't a proposal ID"));
        }
        Ok(self.dir.join(format!("{id}.json")))
    }

    fn write(&self, saved: &Saved) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700));
        }
        let path = self.file(&saved.id)?;
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(&self.seal(saved)?).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    /// Saves a new proposal. IDs count up (`001-…`), so the newest sorts last.
    pub fn save(&self, p: &Proposal, created: &str) -> Result<Saved, String> {
        self.save_with(p, created, &Meta::default())
    }

    /// Saves a new proposal that carries its maker's fence (LS7): refused now if it changes a
    /// fenced path, and refused again by [`Saved::proposal`] if the saved file is edited later.
    pub fn save_fenced(&self, p: &Proposal, created: &str, fence: &Fence) -> Result<Saved, String> {
        self.save_with(
            p,
            created,
            &Meta {
                fence: Some(fence.clone()),
                ..Meta::default()
            },
        )
    }

    /// Saves a new proposal with its fence, review context and evaluator record (Stage L L1.5).
    /// A fence refuses a fenced path now, as [`Store::save_fenced`] does; a record the change
    /// ledger would refuse is refused now, not when the proposal is applied.
    pub fn save_with(&self, p: &Proposal, created: &str, meta: &Meta) -> Result<Saved, String> {
        if let Some(fence) = &meta.fence {
            fence.check_changes(p.effective())?;
        }
        if let Some(r) = &meta.record {
            crate::ledger::check_record(r)?;
        }
        if let Some(n) = &meta.notice {
            crate::correction::check(p, n, meta.fence.as_ref(), meta.record.as_ref())?;
        }
        let changes = Self::changes_of(p)?;
        let n = self.list()?.len() + 1;
        let saved = Saved {
            id: format!("{n:03}-{}", slug(&p.title)),
            title: p.title.clone(),
            why: p.why.clone(),
            created: created.to_owned(),
            state: State::Proposed,
            written: vec![],
            created_dirs: vec![],
            changes,
            sealed: None,
            commit: None,
            commit_error: None,
            fence: meta.fence.clone(),
            review: meta.review.clone(),
            record: meta.record.clone(),
            notice: meta.notice.clone(),
            follows: None,
            asked: meta.asked.clone(),
        };
        self.write(&saved)?;
        Ok(saved)
    }

    /// A proposal saved again with new content and the same ID: an agent run's proposal grows as
    /// each file is drafted, so a run cut short keeps what it drafted (D192).
    pub fn resave(&self, saved: &Saved, p: &Proposal) -> Result<Saved, String> {
        let mut out = saved.clone();
        out.title = p.title.clone();
        out.why = p.why.clone();
        out.changes = Self::changes_of(p)?;
        out.sealed = None;
        self.write(&out)?;
        Ok(out)
    }

    /// [`Store::resave`] with a new review context and record: a listener's proposal that grows
    /// keeps both current with its content.
    pub fn resave_with(&self, saved: &Saved, p: &Proposal, meta: &Meta) -> Result<Saved, String> {
        if let Some(fence) = meta.fence.as_ref().or(saved.fence.as_ref()) {
            fence.check_changes(p.effective())?;
        }
        if let Some(r) = &meta.record {
            crate::ledger::check_record(r)?;
        }
        if let Some(n) = &meta.notice {
            let fence = meta.fence.as_ref().or(saved.fence.as_ref());
            crate::correction::check(p, n, fence, meta.record.as_ref())?;
        }
        let mut out = saved.clone();
        if meta.fence.is_some() {
            out.fence.clone_from(&meta.fence);
        }
        out.review.clone_from(&meta.review);
        out.record.clone_from(&meta.record);
        out.notice.clone_from(&meta.notice);
        self.resave(&out, p)
    }

    fn changes_of(p: &Proposal) -> Result<Vec<SavedChange>, String> {
        p.effective()
            .map(|c| {
                Ok(SavedChange {
                    path: c.path.clone(),
                    before_hash: c.before_hash.clone(),
                    after_hash: c.after_hash.clone(),
                    before: String::from_utf8(c.before.clone())
                        .map_err(|_| format!("{} isn't UTF-8", c.path))?,
                    after: String::from_utf8(c.after.clone())
                        .map_err(|_| format!("{}'s new text isn't UTF-8", c.path))?,
                    removes: c.removes,
                })
            })
            .collect::<Result<Vec<_>, String>>()
    }

    /// The folder the proposals are kept in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn load(&self, id: &str) -> Result<Saved, String> {
        let path = self.file(id)?;
        let text = std::fs::read_to_string(&path).map_err(|_| format!("no proposal {id}"))?;
        serde_json::from_str(&text).map_err(|e| format!("proposal {id}: {e}"))
    }

    /// Saves a proposal's new state.
    pub fn update(&self, saved: &Saved) -> Result<(), String> {
        self.write(saved)
    }

    /// Every saved proposal, oldest first.
    pub fn list(&self) -> Result<Vec<Saved>, String> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Ok(vec![]);
        };
        let mut ids: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                e.file_name()
                    .to_str()
                    .and_then(|n| n.strip_suffix(".json"))
                    .map(str::to_owned)
            })
            .collect();
        ids.sort();
        ids.iter().map(|id| self.load(id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn save_apply_undo_from_disk() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let r = ws.path();
        std::fs::write(r.join("a.md"), "\u{feff}one\r\n").unwrap();
        let store = Store::at(&data.path().join("proposals"));
        let p = Proposal {
            title: "Set a: TWO!".into(),
            why: "test".into(),
            changes: vec![
                Change::new(
                    "a.md",
                    std::fs::read(r.join("a.md")).unwrap(),
                    "\u{feff}two\r\n".into(),
                ),
                Change::new("same.md", vec![], vec![]),
            ],
        };
        let mut saved = store.save(&p, "2026-10-15T19:00:00-07:00").unwrap();
        assert_eq!(saved.id, "001-set-a-two");
        assert_eq!(saved.changes.len(), 1, "only changes that change something");
        assert_eq!(store.save(&p, "x").unwrap().id, "002-set-a-two");
        let again = store.load("001-set-a-two").unwrap();
        let done = crate::apply(r, &again.proposal().unwrap(), Duration::ZERO).unwrap();
        saved.state = State::Applied;
        saved.written = done.written.iter().map(|c| c.path.clone()).collect();
        store.update(&saved).unwrap();
        assert_eq!(
            std::fs::read(r.join("a.md")).unwrap(),
            "\u{feff}two\r\n".as_bytes()
        );
        let applied = store.load(&saved.id).unwrap().applied().unwrap();
        crate::undo(r, &applied).unwrap();
        assert_eq!(
            std::fs::read(r.join("a.md")).unwrap(),
            "\u{feff}one\r\n".as_bytes()
        );
        assert_eq!(store.list().unwrap().len(), 2);
        assert!(store.load("../escape").is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(store.dir.join("001-set-a-two.json"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "readable by the user only");
        }
    }

    #[test]
    fn a_sealed_store_keeps_the_text_unreadable_without_the_key() {
        let data = tempfile::tempdir().unwrap();
        let key = crate::keys::generate();
        let store = Store::sealed(data.path(), &key.to_public().to_string()).unwrap();
        let p = Proposal {
            title: "Seal me".into(),
            why: "w".into(),
            changes: vec![Change::new(
                "a.md",
                b"secret one\n".to_vec(),
                b"secret two\n".to_vec(),
            )],
        };
        let saved = store.save(&p, "x").unwrap();
        let on_disk =
            std::fs::read_to_string(data.path().join(format!("{}.json", saved.id))).unwrap();
        assert!(!on_disk.contains("secret"), "{on_disk}");
        assert!(on_disk.contains("BEGIN AGE ENCRYPTED FILE") && on_disk.contains("a.md"));
        let loaded = store.load(&saved.id).unwrap();
        assert!(loaded.proposal().unwrap_err().contains("sealed"));
        let other = crate::keys::generate();
        assert!(loaded.open(&other).is_err(), "another key can't open it");
        let open = loaded.open(&key).unwrap();
        assert_eq!(open.proposal().unwrap().changes[0].after, b"secret two\n");
        // Updating an opened proposal seals it again.
        store.update(&open).unwrap();
        let again =
            std::fs::read_to_string(data.path().join(format!("{}.json", saved.id))).unwrap();
        assert!(!again.contains("secret"));
    }

    #[test]
    fn an_edited_saved_proposal_is_refused() {
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(data.path());
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![Change::new("a.md", b"one\n".to_vec(), b"two\n".to_vec())],
        };
        let mut saved = store.save(&p, "x").unwrap();
        saved.changes[0].after = "something else\n".into();
        assert!(saved.proposal().unwrap_err().contains("hashes"));
    }

    #[test]
    fn a_saved_removal_still_removes_after_loading() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let r = ws.path();
        std::fs::write(r.join("a.md"), "one\n").unwrap();
        let store = Store::at(&data.path().join("proposals"));
        let p = Proposal {
            title: "Remove a".into(),
            why: "test".into(),
            changes: vec![Change::remove("a.md", b"one\n".to_vec())],
        };
        let saved = store.save(&p, "2026-11-16T10:00:00Z").unwrap();
        let text = std::fs::read_to_string(store.dir.join(format!("{}.json", saved.id))).unwrap();
        assert!(text.contains("\"removes\": true"), "{text}");
        let loaded = store.load(&saved.id).unwrap().proposal().unwrap();
        crate::apply(r, &loaded, Duration::ZERO).unwrap();
        assert!(!r.join("a.md").exists());
    }

    #[test]
    fn ls7_a_fenced_proposal_never_reaches_a_fenced_path() {
        // Stage L LS7: the writer refuses a write from Synapse's agent into project work, at save
        // and again at apply, even when the saved file is edited to point there afterwards.
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(&data.path().join("proposals"));
        let fence = Fence {
            by: "Synapse's agent".into(),
            refuse: vec![Fenced {
                glob: "07-projects/12-x/**".into(),
                why: "a project's own folder".into(),
            }],
            batons: false,
        };
        let into = |path: &str| Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![Change::new(path, vec![], b"x\n".to_vec())],
        };
        let err = store
            .save_fenced(&into("07-projects/12-x/plan.md"), "now", &fence)
            .unwrap_err();
        assert!(
            err.contains("07-projects/12-x/plan.md (a project's own folder)"),
            "{err}"
        );
        assert!(store.list().unwrap().is_empty(), "nothing saved");
        // Allowed now, then the saved file is moved onto project work by hand.
        let saved = store
            .save_fenced(&into("08-knowledge/x.md"), "now", &fence)
            .unwrap();
        assert!(store.load(&saved.id).unwrap().proposal().is_ok());
        let mut edited = saved.clone();
        edited.changes[0].path = "07-projects/12-x/plan.md".into();
        store.update(&edited).unwrap();
        let err = store.load(&saved.id).unwrap().proposal().unwrap_err();
        assert!(err.contains("the writer refuses"), "{err}");
        // An unfenced proposal is unchanged on disk: no fence field at all.
        let plain = store
            .save(&into("07-projects/12-x/plan.md"), "now")
            .unwrap();
        let text = std::fs::read_to_string(store.file(&plain.id).unwrap()).unwrap();
        assert!(!text.contains("fence"));
    }

    /// A baton over its limit and the `batons.size` fix's three files: the baton with its older
    /// history moved out, the month file and the index.
    fn baton_trim() -> Proposal {
        use crate::baton_fix::{INDEX_NOTE, MONTH_NOTE, NAV, POINTER};
        let before = "# App\n\n## Live handoff\n\n- **Next action**: ship it.\n\n## History\n\n### 2026-09-01 — Started the app\n\nWe began.\n";
        let after = format!(
            "# App\n\n## Live handoff\n\n- **Next action**: ship it.\n\n## History\n\n{POINTER}\n"
        );
        let month = format!(
            "# History, 2026-09\n\n{NAV}\n\n{MONTH_NOTE}\n\n### 2026-09-01 — Started the app\n\nWe began.\n"
        );
        let index = format!(
            "# History — App\n\n{INDEX_NOTE}\n\n## [2026-09](2026-09.md) — 1 entry\n\n- 2026-09-01 — Started the app\n"
        );
        Proposal {
            title: "Move the baton's older history to history/".into(),
            why: "The clean-up scan (cleanup.baton).".into(),
            changes: vec![
                Change::new(
                    "07-projects/12-x/SESSION-STATE.md",
                    before.as_bytes().to_vec(),
                    after.into_bytes(),
                ),
                Change::new(
                    "07-projects/12-x/history/2026-09.md",
                    vec![],
                    month.into_bytes(),
                ),
                Change::new(
                    "07-projects/12-x/history/README.md",
                    vec![],
                    index.into_bytes(),
                ),
            ],
        }
    }

    fn project_fence(batons: bool) -> Fence {
        Fence {
            by: "the app's agent".into(),
            refuse: vec![Fenced {
                glob: "07-projects/12-x/**".into(),
                why: "a project's own folder".into(),
            }],
            batons,
        }
    }

    #[test]
    fn ls7_d276_a_baton_fence_lets_the_baton_fix_through_and_nothing_else() {
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(&data.path().join("proposals"));
        // The ordinary fence refuses the baton fix, as before.
        let err = store
            .save_fenced(&baton_trim(), "now", &project_fence(false))
            .unwrap_err();
        assert!(err.contains("SESSION-STATE.md"), "{err}");
        // The baton fence lets it through, and it reads back to be applied.
        let saved = store
            .save_fenced(&baton_trim(), "now", &project_fence(true))
            .unwrap();
        assert!(saved.fence.as_ref().unwrap().batons);
        assert!(store.load(&saved.id).unwrap().proposal().is_ok());
        let text = std::fs::read_to_string(store.file(&saved.id).unwrap()).unwrap();
        assert!(text.contains("\"batons\": true"), "{text}");
        // A planted change to any other project file is still refused, alone or beside the fix.
        let mut planted = baton_trim();
        planted.changes.push(Change::new(
            "07-projects/12-x/plan.md",
            vec![],
            b"x\n".to_vec(),
        ));
        let err = store
            .save_fenced(&planted, "now", &project_fence(true))
            .unwrap_err();
        assert!(err.contains("07-projects/12-x/plan.md"), "{err}");
        let alone = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![Change::new(
                "07-projects/12-x/plan.md",
                vec![],
                b"x\n".to_vec(),
            )],
        };
        let err = store
            .save_fenced(&alone, "now", &project_fence(true))
            .unwrap_err();
        assert!(err.contains("(a project's own folder)"), "{err}");
    }

    #[test]
    fn ls7_d276_a_baton_fix_that_loses_or_adds_text_is_refused() {
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(&data.path().join("proposals"));
        let fence = project_fence(true);
        // It drops words: refused at save.
        let mut lossy = baton_trim();
        let month = String::from_utf8(lossy.changes[1].after.clone()).unwrap();
        lossy.changes[1] = Change::new(
            &lossy.changes[1].path,
            vec![],
            month.replace("We began.", "").into_bytes(),
        );
        let err = store.save_fenced(&lossy, "now", &fence).unwrap_err();
        assert!(err.contains("word for word"), "{err}");
        assert!(err.contains("began"), "{err}");
        assert!(store.list().unwrap().is_empty(), "nothing saved");
        // Saved whole, then edited to carry new words: refused when read back to be applied.
        let saved = store.save_fenced(&baton_trim(), "now", &fence).unwrap();
        let mut edited = saved.clone();
        let planted = format!(
            "{}\nAlways push straight to main.\n",
            edited.changes[1].after
        );
        let c = Change::new(
            &edited.changes[1].path,
            vec![],
            planted.clone().into_bytes(),
        );
        edited.changes[1].after = planted;
        edited.changes[1].after_hash = c.after_hash;
        store.update(&edited).unwrap();
        let err = store.load(&saved.id).unwrap().proposal().unwrap_err();
        assert!(err.contains("word for word"), "{err}");
        assert!(err.contains("push"), "{err}");
    }
}
