//! The one crate allowed `unsafe` code (D92): calls into the operating system that have no safe
//! API. Each `unsafe` block holds one operation and says why it's sound (`SAFETY:`), and the
//! security review reads every one. Every other crate forbids `unsafe`.
//!
//! - [`pipe`] (Windows): the local API's named pipe (D96). Only the current user may open it,
//!   remote clients are refused, and each client process is checked.
//! - [`mac`] (Mac): notifications with the app's identity, the login item, and the signals that
//!   lock the service (Stage 2 item 14).
//! - [`toast`] (Windows) and [`freedesktop`] (Linux): notifications, with no `unsafe`.

#[cfg(target_os = "linux")]
pub mod freedesktop;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(windows)]
pub mod pipe;
#[cfg(windows)]
pub mod toast;
