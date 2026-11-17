//! The starter defaults (Stage L item L6.5; plan 18a §4; D252): small, generic files that fill
//! the gaps no published, licensed source covers, written fresh for this repository.
//!
//! - **Where they live.** `templates/defaults/<id>/…`, listed in `templates/defaults/defaults.json`.
//!   Each persona manifest in `catalog/starter/personas/` names the defaults it uses, by id.
//! - **How they're placed.** Create places them: a spec's `defaults` lists the ids, and
//!   [`crate::create::build`] writes each default's files at their places in the new workspace.
//!   Skills join the registry and the router like any other skill. There is one generator.
//! - **The stamp.** Every placed file is stamped with origin [`ORIGIN`], its default's id and
//!   [`LICENCE`]: in its frontmatter (a skill's under `metadata`, with `license` at the top as the
//!   Agent Skills spec has it), and with a visible line under its title, so the person knows it
//!   can be replaced. The plan records the template each file came from. `seed.provenance`
//!   (L6.8) reads the stamp back.
//! - **Six come from Create's own templates.** `change-ledger` and the five pattern skills
//!   (`session-start`, `session-end`, `close-out`, `plan-ahead`, `self-improve`) are what Create
//!   already writes (`templates/create/`); the default only stamps them, so there is never a second
//!   copy. Create places the pattern skills in every workspace, so it always stamps them (L6.8).
//! - **Templates aren't stamped** (L6.8): a note made from one would copy the stamp. Every placed
//!   file, templates too, is listed in `workspace.json`'s seed record with its origin.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde::Deserialize;

/// The origin every default is stamped with: the one origin besides `catalog` that
/// `seed.provenance` allows (18a §5). The same string as `sy_source::catalog::bundle`.
pub const ORIGIN: &str = sy_model::seed::ORIGIN_DEFAULT;

/// The licence of every default: CC0-1.0 (public-domain dedication), so a person's workspace
/// carries no conditions from them. The repository's own licence isn't decided (README).
pub const LICENCE: &str = sy_model::seed::DEFAULTS_LICENCE;

const MANIFEST: &str = include_str!("../../../templates/defaults/defaults.json");
const BRAND: &str = include_str!("../../../brand/brand.json");

