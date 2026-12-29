//! When nightly upkeep runs on this device: once a night at the person's time, caught up after the
//! computer was off or asleep.
//!
//! - **What runs isn't decided here.** The workspace keeps the list of steps and the tool that runs
//!   them; this only says when to start that tool.
//! - **A missed night runs once**, not once for each night missed.
//! - **After a wake it waits [`SETTLE`]**, so the network and sign-ins are back. The workspace's
//!   fallback timer may fire on the same wake, so this stays short.
//! - **A run that didn't finish is tried again** after [`RETRY`], up to [`TRIES`] times a night.

use chrono::{DateTime, Duration, FixedOffset, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::findings::next_daily;

/// How long after a start or a wake the first run may begin.
pub const SETTLE: Duration = Duration::minutes(3);
/// How long after a run that didn't finish the next try waits.
pub const RETRY: Duration = Duration::hours(1);
/// The most tries for one night.
pub const TRIES: u32 = 3;
/// Two looks further apart than this mean the computer slept between them.
const SLEPT: Duration = Duration::minutes(5);

/// What the service remembers between looks, and across restarts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// When the person turned nightly upkeep on here. Nights before it aren't owed.
    pub since: DateTime<FixedOffset>,
    /// When the last run that finished was started.
    #[serde(default)]
    pub finished: Option<DateTime<FixedOffset>>,
    /// When the last run was started, finished or not.
    #[serde(default)]
    pub tried: Option<DateTime<FixedOffset>>,
    /// The tries since the last night fell due.
    #[serde(default)]
    pub tries: u32,
}

impl State {
    pub fn new(since: DateTime<FixedOffset>) -> State {
        State {
            since,
            finished: None,
            tried: None,
            tries: 0,
        }
    }

    /// The night owed at `now`, if one fell due since upkeep was turned on and none finished since.
    fn owed(&self, now: DateTime<FixedOffset>, at: NaiveTime) -> Option<DateTime<FixedOffset>> {
        // The latest boundary at or before now: the next one after a day ago.
        let night = next_daily(now - Duration::days(1), at);
        (night <= now && night > self.since && self.finished.is_none_or(|f| f < night))
            .then_some(night)
    }

    /// Whether to start a run now. `awake_since` is [`Awake`]'s answer.
    pub fn due(
        &self,
        now: DateTime<FixedOffset>,
        at: NaiveTime,
        awake_since: DateTime<FixedOffset>,
    ) -> bool {
        let Some(night) = self.owed(now, at) else {
            return false;
        };
        if now - awake_since < SETTLE {
            return false;
        }
        match self.tried {
            Some(t) if t >= night => self.tries < TRIES && now - t >= RETRY,
            _ => true,
        }
    }

    /// Notes a run starting at `now`, before it starts: a crash during it still counts as a try.
    pub fn start(&mut self, now: DateTime<FixedOffset>, at: NaiveTime) {
        let again = self
            .owed(now, at)
            .is_some_and(|night| self.tried.is_some_and(|t| t >= night));
        self.tries = if again { self.tries + 1 } else { 1 };
        self.tried = Some(now);
    }

    /// Notes that the run started last stood down, because another was under way: it isn't a try
    /// used up, so the next look after [`RETRY`] starts one again.
    pub fn stood_down(&mut self) {
        self.tries = self.tries.saturating_sub(1);
    }

    /// Notes that the run started last has finished.
    pub fn finish(&mut self) {
        self.finished = self.tried;
    }
}

/// Since when the computer has been awake, as far as regular looks can tell.
#[derive(Debug, Clone, Copy)]
pub struct Awake {
    since: DateTime<FixedOffset>,
    last: DateTime<FixedOffset>,
}

impl Awake {
    pub fn new(now: DateTime<FixedOffset>) -> Awake {
        Awake {
            since: now,
            last: now,
        }
    }

