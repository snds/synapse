//! Harnesses (Stage H, docs/stage-h/STAGE-H.md; the design is docs/plan/09-harnesses.md).
//!
//! A harness is a portable definition of good work for one kind of output. Before the work it
//! names what the agent must read, as role selectors, never paths (D118); after it, how each
//! criterion is decided. This crate holds the model types ([`model`]) and binds a harness's supply
//! to one workspace ([`resolve`]). The compiler ([`compile`]) reads a role against the library and
//! a workspace and plans what the workspace needs so the role's harnesses can supply their
//! criteria, and [`accept`] turns its plan into proposals a person applies one by one. The brief, the gate and the verdict records come in H1 and H2.
pub mod accept;
pub mod compile;
pub mod library;
pub mod model;
pub mod research;
pub mod resolve;

pub use compile::{SupplyPlan, compile};
pub use model::{Check, Criterion, Harness, Level, Role, Selector, Verdict};
pub use resolve::{Binding, Resolution, State, Workspace, resolve};
