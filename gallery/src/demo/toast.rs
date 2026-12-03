//! The Toast page: the gallery's one `ToastQueue`, attached to every window (the compare window shows the same toast).
//! The page asks for a toast by demo state (`demo toast toast-undo`) or by its buttons; `demo-cmd toast ...` drives the
//! queue directly. Events: `shown:<what>`, `undone:<text>`.

use crate::app::App;
use crate::ui::{DemoToast, Gallery, GalleryWindow, KitToast};
use nuk::toast::ToastQueue;
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

thread_local! {
    /// The gallery's toast queue (UI thread only).
    static QUEUE: ToastQueue = ToastQueue::new();
}

/// What the `toast-long` state says: far more than 3 lines at the toast's 560 px maximum, so the clamp's ellipsis shows.
const LONG: &str = "The firmware update was written to the controller, the controller restarted, and it came back on a different \
    COM port than before, so the bridge could not find it again until you unplug it and plug it back in, which also resets the pairing. \
    After that, open the device list, pick the controller once more, and run the calibration from the start: the old offsets were stored \
    for the previous port and are ignored now, the profiles that were bound to the old port stay unassigned until you bind them again, \
    and the last session's recording was cut off when the controller restarted, so it has to be recorded again.";

/// Attach every window to the queue; the main window's page also asks Rust for toasts (the compare window shows the
/// same page, and would ask twice).
pub(crate) fn wire(app: &Rc<App>, ui: &GalleryWindow) {
    QUEUE.with(|q| q.attach(ui));
    if ui.global::<Gallery>().get_fixed_theme() {
        return;
    }
    let app = Rc::downgrade(app);
    ui.global::<DemoToast>().on_request(move |state| {
        if let Some(app) = app.upgrade() {
            apply(&app, &state);
        }
    });
}

/// Show what a demo state or a button of the page asks for.
fn apply(app: &Rc<App>, state: &str) {
    match state {
        "toast" => show(app, "Preset saved", false, "toast"),
        "toast-undo" => show(app, "Removed Denoise from the chain", true, "toast-undo"),
        "toast-long" => show(app, LONG, false, "toast-long"),
        "dismiss" | "default" => QUEUE.with(|q| {
            q.dismiss();
            q.clear_undo();
        }),
        _ => {}
    }
}

fn show(app: &Rc<App>, text: &str, undo: bool, what: &str) {
    if undo {
        show_with_undo(app, text, || {});
    } else {
        QUEUE.with(|q| q.show(text));
    }
    app.demo_event("toast", "shown", what);
}

/// Show a toast with an Undo that runs `undo` (once, on the UI thread) and then reports `undone:<text>`. For pages that
/// own the thing to restore (the Typical page's chain); it does not report `shown`, the caller says what it showed.
pub(crate) fn show_with_undo(app: &Rc<App>, text: &str, undo: impl FnOnce() + 'static) {
    let weak = Rc::downgrade(app);
    let said = text.to_string();
    QUEUE.with(|q| {
        q.show_with_undo(text, move || {
            undo();
            if let Some(app) = weak.upgrade() {
                app.demo_event("toast", "undone", &said);
            }
        });
    });
}

/// `demo-cmd toast show <text>`, `show-undo <text>`, `dismiss`, `undo`, `hold <on|off>`, `view`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["show", text @ ..] if !text.is_empty() => {
            QUEUE.with(|q| q.show(text.join(" ")));
            app.demo_event("toast", "shown", &text.join(" "));
            Ok(view())
        }
        ["show-undo", text @ ..] if !text.is_empty() => {
            let text = text.join(" ");
            show_with_undo(app, &text, || {});
            app.demo_event("toast", "shown", &text);
            Ok(view())
        }
        ["dismiss"] => {
            QUEUE.with(ToastQueue::dismiss);
            Ok(view())
        }
        ["undo"] => {
            let ran = QUEUE.with(ToastQueue::undo);
            Ok(json!({ "ran": ran, "toast": view() }))
        }
        // What the pointer or the focus on the toast does, through the window's own callback.
        ["hold", on @ ("on" | "off")] => {
            let ui = app.main_window().ok_or("no main window")?;
            ui.global::<KitToast>().invoke_hold(*on == "on");
            Ok(view())
        }
        ["view"] => Ok(view()),
        _ => Err("toast: demo-cmd toast show <text> | show-undo <text> | dismiss | undo | hold <on|off> | view".into()),
    }
}

fn view() -> Value {
    let v = QUEUE.with(ToastQueue::view);
    json!({ "open": v.open, "text": v.text, "can_undo": v.can_undo, "seq": v.seq })
}
