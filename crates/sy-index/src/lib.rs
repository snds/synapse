//! Parser and index: walks a workspace, parses files into nodes and edges by the layout map, and
//! keeps a SQLite index (with full-text search) in the app's data folder, never in the workspace.
//! The dialect layer (Stage L item L0.3) picks how a workspace's folder shape maps onto the model.
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, item 3; docs/stage-l/STAGE-L.md, L0.3.

pub mod dialect;
pub mod index;
pub mod parse;

pub use dialect::{DataDialect, Detected, Dialect, Dialects};
pub use index::{Coverage, EdgeRow, FileRow, Index, NodeInfo, Report, Run};
