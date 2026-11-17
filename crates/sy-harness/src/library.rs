//! The app's own library, built in: the starter harnesses (`harnesses/`, D123) and the generic
//! roles (`roles/`, D125). A workspace's own harnesses and roles come later, as its own files.

use crate::model::{Harness, Role};

const HARNESSES: [&str; 6] = [
    include_str!("../../../harnesses/design-system.component-spec.json"),
    include_str!("../../../harnesses/research.finding.json"),
    include_str!("../../../harnesses/workspace.correction.json"),
    include_str!("../../../harnesses/ui.screen.json"),
    include_str!("../../../harnesses/visual-qa.literal.json"),
    include_str!("../../../harnesses/visual-qa.review.json"),
];

const ROLES: [&str; 3] = [
    include_str!("../../../roles/design-system-lead.json"),
    include_str!("../../../roles/product-designer.json"),
    include_str!("../../../roles/ux-researcher.json"),
];

/// The starter harnesses, each checked against its schema. They are built in, so they are read
/// once per process: the gate asks for them on every run (Synapse's own harness runs on every
/// proposal its agent makes, L1.4).
pub fn harnesses() -> Result<Vec<Harness>, String> {
    static READ: std::sync::OnceLock<Result<Vec<Harness>, String>> = std::sync::OnceLock::new();
    READ.get_or_init(|| HARNESSES.iter().map(|t| Harness::parse(t)).collect())
        .clone()
}

/// The generic roles, each checked against its schema.
pub fn roles() -> Result<Vec<Role>, String> {
    ROLES.iter().map(|t| Role::parse(t)).collect()
}
