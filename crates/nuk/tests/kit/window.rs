//! Theme, reduced motion, the frame, and what the window is doing.

use std::{cell::RefCell, rc::Rc};

use nuk::{
    Glue as _, Request, ResizeDirection, Theme, WindowEvent,
    slint::{CloseRequestResponse, ComponentHandle as _, winit_030::winit},
};
use winit::{dpi::PhysicalSize, window::Theme as SystemTheme};

use crate::support::{
    advance, new_window, resize, text,
    ui::{Frame, MainWindow, ResizeEdge, Tokens},
};

fn dark(window: &MainWindow) -> bool {
    window.global::<Tokens<'_>>().get_dark()
}

fn frame(window: &MainWindow) -> Frame<'_> {
    window.global::<Frame<'_>>()
}

#[test]
fn the_theme_is_light_dark_or_that_of_the_system() {
    let window = new_window();
    let kit = nuk::attach(&window);
    let system = dark(&window);
    kit.set_theme(Theme::Light);
    assert!(!dark(&window));
    kit.set_theme(Theme::Dark);
    assert!(dark(&window));
    #[cfg(windows)]
    {
        kit.set_theme(Theme::System);
        assert_eq!(dark(&window), system);
    }
}

/// Whatever the `.slint` file said before.
#[cfg(windows)]
#[test]
fn attaching_takes_the_theme_of_the_system() {
    let found = [true, false].map(|before| {
        let window = new_window();
        window.global::<Tokens<'_>>().set_dark(before);
        nuk::attach(&window);
        dark(&window)
    });
    assert_eq!(found[0], found[1]);
}

#[test]
fn a_change_of_the_system_theme_is_followed_only_by_system() {
    let window = new_window();
    let kit = nuk::attach(&window);
    for (system, is_dark) in [(SystemTheme::Dark, true), (SystemTheme::Light, false)] {
        kit.window_event(&WindowEvent::ThemeChanged(system));
        assert_eq!(dark(&window), is_dark);
    }
    kit.set_theme(Theme::Light);
    kit.window_event(&WindowEvent::ThemeChanged(SystemTheme::Dark));
    assert!(!dark(&window));
    kit.set_theme(Theme::Dark);
    kit.window_event(&WindowEvent::ThemeChanged(SystemTheme::Light));
    assert!(dark(&window));
}

#[test]
fn reduced_motion_is_read_at_the_start_and_again_on_focus() {
    let window = new_window();
    let tokens = window.global::<Tokens<'_>>();
    let kit = nuk::attach(&window);
    let system = kit.reduced_motion();
    assert_eq!(tokens.get_reduced_motion(), system);
    // As if the setting had changed since.
    tokens.set_reduced_motion(!system);
    kit.window_event(&WindowEvent::Focused(false));
    assert_eq!(tokens.get_reduced_motion(), !system);
    kit.window_event(&WindowEvent::Focused(true));
    assert_eq!(tokens.get_reduced_motion(), system);
}

#[test]
fn without_install_backend_the_native_frame_stays() {
    let window = new_window();
    nuk::attach(&window);
    assert!(!frame(&window).get_custom());

    // What a test of an app set itself is left alone.
    frame(&window).set_custom(true);
    nuk::attach(&window);
    assert!(frame(&window).get_custom());
}

#[test]
fn every_callback_of_the_frame_reaches_the_kit_as_what_it_is() {
    let window = new_window();
    let got = Rc::new(RefCell::new(Vec::new()));
    let log = got.clone();
    window.connect(Rc::new(move |request: Request| {
        log.borrow_mut().push(format!("{request:?}"));
    }));
    let frame = frame(&window);
    frame.invoke_drag();
    frame.invoke_menu(3.0, 4.0);
    frame.invoke_minimise();
    frame.invoke_toggle_maximise();
    frame.invoke_close();
    let edges = [
        (ResizeEdge::North, ResizeDirection::North),
        (ResizeEdge::South, ResizeDirection::South),
        (ResizeEdge::East, ResizeDirection::East),
        (ResizeEdge::West, ResizeDirection::West),
        (ResizeEdge::NorthEast, ResizeDirection::NorthEast),
        (ResizeEdge::NorthWest, ResizeDirection::NorthWest),
        (ResizeEdge::SouthEast, ResizeDirection::SouthEast),
        (ResizeEdge::SouthWest, ResizeDirection::SouthWest),
    ];
    for (edge, _) in edges {
        frame.invoke_resize(edge);
    }
    let mut want: Vec<Request> = vec![
        Request::Drag,
        Request::Menu(3.0, 4.0),
        Request::Minimise,
        Request::ToggleMaximise,
        Request::Close,
    ];
    want.extend(edges.map(|(_, direction)| Request::Resize(direction)));
    let want: Vec<String> = want.iter().map(|r| format!("{r:?}")).collect();
    assert_eq!(*got.borrow(), want);
}

