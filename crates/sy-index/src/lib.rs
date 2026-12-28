//! Parser and index: walks a workspace, parses files into nodes and edges by the layout map, and
//! keeps a SQLite index (with full-text search) in the app's data folder, never in the workspace.
//! The dialect layer (Stage L item L0.3) picks how a workspace's folder shape maps onto the model.
//!
//! The index of sources (Stage L item L2.2) is [`sources`]: every connected source's items with their
//! switches and order of preference.
//!
//! One index over every source (Stage L item L3.2) is [`items`]: the workspace's items and every
//! source's, tagged with source, switch state and rank, stored beside the files.
//!
//! Claims on context items (Stage L item L5.5) find their item through [`claim`]: by key, by a file
//! inside it, or by name.
//!
//! `[[wikilinks]]` are read and resolved in [`links`], by the workspace's own rules.
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, item 3; docs/stage-l/STAGE-L.md, L0.3.

pub mod claim;
pub mod delta;
pub mod dialect;
pub mod index;
pub mod items;
pub mod links;
pub mod parse;
pub mod sources;

pub use claim::{FoundBy, ItemMatch};
pub use delta::{Delta, FileRef, Move, MovedBy};
pub use dialect::{DataDialect, Detected, Dialect, Dialects};
pub use index::{Coverage, EdgeRow, FileRow, Index, NodeInfo, Report, Run, walker};
pub use items::{
    IndexItem, IndexSource, ItemQuery, ItemState, ItemsChange, KindCount, ListedItem, SourceListing,
};
pub use links::{Names, Resolved};
