use std::collections::HashMap;
use std::path::PathBuf;

fn main() {
    // `noglass` swaps the GlassSurface implementation (plain opaque rectangle) for the exe-size baseline.
    let dir = if std::env::var("CARGO_FEATURE_NOGLASS").is_ok() { "ui/plain" } else { "ui/glass" };
    let mut libs = HashMap::new();
    libs.insert("glass".to_string(), PathBuf::from(dir));
    let config = slint_build::CompilerConfiguration::new().with_library_paths(libs);
    slint_build::compile_with_config("ui/scenes.slint", config).unwrap();
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_NOGLASS");
}
