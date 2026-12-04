//! BA1 and BA2: Banner.

use super::{Check, Entry, advance, ensure, find, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::BannerProbe;
use slint::ComponentHandle;
use slint::platform::PointerEventButton;

pub fn checks() -> Vec<Entry> {
    vec![
        ("BA1", "the action and Dismiss buttons call action and dismissed; body content is shown", ba1_callbacks),
        ("BA2", "an error is an assertive live region, the other tones polite; the name is title and detail", ba2_live_regions),
        ("BA3", "tone icons are decorative (no image node, not read twice), a one-line banner is 36 to 44 high", ba3_tone_icons),
        ("BA4", "the busy mark turns in ten steps a second, and stands still with the system's animations off (and for any other tone)", ba4_busy_mark),
    ]
}

/// BA4: the busy mark is turned by a 100 ms timer in ten steps of 36 degrees; a banner that is not busy does not turn; with the
/// system's "animations off" (`motion.fast` 0) the busy mark stands still, as the Spinner does, and turns again when they are on.
/// (Before the fix the mark read the animation clock and turned whatever the system said.)
fn ba4_busy_mark() -> Check {
    use nuk::theme::SystemOverrides;
    let store = crate::store()?;
    let ui = probe()?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    settle();
    let steps = |ui: &BannerProbe| -> Vec<i32> {
        let mut seen = Vec::new();
        for _ in 0..12 {
            advance(100);
            seen.push(ui.get_busy_rotation().round() as i32);
        }
        seen
    };
    let on = steps(&ui);
    let distinct: std::collections::BTreeSet<i32> = on.iter().copied().collect();
    ensure(distinct.len() == 10 && distinct.iter().all(|d| d % 36 == 0), || format!("the busy mark did not turn in ten 36 degree steps: {on:?}"))?;
    ensure(ui.get_info_rotation() == 0.0, || format!("an info banner turns: {}", ui.get_info_rotation()))?;

    let mut off = SystemOverrides::default();
    off.animations = false;
    store.set_system_overrides(off);
    settle();
    let still = steps(&ui);
    ensure(still.iter().all(|&d| d == 0), || format!("the busy mark turns with the system's animations off: {still:?}"))?;

    store.set_system_overrides(SystemOverrides::default());
    settle();
    let again: std::collections::BTreeSet<i32> = steps(&ui).into_iter().collect();
    ensure(again.len() == 10, || format!("the busy mark did not turn again once animations were on: {again:?}"))
}

/// BA3 (HIG redesign): every tone has a mark at the leading edge (an icon, or the turning arc for busy), and none of them is an
/// accessible node: the tone is in the headline's live region and its words, never only in the glyph. A banner with a one-line title
/// is a row of about 38 px (the icon's line and 10 px of padding above and below).
fn ba3_tone_icons() -> Check {
    use i_slint_backend_testing::AccessibleRole;
    let ui = probe()?;
    ensure(super::find_role(&ui, AccessibleRole::Image).is_none(), || "a tone icon is an accessible image".into())?;
    let h = ui.get_plain_height();
    ensure((36.0..=44.0).contains(&h), || format!("a one-line banner is {h} high, expected 36 to 44"))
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
