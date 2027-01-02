//! The growth loop: propose → apply → archive (Stage L item L7.1; plan 18 §5.5, plan 16, D237).
//!
//! Every change to a rule, skill or harness arrives as a proposal with an evaluator record
//! (L1.5). Applied, it writes a change-ledger row and goes on trial for its window. When the
//! window closes with a verdict, this module proposes what comes next. It never writes: each
//! follow-up is a proposal through [`Store::save_with`], with origin `grow`, review context and
//! a record of its own, for a person to apply or turn down.
//!
//! | Verdict | Follow-up | What the proposal does |
//! |---|---|---|
//! | `holds` | **keep**, then **archive** what it replaced | The change stays. Each live item the changed item `refutes` retires to the archive, with `valid_until` and `superseded_by` (docs/model/validity.md). With nothing to retire, keeping needs no write, so no proposal is made |
//! | `regressed` | **revert** | The change's own files go back to how they were, from its saved proposal. A file it created is archived, never deleted |
//! | `dead` | **retire** | The item the change added, which never fired, retires to the archive |
//!
//! - **Once per change.** A follow-up's record carries the note `follow-up of <id>: <step>`, so
//!   a waiting, applied or turned-down follow-up (in the store) or an applied one from another
//!   device (in the ledger) stops a second.
//! - **Undo already reverted it.** A `regressed` verdict that an undo wrote (the owner pressed
//!   Undo) needs no revert.
//! - **Blocked, never guessed.** A revert whose files changed since, or whose proposal isn't in
//!   this device's store, is reported as blocked with the reason; nothing is proposed.
//!
//! [`stages`] gives the SY-52 view: each proposal to review, on trial (day N of its window), or
//! archived (its loop closed).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};
use sy_model::validity;
use sy_write::archive::{self, Retire};
use sy_write::ledger::{LEDGER, UNDO_EVIDENCE};
use sy_write::store::{Fence, Meta, Record, Review, Saved, State, Store};
use sy_write::{Change, Proposal};

use crate::changes::CLOSING;

/// Where a follow-up's record says which change it follows: `follow-up of <id>: <step>`.
pub const NOTE: &str = "follow-up of ";

/// The window a follow-up gets when its change names none (plan 16 V4).
pub const WINDOW_DAYS: u32 = 14;

/// What the loop proposes after a verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "GrowthStep")]
pub enum Step {
    /// Holds: the change stays, and nothing it replaced is left to retire.
    Keep,
    /// Holds: the change stays, and the items it replaced retire to the archive.
    Archive,
    /// Regressed: the change's files go back.
    Revert,
    /// Dead: the item it added retires to the archive.
    Retire,
}

impl Step {
    pub fn word(self) -> &'static str {
        match self {
            Step::Keep => "keep",
            Step::Archive => "archive",
            Step::Revert => "revert",
            Step::Retire => "retire",
        }
    }

    fn of(word: &str) -> Option<Step> {
        [Step::Keep, Step::Archive, Step::Revert, Step::Retire]
            .into_iter()
            .find(|s| s.word() == word)
    }
}

/// Who records the follow-ups: the ledger's `surface`, `family` and `device`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub surface: String,
    pub family: String,
    pub device: String,
}

/// What the loop knows about the workspace it proposes for.
#[derive(Debug, Clone)]
pub struct Loop<'a> {
    pub root: &'a Path,
    /// The layout's archive folder (`sy_harness::steward::archive_dir`).
    pub archive: &'a str,
    /// Today, `YYYY-MM-DD`.
    pub today: &'a str,
    pub who: &'a Who,
    /// The maker's fence (LS7): the follow-ups are Synapse's agent's writes.
    pub fence: Option<&'a Fence>,
}

/// One change whose window closed, and what comes next.
#[derive(Debug, Clone)]
pub struct FollowUp {
    /// The change's ledger id.
    pub change: String,
    /// Its closing verdict.
    pub verdict: String,
    pub step: Step,
    /// The proposal and what it is saved with; none for a keep, or when blocked.
    pub proposal: Option<(Proposal, Meta)>,
    /// Why nothing could be proposed, in plain words.
    pub blocked: Option<String>,
}

/// The note a follow-up's record carries.
pub fn note(change: &str, step: Step) -> String {
    format!("{NOTE}{change}: {}", step.word())
}

/// The change and step a note names, when it is a follow-up's.
pub fn follows(note: &str) -> Option<(String, Step)> {
    let rest = note.strip_prefix(NOTE)?;
    let (id, step) = rest.split_once(": ")?;
    Some((id.to_owned(), Step::of(step.trim())?))
}

