//! The tray icon: left click shows the window; the menu has Show, Settings and Quit (ui/tray.slint).
//!
//! The theme submenu of the kit's gallery is left out (the picker is on the Settings page); copy it from
//! `gallery/ui/tray.slint` of native-ui-kit if the app wants one.

use crate::app::App;
use crate::meta;
use crate::ui::AppTray;
use serde_json::json;
use std::rc::Rc;

/// Create and show the tray icon. `suppressed` (a quiet run) creates none. A tray that cannot be shown is logged and
/// is `None`: the app still runs, and `main` makes the close button quit then.
pub(crate) fn create(app: &Rc<App>, suppressed: bool) -> Result<Option<AppTray>, slint::PlatformError> {
    if suppressed {
        return Ok(None);
    }
    let tray = AppTray::new()?;
    tray.set_tip(meta::DISPLAY_NAME.into());
    tray.on_show({
        let app = Rc::downgrade(app);
        move || {
            if let Some(app) = app.upgrade() {
                app.on_show("tray");
            }
        }
    });
    tray.on_settings({
        let app = Rc::downgrade(app);
        move || {
            if let Some(app) = app.upgrade() {
                app.show_page("settings");
                app.on_show("tray-settings");
            }
        }
    });
    tray.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    match tray.show() {
        Ok(()) => {
            app.tray_shown.set(true);
            app.log("tray-shown", json!({ "ok": true }));
            Ok(Some(tray))
        }
        Err(e) => {
            app.log("tray-shown", json!({ "ok": false, "error": e.to_string() }));
            Ok(None)
        }
    }
}
