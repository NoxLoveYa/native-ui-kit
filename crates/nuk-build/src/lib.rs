//! Build-script helper for apps that use the `nuk` kit.
//!
//! In an app's `build.rs`:
//!
//! ```no_run
//! nuk_build::compile("ui/app.slint").unwrap();
//! ```
//!
//! The `.slint` code can then `import { Theme } from "@nuk/tokens.slint";` and import its own files
//! from the `@app` library (the crate's `ui` directory).

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

/// Options for [`compile_with`].
#[derive(Default)]
pub struct Config {
    /// The `@app` library directory. Default: `<manifest>/ui`. When it is `None` and that directory
    /// does not exist, there is no `@app` library.
    pub app_dir: Option<PathBuf>,
    /// More libraries, for example `("video", DEP_NUK_VIDEO_UI_DIR)` later.
    pub extra_libraries: Vec<(String, PathBuf)>,
    /// Escape hatch. The library paths and the edition are added on top of it.
    pub slint: Option<slint_build::CompilerConfiguration>,
}

/// Errors from this crate.
#[derive(Debug)]
pub enum Error {
    /// `DEP_NUK_UI_DIR` is not set.
    MissingNukDependency,
    /// `DEP_NUK_UI_DIR` points to a directory that does not exist.
    UiDirNotFound(PathBuf),
    /// The Slint compiler failed.
    Slint(slint_build::CompileError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::MissingNukDependency => f.write_str(
                "nuk-build must run in the build script of a crate that depends on `nuk` as a normal \
                 dependency (DEP_NUK_UI_DIR is unset)",
            ),
            Error::UiDirNotFound(p) => write!(f, "the nuk ui directory does not exist: {}", p.display()),
            Error::Slint(e) => write!(f, "slint compile error: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Slint(e) => Some(e),
            _ => None,
        }
    }
}

impl From<slint_build::CompileError> for Error {
    fn from(e: slint_build::CompileError) -> Self {
        Error::Slint(e)
    }
}

/// The kit's ui directory, from `DEP_NUK_UI_DIR`.
pub fn ui_dir() -> Result<PathBuf, Error> {
    ui_dir_from(std::env::var_os("DEP_NUK_UI_DIR"))
}

/// Pure form of [`ui_dir`], for tests.
pub fn ui_dir_from(var: Option<OsString>) -> Result<PathBuf, Error> {
    let dir = PathBuf::from(var.ok_or(Error::MissingNukDependency)?);
    if dir.is_dir() { Ok(dir) } else { Err(Error::UiDirNotFound(dir)) }
}

/// Compile `main` (relative to `CARGO_MANIFEST_DIR`) with the `@nuk` library from `DEP_NUK_UI_DIR`
/// and the `@app` library at `<crate>/ui`. Edition 1.19.
pub fn compile(main: impl AsRef<Path>) -> Result<(), Error> {
    compile_with(main, Config::default())
}

/// Like [`compile`], with options.
pub fn compile_with(main: impl AsRef<Path>, cfg: Config) -> Result<(), Error> {
    compile_inner(main.as_ref(), cfg)
}

fn compile_inner(main: &Path, cfg: Config) -> Result<(), Error> {
    let nuk_ui = ui_dir()?;
    println!("cargo::rerun-if-env-changed=DEP_NUK_UI_DIR");
    println!("cargo::rerun-if-changed={}", nuk_ui.display());

    let mut libs = std::collections::HashMap::new();
    libs.insert("nuk".to_string(), nuk_ui);

    let app_dir = cfg.app_dir.or_else(|| {
        let manifest = std::env::var_os("CARGO_MANIFEST_DIR")?;
        let dir = Path::new(&manifest).join("ui");
        dir.is_dir().then_some(dir)
    });
    if let Some(dir) = app_dir {
        println!("cargo::rerun-if-changed={}", dir.display());
        libs.insert("app".to_string(), dir);
    }
    libs.extend(cfg.extra_libraries);

    let conf = cfg
        .slint
        .unwrap_or_default()
        .with_library_paths(libs)
        .with_edition((1, 19));
    slint_build::compile_with_config(main, conf)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_dir_from_none_is_missing_dependency() {
        let e = ui_dir_from(None).unwrap_err();
        assert!(matches!(e, Error::MissingNukDependency));
        assert_eq!(
            e.to_string(),
            "nuk-build must run in the build script of a crate that depends on `nuk` as a normal dependency \
             (DEP_NUK_UI_DIR is unset)"
        );
    }

    #[test]
    fn ui_dir_from_missing_dir() {
        let e = ui_dir_from(Some("Z:\\definitely\\not\\here".into())).unwrap_err();
        assert!(matches!(e, Error::UiDirNotFound(_)));
    }
}
