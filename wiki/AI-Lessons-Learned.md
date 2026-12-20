# AI Lessons Learned — Egg, exactly — Rust

## A deterministic clock is more useful than a fast tick loop

The agent's [build PR](https://github.com/sumoward/egg-timer-rust/pull/1) separates pure deadline arithmetic from terminal input. Tests advance elapsed `Duration` directly to check delayed time updates, partial seconds across pause/resume, and expiry taking priority over invalid controls. That covers phase behavior without reducing real-world preset lengths or waiting minutes in CI.

## Portable terminal code is not cross-platform verification

The CLI uses line-based standard input instead of OS-specific raw-key handling. That keeps dependencies at zero, but it changes the interaction: commands need Enter, and redirected streams run without interactive controls. A computed alarm does not prove an audible bell.

The final Ubuntu job passed format, Clippy with warnings denied, and all tests. Devin Review reported no findings. The recorded checks did not establish a full real-time terminal cook and bath, native Windows/macOS behavior, or audible playback.
