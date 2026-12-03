//! BA1 and BA2: Banner.

use super::{Check, Entry, ensure, find, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::BannerProbe;
use slint::ComponentHandle;
use slint::platform::PointerEventButton;

pub fn checks() -> Vec<Entry> {
    vec![
        ("BA1", "the action and Dismiss buttons call action and dismissed; body content is shown", ba1_callbacks),
        ("BA2", "an error is an assertive live region, the other tones polite; the name is title and detail", ba2_live_regions),
    ]
}

fn probe() -> Result<BannerProbe, String> {
    let ui = BannerProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// BA1: each button calls its own callback, once per click; content in `@children` is in the tree.
fn ba1_callbacks() -> Check {
    let ui = probe()?;
    find(&ui, "Retry").ok_or("no Retry action")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_info_actions() == 1 && ui.get_error_actions() == 0, || format!("info {} error {}", ui.get_info_actions(), ui.get_error_actions()))?;
    find(&ui, "Fix it").ok_or("no Fix it action")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_error_actions() == 1 && ui.get_info_actions() == 1, || "the primary action is not wired".into())?;

    // two dismissible banners: the first Dismiss is the info one's, the second the error one's
    let dismiss = testing::ElementQuery::from_root(&ui).match_accessible_label("Dismiss").find_all();
    ensure(dismiss.len() == 2, || format!("{} Dismiss buttons, expected 2 (info and error)", dismiss.len()))?;
    dismiss[0].mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_info_dismissals() == 1 && ui.get_error_dismissals() == 0, || "the info banner's Dismiss went elsewhere".into())?;
    dismiss[1].invoke_accessible_default_action();
    settle();
    ensure(ui.get_error_dismissals() == 1, || "the error banner's Dismiss did not call dismissed".into())?;

    ensure(find(&ui, "Body button").is_some(), || "content in @children is not in the tree".into())?;
    ensure(ui.get_info_height() > ui.get_plain_height(), || {
        format!("a banner with a detail ({}) is not taller than one without ({})", ui.get_info_height(), ui.get_plain_height())
    })
}

/// BA2: the headline is a text node: assertive for `error`, polite otherwise; its name joins title and detail.
fn ba2_live_regions() -> Check {
    let ui = probe()?;
    let cases = [
        ("Info title. Info detail", testing::AccessibleLiveness::Polite),
        ("Error title", testing::AccessibleLiveness::Assertive),
        ("Warn title. Warn detail", testing::AccessibleLiveness::Polite),
        ("Success title", testing::AccessibleLiveness::Polite),
        ("Busy title", testing::AccessibleLiveness::Polite),
    ];
    for (label, live) in cases {
        let e = find(&ui, label).ok_or_else(|| format!("no headline named {label:?}"))?;
        ensure(e.accessible_role() == Some(testing::AccessibleRole::Text), || format!("{label}: role {:?}", e.accessible_role()))?;
        ensure(e.accessible_live_region() == Some(live), || format!("{label}: live region {:?}, expected {live:?}", e.accessible_live_region()))?;
    }
    ensure(find(&ui, "Info detail").is_none(), || "the detail is read twice (its own node)".into())
}
