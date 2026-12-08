#[path = "build_support/windows_manifest.rs"]
mod windows_manifest;

fn main() {
    windows_manifest::configure_windows_manifest();
    #[cfg(windows)]
    {
        // GPUI loads icon resource 1 for its native Windows window. This build
        // helper embeds metadata only; it adds no Tauri or WebView runtime.
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon_with_id("../../assets/icons/icon.ico", "1");
        resource.set("ProductName", "Aurora Dict");
        resource.set("FileDescription", "Aurora Dict");
        resource.set("CompanyName", "TheOneGIS");
        resource
            .compile()
            .expect("Windows icon and version resources");
        println!("cargo:rerun-if-changed=../../assets/icons/icon.ico");
    }
}
