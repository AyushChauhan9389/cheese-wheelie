//! Gives the Windows program its icon and version.
fn main() {
    println!("cargo:rerun-if-changed=tools/installer/icon.ico"); println!("cargo:rerun-if-env-changed=CHEESE_SERVER");
    if std::env::var("PROFILE").is_ok_and(|p| p == "debug") && std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") { println!("cargo:rustc-link-arg=/DEBUG:NONE") } // the debugging file took 5 GB of memory to write
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|o| o == "windows") { let mut r = winresource::WindowsResource::new(); r.set_icon("tools/installer/icon.ico").set("ProductName", "Cheese Wheelie").set("FileDescription", "Cheese Wheelie").set("LegalCopyright", ""); r.compile().expect("the icon can be added") }
}
