//! What a desktop app needs from the system, without any UI toolkit: a [tray icon with a menu](tray),
//! [start with Windows](autostart) and [one instance per user session](single_instance).
//!
//! Every name and text comes from the caller. Windows only for now: on other systems the calls return
//! [`std::io::ErrorKind::Unsupported`], and the two functions of [`window`] do nothing.
//!
//! # In the thread of a window
//!
//! The tray lives as long as its value. The thread's own message loop (winit's, under Slint) delivers its events.
//! The launch callback runs on a thread of this crate, so it has to hand over to the UI thread.
//!
//! ```no_run
//! use nuk_desktop::{
//!     single_instance::{self, Instance},
//!     tray::{Entry, IconImage, Tray, TrayEvent, TrayHandle, TrayModel},
//! };
//!
//! # fn main() -> std::io::Result<()> {
//! let Instance::First(_guard) = single_instance::acquire_with_signal("my-app", || {
//!     // slint::invoke_from_event_loop(|| show the window)
//! })?
//! else {
//!     return Ok(()); // the running one was told to show itself
//! };
//! let handle = TrayHandle::new();
//! handle.set(TrayModel {
//!     tooltip: "My app".into(),
//!     menu: vec![Entry::Command { id: "quit".into(), text: "Quit".into(), enabled: true }],
//! });
//! let _tray = Tray::new(&handle, IconImage::Resource(1), |event| {
//!     if event == TrayEvent::Chosen("quit".into()) {
//!         // slint::quit_event_loop()
//!     }
//! })?;
//! // window.run()
//! # Ok(())
//! # }
//! ```
//!
//! # In a process without a window
//!
//! [`run_loop`](tray::Tray::run_loop) waits for messages, without polling, until [`quit`](tray::TrayHandle::quit).
//! An app with its own way to reach the running process (a pipe) takes only the lock.
//!
//! ```no_run
//! use nuk_desktop::{
//!     autostart::Autostart,
//!     single_instance::{self, Instance},
//!     tray::{IconImage, Tray, TrayHandle},
//! };
//!
//! # fn main() -> std::io::Result<()> {
//! let Instance::First(_guard) = single_instance::acquire("my-daemon")? else {
//!     nuk_desktop::window::allow_any_foreground();
//!     // ask the running one, over the app's own channel
//!     return Ok(());
//! };
//! Autostart::new("my-daemon", &std::env::current_exe()?, &["--tray"])?.refresh()?;
//!
//! let handle = TrayHandle::new(); // clones go to the threads that change the tray
//! let quit = handle.clone();
//! let tray = Tray::new(&handle, IconImage::Resource(1), move |_event| quit.quit())?;
//! tray.run_loop()
//! # }
//! ```

#![warn(missing_docs)]

pub mod autostart;
pub mod single_instance;
pub mod tray;
pub mod window;

#[cfg(not(windows))]
fn unsupported<T>() -> std::io::Result<T> {
    Err(std::io::ErrorKind::Unsupported.into())
}
