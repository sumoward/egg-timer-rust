use std::fmt;
use std::str::FromStr;
use std::time::Duration;

/// Length of the separately started ice bath, in seconds.
pub const ICE_BATH_SECONDS: u64 = 120;

/// Length of the separately started ice bath.
pub const ICE_BATH_DURATION: Duration = Duration::from_secs(ICE_BATH_SECONDS);

/// Cooking presets for large, fridge-cold eggs lowered into boiling water.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Preset {
    /// Six minutes for a runny yolk.
    Soft,
    /// Eight minutes for a jammy centre.
    Medium,
    /// Eleven minutes for a firm yolk.
    Hard,
}

impl Preset {
    /// All cooking presets, in order of increasing doneness.
    pub const ALL: [Self; 3] = [Self::Soft, Self::Medium, Self::Hard];

    /// The cooking duration.
    pub const fn duration(self) -> Duration {
        Duration::from_secs(match self {
            Self::Soft => 360,
            Self::Medium => 480,
            Self::Hard => 660,
        })
    }

    /// The lowercase name used on the command line.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Soft => "soft",
            Self::Medium => "medium",
            Self::Hard => "hard",
        }
    }
}

impl fmt::Display for Preset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Preset {
    type Err = TimerError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|preset| preset.as_str() == value)
            .ok_or(TimerError::UnknownPreset)
    }
}

/// Errors from selecting a preset or changing the timer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimerError {
    /// The preset name was not soft, medium, or hard.
    UnknownPreset,
    /// The requested action is unavailable in the current state.
    InvalidTransition,
    /// The phase deadline cannot be represented by a duration.
    DeadlineOverflow,
}

impl fmt::Display for TimerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownPreset => "expected a preset: soft, medium, or hard",
            Self::InvalidTransition => "action is not available in the current timer state",
            Self::DeadlineOverflow => "timer deadline exceeds the duration range",
        })
    }
}

impl std::error::Error for TimerError {}

/// Current phase and activity of an egg timer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimerStatus {
    /// No phase has started.
    Idle,
    /// The cooking countdown is running.
    Cooking,
    /// The cooking countdown is paused.
    CookPaused,
    /// Cooking is complete; the ice bath can now be started.
    CookDone,
    /// The ice bath countdown is running.
    Cooling,
    /// The ice bath countdown is paused.
    CoolPaused,
    /// The ice bath is complete.
    CoolDone,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Cook,
    Cool,
}

#[derive(Clone, Copy, Debug, Default)]
enum State {
    #[default]
    Idle,
    Running(Phase, Duration),
    Paused(Phase, Duration),
    Done(Phase, bool),
}

/// One cooking countdown and an optional, separately started ice bath.
#[derive(Clone, Debug, Default)]
pub struct EggTimer {
    state: State,
}

impl EggTimer {
    /// Creates an idle timer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reports the state as last updated. Call [Self::tick] to reconcile a deadline first.
    pub fn status(&self) -> TimerStatus {
        match self.state {
            State::Idle => TimerStatus::Idle,
            State::Running(Phase::Cook, _) => TimerStatus::Cooking,
            State::Paused(Phase::Cook, _) => TimerStatus::CookPaused,
            State::Done(Phase::Cook, _) => TimerStatus::CookDone,
            State::Running(Phase::Cool, _) => TimerStatus::Cooling,
            State::Paused(Phase::Cool, _) => TimerStatus::CoolPaused,
            State::Done(Phase::Cool, _) => TimerStatus::CoolDone,
        }
    }

    /// Returns whether a completed countdown has an unacknowledged alert.
    pub fn is_alerting(&self) -> bool {
        matches!(self.state, State::Done(_, true))
    }

    /// Starts cooking from idle. Reset before using the timer for a new batch.
    ///
    /// Returns an error if the timer is not idle or the deadline overflows.
    pub fn start(&mut self, preset: Preset, now: Duration) -> Result<(), TimerError> {
        if !matches!(self.state, State::Idle) {
            return Err(TimerError::InvalidTransition);
        }
        self.run(Phase::Cook, preset.duration(), now)
    }

