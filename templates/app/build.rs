//! Compiles ui/app.slint (with the kit as @nuk and this crate's ui/ folder as @app), and puts the icon and the
//! version info into the exe.

fn main() {
    nuk_build::compile("ui/app.slint").expect("compiling ui/app.slint");
    embed_exe_resources();
}

/// The exe's icon (Explorer, the taskbar before the window shows) and version info (Task Manager's name, the
/// Details tab of the file's properties). The values come from `[package]` and `[package.metadata.winresource]` of
/// Cargo.toml. winresource runs `rc.exe` of the Windows SDK; without it the build stops here on purpose, because an
/// exe without its icon and version info is not what this template promises.
fn embed_exe_resources() {
    println!("cargo::rerun-if-changed=assets/app.ico");
    println!("cargo::rerun-if-env-changed=RC_PATH");
    println!("cargo::rerun-if-changed=Cargo.toml");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/app.ico");
    if let Err(e) = res.compile() {
        panic!(
            "embedding the exe icon and version info failed: {e}\n\
             \n\
             This needs rc.exe from the Windows 10/11 SDK. Install it (Visual Studio Installer > \"Windows 11 SDK\", or\n\
             `winget install Microsoft.WindowsSDK.10.0.26100`), or set RC_PATH to the full path of an rc.exe.\n\
             To build without the icon and version info, delete `embed_exe_resources()` from build.rs and the\n\
             winresource line of Cargo.toml."
        );
    }
}
