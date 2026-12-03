//! A fake window for store tests: no Slint, but the same contract as `nuk::glue!` (the app section is checked
//! and deserialized into a struct with `deny_unknown_fields`, the way a Slint struct is).

use super::{AnyTarget, ApplyError};
use serde_json::Value;
use std::cell::{Cell, RefCell};

/// The app's tokens, as a Slint struct with the two serde attributes would be.
#[derive(serde::Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(dead_code)]
pub(super) struct AppTokens {
    meter_red: Colour,
    label: String,
}

#[derive(serde::Deserialize)]
#[allow(dead_code)]
struct Colour {
    red: u8,
    green: u8,
    blue: u8,
    alpha: u8,
}

/// App defaults that fit [`AppTokens`].
pub(super) const APP_DARK: &str = r##"{ "meter-red": "#ff5c6c", "label": "x" }"##;

pub(super) struct Mock {
    /// `false` once the window is "closed".
    pub(super) alive: Cell<bool>,
    /// Refuse (apply error) a kit whose accent has this red channel.
    pub(super) fail_on_red: Cell<Option<u8>>,
    /// Check and deserialize the app section like `glue!` does.
    pub(super) app_tokens: bool,
    /// Every successful apply: `(kit, app)`.
    pub(super) applied: RefCell<Vec<(Value, Value)>>,
}

impl Mock {
    pub(super) fn new(app_tokens: bool) -> std::rc::Rc<Mock> {
        std::rc::Rc::new(Mock { alive: Cell::new(true), fail_on_red: Cell::new(None), app_tokens, applied: RefCell::new(Vec::new()) })
    }

    /// The red channel of the accent of the last apply.
    pub(super) fn red(&self) -> Option<u64> {
        self.applied.borrow().last().and_then(|(kit, _)| kit["accent"]["red"].as_u64())
    }

    pub(super) fn last_app(&self) -> Value {
        self.applied.borrow().last().map_or(Value::Null, |(_, app)| app.clone())
    }
}

impl AnyTarget for Mock {
    fn apply(&self, kit: &Value, app: &Value) -> Option<Result<(), ApplyError>> {
        if !self.alive.get() {
            return None;
        }
        if self.fail_on_red.get().is_some_and(|red| kit["accent"]["red"] == red) {
            return Some(Err(ApplyError::new("accent", "the mock window refuses this accent")));
        }
        if self.app_tokens
            && let Err(e) = crate::__private::from_value::<AppTokens>(app)
        {
            return Some(Err(e));
        }
        self.applied.borrow_mut().push((kit.clone(), app.clone()));
        Some(Ok(()))
    }

    fn check_app(&self, app: &Value) -> Option<Vec<(String, String)>> {
        if !self.alive.get() {
            return None;
        }
        Some(if self.app_tokens { crate::__private::check_keys::<AppTokens>(app) } else { Vec::new() })
    }

    fn alive(&self) -> bool {
        self.alive.get()
    }
}
