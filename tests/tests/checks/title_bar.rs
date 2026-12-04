//! P4 (Phase 2, moved here unchanged): the title bar's caption buttons through the accessibility tree.
//! TB1 to TB3 (Phase 3, WP5): the role and name of the bar, the actions and settings popover in its slot, and the
//! caption button geometry that Rust's `HTMAXBUTTON` hit test relies on.
//! HIG redesign WP4: TB2 also reads the regions of the unified bar (sidebar header, toolbar group, spacer), TB3 stays as it was and
//! now runs with the header and the toolbar around the buttons, TB4 is the sidebar toggle and the caption buttons through it; SB1 to
//! SB7 are the Sidebar, on the same probe because it is the window layout the two share (`p-title-bar.slint`).

use super::{Check, Entry, advance, click_at, ensure, find, find_role, key, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{ProbeWindow, TitleBarProbe, WindowChrome};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton};

pub fn checks() -> Vec<Entry> {
    vec![
        ("P4", "title bar via accessibility", p4_title_bar),
        ("TB1", "role window-title-bar named by the title", tb1_role),
        ("TB2", "the actions and the settings popover work in the slot; the regions: header, toggle, a centred group", tb2_slot),
        ("TB3", "caption buttons: full height, 46 wide, flush top-right, in order", tb3_geometry),
        ("TB4", "the sidebar toggle calls toggle-sidebar and the header follows; the caption buttons do not move", tb4_toggle),
        ("TB5", "TB3 and TB4 again at 500 px with the docked sidebar open and a long title and page title", tb5_narrow_long_title),
        ("SB1", "Up, Down, Home and End move and select; selected once per change; no wrap; a click selects", sb1_selection),
        ("SB2", "one Tab stop: the current row (the first when none is); Tab leaves, Shift+Tab comes back to it", sb2_tab_stop),
        ("SB3", "sections: a header above the first row of a named section, none for the unnamed one; rows are 28 high and inset 8", sb3_sections),
        ("SB4", "roles: list named Sidebar, list-item with selected, index and count", sb4_roles),
        ("SB5", "overlay: opens with the focus in the list, Escape and a press on the scrim ask to close, the focus goes back", sb5_overlay),
        ("SB6", "a badge is the row's description and is drawn", sb6_badge),
        ("SB7", "a docked sidebar collapses to 0 and leaves the tree and the Tab order; it opens again", sb7_collapse),
        ("SB8", "an open overlay traps Tab and Shift+Tab: the focus stays on its row, the overlay stays open, Escape still closes it", sb8_overlay_tab_trap),
        ("SB9", "an overlay closed with Escape gives the focus back to the TitleBar's toggle (toggle-focus-id)", sb9_overlay_returns_to_toggle),
    ]
}

