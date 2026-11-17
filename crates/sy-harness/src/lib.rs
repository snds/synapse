//! Harnesses (Stage H, docs/stage-h/STAGE-H.md; the design is docs/plan/09-harnesses.md).
//!
//! A harness is a portable definition of good work for one kind of output. Before the work it
//! names what the agent must read, as role selectors, never paths (D118); after it, how each
//! criterion is decided. This crate holds the model types ([`model`]) and binds a harness's supply
//! to one workspace ([`resolve`]). The compiler ([`compile`]) reads a role against the library and
//! a workspace and plans what the workspace needs so the role's harnesses can supply their
//! criteria, and [`accept`] turns its plan into proposals a person applies one by one. [`brief`] keys a plan by
//! the harness, index and task and gives the agent its three levels of reading, and [`lint`]
//! keeps harnesses portable and reports supply coverage (H1). [`checks`] holds the built-in
//! measured checks with their planted defects, [`gate`] runs them on a run's evidence and writes
//! the verdict behind the tamper wall, and [`propose`] turns an agent's harness proposal into a
//! reviewed one (H2). [`surface`] is how every agent app reaches the gate: Claude Code's stop hook,
//! the MCP server, CI, and each app's row saying whether it can block (H3). [`intent`] keeps a
//! harness's and a checker's original intent through their edits, so a merged change is trusted;
//! [`calibrate`] schedules and scores calibration rounds against the owner's sealed notes (plan 15).
//! [`steward`] is Synapse's own harness (Stage L, L1.4): what its agent reads before acting, the
//! tighten-only policy chain, and the gate every proposal it makes passes before a person sees it.
//! [`catalog`] lists every harness from the library, the workspace and every source, with what
//! each controls, gates and relies on (Stage L, L4.1). [`graph`] derives a harness's diagram: nodes,
//! typed ports and edges, and a layout drawn from the files, never by hand (Stage L, L4.2).
//! [`author`] makes, edits and retires a harness through a form or the chat, with the compiler
//! finding its supply gaps and the intent gate holding every edit (Stage L, L4.6).
pub mod accept;
pub mod author;
pub mod brief;
pub mod calibrate;
pub mod catalog;
pub mod changes;
pub mod checks;
pub mod compile;
pub mod gate;
pub mod gather;
pub mod graph;
pub mod intent;
pub mod library;
pub mod lint;
pub mod model;
pub mod propose;
pub mod replay;
pub mod research;
pub mod resolve;
pub mod review;
pub mod steward;
pub mod surface;

pub use brief::{Brief, Plan, plan};
pub use compile::{SupplyPlan, compile};
pub use model::{Amendment, Check, Criterion, Harness, Level, Role, Selector, Verdict};
pub use resolve::{Binding, Resolution, State, Workspace, resolve};
