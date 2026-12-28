//! Embeds the icon and app name in the Windows executable, for Explorer, shortcuts and Task Manager.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/logic-sketch.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("packaging/logic-sketch.ico")
            .set("ProductName", "Logic Sketch")
            .set("FileDescription", "Logic Sketch")
            .compile()
            .expect("could not embed the Windows icon");
    }
}