fn probe() -> Result<TitleBarProbe, String> {
    let ui = TitleBarProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// TB1: the bar's role is window-title-bar and its name is the title; the caption buttons are still found by name inside it.
fn tb1_role() -> Check {
    let ui = probe()?;
    // the title's own Text has the same label, so the bar is found by its role
    let bar = find_role(&ui, testing::AccessibleRole::WindowTitleBar).ok_or("no element with the role window-title-bar")?;
    ensure(bar.accessible_label().as_deref() == Some("Probe title"), || format!("label {:?}", bar.accessible_label()))?;
    // the title is the bar's name; the visible Text is not a second node that a screen reader reads again
    let named = testing::ElementQuery::from_root(&ui).match_accessible_label("Probe title").find_all().len();
    ensure(named == 1, || format!("{named} accessible nodes carry the title; the bar alone should"))?;
    for name in ["Minimize", "Maximize", "Close"] {
        let b = find(&ui, name).ok_or_else(|| format!("no {name} button"))?;
        ensure(b.accessible_role() == Some(testing::AccessibleRole::Button), || format!("{name}: role {:?}", b.accessible_role()))?;
    }
    Ok(())
}

/// TB2: a kit Button in the actions slot is clicked; the Settings button opens its Popover under the title bar; a button
/// inside the popover is clicked; Escape closes it and the focus is back on Settings.
fn tb2_slot() -> Check {
    let ui = probe()?;
    find(&ui, "Preview").ok_or("no Preview button in the slot")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_preview_clicks() == 1, || format!("Preview clicks {}", ui.get_preview_clicks()))?;

    let settings = find(&ui, "Settings").ok_or("no Settings button")?;
    settings.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_pop_open(), || "the Settings button did not open the popover".into())?;
    let panel = find(&ui, "Settings panel").ok_or("the popover panel is not in the accessibility tree")?;
    ensure(panel.accessible_role() == Some(testing::AccessibleRole::Groupbox), || format!("panel role {:?}", panel.accessible_role()))?;
    find(&ui, "Inside").ok_or("no button inside the popover")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_panel_clicks() == 1, || "a button inside the popover was not clicked".into())?;
    ensure(ui.get_pop_open(), || "a click inside closed the popover".into())?;

    key(&ui, Key::Escape);
    settle();
    ensure(!ui.get_pop_open(), || "Escape did not close the popover".into())?;
    ensure(ui.get_settings_focus(), || "the focus did not return to the Settings button".into())?;

    // The regions of the unified bar: the sidebar header is as wide as the docked sidebar (220) and the toolbar starts there; the
    // toggle is the toolbar's first item; a ToolbarGroup is a 66 px wide group (two 28 px buttons, a 2 px gap, 4 px padding) whose
    // buttons sit centred in the 48 px bar.
    let bar = find_role(&ui, testing::AccessibleRole::WindowTitleBar).ok_or("no title bar")?;
    ensure(bar.accessible_description().as_deref() == Some("Chain"), || format!("the bar's description {:?}", bar.accessible_description()))?;
    ensure(near(ui.get_header_width(), 220.0) && near(ui.get_toolbar_x(), 220.0), || {
        format!("sidebar header {} and toolbar start {}, expected 220", ui.get_header_width(), ui.get_toolbar_x())
    })?;
    let toggle = find(&ui, "Toggle Sidebar").ok_or("no sidebar toggle")?;
    let (tp, ts) = (toggle.absolute_position(), toggle.size());
    ensure(tp.x >= 220.0 && near(tp.y + ts.height / 2.0, 24.0), || format!("the toggle is at {tp:?} {ts:?}, expected right of the header, centred"))?;
    let group = find(&ui, "Edit").ok_or("no toolbar group named Edit")?;
    ensure(group.accessible_role() == Some(testing::AccessibleRole::Groupbox), || format!("group role {:?}", group.accessible_role()))?;
    ensure(near(group.size().width, 66.0), || format!("the group is {} wide, expected 66", group.size().width))?;
    let undo = find(&ui, "Undo").ok_or("no Undo button in the group")?;
    let (up, us) = (undo.absolute_position(), undo.size());
    ensure(near(us.height, 28.0) && near(up.y, 10.0), || format!("Undo is at {up:?} {us:?}, expected 28 high at y 10"))?;
    ensure(up.x > tp.x + ts.width, || "the group is not after the toggle".into())?;
    undo.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_undo_clicks() == 1, || "a button in a ToolbarGroup was not clicked".into())
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// TB3: Rust's hit test of the maximize button (`nuk-shell` `chrome/hit_test.rs`) assumes three caption buttons, each
/// `size.caption-button` (46) wide and `size.titlebar` (48) high, flush at the top-right in the order minimize, maximize,
/// close. The v2 title bar (restyled buttons, a sidebar header and a toolbar around them) must not move them.
fn tb3_geometry() -> Check {
    let ui = probe()?;
    caption_geometry(&ui)
}

