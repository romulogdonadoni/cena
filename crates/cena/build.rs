//! Embeds the app icon and the version details in the Windows executable, so Explorer, the
//! Start menu shortcut, the taskbar and the installer show "Cena" with its icon.

fn main() {
    println!("cargo::rerun-if-changed=assets/cena.ico");
    println!("cargo::rerun-if-changed=Cargo.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/cena.ico")
        .set("ProductName", "Cena")
        .set("FileDescription", "Cena")
        .set("InternalName", "cena")
        .set("OriginalFilename", "cena.exe");
    resource.compile().expect("Windows resources compiled");
}
