//! What Synapse keeps in this package once coordination is removed (D298, Stage L item L8.1): the
//! work list, asks and their copies, the order of the two, project homes, who has seen a notice, and
//! the record of check runs that Harnesses shows.
//!
//! **Nothing here uses anything outside it.** Sessions, claims, leases, handoffs, pairing, the relay
//! and the phone are the rest of the package, and may use this. A test holds the line, so that
//! part can be deleted, or this one moved to a package of its own, without untangling them first.
//!
//! Two things here still lean on a session being registered, by what they're given and not by code,
//! and need an answer when sessions go: a gate is logged only for a known session
//! ([`events::record_gate_in`]), and an ask moves up when a running session would reach what it
//! blocks ([`order::Live`]).

pub mod asks;
pub mod copies;
pub mod events;
pub(crate) mod git;
pub mod globs;
pub mod home;
pub mod ledger;
pub mod order;
pub mod seen;
pub mod state;
pub mod work;

#[cfg(test)]
pub(crate) mod tests;
