//! The Win32 side: a hidden window that other threads post to, and what lives on the tray's thread.

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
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
            Shell::{
                DefSubclassProc, NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT, NIN_BALLOONUSERCLICK,
                RemoveWindowSubclass, SetWindowSubclass,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EndMenu,
                GetMessageW, HWND_MESSAGE, KillTimer, MSG, PostMessageW, RegisterClassExW,
                SetTimer, TranslateMessage, WM_APP, WM_ENTERMENULOOP, WM_EXITMENULOOP,
                WM_NCDESTROY, WM_TIMER, WNDCLASSEXW,
            },
        },
    },
    w,
};

use super::{Entry, IconImage, Shared, TrayEvent, balloon, menu::MenuView};

/// Something in [`Shared`] changed.
const WM_CHANGED: u32 = WM_APP + 1;
/// What the shell sends about the notification.
const WM_BALLOON: u32 = WM_APP + 2;
/// An event waits for the app.
const WM_EVENT: u32 = WM_APP + 3;
/// The menu needs other items.
const WM_REBUILD: u32 = WM_APP + 4;
/// [`Shared::quit`] was set. Not [`WM_CHANGED`]: in a loop of the app the flag stays, and every later change would
/// close the menu.
const WM_QUIT_ASKED: u32 = WM_APP + 5;

/// The timer that tries again what the shell did not take.
const RETRY: usize = 1;
const RETRY_MS: u32 = 2000;

type OnEvent = Rc<dyn Fn(TrayEvent)>;

struct State {
    shared: Arc<Shared>,
    window: HWND,
    tray: TrayIcon,
    menu: MenuView,
    image: IconImage,
    tooltip: String,
}

/// What the event handlers reach. Apart from [`State`], so that a borrow of that one loses no event.
struct Events {
    /// The control window, which hands them to the app.
    window: HWND,
    on_event: OnEvent,
    waiting: VecDeque<TrayEvent>,
    /// The id of the notification on screen.
    notice: Option<String>,
}

thread_local! {
    // The event handlers must be `Send + Sync`, but they run on the thread that pumps messages, so what is not
    // `Send` lives here. `STATE` is only `try_borrow`ed: a shell call may deliver a message while a borrow is open.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    // Borrowed only to put in or take out, never across a call.
    static EVENTS: RefCell<Option<Events>> = const { RefCell::new(None) };
    /// Whether the popup menu is up.
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|state| state.try_borrow_mut().ok()?.as_mut().map(f))
}

fn with_events<R>(f: impl FnOnce(&mut Events) -> R) -> Option<R> {
    EVENTS.with_borrow_mut(|events| events.as_mut().map(f))
}

/// Queues `event` for the control window. `tray-icon` and `muda` report from inside their own window procedures,
/// which read their memory afterwards: the app, which may drop the tray, must not run there.
fn push(event: TrayEvent) {
    with_events(|events| {
        events.waiting.push_back(event);
        // SAFETY: a window of this thread, no pointers.
        unsafe { PostMessageW(events.window, WM_EVENT, 0, 0) };
    });
}

