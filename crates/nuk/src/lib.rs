//! native-ui-kit core: design tokens, the live theme store, platform setup and the kit's `.slint` sources.
//!
//! - [`theme`]: tokens, themes (JSON), [`theme::ThemeStore`].
//! - [`platform`]: backend and renderer selection.
//! - [`notices`]: [`notices::THIRD_PARTY`], the licence text of the bundled font and icons, to show in an About dialog.
//! - [`glue!`]: connects a Slint window to the store.
//! - [`focus`]: [`focus::FocusReturn`] gives the focus back to an opener; [`focus_glue!`] connects a window to it.
//! - [`toast`]: the toast queue and [`toast_glue!`] (stub until the toast widget is built).
//! - [`reorder`]: the model helper of the reorder list (stub until the list is built).
//! - [`color`]: hex and OBS colour helpers and [`color_glue!`], the hex parser of `ColorField`
//!   (`ui/color-field.slint`).
//! - [`theme::edit`] (feature `theme-edit`): the theme editor's edit model and `theme_editor_glue!`
//!   (`ui/theme-editor.slint`).
//!
//! The kit's `.slint` files live in `ui/`. An app's build script compiles against them with `nuk-build`
//! (`import { Theme } from "@nuk/tokens.slint";`). Apps must not rename the `nuk` dependency: the generated
//! token structs refer to `nuk::__private::serde`.

pub mod color;
pub mod focus;
pub mod notices;
pub mod platform;
pub mod reorder;
pub mod theme;
pub mod toast;

/// Implementation details of [`glue!`] and the generated token structs. Not public API.
#[doc(hidden)]
pub mod __private {
    pub use serde;
    /// So `glue!` needs no `slint` in the app's own scope.
    pub use slint;
    pub use serde_json::Value;
    pub use std::string::String;
    pub use std::vec::Vec;

    use crate::theme::ApplyError;

    fn path_error(e: serde_path_to_error::Error<serde_json::Error>) -> ApplyError {
        ApplyError { path: e.path().to_string(), message: e.inner().to_string() }
    }

    /// Thin generic: `serde_path_to_error` over a borrowed `Value`; the error carries the JSON path.
    pub fn from_value<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, ApplyError> {
        serde_path_to_error::deserialize(v).map_err(path_error)
    }

    /// Thin generic: which top-level keys of `v` do not deserialize as `T`.
    pub fn check_keys<T: serde::de::DeserializeOwned>(v: &Value) -> Vec<(String, String)> {
        check_keys_with(v, &|v| from_value::<T>(v).map(|_| ()))
    }

    /// Finds every failing top-level key. Serde reports errors of present keys while it reads the map, and
    /// "missing field" only afterwards. So: remove the failing key and retry until the error is not about a
    /// present key.
    fn check_keys_with(v: &Value, try_one: &dyn Fn(&Value) -> Result<(), ApplyError>) -> Vec<(String, String)> {
        let mut found = Vec::new();
        let mut rest = v.clone();
        while let Err(e) = try_one(&rest) {
            let top = e.path.split(['.', '[']).next().unwrap_or("").to_string();
            let present = rest.as_object().is_some_and(|m| m.contains_key(&top));
            if top.is_empty() || !present {
                break;
            }
            found.push((e.path, e.message));
            if let Some(m) = rest.as_object_mut() {
                m.remove(&top);
            }
        }
        found
    }
}

/// Connect a Slint window type to the [`ThemeStore`](theme::ThemeStore).
///
/// Use it in the module that holds the generated code, where `Theme` and `KitTokens` are in scope (the main
/// `.slint` file exports them):
///
/// ```ignore
/// mod ui {
///     slint::include_modules!();
///     nuk::glue!(AppWindow);                                  // kit tokens only
///     // nuk::glue!(AppWindow, app = AppTheme: AppTokens);    // plus the app's own tokens
/// }
/// ```
///
/// One call per window type. The macro has no field list, so a token added in Rust and Slint needs no change.
/// The window type, and the app's global and struct, may be paths (`ui::AppWindow`, `ui::AppTheme: ui::AppTokens`);
/// `Theme` and `KitTokens` are looked up where the macro is called. `slint` is reached through `nuk`, so the
/// calling crate may name its own `slint` dependency anything.
#[macro_export]
macro_rules! glue {
    ($ui:path) => {
        impl $crate::theme::ThemeTarget for $ui {
            fn apply(
                &self,
                kit: &$crate::__private::Value,
                _app: &$crate::__private::Value,
            ) -> ::core::result::Result<(), $crate::theme::ApplyError> {
                let t: KitTokens = $crate::__private::from_value(kit)?;
                <$ui as $crate::__private::slint::ComponentHandle>::global::<Theme>(self).set_t(t);
                ::core::result::Result::Ok(())
            }
            fn check_app(
                &self,
                _app: &$crate::__private::Value,
            ) -> $crate::__private::Vec<($crate::__private::String, $crate::__private::String)> {
                $crate::__private::Vec::new()
            }
        }
    };
    ($ui:path, app = $global:path : $tokens:path) => {
        impl $crate::theme::ThemeTarget for $ui {
            fn apply(
                &self,
                kit: &$crate::__private::Value,
                app: &$crate::__private::Value,
            ) -> ::core::result::Result<(), $crate::theme::ApplyError> {
                let t: KitTokens = $crate::__private::from_value(kit)?;
                let a: $tokens = $crate::__private::from_value(app)?;
                let h = self;
                <$ui as $crate::__private::slint::ComponentHandle>::global::<Theme>(h).set_t(t);
                <$ui as $crate::__private::slint::ComponentHandle>::global::<$global>(h).set_t(a);
                ::core::result::Result::Ok(())
            }
            fn check_app(
                &self,
                app: &$crate::__private::Value,
            ) -> $crate::__private::Vec<($crate::__private::String, $crate::__private::String)> {
                $crate::__private::check_keys::<$tokens>(app)
            }
        }
    };
}
