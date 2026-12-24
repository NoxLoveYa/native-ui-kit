//! For the `build.rs` of an app that depends on `nuk`: `nuk_build::compile("ui/main.slint")`.

#![warn(missing_docs)]

use std::{
    collections::HashMap,
    env,
    path::{Path, PathBuf},
};

/// Compiles `main`, where `@nuk` is the kit: `import { Button } from "@nuk/nuk.slint";`.
///
/// # Panics
/// When the crate does not depend on `nuk`, or the Slint files have errors.
pub fn compile(main: impl AsRef<Path>) {
    // The stock widgets of Slint (AboutSlint) follow the style; ours have their own.
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_library_paths(library_paths());
    slint_build::compile_with_config(main, config).expect("the Slint files have errors");
}

/// Where `@nuk` is, for an app that compiles with Slint options of its own:
/// `CompilerConfiguration::new().with_library_paths(nuk_build::library_paths())`.
///
/// # Panics
/// When the crate does not depend on `nuk`.
pub fn library_paths() -> HashMap<String, PathBuf> {
    println!("cargo::rerun-if-env-changed=DEP_NUK_UI_DIR");
    let ui = env::var_os("DEP_NUK_UI_DIR").expect("add `nuk` to the [dependencies] of this crate");
    HashMap::from([("nuk".to_owned(), ui.into())])
}
