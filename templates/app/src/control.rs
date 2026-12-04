//! The app's commands for the test channel (`--quiet --control stdin`, a `test-control` build; README, "Test hooks").
//!
//! The channel itself is native-ui-kit's (`nuk_shell::control`): one command per line on stdin, run on the UI thread,
//! one JSON result line per command in the `--log` file:
//! `{"ev":"control","n":<n>,"cmd":"<line>","ok":true,"result":{...}}` (or `"ok":false,"error":"..."`). It never calls
//! a focus API, moves no cursor and sends no input. It can write the Run key and PNG files to any path, which is why
//! only a `test-control` build has it and only a run with the literal `--quiet` starts it.
//!
//! ```text
//! ping                          { page, pane, theme, visible, tray, quiet, app_id }
//! page <home|settings|themes>   as the UI does ('themes' needs the theme editor)
//! pane <general|appearance|about>   as the toolbar's picker does (settings.json keeps it as last-pane): { pane }
//! notices open|close            the Third-Party Licenses sheet: { open }
//! theme <id>                    select a theme: { apply_ms, accent }
//! themes                        [{ id, name, mode, status }]
//! reload                        { ms }
//! material <theme|none|acrylic|mica|mica-alt>   as the Select does: { backdrop } is what the windows show
//! settings                      the text of settings.json
//! close                         what the window's X does (the close handler runs)
//! size <w> <h>                  resize the window (logical px, 360..4000): a taller window shows the whole Settings page
{%- if autostart %}
//! autostart on|off|query        { name, enabled, stale, command }
{%- endif %}
{%- if tray %}
//! close-to-tray on|off          as the toggle does
{%- endif %}
{%- if theme_editor %}
//! editor dup <id>               duplicate a theme and open the copy: { id }
//! editor set <path> <value>     a finished edit (kit.accent #3aa0ff | kit.radius.control 12 | app.hero-b #112233)
//! editor save | editor state
{%- endif %}
//! shot <path> | pixel <x> <y> | quit       the kit's built-ins (window picture, one pixel, end the app)
//! ```

use crate::app::App;
use crate::Args;
use crate::settings::Material;
use crate::ui::AppState;{%- if autostart %}
use crate::meta;{%- endif %}
use nuk_shell::control::{self, Answer, Options};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;
use std::time::Instant;

/// Start the channel when the arguments ask for it; log why when they ask for it wrongly.
pub(crate) fn start(app: &Rc<App>, args: &Args) {
    match args.control.as_deref() {
        None => {}
        Some("stdin") => {
            let log: control::Log = {
                let app = Rc::downgrade(app);
                Rc::new(move |ev, data| {
                    if let Some(app) = app.upgrade() {
                        app.log(ev, data);
                    }
                })
            };
            let main_hwnd = {
                let app = Rc::downgrade(app);
                Box::new(move || {
                    let ui = app.upgrade()?.window()?;
                    nuk_shell::quiet::hwnd_value(ui.window())
                })
            };
            let weak = Rc::downgrade(app);
            // The kit refuses the channel without the literal `--quiet` (`literal_quiet`).
            control::start(Options { literal_quiet: args.control_allowed() }, log, main_hwnd, move |cmd, words, _reply| {
                let app = weak.upgrade().ok_or("the app is gone")?;
                command(&app, cmd, words).map(Answer::Now)
            });
        }
        Some(other) => app.log(
            "control-refused",
            json!({ "control": other, "why": "only `--control stdin`, together with the literal `--quiet`" }),
        ),
    }
}

fn ping(app: &Rc<App>) -> Value {
    json!({
        "page": app.page(),
        "pane": app.pane().id(),
        "theme": app.store().selected().to_string(),
        "visible": app.window().is_some_and(|ui| ui.window().is_visible()),
        "tray": app.tray_shown.get(),
        "quiet": app.quiet(),
        "app_id": app.app_id(),
    })
}

