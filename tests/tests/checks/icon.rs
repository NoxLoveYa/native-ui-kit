//! I1 and I2: only the icons a program references are embedded, and an icon is decorative unless it has a label.

use super::{Check, Entry, ensure, find_role};
use i_slint_backend_testing as testing;
use nuk_tests::ui::IconProbe;
use slint::ComponentHandle;

pub fn checks() -> Vec<Entry> {
    vec![
        ("I1", "only the referenced icons are embedded in the binary", i1_embedded),
        ("I2", "Icon: no label is decorative, a label is an image", i2_roles),
    ]
}

/// Whether the file at `exe` holds `needle`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// I1: the test binary holds the SVG marker comments (`<!--nuk-icon:NAME-->`) of the icons the probe uses and none of
/// the others. The needles are built at run time: a literal in this source would be in the binary too.
fn i1_embedded() -> Check {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    let marker = |name: &str| format!("nuk-icon:{name}").into_bytes();
    // `chevron-right` is in the binary because LinkRow (form.slint) and Card draw it; `arrow-left` and `plus` because the spike probe uses
    // them; `panel-left` because the TitleBar's sidebar toggle draws it, and `circle-check`, `circle-x` and `info` because Banner draws
    // its tone icons (HIG redesign WP4); `minus` because the mixed Checkbox draws it (HIG redesign WP2); `chevrons-up-down` because the
    // Select trigger is a pop-up button (HIG redesign WP3).
    for used in ["check", "chevron", "chevron-right", "arrow-left", "plus", "panel-left", "circle-check", "circle-x", "minus", "chevrons-up-down"] {
        ensure(contains(&bytes, &marker(used)), || format!("the icon `{used}` is used by the probe but is not in the binary"))?;
    }
    for unused in ["eyedropper", "camera", "sliders", "gamepad", "trash", "palette", "house", "settings", "power"] {
        ensure(!contains(&bytes, &marker(unused)), || format!("the icon `{unused}` is not used by any probe but is in the binary"))?;
    }
    Ok(())
}

/// I2: an `Icon` without a label has no accessible node; with a label it is an image with that name.
fn i2_roles() -> Check {
    let ui = IconProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    let images = testing::ElementQuery::from_root(&ui).match_accessible_role(testing::AccessibleRole::Image).find_all();
    ensure(images.len() == 1, || format!("{} image elements, expected 1 (the labelled icon)", images.len()))?;
    ensure(images[0].accessible_label().as_deref() == Some("Chevron"), || format!("label {:?}", images[0].accessible_label()))?;
    ensure(find_role(&ui, testing::AccessibleRole::Image).is_some(), || "no image role".into())
}
