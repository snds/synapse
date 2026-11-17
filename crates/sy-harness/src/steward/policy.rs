//! The tighten-only policy chain (D236, plan 18 §3.2): the limits Synapse's own harness works to.
//!
//! The chain has layers, applied in order:
//!
//! 1. **Synapse's built-in floor** ([`Policy::builtin`]): budgets, and the files Synapse never
//!    writes (agent configs that grant tools or hooks, and its own policy and harness).
//! 2. **The workspace** (`.sy/harness-policy.json`). It sets the floor for its own workspace: its
//!    numbers replace the built-in ones, up to hard ceilings, and its lists add to them.
//! 3. **Sources**, then **the project** (`<project folder>/.sy/harness-policy.json`). Each can
//!    only tighten: a lower number replaces a higher one, a list adds to what is there. A layer
//!    that tries to loosen a number keeps the stricter value, and the chain says so.
//!
//! No layer can remove an entry from a list, because a layer only names what it adds. A layer
//! that can't be read breaks the chain, and Synapse's harness refuses every change until it is
//! fixed: a broken restriction never silently becomes no restriction.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// The workspace's layer, at its root; a project's sits at the same place in its folder.
pub const FILE: &str = ".sy/harness-policy.json";

/// The most tokens a session rule may carry (the session-rule schema's own ceiling).
const RULE_BUDGET_CEILING: i64 = 300;
/// The furthest a session rule's end date may be (session-rules.md: at most a year out).
const RULE_DAYS_CEILING: i64 = 365;
/// The longest window the change ledger takes (`change-effect.schema.json`).
const WINDOW_CEILING: i64 = 365;

/// One layer as written: every field optional, nothing else allowed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// The most tokens the files every session loads may come to, together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_load_budget_tokens: Option<i64>,
    /// The most tokens one session rule may carry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_rule_budget_tokens: Option<i64>,
    /// The furthest a session rule's end date may be, in days from today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_rule_max_days: Option<i64>,
    /// The longest window a change's test may take, in days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_max_days: Option<i64>,
    /// Paths Synapse never writes (globs, as the layout map matches them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protect: Vec<String>,
    /// Files a generator writes, beyond the ones Synapse already knows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub generated: Vec<String>,
    /// Files every session loads, beyond the contract, its adapters and the session floor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto_load: Vec<String>,
}

/// A glob and the layer that added it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Added {
    pub glob: String,
    pub layer: String,
}

/// The policy in force: each number with the layer that set it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Policy {
    pub auto_load_budget_tokens: (i64, String),
    pub session_rule_budget_tokens: (i64, String),
    pub session_rule_max_days: (i64, String),
    pub window_max_days: (i64, String),
    pub protect: Vec<Added>,
    pub generated: Vec<Added>,
    pub auto_load: Vec<Added>,
}

/// The chain, resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chain {
    pub policy: Policy,
    /// The layers applied, in order.
    pub layers: Vec<String>,
    /// Loosening a layer tried, each kept at the stricter value.
    pub refused: Vec<String>,
    /// Layers that couldn't be read. While any is here, Synapse proposes nothing.
    pub broken: Vec<String>,
}

const BUILTIN: &str = "Synapse's floor";

impl Policy {
    /// Synapse's built-in floor.
    pub fn builtin() -> Policy {
        let from = |g: &str| Added {
            glob: g.to_owned(),
            layer: BUILTIN.to_owned(),
        };
        Policy {
            auto_load_budget_tokens: (12_000, BUILTIN.to_owned()),
            session_rule_budget_tokens: (RULE_BUDGET_CEILING, BUILTIN.to_owned()),
            session_rule_max_days: (RULE_DAYS_CEILING, BUILTIN.to_owned()),
            window_max_days: (90, BUILTIN.to_owned()),
            // Agent configs grant tools, hooks and permissions: a change to one goes through the
            // adopt gate's consent (L2.4) or `sy setup` (L5.2), never a correction. Synapse's own
            // policy and harness change only by a person's hand or a harness proposal.
            protect: [
                ".mcp.json",
                "**/.mcp.json",
                ".claude/settings.json",
                ".claude/settings.local.json",
                "**/.claude/settings.json",
                "**/.claude/settings.local.json",
                ".cursor/mcp.json",
                ".vscode/mcp.json",
                ".codex/config.toml",
                ".gemini/settings.json",
                FILE,
                "**/.sy/harness-policy.json",
                "harnesses/workspace.correction.json",
            ]
            .into_iter()
            .map(from)
            .collect(),
            generated: Vec::new(),
            auto_load: Vec::new(),
        }
    }

    /// The four numbers, for the gate's evidence.
    pub fn numbers(&self) -> serde_json::Value {
        serde_json::json!({
            "auto_load_budget_tokens": self.auto_load_budget_tokens.0,
            "session_rule_budget_tokens": self.session_rule_budget_tokens.0,
            "session_rule_max_days": self.session_rule_max_days.0,
            "window_max_days": self.window_max_days.0,
        })
    }
}

/// Applies the layers in order: the workspace first (the floor), then each later one, tighten-only.
pub fn chain(workspace: Option<Layer>, later: &[(String, Layer)]) -> Chain {
    let mut c = Chain {
        policy: Policy::builtin(),
        layers: vec![BUILTIN.to_owned()],
        refused: Vec::new(),
        broken: Vec::new(),
    };
    if let Some(w) = workspace {
        apply(&mut c, "the workspace", &w, true);
    }
    for (name, l) in later {
        apply(&mut c, name, l, false);
    }
    c
}