#[test]
fn the_window_keeps_the_kit_when_the_app_drops_it() {
    let window = new_window();
    window.show().unwrap();
    let kit = nuk::attach(&window);
    kit.toast("Saved");
    drop(kit);

    advance(5000);
    assert_eq!(text(&window), "");
    let frame = frame(&window);
    frame.invoke_minimise();
    assert!(window.window().is_minimized());
    frame.invoke_toggle_maximise();
    assert!(window.window().is_maximized());
    frame.invoke_toggle_maximise();
    assert!(!window.window().is_maximized());
    // These need an OS window and do nothing here.
    frame.invoke_drag();
    frame.invoke_menu(1.0, 1.0);
    frame.invoke_resize(ResizeEdge::North);
}

#[test]
fn close_asks_the_app_first() {
    let window = new_window();
    window.show().unwrap();
    nuk::attach(&window);
    let asked = Rc::new(RefCell::new(0));
    let count = asked.clone();
    window.window().on_close_requested(move || {
        *count.borrow_mut() += 1;
        match *count.borrow() {
            1 => CloseRequestResponse::KeepWindowShown,
            _ => CloseRequestResponse::HideWindow,
        }
    });
    frame(&window).invoke_close();
    assert!(window.window().is_visible());
    frame(&window).invoke_close();
    assert!(!window.window().is_visible());
    assert_eq!(*asked.borrow(), 2);
}

#[test]
fn minimising_and_restoring_are_told_once_each_in_the_next_turn() {
    let window = new_window();
    resize(800, 600);
    let kit = nuk::attach(&window);
    let told = Rc::new(RefCell::new(Vec::new()));
    let log = told.clone();
    kit.on_visible(move |visible| log.borrow_mut().push(visible));
    let resized = || kit.window_event(&WindowEvent::Resized(PhysicalSize::new(800, 600)));

    resized();
    advance(0);
    assert!(told.borrow().is_empty());

    resized();
    window.window().set_minimized(true);
    assert!(told.borrow().is_empty());
    advance(0);
    assert_eq!(*told.borrow(), [false]);
    resized();
    advance(0);
    assert_eq!(*told.borrow(), [false]);

    window.window().set_minimized(false);
    resized();
    advance(0);
    assert_eq!(*told.borrow(), [false, true]);

    resize(0, 0);
    resized();
    advance(0);
    assert_eq!(*told.borrow(), [false, true, false]);
}

#[test]
fn the_app_sees_the_window_events_and_may_change_who_does() {
    let window = new_window();
    let kit = nuk::attach(&window);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (log, again) = (seen.clone(), kit.clone());
    kit.on_window_event(move |event| {
        log.borrow_mut().push(format!("first {event:?}"));
        let log = log.clone();
        again.on_window_event(move |event| log.borrow_mut().push(format!("then {event:?}")));
    });
    kit.window_event(&WindowEvent::Focused(true));
    kit.window_event(&WindowEvent::CloseRequested);
    assert_eq!(
        *seen.borrow(),
        ["first Focused(true)", "then CloseRequested"]
    );
}

#[test]
fn a_kit_that_outlives_its_window_does_nothing() {
    let window = new_window();
    let kit = nuk::attach(&window);
    drop(window);
    kit.toast("Saved");
    kit.set_theme(Theme::Dark);
    kit.window_event(&WindowEvent::Focused(true));
    advance(5000);
}
