//! Dialects (model v1 §17, plan 18 §5.1): how one folder shape maps onto the model's types.
//!
//! A dialect is data, in the shape of `schemas/v1/dialect.schema.json`. It holds the signs that
//! recognise the shape and the layout rules that type its files. It may extend another dialect,
//! or one of the built-in layout maps (`docs/model/dialects/<id>.layout.json`). Its own rules come
//! first, then the rules of what it extends. This module reads a dialect, checks its signs against
//! a list of files and resolves its full layout map. The index (`sy-index`) picks one and uses it.

use serde::Deserialize;

use crate::layout::{Exclusion, Layout, Rule, full_match};

/// One dialect file, as `dialect.schema.json` describes it.
#[derive(Debug, Clone, Deserialize)]
pub struct DialectDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub detect: Option<Signs>,
    /// Another dialect, or a built-in layout map, whose rules apply after this one's.
    #[serde(default)]
    pub extends: Option<String>,
    /// The neutral dialect, used when no other matches. It needs no signs.
    #[serde(default)]
    pub fallback: bool,
    #[serde(rename = "layout")]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub exclude: Vec<Exclusion>,
    #[serde(default)]
    pub note: Option<String>,
}

/// The signs that a workspace has a shape: every glob in `all` matches some file, and at least
/// one glob in `any` does.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Signs {
    #[serde(default)]
    pub all: Vec<String>,
    #[serde(default)]
    pub any: Vec<String>,
}

/// How well a workspace's files fit a dialect's signs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fit {
    /// How many signs held: every glob in `all`, plus each glob in `any` that matched.
    pub score: usize,
    /// The globs that held, each with the first file that matched it, as `glob (path)`.
    pub evidence: Vec<String>,
}

impl Signs {
    /// The fit, or `None` when a glob in `all` matches no file, or no glob in `any` matches.
    /// Signs with no globs at all never fit: only the fallback goes without signs.
    pub fn fit<'a>(&self, files: impl IntoIterator<Item = &'a str> + Clone) -> Option<Fit> {
        if self.all.is_empty() && self.any.is_empty() {
            return None;
        }
        let first = |glob: &str| files.clone().into_iter().find(|f| full_match(f, glob));
        let mut evidence = Vec::new();
        for glob in &self.all {
            evidence.push(format!("{glob} ({})", first(glob)?));
        }
        let mut hits = 0;
        for glob in &self.any {
            if let Some(f) = first(glob) {
                evidence.push(format!("{glob} ({f})"));
                hits += 1;
            }
        }
        if !self.any.is_empty() && hits == 0 {
            return None;
        }
        Some(Fit {
            score: self.all.len() + hits,
            evidence,
        })
    }
}

impl DialectDef {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let def: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if !def.fallback && def.detect.is_none() {
            return Err(format!(
                "dialect {}: only the fallback may go without signs",
                def.id
            ));
        }
        Ok(def)
    }

    /// The full layout map: this dialect's rules and exclusions first, then those of what it
    /// extends, followed to the end of the chain. `base` finds an extended dialect or layout map
    /// by id; a dialect is returned as a resolved layout, so this only looks one step down.
    pub fn resolve(
        &self,
        base: impl FnOnce(&str) -> Result<Layout, String>,
    ) -> Result<Layout, String> {
        let mut layout = Layout {
            name: self.name.clone(),
            default_persona: None,
            rules: self.rules.clone(),
            exclude: self.exclude.clone(),
        };
        if let Some(parent) = &self.extends {
            let b =
                base(parent).map_err(|e| format!("dialect {} extends {parent}: {e}", self.id))?;
            layout.default_persona = b.default_persona;
            layout.rules.extend(b.rules);
            for x in b.exclude {
                if !layout.exclude.iter().any(|o| o.pattern == x.pattern) {
                    layout.exclude.push(x);
                }
            }
        }
        Ok(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(json: &str) -> DialectDef {
        DialectDef::from_json(json).unwrap()
    }

    #[test]
    fn signs_need_every_all_and_one_any() {
        let s = Signs {
            all: vec!["*Areas/**".into(), "*Resources/**".into()],
            any: vec!["Projects/**".into(), "1 Projects/**".into()],
        };
        let files = [
            "1 Projects/a/README.md",
            "2 Areas/health.md",
            "3 Resources/x.md",
        ];
        let fit = s.fit(files).unwrap();
        assert_eq!(fit.score, 3);
        assert_eq!(
            fit.evidence,
            [
                "*Areas/** (2 Areas/health.md)",
                "*Resources/** (3 Resources/x.md)",
                "1 Projects/** (1 Projects/a/README.md)"
            ]
        );
        assert!(
            s.fit(["2 Areas/health.md", "3 Resources/x.md"]).is_none(),
            "no any"
        );
        assert!(
            s.fit(["Projects/a.md", "2 Areas/h.md"]).is_none(),
            "an all is missing"
        );
        assert!(Signs::default().fit(["a.md"]).is_none(), "no signs, no fit");
    }

    #[test]
    fn only_the_fallback_goes_without_signs() {
        let e = DialectDef::from_json(
            r#"{"id": "x", "name": "X", "model_version": "1.0", "layout": [{"match": "**", "type": "note"}]}"#,
        )
        .unwrap_err();
        assert!(e.contains("only the fallback"), "{e}");
    }

    #[test]
    fn own_rules_come_before_the_base() {
        let d = def(
            r#"{"id": "child", "name": "Child", "model_version": "1.0", "detect": {"any": ["a/**"]},
                "extends": "base", "layout": [{"match": "a/*.md", "type": "knowledge"}],
                "exclude": [{"match": "tmp/**", "reason": "scratch"}]}"#,
        );
        let base = Layout::from_json(
            r#"{"name": "Base", "default_persona": "personal",
                "layout": [{"match": "**/*.md", "type": "note"}],
                "exclude": [{"match": "tmp/**", "reason": "dup"}, {"match": ".git/**", "reason": "git"}]}"#,
        )
        .unwrap();
        let l = d
            .resolve(|id| {
                assert_eq!(id, "base");
                Ok(base)
            })
            .unwrap();
        let rules: Vec<&str> = l.rules.iter().map(|r| r.pattern.as_str()).collect();
        assert_eq!(rules, ["a/*.md", "**/*.md"]);
        let ex: Vec<&str> = l.exclude.iter().map(|x| x.reason.as_str()).collect();
        assert_eq!(ex, ["scratch", "git"], "the dialect's own exclusion wins");
        assert_eq!(l.default_persona.as_deref(), Some("personal"));
        assert_eq!(l.name, "Child");
    }
}
