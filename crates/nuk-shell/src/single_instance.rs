//! One instance per user session (feature `single-instance`): a named mutex for ownership and a named pipe
//! that carries the second launch's arguments to the first.
//!
//! The pipe, rather than finding a window and sending `WM_COPYDATA`, because it does not depend on a window
//! existing (the app may sit hidden in the tray or still be starting), needs no window class or subclass, and is
//! testable in one process.
//!
//! ```ignore
//! // First thing in main(), before Platform::init():
//! let guard = match nuk_shell::single_instance::acquire("dev.example.app")? {
//!     Instance::Primary(g) => g,
//!     Instance::Secondary => return Ok(()),   // the arguments are already with the first instance
//! };
//! // ... after Platform::init() and creating the window:
//! guard.on_activate(move |a| { /* bring the window to front, look at a.args */ });
//! ```
//!
//! Wire format: `b"NUK1"`, a `u32` LE argument count, then the working directory and each argument as a
//! `u32` LE byte length plus UTF-8 bytes. At most 64 KiB. The reader rejects anything malformed or oversized and
//! never panics.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED,
    GENERIC_WRITE, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_MODE, OPEN_EXISTING, PIPE_ACCESS_INBOUND,
    ReadFile, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    WaitNamedPipeW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, GetCurrentProcessId, INFINITE, ResetEvent, SetEvent, WaitForMultipleObjects};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{HRESULT, PCWSTR};

const MAGIC: &[u8; 4] = b"NUK1";
/// Upper bound of one message.
const MAX_MESSAGE: usize = 64 * 1024;
/// A client that connects must deliver its whole message within this time.
const READ_TIMEOUT: Duration = Duration::from_secs(2);
/// How long the second instance waits for the pipe of a first instance that is still starting.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// What a second launch forwards to the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activation {
    /// The command-line arguments of the second launch, without the executable.
    pub args: Vec<String>,
    /// Its working directory.
    pub cwd: PathBuf,
}

/// The outcome of [`acquire`].
pub enum Instance {
    /// This is the first instance. Keep the guard for the life of the app.
    Primary(InstanceGuard),
    /// Another instance runs. Its arguments were forwarded; return from `main`.
    Secondary,
}

type Sink = Arc<dyn Fn(Activation) + Send + Sync>;

/// Activations that arrived and the UI callback state, shared between the pipe thread and the UI thread.
#[derive(Default)]
struct Delivery {
    pending: Vec<Activation>,
    /// `on_activate` was called: new activations are delivered through the event loop.
    ready: bool,
}

type Callback = Rc<RefCell<Box<dyn FnMut(Activation)>>>;

thread_local! {
    /// The UI-thread callbacks, by guard id (the guard itself is `Send`, the callbacks are not).
    static CALLBACKS: RefCell<HashMap<u64, Callback>> = RefCell::new(HashMap::new());
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Proof that this process owns the instance. Dropping it releases the mutex and stops the pipe thread.
pub struct InstanceGuard {
    id: u64,
    _mutex: OwnedHandle,
    listener: Option<Listener>,
    delivery: Arc<Mutex<Delivery>>,
}

impl InstanceGuard {
    /// Call on the UI thread after `Platform::init()`. Activations that arrived before this call are delivered
    /// now. Later ones are delivered on the UI thread through the event loop.
    pub fn on_activate(&self, f: impl FnMut(Activation) + 'static) {
        CALLBACKS.with(|c| c.borrow_mut().insert(self.id, Rc::new(RefCell::new(Box::new(f)))));
        let has_pending = {
            let mut d = self.delivery.lock().unwrap_or_else(|e| e.into_inner());
            d.ready = true;
            !d.pending.is_empty()
        };
        if has_pending {
            deliver(self.id, &self.delivery);
        }
    }

    /// `false` when the pipe name was taken by someone else: this instance runs, but gets no activations.
    pub fn can_activate(&self) -> bool {
        self.listener.is_some()
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // Works on the UI thread; elsewhere the entry is simply left behind (the listener is stopped below).
        let _ = CALLBACKS.try_with(|c| c.borrow_mut().remove(&self.id));
        self.listener.take();
    }
}

/// Run the callback for every pending activation (UI thread).
fn deliver(id: u64, delivery: &Arc<Mutex<Delivery>>) {
    let Some(callback) = CALLBACKS.with(|c| c.borrow().get(&id).cloned()) else { return };
    let batch = std::mem::take(&mut delivery.lock().unwrap_or_else(|e| e.into_inner()).pending);
    for a in batch {
        // `try_borrow_mut`: a callback that re-enters the event loop must not be called twice at once.
        if let Ok(mut f) = callback.try_borrow_mut() {
            f(a);
        }
    }
}

/// Is `id` usable in kernel object names? `^[A-Za-z0-9._-]{1,64}$`.
fn valid_app_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn bad_id() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "app id must match ^[A-Za-z0-9._-]{1,64}$")
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn win_err(e: windows::core::Error) -> io::Error {
    io::Error::from_raw_os_error(e.code().0 & 0xffff)
}

