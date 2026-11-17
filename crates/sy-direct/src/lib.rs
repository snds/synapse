//! Directions (Stage L layer 2, plan 18 §5.2): where to send an agent, and what it reads first.
//!
//! - **Summaries** (item L3.3, D235, D250) are [`summaries`]: an L0 line and an L1 overview for
//!   every workspace item and every folder that holds one, kept in one generated file per folder
//!   with the hash of each source, so a stale summary is caught instead of quietly drifting.
//! - **Directions** (item L3.4) are [`directions`]: an item's ordered read path, each step with its
//!   hash and depth, answered one item at a time or written into one small route file per item.
//! - **After a course correction** (item L3.7), [`corrections`] proposes the route files of the
//!   items in the folders it touched, so its directions don't go stale.
//!
//! Reference: `docs/model/summaries.md`, `docs/model/directions.md`.

pub mod corrections;
pub mod directions;
/// The routing suite on directions (item L3.5): X9 in both dialects, the X10 token test and the
/// route files' X8 check. Reference: `docs/model/routing-directions.md`.
pub mod suite;
pub mod summaries;
