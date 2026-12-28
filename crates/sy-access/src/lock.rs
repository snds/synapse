//! The lock on Synapse's access (D289): whether sign-ins are handed out while you're away from the
//! computer. Being logged in is the check (D288), so this only follows the computer's own lock.
//!
//! - **One setting** ([`When`]), kept in `lock.json` in the access folder: lock when the computer
//!   sleeps (the default), when the screen locks, or never. Only the app and the admin CLI change
//!   it; an agent's helper can't.
//! - **Locked** means no token is released, no gateway call goes out and no SSH signature is made.
//!   The sign-ins stay where they are.
//! - **It opens by itself** when you unlock the computer. There is no prompt of its own, so it is
//!   as strong as the computer's lock and no stronger.
//! - **Read, not remembered:** each request looks at the screen's lock at that moment, so a missed
//!   signal can't leave it open. Sleep is seen by comparing two clocks, one of which stops while
//!   the computer sleeps, against when the screen was last seen unlocked ([`Lock::watch`]).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// When access locks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum When {
    /// The computer slept, and hasn't been unlocked since.
    #[default]
    Sleep,
    /// The screen is locked.
    Screen,
    Never,
}

/// What the computer says about itself.
pub trait Computer: Send + Sync {
    /// Whether this platform can say. When not, nothing ever locks and the app hides the setting.
    fn supported(&self) -> bool;
    /// Whether the screen is locked, or another user's session is on it.
    fn screen_locked(&self) -> bool;
    /// How long the computer has slept in all since it started.
    fn slept(&self) -> Duration;
}

/// Two clocks read one after the other differ a little; a sleep is longer than this.
const JITTER: Duration = Duration::from_secs(1);
/// How often [`Lock::watch`] looks for an unlocked screen.
const EVERY: Duration = Duration::from_secs(10);

const FILE: &str = "lock.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    when: When,
}

pub struct Lock {
    file: PathBuf,
    computer: Box<dyn Computer>,
    /// [`Computer::slept`] when the screen was last seen unlocked.
    seen: Mutex<Duration>,
}

impl Lock {
    pub fn new(data: &Path, computer: Box<dyn Computer>) -> Self {
        let seen = Mutex::new(computer.slept());
        Self {
            file: data.join(FILE),
            computer,
            seen,
        }
    }

    pub fn supported(&self) -> bool {
        self.computer.supported()
    }

    /// The setting. With no file, or one that doesn't read, it is the default, never "never".
    pub fn when(&self) -> When {
        std::fs::read(&self.file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Kept>(&b).ok())
            .map_or_else(When::default, |k| k.when)
    }

    pub fn set(&self, when: When) -> Result<(), String> {
        let b = serde_json::to_vec_pretty(&Kept { when }).map_err(|e| e.to_string())?;
        crate::vault::write_private(&self.file, &b)
    }

    /// Whether access is locked right now.
    pub fn locked(&self) -> bool {
        if !self.supported() {
            return false;
        }
        let screen = self.computer.screen_locked();
        let slept = self.computer.slept();
        let Ok(mut seen) = self.seen.lock() else {
            return screen;
        };
        if !screen {
            *seen = slept;
            return false;
        }
        match self.when() {
            When::Never => false,
            When::Screen => true,
            When::Sleep => slept.saturating_sub(*seen) > JITTER,
        }
    }

    /// Looks every few seconds for as long as the process runs, so a sleep you have since come
    /// back from isn't counted the next time the screen locks.
    pub fn watch(self: &Arc<Self>) {
        if !self.supported() {
            return;
        }
        let lock = self.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(EVERY);
                let _ = lock.locked();
            }
        });
    }
}

/// Why nothing is released while access is locked, and what to do.
pub fn refusal() -> (String, String) {
    (
        "access is locked until you unlock this computer".into(),
        "unlock the computer; Settings, Device and security says when access locks".into(),
    )
}

/// This computer.
pub struct This;

#[cfg(target_os = "macos")]
impl Computer for This {
    fn supported(&self) -> bool {
        true
    }
    fn screen_locked(&self) -> bool {
        sy_os::mac::screen_locked()
    }
    fn slept(&self) -> Duration {
        use nix::time::{ClockId, clock_gettime};
        // On the Mac, the monotonic clock goes on through sleep and the uptime clock stops.
        let read = |id| clock_gettime(ClockId::from_raw(id)).map(Duration::from);
        match (
            read(nix::libc::CLOCK_MONOTONIC_RAW),
            read(nix::libc::CLOCK_UPTIME_RAW),
        ) {
            (Ok(all), Ok(awake)) => all.saturating_sub(awake),
            _ => Duration::ZERO,
        }
    }
}

/// Elsewhere there is nothing to read yet: Linux isn't shipped, and the access process comes to
/// Windows with item 17.
#[cfg(not(target_os = "macos"))]
impl Computer for This {
    fn supported(&self) -> bool {
        false
    }
    fn screen_locked(&self) -> bool {
        false
    }
    fn slept(&self) -> Duration {
        Duration::ZERO
    }
}