fn is_code(e: &windows::core::Error, code: windows::Win32::Foundation::WIN32_ERROR) -> bool {
    e.code() == HRESULT::from_win32(code.0)
}

struct Names {
    mutex: String,
    pipe: String,
}

fn names(app_id: &str) -> io::Result<Names> {
    if !valid_app_id(app_id) {
        return Err(bad_id());
    }
    let mut session = 0u32;
    // SAFETY: `session` outlives the call; failure leaves session 0, which only affects the pipe name.
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    Ok(Names { mutex: format!(r"Local\nuk.{app_id}.instance"), pipe: format!(r"\\.\pipe\nuk.{app_id}.{session}") })
}

/// Claim the instance for `app_id`. Call first in `main()`, before `Platform::init()`.
///
/// The first call returns [`Instance::Primary`]. Any later call, in this process or another, forwards this
/// process's arguments and working directory to the first and returns [`Instance::Secondary`].
pub fn acquire(app_id: &str) -> io::Result<Instance> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let delivery = Arc::new(Mutex::new(Delivery::default()));
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let sink: Sink = {
        let delivery = delivery.clone();
        Arc::new(move |a| {
            let ready = {
                let mut d = delivery.lock().unwrap_or_else(|e| e.into_inner());
                d.pending.push(a);
                d.ready
            };
            if ready {
                let delivery = delivery.clone();
                // Fails only when the event loop is gone (the app is quitting): nothing to deliver to.
                let _ = slint::invoke_from_event_loop(move || deliver(id, &delivery));
            }
        })
    };
    acquire_impl(app_id, args, cwd, sink, delivery, id)
}

fn acquire_impl(app_id: &str, args: Vec<String>, cwd: PathBuf, sink: Sink, delivery: Arc<Mutex<Delivery>>, id: u64) -> io::Result<Instance> {
    let names = names(app_id)?;
    let mutex_name = wide(&names.mutex);
    // SAFETY: `mutex_name` is NUL-terminated and outlives the call. `GetLastError` is read straight after it.
    let created = unsafe { CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr())) };
    // SAFETY: no precondition; nothing ran between `CreateMutexW` and here that could reset the error.
    let last = unsafe { GetLastError() };
    let mutex = created.map_err(win_err)?;
    // SAFETY: `CreateMutexW` returned a new handle, which nothing else owns.
    let mutex = unsafe { OwnedHandle::from_raw_handle(mutex.0) };

    if last == ERROR_ALREADY_EXISTS {
        forward(&names.pipe, &encode(&Activation { args, cwd }));
        return Ok(Instance::Secondary);
    }

    let listener = match Listener::start(&names.pipe, sink) {
        Ok(l) => Some(l),
        Err(e) => {
            // The name is squatted or the system refused: run anyway, without activation.
            eprintln!("nuk-shell: single instance: no activation pipe ({e}); a second launch cannot reach this instance");
            None
        }
    };
    Ok(Instance::Primary(InstanceGuard { id, _mutex: mutex, listener, delivery }))
}

// --- wire format ---

