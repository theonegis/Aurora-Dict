#[cfg(windows)]
#[path = "build_support/windows_resources.rs"]
mod windows_resources;

fn main() {
    // GPUI's windows-manifest feature embeds the application manifest, including
    // Common Controls v6 and PerMonitorV2. A second linker manifest conflicts.
    #[cfg(windows)]
    windows_resources::compile();
}