/// The changes already followed up: in the ledger (applied anywhere) or in the store (waiting,
/// applied or turned down here).
fn followed(rows: &[Value], saved: &[Saved]) -> BTreeSet<String> {
    let from_ledger = rows
        .iter()
        .filter(|r| r["kind"] == "change")
        .filter_map(|r| r["note"].as_str().and_then(follows));
    let from_store = saved
        .iter()
        .filter(|s| s.state != State::Superseded)
        .filter_map(|s| s.record.as_ref()?.note.as_deref().and_then(follows));
    from_ledger.chain(from_store).map(|(id, _)| id).collect()
}

/// Each change with a closing verdict, in ledger order: its row and its latest closing verdict.
fn closed(rows: &[Value]) -> Vec<(Value, Value)> {
    let mut order = Vec::new();
    let mut changes: BTreeMap<String, Value> = BTreeMap::new();
    let mut verdicts: BTreeMap<String, Value> = BTreeMap::new();
    for r in rows {
        let id = r["id"].as_str().unwrap_or_default().to_owned();
        match r["kind"].as_str() {
            Some("change") if !changes.contains_key(&id) => {
                order.push(id.clone());
                changes.insert(id, r.clone());
            }
            Some("verdict")
                if changes.contains_key(&id)
                    && r["verdict"].as_str().is_some_and(|v| CLOSING.contains(&v)) =>
            {
                verdicts.insert(id, r.clone());
            }
            _ => {}
        }
    }
    order
        .into_iter()
        .filter_map(|id| Some((changes.remove(&id)?, verdicts.remove(&id)?)))
        .collect()
}

