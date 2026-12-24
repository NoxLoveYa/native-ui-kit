//! An app with types named as the globals of the kit: the generated types and `glue!` stay in a module of their own
//! (`support::ui`), so the two never meet.

use crate::support::{new_window, text};

struct Frame;
struct Shell;
struct Tokens;

#[test]
fn an_app_may_have_a_frame_shell_and_tokens_of_its_own() {
    let _own = (Frame, Shell, Tokens);
    let window = new_window();
    nuk::attach(&window).toast("Saved");
    assert_eq!(text(&window), "Saved");
}
