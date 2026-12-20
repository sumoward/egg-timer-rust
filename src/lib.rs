//! End-time-based egg timers for large, fridge-cold eggs lowered into boiling water.
//!
//! Pass elapsed times from the same monotonic clock to an [EggTimer].
//! The timer never reads a clock, sleeps, or performs I/O.

pub mod cli;
mod timer;

pub use timer::{
    format_mm_ss, EggTimer, Preset, TimerError, TimerStatus, ICE_BATH_DURATION, ICE_BATH_SECONDS,
};
