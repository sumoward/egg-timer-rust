# Setup and Build

Use Rust and Cargo 1.75 or later. Install both executables from the repository:

```sh
cargo install --git https://github.com/sumoward/egg-timer-rust
egg-timer presets
```

Or clone it and run `cargo run -- soft`. Both binaries use the same CLI. Put Cargo's bin directory on your PATH if the installed commands are not found. The crate is not published to crates.io; `cargo package --list --allow-dirty` previews its package contents without publishing.
