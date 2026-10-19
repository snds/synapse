//! Which kind of workspace a folder is (Import B, Stage 3 item 3), and the layout map that types
//! its files. Detection looks only at names, never inside files, and says why it chose.
//!
//! | Dialect | Recognized by |
//! |---|---|
//! | `snds-workspace` | `AGENTS.md` with numbered `03-skills/` and `06-context/`, or a `.wsx/` folder (wsx's numbered layout is the same) |
//! | `wsx-flat` | flat `skills/` and `context/`, with `frameworks/`, `projects/` or `knowledge/` |
//! | `claude-skills` | `SKILL.md` files under `.claude/skills/`, `skills/` or one folder down |
//! | `cursor-rules` | `.cursor/rules/` or `.cursorrules` |
//! | `obsidian-vault` | `.obsidian/` |
//! | `agents-md` | `AGENTS.md` alone |
//! | `plain` | none of these |
//!
//! The first that matches wins, in that order: a vault that also has `AGENTS.md` is still a vault.

use std::path::Path;

use sy_model::layout::Layout;

/// Each dialect's name and its layout map, in detection order.
pub const DIALECTS: [(&str, &str); 7] = [
    (
        "snds-workspace",
        include_str!("../../../docs/model/dialects/snds-workspace.layout.json"),
    ),
    (
        "wsx-flat",
        include_str!("../../../docs/model/dialects/wsx-flat.layout.json"),
    ),
    (
        "claude-skills",
        include_str!("../../../docs/model/dialects/claude-skills.layout.json"),
    ),
    (
        "cursor-rules",
        include_str!("../../../docs/model/dialects/cursor-rules.layout.json"),
    ),
    (
        "obsidian-vault",
        include_str!("../../../docs/model/dialects/obsidian-vault.layout.json"),
    ),
    (
        "agents-md",
        include_str!("../../../docs/model/dialects/agents-md.layout.json"),
    ),
    (
        "plain",
        include_str!("../../../docs/model/dialects/plain.layout.json"),
    ),
];

/// The layout map for a dialect.
pub fn layout(name: &str) -> Result<Layout, String> {
    let (_, json) = DIALECTS
        .iter()
        .find(|(n, _)| *n == name)
        .ok_or_else(|| format!("no dialect named {name}; known: {}", names().join(", ")))?;
    Layout::from_json(json)
}

pub fn names() -> Vec<&'static str> {
    DIALECTS.iter().map(|(n, _)| *n).collect()
}

/// A detected dialect and the names that decided it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Detected {
    pub dialect: String,
    pub evidence: Vec<String>,
}

fn is_dir(root: &Path, rel: &str) -> bool {
    root.join(rel).is_dir()
}

fn is_file(root: &Path, rel: &str) -> bool {
    root.join(rel).is_file()
}

/// Whether `dir` has a `*/SKILL.md` one folder down.
fn has_skills(root: &Path, dir: &str) -> bool {
    std::fs::read_dir(root.join(dir))
        .map(|entries| {
            entries
                .flatten()
                .any(|e| e.path().join("SKILL.md").is_file())
        })
        .unwrap_or(false)
}

/// The dialect a folder is written in.
pub fn detect(root: &Path) -> Detected {
    let found = |dialect: &str, evidence: &[&str]| Detected {
        dialect: dialect.to_owned(),
        evidence: evidence.iter().map(|s| (*s).to_owned()).collect(),
    };
    if is_dir(root, ".wsx") && is_dir(root, "03-skills") {
        return found("snds-workspace", &[".wsx/", "03-skills/"]);
    }
    if is_file(root, "AGENTS.md") && is_dir(root, "03-skills") && is_dir(root, "06-context") {
        return found(
            "snds-workspace",
            &["AGENTS.md", "03-skills/", "06-context/"],
        );
    }
    if is_dir(root, "skills") && is_dir(root, "context") {
        let more: Vec<&str> = ["frameworks", "projects", "knowledge"]
            .into_iter()
            .filter(|d| is_dir(root, d))
            .collect();
        if !more.is_empty() {
            let mut ev = vec!["skills/", "context/"];
            ev.extend(more.iter().map(|d| match *d {
                "frameworks" => "frameworks/",
                "projects" => "projects/",
                _ => "knowledge/",
            }));
            return found("wsx-flat", &ev);
        }
    }
    if has_skills(root, ".claude/skills") {
        return found("claude-skills", &[".claude/skills/*/SKILL.md"]);
    }
    if has_skills(root, "skills") {
        return found("claude-skills", &["skills/*/SKILL.md"]);
    }
    if is_dir(root, ".cursor/rules") {
        return found("cursor-rules", &[".cursor/rules/"]);
    }
    if is_file(root, ".cursorrules") {
        return found("cursor-rules", &[".cursorrules"]);
    }
    if is_dir(root, ".obsidian") {
        return found("obsidian-vault", &[".obsidian/"]);
    }
    if has_skills(root, ".") {
        return found("claude-skills", &["*/SKILL.md"]);
    }
    if is_file(root, "AGENTS.md") {
        return found("agents-md", &["AGENTS.md"]);
    }
    found("plain", &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dialect_has_a_layout_the_model_accepts() {
        for (name, _) in DIALECTS {
            assert!(layout(name).is_ok(), "{name}: {:?}", layout(name).err());
        }
        assert!(layout("nope").unwrap_err().contains("known:"));
    }

    #[test]
    fn detection_follows_the_order_and_says_why() {
        let case = |files: &[&str]| {
            let d = tempfile::tempdir().unwrap();
            for f in files {
                let p = d.path().join(f);
                if f.ends_with('/') {
                    std::fs::create_dir_all(&p).unwrap();
                } else {
                    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                    std::fs::write(p, "x").unwrap();
                }
            }
            detect(d.path())
        };
        assert_eq!(
            case(&["AGENTS.md", "03-skills/", "06-context/"]).dialect,
            "snds-workspace"
        );
        assert_eq!(case(&[".wsx/", "03-skills/"]).dialect, "snds-workspace");
        let flat = case(&["skills/", "context/", "projects/"]);
        assert_eq!(flat.dialect, "wsx-flat");
        assert_eq!(flat.evidence, ["skills/", "context/", "projects/"]);
        assert_eq!(
            case(&[".claude/skills/a/SKILL.md"]).dialect,
            "claude-skills"
        );
        assert_eq!(case(&["skills/a/SKILL.md"]).dialect, "claude-skills");
        assert_eq!(case(&[".cursor/rules/x.mdc"]).dialect, "cursor-rules");
        assert_eq!(case(&[".cursorrules"]).dialect, "cursor-rules");
        assert_eq!(
            case(&[".obsidian/", "AGENTS.md", "note.md"]).dialect,
            "obsidian-vault",
            "a vault with AGENTS.md is a vault"
        );
        assert_eq!(case(&["research/SKILL.md"]).dialect, "claude-skills");
        assert_eq!(case(&["AGENTS.md", "src/main.rs"]).dialect, "agents-md");
        let plain = case(&["notes.md"]);
        assert_eq!(plain.dialect, "plain");
        assert!(plain.evidence.is_empty());
    }
}