/// The three caption buttons are 46 x 48, flush top-right, in order (the contract of the Rust hit test).
fn caption_geometry(ui: &TitleBarProbe) -> Check {
    let width = ui.get_bar_width();
    let bar_h = ui.get_bar_height();
    ensure((bar_h - 48.0).abs() < 0.5, || format!("title bar height {bar_h}, expected 48"))?;
    for (name, slot) in [("Minimize", 3.0), ("Maximize", 2.0), ("Close", 1.0)] {
        let b = find(ui, name).ok_or_else(|| format!("no {name} button"))?;
        let (p, s) = (b.absolute_position(), b.size());
        ensure(near(s.width, 46.0) && near(s.height, bar_h), || format!("{name}: size {s:?}, expected 46 x {bar_h}"))?;
        ensure(near(p.x, width - 46.0 * slot) && near(p.y, 0.0), || format!("{name}: at {p:?}, expected ({}, 0)", width - 46.0 * slot))?;
    }
    Ok(())
}

/// TB4: the toggle calls `toggle-sidebar` once per press; the app hides the docked sidebar, the header runs to 0 and the toolbar
/// (and the toggle) move to the left edge; a second press brings it back; the caption buttons stay where Rust's hit test expects
/// them throughout, and keep their names.
fn tb4_toggle() -> Check {
    let ui = probe()?;
    toggle_and_caption(&ui)
}

/// TB5: TB3 and TB4 at the window's minimum width (500 px) with the docked sidebar open (the header takes 220) and a long app
/// name and page title: the toolbar has about 140 px of room, and the caption buttons must still be flush top-right and 46 wide,
/// and the toggle must still be inside the bar, left of them.
fn tb5_narrow_long_title() -> Check {
    let ui = probe()?;
    ui.window().set_size(slint::LogicalSize::new(500.0, 400.0));
    ui.set_app_title("A rather long application name that does not fit the header".into());
    ui.set_page_name("A very long page title that has no room in a 500 px window at all".into());
    settle();
    advance(20);
    ensure(near(ui.get_bar_width(), 500.0), || format!("the bar is {} wide, expected 500", ui.get_bar_width()))?;
    ensure(near(ui.get_header_width(), 220.0), || format!("the docked sidebar is {} wide, expected 220", ui.get_header_width()))?;
    caption_geometry(&ui)?;
    let toggle = find(&ui, "Toggle Sidebar").ok_or("no sidebar toggle at 500 px")?;
    let (p, s) = (toggle.absolute_position(), toggle.size());
    ensure(p.x >= 220.0 && p.x + s.width <= 500.0 - 3.0 * 46.0 + 0.5, || format!("the toggle is at {p:?} {s:?}, expected inside the bar, left of the caption buttons"))?;
    toggle_and_caption(&ui)
}

/// The body of TB4 (also run by TB5): the toggle and the caption buttons through it.
fn toggle_and_caption(ui: &TitleBarProbe) -> Check {
    let toggle = find(ui, "Toggle Sidebar").ok_or("no sidebar toggle")?;
    ensure(toggle.accessible_role() == Some(testing::AccessibleRole::Button), || format!("toggle role {:?}", toggle.accessible_role()))?;
    toggle.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_toggles() == 1 && !ui.get_sidebar_open(), || format!("toggles {}, open {}", ui.get_toggles(), ui.get_sidebar_open()))?;
    advance(600);
    ensure(near(ui.get_header_width(), 0.0) && near(ui.get_toolbar_x(), 0.0), || format!("header {} after closing, expected 0", ui.get_header_width()))?;
    let moved = find(ui, "Toggle Sidebar").ok_or("no toggle after closing")?.absolute_position();
    ensure(moved.x < 50.0, || format!("the toggle is at {moved:?} with no header, expected at the left edge"))?;
    caption_geometry(ui)?;
    find(ui, "Toggle Sidebar").ok_or("no toggle")?.invoke_accessible_default_action();
    settle();
    advance(600);
    ensure(ui.get_toggles() == 2 && ui.get_sidebar_open() && near(ui.get_header_width(), 220.0), || {
        format!("toggles {}, open {}, header {}", ui.get_toggles(), ui.get_sidebar_open(), ui.get_header_width())
    })?;
    caption_geometry(ui)?;
    for name in ["Minimize", "Maximize", "Close"] {
        let b = find(ui, name).ok_or_else(|| format!("no {name} button"))?;
        ensure(b.accessible_role() == Some(testing::AccessibleRole::Button), || format!("{name}: role {:?}", b.accessible_role()))?;
    }
    Ok(())
}

