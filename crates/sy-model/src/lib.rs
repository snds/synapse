//! Workspace model v1 (docs/model/model-v1.md): node types, edges, IDs and values.
//!
//! Stage 1 item 1 starts it with permanent IDs (D59). Item 2 adds the node types, edges, the
//! layout-map loader, value forms and schema validation.

/// The model version this crate implements.
pub const MODEL_VERSION: &str = "1.0";

pub mod device;
pub mod dialect;
pub mod id;
pub mod layout;
pub mod licence;
pub mod markers;
pub mod node;
pub mod notice;
pub mod schema;
pub mod seed;
pub mod skill_note;
pub mod sources;
pub mod text;
pub mod validity;
pub mod values;
pub mod words;
