//! The Shell page: wires its buttons and switches to `nuk-shell` (dialogs, autostart, close-to-tray).

use crate::app::{App, AUTOSTART_VALUE};
use crate::ui::{Gallery, GalleryWindow};
use nuk_shell::dialogs::{self, FileOptions, MessageButtons, MessageKind};
use serde_json::json;
use slint::ComponentHandle;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::rc::Rc;

type DialogFuture = Pin<Box<dyn Future<Output = String>>>;

fn show(p: Option<PathBuf>) -> String {
    p.map_or_else(|| "cancelled".to_string(), |p| p.display().to_string())
}

/// A click handler that opens a dialog owned by `ui`. `make` builds the dialog on the click (it takes the owner's
/// handle then) and returns a 'static future; its result goes to the status line of every window.
fn dialog(app: &Rc<App>, ui: &GalleryWindow, what: &'static str, make: impl Fn(&slint::Window) -> DialogFuture + 'static) -> impl FnMut() + 'static {
    let (app, w) = (Rc::downgrade(app), ui.as_weak());
    move || {
        let (Some(app), Some(ui)) = (app.upgrade(), w.upgrade()) else { return };
        if app.quiet() {
            // Quiet mode: a dialog takes the foreground, so none is ever built.
            app.log("dialog-suppressed", json!({ "kind": what }));
            app.set_status(format!("{what}: off in quiet mode"));
            return;
        }
        let fut = make(ui.window());
        let app = Rc::downgrade(&app);
        let _ = slint::spawn_local(async move {
            let result = fut.await;
            if let Some(app) = app.upgrade() {
                app.log("dialog", json!({ "kind": what, "result": result }));
                app.set_status(format!("{what} -> {result}"));
            }
        });
    }
}

/// Wire the Shell page of one window and show the current autostart state.
pub(crate) fn wire(app: &Rc<App>, ui: &GalleryWindow) {
    let g = ui.global::<Gallery>();
    g.set_autostart(app.autostart.as_ref().and_then(|a| a.is_enabled().ok()).unwrap_or(false));

    g.on_pick_file(dialog(app, ui, "pick_file", |w| {
        let f = dialogs::pick_file(w, FileOptions { title: Some("nuk gallery: pick a file"), ..Default::default() });
        Box::pin(async move { show(f.await) })
    }));
    g.on_pick_folder(dialog(app, ui, "pick_folder", |w| {
        let f = dialogs::pick_folder(w, Some("nuk gallery: pick a folder"), None);
        Box::pin(async move { show(f.await) })
    }));
    g.on_save_file(dialog(app, ui, "save_file", |w| {
        let f = dialogs::save_file(
            w,
            FileOptions { title: Some("nuk gallery: choose a file name (nothing is written)"), file_name: Some("nuk-gallery.txt"), ..Default::default() },
        );
        Box::pin(async move { show(f.await) })
    }));
    g.on_message(dialog(app, ui, "message", |w| {
        let f = dialogs::message(
            Some(w),
            MessageKind::Info,
            "nuk gallery",
            "A native message dialog, modal to the gallery window.",
            MessageButtons::OkCancel,
        );
        Box::pin(async move { if f.await { "ok".to_string() } else { "cancel".to_string() } })
    }));

    g.on_autostart_toggled({
        let app = Rc::downgrade(app);
        move |on| {
            let Some(app) = app.upgrade() else { return };
            let Some(a) = app.autostart.as_ref() else {
                app.set_status("autostart is not available".into());
                return;
            };
            match a.set_enabled(on) {
                Ok(()) => {
                    // What Windows reports now: Task Manager can have switched the entry off.
                    let now = a.is_enabled().unwrap_or(on);
                    app.set_autostart(now);
                    app.log("autostart", json!({ "value": AUTOSTART_VALUE, "enabled": now }));
                    app.set_status(format!("autostart {} (HKCU Run value \"{AUTOSTART_VALUE}\")", if now { "on" } else { "off" }));
                }
                Err(e) => {
                    app.set_autostart(a.is_enabled().unwrap_or(false));
                    app.set_status(format!("autostart failed: {e}"));
                }
            }
        }
    });
    g.on_close_to_tray_toggled({
        let app = Rc::downgrade(app);
        move |on| {
            if let Some(app) = app.upgrade() {
                app.set_close_to_tray(on);
                app.set_status(format!("close to tray {}", if on { "on" } else { "off" }));
            }
        }
    });
}