fn row(ui: &TitleBarProbe, label: &str) -> Result<testing::ElementHandle, String> {
    testing::ElementQuery::from_root(ui)
        .match_accessible_label(label)
        .match_accessible_role(testing::AccessibleRole::ListItem)
        .find_first()
        .ok_or_else(|| format!("no sidebar row named {label:?}"))
}

fn focus_sidebar(ui: &TitleBarProbe) -> Check {
    ui.invoke_focus_sidebar();
    advance(20);
    ensure(ui.get_sb_focus(), || "focus() on the sidebar did not reach a row".into())
}

/// SB1: Up and Down move the focus and select the row at once (`selected` once per change, `current` follows), Home and End go
/// to the ends, nothing wraps; a click selects and focuses; pressing the row that is current again does not call `selected`.
fn sb1_selection() -> Check {
    let ui = probe()?;
    focus_sidebar(&ui)?;
    ensure(ui.get_sb_focused() == 0 && ui.get_nav() == "chain" && ui.get_selections() == 0, || {
        format!("focus() landed on row {}, current {:?}, selections {}", ui.get_sb_focused(), ui.get_nav(), ui.get_selections())
    })?;
    let step = |k: Key, id: &str, index: i32, count: i32| -> Check {
        key(&ui, k);
        advance(20);
        ensure(ui.get_nav() == id && ui.get_sb_focused() == index && ui.get_selections() == count, || {
            format!("{k:?}: current {:?} focused {} selections {}, expected {id:?} {index} {count}", ui.get_nav(), ui.get_sb_focused(), ui.get_selections())
        })
    };
    step(Key::DownArrow, "devices", 1, 1)?;
    ensure(ui.get_last_selected() == "devices", || format!("selected(id) said {:?}", ui.get_last_selected()))?;
    step(Key::DownArrow, "log", 2, 2)?;
    step(Key::DownArrow, "prefs", 3, 3)?;
    step(Key::DownArrow, "prefs", 3, 3)?; // no wrap
    step(Key::UpArrow, "log", 2, 4)?;
    step(Key::Home, "chain", 0, 5)?;
    step(Key::UpArrow, "chain", 0, 5)?; // no wrap
    step(Key::End, "prefs", 3, 6)?;
    // Enter on the current row selects nothing new
    key(&ui, Key::Return);
    advance(20);
    ensure(ui.get_selections() == 6, || "Enter on the current row called selected again".into())?;
    // a click selects and focuses
    row(&ui, "Devices")?.mock_single_click(PointerEventButton::Left);
    advance(20);
    ensure(ui.get_nav() == "devices" && ui.get_sb_focused() == 1 && ui.get_selections() == 7, || {
        format!("click: current {:?} focused {} selections {}", ui.get_nav(), ui.get_sb_focused(), ui.get_selections())
    })?;
    // the app can set `current`; no `selected` then
    ui.set_nav("log".into());
    settle();
    ensure(ui.get_selections() == 7, || "setting current from code called selected".into())
}

