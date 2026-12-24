//! What joins the kit to the types an app generates from the `.slint` files.

use std::rc::Rc;

use crate::ResizeDirection;

/// What the kit asks of a window; [`glue!`](crate::glue!) writes it.
pub trait Glue {
    /// Sends every callback of `Frame` and `Shell.toast-clicked` to `on`.
    fn connect(&self, on: Rc<dyn Fn(Request)>);
    /// Sets `Frame.custom`.
    fn set_custom_frame(&self);
    /// Sets `Tokens.dark`.
    fn set_dark(&self, dark: bool);
    /// Sets `Tokens.reduced-motion`.
    fn set_reduced_motion(&self, reduced: bool);
    /// Writes the message of `Shell`; `None` closes it and leaves the text for the fade.
    fn set_toast(&self, message: Option<Message<'_>>);
    /// The stock "Undo" and "Close" of a message, `Shell.undo-text` and `Shell.close-text`.
    fn button_texts(&self) -> [slint::SharedString; 2];
    /// Counts `Shell.wheels` up.
    fn wheel(&self);
}

/// A callback of the window.
#[derive(Debug, Clone, Copy)]
pub enum Request {
    /// `Frame.drag`
    Drag,
    /// `Frame.menu`, in logical pixels.
    Menu(f32, f32),
    /// `Frame.resize`
    Resize(ResizeDirection),
    /// `Frame.minimise`
    Minimise,
    /// `Frame.toggle-maximise`
    ToggleMaximise,
    /// `Frame.close`
    Close,
    /// `Shell.toast-clicked`
    ToastClicked,
}

/// The message on screen.
#[derive(Debug, Clone, Copy)]
pub struct Message<'a> {
    /// `Shell.toast-text`
    pub text: &'a str,
    /// `Shell.toast-action`, empty for none.
    pub button: &'a str,
    /// `Shell.toast-error`
    pub error: bool,
}

/// Connects the generated types of an app to the kit. Write it once, where `Tokens`, `Frame`, `Shell`, `ResizeEdge`
/// and the window are in scope:
///
/// ```ignore
/// slint::include_modules!();
/// nuk::glue!(MainWindow);
/// ```
///
/// The `.slint` file of the window exports `Tokens`, `Frame` and `Shell`; `ResizeEdge` comes with `Frame`.
///
/// An app with a `Frame`, `Shell` or `Tokens` type of its own puts both lines in a module of their own:
///
/// ```ignore
/// mod ui {
///     slint::include_modules!();
///     nuk::glue!(MainWindow);
/// }
/// use ui::MainWindow;
/// ```
#[macro_export]
macro_rules! glue {
    ($window:ident) => {
        impl $crate::Glue for $window {
            fn connect(&self, on: ::std::rc::Rc<dyn ::std::ops::Fn($crate::Request)>) {
                use $crate::slint::ComponentHandle as _;
                let frame = self.global::<Frame>();
                let send = on.clone();
                frame.on_drag(move || send($crate::Request::Drag));
                let send = on.clone();
                frame.on_menu(move |x, y| send($crate::Request::Menu(x, y)));
                let send = on.clone();
                frame.on_resize(move |edge| {
                    send($crate::Request::Resize(match edge {
                        ResizeEdge::North => $crate::ResizeDirection::North,
                        ResizeEdge::South => $crate::ResizeDirection::South,
                        ResizeEdge::East => $crate::ResizeDirection::East,
                        ResizeEdge::West => $crate::ResizeDirection::West,
                        ResizeEdge::NorthEast => $crate::ResizeDirection::NorthEast,
                        ResizeEdge::NorthWest => $crate::ResizeDirection::NorthWest,
                        ResizeEdge::SouthEast => $crate::ResizeDirection::SouthEast,
                        ResizeEdge::SouthWest => $crate::ResizeDirection::SouthWest,
                    }))
                });
                let send = on.clone();
                frame.on_minimise(move || send($crate::Request::Minimise));
                let send = on.clone();
                frame.on_toggle_maximise(move || send($crate::Request::ToggleMaximise));
                let send = on.clone();
                frame.on_close(move || send($crate::Request::Close));
                self.global::<Shell>()
                    .on_toast_clicked(move || on($crate::Request::ToastClicked));
            }

            fn set_custom_frame(&self) {
                use $crate::slint::ComponentHandle as _;
                self.global::<Frame>().set_custom(true);
            }

            fn set_dark(&self, dark: bool) {
                use $crate::slint::ComponentHandle as _;
                self.global::<Tokens>().set_dark(dark);
            }

            fn set_reduced_motion(&self, reduced: bool) {
                use $crate::slint::ComponentHandle as _;
                self.global::<Tokens>().set_reduced_motion(reduced);
            }

            fn set_toast(&self, message: ::std::option::Option<$crate::Message<'_>>) {
                use $crate::slint::ComponentHandle as _;
                let shell = self.global::<Shell>();
                let open = message.is_some();
                if let ::std::option::Option::Some(message) = message {
                    shell.set_toast_text(message.text.into());
                    shell.set_toast_action(message.button.into());
                    shell.set_toast_error(message.error);
                }
                shell.set_toast_open(open);
            }

            fn button_texts(&self) -> [$crate::slint::SharedString; 2] {
                use $crate::slint::ComponentHandle as _;
                let shell = self.global::<Shell>();
                [shell.get_undo_text(), shell.get_close_text()]
            }

            fn wheel(&self) {
                use $crate::slint::ComponentHandle as _;
                let shell = self.global::<Shell>();
                shell.set_wheels(shell.get_wheels().wrapping_add(1));
            }
        }
    };
}
