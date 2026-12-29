# Student Photo Manager

Desktop app for capturing student and guardian photos with an Android phone used as a USB camera.

## Current status: Phase 2 (foundation)

- Window launches with top bar, status bar, and settings.
- Output folder is saved to `data/config.toml` and reloaded on restart.
- Roster, camera, and capture features are not implemented yet.

## Windows requirements

1. Install Rust with rustup: https://rustup.rs
2. Install Visual Studio Build Tools with the "Desktop development with C++" workload (MSVC linker).

## Commands

```bash
cargo check          # fast compile check
cargo test           # unit tests (config round-trip, missing-file defaults)
cargo run            # run the app in debug mode
cargo build --release
```

Release binary: `target\release\student-photo-manager.exe`

## Layout

See `src/` for modules. `main.rs` only wires things together; business logic goes in its own module.
