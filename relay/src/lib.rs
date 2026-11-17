//! The Synapse relay (Stage L item L5.10; plan 18 §6.5; D256, D257; security review LS12, LS19).
//!
//! It stores and forwards sealed frames between a person's devices, sends Web Push to their phone,
//! and holds sealed git bundles so two devices that are never online together still sync. It comes
//! hosted by Synapse (D256) or as one small binary on the person's own server (D258, L5.11).
//!
//! It never sees content. Every frame and bundle is sealed on a device for one other device
//! ([`sy_hub::seal`]) before it arrives, and the relay refuses anything that isn't. It sees which
//! devices talk, when and how much, and says so ([`proto::About`]).
//!
//! - [`server`]: the relay itself, [`server::Relay`].
//! - [`client`]: a device's side, [`client::Client`], which fills the hub's
//!   [`sy_hub::links::Mailbox`] seam.
//! - [`proto`]: the wire protocol both share. Written up in `docs/model/relay.md`.
//! - [`push`]: Web Push (VAPID and RFC 8291 encryption).
//! - [`link`]: the desktop's side of linking a relay (L5.11, D270): finding a home relay, the
//!   background sign-in with the device key, and the saved choice of hosted or home relay.
//! - [`recover`]: the recovery kit on the relay (L5.15, X15f): its fleet key as a member, backups
//!   sealed for it, and a restore from the kit alone.
//! - [`signin`]: the fallback sign-in page's side (L5.16, D260, LS16): single sign-on through
//!   OpenID Connect with PKCE, sign-in requests for the desktops, the kit check, and the attempt
//!   limit.
//! - [`updates`]: the update helper for server apps on a home relay (L5.12, D258, LS18).

pub mod client;
mod db;
pub mod link;
pub mod proto;
pub mod push;
pub mod recover;
pub mod server;
pub mod signin;
pub mod updates;
