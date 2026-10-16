//! Generated text must already be Linter-clean (watch-guard spike, rule 4): a fixed point of the
//! workspace's enabled Obsidian Linter rules, read from its settings. Obsidian lints a file when
//! it's saved by hand, so text the writer adds must not give the Linter anything to change.
//!
//! Implemented rules (the ones the workspace enables): `trailing-spaces`,
//! `consecutive-blank-lines` and `space-after-list-markers`. Fenced code blocks are left alone,
//! as the Linter leaves them. Other enabled rules are reported as not checked.

use std::path::Path;

use serde_json::Value;

const KNOWN: [&str; 3] = [
    "trailing-spaces",
    "consecutive-blank-lines",
    "space-after-list-markers",
];

/// The enabled rules this module applies, and the enabled ones it doesn't know.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rules {
    pub enabled: Vec<&'static str>,
    pub unknown: Vec<String>,
}

impl Rules {
    /// Reads `.obsidian/plugins/obsidian-linter/data.json`. No settings means no rules.
    pub fn load(root: &Path) -> Rules {
        let path = root.join(".obsidian/plugins/obsidian-linter/data.json");
        let Some(cfg) = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        else {
            return Rules::default();
        };
        let mut rules = Rules::default();
        if let Some(map) = cfg.get("ruleConfigs").and_then(Value::as_object) {
            for (name, conf) in map {
                if conf.get("enabled").and_then(Value::as_bool) != Some(true) {
                    continue;
                }
                match KNOWN.iter().find(|k| **k == name) {
                    Some(k) => rules.enabled.push(k),
                    None => rules.unknown.push(name.clone()),
                }
            }
        }
        rules.enabled.sort_unstable();
        rules.unknown.sort();
        rules
    }

    /// The text after the enabled rules run once.
    pub fn apply(&self, text: &str) -> String {
        let on = |r: &str| self.enabled.contains(&r);
        let mut out: Vec<String> = Vec::new();
        let mut fence = false;
        let mut blank_run = 0;
        for line in text.split('\n') {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fence = !fence;
                out.push(line.to_owned());
                blank_run = 0;
                continue;
            }
            if fence {
                out.push(line.to_owned());
                continue;
            }
            let (body, cr) = line.strip_suffix('\r').map_or((line, ""), |b| (b, "\r"));
            let mut l = body.to_owned();
            if on("trailing-spaces") {
                l = l.trim_end_matches([' ', '\t']).to_owned();
            }
            if on("space-after-list-markers") {
                l = list_marker(&l);
            }
            if on("consecutive-blank-lines") && l.trim().is_empty() {
                blank_run += 1;
                if blank_run > 1 {
                    continue;
                }
            } else {
                blank_run = 0;
            }
            out.push(format!("{l}{cr}"));
        }
        out.join("\n")
    }

    /// True when the rules change nothing: what the writer requires of generated text.
    pub fn is_clean(&self, text: &str) -> bool {
        self.apply(text) == text
    }
}

/// One space after a list marker (`-`, `*`, `+`, `1.`, `1)`), keeping the indentation.
fn list_marker(line: &str) -> String {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let marker_len = if rest.starts_with(['-', '*', '+']) {
        1
    } else {
        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 && rest[digits..].starts_with(['.', ')']) {
            digits + 1
        } else {
            0
        }
    };
    if marker_len == 0 {
        return line.to_owned();
    }
    let after = &rest[marker_len..];
    let spaces = after.len() - after.trim_start_matches(' ').len();
    // Only a marker followed by one or more spaces and then text is a list item ("---" isn't).
    if spaces == 0 || after.trim().is_empty() {
        return line.to_owned();
    }
    format!(
        "{}{} {}",
        &line[..indent],
        &rest[..marker_len],
        after.trim_start_matches(' ')
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Rules {
        Rules {
            enabled: KNOWN.to_vec(),
            unknown: vec![],
        }
    }

    #[test]
    fn fixes_what_the_linter_would() {
        let r = all();
        assert_eq!(
            r.apply("a  \n\n\n\nb\n-   item\n1.  two\n"),
            "a\n\nb\n- item\n1. two\n"
        );
        assert!(
            r.is_clean("- **Quokka:** next\n\n```\ncode   \n\n\n```\n"),
            "fenced code is left alone"
        );
        assert!(!r.is_clean("trailing \n"));
        assert!(
            r.is_clean("---\ntitle: x\n---\n"),
            "a rule line isn't a list item"
        );
        assert!(r.is_clean("a\r\n\r\nb\r\n"));
    }

    #[test]
    fn reads_the_workspace_settings() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".obsidian/plugins/obsidian-linter");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(
            p.join("data.json"),
            r#"{"ruleConfigs": {"trailing-spaces": {"enabled": true}, "yaml-timestamp": {"enabled": true}, "capitalize-headings": {"enabled": false}}}"#,
        )
        .unwrap();
        let r = Rules::load(dir.path());
        assert_eq!(r.enabled, ["trailing-spaces"]);
        assert_eq!(r.unknown, ["yaml-timestamp"]);
        assert_eq!(Rules::load(&dir.path().join("none")), Rules::default());
    }
}
