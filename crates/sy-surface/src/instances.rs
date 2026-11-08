//! App instances (Stage 4, item 14; D203): each install of an agent app, tied to one persona, so
//! two Claude desktop apps can belong to two personas and each gets only its own persona's rules,
//! skills and gateway entries.
//!
//! - **Where they're listed:** `instances.toml` in the access folder, per device, never in git (an
//!   employer persona's install names the employer). An app with no instance listed is one install
//!   for every persona, as before; the gateway still decides each request by its repo (D145).
//! - **An instance** is `<app>@<name>` with its persona. Its persona's class (`personal`,
//!   `employer`…) comes from the file, or from the workspace's `personas/<persona>.md`.
//! - **Its own folder:** a second install reads its config from another folder. `folder` names it,
//!   and `replaces` names the app's usual folder, so every place the catalog lists under that
//!   folder is read from the instance's instead. An instance with no folder is the app's usual
//!   install. Two instances of one app reading one folder can't be told apart, so that's refused.

use crate::{Catalog, Env};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub fn file(access: &Path) -> PathBuf {
    access.join("instances.toml")
}

/// One install, as `instances.toml` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    /// `<app>@<name>`, the catalog's app id and a name of your own: `claude-desktop@work`.
    pub id: String,
    /// The persona this install is for (`personas/<persona>.md`).
    pub persona: String,
    /// The persona's class; read from the persona file when left out.
    #[serde(default)]
    pub class: Option<String>,
    /// The folder this install reads its config from, when it isn't the app's usual one.
    #[serde(default)]
    pub folder: Option<String>,
    /// The app's usual folder, which `folder` stands in for.
    #[serde(default)]
    pub replaces: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    instance: Vec<Instance>,
}

impl Instance {
    /// The catalog's app id.
    pub fn surface(&self) -> &str {
        self.id.split('@').next().unwrap_or_default()
    }

    /// Where this install reads a place the catalog names (already expanded): moved into its own
    /// folder when it has one and the place is under the folder it replaces; otherwise as it is.
    /// None: the place is the app's, but outside the folder this install replaces, so it's shared
    /// with the usual install and can't be this persona's alone.
    pub fn place(&self, env: &Env, path: &Path) -> Option<PathBuf> {
        let (Some(folder), Some(replaces)) = (&self.folder, &self.replaces) else {
            return Some(path.to_path_buf());
        };
        let from = env.expand(replaces);
        let to = env.expand(folder);
        path.strip_prefix(&from).ok().map(|rest| to.join(rest))
    }

    /// The persona's class: the file's, or None until resolved.
    pub fn class(&self) -> Option<&str> {
        self.class.as_deref()
    }
}

fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Reads and checks `instances.toml`. With a workspace, a persona's class is read from its
/// `personas/<persona>.md` when the file doesn't give one.
pub fn parse(
    text: &str,
    catalog: &Catalog,
    workspace: Option<&Path>,
) -> Result<Vec<Instance>, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("instances.toml doesn't read: {e}"))?;
    let mut out: Vec<Instance> = vec![];
    for mut i in f.instance {
        let Some((app, name)) = i.id.split_once('@') else {
            return Err(format!(
                "{}: an instance is <app>@<name>, like claude-desktop@work",
                i.id
            ));
        };
        if !is_name(app) || !is_name(name) {
            return Err(format!(
                "{}: use lowercase letters, digits and dashes",
                i.id
            ));
        }
        if !catalog.surfaces.iter().any(|s| s.id == app) {
            return Err(format!("{}: no app {app} in the catalog", i.id));
        }
        if out.iter().any(|o| o.id == i.id) {
            return Err(format!("{}: listed twice", i.id));
        }
        if i.folder.is_some() != i.replaces.is_some() {
            return Err(format!(
                "{}: give both folder (this install's) and replaces (the app's usual folder), or neither",
                i.id
            ));
        }
        if let Some(o) = out
            .iter()
            .find(|o| o.surface() == app && o.folder == i.folder)
        {
            return Err(format!(
                "{} and {} both read {}, so they can't be told apart; give one its own folder",
                o.id,
                i.id,
                i.folder.as_deref().unwrap_or("the app's usual folder")
            ));
        }
        if i.class.is_none() {
            i.class = workspace.and_then(|w| persona_class(w, &i.persona));
        }
        match i.class.as_deref() {
            Some(c) if is_name(c) => {}
            Some(c) => return Err(format!("{}: {c} isn't a class name", i.id)),
            None => {
                return Err(format!(
                    "{}: persona {}'s class isn't known; add class = \"…\", or a personas/{}.md with one",
                    i.id, i.persona, i.persona
                ));
            }
        }
        out.push(i);
    }
    Ok(out)
}

/// Reads `instances.toml` from the access folder: none is an empty list.
pub fn load(
    access: &Path,
    catalog: &Catalog,
    workspace: Option<&Path>,
) -> Result<Vec<Instance>, String> {
    match std::fs::read_to_string(file(access)) {
        Ok(t) => parse(&t, catalog, workspace),
        Err(_) => Ok(vec![]),
    }
}

/// The `class:` in a persona file's frontmatter.
pub fn persona_class(workspace: &Path, persona: &str) -> Option<String> {
    if !is_name(persona) {
        return None;
    }
    let text =
        std::fs::read_to_string(workspace.join("personas").join(format!("{persona}.md"))).ok()?;
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    for l in lines {
        if l.trim() == "---" {
            break;
        }
        if let Some(v) = l.strip_prefix("class:") {
            let v = v.split('#').next().unwrap_or_default().trim();
            return Some(v.trim_matches(['"', '\'']).to_owned()).filter(|v| !v.is_empty());
        }
    }
    None
}

/// The instance that is `id`, or the app's usual install when `id` is a plain app id.
pub fn find<'a>(instances: &'a [Instance], id: &str) -> Option<&'a Instance> {
    instances.iter().find(|i| i.id == id)
}

/// For an app: the instance that is its usual install (no folder of its own), if one is listed.
pub fn usual<'a>(instances: &'a [Instance], app: &str) -> Option<&'a Instance> {
    instances
        .iter()
        .find(|i| i.surface() == app && i.folder.is_none())
}
