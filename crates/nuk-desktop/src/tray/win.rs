//! The Win32 side: a hidden window that other threads post to, and what lives on the tray's thread.

use std::{
    cell::RefCell,
    io, mem, ptr,
    rc::Rc,
    sync::{Arc, atomic::Ordering},
};

use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent, menu::MenuEvent,
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT, NIN_BALLOONUSERCLICK},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
                HWND_MESSAGE, MSG, PostMessageW, RegisterClassExW, TranslateMessage, WM_APP,
                WNDCLASSEXW,
            },
        },
    },
    w,
};

use super::{IconImage, Shared, TrayEvent, balloon, menu::MenuView};

/// Something in [`Shared`] changed.
const WM_CHANGED: u32 = WM_APP + 1;
/// What the shell sends about the notification.
const WM_BALLOON: u32 = WM_APP + 2;

type OnEvent = Rc<dyn Fn(TrayEvent)>;

struct State {
    shared: Arc<Shared>,
    on_event: OnEvent,
    window: HWND,
    tray: TrayIcon,
    menu: MenuView,
    image: IconImage,
    tooltip: String,
    /// The id of the notification on screen.
    notice: Option<String>,
}

thread_local! {
    // The event handlers must be `Send + Sync`, but they run on the thread that pumps messages, so what is not
    // `Send` lives here. Handlers only `try_borrow`: a shell call may deliver a message while a borrow is open.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|state| state.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Calls the app with no borrow open, so it may do anything, a modal dialog included.
fn emit(event: TrayEvent) {
    if let Some(on_event) = with_state(|state| Rc::clone(&state.on_event)) {
        on_event(event);
    }
}

fn icon(image: &IconImage) -> io::Result<Icon> {
    match image {
        IconImage::Resource(id) => Icon::from_resource(*id, None),
        IconImage::Rgba {
            data,
            width,
            height,
        } => Icon::from_rgba(data.clone(), *width, *height),
    }
    .map_err(io::Error::other)
}

/// The shell keeps 128 UTF-16 units with the closing NUL, and `tray-icon` cuts without leaving room for it.
fn clip(tooltip: &str) -> String {
    let mut units = 0;
    tooltip
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 127
        })
        .collect()
}

impl State {
    /// Shows what changed in [`Shared`].
    fn refresh(&mut self) {
        let (model, image, notice) = {
            let mut pending = self.shared.pending();
            (
                pending.model.clone(),
                pending.icon.take(),
                pending.notice.take(),
            )
        };
        if let Some(image) = image {
            match icon(&image)
                .and_then(|icon| self.tray.set_icon(Some(icon)).map_err(io::Error::other))
            {
                Ok(()) => self.image = image,
                Err(e) => log::warn!("cannot change the tray icon: {e}"),
            }
        }
        let tooltip = clip(&model.tooltip);
        if tooltip != self.tooltip {
            match self.tray.set_tooltip(Some(&tooltip)) {
                Ok(()) => self.tooltip = tooltip,
                Err(e) => log::debug!("cannot set the tray tooltip: {e}"),
            }
        }
        if let Err(e) = self.menu.apply(&model.menu) {
            log::warn!("cannot build the tray menu: {e}");
        }
        if let Some(notice) = notice
            && balloon::show(self.window, WM_BALLOON, &self.image, &notice)
        {
            self.notice = Some(notice.id);
        }
    }
}

