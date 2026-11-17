//! `seed.provenance` (Stage L item L6.8; plan 18a §5; D252; security review LS20; exit test X18):
//! nothing Create put into a new workspace came from anyone's own library.
//!
//! Create records what it placed in `workspace.json`'s `seed` ([`sy_model::seed`]), each file with
//! its origin. The check runs only on a workspace with that record, and only on what it lists, so
//! files the person writes later are theirs and never checked.
//!
//! - A skill, tool, plugin, framework or knowledge file Create placed must have an allowed origin:
//!   a **Synapse default** (stamped in its frontmatter with `origin: starter-default`, its
//!   default's id and `license: CC0-1.0`), or a **catalog** copy (pinned in `sources.lock` with a
//!   commit and a licence that allows use). Anything else fails.
//! - Every item in `sources.lock` carries a licence that allows use (X18).
//! - Templates are exempt (18a §5) and carry no stamp. A file that carries a default's stamp but
//!   isn't in the record was copied from one, by hand or from an older template: the stamp is
//!   wrong for it, and the check says so.

use sy_model::licence;
use sy_model::seed::{
    self, DEFAULTS_LICENCE, ORIGIN_CATALOG, ORIGIN_DEFAULT, Seed, stamped_default, stamped_licence,
    stamped_origin,
};
use sy_model::sources::{self, Mode, SourcesLock};

use crate::{Issue, Severity, Snapshot, is_template};

const CHECK: &str = "seed.provenance";
const MANIFEST: &str = "workspace.json";

/// The node types the check guards: what D252 keeps out of other people's workspaces. Harnesses
/// are skills in a generated workspace, so `skill` covers them.
const GUARDED: &[&str] = &["skill", "tool", "plugin", "framework", "knowledge"];

pub(crate) fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join(MANIFEST)) else {
        return;
    };
    let seed = match seed::from_manifest(&text) {
        Ok(Some(s)) => s,
        Ok(None) => return,
        Err(e) => {
            issues.push(Issue::one(
                CHECK,
                Severity::High,
                "frontmatter",
                MANIFEST,
                format!("The record of what Create placed doesn't read: {e}"),
                "Correct the seed record so it matches the workspace schema.",
                "edit",
            ));
            return;
        }
    };
    let lock = read_lock(snap, issues);
    placed(snap, &seed, lock.as_ref(), issues);
    if let Some(lock) = &lock {
        licences(lock, issues);
    }
    copied_stamps(snap, &seed, issues);
}

/// The workspace's `sources.lock`, when there is one. An unreadable lock is an issue: no catalog
/// copy can be shown to be pinned.
fn read_lock(snap: &Snapshot, issues: &mut Vec<Issue>) -> Option<SourcesLock> {
    let text = sy_model::text::read_to_string_capped(snap.root.join(sources::FILE)).ok()?;
    match sources::parse(&text) {
        Ok(l) => Some(l),
        Err(e) => {
            issues.push(Issue::one(
                CHECK,
                Severity::High,
                "frontmatter",
                sources::FILE,
                format!("{e}"),
                "Correct sources.lock; until then no copied item can be shown to come from a pinned source.",
                "edit",
            ));
            None
        }
    }
}

