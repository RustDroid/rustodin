//! Gives the Windows executable its icon and version information.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/rustodin.ico");
    let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target != "windows" || !cfg!(windows) {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../assets/icons/rustodin.ico")
        .set("ProductName", "Rustodin")
        .set("FileDescription", "Rustodin");
    if let Err(error) = resource.compile() {
        println!("cargo:warning=the icon was not embedded: {error}");
    }
}
