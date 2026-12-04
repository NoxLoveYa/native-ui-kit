//! TY1 and TY2: `KitText` (type.slint): the styles of the HIG ramp, and the system text size scaling content text, not chrome.

use super::{Check, Entry, ensure, find, settle};
use i_slint_backend_testing as testing;
use nuk::theme::SystemOverrides;
use nuk_tests::ui::{TextStyle, TypeProbe};
use slint::ComponentHandle;

pub fn checks() -> Vec<Entry> {
    vec![
        ("TY1", "KitText sets size, weight and line-height factor from the style", ty1_styles),
        ("TY2", "text_scale 1.5 scales content styles, not chrome; capped at 2.0", ty2_scale),
        ("TY3", "a KitText is a labelled text node only as one; with role none it exposes no label unless asked", ty3_label),
    ]
}

/// TY3 (WP2's finding): a component that inherits `Text` kept its text as its accessible label even with `accessible-role: none`, so
/// the testing backend found the decorative text before the control that carries the same name. A role-none KitText has no label now;
/// a KitText left as a text node is named by its text; a decorative one still gets a label when the instance sets one.
fn ty3_label() -> Check {
    let ui = probe()?;
    ensure(find(&ui, "The quick brown fox").is_none(), || "a role-none KitText (the probe's first) is listed by its text".into())?;
    ensure(find(&ui, "Decorative words").is_none(), || "a decorative KitText is listed by its text".into())?;
    let visible = find(&ui, "Visible words").ok_or("a plain KitText is not found by its text")?;
    ensure(visible.accessible_role() == Some(testing::AccessibleRole::Text), || format!("role {:?}", visible.accessible_role()))?;
    let named = find(&ui, "Spoken name").ok_or("a decorative KitText with an accessible-label is not found by it")?;
    ensure(named.accessible_role() == Some(testing::AccessibleRole::None), || format!("role {:?}", named.accessible_role()))?;
    ensure(find(&ui, "Asked words").is_none(), || "the text of a KitText that has its own label is listed too".into())
}

fn probe() -> Result<TypeProbe, String> {
    let ui = TypeProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// The numbers of phase-hig-redesign.md 6.3: `(style, size, weight, emphasized weight)`.
const RAMP: [(TextStyle, f32, i32, i32); 10] = [
    (TextStyle::LargeTitle, 26.0, 400, 700),
    (TextStyle::Title1, 22.0, 400, 700),
    (TextStyle::Title2, 17.0, 400, 700),
    (TextStyle::Title3, 15.0, 400, 600),
    (TextStyle::Headline, 13.0, 700, 700),
    (TextStyle::Body, 13.0, 400, 600),
    (TextStyle::Callout, 12.0, 400, 600),
    (TextStyle::Subheadline, 11.0, 400, 600),
    (TextStyle::Footnote, 10.0, 400, 600),
    (TextStyle::Caption, 10.0, 400, 500),
];

/// TY1: every style has its size, its weight (and its emphasized weight, semibold where HIG has semibold, bold where it has
/// bold), the tight leading (0.93) for labels and the natural one (1.0) for a paragraph.
fn ty1_styles() -> Check {
    let ui = probe()?;
    for (style, size, weight, emphasized) in RAMP {
        ui.set_style(style);
        ui.set_emphasized(false);
        ui.set_paragraph(false);
        settle();
        ensure(ui.get_size() == size, || format!("{style:?}: size {}, expected {size}", ui.get_size()))?;
        ensure(ui.get_weight() == weight, || format!("{style:?}: weight {}, expected {weight}", ui.get_weight()))?;
        ensure(ui.get_leading() == 0.93, || format!("{style:?}: line-height factor {}, expected 0.93", ui.get_leading()))?;
        ui.set_emphasized(true);
        settle();
        ensure(ui.get_weight() == emphasized, || format!("{style:?} emphasized: weight {}, expected {emphasized}", ui.get_weight()))?;
        ui.set_paragraph(true);
        settle();
        ensure(ui.get_leading() == 1.0, || format!("{style:?} paragraph: line-height factor {}, expected 1.0", ui.get_leading()))?;
    }
    Ok(())
}

/// TY2: at a system text size of 150 % a content KitText is 1.5 times its style, a chrome one keeps the size; at 225 % the
/// factor is capped at 2.0. The tokens themselves are not scaled.
fn ty2_scale() -> Check {
    let store = crate::store()?;
    let ui = probe()?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    ui.set_style(TextStyle::Body);
    settle();
    ensure(ui.get_size() == 13.0, || format!("100 %: {}", ui.get_size()))?;
    for (percent, content, chrome) in [(150, 19.5, 13.0), (200, 26.0, 13.0), (225, 26.0, 13.0), (100, 13.0, 13.0)] {
        let mut o = SystemOverrides::default();
        o.text_scale_percent = percent;
        store.set_system_overrides(o);
        settle();
        ui.set_chrome(false);
        settle();
        ensure(ui.get_size() == content, || format!("{percent} %: content text is {}, expected {content}", ui.get_size()))?;
        ui.set_chrome(true);
        settle();
        ensure(ui.get_size() == chrome, || format!("{percent} %: chrome text is {}, expected {chrome}", ui.get_size()))?;
    }
    // A title style scales from its own size.
    let mut o = SystemOverrides::default();
    o.text_scale_percent = 150;
    store.set_system_overrides(o);
    ui.set_chrome(false);
    ui.set_style(TextStyle::Title1);
    settle();
    ensure(ui.get_size() == 33.0, || format!("title1 at 150 %: {}", ui.get_size()))
}
