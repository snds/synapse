//! Node types and edges (model v1 §3 and §5).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

macro_rules! names {
    ($(#[$m:meta])* $vis:vis enum $name:ident { $($variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
        #[ts(export)]
        $vis enum $name { $(#[serde(rename = $text)] $variant),+ }

        impl $name {
            /// Every value, in declaration order.
            pub const ALL: &[$name] = &[$($name::$variant),+];
            /// The name used in files and schemas.
            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }
        }

        impl FromStr for $name {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, String> {
                match s { $($text => Ok($name::$variant),)+ _ => Err(format!("unknown {}: {s}", stringify!($name))) }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
        }
    };
}

names! {
    /// Every node type: the core types (§3.2), then the supporting types (§3.4), then `unknown`.
    pub enum NodeType {
        Workspace = "workspace", Persona = "persona", Domain = "domain", Skill = "skill",
        Framework = "framework", Knowledge = "knowledge", Memory = "memory", Project = "project",
        Session = "session", Route = "route", Tool = "tool", Surface = "surface",
        Integration = "integration", Device = "device", View = "view", Plugin = "plugin",
        Reference = "reference",
        Context = "context", Template = "template", Adapter = "adapter", Nav = "nav", Note = "note",
        SkillResource = "skill-resource", Asset = "asset", Data = "data", AppConfig = "app-config",
        Code = "code", Archive = "archive",
        Unknown = "unknown",
    }
}

impl NodeType {
    /// The subtypes model v1 §3.3 names for this type. A layout map may add its own.
    pub fn known_subtypes(self) -> &'static [&'static str] {
        match self {
            NodeType::Memory => &["decision", "fact", "feedback", "reference"],
            NodeType::Skill => &["foundation", "hub", "spoke", "cross-cutting"],
            NodeType::Reference => &["standard", "spec", "preferences", "playbook"],
            NodeType::Session => &["fragment", "log", "log-archive"],
            NodeType::Context => &[
                "critical-facts",
                "role",
                "project-context",
                "registry",
                "index",
            ],
            _ => &[],
        }
    }

    /// Reads a frontmatter `type`. A subtype may stand in `type` (D56): `decision` means a memory
    /// of kind decision. Skill tiers live in `metadata.tier`, so they never stand in `type`.
    pub fn from_frontmatter(value: &str) -> Option<(NodeType, Option<&'static str>)> {
        if let Ok(t) = value.parse::<NodeType>() {
            return Some((t, None));
        }
        [
            NodeType::Memory,
            NodeType::Reference,
            NodeType::Session,
            NodeType::Context,
        ]
        .into_iter()
        .find_map(|t| {
            t.known_subtypes()
                .iter()
                .find(|s| **s == value)
                .map(|s| (t, Some(*s)))
        })
    }
}

names! {
    /// Edge kinds (§5).
    pub enum EdgeKind {
        Hub = "hub", Prerequisite = "prerequisite", Related = "related",
        GovernedBy = "governed_by", Governs = "governs", DefersTo = "defers_to", Uses = "uses",
        BelongsTo = "belongs_to",
        BuildsOn = "builds-on", RelatesTo = "relates-to", Contradicts = "contradicts",
        Refutes = "refutes", Exemplifies = "exemplifies",
        RoutesTo = "routes_to", Implements = "implements", Owns = "owns",
        GeneratedFrom = "generated_from", InstanceOf = "instance_of", Mentions = "mentions",
        Link = "link",
    }
}

/// How an edge behaves when loading and checking (§5, D67).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum Strength {
    /// Load the target first: part of the load chain.
    Hard,
    /// Navigational; never loaded automatically.
    Soft,
    /// Loads only when the task needs it, across domains, never in the load chain (D67).
    OnDemand,
    /// Runs after the work is produced.
    Lens,
    /// Wins on conflict.
    Precedence,
    /// A typed relation between notes.
    Typed,
    /// Anything else: grouping, hints, walls, generation, live references, plain links.
    Other,
}

impl EdgeKind {
    pub fn strength(self) -> Strength {
        use EdgeKind::*;
        match self {
            Hub | Prerequisite => Strength::Hard,
            Related => Strength::Soft,
            Uses => Strength::OnDemand,
            GovernedBy | Governs => Strength::Lens,
            DefersTo => Strength::Precedence,
            BuildsOn | RelatesTo | Contradicts | Refutes | Exemplifies => Strength::Typed,
            _ => Strength::Other,
        }
    }

    /// True for the edges a load chain follows. Only hard edges do; `uses` never does (D67).
    pub fn in_load_chain(self) -> bool {
        self.strength() == Strength::Hard
    }
}

/// A directed edge. `origin` names the field or link that declared it, so every edge can be
/// traced back to the text that made it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Edge {
    pub source: String,
    pub target: String,
    pub kind: EdgeKind,
    pub origin: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for t in NodeType::ALL {
            assert_eq!(t.as_str().parse::<NodeType>().unwrap(), *t);
        }
        for k in EdgeKind::ALL {
            assert_eq!(k.as_str().parse::<EdgeKind>().unwrap(), *k);
        }
        assert_eq!(
            serde_json::to_string(&NodeType::SkillResource).unwrap(),
            "\"skill-resource\""
        );
    }

    #[test]
    fn subtypes_stand_in_type() {
        assert_eq!(
            NodeType::from_frontmatter("decision"),
            Some((NodeType::Memory, Some("decision")))
        );
        assert_eq!(
            NodeType::from_frontmatter("playbook"),
            Some((NodeType::Reference, Some("playbook")))
        );
        assert_eq!(
            NodeType::from_frontmatter("knowledge"),
            Some((NodeType::Knowledge, None))
        );
        assert_eq!(
            NodeType::from_frontmatter("hub"),
            None,
            "skill tiers live in metadata.tier"
        );
        assert_eq!(NodeType::from_frontmatter("banana"), None);
    }

    #[test]
    fn only_hard_edges_join_the_load_chain() {
        let chain: Vec<_> = EdgeKind::ALL.iter().filter(|k| k.in_load_chain()).collect();
        assert_eq!(chain, [&EdgeKind::Hub, &EdgeKind::Prerequisite]);
        assert_eq!(EdgeKind::Uses.strength(), Strength::OnDemand);
    }

    /// The node types here match the layout map's types and the schemas' file names.
    #[test]
    fn layout_types_are_known() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/model/dialects/snds-workspace.layout.json"
        ))
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        for rule in v["layout"].as_array().unwrap() {
            let t = rule["type"].as_str().unwrap();
            assert!(
                t.parse::<NodeType>().is_ok(),
                "layout type {t} is not a NodeType"
            );
        }
    }
}
