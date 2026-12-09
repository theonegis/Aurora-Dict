#[path = "../../crates/aurora-gpui/build_support/windows_manifest.rs"]
mod windows_manifest;
#[cfg(windows)]
#[path = "../../crates/aurora-gpui/build_support/windows_resources.rs"]
mod windows_resources;

fn main() {
    windows_manifest::configure_windows_manifest();
    #[cfg(windows)]
    windows_resources::compile();
}
