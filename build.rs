//! Embeds the application icon and version details in the Windows
//! executables, so Explorer, the taskbar and shortcuts show them. Other
//! platforms read the icon from their app bundle or desktop entry instead.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/roll-dice.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/roll-dice.ico")
            .set("ProductName", "Roll Dice")
            .set("FileDescription", "Roll Dice — 3D dice roller");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