fn encode(a: &Activation) -> Vec<u8> {
    fn put(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    let mut out = Vec::from(MAGIC.as_slice());
    out.extend_from_slice(&(a.args.len() as u32).to_le_bytes());
    put(&mut out, &a.cwd.to_string_lossy());
    for s in &a.args {
        put(&mut out, s);
    }
    out
}

/// `None` for anything that is not exactly a well-formed message.
fn decode(bytes: &[u8]) -> Option<Activation> {
    if bytes.len() > MAX_MESSAGE || bytes.get(..4)? != MAGIC {
        return None;
    }
    let mut rest = &bytes[4..];
    let mut take = |n: usize| -> Option<&[u8]> {
        let (head, tail) = rest.split_at_checked(n)?;
        rest = tail;
        Some(head)
    };
    let count = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    // Each string needs at least its 4 length bytes, so a count the message cannot hold is malformed.
    if count > bytes.len() / 4 {
        return None;
    }
    let mut string = || -> Option<String> {
        let len = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        String::from_utf8(take(len)?.to_vec()).ok()
    };
    let cwd = PathBuf::from(string()?);
    let args = (0..count).map(|_| string()).collect::<Option<Vec<_>>>()?;
    rest.is_empty().then_some(Activation { args, cwd })
}

// --- the secondary instance ---

/// Send `message` to the pipe of the first instance, waiting up to [`CONNECT_TIMEOUT`] for it to appear. Errors
/// are ignored: the first instance exists (the mutex says so), and a lost activation only means no focus change.
fn forward(pipe: &str, message: &[u8]) {
    // The first instance may take the foreground even though this process started it.
    // SAFETY: no preconditions.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let name = wide(pipe);
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    loop {
        // SAFETY: `name` is NUL-terminated and outlives the call.
        let file = unsafe {
            CreateFileW(PCWSTR(name.as_ptr()), GENERIC_WRITE.0, FILE_SHARE_MODE(0), None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None)
        };
        match file {
            Ok(h) => {
                // SAFETY: `CreateFileW` returned a new handle, which nothing else owns.
                let file = unsafe { OwnedHandle::from_raw_handle(h.0) };
                let mut written = 0u32;
                // SAFETY: `file` is a valid pipe handle; `message` and `written` outlive the call.
                let _ = unsafe { WriteFile(HANDLE(file.as_raw_handle()), Some(message), Some(&mut written), None) };
                return;
            }
            Err(e) if is_code(&e, ERROR_PIPE_BUSY) => {
                // The first instance is reading another message: wait for the pipe to be free.
                // SAFETY: `name` is NUL-terminated and outlives the call.
                let _ = unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), 100) };
            }
            Err(e) if is_code(&e, ERROR_FILE_NOT_FOUND) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return,
        }
        if Instant::now() >= deadline {
            return;
        }
    }
}

// --- the first instance ---