/// A ledger's rows, skipping lines that don't read (`changes.ledger` names those).
pub fn rows(ledger: &str) -> Vec<Value> {
    ledger
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

impl Loop<'_> {
    /// A live workspace file at `rel`: there, a plain file, and not in the archive.
    fn live(&self, rel: &str) -> bool {
        !rel.is_empty()
            && !archive::archived(rel, self.archive)
            && sy_write::proposal::inside(self.root, rel).is_ok_and(|p| p.is_file())
    }

    /// The file a relation target names: the path itself, or with `.md` added.
    fn resolve(&self, target: &str) -> Option<String> {
        [target.to_owned(), format!("{target}.md")]
            .into_iter()
            .find(|p| self.live(p))
    }

    fn record(&self, change: &Value, step: Step, guess: String, test: Value) -> Record {
        let id = change["id"].as_str().unwrap_or_default();
        Record {
            origin: "grow".to_owned(),
            class: change["class"].as_str().unwrap_or("other").to_owned(),
            guess,
            test,
            window_days: change["window_days"]
                .as_u64()
                .and_then(|d| u32::try_from(d).ok())
                .filter(|d| (1..=365).contains(d))
                .unwrap_or(WINDOW_DAYS),
            surface: self.who.surface.clone(),
            family: self.who.family.clone(),
            device: self.who.device.clone(),
            fires: None,
            window_sessions: None,
            baseline: None,
            note: Some(note(id, step)),
            ledger_id: None,
            ledger_ts: None,
        }
    }

    fn meta(&self, verdict: &Value, reason: String, record: Record) -> Meta {
        let line = format!(
            "{}: {} ({})",
            verdict["id"].as_str().unwrap_or_default(),
            verdict["verdict"].as_str().unwrap_or_default(),
            verdict["evidence"].as_str().unwrap_or_default()
        );
        Meta {
            fence: self.fence.cloned(),
            review: Some(Review {
                needed: true,
                reason,
                parts: json!([{"title": "The verdict", "items": [line]}]),
            }),
            record: Some(record),
            notice: None,
            asked: None,
        }
    }

    /// Retires each item to the archive with provenance, in one set of changes.
    fn retire(
        &self,
        paths: &[String],
        by: Option<&str>,
        reason: &str,
    ) -> Result<Vec<Change>, String> {
        let today = self.today;
        let untils: Vec<Option<&str>> = paths
            .iter()
            .map(|path| {
                let text = std::fs::read_to_string(self.root.join(path)).unwrap_or_default();
                let until = match sy_index::parse::frontmatter_of(&text) {
                    sy_index::parse::Frontmatter::Ok(fm) => {
                        validity::Validity::of(&fm).ok().and_then(|v| v.until)
                    }
                    _ => None,
                };
                // An earlier last day stays; otherwise it held until today.
                match until.as_deref() {
                    Some(u) if u <= today => None,
                    _ => Some(today),
                }
            })
            .collect();
        let items: Vec<Retire> = paths
            .iter()
            .zip(untils)
            .map(|(path, valid_until)| Retire {
                path,
                archive: self.archive,
                today,
                valid_until,
                superseded_by: by,
                reason,
            })
            .collect();
        archive::retire_all(self.root, &items)
    }

    /// Holds: keep the change, and archive what its item `refutes`.
    fn keep(&self, change: &Value, verdict: &Value) -> FollowUp {
        let id = change["id"].as_str().unwrap_or_default();
        let mut up = FollowUp {
            change: id.to_owned(),
            verdict: "holds".to_owned(),
            step: Step::Keep,
            proposal: None,
            blocked: None,
        };
        let new = change["ref"].as_str().unwrap_or_default();
        if !self.live(new) {
            return up;
        }
        let text = std::fs::read_to_string(self.root.join(new)).unwrap_or_default();
        let sy_index::parse::Frontmatter::Ok(fm) = sy_index::parse::frontmatter_of(&text) else {
            return up;
        };
        let olds: Vec<String> = validity::relation(&fm, "refutes")
            .iter()
            .map(|t| validity::target_of(t))
            .filter_map(|t| self.resolve(&t))
            .filter(|p| p != new)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if olds.is_empty() {
            return up;
        }
        up.step = Step::Archive;
        let link = validity::file_link(new);
        let reason = format!("superseded by {new}, which held its trial ({id})");
        let changes = match self.retire(&olds, Some(&link), &reason) {
            Ok(c) => c,
            Err(e) => {
                up.blocked = Some(e);
                return up;
            }
        };
        let test = match change["test"]["type"].as_str() {
            Some("route" | "repeat") => change["test"].clone(),
            _ => json!({"type": "none"}),
        };
        let guess = format!(
            "With {} archived, sessions find only {new}, which replaced it and held its trial.",
            olds.join(", ")
        );
        let title = if olds.len() == 1 {
            format!("Archive {}, replaced by {new}", olds[0])
        } else {
            format!("Archive {} items replaced by {new}", olds.len())
        };
        let record = self.record(change, Step::Archive, guess, test);
        let meta = self.meta(
            verdict,
            format!("{new} held its trial and refutes what this archives"),
            record,
        );
        up.proposal = Some((
            Proposal {
                title,
                why: format!(
                    "Change {id} holds (plan 16). Its item refutes {}, so the older item retires with provenance (plan 18 §5.5).",
                    olds.join(", ")
                ),
                changes,
            },
            meta,
        ));
        up
    }

    /// Dead: retire the item the change added.
    fn dead(&self, change: &Value, verdict: &Value) -> FollowUp {
        let id = change["id"].as_str().unwrap_or_default();
        let mut up = FollowUp {
            change: id.to_owned(),
            verdict: "dead".to_owned(),
            step: Step::Retire,
            proposal: None,
            blocked: None,
        };
        let mut items: Vec<String> = Vec::new();
        let candidates = std::iter::once(change["ref"].as_str().unwrap_or_default().to_owned())
            .chain(
                change["fires"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_owned)),
            );
        for c in candidates {
            if !self.live(&c) || c == LEDGER || items.contains(&c) {
                continue;
            }
            // A file inside a skill already listed moves with that skill's folder.
            let within = items.iter().any(|i| {
                i.strip_suffix("SKILL.md")
                    .is_some_and(|folder| c.starts_with(folder))
            });
            if !within {
                items.push(c);
            }
        }
        if items.is_empty() {
            up.blocked =
                Some("the change names no live workspace file to retire; retire it by hand".into());
            return up;
        }
        let reason = format!("never fired in its window ({id})");
        let changes = match self.retire(&items, None, &reason) {
            Ok(c) => c,
            Err(e) => {
                up.blocked = Some(e);
                return up;
            }
        };
        let guess = format!(
            "Retiring {}, which never fired in its window, takes away nothing a later session uses.",
            items.join(", ")
        );
        let record = self.record(change, Step::Retire, guess, json!({"type": "none"}));
        let meta = self.meta(
            verdict,
            "the change never fired in its window, so what it added retires".to_owned(),
            record,
        );
        up.proposal = Some((
            Proposal {
                title: if items.len() == 1 {
                    format!("Retire {}, never used", items[0])
                } else {
                    format!("Retire {} items never used", items.len())
                },
                why: format!(
                    "Change {id} is dead: it never fired in its window (plan 16). Its item retires to the archive with provenance."
                ),
                changes,
            },
            meta,
        ));
        up
    }

    /// Regressed: put the change's files back, from its saved proposal.
    fn revert(&self, change: &Value, verdict: &Value, saved: &[Saved]) -> Option<FollowUp> {
        let id = change["id"].as_str().unwrap_or_default();
        let mut up = FollowUp {
            change: id.to_owned(),
            verdict: "regressed".to_owned(),
            step: Step::Revert,
            proposal: None,
            blocked: None,
        };
        let made = saved.iter().find(|s| {
            s.record
                .as_ref()
                .and_then(|r| r.ledger_id.as_deref())
                .is_some_and(|l| l == id)
        });
        // The owner already pressed Undo: the change is out of the workspace.
        if verdict["evidence"] == UNDO_EVIDENCE || made.is_some_and(|s| s.state == State::Undone) {
            return None;
        }
        let Some(made) = made.filter(|s| s.state == State::Applied) else {
            up.blocked = Some(
                "the change wasn't applied from this device's proposals, so there is no exact undo; revert it by hand".into(),
            );
            return Some(up);
        };
        let applied = match made.applied() {
            Ok(a) => a,
            Err(e) => {
                up.blocked = Some(e);
                return Some(up);
            }
        };
        let log = format!("{}/{}", self.archive, archive::LOG);
        let mut changes = Vec::new();
        let mut created = Vec::new();
        let mut put_back = Vec::new();
        for w in applied
            .written
            .iter()
            .filter(|w| w.path != LEDGER && w.path != log)
        {
            let now = std::fs::read(self.root.join(&w.path)).ok();
            let unchanged = if w.removes {
                now.is_none()
            } else {
                now.as_deref() == Some(w.after.as_slice())
            };
            if !unchanged {
                up.blocked = Some(format!(
                    "{} changed after the change was applied; revert it by hand",
                    w.path
                ));
                return Some(up);
            }
            if w.removes {
                changes.push(Change::new(&w.path, Vec::new(), w.before.clone()));
            } else if !w.before.is_empty() {
                changes.push(Change::new(&w.path, w.after.clone(), w.before.clone()));
            } else if archive::archived(&w.path, self.archive) {
                // An archive copy the change made: its text goes back where it came from.
                changes.push(Change::remove(&w.path, w.after.clone()));
            } else {
                created.push(w.path.clone());
            }
            put_back.push(w.path.clone());
        }
        if !created.is_empty() {
            // A file the change created is archived, never deleted. A skill moves with its folder,
            // so a second file of the same skill isn't named again.
            let skills: Vec<String> = created
                .iter()
                .filter_map(|p| p.strip_suffix("SKILL.md").map(str::to_owned))
                .collect();
            created.retain(|p| {
                p.ends_with("/SKILL.md") || !skills.iter().any(|f| p.starts_with(f.as_str()))
            });
            match self.retire(&created, None, &format!("reverted: change {id} regressed")) {
                Ok(c) => changes.extend(c),
                Err(e) => {
                    up.blocked = Some(e);
                    return Some(up);
                }
            }
        }
        if changes.is_empty() {
            up.blocked = Some("the change wrote nothing that can be put back".into());
            return Some(up);
        }
        let guess = format!(
            "With change {id} reverted, what its verdict found is gone and its files are as they were before it."
        );
        let record = self.record(change, Step::Revert, guess, json!({"type": "none"}));
        let meta = self.meta(
            verdict,
            "the change made things worse, so its files go back".to_owned(),
            record,
        );
        up.proposal = Some((
            Proposal {
                title: format!("Revert {}", made.title),
                why: format!(
                    "Change {id} regressed (plan 16): a proposal to put back {}, never an automatic undo (D184). A file it created is archived, not deleted.",
                    put_back.join(", ")
                ),
                changes,
            },
            meta,
        ));
        Some(up)
    }
}

