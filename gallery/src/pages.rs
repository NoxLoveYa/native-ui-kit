//! The page registry, written once by Phase 3 WP1: every page of the gallery has its row here, its
//! `if Gallery.page == "<id>"` line and its `export { Demo<X> }` line in `ui/gallery.slint`, and its own files
//! (`ui/pages/w-<id>.slint`, `src/demo/<module>.rs`). A work package fills its own files and edits none of these.

/// A row of the page list is a row of the kit Sidebar.
use crate::ui::SidebarItem as PageRow;

/// Whether a page is finished.
pub(crate) enum Status {
    /// Done.
    Ready,
    /// Filled by a later phase (the badge text). No page is planned now: WP7 built the last one.
    #[allow(dead_code)]
    Planned(&'static str),
}

/// `(id, title, section, status)`, in the order of the page list (phase-hig-redesign.md section 8.3). A page that a later
/// package builds is `Planned` with the package's name until then; its slot, its demo module and its probe stub exist.
pub(crate) const PAGES: &[(&str, &str, &str, Status)] = &[
    ("themes", "Themes", "Foundations", Status::Ready),
    ("tokens", "Tokens", "Foundations", Status::Ready),
    ("type", "Type", "Foundations", Status::Ready),
    ("glass", "Glass", "Foundations", Status::Ready),
    ("icon", "Icons", "Foundations", Status::Ready),
    ("shell", "Shell", "Foundations", Status::Ready),
    ("button", "Button", "Controls", Status::Ready),
    ("switch", "Switch", "Controls", Status::Ready),
    ("toggle-row", "ToggleRow", "Controls", Status::Ready),
    ("checkbox", "Checkbox", "Controls", Status::Ready),
    ("radio", "Radio", "Controls", Status::Ready),
    ("slider", "Slider", "Controls", Status::Ready),
    ("segmented", "Segmented", "Controls", Status::Ready),
    ("select", "Select", "Controls", Status::Ready),
    ("text-field", "TextField", "Controls", Status::Ready),
    ("search-field", "SearchField", "Controls", Status::Ready),
    ("color-field", "ColorField", "Controls", Status::Ready),
    ("meter", "Meter", "Controls", Status::Ready),
    ("popover", "Popover", "Overlays", Status::Ready),
    ("menu", "Menu", "Overlays", Status::Ready),
    ("toast", "Toast", "Overlays", Status::Ready),
    ("tooltip", "Tooltip", "Overlays", Status::Ready),
    ("dialog", "Dialog", "Overlays", Status::Ready),
    ("sheet", "Sheet", "Overlays", Status::Ready),
    ("title-bar", "TitleBar", "Structure", Status::Ready),
    ("sidebar", "Sidebar", "Structure", Status::Ready),
    ("form", "Form", "Structure", Status::Ready),
    ("tabs", "Tabs", "Structure", Status::Ready),
    ("drawer", "Drawer", "Structure", Status::Ready),
    ("card", "Card", "Structure", Status::Ready),
    ("banner", "Banner", "Structure", Status::Ready),
    ("reorder-list", "ReorderList", "Structure", Status::Ready),
    ("typical", "Typical screen", "Patterns", Status::Ready),
    ("settings", "Settings", "Patterns", Status::Ready),
    ("theme-editor", "Theme editor", "Patterns", Status::Ready),
];

/// The first page, shown when `--page` is missing or unknown.
pub(crate) const DEFAULT_PAGE: &str = "themes";

/// The rows the page list shows.
pub(crate) fn rows() -> Vec<PageRow> {
    PAGES
        .iter()
        .map(|(id, title, section, status)| PageRow {
            id: (*id).into(),
            label: (*title).into(),
            icon: Default::default(),
            section: (*section).into(),
            badge: match status {
                Status::Ready => "".into(),
                Status::Planned(phase) => (*phase).into(),
            },
        })
        .collect()
}

/// `id` if it is a page, else `None`.
pub(crate) fn known(id: &str) -> Option<&'static str> {
    PAGES.iter().map(|(p, _, _, _)| *p).find(|p| *p == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_the_default_exists() {
        for (i, (id, _, _, _)) in PAGES.iter().enumerate() {
            assert!(PAGES.iter().skip(i + 1).all(|(other, _, _, _)| other != id), "duplicate page id {id}");
        }
        assert!(known(DEFAULT_PAGE).is_some());
        assert!(known("nope").is_none());
    }

    #[test]
    fn every_page_of_the_spec_is_registered_once() {
        let ids: Vec<&str> = PAGES.iter().map(|(id, _, _, _)| *id).collect();
        assert_eq!(ids.len(), 35);
        // Every page of phase-hig-redesign.md 8.3, and the Phase 3 and 5 pages that stay.
        for id in [
            "glass", "icon", "button", "popover", "typical", "reorder-list", "title-bar", "text-field", "toggle-row", "color-field", "theme-editor",
            "type", "form", "checkbox", "radio", "search-field", "sheet", "sidebar", "tooltip", "settings",
        ] {
            assert!(ids.contains(&id), "{id}");
        }
        assert!(!ids.contains(&"widgets"), "the placeholder page is gone");
    }
}
