//! The live demos of the pages (phase-3-widgets.md section 8.3). One module per page, written once by WP1 so that a
//! work package edits only its own file: `wire` connects the page's callbacks into a window, `command` answers
//! `demo-cmd <page> <args>` of the control channel. A demo reports what happened with `App::demo_event`, which the
//! `events` command reads.

use crate::app::App;
use crate::ui::GalleryWindow;
use serde_json::Value;
use std::rc::Rc;

pub(crate) mod banner;
pub(crate) mod button;
pub(crate) mod card;
pub(crate) mod checkbox;
pub(crate) mod color_field;
pub(crate) mod dialog;
pub(crate) mod drawer;
pub(crate) mod form;
pub(crate) mod glass;
pub(crate) mod icon;
pub(crate) mod menu;
pub(crate) mod meter;
pub(crate) mod popover;
pub(crate) mod radio;
pub(crate) mod reorder_list;
pub(crate) mod search_field;
pub(crate) mod segmented;
pub(crate) mod select;
pub(crate) mod settings;
pub(crate) mod sheet;
pub(crate) mod sidebar;
pub(crate) mod slider;
pub(crate) mod switch;
pub(crate) mod tabs;
pub(crate) mod text_field;
pub(crate) mod theme_editor;
pub(crate) mod title_bar;
pub(crate) mod toast;
pub(crate) mod tooltip;
pub(crate) mod toggle_row;
pub(crate) mod typical;
pub(crate) mod typography;

/// Wire every demo into a window (the main window and, in compare mode, the second one).
pub(crate) fn wire(app: &Rc<App>, ui: &GalleryWindow) {
    glass::wire(app, ui);
    typography::wire(app, ui);
    form::wire(app, ui);
    icon::wire(app, ui);
    button::wire(app, ui);
    switch::wire(app, ui);
    checkbox::wire(app, ui);
    radio::wire(app, ui);
    search_field::wire(app, ui);
    toggle_row::wire(app, ui);
    slider::wire(app, ui);
    select::wire(app, ui);
    popover::wire(app, ui);
    menu::wire(app, ui);
    toast::wire(app, ui);
    sheet::wire(app, ui);
    tooltip::wire(app, ui);
    card::wire(app, ui);
    banner::wire(app, ui);
    dialog::wire(app, ui);
    title_bar::wire(app, ui);
    sidebar::wire(app, ui);
    meter::wire(app, ui);
    text_field::wire(app, ui);
    segmented::wire(app, ui);
    tabs::wire(app, ui);
    drawer::wire(app, ui);
    reorder_list::wire(app, ui);
    color_field::wire(app, ui);
    theme_editor::wire(app, ui);
    typical::wire(app, ui);
    settings::wire(app, ui);
}

/// `demo-cmd <page> <args>`: the page's own commands. `page` is a registered page id.
pub(crate) fn command(app: &Rc<App>, page: &str, args: &[&str]) -> Result<Value, String> {
    match page {
        "glass" => glass::command(app, args),
        "icon" => icon::command(app, args),
        "button" => button::command(app, args),
        "switch" => switch::command(app, args),
        "toggle-row" => toggle_row::command(app, args),
        "slider" => slider::command(app, args),
        "select" => select::command(app, args),
        "popover" => popover::command(app, args),
        "menu" => menu::command(app, args),
        "toast" => toast::command(app, args),
        "card" => card::command(app, args),
        "banner" => banner::command(app, args),
        "dialog" => dialog::command(app, args),
        "title-bar" => title_bar::command(app, args),
        "meter" => meter::command(app, args),
        "text-field" => text_field::command(app, args),
        "segmented" => segmented::command(app, args),
        "tabs" => tabs::command(app, args),
        "drawer" => drawer::command(app, args),
        "reorder-list" => reorder_list::command(app, args),
        "color-field" => color_field::command(app, args),
        "theme-editor" => theme_editor::command(app, args),
        "typical" => typical::command(app, args),
        "type" => typography::command(app, args),
        "form" => form::command(app, args),
        "checkbox" => checkbox::command(app, args),
        "radio" => radio::command(app, args),
        "search-field" => search_field::command(app, args),
        "sheet" => sheet::command(app, args),
        "sidebar" => sidebar::command(app, args),
        "tooltip" => tooltip::command(app, args),
        "settings" => settings::command(app, args),
        other => Err(format!("page '{other}' has no demo commands")),
    }
}

#[cfg(test)]
mod tests {
    /// Every registered page is dispatched (a page that is not would answer with the "no demo commands" text).
    #[test]
    fn every_widget_page_has_a_demo_module() {
        for (id, _, _, _) in crate::pages::PAGES {
            if matches!(*id, "themes" | "tokens" | "shell") {
                continue; // the Phase 2 pages have no demo
            }
            let src = include_str!("mod.rs");
            assert!(src.contains(&format!("\"{id}\" =>")), "demo::command does not dispatch the page '{id}'");
        }
    }
}