fn on_balloon(window: HWND, code: u32) {
    if matches!(
        code,
        NIN_BALLOONUSERCLICK | NIN_BALLOONTIMEOUT | NIN_BALLOONHIDE
    ) {
        // Before the callback, which may show the next one.
        balloon::remove(window);
    }
    if code == NIN_BALLOONUSERCLICK
        && let Some(id) = with_state(|state| state.notice.take()).flatten()
    {
        emit(TrayEvent::NoticeClicked(id));
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CHANGED => {
            with_state(State::refresh);
            0
        }
        WM_BALLOON => {
            on_balloon(window, (lparam as u32) & 0xFFFF);
            0
        }
        // SAFETY: forwards the arguments this procedure received.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// A message-only window, destroyed on drop.
struct ControlWindow(HWND);

impl ControlWindow {
    fn new() -> io::Result<Self> {
        let class = w!("nuk-desktop-tray-control");
        // SAFETY: a null module name gives this exe's handle.
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        let registration = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            // SAFETY: WNDCLASSEXW is plain data; all-zero means none for the rest.
            ..unsafe { mem::zeroed() }
        };
        // SAFETY: `registration` is initialised and `class` is static; a second registration fails harmlessly.
        unsafe { RegisterClassExW(&registration) };
        // SAFETY: the class is registered; HWND_MESSAGE as parent makes a message-only window.
        let window = unsafe {
            CreateWindowExW(
                0,
                class,
                class,
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(window))
    }
}

impl Drop for ControlWindow {
    fn drop(&mut self) {
        // SAFETY: created by `new` on this thread; the type is not `Send`.
        unsafe { DestroyWindow(self.0) };
    }
}

pub fn wake(shared: &Shared) {
    let window = shared.window.load(Ordering::Acquire);
    if window != 0 {
        // SAFETY: PostMessageW takes any handle value; a destroyed window makes it fail, which is ignored.
        unsafe { PostMessageW(window as HWND, WM_CHANGED, 0, 0) };
    }
}

fn pump(shared: &Shared) -> io::Result<()> {
    // SAFETY: MSG is plain data; all-zero is a valid empty value.
    let mut message: MSG = unsafe { mem::zeroed() };
    let result = loop {
        if shared.quit.load(Ordering::Acquire) {
            break Ok(());
        }
        // SAFETY: `message` is a valid out pointer; a null window means every message of this thread.
        match unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) } {
            0 => break Ok(()),
            -1 => break Err(io::Error::last_os_error()),
            // SAFETY: `message` was just filled by GetMessageW.
            _ => unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            },
        }
    };
    shared.quit.store(false, Ordering::Release);
    result
}

/// The tray of this thread, removed on drop.
pub struct Session {
    shared: Arc<Shared>,
    window: ControlWindow,
}

