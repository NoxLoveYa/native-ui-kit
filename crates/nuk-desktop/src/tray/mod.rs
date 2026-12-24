//! A notification-area icon with a menu.
//!
//! The app describes the menu as data ([`TrayModel`]); any thread may replace it through a [`TrayHandle`]. The
//! thread that owns the [`Tray`] redraws when its message loop gets there: either a loop it already has, or
//! [`Tray::run_loop`]. After a restart of Explorer the icon comes back by itself.
//!
//! The menu and click handlers of `muda` and `tray-icon` are one per process, and the tray takes both. While the
//! menu is up, a model with other items takes effect when it closes; texts and check marks change at once.

#[cfg(windows)]
mod balloon;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod win;

use std::{
    io,
    marker::PhantomData,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicIsize, Ordering},
    },
};

/// Everything the tray shows besides its icon.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrayModel {
    /// Shown when the pointer rests on the icon; cut to what Windows keeps (127 UTF-16 units).
    pub tooltip: String,
    /// The menu, from the top.
    pub menu: Vec<Entry>,
}

/// One line of the menu. Texts show as written (an `&` is an `&`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Entry {
    /// An item to choose.
    Command {
        /// Sent back in [`TrayEvent::Chosen`].
        id: String,
        /// What the item says.
        text: String,
        /// A disabled item is grey and can not be chosen.
        enabled: bool,
    },
    /// An item with a check mark, which shows `checked` and nothing else: choosing it only reports the id.
    Check {
        /// Sent back in [`TrayEvent::Chosen`].
        id: String,
        /// What the item says.
        text: String,
        /// Whether it has the mark.
        checked: bool,
        /// A disabled item is grey and can not be chosen.
        enabled: bool,
    },
    /// A menu in the menu; disabled while it has no entries.
    Submenu {
        /// What the item that opens it says.
        text: String,
        /// Its lines.
        entries: Vec<Entry>,
    },
    /// A line between groups.
    Separator,
}

/// The icon picture.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum IconImage {
    /// An icon resource of the running exe, by its id.
    Resource(u16),
    /// Pixels, row by row from the top, 4 bytes each.
    Rgba {
        /// `width * height * 4` bytes.
        data: Vec<u8>,
        /// In pixels.
        width: u32,
        /// In pixels.
        height: u32,
    },
}

/// What the user did. It arrives on the thread of the [`Tray`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrayEvent {
    /// A left click on the icon.
    Click,
    /// The entry with this id was chosen.
    Chosen(String),
    /// The notification with this id was clicked.
    NoticeClicked(String),
}

#[cfg_attr(not(windows), allow(dead_code))]
struct Notice {
    id: String,
    title: String,
    text: String,
}

#[derive(Default)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Pending {
    model: TrayModel,
    /// Set by [`TrayHandle::set_icon`] and not yet shown.
    icon: Option<IconImage>,
    notice: Option<Notice>,
}

#[derive(Default)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Shared {
    pending: Mutex<Pending>,
    quit: AtomicBool,
    /// The window a change is posted to; 0 while there is no tray.
    window: AtomicIsize,
}

impl Shared {
    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Changes the tray from any thread. Clones share one tray. What is set before the [`Tray`] exists waits for it.
#[derive(Clone, Default)]
pub struct TrayHandle {
    shared: Arc<Shared>,
}

impl TrayHandle {
    /// A handle with an empty model and no tray yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the model. A model equal to the current one does nothing.
    pub fn set(&self, model: TrayModel) {
        if self.replace(model) {
            self.wake();
        }
    }

    fn replace(&self, model: TrayModel) -> bool {
        let mut pending = self.shared.pending();
        let changed = pending.model != model;
        pending.model = model;
        changed
    }

    /// Replaces the icon picture. One that Windows can not load is logged and the old one stays.
    pub fn set_icon(&self, icon: IconImage) {
        self.shared.pending().icon = Some(icon);
        self.wake();
    }

    /// Shows a notification; a click on it is [`TrayEvent::NoticeClicked`] with `id`. A newer one replaces it.
    /// Windows keeps 63 UTF-16 units of the title and 255 of the text.
    pub fn notify(&self, id: impl Into<String>, title: impl Into<String>, text: impl Into<String>) {
        self.shared.pending().notice = Some(Notice {
            id: id.into(),
            title: title.into(),
            text: text.into(),
        });
        self.wake();
    }

    /// Ends [`Tray::run_loop`], also one that has not started yet, and closes the tray menu if it is open. It does
    /// not end a loop the app runs itself.
    pub fn quit(&self) {
        self.shared.quit.store(true, Ordering::Release);
        #[cfg(windows)]
        win::wake_to_quit(&self.shared);
    }

    fn wake(&self) {
        #[cfg(windows)]
        win::wake(&self.shared);
    }
}

/// The icon in the notification area, shown for as long as this value lives. It stays on the thread that made it,
/// and a thread has at most one.
pub struct Tray {
    #[cfg(windows)]
    session: win::Session,
    _one_thread: PhantomData<*const ()>,
}

impl Tray {
    /// Shows the icon with the model of `handle`. `on_event` runs on this thread, from its message loop, one event
    /// per message and in their order; it may drop the tray.
    ///
    /// Without a taskbar yet (at login) this succeeds, and the icon appears when there is one.
    pub fn new(
        handle: &TrayHandle,
        icon: IconImage,
        on_event: impl Fn(TrayEvent) + 'static,
    ) -> io::Result<Self> {
        #[cfg(windows)]
        return Ok(Self {
            session: win::Session::start(&handle.shared, icon, std::rc::Rc::new(on_event))?,
            _one_thread: PhantomData,
        });
        #[cfg(not(windows))]
        {
            let _ = (handle, icon, on_event);
            crate::unsupported()
        }
    }

    /// Waits for and dispatches the messages of this thread until [`TrayHandle::quit`], for a process that has no
    /// loop of its own.
    pub fn run_loop(&self) -> io::Result<()> {
        #[cfg(windows)]
        return self.session.run_loop();
        #[cfg(not(windows))]
        crate::unsupported()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_different_model_is_a_change() {
        fn any_thread<T: Send + Sync>() {}
        any_thread::<TrayHandle>();

        let handle = TrayHandle::new();
        let model = TrayModel {
            tooltip: "a".into(),
            menu: vec![Entry::Separator],
        };
        assert!(!handle.replace(TrayModel::default()));
        assert!(handle.replace(model.clone()));
        assert!(!handle.clone().replace(model.clone()));
        assert!(handle.replace(TrayModel {
            tooltip: "b".into(),
            ..model
        }));
    }
}
