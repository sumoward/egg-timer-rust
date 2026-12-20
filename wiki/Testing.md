# Testing

Run the same steps as the Ubuntu **Format, lint, and test** job:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
```

[PR #1](https://github.com/sumoward/egg-timer-rust/pull/1) passed with 12 unit tests and four CLI integration tests. Injected times cover late ticks, partial seconds, invalid transitions and the separate bath. The subprocess tests check preset output, arguments and the CLI entry points without waiting for a full cook.

The PR does not record a complete wall-clock interactive cook and bath, audible bell testing, or runs on Windows/macOS. The Ubuntu CI job uses stable Rust; it is not a compiler-version matrix proving the declared 1.75 minimum.
