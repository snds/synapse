//! Directions (Stage L layer 2, plan 18 §5.2): where to send an agent, and what it reads first.
//!
//! - **Summaries** (item L3.3, D235, D250) are [`summaries`]: an L0 line and an L1 overview for
//!   every workspace item and every folder that holds one, kept in one generated file per folder
//!   with the hash of each source, so a stale summary is caught instead of quietly drifting.
//!
//! Reference: `docs/model/summaries.md`.

pub mod summaries;