    /// Calculates the time remaining at the supplied time without changing the state.
    ///
    /// Time saturates at zero once the deadline is reached. Idle and completed
    /// timers return zero.
    pub fn remaining(&self, now: Duration) -> Duration {
        match self.state {
            State::Running(_, end) => end.saturating_sub(now),
            State::Paused(_, remaining) => remaining,
            State::Idle | State::Done(_, _) => Duration::ZERO,
        }
    }

    /// Reconciles the timer with the supplied time and returns its updated status.
    ///
    /// When a running phase reaches its deadline, its completion alert becomes active.
    pub fn tick(&mut self, now: Duration) -> TimerStatus {
        if let State::Running(phase, end) = self.state {
            if now >= end {
                self.state = State::Done(phase, true);
            }
        }
        self.status()
    }

    /// Freezes the running phase at its remaining time.
    ///
    /// Returns an error if there is no running phase or its deadline has passed.
    pub fn pause(&mut self, now: Duration) -> Result<(), TimerError> {
        self.tick(now);
        if let State::Running(phase, _) = self.state {
            self.state = State::Paused(phase, self.remaining(now));
            Ok(())
        } else {
            Err(TimerError::InvalidTransition)
        }
    }

    /// Resumes a paused phase using a new deadline.
    ///
    /// Returns an error if there is no paused phase or the deadline overflows.
    pub fn resume(&mut self, now: Duration) -> Result<(), TimerError> {
        if let State::Paused(phase, remaining) = self.state {
            self.run(phase, remaining, now)
        } else {
            Err(TimerError::InvalidTransition)
        }
    }

    /// Starts a full two-minute ice bath after cooking completes, clearing any cooking alert.
    ///
    /// Reconciles the cooking deadline first. Returns an error unless the resulting
    /// status is [TimerStatus::CookDone], or if the new deadline overflows.
    pub fn start_ice_bath(&mut self, now: Duration) -> Result<(), TimerError> {
        if self.tick(now) != TimerStatus::CookDone {
            return Err(TimerError::InvalidTransition);
        }
        self.run(Phase::Cool, ICE_BATH_DURATION, now)
    }

    /// Clears a completion alert and reports whether one was active.
    pub fn acknowledge(&mut self) -> bool {
        if let State::Done(_, alerting) = &mut self.state {
            std::mem::take(alerting)
        } else {
            false
        }
    }

    /// Clears the countdown and any completion alert, returning to idle.
    pub fn reset(&mut self) {
        self.state = State::Idle;
    }

    fn run(&mut self, phase: Phase, duration: Duration, now: Duration) -> Result<(), TimerError> {
        let end = now
            .checked_add(duration)
            .ok_or(TimerError::DeadlineOverflow)?;
        self.state = State::Running(phase, end);
        Ok(())
    }
}

