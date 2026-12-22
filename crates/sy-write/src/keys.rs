//! The `age` keys sealed facts use today: X25519 (D73).
//!
//! age 0.13 marks X25519 encryption deprecated in favor of its post-quantum keys. D73 plans that
//! move as its own change, because it re-seals what a person already has. Until then every use goes
//! through here, so the two exceptions below are the only ones, and the move has one place to start.

/// Whom a file is sealed to.
#[allow(deprecated)]
pub type Recipient = age::x25519::Recipient;

/// A fresh key.
#[allow(deprecated)]
pub fn generate() -> age::x25519::Identity {
    age::x25519::Identity::generate()
}