fn command(app: &Rc<App>, cmd: &str, words: &[&str]) -> Result<Value, String> {
    match (cmd, words) {
        ("ping", []) => Ok(ping(app)),
        ("page", [id]) => {
            app.show_page(id);
            Ok(json!({ "page": app.page() }))
        }
        ("pane", [id]) => {
            let pane = app.set_pane(id)?;
            Ok(json!({ "pane": pane.id() }))
        }
        ("notices", [what @ ("open" | "close")]) => {
            let ui = app.window().ok_or("no window")?;
            ui.global::<AppState>().set_notices_open(*what == "open");
            Ok(json!({ "open": ui.global::<AppState>().get_notices_open() }))
        }
        ("theme", [id]) => {
            let t0 = Instant::now();
            app.try_select(id)?;
            let apply_ms = t0.elapsed().as_secs_f64() * 1000.0;
            Ok(json!({ "apply_ms": apply_ms, "accent": app.store().kit().accent.to_hex() }))
        }
        ("themes", []) => {
            let list: Vec<Value> = app
                .store()
                .themes()
                .iter()
                .map(|t| json!({ "id": t.id.to_string(), "name": t.name, "mode": format!("{:?}", t.mode), "status": format!("{:?}", t.status) }))
                .collect();
            Ok(Value::Array(list))
        }
        ("reload", []) => Ok(json!({ "ms": app.reload() })),
        ("material", [id]) => {
            let m = Material::parse(id).ok_or_else(|| format!("unknown window material '{id}' (theme, none, acrylic, mica or mica-alt)"))?;
            app.set_material(m);
            Ok(json!({ "backdrop": format!("{:?}", app.store().resolved().backdrop) }))
        }
        ("settings", []) => {
            let path = app.settings_path().ok_or("no settings folder (%APPDATA% is not set)")?;
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(json!({ "path": path.display().to_string(), "text": text }))
        }
        ("close", []) => {
            let ui = app.window().ok_or("no window")?;
            // What the title bar's X, Alt+F4 and the taskbar's Close all end in: the close handler decides.
            ui.window().dispatch_event(slint::platform::WindowEvent::CloseRequested);
            Ok(json!({}))
        }
        ("size", [w, h]) => {
            let parse = |s: &str| s.parse::<f32>().ok().filter(|v| (360.0..=4000.0).contains(v));
            let (Some(w), Some(h)) = (parse(w), parse(h)) else { return Err("size <w> <h>: logical pixels between 360 and 4000".into()) };
            let ui = app.window().ok_or("no window")?;
            ui.window().set_size(slint::LogicalSize::new(w, h));
            Ok(json!({ "width": w, "height": h }))
        }
        {%- if autostart %}
        ("autostart", [what @ ("on" | "off" | "query")]) => {
            if *what != "query" {
                app.set_autostart(*what == "on");
            }
            let (enabled, stale) = app.autostart_state().ok_or("autostart is not available")?;
            let name = if app.app_id() == meta::APP_ID { meta::DISPLAY_NAME } else { app.app_id() };
            Ok(json!({ "name": name, "enabled": enabled, "stale": stale, "command": app.autostart_command() }))
        }
        {%- endif %}
        {%- if tray %}
        ("close-to-tray", [on @ ("on" | "off")]) => {
            app.set_close_to_tray(*on == "on");
            Ok(json!({ "close_to_tray": app.settings().close_to_tray }))
        }
        {%- endif %}
        {%- if theme_editor %}
        ("editor", words) => editor(app, words),
        {%- endif %}
        _ => Err(format!("unknown or incomplete command '{cmd} {}'", words.join(" "))),
    }
}
{%- if theme_editor %}

/// `#3aa0ff` is a colour, `true` and `false` flags, a number a number, anything else text (an enum option, a name).
fn parse_value(s: &str) -> nuk::theme::edit::EditValue {
    use nuk::theme::edit::EditValue;
    if s.starts_with('#')
        && let Some(c) = nuk::theme::Rgba::parse(s)
    {
        return EditValue::Colour(c);
    }
    match s {
        "true" => EditValue::Bool(true),
        "false" => EditValue::Bool(false),
        _ => s.parse::<f64>().map_or_else(|_| EditValue::Text(s.to_string()), EditValue::Number),
    }
}

/// The editor model's calls, never through input events (the gallery's `demo-cmd theme-editor` subset).
fn editor(app: &Rc<App>, words: &[&str]) -> Result<Value, String> {
    use nuk::theme::edit::EditPhase;
    let ed = app.editor().ok_or("no theme editor (the store has no theme folder)")?;
    let state = |ed: &nuk::theme::edit::ThemeEditor| {
        let s = ed.state();
        json!({
            "open": s.open.as_ref().map(ToString::to_string).unwrap_or_default(),
            "name": s.name, "dirty": s.dirty, "can_save": s.can_save, "preview": s.preview, "editable": s.editable,
        })
    };
    match words {
        ["dup", id] => {
            let id = id.parse::<nuk::theme::ThemeId>().map_err(|e| e.to_string())?;
            let new = ed.duplicate(&id).map_err(|e| e.to_string())?;
            Ok(json!({ "id": new.to_string(), "state": state(&ed) }))
        }
        ["set", path, value @ ..] if !value.is_empty() => {
            ed.set(path, parse_value(&value.join(" ")), EditPhase::Commit).map_err(|e| e.to_string())?;
            Ok(state(&ed))
        }
        ["save"] => {
            ed.save().map_err(|e| e.to_string())?;
            Ok(state(&ed))
        }
        ["state"] => Ok(state(&ed)),
        _ => Err("editor: dup <id> | set <path> <value> | save | state".into()),
    }
}
{%- endif %}