/// SB2: the list is one Tab stop, the current row. Tab from the toolbar's last control lands on it, the next Tab leaves for the
/// content (not the next row), Shift+Tab comes back to the current row; with `current` naming no row the first row is the stop.
fn sb2_tab_stop() -> Check {
    let ui = probe()?;
    ui.set_nav("log".into());
    settle();
    ui.invoke_focus_settings();
    settle();
    ensure(ui.get_settings_focus(), || "setup: the Settings button did not take the focus".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_sb_focused() == 2, || format!("Tab entered the list at row {}, expected the current row (2)", ui.get_sb_focused()))?;
    ensure(ui.get_nav() == "log" && ui.get_selections() == 0, || "entering the list by Tab changed the selection".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_sb_focus() && ui.get_after_focus(), || format!("Tab did not leave the list: list {} after {}", ui.get_sb_focus(), ui.get_after_focus()))?;
    key(&ui, Key::Backtab);
    settle();
    ensure(ui.get_sb_focused() == 2, || format!("Shift+Tab came back to row {}, expected 2", ui.get_sb_focused()))?;

    // `current` names no row: the list is still reachable, at its first row, and focus() lands there too
    ui.set_nav("".into());
    settle();
    ui.invoke_focus_settings();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_sb_focused() == 0, || format!("current matches no row: Tab entered at row {}, expected the first", ui.get_sb_focused()))?;
    ensure(ui.get_nav() == "", || "the first row was selected by being entered".into())?;
    ui.invoke_focus_after();
    settle();
    ui.invoke_focus_sidebar();
    advance(20);
    ensure(ui.get_sb_focused() == 0, || format!("focus() landed on row {}", ui.get_sb_focused()))?;
    // an arrow key then chooses a real row
    key(&ui, Key::DownArrow);
    advance(20);
    ensure(ui.get_nav() == "devices" && ui.get_sb_focused() == 1, || format!("Down from the first row: current {:?} focused {}", ui.get_nav(), ui.get_sb_focused()))
}

/// SB3: the unnamed first section has no header (the first row sits 8 px under the bar), the "App" section has one above its first
/// row; rows are `size.row` (28) high with no gap, and inset 8 px from the sidebar's edges (so 204 wide in 220).
fn sb3_sections() -> Check {
    let ui = probe()?;
    let pos = |label: &str| -> Result<(testing::ElementHandle, f32), String> {
        let r = row(&ui, label)?;
        let y = r.absolute_position().y;
        Ok((r, y))
    };
    let (chain, y0) = pos("Chain")?;
    let (_, y1) = pos("Devices")?;
    let (_, y2) = pos("Log")?;
    let (prefs, y3) = pos("Preferences")?;
    ensure(near(y0, 48.0 + 8.0), || format!("the first row is at y {y0}, expected 56 (under the bar, 8 px padding, no header)"))?;
    ensure(near(y1 - y0, 28.0) && near(y2 - y1, 28.0), || format!("row pitch {} and {}, expected 28", y1 - y0, y2 - y1))?;
    ensure(near(chain.size().height, 28.0) && near(chain.size().width, 204.0) && near(chain.absolute_position().x, 8.0), || {
        format!("a row is {:?} at x {}, expected 204 x 28 at x 8", chain.size(), chain.absolute_position().x)
    })?;
    let head = testing::ElementQuery::from_root(&ui)
        .match_accessible_label("App")
        .find_first()
        .ok_or("no section header text \"App\"")?;
    let hy = head.absolute_position().y;
    ensure(hy > y2 + 28.0 && hy + head.size().height <= y3, || format!("the header is at y {hy}, expected between the Log row's end ({}) and the Preferences row ({y3})", y2 + 28.0))?;
    ensure(y3 - y2 >= 28.0 + 20.0, || format!("the section header takes {} px above its first row, expected at least 20", y3 - y2 - 28.0))?;
    ensure(near(prefs.size().height, 28.0), || "rows after a header are 28 high".into())
}

/// SB4: the list is a `list` named Sidebar; a row is a `list-item` named by its label, selectable, `item-selected` for the current one
/// only, with its index and the count of all rows (the header is not counted).
fn sb4_roles() -> Check {
    let ui = probe()?;
    let list = find(&ui, "Sidebar").ok_or("no element named Sidebar")?;
    ensure(list.accessible_role() == Some(testing::AccessibleRole::List), || format!("list role {:?}", list.accessible_role()))?;
    for (i, name) in ["Chain", "Devices", "Log", "Preferences"].iter().enumerate() {
        let r = row(&ui, name)?;
        ensure(r.accessible_item_selectable() == Some(true), || format!("{name}: not selectable"))?;
        ensure(r.accessible_item_selected() == Some(i == 0), || format!("{name}: selected {:?}", r.accessible_item_selected()))?;
        ensure(r.accessible_item_index() == Some(i) && r.accessible_item_count() == Some(4), || {
            format!("{name}: index {:?} count {:?}", r.accessible_item_index(), r.accessible_item_count())
        })?;
    }
    row(&ui, "Log")?.invoke_accessible_default_action();
    advance(20);
    ensure(ui.get_nav() == "log" && ui.get_last_selected() == "log" && ui.get_selections() == 1, || {
        format!("default action: current {:?} selections {}", ui.get_nav(), ui.get_selections())
    })?;
    ensure(row(&ui, "Log")?.accessible_item_selected() == Some(true) && row(&ui, "Chain")?.accessible_item_selected() == Some(false), || {
        "the selected state did not follow".into()
    })
}

