//! The theme editor page: one `nuk::theme::edit::ThemeEditor` for the gallery's store, attached to every window (the main
//! window and the compare window show the same editor state, each in its own theme). It works on the store's theme folder
//! (`--themes-dir` in a scripted run, so the owner's `%APPDATA%\dev.nuk.gallery\themes` is never written by a script; a
//! `--themes-dir` run also persists no selection).
//!
//! `demo-cmd theme-editor <command>` drives the editor model directly (never through input events), phase-4-themes-editor.md
//! 10.3:
//!
//! ```text
//! open <id>              open a theme as a draft (no dialog: this is the model call, not the click)
//! dup <id>               duplicate and open the copy; the result has the new id
//! set <path> <value>     a finished edit (kit.accent #3aa0ff | kit.radius.control 12 | kit.radius.pill true |
//!                        kit.window-backdrop acrylic | app.gap 4)
//! live <path> <value>    an edit on the way (coalesced: one apply at the end of the event-loop turn)
//! reset <path>           remove an override
//! undo | redo | save | revert
//! rename <name...>       change the name and save (the file is renamed with it)
//! delete <id>            delete a user theme and its file
//! ui-open <id> | ui-duplicate <id> | ui-delete <id>
//!                        what a click on the list or a button does: the component's own callbacks, which ask first (the
//!                        Unsaved dialog when the draft is dirty, the Delete dialog)
//! ui-answer <answer>     save | discard | cancel | delete: what a dialog button does
//! ui-reveal              what "Open the file in its folder" does (the component's `reveal-file` callback): the editor raises
//!                        `reveal` with the absolute path of the file; a quiet run logs `reveal-requested` (event `reveal-requested`,
//!                        field `path`) and never opens Explorer; a built-in has no file and raises nothing
//! use                    select the open theme (persisted unless `--themes-dir`)
//! preview on|off         the live preview switch
//! tab <tab>              colours | glass | layout | type | motion | app | check | issues (every window follows)
//! level <level>          shared | regular | thick | lite | clear | solid (the glass tab)
//! filter [text]          the filter field (empty: cleared)
//! state                  { open, name, dirty, overrides, issues, fails, can_undo, can_redo, preview, hash }
//! contrast               the failing pairs: { total, fails: [ids] }
//! file                   the saved text of the open theme: { path, text }
//! bench <n>              n finished edits of kit.accent, timed one by one: { p50_ms, p95_ms, max_ms }. Each includes the
//!                        compose, the resolve, the apply to every window that follows the preview, and the publish of the rows
//! ```
//!
//! Events (`events`, page `theme-editor`): from the store `applied`, `previewed`, `list-changed`, `fallback` (value: the
//! theme id); from the editor `opened`, `duplicated`, `saved`, `renamed` (`from>to`), `deleted`, `external-change`,
//! `reloaded`, `reveal`. A save through write-through reports exactly one `saved` and nothing from the store: the echo of
//! the watcher is dropped (phase-4-themes-editor.md 7.3).

use crate::app::App;
use crate::ui::{GalleryWindow, KitEditorIssue, KitEditorPair, KitEditorRow, KitEditorState, KitEditorTheme, KitThemeEditor, SelectOption};
use nuk::theme::contrast::PairKind;
use nuk::theme::edit::{EditPhase, EditValue, EditorEvent, MetaEdit, ThemeEditor};
use nuk::theme::{Rgba, ThemeEvent, ThemeId};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Instant;

nuk::theme_editor_glue!(GalleryWindow);

thread_local! {
    /// The one editor of the app (UI thread only).
    static EDITOR: RefCell<Option<ThemeEditor>> = const { RefCell::new(None) };
    /// The preview was on when the page was left: it comes back with the page.
    static RESTORE: Cell<bool> = const { Cell::new(false) };
}

fn editor() -> Option<ThemeEditor> {
    EDITOR.with(|e| e.borrow().clone())
}

/// Attach the editor to a window; the first window creates it and starts the reports.
pub(crate) fn wire(app: &Rc<App>, ui: &GalleryWindow) {
    let ed = match editor() {
        Some(ed) => ed,
        None => match ThemeEditor::new(app.store()) {
            Ok(ed) => {
                report(app, &ed);
                EDITOR.with(|e| *e.borrow_mut() = Some(ed.clone()));
                ed
            }
            Err(e) => {
                app.log("theme-editor-unavailable", json!({ "error": e.to_string() }));
                return;
            }
        },
    };
    ed.attach(ui);
}

