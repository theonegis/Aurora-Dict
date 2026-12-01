# Desktop regression tests

The desktop uses GPUI and independent Rust services. Mobile remains a separate Flutter project; its source is not part of this repository.

- `cargo test --locked --manifest-path crates/aurora-gpui/Cargo.toml --lib --bin aurora-gpui`: real GPUI test-window layout, input, navigation, model/cache state, note editing, deletion and SQLite service integration. Runs while the macOS screen is locked. No audio output.
- `cargo test --locked --manifest-path crates/aurora-desktop-services/Cargo.toml`: dictionary initialization, provider parsing, model downloads/resume, AI contracts, portable SQLite and LAN lifecycle.
- `cargo test --locked --manifest-path crates/aurora-sync/Cargo.toml`: shared core and synchronization tests.
- `python3 -B -m unittest discover -s tests -p test_gpui_packaging.py -v`: native installer contents, resources, permissions and uninstall safety. When NSIS is available, compiles the actual installer script with fixture payloads.

The GPUI test backend exercises layout and simulated events; it does not capture macOS WindowServer output. Actual minimize/restore and material appearance are checked separately on the visible desktop. Opt-in online/model examples use isolated data directories and do not play media.