/// Opens the overlay and lets it slide in: the timer that starts the slide fires first, then the slide runs.
fn open_overlay(ui: &TitleBarProbe) {
    ui.set_menu_open(true);
    settle();
    advance(20);
    advance(600);
}

/// SB5: a narrow window uses the overlay: it opens with the focus on the current row, a press on the panel's own space stays, Escape
/// and a press on the scrim call `dismissed` (the app closes it), and the focus goes back to the opener.
fn sb5_overlay() -> Check {
    let ui = probe()?;
    ui.set_narrow(true);
    settle();
    advance(600);
    ensure(near(ui.get_header_width(), 0.0) && near(ui.get_content_x(), 0.0), || {
        format!("narrow: header {} content x {}, expected 0 (the docked sidebar is hidden)", ui.get_header_width(), ui.get_content_x())
    })?;
    ensure(find(&ui, "Chain").is_none(), || "a closed sidebar is in the tree".into())?;
    ui.invoke_focus_settings();
    settle();
    open_overlay(&ui);
    ensure(row(&ui, "Chain").is_ok(), || "the open overlay has no rows".into())?;
    ensure(near(row(&ui, "Chain")?.absolute_position().x, 8.0), || "the overlay panel did not slide to the leading edge".into())?;
    ensure(ui.get_menu_focus() && ui.get_menu_focused() == 0, || format!("the overlay took the focus: {} row {}", ui.get_menu_focus(), ui.get_menu_focused()))?;
    ensure(near(ui.get_header_width(), 0.0), || "an overlay takes no room".into())?;
    // the panel's own space (below the rows) is not the scrim
    click_at(&ui, 100.0, 380.0);
    settle();
    ensure(ui.get_dismissals() == 0 && ui.get_menu_open(), || "a press on the panel closed the overlay".into())?;
    // Escape
    key(&ui, Key::Escape);
    advance(50);
    ensure(ui.get_dismissals() == 1 && !ui.get_menu_open(), || format!("Escape: dismissals {} open {}", ui.get_dismissals(), ui.get_menu_open()))?;
    ensure(ui.get_settings_focus() && !ui.get_menu_focus(), || "the focus did not go back to the opener".into())?;
    ensure(find(&ui, "Chain").is_none(), || "a closed overlay is in the tree".into())?;
    // the scrim
    open_overlay(&ui);
    click_at(&ui, 700.0, 200.0);
    advance(50);
    ensure(ui.get_dismissals() == 2 && !ui.get_menu_open(), || format!("scrim: dismissals {} open {}", ui.get_dismissals(), ui.get_menu_open()))?;
    // a row chosen in the overlay selects
    open_overlay(&ui);
    row(&ui, "Devices")?.mock_single_click(PointerEventButton::Left);
    advance(20);
    ensure(ui.get_nav() == "devices" && ui.get_selections() == 1, || format!("a click in the overlay: current {:?} selections {}", ui.get_nav(), ui.get_selections()))
}

/// SB6: a badge is the row's accessible description; a row without one has none.
fn sb6_badge() -> Check {
    let ui = probe()?;
    let chain = row(&ui, "Chain")?;
    ensure(chain.accessible_description().as_deref() == Some("4"), || format!("the badge: description {:?}", chain.accessible_description()))?;
    let devices = row(&ui, "Devices")?;
    ensure(devices.accessible_description().as_deref().unwrap_or("").is_empty(), || format!("a row without a badge describes {:?}", devices.accessible_description()))
}