/// The follow-up for each change whose window closed and that has none yet, in ledger order.
/// `saved` is this device's store, opened (a sealed proposal can't give its revert).
pub fn follow_ups(l: &Loop, ledger: &str, saved: &[Saved]) -> Vec<FollowUp> {
    let rows = rows(ledger);
    let done = followed(&rows, saved);
    closed(&rows)
        .into_iter()
        .filter(|(c, _)| !done.contains(c["id"].as_str().unwrap_or_default()))
        .filter_map(|(c, v)| match v["verdict"].as_str() {
            Some("holds") => Some(l.keep(&c, &v)),
            Some("dead") => Some(l.dead(&c, &v)),
            Some("regressed") => l.revert(&c, &v, saved),
            _ => None,
        })
        .collect()
}

/// Saves each follow-up that has a proposal, through [`Store::save_with`]; returns them with
/// what was saved. The ledger is read from the workspace now.
pub fn propose(
    store: &Store,
    l: &Loop,
    saved: &[Saved],
    created: &str,
) -> Result<Vec<(FollowUp, Option<Saved>)>, String> {
    let ledger = std::fs::read_to_string(l.root.join(LEDGER)).unwrap_or_default();
    follow_ups(l, &ledger, saved)
        .into_iter()
        .map(|up| {
            let s = match &up.proposal {
                Some((p, meta)) => Some(store.save_with(p, created, meta)?),
                None => None,
            };
            Ok((up, s))
        })
        .collect()
}