    /// Notes a look at `now` and answers since when the computer has been awake. A gap, or a clock
    /// set back, starts it over.
    pub fn look(&mut self, now: DateTime<FixedOffset>) -> DateTime<FixedOffset> {
        let gap = now - self.last;
        if gap > SLEPT || gap < Duration::zero() {
            self.since = now;
        }
        self.last = now;
        self.since
    }

    /// Notes that the time since the last look went into work, not sleep.
    pub fn stayed_up(&mut self, now: DateTime<FixedOffset>) {
        self.last = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339(&format!("2026-12-{s}:00-08:00")).unwrap()
    }

    fn at() -> NaiveTime {
        NaiveTime::from_hms_opt(3, 30, 0).unwrap()
    }

    #[test]
    fn it_runs_once_a_night() {
        let mut s = State::new(t("28T15:00"));
        let up = t("28T09:00");
        assert!(!s.due(t("28T15:01"), at(), up), "last night isn't owed");
        assert!(!s.due(t("29T03:29"), at(), up));
        assert!(s.due(t("29T03:30"), at(), up));
        s.start(t("29T03:30"), at());
        s.finish();
        assert!(!s.due(t("29T03:31"), at(), up));
        assert!(!s.due(t("30T03:29"), at(), up));
        assert!(s.due(t("30T03:30"), at(), up));
    }

    #[test]
    fn missed_nights_run_once_after_the_wake_settles() {
        let mut s = State::new(t("20T15:00"));
        s.start(t("21T03:30"), at());
        s.finish();
        let woke = t("28T10:00");
        assert!(!s.due(t("28T10:02"), at(), woke), "the network may be away");
        assert!(s.due(t("28T10:03"), at(), woke));
        s.start(t("28T10:03"), at());
        s.finish();
        assert!(!s.due(t("28T10:10"), at(), woke));
    }

    #[test]
    fn an_unfinished_run_is_tried_again_and_then_left_for_the_next_night() {
        let mut s = State::new(t("28T15:00"));
        let up = t("28T09:00");
        for (n, when) in ["29T03:30", "29T04:30", "29T05:30"].into_iter().enumerate() {
            assert!(s.due(t(when), at(), up), "{when}");
            s.start(t(when), at());
            assert_eq!(s.tries, n as u32 + 1);
            assert!(!s.due(t(when) + Duration::minutes(59), at(), up));
        }
        assert!(!s.due(t("29T12:00"), at(), up), "three tries are enough");
        assert!(s.due(t("30T03:30"), at(), up));
        s.start(t("30T03:30"), at());
        assert_eq!(s.tries, 1);
    }

    #[test]
    fn standing_down_uses_up_no_try() {
        let mut s = State::new(t("28T15:00"));
        let up = t("28T09:00");
        for h in 4..10 {
            let now = t(&format!("29T{h:02}:30"));
            assert!(s.due(now, at(), up), "{now}");
            s.start(now, at());
            s.stood_down();
            assert!(!s.due(now + Duration::minutes(1), at(), up));
        }
    }

    #[test]
    fn a_run_past_the_next_night_does_not_count_for_it() {
        let mut s = State::new(t("28T15:00"));
        s.start(t("30T03:20"), at());
        s.finish();
        assert!(s.due(t("30T03:31"), at(), t("30T03:00")));
    }

    #[test]
    fn a_gap_between_looks_is_a_sleep() {
        let mut a = Awake::new(t("28T10:00"));
        assert_eq!(a.look(t("28T10:01")), t("28T10:00"));
        assert_eq!(a.look(t("28T18:00")), t("28T18:00"));
        assert_eq!(a.look(t("28T18:01")), t("28T18:00"));
        assert_eq!(
            a.look(t("28T17:00")),
            t("28T17:00"),
            "the clock was set back"
        );
    }

    #[test]
    fn the_state_survives_a_restart() {
        let mut s = State::new(t("28T15:00"));
        s.start(t("29T03:30"), at());
        let back: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }
}
