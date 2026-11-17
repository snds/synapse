//! Licences (plan 18a §1; security review LS20): which SPDX licences a starter persona may carry,
//! and which licence an item really has, read from its files.
//!
//! - **Policy.** [`class`] sorts an SPDX expression into [`Class::Bundle`] (MIT, Apache-2.0, BSD,
//!   CC0 and their close kin), [`Class::AddOn`] (share-alike and copyleft: offered, never on by
//!   default) or [`Class::Never`] (non-commercial, no-derivatives, source-available, none, or
//!   unknown). `A AND B` takes the stricter class; `A OR B` the looser.
//! - **Detection.** [`detect`] looks for a licence file in the item's own folder first, then in
//!   each folder above it up to the source's root. The first folder with one decides. The text is
//!   matched against short fingerprints, never guessed from a file name. A file that matches
//!   nothing reads as `NOASSERTION`; no file at all reads as `NONE`.

use std::path::Path;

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

/// The licence an item carries, as read from its files.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Detected {
    /// An SPDX expression, `NOASSERTION` for a licence file that matches nothing known, or `NONE`.
    pub spdx: String,
    /// The licence file, relative to the source's root. None when there was none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// File names that hold a licence, compared without case. `LICENSE-MIT` and the like count too.
fn is_licence_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["license", "licence", "copying"]
        .iter()
        .any(|p| n == *p || n.starts_with(&format!("{p}.")) || n.starts_with(&format!("{p}-")))
}

/// The licence of the item at `rel` (`/`-separated, `.` for the root) in the tree at `root`.
pub fn detect(root: &Path, rel: &str) -> Detected {
    let mut parts: Vec<&str> = if rel == "." {
        Vec::new()
    } else {
        rel.split('/').filter(|p| !p.is_empty()).collect()
    };
    // A file item starts in its own folder.
    if root.join(rel).is_file() {
        parts.pop();
    }
    loop {
        let dir = parts.iter().fold(root.to_path_buf(), |p, s| p.join(s));
        if let Some(found) = licence_in(&dir) {
            let file = if parts.is_empty() {
                found.0
            } else {
                format!("{}/{}", parts.join("/"), found.0)
            };
            return Detected {
                spdx: found.1,
                file: Some(file),
            };
        }
        if parts.pop().is_none() {
            return Detected {
                spdx: "NONE".to_owned(),
                file: None,
            };
        }
    }
}

/// The first licence file in `dir`, by name, and what it says.
fn licence_in(dir: &Path) -> Option<(String, String)> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| is_licence_file(n))
        .collect();
    names.sort();
    // Every licence file in the folder counts: a dual-licensed repository has two.
    let mut ids = Vec::new();
    for n in &names {
        let text = sy_model::text::read_to_string_capped(dir.join(n)).unwrap_or_default();
        ids.extend(identify(&text));
    }
    let first = names.into_iter().next()?;
    ids.sort();
    ids.dedup();
    let spdx = if ids.is_empty() {
        "NOASSERTION".to_owned()
    } else {
        ids.join(" AND ")
    };
    Some((first, spdx))
}

