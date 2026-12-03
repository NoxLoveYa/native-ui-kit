//! The page registry, written once by Phase 3 WP1: every page of the gallery has its row here, its
//! `if Gallery.page == "<id>"` line and its `export { Demo<X> }` line in `ui/gallery.slint`, and its own files
//! (`ui/pages/w-<id>.slint`, `src/demo/<module>.rs`). A work package fills its own files and edits none of these.

use crate::ui::PageRow;

/// Whether a page is finished.
pub(crate) enum Status {
    /// Done.
    Ready,
    /// Filled by a later phase (the badge text).
    #[allow(dead_code)] // no page is planned any more; the nav badge stays for the next phase
    Planned(&'static str),
}

/// `(id, title, status)`, in the order of the page list.
pub(crate) const PAGES: &[(&str, &str, Status)] = &[
    ("themes", "Themes", Status::Ready),
    ("tokens", "Tokens", Status::Ready),
    ("glass", "Glass", Status::Ready),
    ("shell", "Shell", Status::Ready),
    ("icon", "Icon", Status::Ready),
    ("button", "Button", Status::Ready),
    ("switch", "Switch", Status::Ready),
    ("toggle-row", "ToggleRow", Status::Ready),
    ("slider", "Slider", Status::Ready),
    ("select", "Select", Status::Ready),
    ("popover", "Popover", Status::Ready),
    ("menu", "Menu", Status::Ready),
    ("toast", "Toast", Status::Ready),
    ("card", "Card", Status::Ready),
    ("banner", "Banner", Status::Ready),
    ("dialog", "Dialog", Status::Ready),
    ("title-bar", "TitleBar", Status::Ready),
    ("meter", "Meter", Status::Ready),
    ("text-field", "TextField", Status::Ready),
    ("segmented", "Segmented", Status::Ready),
    ("tabs", "Tabs", Status::Ready),
    ("drawer", "Drawer", Status::Ready),
    ("reorder-list", "ReorderList", Status::Ready),
    ("color-field", "ColorField", Status::Planned("P4")),
    ("theme-editor", "Theme editor", Status::Planned("P4")),
    ("typical", "Typical screen", Status::Ready),
];

/// The first page, shown when `--page` is missing or unknown.
pub(crate) const DEFAULT_PAGE: &str = "themes";

/// The rows the page list shows.
pub(crate) fn rows() -> Vec<PageRow> {
    PAGES
        .iter()
        .map(|(id, title, status)| PageRow {
            id: (*id).into(),
            title: (*title).into(),
            status: match status {
                Status::Ready => "".into(),
                Status::Planned(phase) => (*phase).into(),
            },
        })
        .collect()
}

/// `id` if it is a page, else `None`.
pub(crate) fn known(id: &str) -> Option<&'static str> {
    PAGES.iter().map(|(p, _, _)| *p).find(|p| *p == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_the_default_exists() {
        for (i, (id, _, _)) in PAGES.iter().enumerate() {
            assert!(PAGES.iter().skip(i + 1).all(|(other, _, _)| other != id), "duplicate page id {id}");
        }
        assert!(known(DEFAULT_PAGE).is_some());
        assert!(known("nope").is_none());
    }

    #[test]
    fn every_page_of_the_spec_is_registered_once() {
        let ids: Vec<&str> = PAGES.iter().map(|(id, _, _)| *id).collect();
        assert_eq!(ids.len(), 26);
        for id in ["glass", "icon", "button", "popover", "typical", "reorder-list", "title-bar", "text-field", "toggle-row", "color-field", "theme-editor"] {
            assert!(ids.contains(&id), "{id}");
        }
        assert!(!ids.contains(&"widgets"), "the placeholder page is gone");
    }
}