/// One number a layer may set: its name, the layer's value, the value in force, its ceiling.
type Field<'a> = (&'static str, Option<i64>, &'a mut (i64, String), i64);

fn apply(c: &mut Chain, name: &str, l: &Layer, floor: bool) {
    c.layers.push(name.to_owned());
    let p = &mut c.policy;
    let fields: [Field; 4] = [
        (
            "auto_load_budget_tokens",
            l.auto_load_budget_tokens,
            &mut p.auto_load_budget_tokens,
            i64::MAX,
        ),
        (
            "session_rule_budget_tokens",
            l.session_rule_budget_tokens,
            &mut p.session_rule_budget_tokens,
            RULE_BUDGET_CEILING,
        ),
        (
            "session_rule_max_days",
            l.session_rule_max_days,
            &mut p.session_rule_max_days,
            RULE_DAYS_CEILING,
        ),
        (
            "window_max_days",
            l.window_max_days,
            &mut p.window_max_days,
            WINDOW_CEILING,
        ),
    ];
    for (field, want, have, ceiling) in fields {
        let Some(v) = want else { continue };
        if v < 1 {
            c.refused.push(format!(
                "{name} set {field} to {v}; it must be at least 1, so {} stays",
                have.0
            ));
        } else if v > ceiling {
            c.refused.push(format!(
                "{name} set {field} to {v}, over its ceiling of {ceiling}; {} stays",
                have.0
            ));
        } else if floor || v <= have.0 {
            *have = (v, name.to_owned());
        } else {
            c.refused.push(format!(
                "{name} tried to loosen {field} from {} to {v}; a layer after the workspace can only tighten, so {} stays",
                have.0, have.0
            ));
        }
    }
    for (list, add) in [
        (&mut p.protect, &l.protect),
        (&mut p.generated, &l.generated),
        (&mut p.auto_load, &l.auto_load),
    ] {
        for g in add {
            if !list.iter().any(|f| &f.glob == g) {
                list.push(Added {
                    glob: g.clone(),
                    layer: name.to_owned(),
                });
            }
        }
    }
}

/// Reads one layer file: none when it isn't there, an error when it can't be read.
pub fn read(path: &Path) -> Result<Option<Layer>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// The chain for a workspace: its own layer, the sources' layers (L2 passes them), and the
/// project's when Synapse works on one (its folder, relative to the root).
pub fn load(root: &Path, sources: &[(String, Layer)], project: Option<&str>) -> Chain {
    let mut broken = Vec::new();
    let workspace = read(&root.join(FILE)).unwrap_or_else(|e| {
        broken.push(format!("{FILE}: {e}"));
        None
    });
    let mut later: Vec<(String, Layer)> = sources.to_vec();
    if let Some(dir) = project {
        let rel = format!("{}/{FILE}", dir.trim_end_matches('/'));
        match read(&root.join(&rel)) {
            Ok(Some(l)) => later.push((format!("the project {dir}"), l)),
            Ok(None) => {}
            Err(e) => broken.push(format!("{rel}: {e}")),
        }
    }
    let mut c = chain(workspace, &later);
    c.broken = broken;
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(text: &str) -> Layer {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn the_workspace_sets_the_floor_and_later_layers_only_tighten() {
        let ws = layer(r#"{"auto_load_budget_tokens": 20000, "window_max_days": 120}"#);
        let project = layer(
            r#"{"auto_load_budget_tokens": 8000, "window_max_days": 200, "protect": ["notes/private/**"]}"#,
        );
        let c = chain(Some(ws), &[("the project p".to_owned(), project)]);
        // The workspace may raise its own floor; the project may lower it, never raise it.
        assert_eq!(
            c.policy.auto_load_budget_tokens,
            (8000, "the project p".into())
        );
        assert_eq!(c.policy.window_max_days, (120, "the workspace".into()));
        assert!(c.refused[0].contains("tried to loosen window_max_days from 120 to 200"));
        // Lists only grow: the built-in protections stay, the project's is added.
        assert!(c.policy.protect.iter().any(|f| f.glob == ".mcp.json"));
        assert!(
            c.policy
                .protect
                .iter()
                .any(|f| f.glob == "notes/private/**")
        );
        assert_eq!(c.layers, [BUILTIN, "the workspace", "the project p"]);
    }

    #[test]
    fn no_layer_passes_a_hard_ceiling_or_removes_a_protection() {
        let c = chain(
            Some(layer(
                r#"{"session_rule_budget_tokens": 900, "session_rule_max_days": 0}"#,
            )),
            &[],
        );
        assert_eq!(c.policy.session_rule_budget_tokens.0, 300);
        assert_eq!(c.policy.session_rule_max_days.0, 365);
        assert_eq!(c.refused.len(), 2, "{:?}", c.refused);
        // A layer has no way to name a removal: an unknown field is refused as a whole.
        assert!(serde_json::from_str::<Layer>(r#"{"unprotect": [".mcp.json"]}"#).is_err());
    }

    #[test]
    fn an_unreadable_layer_breaks_the_chain() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("p/.sy")).unwrap();
        std::fs::write(root.path().join("p").join(FILE), "{ not json").unwrap();
        let c = load(root.path(), &[], Some("p"));
        assert_eq!(c.broken.len(), 1, "{:?}", c);
        assert!(c.broken[0].starts_with("p/.sy/harness-policy.json"));
        let fine = load(root.path(), &[], None);
        assert!(fine.broken.is_empty());
        assert_eq!(fine.policy, Policy::builtin());
    }
}
