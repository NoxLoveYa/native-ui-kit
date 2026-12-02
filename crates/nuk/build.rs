//! Publishes the kit's ui directory to dependent build scripts (DEP_NUK_UI_DIR).
fn main() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("ui");
    println!("cargo::metadata=ui_dir={}", dir.display()); // → DEP_NUK_UI_DIR in direct dependents' build scripts
    println!("cargo::rerun-if-changed=build.rs");
}
