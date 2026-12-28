//! Reading origin back for an existing or imported workspace (skill sources design, 2026-12-21).
//! A workspace that grew before Synapse, or alongside other tools, already holds items that came
//! from somewhere. [`scan`] finds where, mechanically, and proposes one batch for `sources.lock`:
//!
//! - **Origin fields inside each item** ([`sy_model::sources::origin::read`]): a skill's
//!   `source-repository`, `source-path` and `source-commit`, a plugin's `plugin.json`, a sidecar.
//!   An item that names a repository and a commit becomes a lock entry: a copy, pinned to that
//!   commit, with its repository connected as a git source (muted, as every new source starts).
//!   Its pin is its bytes with those fields taken back off, the way adopting would have written
//!   them.
//! - **Claude Code's plugin settings** (the migration, [`sy_model::sources::migrate`]): each
//!   marketplace a source, each plugin switch kept.
//! - **Other tools' records** are named, not read into the lock: `skills-lock.json` and `apm.yml`
//!   can each be connected as a source (they are adapters already), and so can each git
//!   submodule. [`Plan::hints`] lists them with the kind to connect them as.
//! - **Everything else is your own.** An item with no origin is listed in [`Plan::unknown`]
//!   ("origin unknown") and nothing is written for it. Filling those in is a judgment call,
//!   for an agent to propose and a person to accept, so it is outside this scan.
//!
//! Running the scan again proposes nothing new: an item already in the lock is skipped.

use std::path::Path;

use serde::Serialize;
use sy_model::sources::migrate::{ClaudePlugins, from_claude_plugins};
use sy_model::sources::origin::{self, repository_of};
use sy_model::sources::{ItemRef, LockEntry, Mode, Source, SourceKind, SourcesLock};
use sy_write::Proposal;

use crate::Context;

/// One item whose origin was found, and the lock entry it becomes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    /// Where it is in the workspace.
    pub item: String,
    pub source: String,
    /// Its path in that source.
    pub path: String,
    pub commit: String,
}

/// Something another tool keeps that could be connected as a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hint {
    pub location: String,
    pub kind: SourceKind,
    pub why: String,
}

/// A scan, ready to propose.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Plan {
    /// None when the lock already holds everything found.
    pub proposal: Option<Proposal>,
    pub found: Vec<Found>,
    /// Sources the proposal connects, by id.
    pub connected: Vec<String>,
    /// Items with no origin: treated as the person's own.
    pub unknown: Vec<String>,
    /// Items that name a repository but no commit, so there is nothing to pin them to.
    pub no_commit: Vec<String>,
    pub hints: Vec<Hint>,
    pub notes: Vec<String>,
}

/// `a` and `b` name the same repository: the same address, give or take `.git` and a final `/`.
fn same_repository(a: &str, b: &str) -> bool {
    let n = |s: &str| {
        s.trim()
            .trim_end_matches('/')
            .trim_end_matches(".git")
            .to_lowercase()
    };
    n(a) == n(b)
}

/// The workspace itself as a source, as the lock names it or as the migration would add it.
fn workspace_source(lock: &SourcesLock) -> Source {
    lock.sources
        .iter()
        .find(|s| s.kind == SourceKind::Workspace)
        .cloned()
        .unwrap_or(Source {
            id: "workspace".to_owned(),
            kind: SourceKind::Workspace,
            location: ".".to_owned(),
            git_ref: None,
            enabled: true,
            muted: false,
            rank: 1,
            rank_by_kind: None,
            categories: None,
            items: None,
            listener: None,
            connected: None,
            note: None,
        })
}