/// SB7: `open: false` collapses a docked sidebar over its animation (the header and the content follow), takes its rows out of the
/// tree and the Tab order, and opening runs it back to 220.
fn sb7_collapse() -> Check {
    let ui = probe()?;
    ensure(near(ui.get_header_width(), 220.0) && near(ui.get_content_x(), 220.0), || format!("open: header {} content {}", ui.get_header_width(), ui.get_content_x()))?;
    // the docked Sidebar and the closed overlay fill the whole stage but take no press that belongs to the page above or below them
    find(&ui, "After").ok_or("no button in the page")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_after_clicks() == 1, || "a button in the page did not get its click through the sidebars".into())?;
    ui.set_sidebar_open(false);
    settle();
    advance(100);
    let mid = ui.get_header_width();
    ensure(mid > 0.0 && mid < 220.0, || format!("100 ms into the collapse the header is {mid}, expected between 0 and 220"))?;
    advance(600);
    ensure(near(ui.get_header_width(), 0.0) && near(ui.get_content_x(), 0.0), || format!("collapsed: header {} content {}", ui.get_header_width(), ui.get_content_x()))?;
    ensure(find(&ui, "Chain").is_none(), || "a collapsed sidebar is in the tree".into())?;
    ui.invoke_focus_settings();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_sb_focus() && ui.get_after_focus(), || "Tab from the toolbar did not skip a collapsed sidebar".into())?;
    ui.set_sidebar_open(true);
    settle();
    advance(100);
    let mid = ui.get_header_width();
    ensure(mid > 0.0 && mid < 240.0, || format!("100 ms into the opening the header is {mid}"))?;
    advance(600);
    ensure(near(ui.get_header_width(), 220.0) && row(&ui, "Chain").is_ok(), || format!("opened: header {}", ui.get_header_width()))
}

/// SB8: an open overlay is modal: Tab and Shift+Tab keep the focus on its Tab-stop row (here the current one, "Log"), the overlay
/// stays open, nothing behind the scrim takes the focus, and Escape still closes it afterwards. (Before the fix the key left the
/// list, the focus went behind the scrim and Escape no longer reached the overlay.)
fn sb8_overlay_tab_trap() -> Check {
    let ui = probe()?;
    ui.set_narrow(true);
    ui.set_nav("log".into());
    settle();
    advance(600);
    ui.invoke_focus_settings();
    settle();
    open_overlay(&ui);
    ensure(ui.get_menu_open() && ui.get_menu_focus() && ui.get_menu_focused() == 2, || {
        format!("setup: the overlay has the focus {} on row {}, expected row 2", ui.get_menu_focus(), ui.get_menu_focused())
    })?;
    for (k, name) in [(Key::Tab, "Tab"), (Key::Tab, "Tab"), (Key::Backtab, "Shift+Tab"), (Key::Backtab, "Shift+Tab")] {
        key(&ui, k);
        advance(50);
        ensure(ui.get_menu_open() && ui.get_dismissals() == 0, || format!("{name} closed the overlay"))?;
        ensure(ui.get_menu_focus() && ui.get_menu_focused() == 2, || {
            format!("{name}: the focus left the overlay's row (overlay {} row {}, Settings {}, After {})", ui.get_menu_focus(), ui.get_menu_focused(), ui.get_settings_focus(), ui.get_after_focus())
        })?;
        ensure(!ui.get_settings_focus() && !ui.get_after_focus() && !ui.get_sb_focus(), || format!("{name}: a control behind the scrim took the focus"))?;
    }
    ensure(ui.get_selections() == 0, || "Tab changed the selection".into())?;
    key(&ui, Key::Escape);
    advance(50);
    ensure(ui.get_dismissals() == 1 && !ui.get_menu_open(), || format!("Escape after Tab: dismissals {} open {}", ui.get_dismissals(), ui.get_menu_open()))
}