/// Store and editor events become demo events.
fn report(app: &Rc<App>, ed: &ThemeEditor) {
    let weak = Rc::downgrade(app);
    ed.on_event({
        let weak = weak.clone();
        move |ev| {
            let Some(app) = weak.upgrade() else { return };
            let (name, value) = match ev {
                EditorEvent::Opened(id) => ("opened", id.to_string()),
                EditorEvent::Saved { id, .. } => ("saved", id.to_string()),
                EditorEvent::Duplicated(id) => ("duplicated", id.to_string()),
                EditorEvent::Renamed { from, to } => ("renamed", format!("{from}>{to}")),
                EditorEvent::Deleted(id) => ("deleted", id.to_string()),
                EditorEvent::ExternalChange(id) => ("external-change", id.to_string()),
                EditorEvent::Reloaded(id) => ("reloaded", id.to_string()),
                EditorEvent::Reveal(p) => {
                    reveal(&app, p);
                    ("reveal", p.display().to_string())
                }
            };
            app.demo_event("theme-editor", name, &value);
        }
    });
    app.store().on_changed(move |ev| {
        let Some(app) = weak.upgrade() else { return };
        let (name, value) = match ev {
            ThemeEvent::Applied { id, .. } => ("applied", id.to_string()),
            ThemeEvent::Previewed { id, .. } => ("previewed", id.to_string()),
            ThemeEvent::ListChanged => ("list-changed", String::new()),
            ThemeEvent::Fallback { wanted, .. } => ("fallback", wanted.to_string()),
            _ => return,
        };
        app.demo_event("theme-editor", name, &value);
    });
}

/// "Open the file in its folder": the editor raises the event with an absolute path and the app decides (`nuk` cannot open
/// Explorer). Explorer takes the foreground, so a quiet or test-control run only logs `reveal-requested`.
fn reveal(app: &Rc<App>, path: &std::path::Path) {
    if app.quiet() {
        app.log("reveal-requested", json!({ "path": path.display().to_string() }));
        app.set_status(format!("reveal {}: off in quiet mode", path.display()));
        return;
    }
    if let Err(e) = nuk_shell::dialogs::reveal_in_explorer(path) {
        app.set_status(format!("cannot show {}: {e}", path.display()));
    }
}

/// The page changed (`App::show_page`): the live preview restyles the whole app, so it stays on this page only.
pub(crate) fn on_page(page: &str) {
    let Some(ed) = editor() else { return };
    if page == "theme-editor" {
        if RESTORE.take() {
            ed.set_preview(true);
        }
    } else if ed.state().preview {
        RESTORE.set(true);
        ed.set_preview(false);
    }
}

fn parse_id(s: &str) -> Result<ThemeId, String> {
    s.parse::<ThemeId>().map_err(|e| e.to_string())
}

/// `#3aa0ff` is a colour, `true` and `false` flags, a number a number, anything else text (an enum option, a name).
fn parse_value(s: &str) -> EditValue {
    if s.starts_with('#')
        && let Some(c) = Rgba::parse(s)
    {
        return EditValue::Colour(c);
    }
    match s {
        "true" => EditValue::Bool(true),
        "false" => EditValue::Bool(false),
        _ => s.parse::<f64>().map_or_else(|_| EditValue::Text(s.to_string()), EditValue::Number),
    }
}

fn fails(ed: &ThemeEditor) -> usize {
    ed.contrast().iter().filter(|p| !p.pass && p.kind != PairKind::Advisory).count()
}

