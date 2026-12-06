//! Puts the app icon into the Windows exe, so Explorer, shortcuts and the
//! taskbar show the logo. The window takes the same resource (id 1) in
//! main.rs. Remake the icon with scripts/make-icon.py.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(e) = res.compile() {
            // No resource compiler: the app still builds, with the plain icon.
            println!("cargo:warning=app icon not embedded: {e}");
        }
    }
}
