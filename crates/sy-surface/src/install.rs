//! The Surface installer's writes (Stage 3 item 12, D44, threat U6): the workspace placed where
//! each agent app reads, after one review, with a record of every write and an uninstall that puts
//! each file back as it was.
//!
//! - **Rules** go into each app's user-level rules file (`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`,
//!   `~/.gemini/GEMINI.md`…) as one **marked block** at its end that points to the workspace; it
//!   never copies the workspace in. Your own lines are never edited.
//! - **Skills**, only those you pick, go into an app's skills folder as thin generated `SKILL.md`
//!   files that point to the workspace's own (strictly valid: name and description only, D52). A
//!   skill already there that isn't one of these is never touched.
//! - **Never:** admin-managed files; settings, hooks and MCP entries (they come with the agent
//!   bridge, Stage 5); places that are only in an app's own screens, which get written steps.
//!   Since L5.2, a connector's hook entries are planned by [`crate::connect`] and written,
//!   recorded and undone here (`merged-entry`).
//! - **Every write has a record** (`install-record.schema.json`) and, for a file that was there, a
//!   backup. **Uninstall** restores the backup byte for byte when the file is otherwise as the
//!   installer left it; when you've edited your own lines since, it removes only its block. A
//!   generated file is removed only while it's still exactly what was written.
//! - **Reach** (metric 18, its file half): each record's block or file is still in place.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::instances::Instance;
use crate::{Catalog, Env, Read, Surface};

const BEGIN: &str = "<!-- sy:begin workspace (written by the workspace app; Disconnect in its Settings removes it) -->";
const END: &str = "<!-- sy:end workspace -->";
const GENERATED: &str =
    "<!-- sy:generated workspace skill (Disconnect in the workspace app's Settings removes it) -->";

fn sha(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    format!(
        "sha256:{}",
        d.iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}

/// One write the installer proposes, for the review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Planned {
    pub path: String,
    pub level: String,
    /// `marked-block` or `generated-file`.
    pub mode: String,
    pub content: Vec<String>,
    /// What's there now, and what would be.
    #[serde(skip)]
    pub before: Option<Vec<u8>>,
    #[serde(skip)]
    pub after: Vec<u8>,
    /// The text that changes, for the review: the block, or the whole generated file.
    pub shown: String,
}

/// Something the installer won't write, and why; for a place only in an app's screens, the steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
    pub path: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallPlan {
    pub surface: String,
    pub label: String,
    /// The persona an instance's writes are for (item 14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    pub writes: Vec<Planned>,
    pub skipped: Vec<Skipped>,
}

/// A skill to place: its name, its description and where the workspace keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRef {
    pub name: String,
    pub description: String,
    pub path: String,
    /// The persona the skill belongs to (its frontmatter's `persona`), if any: an install tied to
    /// another persona doesn't get it (item 14).
    pub persona: Option<String>,
}

/// An install record, as `install-record.schema.json` has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub surface_instance: String,
    pub path: String,
    pub level: String,
    pub mode: String,
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    pub written_at: String,
    pub content: Vec<String>,
    /// The persona the install is for, when it's an instance tied to one (item 14, D204).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
}

/// The block that points an app at the workspace.
pub fn block(workspace: &Path) -> String {
    block_for(workspace, None)
}