/// The scan's proposal for the workspace at `root`. `claude` is Claude Code's plugin settings on
/// this device, when the caller read them. `today` is `YYYY-MM-DD`.
pub fn scan(
    root: &Path,
    lock: &SourcesLock,
    claude: Option<&ClaudePlugins>,
    today: &str,
    cx: &Context,
) -> Result<Plan, String> {
    let mut plan = Plan::default();
    let mut new = lock.clone();
    if let Some(c) = claude {
        let (merged, report) = from_claude_plugins(Some(&new), c, today);
        for s in merged
            .sources
            .iter()
            .filter(|s| new.source(&s.id).is_none())
        {
            plan.connected.push(s.id.clone());
        }
        plan.notes.extend(report.notes);
        new = merged;
    }

    let listing = crate::list(&workspace_source(lock), cx).map_err(|e| e.to_string())?;
    plan.notes.extend(listing.notes);
    for item in &listing.items {
        // Already in the lock as a copy here: nothing to find.
        if new
            .entries
            .iter()
            .any(|e| e.mode == Mode::Copy && e.path.as_deref() == Some(item.path.as_str()))
        {
            continue;
        }
        let files = match origin::files_at(&root.join(&item.path)) {
            Ok(f) => f,
            Err(e) => {
                plan.notes.push(format!("left out: {}: {e}", item.path));
                continue;
            }
        };
        let Some(o) = origin::read(&files) else {
            plan.unknown.push(item.path.clone());
            continue;
        };
        let (Some(repo), Some(commit)) = (o.repository.clone(), o.commit.clone()) else {
            plan.no_commit.push(item.path.clone());
            continue;
        };
        let id = match new
            .sources
            .iter()
            .find(|s| {
                s.kind == SourceKind::GitRepo
                    && repository_of(&s.location).is_some_and(|l| same_repository(&l, &repo))
            })
            .map(|s| s.id.clone())
        {
            Some(id) => id,
            None => {
                let (next, s) = crate::connect(&new, SourceKind::GitRepo, &repo, None, today)?;
                new = next;
                plan.connected.push(s.id.clone());
                s.id
            }
        };
        let path = o.path.clone().unwrap_or_else(|| ".".to_owned());
        if new
            .entries
            .iter()
            .any(|e| e.item.source == id && e.item.path == path)
        {
            plan.notes.push(format!(
                "left out: {}: {id}/{path} is already adopted at another place",
                item.path
            ));
            continue;
        }
        let licence = o
            .license
            .clone()
            .unwrap_or_else(|| "NOASSERTION".to_owned());
        // The pin is the bytes as they were before the origin fields went in: the smallest of the
        // ways of taking them off, since writing them only ever adds.
        let pinned = origin::unstamped(&files, &licence)
            .into_iter()
            .min_by_key(|v| v.values().map(Vec::len).sum::<usize>())
            .unwrap_or(files);
        new.entries.push(LockEntry {
            item: ItemRef {
                source: id.clone(),
                path: path.clone(),
                kind: Some(item.kind),
                name: Some(item.name.clone()),
            },
            kind: item.kind,
            commit: Some(commit.clone()),
            version: None,
            hash: origin::hash_of(&pinned),
            licence,
            adopted: today.to_owned(),
            mode: Mode::Copy,
            path: Some(item.path.clone()),
            combined_from: None,
            change: None,
            state: None,
            since: None,
            archived_to: None,
            detached: None,
            held: None,
            copy_hash: None,
        });
        plan.found.push(Found {
            item: item.path.clone(),
            source: id,
            path,
            commit,
        });
    }

    hints(root, &new, &mut plan);

    let mut why = String::from(
        "Where this workspace's items came from, read from what they and other tools already record. New sources start muted.",
    );
    if !plan.found.is_empty() {
        why.push_str(&format!(
            "\n- Pinned from their own origin fields: {}.",
            plan.found
                .iter()
                .map(|f| f.item.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !plan.unknown.is_empty() {
        why.push_str(&format!(
            "\n- Origin unknown, so treated as your own: {}.",
            plan.unknown.len()
        ));
    }
    plan.proposal = sy_write::sources::propose(
        root,
        &new,
        "Record where this workspace's items came from",
        &why,
    )?;
    Ok(plan)
}

/// What other tools keep at the workspace's root that isn't connected yet.
fn hints(root: &Path, lock: &SourcesLock, plan: &mut Plan) {
    let connected = |kind: SourceKind, location: &str| {
        lock.sources
            .iter()
            .any(|s| s.kind == kind && same_repository(&s.location, location))
    };
    for (file, kind, tool) in [
        (
            crate::export::SKILLS_LOCK,
            SourceKind::SkillIndex,
            "the skills CLI",
        ),
        (crate::export::APM, SourceKind::PackageManifest, "APM"),
    ] {
        if root.join(file).is_file() && !connected(kind, file) && !connected(kind, ".") {
            plan.hints.push(Hint {
                location: file.to_owned(),
                kind,
                why: format!("{tool} records what it installed here"),
            });
        }
    }
    let Ok(text) = sy_model::text::read_to_string_capped(root.join(".gitmodules")) else {
        return;
    };
    let mut path = None;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            path = None;
        } else if let Some((k, v)) = l.split_once('=') {
            match k.trim() {
                "path" => path = Some(v.trim().to_owned()),
                "url" => {
                    let url = v.trim().to_owned();
                    if repository_of(&url).is_some() && !connected(SourceKind::GitRepo, &url) {
                        plan.hints.push(Hint {
                            location: url,
                            kind: SourceKind::GitRepo,
                            why: format!(
                                "a git submodule at {}",
                                path.as_deref().unwrap_or("an unnamed path")
                            ),
                        });
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