struct Listener {
    stop: OwnedHandle,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    fn start(pipe_name: &str, sink: Sink) -> io::Result<Listener> {
        let name = wide(pipe_name);
        // SAFETY: `name` is NUL-terminated and outlives the call. One instance only, reused for every client.
        // Default security: other users cannot write. Remote clients are rejected.
        let pipe = unsafe {
            CreateNamedPipeW(
                PCWSTR(name.as_ptr()),
                PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                MAX_MESSAGE as u32,
                0,
                None,
            )
        };
        if pipe.is_invalid() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `CreateNamedPipeW` returned a new handle, which nothing else owns.
        let pipe = unsafe { OwnedHandle::from_raw_handle(pipe.0) };
        // SAFETY: no preconditions; a manual-reset event, not signalled.
        let stop = unsafe { CreateEventW(None, true, false, None) }.map_err(win_err)?;
        // SAFETY: `CreateEventW` returned a new handle, which nothing else owns.
        let stop = unsafe { OwnedHandle::from_raw_handle(stop.0) };
        let stop_for_thread = stop.try_clone()?;
        let thread = std::thread::Builder::new().name("nuk-single-instance".into()).spawn(move || serve(&pipe, &stop_for_thread, &sink))?;
        Ok(Listener { stop, thread: Some(thread) })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: `self.stop` is a valid event handle.
        let _ = unsafe { SetEvent(HANDLE(self.stop.as_raw_handle())) };
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn handle(h: &OwnedHandle) -> HANDLE {
    HANDLE(h.as_raw_handle())
}

fn new_event() -> Option<OwnedHandle> {
    // SAFETY: no preconditions; a manual-reset event, not signalled.
    let e = unsafe { CreateEventW(None, true, false, None) }.ok()?;
    // SAFETY: `CreateEventW` returned a new handle, which nothing else owns.
    Some(unsafe { OwnedHandle::from_raw_handle(e.0) })
}

/// Wait for `io_done` or `stop`, at most `timeout` (`None` = forever).
#[derive(PartialEq, Eq)]
enum Wake {
    Done,
    Stop,
    Timeout,
}

fn wait(io_done: HANDLE, stop: HANDLE, timeout: Option<Duration>) -> Wake {
    let ms = timeout.map_or(INFINITE, |t| t.as_millis().min(u128::from(INFINITE - 1)) as u32);
    // SAFETY: both handles are valid events for the duration of the call.
    let r = unsafe { WaitForMultipleObjects(&[io_done, stop], false, ms) };
    if r == WAIT_OBJECT_0 {
        Wake::Done
    } else if r.0 == WAIT_OBJECT_0.0 + 1 {
        Wake::Stop
    } else {
        Wake::Timeout
    }
}

/// The pipe thread: accept a client, read its message, hand it to the sink, repeat until `stop` is set.
fn serve(pipe: &OwnedHandle, stop: &OwnedHandle, sink: &Sink) {
    let (Some(connect_event), Some(read_event)) = (new_event(), new_event()) else { return };
    let mut failures = 0u32;
    loop {
        // SAFETY: `connect_event` is a valid event.
        let _ = unsafe { ResetEvent(handle(&connect_event)) };
        let mut ov = OVERLAPPED { hEvent: handle(&connect_event), ..Default::default() };
        // SAFETY: `pipe` is a valid overlapped pipe handle; `ov` lives until the operation completes (below).
        let connect = unsafe { ConnectNamedPipe(handle(pipe), Some(&mut ov)) };
        let connected = match connect {
            Ok(()) => true,
            Err(e) if is_code(&e, ERROR_PIPE_CONNECTED) => true,
            Err(e) if is_code(&e, ERROR_IO_PENDING) => match wait(handle(&connect_event), handle(stop), None) {
                Wake::Done => true,
                Wake::Stop | Wake::Timeout => {
                    finish_io(pipe, &mut ov);
                    return;
                }
            },
            // The client connected, wrote and closed before this call: the data is still in the pipe.
            Err(e) if is_code(&e, ERROR_NO_DATA) => true,
            Err(_) => {
                // Not expected. Reset the instance and try again, but do not spin forever.
                failures += 1;
                // SAFETY: `pipe` is a valid pipe handle.
                let _ = unsafe { DisconnectNamedPipe(handle(pipe)) };
                if failures > 20 {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
        failures = 0;
        if connected
            && let Some(bytes) = read_message(pipe, &read_event, stop)
            && let Some(activation) = decode(&bytes)
        {
            sink(activation);
        }
        // SAFETY: `pipe` is a valid pipe handle; this makes the instance ready for the next client.
        let _ = unsafe { DisconnectNamedPipe(handle(pipe)) };
        // SAFETY: `stop` is a valid event; a zero timeout only polls it.
        if unsafe { WaitForMultipleObjects(&[handle(stop)], false, 0) } == WAIT_OBJECT_0 {
            return;
        }
    }
}

/// Cancel a pending overlapped operation and wait until it is over, so `ov` can go out of scope.
fn finish_io(pipe: &OwnedHandle, ov: &mut OVERLAPPED) {
    let mut n = 0u32;
    // SAFETY: `pipe` is valid and `ov` is the overlapped structure of the pending operation.
    unsafe {
        let _ = CancelIoEx(handle(pipe), Some(ov));
        let _ = GetOverlappedResult(handle(pipe), ov, &mut n, true);
    }
}

/// Read until the client closes. `None` when the message is too big, too slow, or the thread is stopping.
fn read_message(pipe: &OwnedHandle, event: &OwnedHandle, stop: &OwnedHandle) -> Option<Vec<u8>> {
    let deadline = Instant::now() + READ_TIMEOUT;
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        // SAFETY: `event` is a valid event.
        let _ = unsafe { ResetEvent(handle(event)) };
        let mut ov = OVERLAPPED { hEvent: handle(event), ..Default::default() };
        // SAFETY: `pipe` is a valid overlapped pipe handle. `chunk` and `ov` live until the operation completes:
        // every path below that leaves it pending calls `finish_io` before returning.
        let read = unsafe { ReadFile(handle(pipe), Some(&mut chunk), None, Some((&raw mut ov).cast::<OVERLAPPED>())) };
        match read {
            Ok(()) => {}
            Err(e) if is_code(&e, ERROR_IO_PENDING) => {
                match wait(handle(event), handle(stop), Some(deadline.saturating_duration_since(Instant::now()))) {
                    Wake::Done => {}
                    Wake::Stop | Wake::Timeout => {
                        finish_io(pipe, &mut ov);
                        return None;
                    }
                }
            }
            // The client closed without more data.
            Err(e) if is_code(&e, ERROR_BROKEN_PIPE) => return Some(data),
            Err(_) => return None,
        }
        let mut n = 0u32;
        // SAFETY: the operation on `ov` has completed (immediately or after the wait), so the result is final.
        match unsafe { GetOverlappedResult(handle(pipe), &ov, &mut n, false) } {
            Ok(()) => {}
            Err(e) if is_code(&e, ERROR_BROKEN_PIPE) || is_code(&e, ERROR_OPERATION_ABORTED) => {
                data.extend_from_slice(&chunk[..n as usize]);
                return (data.len() <= MAX_MESSAGE).then_some(data);
            }
            Err(_) => return None,
        }
        data.extend_from_slice(&chunk[..n as usize]);
        if data.len() > MAX_MESSAGE {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn test_id(tag: &str) -> String {
        format!("nuk-tests.{tag}.{}", std::process::id())
    }

    fn channel_sink() -> (Sink, mpsc::Receiver<Activation>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let sink: Sink = Arc::new(move |a| {
            let _ = tx.lock().unwrap().send(a);
        });
        (sink, rx)
    }

    fn acquire_test(id: &str, args: &[&str], cwd: &str, sink: Sink) -> Instance {
        let args = args.iter().map(|s| s.to_string()).collect();
        acquire_impl(id, args, PathBuf::from(cwd), sink, Arc::default(), 0).unwrap()
    }

    #[test]
    fn roundtrip_activation() {
        let id = test_id("roundtrip");
        let (sink, rx) = channel_sink();
        let first = acquire_test(&id, &[], "C:\\first", sink);
        let Instance::Primary(guard) = first else { panic!("the first acquire must be Primary") };
        assert!(guard.can_activate());

        // A second acquire in the same process is Secondary, and its arguments arrive.
        let (unused, _unused_rx) = channel_sink();
        assert!(matches!(acquire_test(&id, &["--page", "tokens", "with space", "ünï"], "C:\\work dir", unused.clone()), Instance::Secondary));
        let got = rx.recv_timeout(Duration::from_secs(5)).expect("activation within 5 s");
        assert_eq!(got, Activation { args: vec!["--page".into(), "tokens".into(), "with space".into(), "ünï".into()], cwd: PathBuf::from("C:\\work dir") });

        // Malformed and oversized messages are rejected and the listener keeps running.
        let pipe = names(&id).unwrap().pipe;
        forward(&pipe, b"garbage");
        forward(&pipe, &[b'N', b'U', b'K', b'1', 0xff, 0xff, 0xff, 0xff]);
        forward(&pipe, &vec![0u8; MAX_MESSAGE + 4096]);
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "rejected messages must not be delivered");
        assert!(matches!(acquire_test(&id, &["again"], "C:\\x", unused), Instance::Secondary));
        let got = rx.recv_timeout(Duration::from_secs(5)).expect("a valid message after the bad ones");
        assert_eq!(got.args, vec!["again".to_string()]);

        // Dropping the guard releases the instance: the next acquire is Primary again.
        drop(guard);
        let (sink2, _rx2) = channel_sink();
        assert!(matches!(acquire_test(&id, &[], "C:\\again", sink2), Instance::Primary(_)));
    }

    #[test]
    fn wire_format_roundtrip_and_rejection() {
        let a = Activation { args: vec!["a".into(), String::new(), "ß".into()], cwd: PathBuf::from("C:\\x") };
        assert_eq!(decode(&encode(&a)), Some(a.clone()));
        let none = Activation { args: vec![], cwd: PathBuf::new() };
        assert_eq!(decode(&encode(&none)), Some(none));

        let good = encode(&a);
        assert!(decode(b"").is_none());
        assert!(decode(b"NUK").is_none());
        assert!(decode(b"NUK2\0\0\0\0").is_none());
        assert!(decode(&good[..good.len() - 1]).is_none(), "truncated");
        let mut trailing = good.clone();
        trailing.push(0);
        assert!(decode(&trailing).is_none(), "trailing bytes");
        let mut bad_utf8 = encode(&Activation { args: vec!["abc".into()], cwd: PathBuf::from("c") });
        let last = bad_utf8.len() - 1;
        bad_utf8[last] = 0xff;
        assert!(decode(&bad_utf8).is_none(), "invalid UTF-8");
        let mut huge_count = Vec::from(MAGIC.as_slice());
        huge_count.extend_from_slice(&u32::MAX.to_le_bytes());
        huge_count.extend_from_slice(&0u32.to_le_bytes());
        assert!(decode(&huge_count).is_none(), "a count the message cannot hold");
        let mut huge_len = Vec::from(MAGIC.as_slice());
        huge_len.extend_from_slice(&0u32.to_le_bytes());
        huge_len.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge_len).is_none(), "a string longer than the message");
        assert!(decode(&vec![0u8; MAX_MESSAGE + 1]).is_none(), "oversized");
    }

    #[test]
    fn app_id_is_validated() {
        assert!(valid_app_id("dev.nuk.gallery"));
        assert!(valid_app_id("a"));
        assert!(!valid_app_id(""));
        assert!(!valid_app_id(&"a".repeat(65)));
        assert!(valid_app_id(&"a".repeat(64)));
        assert!(!valid_app_id("a b"));
        assert!(!valid_app_id("a\\b"));
        assert!(!valid_app_id("é"));
        assert!(acquire("a\\b").is_err());
    }
}