/// The block for one install: for an instance tied to a persona, it says which, so an agent there
/// works with that persona's accounts and repos only (item 14, D204).
pub fn block_for(workspace: &Path, instance: Option<&Instance>) -> String {
    let root = workspace.display();
    let entry = ["AGENTS.md", "CLAUDE.md", "README.md"]
        .into_iter()
        .find(|f| workspace.join(f).is_file());
    let line = match entry {
        Some(f) => format!(
            "Your workspace is at `{root}`. Read `{root}/{f}` first and follow it; it says what to read next."
        ),
        None => format!("Your workspace is at `{root}`. Read what you need from it."),
    };
    // Harnesses (Stage H item 13): where an app reads rules only, this is how it reaches the gate.
    // It can't stop the agent; the rules ask it to.
    let gate = format!(
        "When a harness covers your task (`sy harness brief {root} <harness> --task \"…\"` lists what it checks and what to read), \
         run `sy harness gate {root} <harness> --evidence <folder> --task \"…\"` before you say it's done. \
         A fail or blocked verdict means it isn't done."
    );
    let persona = instance
        .map(|i| {
            format!(
                "This install ({}) is for the {} persona ({}). Work only with its accounts and repos; the access process refuses the others.\n",
                i.id,
                i.persona,
                i.class.as_deref().unwrap_or("its class")
            )
        })
        .unwrap_or_default();
    format!("{BEGIN}\n{line}\n{persona}{gate}\n{END}\n")
}

/// Where a block starts and ends in a text (the end includes its line ending).
fn block_span(text: &str) -> Option<(usize, usize)> {
    span_between(text, BEGIN, END)
}

/// Where a marked block starts and ends: from the first `begin` (a whole marker, or the start of
/// one) to the first `end` after it, with that line's ending. The contract section (L0.5) uses the
/// same blocks with its own markers.
pub(crate) fn span_between(text: &str, begin: &str, end: &str) -> Option<(usize, usize)> {
    let start = text.find(begin)?;
    let end_at = text[start..].find(end)? + start + end.len();
    let end = if text[end_at..].starts_with("\r\n") {
        end_at + 2
    } else if text[end_at..].starts_with('\n') {
        end_at + 1
    } else {
        end_at
    };
    Some((start, end))
}

/// A text with the block placed: replaced where it is, or after everything else.
pub fn with_block(text: &str, block: &str) -> String {
    place_between(text, block, block_span(text), "\n")
}

/// `block` placed at `span` (from [`span_between`]), or after everything else with a blank line
/// before it, using `nl` for the line endings it adds.
pub(crate) fn place_between(
    text: &str,
    block: &str,
    span: Option<(usize, usize)>,
    nl: &str,
) -> String {
    match span {
        Some((a, b)) => format!("{}{block}{}", &text[..a], &text[b..]),
        None if text.is_empty() => block.to_owned(),
        None if text.ends_with(nl) => format!("{text}{nl}{block}"),
        None => format!("{text}{nl}{nl}{block}"),
    }
}

/// A text with the block taken out, and the separator `with_block` added before it.
pub fn without_block(text: &str) -> String {
    remove_between(text, block_span(text), "\n")
}

/// The text without the block at `span`, and without the blank line [`place_between`] put before
/// it when it was last.
pub(crate) fn remove_between(text: &str, span: Option<(usize, usize)>, nl: &str) -> String {
    let Some((a, b)) = span else {
        return text.to_owned();
    };
    let before = &text[..a];
    let after = &text[b..];
    let before = if after.is_empty() {
        before
            .strip_suffix(&format!("{nl}{nl}"))
            .map(|s| format!("{s}{nl}"))
            .unwrap_or_else(|| before.to_owned())
    } else {
        before.to_owned()
    };
    format!("{before}{after}")
}

fn generated_skill(workspace: &Path, s: &SkillRef) -> String {
    let mut description: String = s
        .description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if description.chars().count() > 1024 {
        description = description.chars().take(1023).collect::<String>() + "…";
    }
    let quoted = format!(
        "\"{}\"",
        description.replace('\\', "\\\\").replace('"', "\\\"")
    );
    // The person's note on it, when they have one (D291).
    let note = sy_model::skill_note::of(&s.path)
        .filter(|n| workspace.join(n).is_file())
        .map(|n| {
            format!(
                " Then read `{}/{n}`: where the two differ, follow that.",
                workspace.display()
            )
        })
        .unwrap_or_default();
    format!(
        "---\nname: {}\ndescription: {quoted}\n---\n\n{GENERATED}\nThis skill lives in your workspace. Read `{}/{}` and follow it.{note}\n",
        s.name,
        workspace.display(),
        s.path
    )
}

