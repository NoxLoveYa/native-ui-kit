//! Tells the build scripts of the apps where the Slint files are (`DEP_NUK_UI_DIR`), and writes the constants of
//! `nuk::look` from them.

#[path = "build/look.rs"]
mod look;

use std::{env, fs, path::PathBuf};

fn main() {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("ui");
    println!("cargo::metadata=ui_dir={}", dir.display());
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build/look.rs");

    let read = |name: &str| {
        let path = dir.join(name);
        println!("cargo::rerun-if-changed={}", path.display());
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    };
    let source = look::generate(&read("tokens.slint"), &read("parts/icon.slint"))
        .unwrap_or_else(|error| panic!("nuk::look: {error}"));
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("look.rs");
    fs::write(&out, source).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
}