/// Where a proposal stands in the loop (SY-52's three lists).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "GrowthStage")]
pub enum Stage {
    /// Waiting for a person.
    Review,
    /// Applied; its window is open.
    Trial,
    /// The loop closed: a verdict, an undo, or turned down.
    Archived,
}

/// One proposal in the loop, for SY-52.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "GrowthItem")]
pub struct Item {
    /// The proposal's id.
    pub id: String,
    pub title: String,
    pub stage: Stage,
    /// Where the change came from (`grow`, `correct`, …), when it carries a record.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// On trial: today is day `day` of `of`, and the window ends on `ends` (`YYYY-MM-DD`).
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<u32>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<u32>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends: Option<String>,
    /// Archived: `holds`, `regressed`, `dead`, `undone`, `dismissed` or `applied` (no record).
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// A follow-up: the change it follows and its step.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Step>,
}

/// Every proposal in the store, placed in the loop: newest first within each stage. `today` is
/// `YYYY-MM-DD`. Superseded proposals (replaced by a fresh draft) are left out.
pub fn stages(saved: &[Saved], ledger: &str, today: &str) -> Vec<Item> {
    let rows = rows(ledger);
    let verdict: BTreeMap<String, String> = closed(&rows)
        .into_iter()
        .filter_map(|(c, v)| {
            Some((
                c["id"].as_str()?.to_owned(),
                v["verdict"].as_str()?.to_owned(),
            ))
        })
        .collect();
    let today = chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d").ok();
    let mut out: Vec<Item> =
        saved
            .iter()
            .rev()
            .filter(|s| s.state != State::Superseded)
            .map(|s| {
                let r = s.record.as_ref();
                let (follows, step) = r
                    .and_then(|r| r.note.as_deref())
                    .and_then(follows)
                    .map_or((None, None), |(id, st)| (Some(id), Some(st)));
                let mut item = Item {
                    id: s.id.clone(),
                    title: s.title.clone(),
                    stage: Stage::Review,
                    origin: r.map(|r| r.origin.clone()),
                    class: r.map(|r| r.class.clone()),
                    day: None,
                    of: None,
                    ends: None,
                    outcome: None,
                    follows,
                    step,
                };
                match s.state {
                    State::Proposed | State::Superseded => {}
                    State::Undone => {
                        item.stage = Stage::Archived;
                        item.outcome = Some("undone".into());
                    }
                    State::Dismissed => {
                        item.stage = Stage::Archived;
                        item.outcome = Some("dismissed".into());
                    }
                    State::Applied => {
                        let row = r.and_then(|r| r.ledger_id.as_ref());
                        match row.and_then(|id| verdict.get(id)) {
                            Some(v) => {
                                item.stage = Stage::Archived;
                                item.outcome = Some(v.clone());
                            }
                            None if row.is_some() => {
                                let r = r.expect("a record");
                                item.stage = Stage::Trial;
                                item.of = Some(r.window_days);
                                let start =
                                    r.ledger_ts.as_deref().and_then(|t| t.get(..10)).and_then(
                                        |d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok(),
                                    );
                                if let Some(start) = start {
                                    let end = start + chrono::Days::new(u64::from(r.window_days));
                                    item.ends = Some(end.to_string());
                                    item.day = today.map(|t| {
                                        let n = (t - start).num_days() + 1;
                                        u32::try_from(n.clamp(1, i64::from(r.window_days)))
                                            .unwrap_or(1)
                                    });
                                }
                            }
                            None => {
                                item.stage = Stage::Archived;
                                item.outcome = Some("applied".into());
                            }
                        }
                    }
                }
                item
            })
            .collect();
    out.sort_by_key(|i| match i.stage {
        Stage::Review => 0,
        Stage::Trial => 1,
        Stage::Archived => 2,
    });
    out
}

#[cfg(test)]
#[path = "growth_tests.rs"]
mod tests;