/// SB9: the TitleBar's toggle has `toggle-focus-id`, the overlay's `opener-focus-id` names it: pressing the toggle opens the overlay,
/// Escape closes it and the focus is on the toggle (Enter presses it: the app's `toggle-sidebar` runs, the overlay opens again).
fn sb9_overlay_returns_to_toggle() -> Check {
    let ui = probe()?;
    ui.set_narrow(true);
    ui.set_opener_is_toggle(true);
    settle();
    advance(600);
    find(&ui, "Toggle Sidebar").ok_or("no sidebar toggle")?.mock_single_click(PointerEventButton::Left);
    settle();
    advance(20);
    advance(600);
    ensure(ui.get_toggles() == 1 && ui.get_menu_open() && ui.get_menu_focus(), || {
        format!("the toggle did not open the overlay with the focus in it: toggles {} open {} focus {}", ui.get_toggles(), ui.get_menu_open(), ui.get_menu_focus())
    })?;
    key(&ui, Key::Escape);
    advance(50);
    ensure(!ui.get_menu_open() && !ui.get_menu_focus() && !ui.get_settings_focus(), || {
        format!("Escape: open {} overlay focus {} Settings focus {}", ui.get_menu_open(), ui.get_menu_focus(), ui.get_settings_focus())
    })?;
    key(&ui, Key::Return);
    advance(20);
    ensure(ui.get_toggles() == 2 && ui.get_menu_open(), || {
        format!("Enter after Escape did not press the toggle: toggles {} open {}", ui.get_toggles(), ui.get_menu_open())
    })
}

/// The one place that uses the testing backend's search API (an internal Slint crate whose API may move).
fn find_by_label(ui: &ProbeWindow, label: &str) -> Option<testing::ElementHandle> {
    testing::ElementQuery::from_root(ui).match_accessible_label(label).find_first()
}

/// P4: TitleBar: the caption buttons are found by accessible label and invoked through their default action;
/// the `WindowChrome` callbacks fire; "Maximize" becomes "Restore" while maximized; with `maximizable = false`
/// no maximize element exists.
fn p4_title_bar() -> Check {
    use std::cell::Cell;
    use std::rc::Rc;

    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let chrome = ui.global::<WindowChrome>();
    let (min, max, close) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    chrome.on_minimize({
        let n = min.clone();
        move || n.set(n.get() + 1)
    });
    chrome.on_toggle_maximize({
        let n = max.clone();
        move || n.set(n.get() + 1)
    });
    chrome.on_close({
        let n = close.clone();
        move || n.set(n.get() + 1)
    });

    for (label, counter) in [("Minimize", &min), ("Maximize", &max), ("Close", &close)] {
        let button = find_by_label(&ui, label).ok_or_else(|| format!("no element with accessible label {label:?}"))?;
        ensure(button.accessible_label().as_deref() == Some(label), || format!("{label}: wrong accessible label"))?;
        ensure(counter.get() == 0, || format!("{label}: fired before the invoke"))?;
        button.invoke_accessible_default_action();
        ensure(counter.get() == 1, || format!("{label}: default action did not fire its WindowChrome callback"))?;
    }

    chrome.set_maximized(true);
    ensure(find_by_label(&ui, "Restore").is_some(), || "no Restore button while maximized".into())?;
    ensure(find_by_label(&ui, "Maximize").is_none(), || "Maximize still present while maximized".into())?;
    chrome.set_maximized(false);
    ensure(find_by_label(&ui, "Maximize").is_some(), || "no Maximize button after restore".into())?;

    chrome.set_maximizable(false);
    ensure(find_by_label(&ui, "Maximize").is_none(), || "Maximize exists although maximizable is false".into())?;
    ensure(find_by_label(&ui, "Restore").is_none(), || "Restore exists although maximizable is false".into())?;
    ensure(find_by_label(&ui, "Minimize").is_some() && find_by_label(&ui, "Close").is_some(), || {
        "Minimize and Close must stay when maximizable is false".into()
    })?;
    chrome.set_maximizable(true);
    ensure(find_by_label(&ui, "Maximize").is_some(), || "Maximize did not come back".into())
}
