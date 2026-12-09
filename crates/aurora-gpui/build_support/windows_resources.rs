/// Compile the native Windows icon and package version without a UI runtime.
pub fn compile() {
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
