//! Plain-words recovery when the service stops (tray design G7). The app already starts the
//! service when a call finds it down, and its event relay reconnects within seconds, so a single
//! crash heals by itself. What a person needs to know is when it doesn't: the service couldn't be
//! started, or it keeps stopping. Then the tray and the window say so in plain words with one
//! action: Restart, or Repair after a second stop within the hour. No health checks run in the
//! background; this only counts what the relay already sees.

use std::sync::Mutex;

use serde::Serialize;

/// Stops within this window count toward "keeps stopping".
pub const WINDOW_MS: i64 = 60 * 60 * 1000;

/// What the tray and the window show about the service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum ServiceState {
    /// Running, or not known to have stopped.
    Running,
    /// It couldn't be started. `at` is when it was last seen running (ms since 1970), if ever.
    Stopped { at: Option<i64> },
    /// It stopped twice or more within the hour: Repair, not Restart.
    KeepsStopping { at: i64 },
}

/// What the relay has seen.
#[derive(Debug, Default)]
pub struct Health {
    /// When the connection dropped, newest last (ms since 1970).
    drops: Vec<i64>,
    /// When the service was last reached.
    last_up: Option<i64>,
    /// The last start failed.
    down: bool,
}

impl Health {
    /// The relay reached the service.
    pub fn up(&mut self, now: i64) {
        self.last_up = Some(now);
        self.down = false;
    }

    /// The relay's connection ended: the service stopped (or restarted itself).
    pub fn dropped(&mut self, now: i64) {
        self.drops.retain(|t| now - t < WINDOW_MS);
        self.drops.push(now);
    }

    /// Starting the service failed.
    pub fn failed(&mut self) {
        self.down = true;
    }

    /// A repair starts the count again.
    pub fn repaired(&mut self) {
        self.drops.clear();
        self.down = false;
    }

    /// What to show now.
    pub fn state(&self, now: i64) -> ServiceState {
        let recent: Vec<i64> = self
            .drops
            .iter()
            .copied()
            .filter(|t| now - t < WINDOW_MS)
            .collect();
        if recent.len() >= 2 {
            return ServiceState::KeepsStopping {
                at: *recent.last().unwrap_or(&now),
            };
        }
        if self.down {
            return ServiceState::Stopped {
                at: recent.last().copied().or(self.last_up),
            };
        }
        ServiceState::Running
    }
}

/// The app's one record.
pub static HEALTH: Mutex<Health> = Mutex::new(Health {
    drops: Vec::new(),
    last_up: None,
    down: false,
});

/// Now, in ms since 1970.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// The state now, from the app's record.
pub fn current() -> ServiceState {
    HEALTH
        .lock()
        .map_or(ServiceState::Running, |h| h.state(now_ms()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60 * 1000;

    #[test]
    fn one_stop_heals_quietly_and_a_failed_start_says_stopped() {
        let mut h = Health::default();
        h.up(0);
        h.dropped(10 * MIN);
        assert_eq!(h.state(10 * MIN), ServiceState::Running);
        h.failed();
        assert_eq!(
            h.state(11 * MIN),
            ServiceState::Stopped { at: Some(10 * MIN) }
        );
        h.up(12 * MIN);
        assert_eq!(h.state(12 * MIN), ServiceState::Running);
    }

    #[test]
    fn a_second_stop_within_the_hour_asks_for_repair_and_repair_resets() {
        let mut h = Health::default();
        h.dropped(0);
        h.dropped(30 * MIN);
        assert_eq!(
            h.state(31 * MIN),
            ServiceState::KeepsStopping { at: 30 * MIN }
        );
        // An hour after the first, it's one stop again.
        assert_eq!(h.state(61 * MIN), ServiceState::Running);
        h.dropped(62 * MIN);
        h.dropped(63 * MIN);
        h.repaired();
        assert_eq!(h.state(64 * MIN), ServiceState::Running);
    }

    #[test]
    fn the_state_reads_as_the_page_expects() {
        let v = serde_json::to_value(ServiceState::KeepsStopping { at: 5 }).unwrap();
        assert_eq!(v, serde_json::json!({"state": "keeps-stopping", "at": 5}));
        let v = serde_json::to_value(ServiceState::Stopped { at: None }).unwrap();
        assert_eq!(v, serde_json::json!({"state": "stopped", "at": null}));
    }
}