/// Formats a duration as MM:SS, rounding any partial second up.
pub fn format_mm_ss(duration: Duration) -> String {
    let seconds = u128::from(duration.as_secs()) + u128::from(duration.subsec_nanos() != 0);
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn timings_and_preset_names() {
        assert_eq!(
            Preset::ALL.map(Preset::duration),
            [secs(360), secs(480), secs(660)]
        );
        assert_eq!(Preset::ALL.map(Preset::as_str), ["soft", "medium", "hard"]);
        assert_eq!("medium".parse(), Ok(Preset::Medium));
        assert_eq!("raw".parse::<Preset>(), Err(TimerError::UnknownPreset));
        assert_eq!(ICE_BATH_SECONDS, 120);
        assert_eq!(ICE_BATH_DURATION, secs(120));
    }

    #[test]
    fn deadline_is_independent_of_tick_frequency() {
        let mut timer = EggTimer::new();
        assert_eq!(timer.remaining(secs(99)), Duration::ZERO);
        timer.start(Preset::Soft, secs(100)).unwrap();
        assert_eq!(timer.remaining(secs(100)), secs(360));
        assert_eq!(timer.tick(secs(400)), TimerStatus::Cooking);
        assert_eq!(timer.remaining(secs(459)), secs(1));
        assert_eq!(timer.remaining(secs(460)), Duration::ZERO);
        assert_eq!(timer.tick(secs(700)), TimerStatus::CookDone);
        assert!(timer.is_alerting());
        assert!(timer.acknowledge());
        assert_eq!(timer.tick(secs(701)), TimerStatus::CookDone);
        assert!(!timer.is_alerting());
    }

    #[test]
    fn format_rounds_up_until_zero() {
        assert_eq!(format_mm_ss(Duration::ZERO), "00:00");
        assert_eq!(format_mm_ss(Duration::from_nanos(1)), "00:01");
        assert_eq!(format_mm_ss(Duration::from_millis(59_001)), "01:00");
        assert_eq!(format_mm_ss(secs(661)), "11:01");
    }

    #[test]
    fn pause_and_resume_keep_the_fractional_remainder() {
        let mut timer = EggTimer::new();
        timer.start(Preset::Medium, secs(10)).unwrap();
        timer.pause(Duration::from_millis(20_250)).unwrap();
        assert_eq!(timer.status(), TimerStatus::CookPaused);
        assert_eq!(timer.remaining(secs(900)), Duration::from_millis(469_750));
        timer.resume(secs(1000)).unwrap();
        assert_eq!(timer.tick(secs(1469)), TimerStatus::Cooking);
        assert_eq!(timer.remaining(secs(1469)), Duration::from_millis(750));
        assert_eq!(timer.tick(secs(1470)), TimerStatus::CookDone);
    }

    #[test]
    fn ice_bath_gets_its_own_deadline_and_alert() {
        let mut timer = EggTimer::new();
        timer.start(Preset::Hard, secs(0)).unwrap();
        assert_eq!(timer.tick(secs(660)), TimerStatus::CookDone);
        assert!(timer.is_alerting());
        timer.start_ice_bath(secs(700)).unwrap();
        assert_eq!(timer.status(), TimerStatus::Cooling);
        assert!(!timer.is_alerting());
        assert_eq!(timer.remaining(secs(700)), secs(120));
        timer.pause(secs(720)).unwrap();
        assert_eq!(timer.status(), TimerStatus::CoolPaused);
        timer.resume(secs(800)).unwrap();
        assert_eq!(timer.tick(secs(899)), TimerStatus::Cooling);
        assert_eq!(timer.tick(secs(900)), TimerStatus::CoolDone);
        assert!(timer.is_alerting());
        assert!(timer.acknowledge());
        assert!(!timer.acknowledge());
        assert_eq!(timer.status(), TimerStatus::CoolDone);
    }

    #[test]
    fn rejects_invalid_transitions_without_restarting_or_freezing_at_zero() {
        let mut timer = EggTimer::new();
        let invalid = Err(TimerError::InvalidTransition);
        assert_eq!(timer.pause(secs(0)), invalid);
        assert_eq!(timer.resume(secs(0)), invalid);
        assert_eq!(timer.start_ice_bath(secs(0)), invalid);
        assert!(!timer.acknowledge());
        assert_eq!(
            timer.start(Preset::Soft, Duration::MAX),
            Err(TimerError::DeadlineOverflow)
        );
        assert_eq!(timer.status(), TimerStatus::Idle);
        timer.start(Preset::Soft, secs(0)).unwrap();
        assert_eq!(timer.start(Preset::Hard, secs(1)), invalid);
        assert_eq!(timer.start_ice_bath(secs(359)), invalid);
        assert_eq!(timer.pause(secs(360)), invalid);
        assert_eq!(timer.status(), TimerStatus::CookDone);
        assert!(timer.acknowledge());
        timer.start_ice_bath(secs(360)).unwrap();
        assert_eq!(timer.start_ice_bath(secs(480)), invalid);
        assert_eq!(timer.status(), TimerStatus::CoolDone);
    }

    #[test]
    fn reset_clears_completed_state_and_allows_a_new_batch() {
        let mut timer = EggTimer::new();
        timer.start(Preset::Soft, secs(0)).unwrap();
        timer.tick(secs(360));
        timer.reset();
        assert_eq!(timer.status(), TimerStatus::Idle);
        assert_eq!(timer.remaining(secs(360)), Duration::ZERO);
        assert!(!timer.is_alerting());
        timer.start(Preset::Hard, secs(360)).unwrap();
        assert_eq!(timer.remaining(secs(360)), secs(660));
    }
}