/// Calls the app for the oldest event, with no borrow open and nothing of the tray read afterwards, so it may do
/// anything: open a modal dialog, or drop the tray.
fn emit() {
    let next =
        with_events(|events| Some((events.waiting.pop_front()?, Rc::clone(&events.on_event))));
    if let Some((event, on_event)) = next.flatten() {
        if matches!(event, TrayEvent::Chosen(_)) {
            with_state(|state| state.menu.restore());
        }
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
        // The shell takes no change while there is no taskbar.
        let mut again = false;
        if let Some(image) = image {
            match icon(&image) {
                // One that Windows can not load never will.
                Err(e) => log::warn!("cannot load the tray icon: {e}"),
                Ok(icon) => match self.tray.set_icon(Some(icon)) {
                    Ok(()) => self.image = image,
                    Err(e) => {
                        log::debug!("cannot change the tray icon: {e}");
                        // Unless a newer one came meanwhile.
                        self.shared.pending().icon.get_or_insert(image);
                        again = true;
                    }
                },
            }
        }
        let tooltip = clip(&model.tooltip);
        if tooltip != self.tooltip {
            match self.tray.set_tooltip(Some(&tooltip)) {
                Ok(()) => self.tooltip = tooltip,
                Err(e) => {
                    log::debug!("cannot set the tray tooltip: {e}");
                    again = true;
                }
            }
        }
        if !self.menu.update(&model.menu) {
            if self.menu.is_empty() {
                self.rebuild(&model.menu);
            } else {
                // Behind a click on an old item that is already posted.
                // SAFETY: the control window, no pointers.
                unsafe { PostMessageW(self.window, WM_REBUILD, 0, 0) };
            }
        }
        if let Some(notice) = notice
            && balloon::show(self.window, WM_BALLOON, &self.image, &notice)
        {
            with_events(|events| events.notice = Some(notice.id));
        }
        // SAFETY: a timer of the control window without a callback.
        unsafe {
            if again {
                SetTimer(self.window, RETRY, RETRY_MS, None);
            } else {
                KillTimer(self.window, RETRY);
            }
        }
    }

    fn rebuild(&mut self, entries: &[Entry]) {
        if let Err(e) = self.menu.rebuild(entries) {
            log::warn!("cannot build the tray menu: {e}");
        }
    }

    /// The posted rebuild. While the menu is up it waits: closing the menu brings it here again.
    fn rebuild_closed(&mut self) {
        let entries = self.shared.pending().model.menu.clone();
        if !MENU_OPEN.get() && !self.menu.update(&entries) {
            self.rebuild(&entries);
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
        && let Some(id) = with_events(|events| events.notice.take()).flatten()
    {
        push(TrayEvent::NoticeClicked(id));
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
        // The menu runs a loop of its own: `pump` reads the flag only once that is over.
        WM_QUIT_ASKED => {
            if MENU_OPEN.get() {
                // SAFETY: no arguments; it ends the menu of this thread, if there is one.
                unsafe { EndMenu() };
            }
            0
        }
        WM_BALLOON => {
            on_balloon(window, (lparam as u32) & 0xFFFF);
            0
        }
        // The app may destroy this window in here.
        WM_EVENT => {
            emit();
            0
        }
        WM_REBUILD => {
            with_state(State::rebuild_closed);
            0
        }
        WM_TIMER if wparam == RETRY => {
            with_state(State::refresh);
            0
        }
        // SAFETY: forwards the arguments this procedure received.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// Watches the window of `tray-icon`, which owns the popup menu; `control` is the control window.
unsafe extern "system" fn menu_watch(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    control: usize,
) -> LRESULT {
    match message {
        WM_ENTERMENULOOP => MENU_OPEN.set(true),
        WM_EXITMENULOOP => {
            MENU_OPEN.set(false);
            // SAFETY: a handle value; a destroyed window makes it fail, which is ignored.
            unsafe { PostMessageW(control as HWND, WM_CHANGED, 0, 0) };
        }
        // SAFETY: removes this procedure from the window that calls it.
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(window, Some(menu_watch), id);
        },
        _ => {}
    }
    // SAFETY: forwards the arguments this procedure received.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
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

fn tell(shared: &Shared, message: u32) {
    let window = shared.window.load(Ordering::Acquire);
    if window != 0 {
        // SAFETY: PostMessageW takes any handle value; a destroyed window makes it fail, which is ignored.
        unsafe { PostMessageW(window as HWND, message, 0, 0) };
    }
}

pub fn wake(shared: &Shared) {
    tell(shared, WM_CHANGED);
}

pub fn wake_to_quit(shared: &Shared) {
    tell(shared, WM_QUIT_ASKED);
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
            push(TrayEvent::Chosen(event.id.0));
        })));
        TrayIconEvent::set_event_handler(Some(|event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                push(TrayEvent::Click);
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
        // SAFETY: the window of the tray just built, on this thread; the data is a handle value.
        unsafe {
            SetWindowSubclass(
                tray.window_handle() as HWND,
                Some(menu_watch),
                1,
                session.window.0 as usize,
            )
        };
        EVENTS.set(Some(Events {
            window: session.window.0,
            on_event,
            waiting: VecDeque::new(),
            notice: None,
        }));
        STATE.with(|state| {
            *state.borrow_mut() = Some(State {
                shared: Arc::clone(shared),
                window: session.window.0,
                tray,
                menu,
                image,
                tooltip,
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
        let events = EVENTS.take();
        // Dropped outside the borrow: removing the icon sends messages.
        let state = STATE.with(|state| state.borrow_mut().take());
        drop(state);
        MENU_OPEN.set(false);
        // The app's handler and what it holds, last: it may do anything.
        drop(events);
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, thread, time::Duration, time::Instant};

    use tray_icon::menu::{ContextMenu, MenuItemKind};
    use windows_sys::Win32::{
        Foundation::GENERIC_ALL,
        System::{
            DataExchange::COPYDATASTRUCT,
            StationsAndDesktops::{CreateDesktopW, SetThreadDesktop},
        },
        UI::{
            Shell::{NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW},
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, FindWindowW, GetMenuItemID, HMENU, MF_STRING,
                PM_REMOVE, PeekMessageW, RegisterWindowMessageW, SendMessageW, TPM_BOTTOMALIGN,
                TPM_LEFTALIGN, TrackPopupMenu, WM_COMMAND, WM_COPYDATA, WM_ENTERIDLE, WM_LBUTTONUP,
                WS_POPUP,
            },
        },
    };

    use super::*;
    use crate::tray::{Entry, Tray, TrayHandle, TrayModel, menu::tests::menu_handler};

    /// Dispatches the oldest message of this thread, if there is one.
    fn step() -> bool {
        // SAFETY: MSG is plain data and `message` a valid out pointer.
        unsafe {
            let mut message: MSG = mem::zeroed();
            let found = PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) != 0;
            if found {
                DispatchMessageW(&message);
            }
            found
        }
    }

    fn pump_all() {
        while step() {}
    }

    fn pump_until(what: &str, done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done() {
            assert!(Instant::now() < deadline, "{what}");
            if !step() {
                thread::sleep(Duration::from_millis(5));
            }
        }
    }

    fn events_to(window: &ControlWindow, on_event: impl Fn(TrayEvent) + 'static) {
        EVENTS.set(Some(Events {
            window: window.0,
            on_event: Rc::new(on_event),
            waiting: VecDeque::new(),
            notice: None,
        }));
    }

    #[test]
    fn events_wait_for_the_loop_and_keep_their_order() {
        let window = ControlWindow::new().unwrap();
        let got = Rc::new(RefCell::new(Vec::new()));
        events_to(&window, {
            let got = Rc::clone(&got);
            move |event| got.borrow_mut().push(event)
        });
        // As from inside a shell call that delivers a message while the state is borrowed.
        STATE.with_borrow_mut(|_| {
            push(TrayEvent::Click);
            push(TrayEvent::Chosen("a".into()));
        });
        assert!(got.borrow().is_empty(), "not inside the handler's caller");
        assert!(step());
        assert_eq!(*got.borrow(), [TrayEvent::Click], "one a message");
        pump_all();
        assert_eq!(
            *got.borrow(),
            [TrayEvent::Click, TrayEvent::Chosen("a".into())]
        );
        EVENTS.set(None);
    }

    #[test]
    fn the_app_may_destroy_the_control_window_from_its_handler() {
        let slot = Rc::new(RefCell::new(Some(ControlWindow::new().unwrap())));
        let calls = Rc::new(Cell::new(0));
        events_to(slot.borrow().as_ref().unwrap(), {
            let (slot, calls) = (Rc::clone(&slot), Rc::clone(&calls));
            move |_| {
                // What dropping the tray does.
                drop(EVENTS.take());
                drop(slot.borrow_mut().take());
                calls.set(calls.get() + 1);
            }
        });
        push(TrayEvent::Click);
        push(TrayEvent::Click);
        pump_all();
        assert_eq!(calls.get(), 1);
    }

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

    /// Runs `test` on a thread of a desktop of its own, which is never on screen: what that thread opens and asks
    /// the shell for stays there.
    fn off_screen(desktop: &str, test: impl FnOnce() + Send + 'static) {
        let name: Vec<u16> = desktop.encode_utf16().chain([0]).collect();
        let (done, waiting) = mpsc::channel();
        let thread = thread::spawn(move || {
            // SAFETY: `name` ends with NUL; the thread has no window yet. The desktop goes with the process.
            unsafe {
                let desktop = CreateDesktopW(
                    name.as_ptr(),
                    ptr::null(),
                    ptr::null(),
                    0,
                    GENERIC_ALL,
                    ptr::null(),
                );
                assert!(!desktop.is_null(), "{}", io::Error::last_os_error());
                assert_ne!(SetThreadDesktop(desktop), 0, "never on the user's desktop");
            }
            test();
            done.send(()).unwrap();
        });
        match waiting.recv_timeout(Duration::from_secs(60)) {
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("the thread hangs"),
            _ => thread
                .join()
                .unwrap_or_else(|e| std::panic::resume_unwind(e)),
        }
    }

    /// A window that is never shown.
    fn hidden_window(class: *const u16) -> HWND {
        // SAFETY: `class` is a static string of a registered class.
        let window = unsafe {
            CreateWindowExW(
                0,
                class,
                class,
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!window.is_null(), "{}", io::Error::last_os_error());
        window
    }

    /// Asks the owner to open the menu in `lparam`.
    const OPEN_MENU: u32 = WM_APP;

    thread_local! {
        static MENU_WAITS: RefCell<Option<mpsc::Sender<bool>>> = const { RefCell::new(None) };
        static SHELL_TOLD: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    }

    /// The window that owns the menu, as that of `tray-icon` does: it opens it from inside its procedure, and tells
    /// when the loop of the menu has nothing to do.
    unsafe extern "system" fn menu_owner(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        if message == OPEN_MENU {
            // SAFETY: the menu lives as long as the thread; no rectangle.
            unsafe {
                TrackPopupMenu(
                    lparam as HMENU,
                    TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                    0,
                    0,
                    0,
                    window,
                    ptr::null(),
                )
            };
            return 0;
        }
        if message == WM_ENTERIDLE
            && let Some(waits) = MENU_WAITS.take()
        {
            let _ = waits.send(MENU_OPEN.get());
        }
        // SAFETY: forwards the arguments this procedure received.
        unsafe { DefSubclassProc(window, message, wparam, lparam) }
    }

    #[test]
    fn quit_ends_the_loop_while_the_menu_is_open() {
        off_screen("nuk-desktop-test-menu", || {
            let handle = TrayHandle::new();
            let control = ControlWindow::new().unwrap();
            handle
                .shared
                .window
                .store(control.0 as isize, Ordering::Release);
            let owner = hidden_window(w!("STATIC"));
            // SAFETY: a window and a menu of this thread; static text.
            let menu = unsafe {
                SetWindowSubclass(owner, Some(menu_watch), 1, control.0 as usize);
                SetWindowSubclass(owner, Some(menu_owner), 2, 0);
                let menu = CreatePopupMenu();
                AppendMenuW(menu, MF_STRING, 1, w!("Record"));
                menu
            };
            // Twice: the second loop is not ended by what was asked of the first.
            for _ in 0..2 {
                let (waits, waiting) = mpsc::channel();
                MENU_WAITS.set(Some(waits));
                let other = handle.clone();
                let quitter = thread::spawn(move || {
                    let open = waiting.recv().unwrap();
                    other.quit();
                    open
                });
                post(owner, OPEN_MENU, 0, menu as LPARAM);
                pump(&handle.shared).unwrap();
                assert!(quitter.join().unwrap(), "the menu was up");
                assert!(!MENU_OPEN.get(), "and is closed");
            }
        });
    }

    /// Takes what `Shell_NotifyIconW` sends to the taskbar.
    unsafe extern "system" fn taskbar(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_COPYDATA {
            // SAFETY: WM_COPYDATA carries a COPYDATASTRUCT with `cbData` bytes, alive for this call.
            let bytes = unsafe {
                let data = &*(lparam as *const COPYDATASTRUCT);
                std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize).to_vec()
            };
            SHELL_TOLD.with_borrow_mut(|told| told.push(bytes));
            return 1;
        }
        // SAFETY: forwards the arguments this procedure received.
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    /// How often the shell was given `text`.
    fn shell_was_told(text: &str) -> usize {
        let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        SHELL_TOLD.with_borrow(|told| {
            told.iter()
                .filter(|bytes| bytes.windows(text.len()).any(|part| part == text))
                .count()
        })
    }

    #[test]
    fn a_notification_waits_for_the_tray_and_a_newer_one_replaces_it() {
        off_screen("nuk-desktop-test-notice", || {
            let _handler = menu_handler();
            let class = w!("Shell_TrayWnd");
            // SAFETY: plain data with a static name and a procedure of this module.
            unsafe {
                RegisterClassExW(&WNDCLASSEXW {
                    cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(taskbar),
                    lpszClassName: class,
                    ..mem::zeroed()
                })
            };
            let shell = hidden_window(class);
            // SAFETY: a static string.
            let found = unsafe { FindWindowW(class, ptr::null()) };
            assert_eq!(found, shell, "the real taskbar is out of reach");

            let handle = TrayHandle::new();
            handle.notify("old", "Old title", "old text");
            handle.notify("new", "New title", "new text");
            assert_eq!(shell_was_told("title"), 0, "nothing without a tray");

            let events = Rc::new(RefCell::new(Vec::new()));
            let tray = Tray::new(&handle, square([0, 0, 0, 255]), {
                let events = Rc::clone(&events);
                move |event| events.borrow_mut().push(event)
            })
            .unwrap();
            assert_eq!(shell_was_told("New title"), 1);
            assert_eq!(shell_was_told("new text"), 1);
            assert_eq!(shell_was_told("Old title"), 0);
            // It is the newer one that a click is about.
            let control = with_state(|state| state.window).unwrap();
            send(control, WM_BALLOON, 0, NIN_BALLOONUSERCLICK as LPARAM);
            pump_all();
            assert_eq!(*events.borrow(), [TrayEvent::NoticeClicked("new".into())]);
            drop(tray);
        });
    }

    fn square(colour: [u8; 4]) -> IconImage {
        IconImage::Rgba {
            data: colour.repeat(16 * 16),
            width: 16,
            height: 16,
        }
    }

    fn red_of(image: &IconImage) -> u8 {
        match image {
            IconImage::Rgba { data, .. } => data[0],
            IconImage::Resource(_) => panic!("pixels"),
        }
    }

    fn record(text: &str) -> Entry {
        Entry::Check {
            id: "record".into(),
            text: text.into(),
            checked: false,
            enabled: true,
        }
    }

    fn command(id: &str) -> Entry {
        Entry::Command {
            id: id.into(),
            text: id.into(),
            enabled: true,
        }
    }

    /// The window of the tray icon and the command id of the first menu item.
    fn targets() -> (HWND, WPARAM) {
        with_state(|state| {
            let menu = state.menu.root.hpopupmenu() as _;
            // SAFETY: the menu lives in the state.
            let item = unsafe { GetMenuItemID(menu, 0) };
            (state.tray.window_handle() as HWND, item as WPARAM)
        })
        .unwrap()
    }

    fn items() -> usize {
        with_state(|state| state.menu.root.items().len()).unwrap()
    }

    /// The message number is `tray-icon`'s own.
    const TRAY_ICON_MESSAGE: u32 = 6002;

    fn post(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) {
        // SAFETY: a window of a live tray icon, no pointers.
        unsafe { PostMessageW(window, message, wparam, lparam) };
    }

    fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) {
        // SAFETY: as above.
        unsafe { SendMessageW(window, message, wparam, lparam) };
    }

    /// Clicks and menu messages are sent as the shell and the menu would send them, so nothing opens and no focus
    /// moves.
    #[test]
    #[ignore = "puts an icon in the notification area for a moment; run with --ignored"]
    fn a_real_tray_takes_changes_and_reports_clicks() {
        let _handler = menu_handler();
        let handle = TrayHandle::new();
        handle.set(TrayModel {
            tooltip: "nuk-desktop test".into(),
            menu: vec![record("Record")],
        });
        let events = Rc::new(RefCell::new(Vec::new()));
        let tray = Tray::new(&handle, square([0, 0, 0, 255]), {
            let events = Rc::clone(&events);
            let handle = handle.clone();
            move |event| {
                if matches!(event, TrayEvent::Chosen(_)) {
                    handle.quit();
                }
                events.borrow_mut().push(event);
            }
        })
        .unwrap();
        let taken = || mem::take(&mut *events.borrow_mut());

        // A change that needs other items, with a choice posted right behind it.
        let other = handle.clone();
        thread::spawn(move || {
            other.set(TrayModel {
                tooltip: "changed".into(),
                menu: vec![record("Recording"), command("stop")],
            });
            other.set_icon(square([255, 0, 0, 255]));
        })
        .join()
        .unwrap();
        let (window, item) = targets();
        post(window, TRAY_ICON_MESSAGE, 0, WM_LBUTTONUP as LPARAM);
        post(window, WM_COMMAND, item, 0);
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
            taken(),
            [TrayEvent::Click, TrayEvent::Chosen("record".into())]
        );
        assert_eq!(items(), 2);
        with_state(|state| {
            assert_eq!(state.tooltip, "changed");
            assert_eq!(red_of(&state.image), 255);
            let MenuItemKind::Check(check) = &state.menu.root.items()[0] else {
                panic!("the check item");
            };
            assert!(!check.is_checked(), "the click left no mark");
        })
        .unwrap();
        pump_all();

        // While the menu is up, other items wait; its choice is posted as it closes.
        let (window, item) = targets();
        send(window, WM_ENTERMENULOOP, 1, 0);
        handle.set(TrayModel {
            tooltip: "changed".into(),
            menu: vec![command("other")],
        });
        pump_all();
        assert_eq!(items(), 2);
        send(window, WM_EXITMENULOOP, 1, 0);
        post(window, WM_COMMAND, item, 0);
        pump_all();
        assert_eq!(taken(), [TrayEvent::Chosen("record".into())]);
        assert_eq!(items(), 1);

        // An event while the state is borrowed is kept.
        with_state(|_| send(window, TRAY_ICON_MESSAGE, 0, WM_LBUTTONUP as LPARAM)).unwrap();
        assert_eq!(taken(), []);
        pump_all();
        assert_eq!(taken(), [TrayEvent::Click]);

        // The shell forgets the icon, as without a taskbar: changes fail and are tried again.
        for id in 1..32 {
            // SAFETY: NOTIFYICONDATAW is plain data; this names an icon of our own window.
            unsafe {
                let mut data: NOTIFYICONDATAW = mem::zeroed();
                data.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32;
                data.hWnd = window;
                data.uID = id;
                Shell_NotifyIconW(NIM_DELETE, &data);
            }
        }
        handle.set(TrayModel {
            tooltip: "later".into(),
            menu: vec![command("other")],
        });
        handle.set_icon(square([0, 255, 0, 255]));
        pump_all();
        with_state(|state| {
            assert_eq!(state.tooltip, "changed");
            assert_eq!(red_of(&state.image), 255);
            assert!(state.shared.pending().icon.is_some(), "the picture is kept");
        })
        .unwrap();
        // The taskbar is back, and nothing changes in the model.
        // SAFETY: a static string.
        let back = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        send(window, back, 0, 0);
        pump_until("the timer brings the changes", || {
            with_state(|state| state.tooltip == "later" && red_of(&state.image) == 0).unwrap()
        });
        let control = with_state(|state| state.window).unwrap();
        // SAFETY: asks for a timer of our own window.
        assert_eq!(unsafe { KillTimer(control, RETRY) }, 0, "no timer is left");

        let second = Tray::new(&handle, IconImage::Resource(1), |_| {});
        assert_eq!(
            second.err().map(|e| e.kind()),
            Some(io::ErrorKind::AlreadyExists)
        );
        drop(tray);
        assert!(with_state(|_| ()).is_none());

        // A tray dropped by its own handler, with a second click already on the way.
        let slot = Rc::new(RefCell::new(None));
        let calls = Rc::new(Cell::new(0));
        let tray = Tray::new(&handle, square([0, 0, 255, 255]), {
            let (slot, calls) = (Rc::clone(&slot), Rc::clone(&calls));
            move |_| {
                calls.set(calls.get() + 1);
                let tray: Option<Tray> = slot.borrow_mut().take();
                drop(tray);
            }
        })
        .unwrap();
        *slot.borrow_mut() = Some(tray);
        let window = with_state(|state| state.tray.window_handle() as HWND).unwrap();
        post(window, TRAY_ICON_MESSAGE, 0, WM_LBUTTONUP as LPARAM);
        post(window, TRAY_ICON_MESSAGE, 0, WM_LBUTTONUP as LPARAM);
        pump_all();
        assert_eq!(calls.get(), 1);
        assert!(slot.borrow().is_none());
        assert!(with_state(|_| ()).is_none());
    }
}
