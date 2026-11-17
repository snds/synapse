//! The harness and verdict types, matching `schemas/v1/harness.schema.json` and
//! `schemas/v1/verdict.schema.json`. A harness file is checked against its schema first
//! ([`Harness::parse`]), so these types never see a shape the schema refuses.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A harness: what good work looks like for one kind of output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Harness {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// Bumped by every approved change (D116); verdicts record it.
    pub version: u32,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub scope: Scope,
    pub criteria: Vec<Criterion>,
    pub policy: Policy,
    /// Why the gate loosened or changed meaning, version by version, append-only: the intent
    /// gate ([`crate::intent`]) passes such a change only when it's listed here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub amendments: Vec<Amendment>,
}

/// One version's reason for loosening a harness or changing what it means.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Amendment {
    pub version: u32,
    pub why: String,
    /// The changes it explains, as the intent gate keys them (`c4:threshold`, `policy:retries`).
    pub changes: Vec<String>,
}

/// Where a harness applies: the domain and area, the output, the requests that select it, and the
/// words that name the area in any workspace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub domain: String,
    pub area: String,
    pub output: String,
    /// How the catalog groups it: output (the default), domain or role (L4.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<HarnessKind>,
    pub triggers: Vec<String>,
    pub terms: Vec<String>,
}

/// How the catalog groups a harness (plan 18 §5.4). Synapse's own harness is a fourth group, set
/// by its id and where it comes from, never by this field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessKind {
    /// Makes one kind of thing (a spec, a screen).
    Output,
    /// Holds a kind of work to a standard, whatever it makes.
    Domain,
    /// A way of working.
    Role,
}

/// One numbered, testable statement, what to read before meeting it, and how it's decided.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Criterion {
    pub id: String,
    pub level: Level,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default)]
    pub supply: Vec<Selector>,
    pub check: Check,
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    Must,
    MustNot,
    Should,
}

/// A role in the model, bound to files in each workspace by [`crate::resolve`] (D118).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Selector {
    /// The foundations the area's hub loads first. `terms` name an area other than the
    /// harness's own, so its hub is found without a name.
    Foundation {
        area: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        terms: Vec<String>,
    },
    /// The area's lead skill.
    Hub {
        area: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        terms: Vec<String>,
    },
    /// The area's specialty skills on a topic.
    Spokes {
        area: String,
        topic: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        terms: Vec<String>,
    },
    /// The operating model that governs an area.
    Framework {
        governs: String,
        #[serde(default)]
        terms: Vec<String>,
    },
    /// Knowledge entries with these triggers, freshest first.
    Knowledge {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        domain: Option<String>,
        triggers: Vec<String>,
    },
    /// The task's approved intent or plan: bound per task.
    Intent(String),
    /// The project's own values: bound per project.
    Values { kind: String },
    /// A standard others follow, by topic.
    Reference { topic: Vec<String> },
}

/// How a criterion is decided: measured, then judged, then a person (D119).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "class", rename_all = "lowercase", deny_unknown_fields)]
pub enum Check {
    Measured {
        check: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold: Option<Value>,
    },
    Judged {
        rubric: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        views: Option<u8>,
        calibration: Calibration,
    },
    Person {
        who: String,
    },
    Unbound {
        note: String,
    },
}

/// A judge's standing: advisory until an approved proposal promotes it (D117).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calibration {
    pub status: JudgeStatus,
    #[serde(default = "floor")]
    pub floor: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreement: Option<Agreement>,
}

fn floor() -> f64 {
    0.6
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JudgeStatus {
    Advisory,
    Counting,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agreement {
    pub kappa: f64,
    pub labels: u32,
    pub as_of: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub retry_cap: u8,
    pub escape: String,
    pub modes: Modes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposals_per_day: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modes {
    pub explore: String,
    pub ship: String,
}

impl Harness {
    /// A harness from its file's text: checked against the schema, then read into the types.
    pub fn parse(text: &str) -> Result<Harness, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let schemas = sy_model::schema::Schemas::load()?;
        schemas
            .validate("harness", &value)
            .map_err(|errors| errors.join("; "))?;
        serde_json::from_value(value).map_err(|e| e.to_string())
    }

    /// The harness's hash: blake3 of its canonical JSON (the types' own field order). A verdict
    /// carries it, so an edit outside review shows as a changed hash (the tamper wall, H2).
    pub fn hash(&self) -> String {
        let bytes = serde_json::to_vec(self).expect("a harness serializes");
        blake3::hash(&bytes).to_hex().to_string()
    }
}

/// One gate run's record (`schemas/v1/verdict.schema.json`). Written by the CLI and the service
/// only (H2); defined here so the shapes stay in one place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verdict {
    #[serde(rename = "type")]
    pub kind: String,
    pub run: String,
    pub harness: HarnessRef,
    pub workspace: WorkspaceRef,
    pub task: Task,
    pub mode: String,
    pub attempt: u32,
    pub retry_cap: u32,
    pub result: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<Blocked>,
    pub criteria: Vec<CriterionResult>,
    #[serde(default)]
    pub supply_gaps: Vec<SupplyGap>,
    #[serde(default)]
    pub proposals: Vec<String>,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarnessRef {
    pub id: String,
    pub version: u32,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceRef {
    pub index_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialect: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub request: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blocked {
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CriterionResult {
    pub id: String,
    pub level: Level,
    pub class: String,
    pub result: String,
    pub counted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judge: Option<Value>,
    #[serde(default)]
    pub evidence: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyGap {
    pub criterion: String,
    pub selector: Selector,
}

/// A job, role or domain mix a workspace must support (`schemas/v1/role.schema.json`): the
/// harness compiler's input (D124, D125).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Role {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub version: u32,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub domains: Vec<RoleDomain>,
    pub produces: Vec<Produces>,
}

/// Where a role works, and how deep: the level sets the altitude of what the compiler drafts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleDomain {
    pub domain: String,
    pub level: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seniority: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<String>,
}

/// One output a role makes: a library harness, or an output with no harness yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Produces {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<String>,
    pub weight: String,
}

impl Role {
    /// A role from its file's text: checked against the schema, then read into the types.
    pub fn parse(text: &str) -> Result<Role, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let schemas = sy_model::schema::Schemas::load()?;
        schemas
            .validate("role", &value)
            .map_err(|errors| errors.join("; "))?;
        serde_json::from_value(value).map_err(|e| e.to_string())
    }

    /// blake3 of its canonical JSON, so a supply plan names the role version it compiled.
    pub fn hash(&self) -> String {
        let bytes = serde_json::to_vec(self).expect("a role serializes");
        blake3::hash(&bytes).to_hex().to_string()
    }

    /// The level and seniority this role works at for a harness's domain and area: the entry that
    /// lists the area, then the entry for the domain, else intermediate.
    pub fn level_for(&self, domain: &str, area: &str) -> (String, Option<String>) {
        self.domains
            .iter()
            .find(|d| d.areas.iter().any(|a| a == area))
            .or_else(|| self.domains.iter().find(|d| d.domain == domain))
            .map(|d| (d.level.clone(), d.seniority.clone()))
            .unwrap_or_else(|| ("intermediate".to_owned(), None))
    }
}