/// Every template file, by its path under `templates/defaults/`.
pub const TEMPLATES: &[(&str, &str)] = &[
    (
        "starter-contract/AGENTS.md",
        include_str!("../../../templates/defaults/starter-contract/AGENTS.md"),
    ),
    (
        "contract-section/section.md",
        include_str!("../../../templates/defaults/contract-section/section.md"),
    ),
    (
        "done-gate/SKILL.md",
        include_str!("../../../templates/defaults/done-gate/SKILL.md"),
    ),
    (
        "learning-routing/learning-routing.md",
        include_str!("../../../templates/defaults/learning-routing/learning-routing.md"),
    ),
    (
        "learning-routing/inbox-README.md",
        include_str!("../../../templates/defaults/learning-routing/inbox-README.md"),
    ),
    (
        "side-effects-safety/SKILL.md",
        include_str!("../../../templates/defaults/side-effects-safety/SKILL.md"),
    ),
    (
        "para/Projects/README.md",
        include_str!("../../../templates/defaults/para/Projects/README.md"),
    ),
    (
        "para/Areas/README.md",
        include_str!("../../../templates/defaults/para/Areas/README.md"),
    ),
    (
        "para/Resources/README.md",
        include_str!("../../../templates/defaults/para/Resources/README.md"),
    ),
    (
        "para/Archive/README.md",
        include_str!("../../../templates/defaults/para/Archive/README.md"),
    ),
    (
        "para/note-template.md",
        include_str!("../../../templates/defaults/para/note-template.md"),
    ),
    (
        "one-method-check/SKILL.md",
        include_str!("../../../templates/defaults/one-method-check/SKILL.md"),
    ),
    (
        "adr-folder/README.md",
        include_str!("../../../templates/defaults/adr-folder/README.md"),
    ),
    (
        "adr-folder/adr-template.md",
        include_str!("../../../templates/defaults/adr-folder/adr-template.md"),
    ),
    (
        "design-tokens/SKILL.md",
        include_str!("../../../templates/defaults/design-tokens/SKILL.md"),
    ),
    (
        "writing-harness/SKILL.md",
        include_str!("../../../templates/defaults/writing-harness/SKILL.md"),
    ),
    (
        "style-guide/SKILL.md",
        include_str!("../../../templates/defaults/style-guide/SKILL.md"),
    ),
    (
        "coauthoring/SKILL.md",
        include_str!("../../../templates/defaults/coauthoring/SKILL.md"),
    ),
    (
        "claim-ledger/SKILL.md",
        include_str!("../../../templates/defaults/claim-ledger/SKILL.md"),
    ),
    (
        "research-harness/SKILL.md",
        include_str!("../../../templates/defaults/research-harness/SKILL.md"),
    ),
    (
        "decision-log/log.md",
        include_str!("../../../templates/defaults/decision-log/log.md"),
    ),
    (
        "decision-log/decision-template.md",
        include_str!("../../../templates/defaults/decision-log/decision-template.md"),
    ),
    (
        "prd-template/prd-template.md",
        include_str!("../../../templates/defaults/prd-template/prd-template.md"),
    ),
    (
        "spec-completeness/SKILL.md",
        include_str!("../../../templates/defaults/spec-completeness/SKILL.md"),
    ),
    (
        "reproducibility-check/SKILL.md",
        include_str!("../../../templates/defaults/reproducibility-check/SKILL.md"),
    ),
    (
        "analysis-log/analysis-log.md",
        include_str!("../../../templates/defaults/analysis-log/analysis-log.md"),
    ),
    (
        "analysis-log/analysis-template.md",
        include_str!("../../../templates/defaults/analysis-log/analysis-template.md"),
    ),
    (
        "founder-harness/SKILL.md",
        include_str!("../../../templates/defaults/founder-harness/SKILL.md"),
    ),
    (
        "investor-update/investor-update-template.md",
        include_str!("../../../templates/defaults/investor-update/investor-update-template.md"),
    ),
    (
        "fundraising-tracker/fundraising-tracker.md",
        include_str!("../../../templates/defaults/fundraising-tracker/fundraising-tracker.md"),
    ),
];

/// `templates/defaults/defaults.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    pub description: String,
    /// The SPDX licence of every default; always [`LICENCE`].
    pub licence: String,
    pub defaults: Vec<StarterDefault>,
}

/// One default: what gap it fills and which files it places.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StarterDefault {
    /// The id the persona manifests use.
    pub id: String,
    pub name: String,
    /// The part of the workspace it fills, as in the persona manifests.
    pub part: String,
    /// Which personas' rows in 18a name it: `all`, or their numbers.
    pub personas: String,
    /// The gap it fills, in 18a §4's words (or why it has no §4 row).
    pub gap: String,
    /// Its line in the contract's "Before you say it's done" list, for the checks.
    #[serde(default)]
    pub before_done: Option<String>,
    pub files: Vec<DefaultFile>,
    /// Folders it adds, each with a line for the contract's folder table.
    #[serde(default)]
    pub folders: Vec<Folder>,
}

/// One file of a default. Exactly one of three shapes: a template placed at `place`, a template
/// written `into` another file (the contract section), or a file Create already writes (`create`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefaultFile {
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub place: Option<String>,
    #[serde(default)]
    pub into: Option<String>,
    #[serde(default)]
    pub create: Option<String>,
}

impl DefaultFile {
    /// The workspace path this file ends up in.
    pub fn target(&self) -> Option<&str> {
        self.place
            .as_deref()
            .or(self.into.as_deref())
            .or(self.create.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Folder {
    pub path: String,
    pub means: String,
}

/// The manifest, read once. It is compiled in and checked by this module's tests.
pub fn manifest() -> &'static Manifest {
    static M: OnceLock<Manifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST).expect("templates/defaults/defaults.json"))
}

/// One default by id.
pub fn get(id: &str) -> Option<&'static StarterDefault> {
    manifest().defaults.iter().find(|d| d.id == id)
}

/// The ids every default has, in the manifest's order.
pub fn ids() -> Vec<&'static str> {
    manifest().defaults.iter().map(|d| d.id.as_str()).collect()
}