/// Each guarded file Create placed has an allowed, recorded origin.
fn placed(snap: &Snapshot, seed: &Seed, lock: Option<&SourcesLock>, issues: &mut Vec<Issue>) {
    for f in &snap.files {
        let Some(entry) = seed.file(&f.path) else {
            continue;
        };
        if is_template(f) || !GUARDED.contains(&f.node_type.as_deref().unwrap_or("")) {
            continue;
        }
        let fm = f.frontmatter.clone().unwrap_or_default();
        let fail = |summary: String, fix: &str| {
            Issue::one(
                CHECK,
                Severity::High,
                "quality",
                &f.path,
                summary,
                fix,
                "edit",
            )
        };
        match entry.origin.as_str() {
            ORIGIN_DEFAULT => {
                let id = entry.default.as_deref().unwrap_or("");
                let restamp = "Put back its stamp: `origin: starter-default`, `default: <id>` and `license: CC0-1.0` (a skill keeps `license` at the top and the other two under `metadata`). If it's now your own, take it out of workspace.json's seed record.";
                if stamped_origin(&fm) != Some(ORIGIN_DEFAULT) {
                    issues.push(fail(
                        format!("Create placed this as the Synapse default `{id}`, but the file doesn't say so: it has no `origin: starter-default`."),
                        restamp,
                    ));
                } else if stamped_default(&fm) != Some(id) {
                    issues.push(fail(
                        format!(
                            "The record says this is the default `{id}`, but its stamp names `{}`.",
                            stamped_default(&fm).unwrap_or("none")
                        ),
                        restamp,
                    ));
                } else if stamped_licence(&fm) != Some(DEFAULTS_LICENCE) {
                    issues.push(fail(
                        format!(
                            "This Synapse default carries the licence `{}`, not {DEFAULTS_LICENCE}.",
                            stamped_licence(&fm).unwrap_or("none")
                        ),
                        restamp,
                    ));
                }
            }
            ORIGIN_CATALOG => {
                let pin = lock.and_then(|l| {
                    l.entries.iter().find(|e| {
                        e.mode == Mode::Copy
                            && e.path.as_deref().is_some_and(|p| seed::covers(p, &f.path))
                    })
                });
                match pin {
                    None => issues.push(fail(
                        "Create placed this as a copy from the catalog, but no entry in sources.lock pins it.".to_owned(),
                        "Pin it: its source, commit, hash and licence go in sources.lock. If it isn't from a public source, remove it.",
                    )),
                    Some(e) if e.commit.is_none() => issues.push(fail(
                        format!("The catalog copy {} is pinned without a commit, so where it came from can't be shown.", e.item.path),
                        "Pin it at the commit it was copied from.",
                    )),
                    Some(e) if !licence::allows_use(&e.licence) => issues.push(fail(
                        format!("This copy's licence is {}, which doesn't allow it to be copied into a workspace.", e.licence),
                        "Remove it. Its source can stay a discovery link.",
                    )),
                    Some(_) => {}
                }
            }
            other => issues.push(fail(
                format!("Its recorded origin is `{other}`. The only origins allowed are a catalog source and a Synapse default."),
                "Remove it, or replace it with a catalog item or a Synapse default.",
            )),
        }
    }
}

/// X18: every item the workspace pins carries a licence that allows use.
fn licences(lock: &SourcesLock, issues: &mut Vec<Issue>) {
    for e in lock
        .entries
        .iter()
        .filter(|e| !licence::allows_use(&e.licence))
    {
        issues.push(Issue::one(
            CHECK,
            Severity::High,
            "quality",
            e.path.as_deref().unwrap_or(sources::FILE),
            format!(
                "{} from {} carries the licence {}, which doesn't allow use.",
                e.item.name.as_deref().unwrap_or(&e.item.path),
                e.item.source,
                e.licence
            ),
            "Remove the item and its entry in sources.lock. Its source can stay a discovery link.",
            "edit",
        ));
    }
}

/// A file stamped as a Synapse default that Create didn't place: the stamp was copied with it.
fn copied_stamps(snap: &Snapshot, seed: &Seed, issues: &mut Vec<Issue>) {
    for f in &snap.files {
        let Some(fm) = &f.frontmatter else { continue };
        if stamped_origin(fm) != Some(ORIGIN_DEFAULT)
            || is_template(f)
            || seed.file(&f.path).is_some()
        {
            continue;
        }
        issues.push(Issue::one(
            CHECK,
            Severity::Medium,
            "quality",
            &f.path,
            format!(
                "This file is stamped as the Synapse default `{}`, but Create didn't place it here, so the stamp is wrong for it.",
                stamped_default(fm).unwrap_or("?")
            ),
            "Remove its `origin`, `default` and `license` lines and the default's line under the title: it's your own file.",
            "edit",
        ));
    }
}

#[cfg(test)]
#[path = "provenance_tests.rs"]
mod tests;
