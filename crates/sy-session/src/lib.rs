//! `sy-session` grew into `sy-hub` (Stage L item L5.1, plan 18 §9). This crate is only that new
//! name under the old one: everything here is `sy-hub`'s, re-exported, so `sy_session::registry`,
//! `sy_session::score`, `sy_session::check` and the rest still resolve. New code depends on
//! `sy-hub`. Callers move over when they are next changed, and then this crate is archived.

pub use sy_hub::*;