fn here(r: &Read) -> bool {
    r.os == "any" || r.os == crate::OS
}

/// The skill names the workspace's externals provide (D108): `externals.<id>.skills[].name` in
/// `02-shared-references/externals.json`. The workspace links those skills itself, so the app
/// never puts a pointer skill of the same name beside them. Empty without the file.
fn external_skills(workspace: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(workspace.join("02-shared-references/externals.json"))
    else {
        return Vec::new();
    };
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for ext in manifest["externals"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        for sk in ext["skills"].as_array().into_iter().flatten() {
            if let Some(n) = sk["name"].as_str() {
                names.push(n.to_owned());
            }
        }
    }
    names
}

/// The writes for one app: rules always, the skills you picked.
pub fn plan(
    catalog: &Catalog,
    surface: &str,
    env: &Env,
    workspace: &Path,
    skills: &[SkillRef],
    records: &[Record],
) -> Result<InstallPlan, String> {
    plan_for(catalog, surface, None, env, workspace, skills, records)
}

/// The writes for one install (item 14, D204). For an instance: its own folder's files, a block
/// that names its persona, and none of another persona's skills. A place it shares with the app's
/// usual install is left alone, since it can't be this persona's only.
pub fn plan_for(
    catalog: &Catalog,
    surface: &str,
    instance: Option<&Instance>,
    env: &Env,
    workspace: &Path,
    skills: &[SkillRef],
    records: &[Record],
) -> Result<InstallPlan, String> {
    let surface = instance.map_or(surface, Instance::surface);
    let place = |r: &Read| -> Option<PathBuf> {
        let p = env.expand(&r.path);
        match instance {
            Some(i) => i.place(env, &p),
            None => Some(p),
        }
    };
    let shared = |r: &Read| Skipped {
        path: env.expand(&r.path).display().to_string(),
        why: format!(
            "the app's usual install reads it too, outside the folder {} replaces, so it can't be {}'s alone",
            instance.map_or("", |i| i.id.as_str()),
            instance.map_or("", |i| i.persona.as_str())
        ),
    };
    let s: &Surface = catalog
        .surfaces
        .iter()
        .find(|s| s.id == surface)
        .ok_or_else(|| format!("no app {surface} in the catalog"))?;
    let mut out = InstallPlan {
        surface: instance.map_or_else(|| s.id.clone(), |i| i.id.clone()),
        label: match instance {
            Some(i) => format!("{} ({})", s.label, i.persona),
            None => s.label.clone(),
        },
        persona: instance.map(|i| i.persona.clone()),
        writes: Vec::new(),
        skipped: Vec::new(),
    };
    let ours = |p: &Path| records.iter().any(|r| Path::new(&r.path) == p);
    let externals = external_skills(workspace);
    for r in s.reads.iter().filter(|r| here(r) && r.level != "project") {
        let writable = r.writable.as_deref().unwrap_or("");
        let wants_rules = r.accepts.iter().any(|a| a == "rules");
        let wants_skills = r.accepts.iter().any(|a| a == "skills");
        match (writable, r.format.as_str()) {
            ("never", _) => out.skipped.push(Skipped {
                path: r.path.clone(),
                why: "admin-managed or the app's own: never touched".to_owned(),
            }),
            ("guided", _) if wants_rules || wants_skills => out.skipped.push(Skipped {
                path: r.path.clone(),
                why: format!(
                    "only in the app's own screens: {}",
                    r.note
                        .as_deref()
                        .unwrap_or("paste the workspace's pointer there by hand")
                ),
            }),
            ("file", "markdown") if wants_rules && !r.path.ends_with('/') => {
                let Some(path) = place(r) else {
                    out.skipped.push(shared(r));
                    continue;
                };
                let before = std::fs::read(&path).ok();
                let text = before
                    .as_deref()
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .unwrap_or_default();
                let blk = block_for(workspace, instance);
                let after = with_block(&text, &blk).into_bytes();
                if before.as_deref() == Some(after.as_slice()) {
                    out.skipped.push(Skipped {
                        path: path.display().to_string(),
                        why: "already in place".to_owned(),
                    });
                    continue;
                }
                out.writes.push(Planned {
                    path: path.display().to_string(),
                    level: r.level.clone(),
                    mode: "marked-block".to_owned(),
                    content: vec!["rules".to_owned()],
                    before,
                    after,
                    shown: blk,
                });
            }
            ("file", "skill-folder") if wants_skills => {
                let Some(dir) = place(r) else {
                    out.skipped.push(shared(r));
                    continue;
                };
                for sk in skills {
                    let path = dir.join(&sk.name).join("SKILL.md");
                    if let (Some(i), Some(p)) = (instance, &sk.persona)
                        && *p != i.persona
                    {
                        out.skipped.push(Skipped {
                            path: path.display().to_string(),
                            why: format!(
                                "the skill belongs to the {p} persona, and this install is {}'s",
                                i.persona
                            ),
                        });
                        continue;
                    }
                    if externals.contains(&sk.name) {
                        out.skipped.push(Skipped {
                            path: path.display().to_string(),
                            why: "an external of the workspace provides a skill with this name \
                                  (externals.json), and the workspace links it itself"
                                .to_owned(),
                        });
                        continue;
                    }
                    let text = generated_skill(workspace, sk);
                    let before = std::fs::read(&path).ok();
                    if before.is_some() && !ours(&path) {
                        out.skipped.push(Skipped {
                            path: path.display().to_string(),
                            why: "a skill of yours with this name is already here; never touched"
                                .to_owned(),
                        });
                        continue;
                    }
                    if before.as_deref() == Some(text.as_bytes()) {
                        continue;
                    }
                    out.writes.push(Planned {
                        path: path.display().to_string(),
                        level: r.level.clone(),
                        mode: "generated-file".to_owned(),
                        content: vec!["skills".to_owned()],
                        before,
                        after: text.clone().into_bytes(),
                        shown: text,
                    });
                }
            }
            (_, _)
                if r.accepts
                    .iter()
                    .any(|a| matches!(a.as_str(), "mcp" | "hooks" | "settings")) =>
            {
                out.skipped.push(Skipped {
                    path: r.path.clone(),
                    why: "settings, hooks and MCP entries come with the agent bridge (Stage 5)"
                        .to_owned(),
                })
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Writes a plan's files, each with a backup of what was there; returns their records.
pub fn apply(plan: &InstallPlan, backups: &Path, now: &str) -> Result<Vec<Record>, String> {
    let mut records = Vec::new();
    for w in &plan.writes {
        let path = Path::new(&w.path);
        let now_bytes = std::fs::read(path).ok();
        if now_bytes != w.before {
            return Err(format!(
                "{} changed since the review; review it again",
                w.path
            ));
        }
        let backup = match &w.before {
            Some(b) => {
                std::fs::create_dir_all(backups).map_err(|e| e.to_string())?;
                let name = format!(
                    "{}-{}",
                    &sha(w.path.as_bytes())[7..23],
                    now.replace([':', '+'], "-")
                );
                let p = backups.join(name);
                std::fs::write(&p, b).map_err(|e| format!("{}: {e}", p.display()))?;
                Some(p.display().to_string())
            }
            None => None,
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let tmp = path.with_extension("sy-tmp");
        std::fs::write(&tmp, &w.after).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))?;
        // A git hook (the commit guard, L5.6) only runs when it may be executed.
        #[cfg(unix)]
        if w.mode == "marked-block" && w.content.iter().any(|c| c == "hooks") {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        records.push(Record {
            surface_instance: plan.surface.clone(),
            path: w.path.clone(),
            level: w.level.clone(),
            mode: w.mode.clone(),
            fingerprint: sha(if w.mode == "marked-block" {
                w.shown.as_bytes()
            } else {
                &w.after
            }),
            backup,
            written_at: now.to_owned(),
            content: w.content.clone(),
            persona: plan.persona.clone(),
        });
    }
    Ok(records)
}

/// What uninstalling did, file by file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removed {
    /// Put back exactly as it was before the install.
    pub restored: Vec<String>,
    /// The block taken out, your later edits kept.
    pub unblocked: Vec<String>,
    /// Files the installer made, gone.
    pub deleted: Vec<String>,
    /// Left in place, with why.
    pub kept: Vec<Skipped>,
}

/// Undoes records, newest first. Each is either undone or kept with why; none is half done.
pub fn uninstall(records: &[Record]) -> Removed {
    let mut out = Removed::default();
    for r in records.iter().rev() {
        let path = Path::new(&r.path);
        let Ok(now) = std::fs::read(path) else {
            out.kept.push(Skipped {
                path: r.path.clone(),
                why: "already gone".to_owned(),
            });
            continue;
        };
        match r.mode.as_str() {
            // The git commit guard's block (L5.6): the hook as it was while it is as Synapse left
            // it; otherwise only the block comes out.
            "marked-block" if crate::guard::is_guard(r) => {
                let text = String::from_utf8_lossy(&now).into_owned();
                let Some((a, b)) = crate::guard::block_span(&text) else {
                    out.kept.push(Skipped {
                        path: r.path.clone(),
                        why: "its block isn't there any more".to_owned(),
                    });
                    continue;
                };
                let rest = crate::guard::without_block(&text);
                let backup = r.backup.as_ref().and_then(|p| std::fs::read(p).ok());
                let result = match &backup {
                    Some(orig)
                        if crate::guard::with_block(
                            &String::from_utf8_lossy(orig),
                            &text[a..b],
                        )
                        .is_ok_and(|t| t.as_bytes() == now.as_slice()) =>
                    {
                        out.restored.push(r.path.clone());
                        std::fs::write(path, orig)
                    }
                    None if crate::guard::nothing_else(&rest) => {
                        out.deleted.push(r.path.clone());
                        std::fs::remove_file(path)
                    }
                    _ => {
                        out.unblocked.push(r.path.clone());
                        std::fs::write(path, rest.as_bytes())
                    }
                };
                if let Err(e) = result {
                    out.kept.push(Skipped {
                        path: r.path.clone(),
                        why: e.to_string(),
                    });
                }
            }
            "marked-block" => {
                let text = String::from_utf8_lossy(&now).into_owned();
                let Some((a, b)) = block_span(&text) else {
                    out.kept.push(Skipped {
                        path: r.path.clone(),
                        why: "its block isn't there any more".to_owned(),
                    });
                    continue;
                };
                let rest = without_block(&text);
                let backup = r.backup.as_ref().and_then(|p| std::fs::read(p).ok());
                let result = match &backup {
                    // Otherwise as the installer left it: the backup, byte for byte.
                    Some(orig)
                        if with_block(&String::from_utf8_lossy(orig), &text[a..b]).as_bytes()
                            == now.as_slice() =>
                    {
                        out.restored.push(r.path.clone());
                        std::fs::write(path, orig)
                    }
                    None if rest.is_empty() => {
                        out.deleted.push(r.path.clone());
                        std::fs::remove_file(path)
                    }
                    _ => {
                        out.unblocked.push(r.path.clone());
                        std::fs::write(path, rest.as_bytes())
                    }
                };
                if let Err(e) = result {
                    out.kept.push(Skipped {
                        path: r.path.clone(),
                        why: e.to_string(),
                    });
                }
            }
            "generated-file" => {
                if sha(&now) != r.fingerprint {
                    out.kept.push(Skipped {
                        path: r.path.clone(),
                        why: "changed since it was written, so it's yours now".to_owned(),
                    });
                    continue;
                }
                match std::fs::remove_file(path) {
                    Ok(()) => {
                        out.deleted.push(r.path.clone());
                        // The skill's own folder, when nothing else is in it.
                        if let Some(dir) = path.parent() {
                            let _ = std::fs::remove_dir(dir);
                        }
                    }
                    Err(e) => out.kept.push(Skipped {
                        path: r.path.clone(),
                        why: e.to_string(),
                    }),
                }
            }
            // A connector's hook entries (L5.2): the file as it was, while it is as Synapse left
            // it; once the app has changed it, only Synapse's entries come out.
            "merged-entry" if r.content.iter().any(|c| c == "hooks") => {
                let backup = r.backup.as_ref().and_then(|p| std::fs::read(p).ok());
                let untouched = sha(&now) == r.fingerprint;
                let text = String::from_utf8_lossy(&now).into_owned();
                let result = match (&backup, untouched) {
                    (Some(orig), true) => {
                        out.restored.push(r.path.clone());
                        std::fs::write(path, orig)
                    }
                    (None, true) if r.backup.is_none() => {
                        out.deleted.push(r.path.clone());
                        std::fs::remove_file(path)
                    }
                    _ => match crate::connect::without_hooks(&text) {
                        Err(e) => {
                            out.kept.push(Skipped {
                                path: r.path.clone(),
                                why: e,
                            });
                            continue;
                        }
                        Ok(rest) if rest == text => {
                            out.kept.push(Skipped {
                                path: r.path.clone(),
                                why: "its entries aren't there any more".to_owned(),
                            });
                            continue;
                        }
                        Ok(rest) if r.backup.is_none() && crate::connect::nothing_else(&rest) => {
                            out.deleted.push(r.path.clone());
                            std::fs::remove_file(path)
                        }
                        Ok(rest) => {
                            out.unblocked.push(r.path.clone());
                            std::fs::write(path, rest.as_bytes())
                        }
                    },
                };
                if let Err(e) = result {
                    out.kept.push(Skipped {
                        path: r.path.clone(),
                        why: e.to_string(),
                    });
                }
            }
            other => out.kept.push(Skipped {
                path: r.path.clone(),
                why: format!("no uninstall for {other}"),
            }),
        }
    }
    out
}

/// Whether each record's write is still in place (metric 18, its file half).
pub fn reach(records: &[Record]) -> Vec<(String, &'static str)> {
    records
        .iter()
        .map(|r| {
            let state = match std::fs::read(&r.path) {
                Err(_) => "missing",
                Ok(b) if crate::guard::is_guard(r) => {
                    let text = String::from_utf8_lossy(&b).into_owned();
                    match crate::guard::block_span(&text) {
                        Some((a, e)) if sha(&text.as_bytes()[a..e]) == r.fingerprint => "in place",
                        Some(_) => "changed",
                        None => "missing",
                    }
                }
                Ok(b) if r.mode == "marked-block" => {
                    let text = String::from_utf8_lossy(&b).into_owned();
                    match block_span(&text) {
                        Some((a, e)) if sha(&text.as_bytes()[a..e]) == r.fingerprint => "in place",
                        Some(_) => "changed",
                        None => "missing",
                    }
                }
                Ok(b) if sha(&b) == r.fingerprint => "in place",
                // A connector's hooks (L5.2): the app may rewrite the rest of its file.
                Ok(b) if r.mode == "merged-entry" => {
                    if crate::connect::has_hooks(&String::from_utf8_lossy(&b), None) {
                        "in place"
                    } else {
                        "missing"
                    }
                }
                Ok(_) => "changed",
            };
            (r.path.clone(), state)
        })
        .collect()
}

/// Every app's records, kept as `<surface>.json` in `dir`.
pub fn load_records(dir: &Path, surface: &str) -> Vec<Record> {
    std::fs::read_to_string(dir.join(format!("{surface}.json")))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_records(dir: &Path, surface: &str, records: &[Record]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let p: PathBuf = dir.join(format!("{surface}.json"));
    if records.is_empty() {
        let _ = std::fs::remove_file(&p);
        return Ok(());
    }
    std::fs::write(
        &p,
        serde_json::to_string_pretty(records).map_err(|e| e.to_string())? + "\n",
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
