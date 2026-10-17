//! Unlock and lock (Stage 2 item 14, D93, D97; threat T8).
//!
//! - **The device data key** is an `age` X25519 identity (D73) held by the system: a keychain item
//!   that requires the current Touch ID set on the Mac, a Windows Hello passkey with PRF on
//!   Windows (D72). Those providers need the app to be signed, so they're tied in once signing is
//!   sorted out. Until a provider is there, the lock is unavailable and nothing pretends to be
//!   protected.
//! - **Locked** means the service holds no key. Saved proposals stay sealed (D97), and the API
//!   refuses everything that shows or changes workspace content. Events go out without their
//!   details. Background work goes on: indexing, checks, and notifications without details.
//! - **It locks** on request, after the idle timeout (15 minutes by default; 1 minute to 8 hours),
//!   and, once the system's signals are tied in, when the screen locks or the computer sleeps.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The shortest and longest idle timeouts Settings allows.
pub const IDLE_RANGE: (Duration, Duration) =
    (Duration::from_secs(60), Duration::from_secs(8 * 3600));
/// The default idle timeout.
pub const IDLE_DEFAULT: Duration = Duration::from_secs(15 * 60);

/// Where the device data key lives, and the check that releases it.
pub trait KeyProvider: Send {
    /// What Settings calls it: "Touch ID", "Windows Hello".
    fn name(&self) -> &str;
    /// The key's public half (`age1…`): enough to seal, never to open.
    fn recipient(&self) -> Result<String, String>;
    /// The key, after the system's own check. `reason` is shown in the system's prompt.
    fn unlock(&self, reason: &str) -> Result<age::x25519::Identity, String>;
}

/// A key held in memory with no check at all. **For tests only:** it protects nothing.
pub struct UncheckedKey(pub age::x25519::Identity);

impl KeyProvider for UncheckedKey {
    fn name(&self) -> &str {
        "unchecked (tests only)"
    }

    fn recipient(&self) -> Result<String, String> {
        Ok(self.0.to_public().to_string())
    }

    fn unlock(&self, _reason: &str) -> Result<age::x25519::Identity, String> {
        Ok(self.0.clone())
    }
}

/// The lock's state.
pub struct Lock {
    provider: Option<Box<dyn KeyProvider>>,
    key: Option<age::x25519::Identity>,
    idle: Duration,
    last: Instant,
}

impl Lock {
    /// Locked from the start when there's a provider; unavailable without one.
    pub fn new(provider: Option<Box<dyn KeyProvider>>, idle: Duration, now: Instant) -> Lock {
        Lock {
            provider,
            key: None,
            idle: idle.clamp(IDLE_RANGE.0, IDLE_RANGE.1),
            last: now,
        }
    }

    /// No provider: nothing to unlock with, so nothing is locked.
    pub fn unavailable() -> Lock {
        Lock::new(None, IDLE_DEFAULT, Instant::now())
    }

    pub fn available(&self) -> bool {
        self.provider.is_some()
    }

    pub fn locked(&self) -> bool {
        self.provider.is_some() && self.key.is_none()
    }

    /// The key, while unlocked.
    pub fn key(&self) -> Option<&age::x25519::Identity> {
        self.key.as_ref()
    }

    /// The key's public half, for sealing.
    pub fn recipient(&self) -> Option<String> {
        self.provider.as_ref().and_then(|p| p.recipient().ok())
    }

    /// Locks now. True when it was unlocked.
    pub fn lock(&mut self) -> bool {
        self.key.take().is_some()
    }

    /// Asks the provider for the key: Touch ID, Hello or the device password.
    pub fn unlock(&mut self, now: Instant) -> Result<(), String> {
        let provider = self
            .provider
            .as_ref()
            .ok_or("there's nothing to unlock with yet")?;
        self.key = Some(provider.unlock("unlock your workspace")?);
        self.last = now;
        Ok(())
    }

    /// Something the person did: the idle timer starts again.
    pub fn activity(&mut self, now: Instant) {
        self.last = now;
    }

    /// Locks after the idle timeout. True when it locks now.
    pub fn tick(&mut self, now: Instant) -> bool {
        self.key.is_some() && now.duration_since(self.last) >= self.idle && self.lock()
    }

    pub fn set_idle(&mut self, idle: Duration) {
        self.idle = idle.clamp(IDLE_RANGE.0, IDLE_RANGE.1);
    }

    /// The state the API reports.
    pub fn state(&self) -> Value {
        json!({
            "available": self.available(),
            "locked": self.locked(),
            "method": self.provider.as_ref().map(|p| p.name().to_owned()),
            "idle_s": self.idle.as_secs(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_unlocks_and_times_out() {
        let t0 = Instant::now();
        let mut lock = Lock::new(
            Some(Box::new(UncheckedKey(age::x25519::Identity::generate()))),
            Duration::from_secs(1),
            t0,
        );
        assert!(lock.locked(), "locked from the start");
        assert_eq!(
            lock.state()["idle_s"],
            60,
            "clamped to the shortest timeout"
        );
        lock.unlock(t0).unwrap();
        assert!(!lock.locked() && lock.key().is_some());
        assert!(!lock.tick(t0 + Duration::from_secs(59)));
        lock.activity(t0 + Duration::from_secs(59));
        assert!(
            !lock.tick(t0 + Duration::from_secs(100)),
            "activity started the timer again"
        );
        assert!(
            lock.tick(t0 + Duration::from_secs(120)),
            "idle for a minute"
        );
        assert!(lock.locked() && lock.key().is_none());
        assert!(!lock.lock(), "already locked");

        let mut none = Lock::unavailable();
        assert!(
            !none.locked(),
            "nothing to unlock with, so nothing is locked"
        );
        assert!(none.unlock(t0).is_err());
    }
}
