//! Licence policy (plan 18a §1; security review LS20): which SPDX licences an item copied into a
//! workspace may carry.
//!
//! [`class`] sorts an SPDX expression into [`Class::Bundle`] (MIT, Apache-2.0, BSD, CC0 and their
//! close kin), [`Class::AddOn`] (share-alike and copyleft: offered, never on by default) or
//! [`Class::Never`] (non-commercial, no-derivatives, source-available, none, or unknown).
//! `A AND B` takes the stricter class; `A OR B` the looser.
//!
//! The starter catalog (`sy_source::catalog`) applies it at index time and when it builds a
//! bundle; the `seed.provenance` check (`sy-check`) applies it again to what a generated workspace
//! actually holds. Reading an item's licence from its files stays in `sy_source::catalog::licence`.

/// What a licence lets a starter persona do with an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Class {
    /// Commercial use and changes are allowed, with no share-alike terms: may be on in a bundle.
    Bundle,
    /// Share-alike or copyleft: may be offered as an add-on, never turned on by default.
    AddOn,
    /// Never copied: a discovery link at most.
    Never,
}

/// Licences a bundle may carry (18a §1.1: MIT, Apache-2.0, BSD or CC0).
const BUNDLE: &[&str] = &[
    "MIT",
    "MIT-0",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "0BSD",
    "ISC",
    "CC0-1.0",
];

/// Share-alike and copyleft licences: add-ons only (18a §1.2). CC-BY-4.0 is here too: it allows
/// commercial use and changes, but the plan's list doesn't name it, so it waits for a decision.
const ADD_ON: &[&str] = &[
    "CC-BY-SA-3.0",
    "CC-BY-SA-4.0",
    "CC-BY-4.0",
    "GPL-2.0-only",
    "GPL-2.0-or-later",
    "GPL-3.0-only",
    "GPL-3.0-or-later",
    "LGPL-2.1-only",
    "LGPL-2.1-or-later",
    "LGPL-3.0-only",
    "LGPL-3.0-or-later",
    "MPL-2.0",
];

/// The class of one SPDX expression. Anything not on a list is [`Class::Never`].
pub fn class(expr: &str) -> Class {
    let e = expr.replace(['(', ')'], " ");
    // OR binds looser than AND in SPDX.
    e.split(" OR ")
        .map(|conj| {
            conj.split(" AND ")
                .map(|id| class_of_id(id.split(" WITH ").next().unwrap_or("").trim()))
                .max()
                .unwrap_or(Class::Never)
        })
        .min()
        .unwrap_or(Class::Never)
}

fn class_of_id(id: &str) -> Class {
    if BUNDLE.contains(&id) {
        Class::Bundle
    } else if ADD_ON.contains(&id) {
        Class::AddOn
    } else {
        Class::Never
    }
}

/// Whether two SPDX expressions say the same thing: the same ids joined the same way, in any
/// order, ignoring case and spacing.
pub fn same(a: &str, b: &str) -> bool {
    norm(a) == norm(b)
}

fn norm(expr: &str) -> Vec<Vec<String>> {
    let e = expr.replace(['(', ')'], " ");
    let mut any: Vec<Vec<String>> = e
        .split(" OR ")
        .map(|c| {
            let mut all: Vec<String> = c
                .split(" AND ")
                .map(|id| id.trim().to_ascii_lowercase())
                .collect();
            all.sort();
            all
        })
        .collect();
    any.sort();
    any
}

/// True when an item under this licence may be copied into a workspace at all: on in a bundle, or
/// offered as an add-on. Anything else is a discovery link at most.
pub fn allows_use(expr: &str) -> bool {
    class(expr) != Class::Never
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_is_allowed_for_bundle_and_add_on_licences_only() {
        assert!(allows_use("MIT"));
        assert!(allows_use("CC0-1.0"));
        assert!(allows_use("CC-BY-SA-4.0"));
        assert!(!allows_use("NONE"));
        assert!(!allows_use("NOASSERTION"));
        assert!(!allows_use("CC-BY-NC-4.0"));
    }
}
