//! The one crate allowed `unsafe` code (D92): calls into the operating system that have no safe
//! API. Each `unsafe` block holds one operation and says why it's sound (`SAFETY:`), and the
//! security review reads every one. Every other crate forbids `unsafe`.
//!
//! - [`pipe`] (Windows): the local API's named pipe (D96). Only the current user may open it,
//!   remote clients are refused, and each client process is checked.

#[cfg(windows)]
pub mod pipe;