impl Session {
    pub fn start(shared: &Arc<Shared>, image: IconImage, on_event: OnEvent) -> io::Result<Self> {
        if STATE.with(|state| state.borrow().is_some()) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "this thread already has a tray",
            ));
        }
        let window = ControlWindow::new()?;
        // Before reading what is pending, so no later change goes unposted.
        shared.window.store(window.0 as isize, Ordering::Release);
        let session = Self {
            shared: Arc::clone(shared),
            window,
        };
        let (image, tooltip) = {
            let mut pending = shared.pending();
            (
                pending.icon.take().unwrap_or(image),
                clip(&pending.model.tooltip),
            )
        };
        let menu = MenuView::default();
        MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
            let id = event.id.0;
            with_state(|state| state.menu.restore(&id));
            emit(TrayEvent::Chosen(id));
        })));
        TrayIconEvent::set_event_handler(Some(|event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                emit(TrayEvent::Click);
            }
        }));
        // The tooltip goes in here: without a taskbar yet, a later change to it would be lost.
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu.root.clone()))
            .with_menu_on_left_click(false)
            .with_tooltip(&tooltip)
            .with_icon(icon(&image)?)
            .build()
            .map_err(io::Error::other)?;
        STATE.with(|state| {
            *state.borrow_mut() = Some(State {
                shared: Arc::clone(shared),
                on_event,
                window: session.window.0,
                tray,
                menu,
                image,
                tooltip,
                notice: None,
            });
        });
        with_state(State::refresh);
        Ok(session)
    }

    pub fn run_loop(&self) -> io::Result<()> {
        pump(&self.shared)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shared.window.store(0, Ordering::Release);
        balloon::remove(self.window.0);
        // Dropped outside the borrow: removing the icon sends messages.
        let state = STATE.with(|state| state.borrow_mut().take());
        drop(state);
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, thread, time::Duration};

    use tray_icon::menu::{ContextMenu, MenuItemKind};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMenuItemID, WM_COMMAND, WM_LBUTTONUP};

    use super::*;
    use crate::tray::{Entry, Tray, TrayHandle, TrayModel};

    #[test]
    fn a_tooltip_is_cut_to_what_the_shell_keeps() {
        assert_eq!(clip("short"), "short");
        assert_eq!(clip(&"x".repeat(200)).len(), 127);
        // A pair of UTF-16 units is not split.
        let tooltip = "x".repeat(126) + "\u{1f3a4}";
        assert_eq!(clip(&tooltip).len(), 126);
    }

    #[test]
    fn quit_from_another_thread_ends_the_loop() {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let handle = TrayHandle::new();
            let window = ControlWindow::new().unwrap();
            handle
                .shared
                .window
                .store(window.0 as isize, Ordering::Release);
            // Before the loop.
            handle.quit();
            pump(&handle.shared).unwrap();
            // While it waits, or just before: both end it.
            let other = handle.clone();
            let quitter = thread::spawn(move || other.quit());
            pump(&handle.shared).unwrap();
            quitter.join().unwrap();
            tx.send(()).unwrap();
        });
        rx.recv_timeout(Duration::from_secs(60))
            .expect("the loop ends");
    }

    /// Clicks are posted as the shell and the menu would send them, so nothing opens and no focus moves. The
    /// message number is `tray-icon`'s own.
    #[test]
    #[ignore = "puts an icon in the notification area for a moment; run with --ignored"]
    fn a_real_tray_takes_changes_and_reports_clicks() {
        const TRAY_ICON_MESSAGE: u32 = 6002;

        let handle = TrayHandle::new();
        let model = TrayModel {
            tooltip: "nuk-desktop test".into(),
            menu: vec![Entry::Check {
                id: "record".into(),
                text: "Record".into(),
                checked: false,
                enabled: true,
            }],
        };
        handle.set(model.clone());
        let events = Rc::new(RefCell::new(Vec::new()));
        let tray = Tray::new(
            &handle,
            IconImage::Rgba {
                data: [0, 0, 0, 255].repeat(16 * 16),
                width: 16,
                height: 16,
            },
            {
                let events = Rc::clone(&events);
                let handle = handle.clone();
                move |event| {
                    if matches!(event, TrayEvent::Chosen(_)) {
                        handle.quit();
                    }
                    events.borrow_mut().push(event);
                }
            },
        )
        .unwrap();

        let other = handle.clone();
        thread::spawn(move || {
            other.set(TrayModel {
                tooltip: "changed".into(),
                ..model
            });
            other.set_icon(IconImage::Rgba {
                data: [255, 0, 0, 255].repeat(16 * 16),
                width: 16,
                height: 16,
            });
        })
        .join()
        .unwrap();

        let (window, item) = with_state(|state| {
            let menu = state.menu.root.hpopupmenu() as _;
            // SAFETY: the menu lives in the state; position 0 is the check item.
            let item = unsafe { GetMenuItemID(menu, 0) };
            (state.tray.window_handle() as HWND, item)
        })
        .unwrap();
        // SAFETY: posts to the window of a live tray icon, no pointers.
        unsafe {
            PostMessageW(window, TRAY_ICON_MESSAGE, 0, WM_LBUTTONUP as LPARAM);
            PostMessageW(window, WM_COMMAND, item as WPARAM, 0);
        }
        // Ends a loop that never hears the clicks, so the test fails instead of hanging.
        let (done, waiting) = mpsc::channel::<()>();
        let watchdog = handle.clone();
        thread::spawn(move || {
            if waiting.recv_timeout(Duration::from_secs(30)) == Err(mpsc::RecvTimeoutError::Timeout)
            {
                watchdog.quit();
            }
        });
        tray.run_loop().unwrap();
        drop(done);

        assert_eq!(
            *events.borrow(),
            [TrayEvent::Click, TrayEvent::Chosen("record".into())]
        );
        with_state(|state| {
            assert_eq!(state.tooltip, "changed");
            assert!(matches!(&state.image, IconImage::Rgba { data, .. } if data[0] == 255));
            let MenuItemKind::Check(check) = &state.menu.root.items()[0] else {
                panic!("the check item");
            };
            assert!(!check.is_checked(), "the click left no mark");
        })
        .unwrap();
        let second = Tray::new(&handle, IconImage::Resource(1), |_| {});
        assert_eq!(
            second.err().map(|e| e.kind()),
            Some(io::ErrorKind::AlreadyExists)
        );
        drop(tray);
        assert!(with_state(|_| ()).is_none());
    }
}
