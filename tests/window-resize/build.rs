#[path = "../../crates/aurora-gpui/build_support/windows_manifest.rs"]
mod windows_manifest;

fn main() {
    windows_manifest::configure_windows_manifest();
}
