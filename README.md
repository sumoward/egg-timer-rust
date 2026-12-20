# Egg, exactly. — Rust library and CLI

A zero-dependency Rust library and terminal egg timer in the
[Egg, exactly. collection](https://sumoward.github.io/egg-timer-site/).

## Cooking times

| Doneness | Time | Seconds |
| --- | ---: | ---: |
| Soft | 6:00 | 360 |
| Medium | 8:00 | 480 |
| Hard | 11:00 | 660 |
| Ice bath | 2:00 | 120 |

Lower large, fridge-cold eggs into already-boiling water and keep it at a
gentle boil. When cooking finishes, transfer the eggs to ice water and start
the ice bath timer separately.

## Install and run

Requires [Rust and Cargo](https://rustup.rs/) 1.75 or newer. Install from the
repository; the crate is not published to crates.io.

```text
cargo install --git https://github.com/sumoward/egg-timer-rust
egg-timer presets
egg-timer soft
egg-exactly start medium
egg-timer --plain --no-bell hard
```

These commands work in PowerShell as well as Unix shells. Both `egg-timer` and
`egg-exactly` are installed; if the commands are not found, add Cargo's bin
directory to your PATH (`$HOME/.cargo/bin` on Unix, `$HOME\.cargo\bin` in PowerShell).
To run without installing, clone the repo and use Cargo:

```text
git clone https://github.com/sumoward/egg-timer-rust
cd egg-timer-rust
cargo run -- soft
```

In an interactive terminal:

| Input | Action |
| --- | --- |
| p, then Enter | Pause or resume the timer, not the cooking |
| r, then Enter | Restart cooking with the original preset |
| c, then Enter | Start the ice bath after cooking finishes |
| Enter on an empty line | Acknowledge the alarm |
| q, then Enter | Quit |

The countdown uses a monotonic deadline rather than counting display updates.
The completion message stays visible, with a terminal bell every two seconds
until acknowledged, or until you leave that phase. Whether the bell is
audible depends on your terminal settings. `--no-bell` silences it without
hiding the alert. `--plain`, redirected stdin, or redirected stdout disables
interactive controls: the CLI prints one line per second change, rings once
at cooking completion unless silenced, and exits. Time the ice bath separately
in this mode.

## Library

The API uses elapsed `Duration` values from the same reference clock. Supply
`Instant::elapsed()` in an application, or fixed durations in tests.

```rust
use egg_exactly::{format_mm_ss, EggTimer, Preset, TimerStatus};
use std::time::Duration;

fn main() -> Result<(), egg_exactly::TimerError> {
    let mut timer = EggTimer::new();
    timer.start(Preset::Soft, Duration::ZERO)?;
    assert_eq!(format_mm_ss(timer.remaining(Duration::from_secs(60))), "05:00");

    let cooked_at = Duration::from_secs(360);
    assert_eq!(timer.tick(cooked_at), TimerStatus::CookDone);
    timer.acknowledge();
    timer.start_ice_bath(cooked_at)?;
    assert_eq!(timer.tick(Duration::from_secs(480)), TimerStatus::CoolDone);
    Ok(())
}
```

## Development

```text
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo package --list --allow-dirty
```

Licensed under [MIT](LICENSE).
