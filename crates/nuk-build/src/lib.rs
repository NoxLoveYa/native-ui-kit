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

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

/// The library names this crate owns: `@nuk` is the kit, `@app` is the app's own `ui` directory.
pub const RESERVED_LIBRARIES: [&str; 2] = ["nuk", "app"];

/// Options for [`compile_with`].
#[derive(Default)]
pub struct Config {
    /// The `@app` library directory. Default: `<manifest>/ui`. When it is `None` and that directory
    /// does not exist, there is no `@app` library.
    pub app_dir: Option<PathBuf>,
    /// More libraries, for example `("video", DEP_NUK_VIDEO_UI_DIR)` later. The names `nuk` and `app` are
    /// reserved (see [`RESERVED_LIBRARIES`]) and a name may be given once: both are an [`Error`]. Each path is
    /// watched for changes by Cargo.
    ///
    /// Libraries are given here, not through `slint`: `slint_build::CompilerConfiguration` cannot be read
    /// back, so a `with_library_paths` set on [`slint`](Self::slint) is replaced by the merged set of this
    /// crate (the compiler offers no way to merge it).
    pub extra_libraries: Vec<(String, PathBuf)>,
    /// Escape hatch for everything but library paths. The library paths and the edition are added on top of it.
    pub slint: Option<slint_build::CompilerConfiguration>,
}

/// Errors from this crate.
#[derive(Debug)]
pub enum Error {
    /// `DEP_NUK_UI_DIR` is not set.
    MissingNukDependency,
    /// `DEP_NUK_UI_DIR` points to a directory that does not exist.
    UiDirNotFound(PathBuf),
    /// `extra_libraries` uses a name this crate owns (`nuk` or `app`).
    ReservedLibrary(String),
    /// `extra_libraries` lists the same name twice.
    DuplicateLibrary(String),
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
            Error::ReservedLibrary(n) => {
                write!(f, "the library name `{n}` is reserved (`nuk` is the kit, `app` is the crate's ui directory); use another name")
            }
            Error::DuplicateLibrary(n) => write!(f, "the library `{n}` is listed twice in extra_libraries"),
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

    let app_dir = cfg.app_dir.or_else(|| {
        let manifest = std::env::var_os("CARGO_MANIFEST_DIR")?;
        let dir = Path::new(&manifest).join("ui");
        dir.is_dir().then_some(dir)
    });
    let libs = libraries(nuk_ui, app_dir, cfg.extra_libraries)?;
    for (name, dir) in &libs {
        if name != "nuk" {
            println!("cargo::rerun-if-changed={}", dir.display());
        }
    }

    let conf = cfg.slint.unwrap_or_default().with_library_paths(libs).with_edition((1, 19));
    slint_build::compile_with_config(main, conf)?;
    Ok(())
}

/// The library set handed to the Slint compiler: `nuk`, `app` when there is an app directory, and the extra
/// libraries. The reserved names cannot be taken over, and no name appears twice.
pub fn libraries(
    nuk_ui: PathBuf,
    app_dir: Option<PathBuf>,
    extra: Vec<(String, PathBuf)>,
) -> Result<HashMap<String, PathBuf>, Error> {
    let mut libs = HashMap::new();
    libs.insert("nuk".to_string(), nuk_ui);
    if let Some(dir) = app_dir {
        libs.insert("app".to_string(), dir);
    }
    let mut seen = std::collections::HashSet::new();
    for (name, dir) in extra {
        if RESERVED_LIBRARIES.contains(&name.as_str()) {
            return Err(Error::ReservedLibrary(name));
        }
        if !seen.insert(name.clone()) {
            return Err(Error::DuplicateLibrary(name));
        }
        libs.insert(name, dir);
    }
    Ok(libs)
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

    fn extra(items: &[(&str, &str)]) -> Vec<(String, PathBuf)> {
        items.iter().map(|(n, p)| (n.to_string(), PathBuf::from(p))).collect()
    }

    #[test]
    fn libraries_merge_nuk_app_and_extras() {
        let libs = libraries("kit".into(), Some("ui".into()), extra(&[("video", "v"), ("audio", "a")])).unwrap();
        assert_eq!(libs.len(), 4);
        assert_eq!(libs["nuk"], PathBuf::from("kit"));
        assert_eq!(libs["app"], PathBuf::from("ui"));
        assert_eq!(libs["video"], PathBuf::from("v"));
        assert_eq!(libs["audio"], PathBuf::from("a"));

        let no_app = libraries("kit".into(), None, extra(&[("video", "v")])).unwrap();
        assert!(!no_app.contains_key("app") && no_app.len() == 2);
    }

    #[test]
    fn reserved_and_duplicate_names_are_rejected() {
        for name in RESERVED_LIBRARIES {
            let e = libraries("kit".into(), Some("ui".into()), extra(&[(name, "x")])).unwrap_err();
            assert!(matches!(&e, Error::ReservedLibrary(n) if n == name), "{e:?}");
            assert!(e.to_string().contains(name));
            // also when there is no app directory: `app` stays reserved
            assert!(matches!(libraries("kit".into(), None, extra(&[(name, "x")])), Err(Error::ReservedLibrary(_))));
        }
        let e = libraries("kit".into(), None, extra(&[("video", "a"), ("video", "b")])).unwrap_err();
        assert!(matches!(&e, Error::DuplicateLibrary(n) if n == "video"), "{e:?}");
    }
}
