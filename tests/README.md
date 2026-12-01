# Desktop regression tests

The desktop uses GPUI and independent Rust services. Mobile remains a separate Flutter project; its source is not part of this repository.

- `cargo test --locked --manifest-path crates/aurora-gpui/Cargo.toml --lib --bin aurora-gpui`: real GPUI test-window layout, input, navigation, model/cache state, note editing, deletion and SQLite service integration. Runs while the macOS screen is locked. No audio output.
- `cargo test --locked --manifest-path crates/aurora-desktop-services/Cargo.toml`: dictionary initialization, provider parsing, model downloads/resume, AI contracts, portable SQLite and LAN lifecycle.
- `cargo test --locked --manifest-path crates/aurora-sync/Cargo.toml`: shared core and synchronization tests.
- `python3 -B -m unittest discover -s tests -p test_gpui_packaging.py -v`: native installer contents, resources, permissions and uninstall safety. When NSIS is available, compiles the actual installer script with fixture payloads.

The GPUI test backend exercises layout and simulated events; it does not capture macOS WindowServer output. Actual minimize/restore and material appearance are checked separately on the visible desktop. Opt-in online/model examples use isolated data directories and do not play media.

The vocabulary regressions cover overview-only entry, click-to-detail and return, unsaved draft protection, Delete after navigation, and double-click editing on lower and scrolled cards. Layout checks cover enlarged primary menus, continuous search/suggestion edges, and right-aligned model actions. The Merriam-Webster missing-key check runs without credentials or network access.

For an opt-in cross-language synchronization check, run the desktop-service example `verify_sync_client` with an absolute temporary directory under `/private/tmp/` or `/tmp/`. It creates an isolated SQLite book and a short-lived `invitation.json` for a local Flutter test client. The service exits after 20 minutes or when a `stop` file appears in that directory. A `refresh` file renews the invitation; `request.json` / `reply.json` support the allowlisted note and sync operations documented in the example. Keep these files local, remove the temporary data after testing, and retain only redacted test results. This example opens no application window and requires no mobile source to be committed here.