fn hash_of(text: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn state_json(ed: &ThemeEditor) -> Value {
    let s = ed.state();
    json!({
        "open": s.open.as_ref().map(ToString::to_string).unwrap_or_default(),
        "name": s.name, "dirty": s.dirty, "overrides": s.overrides, "issues": ed.issues().len(), "fails": fails(ed),
        "can_undo": s.can_undo, "can_redo": s.can_redo, "can_save": s.can_save, "preview": s.preview, "editable": s.editable,
        "hash": hash_of(&ed.draft_json().unwrap_or_default()),
    })
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

/// `demo-cmd theme-editor <command>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let ed = editor().ok_or("theme-editor: no editor (the store has no theme folder)")?;
    let e = |err: nuk::theme::edit::EditError| err.to_string();
    match args {
        ["open", id] => {
            ed.open(&parse_id(id)?).map_err(e)?;
            Ok(state_json(&ed))
        }
        ["dup", id] => {
            let new = ed.duplicate(&parse_id(id)?).map_err(e)?;
            Ok(json!({ "id": new.to_string(), "state": state_json(&ed) }))
        }
        [which @ ("set" | "live"), path, value @ ..] if !value.is_empty() => {
            let phase = if *which == "set" { EditPhase::Commit } else { EditPhase::Live };
            ed.set(path, parse_value(&value.join(" ")), phase).map_err(e)?;
            Ok(state_json(&ed))
        }
        ["reset", path] => {
            ed.reset(path).map_err(e)?;
            Ok(state_json(&ed))
        }
        ["undo"] => Ok(json!({ "did": ed.undo(), "state": state_json(&ed) })),
        ["redo"] => Ok(json!({ "did": ed.redo(), "state": state_json(&ed) })),
        ["save"] => {
            ed.save().map_err(e)?;
            Ok(state_json(&ed))
        }
        ["revert"] => {
            ed.revert().map_err(e)?;
            Ok(state_json(&ed))
        }
        ["rename", name @ ..] if !name.is_empty() => {
            ed.set_meta(MetaEdit::Name(name.join(" "))).map_err(e)?;
            ed.save().map_err(e)?;
            Ok(state_json(&ed))
        }
        ["delete", id] => {
            ed.delete(&parse_id(id)?).map_err(e)?;
            Ok(state_json(&ed))
        }
        ["use"] => {
            ed.use_theme().map_err(|err| err.to_string())?;
            Ok(state_json(&ed))
        }
        ["preview", on @ ("on" | "off")] => {
            ed.set_preview(*on == "on");
            Ok(state_json(&ed))
        }
        [which @ ("tab" | "level"), value] => {
            let ui = app.main_window().ok_or("no main window")?;
            let g = ui.global::<KitThemeEditor>();
            if *which == "tab" {
                g.set_tab((*value).into());
            } else {
                g.set_level((*value).into());
            }
            // The same callback the tabs call; the model sends the view back to every window.
            g.invoke_view_changed();
            Ok(json!({ "tab": g.get_tab().as_str(), "level": g.get_level().as_str(), "rows": slint::Model::row_count(&g.get_rows()) }))
        }
        // What a click does: the callbacks of the Slint component, which ask (the Unsaved and Delete dialogs) before they act.
        [which @ ("ui-open" | "ui-duplicate" | "ui-delete" | "ui-answer"), arg] => {
            let ui = app.main_window().ok_or("no main window")?;
            let g = ui.global::<KitThemeEditor>();
            match *which {
                "ui-open" => g.invoke_open((*arg).into()),
                "ui-duplicate" => g.invoke_duplicate((*arg).into()),
                "ui-delete" => g.invoke_delete((*arg).into()),
                _ => g.invoke_dialog_answer((*arg).into()),
            }
            Ok(json!({ "dialog": g.get_state().dialog.as_str(), "state": state_json(&ed) }))
        }
        // What a click on "Open the file in its folder" does: the component's callback. A quiet run logs `reveal-requested <path>`
        // (no Explorer); a built-in raises nothing.
        ["ui-reveal"] => {
            let ui = app.main_window().ok_or("no main window")?;
            let g = ui.global::<KitThemeEditor>();
            let st = g.get_state();
            let (has_file, banner_file) = (st.has_file, st.banner_file);
            g.invoke_reveal_file();
            Ok(json!({ "has_file": has_file, "banner_file": banner_file, "state": state_json(&ed) }))
        }
        // The filter field: `filter accent` shows only the rows whose path has "accent"; `filter` alone clears it.
        ["filter", text @ ..] => {
            let ui = app.main_window().ok_or("no main window")?;
            let g = ui.global::<KitThemeEditor>();
            g.set_filter(text.join(" ").into());
            g.invoke_view_changed();
            Ok(json!({ "filter": g.get_filter().as_str(), "rows": slint::Model::row_count(&g.get_rows()) }))
        }
        ["state"] => Ok(state_json(&ed)),
        ["contrast"] => {
            let all = ed.contrast();
            let failing: Vec<&str> = all.iter().filter(|p| !p.pass && p.kind != PairKind::Advisory).map(|p| p.id).collect();
            Ok(json!({ "total": all.len(), "fails": failing }))
        }
        ["file"] => {
            let open = ed.state().open.ok_or("no theme is open")?;
            if open.is_builtin() {
                return Err("a built-in theme has no file".into());
            }
            let dir = app.store().user_dir().ok_or("no theme folder")?;
            let path = dir.join(format!("{}.json", open.stem()));
            let text = std::fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
            Ok(json!({ "path": path.display().to_string(), "text": text }))
        }
        ["bench", n] => {
            let n: u32 = n.parse().map_err(|_| format!("bench: '{n}' is not a count"))?;
            if !ed.state().editable {
                return Err("bench needs an editable draft: dup a built-in first".into());
            }
            let mut times = Vec::new();
            for i in 0..n {
                let c = Rgba { r: (i * 7 % 256) as u8, g: (i * 13 % 256) as u8, b: (i * 29 % 256) as u8, a: 255 };
                let t0 = Instant::now();
                ed.set("kit.accent", EditValue::Colour(c), EditPhase::Commit).map_err(e)?;
                times.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            Ok(json!({
                "n": n, "p50_ms": percentile(&times, 0.5), "p95_ms": percentile(&times, 0.95), "max_ms": times.last().copied().unwrap_or(0.0),
                "preview": ed.state().preview,
            }))
        }
        _ => Err("theme-editor: demo-cmd theme-editor open <id> | dup <id> | set <path> <value> | live <path> <value> | reset <path> | undo | redo | save | revert | rename <name> | delete <id> | ui-reveal | use | preview on|off | tab <tab> | level <level> | state | contrast | file | bench <n>".into()),
    }
}