/// The SPDX ids a licence text holds, by fingerprint. A text that holds two licences (a project
/// moving from one to another) gives both.
pub fn identify(text: &str) -> Vec<&'static str> {
    let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let has = |s: &str| t.contains(s);
    let lower = t.to_ascii_lowercase();
    let mut out = Vec::new();
    if has("Apache License") && (has("Version 2.0") || has("Version 2.0,")) {
        out.push("Apache-2.0");
    }
    if lower
        .contains("permission is hereby granted, free of charge, to any person obtaining a copy")
    {
        out.push("MIT");
    }
    if lower.contains("permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted") {
        // ISC and 0BSD share the grant; 0BSD drops the notice condition.
        if lower.contains("provided that the above copyright notice") {
            out.push("ISC");
        } else {
            out.push("0BSD");
        }
    }
    if lower.contains("redistribution and use in source and binary forms") {
        if lower.contains("neither the name") {
            out.push("BSD-3-Clause");
        } else {
            out.push("BSD-2-Clause");
        }
    }
    if has("CC0 1.0 Universal") {
        out.push("CC0-1.0");
    }
    for (phrase, id) in [
        (
            "Attribution-NonCommercial-NoDerivatives 4.0 International",
            "CC-BY-NC-ND-4.0",
        ),
        (
            "Attribution-NonCommercial-ShareAlike 4.0 International",
            "CC-BY-NC-SA-4.0",
        ),
        (
            "Attribution-NonCommercial 4.0 International",
            "CC-BY-NC-4.0",
        ),
        (
            "Attribution-NoDerivatives 4.0 International",
            "CC-BY-ND-4.0",
        ),
        ("Attribution-ShareAlike 4.0 International", "CC-BY-SA-4.0"),
        ("Attribution 4.0 International", "CC-BY-4.0"),
    ] {
        if has(phrase) {
            out.push(id);
            break;
        }
    }
    if has("GNU AFFERO GENERAL PUBLIC LICENSE") {
        out.push("AGPL-3.0-only");
    } else if has("GNU LESSER GENERAL PUBLIC LICENSE") {
        out.push(if has("Version 3") {
            "LGPL-3.0-only"
        } else {
            "LGPL-2.1-only"
        });
    } else if has("GNU GENERAL PUBLIC LICENSE") {
        out.push(if has("Version 3") {
            "GPL-3.0-only"
        } else {
            "GPL-2.0-only"
        });
    }
    if has("Mozilla Public License Version 2.0") || has("Mozilla Public License, version 2.0") {
        out.push("MPL-2.0");
    }
    if has("Business Source License") {
        out.push("BUSL-1.1");
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_follow_the_plan() {
        assert_eq!(class("MIT"), Class::Bundle);
        assert_eq!(class("Apache-2.0"), Class::Bundle);
        assert_eq!(class("Apache-2.0 AND MIT"), Class::Bundle);
        assert_eq!(class("CC-BY-SA-4.0"), Class::AddOn);
        assert_eq!(class("MIT AND CC-BY-SA-4.0"), Class::AddOn);
        assert_eq!(class("MIT OR GPL-3.0-only"), Class::Bundle);
        assert_eq!(class("CC-BY-NC-SA-4.0"), Class::Never);
        assert_eq!(class("CC-BY-NC-ND-4.0"), Class::Never);
        assert_eq!(class("NONE"), Class::Never);
        assert_eq!(class("NOASSERTION"), Class::Never);
        assert_eq!(class("AGPL-3.0-only"), Class::Never);
        assert_eq!(class("BUSL-1.1"), Class::Never);
        assert_eq!(class("Proprietary"), Class::Never);
        assert_eq!(class(""), Class::Never);
    }

    #[test]
    fn same_ignores_order_and_case() {
        assert!(same("Apache-2.0 AND MIT", "mit AND Apache-2.0"));
        assert!(!same("Apache-2.0", "MIT"));
        assert!(!same("Apache-2.0 OR MIT", "Apache-2.0 AND MIT"));
    }

    #[test]
    fn fingerprints() {
        let mit = "MIT License\n\nCopyright (c) 2025 X\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\nof this software";
        assert_eq!(identify(mit), vec!["MIT"]);
        // MIT text with no title, as some projects ship it.
        assert_eq!(
            identify(
                "Copyright (c) 2025 Y\n\nPermission is hereby granted, free of charge, to any\n person obtaining a copy of this software"
            ),
            vec!["MIT"]
        );
        let apache = "                                 Apache License\n                           Version 2.0, January 2004";
        assert_eq!(identify(apache), vec!["Apache-2.0"]);
        assert_eq!(
            identify(&format!("{apache}\n---\n{mit}")),
            vec!["Apache-2.0", "MIT"]
        );
        assert_eq!(
            identify("Attribution-ShareAlike 4.0 International\n\n====="),
            vec!["CC-BY-SA-4.0"]
        );
        assert_eq!(
            identify("Attribution-NonCommercial-ShareAlike 4.0 International"),
            vec!["CC-BY-NC-SA-4.0"]
        );
        assert_eq!(
            identify(
                "Redistribution and use in source and binary forms, with or without modification. Neither the name of"
            ),
            vec!["BSD-3-Clause"]
        );
        assert!(identify("© Example. All rights reserved.").is_empty());
    }

    #[test]
    fn detect_walks_up_to_the_root() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::create_dir_all(r.join("skills/a")).unwrap();
        std::fs::create_dir_all(r.join("skills/b")).unwrap();
        std::fs::write(r.join("skills/a/SKILL.md"), "---\nname: a\n---\n").unwrap();
        std::fs::write(r.join("skills/b/SKILL.md"), "---\nname: b\n---\n").unwrap();
        std::fs::write(
            r.join("skills/a/LICENSE.txt"),
            "Apache License\nVersion 2.0, January 2004",
        )
        .unwrap();
        assert_eq!(
            detect(r, "skills/a"),
            Detected {
                spdx: "Apache-2.0".into(),
                file: Some("skills/a/LICENSE.txt".into())
            }
        );
        // No licence anywhere: NONE.
        assert_eq!(detect(r, "skills/b").spdx, "NONE");
        std::fs::write(
            r.join("LICENSE"),
            "Permission is hereby granted, free of charge, to any person obtaining a copy",
        )
        .unwrap();
        assert_eq!(
            detect(r, "skills/b"),
            Detected {
                spdx: "MIT".into(),
                file: Some("LICENSE".into())
            }
        );
        // A file item looks in its own folder, then up.
        assert_eq!(detect(r, "skills/a/SKILL.md").spdx, "Apache-2.0");
        assert_eq!(detect(r, ".").spdx, "MIT");
        // A licence file that matches nothing known.
        std::fs::write(r.join("skills/b/LICENSE"), "All rights reserved.").unwrap();
        assert_eq!(detect(r, "skills/b").spdx, "NOASSERTION");
    }
}
