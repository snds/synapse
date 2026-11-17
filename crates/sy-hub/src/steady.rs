//! This device's steady clock, for timing leases (plan 18 §6.5: "durations, not clock times").
//!
//! A lease lasts a number of seconds from when this hub received it. That time is counted on a
//! clock that only moves forward and keeps counting while the machine sleeps, so a wall clock that
//! is wrong, or is changed, can't stretch or shorten a lease.
//!
//! - **Which clock.** On the Mac and the BSDs, `CLOCK_MONOTONIC` (it counts through sleep there).
//!   On Linux, `CLOCK_BOOTTIME` (its `CLOCK_MONOTONIC` stops during suspend). Both are read
//!   through `rustix`, with no `unsafe`.
//! - **Across processes.** The CLI, the hooks and the service are separate processes, so a reading
//!   is kept as a number in SQLite, not as a `std::time::Instant`. Both clocks above count from
//!   boot and are the same for every process on the machine.
//! - **Across a restart.** A restart sets the clock back to zero. Each reading also keeps an
//!   estimate of when the machine started (wall clock minus steady clock). When that estimate moves
//!   by more than [`SAME_BOOT_MS`], or the steady clock went backwards, the time since an earlier
//!   reading is unknown ([`Tick::since`] gives `None`). The lease then takes the safe side: its
//!   holder treats it as over, and everyone else counts its whole duration again.
//! - **Windows.** There is no safe way to read its steady clock here yet, so it uses the wall
//!   clock, and only a clock that goes backwards is caught. TODO: read `GetTickCount64` through
//!   `sy-os` (the one crate allowed `unsafe`, D92).

use std::time::{SystemTime, UNIX_EPOCH};

/// How far the start-of-boot estimate may move before two readings count as different boots. A
/// wall clock stepped by more than this also counts: the safe side again.
pub const SAME_BOOT_MS: i64 = 5_000;

/// One reading of the steady clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    /// Milliseconds on the steady clock.
    pub mono_ms: u64,
    /// When this boot started, in milliseconds since 1970 by the wall clock: wall minus steady.
    pub boot_ms: i64,
}

impl Tick {
    /// Milliseconds from `earlier` to this reading, or `None` when they aren't on one boot of one
    /// clock and the time between them can't be known.
    pub fn since(self, earlier: Tick) -> Option<u64> {
        if (self.boot_ms - earlier.boot_ms).abs() > SAME_BOOT_MS || self.mono_ms < earlier.mono_ms {
            return None;
        }
        Some(self.mono_ms - earlier.mono_ms)
    }

    /// This reading moved on by `ms`, on the same boot. For tests and for working out ends.
    pub fn plus(self, ms: u64) -> Tick {
        Tick {
            mono_ms: self.mono_ms + ms,
            boot_ms: self.boot_ms,
        }
    }
}

/// The steady clock now.
pub fn now() -> Tick {
    let wall = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let mono = mono_ms(wall);
    Tick {
        mono_ms: mono,
        boot_ms: wall - mono as i64,
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn mono_ms(_wall: i64) -> u64 {
    ms(rustix::time::clock_gettime(rustix::time::ClockId::Boottime))
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "android"))))]
fn mono_ms(_wall: i64) -> u64 {
    ms(rustix::time::clock_gettime(
        rustix::time::ClockId::Monotonic,
    ))
}

#[cfg(unix)]
fn ms(t: rustix::time::Timespec) -> u64 {
    (t.tv_sec.max(0) as u64) * 1000 + (t.tv_nsec.max(0) as u64) / 1_000_000
}

/// TODO (Windows): `GetTickCount64` through `sy-os`. Until then the wall clock, so the boot
/// estimate is always zero and only a clock that goes backwards is caught.
#[cfg(not(unix))]
fn mono_ms(wall: i64) -> u64 {
    wall.max(0) as u64
}