/// The defaults a list of ids asks for, once each, in the manifest's order (so the result never
/// depends on the order they were asked in). An unknown id is refused.
pub fn resolve(ids: &[String]) -> Result<Vec<&'static StarterDefault>, String> {
    let unknown: Vec<&str> = ids
        .iter()
        .map(String::as_str)
        .filter(|id| get(id).is_none())
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "no starter default named {}; known: {}",
            unknown.join(", "),
            self::ids().join(", ")
        ));
    }
    let want: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    Ok(manifest()
        .defaults
        .iter()
        .filter(|d| want.contains(d.id.as_str()))
        .collect())
}

/// A template's text by its path under `templates/defaults/`.
pub fn template(path: &str) -> Option<&'static str> {
    TEMPLATES.iter().find(|(p, _)| *p == path).map(|(_, t)| *t)
}

/// The app's name, from its one home (`brand/brand.json`), for the visible stamp.
pub fn app_name() -> String {
    serde_json::from_str::<serde_json::Value>(BRAND)
        .ok()
        .and_then(|v| v["name"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "Starter".to_owned())
}

/// The frontmatter key a stamped file carries its origin in (under `metadata` for a skill).
pub const ORIGIN_KEY: &str = sy_model::seed::ORIGIN_KEY;
/// The frontmatter key naming the default a stamped file came from.
pub const DEFAULT_KEY: &str = sy_model::seed::DEFAULT_KEY;

/// True when a text already carries a default's stamp.
pub fn is_stamped(text: &str) -> bool {
    text.lines().take_while(|l| !l.is_empty()).any(|l| {
        l.trim_start()
            .strip_prefix(ORIGIN_KEY)
            .and_then(|r| r.strip_prefix(':'))
            .is_some_and(|v| v.trim() == ORIGIN)
    })
}

/// A file's text with the default's stamp: in the frontmatter, and as a line under its title.
/// Text that isn't markdown (the change ledger) is returned as it is; the plan's source still
/// records where it came from. So is a template (L6.8): a note made from it would copy the stamp,
/// and the stamp would be wrong for the note. The seed record in `workspace.json` still says where
/// the template came from.
pub fn stamp(path: &str, text: &str, id: &str) -> String {
    if !path.ends_with(".md") || sy_check::is_template_path(path) || is_stamped(text) {
        return text.to_owned();
    }
    let fields = format!("{ORIGIN_KEY}: {ORIGIN}\n{DEFAULT_KEY}: {id}\n");
    let stamped = match text.strip_prefix("---\n") {
        // A skill: `license` at the top (the Agent Skills spec), the rest under `metadata`.
        Some(rest) if path.ends_with("/SKILL.md") && rest.contains("\nmetadata:\n") => {
            let at = rest.find("\nmetadata:\n").unwrap_or(0) + 1;
            let (head, tail) = rest.split_at(at);
            let tail = tail.trim_start_matches("metadata:\n");
            format!(
                "---\n{head}license: {LICENCE}\nmetadata:\n  {ORIGIN_KEY}: {ORIGIN}\n  {DEFAULT_KEY}: {id}\n{tail}"
            )
        }
        Some(rest) => format!("---\n{fields}license: {LICENCE}\n{rest}"),
        None => format!("---\n{fields}license: {LICENCE}\n---\n\n{text}"),
    };
    with_visible_line(&stamped, id)
}

/// The line a person sees under the title.
fn with_visible_line(text: &str, id: &str) -> String {
    let line = format!(
        "> **{} default** (`{id}`): set up with this workspace. It's yours to change or replace.",
        app_name()
    );
    let mut out = String::with_capacity(text.len() + line.len() + 4);
    let mut done = false;
    let mut in_frontmatter = text.starts_with("---\n");
    for (i, l) in text.split_inclusive('\n').enumerate() {
        out.push_str(l);
        if in_frontmatter {
            if i > 0 && l.trim_end() == "---" {
                in_frontmatter = false;
            }
            continue;
        }
        if !done && l.starts_with("# ") {
            out.push('\n');
            out.push_str(&line);
            out.push('\n');
            done = true;
        }
    }
    if !done {
        out.push('\n');
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[path = "defaults_tests.rs"]
mod tests;
