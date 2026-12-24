//! Tells the build scripts of the apps where the Slint files are: `DEP_NUK_UI_DIR`.

fn main() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("ui");
    println!("cargo::metadata=ui_dir={}", dir.display());
    println!("cargo::rerun-if-changed=build.rs");
}
