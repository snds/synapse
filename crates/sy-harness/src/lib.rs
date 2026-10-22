//! Harnesses (Stage H, docs/stage-h/STAGE-H.md; the design is docs/plan/09-harnesses.md).
//!
//! A harness is a portable definition of good work for one kind of output. Before the work it
//! names what the agent must read, as role selectors, never paths (D118); after it, how each
//! criterion is decided. This crate holds the model types ([`model`]) and binds a harness's supply
//! to one workspace ([`resolve`]). The brief, the gate and the verdict records come in H1 and H2.
pub mod model;
pub mod resolve;

pub use model::{Check, Criterion, Harness, Level, Selector, Verdict};
pub use resolve::{Binding, Resolution, State, Workspace, resolve};
