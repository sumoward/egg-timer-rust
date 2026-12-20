# Topics and Structure

`src/timer.rs` defines `EggTimer`, `Preset`, `TimerStatus`, and the 120-second bath constant. It accepts elapsed `Duration` values for deadline math and rounds partial seconds only when displaying them. `src/lib.rs` re-exports the public API.

`src/cli.rs` parses args, uses an `Instant` reference clock, reads interactive input on a separate thread, and renders alerts and countdowns. `src/main.rs` and `src/bin/egg-timer.rs` expose the same logic under separate names. `tests/cli.rs` exercises the built executables.
