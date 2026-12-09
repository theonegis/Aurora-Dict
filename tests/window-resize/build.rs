#[cfg(windows)]
#[path = "../../crates/aurora-gpui/build_support/windows_resources.rs"]
mod windows_resources;

fn main() {
    #[cfg(windows)]
    {
        // Reproduce GPUI's separate resource library before adding app metadata.
        // The former /MANIFEST:EMBED override caused CVT1100 in this combination.
        embed_resource::compile("fixtures/gpui.rc", embed_resource::NONE)
            .manifest_required()
            .expect("GPUI manifest fixture");
        println!("cargo:rerun-if-changed=fixtures/gpui.manifest.xml");
        println!("cargo:rerun-if-changed=fixtures/gpui.rc");
        windows_resources::compile();
    }
}
