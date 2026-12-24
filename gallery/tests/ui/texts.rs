//! An app in another language sets the words of the kit in `Texts`: the new widgets spell none out.

use i_slint_core::{
    accessibility::{AccessibleStringProperty, accessible_descendents},
    item_tree::ItemRc,
    window::WindowInner,
};
use nuk::testing::{click, press, settle};
use slint::{ComponentHandle as _, ModelRc};

slint::slint! {
    #[edition = "1.19"]

    import { KeyField, Pick, PickButton, PickList, SecretField, Texts } from "../../../crates/nuk/ui/nuk.slint";

    export { Texts }

    export component Spoken inherits Window {
        in property <[Pick]> many;

        VerticalLayout {
            PickList { name: "List"; entries: root.many; }
            PickButton { name: "Many"; entries: root.many; }
            PickButton { name: "Empty"; }
            KeyField { name: "Unset"; }
            KeyField { name: "Waiting"; waiting: true; }
            KeyField { name: "Set"; keys: ["Ctrl"]; }
            SecretField { name: "Secret"; }
        }
    }
}

/// All that a screen reader can read of the window, and the middle of each part.
fn spoken(window: &Spoken) -> Vec<(String, (f32, f32))> {
    fn walk(item: &ItemRc, all: &mut Vec<(String, (f32, f32))>) {
        if let Some(label) = item.accessible_string_property(AccessibleStringProperty::Label) {
            let place = item.geometry();
            let at = item.map_to_window(place.origin);
            let middle = (
                at.x + place.size.width / 2.0,
                at.y + place.size.height / 2.0,
            );
            all.push((label.into(), middle));
        }
        for child in accessible_descendents(item) {
            walk(&child, all);
        }
    }
    let mut all = Vec::new();
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    walk(&root, &mut all);
    all
}

fn says(window: &Spoken, words: &str) -> (f32, f32) {
    let all = spoken(window);
    let found = all.iter().find(|(label, _)| label == words);
    found
        .unwrap_or_else(|| panic!("nothing says {words:?}: {all:#?}"))
        .1
}

#[test]
fn the_new_widgets_speak_the_words_of_texts() {
    let window = nuk::testing::open(Spoken::new, 500, 900);
    // A name may look like the place of a number.
    let many = ["{}", "Welsh", "Xhosa", "Zulu"].map(|text| Pick {
        text: text.into(),
        checked: true,
    });
    window.set_many(ModelRc::from(many));
    settle();
    for words in [
        "4 chosen",
        "Clear",
        "Many: {}, Welsh and 2 more",
        "Empty: None",
        "Unset: Not set",
        "Waiting: Press the keys",
        "Set: Ctrl",
    ] {
        says(&window, words);
    }

    let texts = window.global::<Texts>();
    texts.set_chosen("Choisis : {}".into());
    texts.set_clear("Vider".into());
    texts.set_list_separator("; ".into());
    // Another order than in English.
    texts.set_and_more("{} autres avec {names}".into());
    texts.set_none("Rien".into());
    texts.set_none_chosen("Aucun choisi".into());
    texts.set_nothing_found("Introuvable".into());
    texts.set_not_set("Libre".into());
    texts.set_press_keys("Appuyez".into());
    texts.set_show("Montrer".into());
    texts.set_hide("Cacher".into());
    settle();
    for words in [
        "Choisis : 4",
        "Vider",
        "Many: 2 autres avec {}; Welsh",
        "Empty: Rien",
        "Unset: Libre",
        "Waiting: Appuyez",
    ] {
        says(&window, words);
    }
    click(says(&window, "Montrer"));
    says(&window, "Cacher");

    // The search of the list, which finds no such name.
    click((200.0, 20.0));
    press("q");
    says(&window, "Introuvable");
    window.set_many(ModelRc::default());
    settle();
    says(&window, "Aucun choisi");
}
