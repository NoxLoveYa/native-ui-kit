//! The page registry. Phase 3 adds a widget by adding `ui/pages/<widget>.slint`, one row here, and one
//! `if Gallery.page == "<id>"` line in `ui/gallery.slint`.

use crate::ui::PageRow;

/// Whether a page is finished.
pub(crate) enum Status {
    /// Done.
    Ready,
    /// Filled by a later phase (the badge text).
    Planned(&'static str),
}

/// `(id, title, status)`, in the order of the page list.
pub(crate) const PAGES: &[(&str, &str, Status)] = &[
    ("themes", "Themes", Status::Ready),
    ("tokens", "Tokens", Status::Ready),
    ("glass", "Glass", Status::Ready),
    ("shell", "Shell", Status::Ready),
    ("widgets", "Widgets", Status::Planned("Phase 3")),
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
}
