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
//! # Wire format
//!
//! `b"NUK2"`, a `u32` LE argument count, then the working directory and each argument as a `u32` LE length (in
//! UTF-16 code units) plus the units, `u16` LE each. UTF-16 and not UTF-8, so a Windows argument that is not valid
//! Unicode (an unpaired surrogate) arrives unchanged. At most 128 KiB. The reader rejects anything malformed or
//! oversized and never panics.
//!
//! # Trust
//!
//! The pipe name is predictable (`\\.\pipe\nuk.<app-id>.<session>`), so neither side takes the other on trust:
//!
//! - The server creates the pipe with `FILE_FLAG_FIRST_PIPE_INSTANCE` (a name that is taken means no activation,
//!   see [`InstanceGuard::can_activate`]) and with a DACL that grants **only the current user**. Remote clients are
//!   rejected. Three instances of the pipe serve in parallel, so a client that connects and says nothing blocks one
//!   of them for at most 2 s.
//! - The client opens the pipe with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` (the server cannot act as
//!   the client), then checks that the process behind the pipe (`GetNamedPipeServerProcessId`) runs in the same
//!   session and under the same token user. Only then does it write, and only then does it allow that one
//!   process to take the foreground. An unverified server gets nothing.
//! - Not reaching a verified server within 2 s (the first instance just exited, or the mutex name is squatted)
//!   makes the second launch try the mutex once more and then run as an instance of its own, without activation.
//!
//! A first instance that runs elevated is not reachable from a non-elevated launch: the second then runs on its own.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString, c_void};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, GENERIC_WRITE, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACL, ACL_REVISION, AddAccessAllowedAce, GetLengthSid, GetTokenInformation, InitializeAcl, InitializeSecurityDescriptor,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SetSecurityDescriptorDacl, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ALL_ACCESS, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_MODE, OPEN_EXISTING,
    PIPE_ACCESS_INBOUND, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, GetCurrentProcessId, INFINITE, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    ResetEvent, SetEvent, WaitForMultipleObjects,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{HRESULT, PCWSTR};

const MAGIC: &[u8; 4] = b"NUK2";
/// Upper bound of one message. A full Windows command line is 32 767 UTF-16 units, 64 KiB.
const MAX_MESSAGE: usize = 128 * 1024;
/// A client that connects must deliver its whole message within this time.
const READ_TIMEOUT: Duration = Duration::from_secs(2);
/// How long the second instance waits for the pipe of a first instance that is still starting.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// Instances of the pipe, each served by its own thread: a silent client holds one for [`READ_TIMEOUT`].
const PIPE_INSTANCES: u32 = 3;
/// Activations kept for a UI that is not ready or not running; the oldest are dropped beyond this.
const MAX_PENDING: usize = 16;

/// What a second launch forwards to the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activation {
    /// The command-line arguments of the second launch, without the executable. Lossless: an argument that is
    /// not valid Unicode arrives as it was.
    pub args: Vec<OsString>,
    /// Its working directory.
    pub cwd: PathBuf,
}

impl Activation {
    /// The arguments as text, invalid Unicode replaced by U+FFFD.
    pub fn args_lossy(&self) -> Vec<String> {
        self.args.iter().map(|a| a.to_string_lossy().into_owned()).collect()
    }
}

/// The outcome of [`acquire`].
pub enum Instance {
    /// This is the first instance. Keep the guard for the life of the app.
    Primary(InstanceGuard),
    /// Another instance runs. Its arguments were forwarded; return from `main`.
    Secondary,
}

type Sink = Arc<dyn Fn(Activation) + Send + Sync>;

/// Activations that arrived and the UI callback state, shared between the pipe threads and the UI thread.
#[derive(Default)]
struct Delivery {
    pending: Vec<Activation>,
    /// `on_activate` was called: new activations are delivered through the event loop.
    ready: bool,
}

impl Delivery {
    /// Queue an activation. At [`MAX_PENDING`] the oldest goes, so a flood cannot grow the queue without bound.
    fn push(&mut self, a: Activation) {
        if self.pending.len() >= MAX_PENDING {
            self.pending.remove(0);
        }
        self.pending.push(a);
    }
}

type Callback = Rc<RefCell<Box<dyn FnMut(Activation)>>>;

thread_local! {
    /// The UI-thread callbacks, by guard id (the guard itself is `Send`, the callbacks are not).
    static CALLBACKS: RefCell<HashMap<u64, Callback>> = RefCell::new(HashMap::new());
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Proof that this process owns the instance. Dropping it releases the mutex and stops the pipe threads.
pub struct InstanceGuard {
    id: u64,
    /// `None` when the mutex could not be created.
    _mutex: Option<OwnedHandle>,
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

/// The sink of a real guard: queue the activation, and when the UI is ready, deliver through the event loop.
fn ui_sink(id: u64, delivery: Arc<Mutex<Delivery>>) -> Sink {
    Arc::new(move |a| {
        let ready = {
            let mut d = delivery.lock().unwrap_or_else(|e| e.into_inner());
            d.push(a);
            d.ready
        };
        if ready {
            let delivery = delivery.clone();
            // Fails only when the event loop is gone (the app is quitting): nothing to deliver to.
            let _ = slint::invoke_from_event_loop(move || deliver(id, &delivery));
        }
    })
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

fn current_session() -> u32 {
    let mut session = 0u32;
    // SAFETY: `session` outlives the call; failure leaves session 0, which only affects the pipe name.
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    session
}

struct Names {
    mutex: String,
    pipe: String,
}

fn names(app_id: &str) -> io::Result<Names> {
    if !valid_app_id(app_id) {
        return Err(bad_id());
    }
    Ok(Names { mutex: format!(r"Local\nuk.{app_id}.instance"), pipe: format!(r"\\.\pipe\nuk.{app_id}.{}", current_session()) })
}

// --- who is who ---

/// The session and the token user of this process: what a pipe server has to match.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Identity {
    session: u32,
    /// The binary SID of the token user.
    sid: Vec<u8>,
}

impl Identity {
    fn current() -> io::Result<Identity> {
        // SAFETY: no preconditions; the pseudo handle needs no closing.
        let sid = token_user_sid(unsafe { GetCurrentProcess() })?;
        Ok(Identity { session: current_session(), sid })
    }
}

fn handle(h: &OwnedHandle) -> HANDLE {
    HANDLE(h.as_raw_handle())
}

/// The token user of a process, as a binary SID.
fn token_user_sid(process: HANDLE) -> io::Result<Vec<u8>> {
    let mut token = HANDLE::default();
    // SAFETY: `process` is a valid process handle with query access (or the pseudo handle); `token` receives a new handle.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.map_err(win_err)?;
    // SAFETY: `OpenProcessToken` returned a new handle, which nothing else owns.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let mut len = 0u32;
    // SAFETY: a null buffer asks for the needed size, which lands in `len`.
    let _ = unsafe { GetTokenInformation(handle(&token), TokenUser, None, 0, &mut len) };
    if len == 0 {
        return Err(io::Error::last_os_error());
    }
    // u64 elements: the buffer starts 8-aligned, which `TOKEN_USER` needs.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buf` holds at least `len` bytes.
    unsafe { GetTokenInformation(handle(&token), TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len) }.map_err(win_err)?;
    // SAFETY: the call filled `buf` with a `TOKEN_USER`, whose SID points into the same buffer (alive here).
    let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    // SAFETY: `sid` is a valid SID inside `buf`; `GetLengthSid` gives its byte length.
    let n = unsafe { GetLengthSid(sid) } as usize;
    // SAFETY: the `n` bytes of the SID are inside `buf`.
    Ok(unsafe { std::slice::from_raw_parts(sid.0.cast::<u8>(), n) }.to_vec())
}

/// Is the process that serves `pipe` in our session and run by our user? Gives its process id when it is.
fn verify_server(pipe: HANDLE, me: &Identity) -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: `pipe` is a valid pipe handle and `pid` a valid out pointer.
    unsafe { GetNamedPipeServerProcessId(pipe, &mut pid) }.ok()?;
    let mut session = 0u32;
    // SAFETY: `session` is a valid out pointer.
    unsafe { ProcessIdToSessionId(pid, &mut session) }.ok()?;
    if session != me.session {
        return None;
    }
    // SAFETY: plain query; the handle is owned below. A server of another user (or higher integrity) is not
    // openable, which also counts as "not ours".
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    // SAFETY: `OpenProcess` returned a new handle, which nothing else owns.
    let process = unsafe { OwnedHandle::from_raw_handle(process.0) };
    (token_user_sid(handle(&process)).ok()? == me.sid).then_some(pid)
}

// --- wire format ---

fn encode(a: &Activation) -> Vec<u8> {
    fn put(out: &mut Vec<u8>, s: &OsStr) {
        let units: Vec<u16> = s.encode_wide().collect();
        out.extend_from_slice(&(units.len() as u32).to_le_bytes());
        out.extend(units.into_iter().flat_map(u16::to_le_bytes));
    }
    let mut out = Vec::from(MAGIC.as_slice());
    out.extend_from_slice(&(a.args.len() as u32).to_le_bytes());
    put(&mut out, a.cwd.as_os_str());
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
    let mut string = || -> Option<OsString> {
        let len = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        let units: Vec<u16> = take(len.checked_mul(2)?)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        Some(OsString::from_wide(&units))
    };
    let cwd = PathBuf::from(string()?);
    let args = (0..count).map(|_| string()).collect::<Option<Vec<_>>>()?;
    rest.is_empty().then_some(Activation { args, cwd })
}

// --- acquiring ---

/// Claim the instance for `app_id`. Call first in `main()`, before `Platform::init()`.
///
/// The first call returns [`Instance::Primary`]. Any later call, in this process or another, forwards this
/// process's arguments and working directory to the first and returns [`Instance::Secondary`]. When no verified
/// first instance can be reached, the call returns `Primary` without activation (see the module documentation).
pub fn acquire(app_id: &str) -> io::Result<Instance> {
    let launch = Activation { args: std::env::args_os().skip(1).collect(), cwd: std::env::current_dir().unwrap_or_default() };
    let delivery = Arc::new(Mutex::new(Delivery::default()));
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    acquire_impl(app_id, &launch, ui_sink(id, delivery.clone()), delivery, id, CONNECT_TIMEOUT)
}

fn acquire_impl(
    app_id: &str,
    launch: &Activation,
    sink: Sink,
    delivery: Arc<Mutex<Delivery>>,
    id: u64,
    connect_timeout: Duration,
) -> io::Result<Instance> {
    let names = names(app_id)?;
    let me = Identity::current()?;

    let mut mutex = None;
    for attempt in 0..2 {
        match create_mutex(&names.mutex) {
            Ok((m, false)) => {
                mutex = Some(m);
                break;
            }
            Ok((m, true)) if attempt == 0 => {
                if forward(&names.pipe, &encode(launch), &me, connect_timeout) == Forward::Sent {
                    return Ok(Instance::Secondary);
                }
                // No verified server: the first instance may have just exited (then the mutex is gone now), or the
                // name is squatted. Look once more.
                drop(m);
            }
            // Still taken after the second look: run on our own, without the guarantee of one instance.
            Ok((m, true)) => mutex = Some(m),
            Err(e) => {
                eprintln!("nuk-shell: single instance: no mutex ({e}); running without the one-instance guarantee");
                break;
            }
        }
    }

    let listener = match Listener::start(&names.pipe, sink, &me) {
        Ok(l) => Some(l),
        Err(e) => {
            // The name is squatted or the system refused: run anyway, without activation.
            eprintln!("nuk-shell: single instance: no activation pipe ({e}); a second launch cannot reach this instance");
            None
        }
    };
    Ok(Instance::Primary(InstanceGuard { id, _mutex: mutex, listener, delivery }))
}

/// The named mutex, and whether it existed before.
fn create_mutex(name: &str) -> io::Result<(OwnedHandle, bool)> {
    let name = wide(name);
    // SAFETY: `name` is NUL-terminated and outlives the call. `GetLastError` is read straight after it.
    let created = unsafe { CreateMutexW(None, true, PCWSTR(name.as_ptr())) };
    // SAFETY: no precondition; nothing ran between `CreateMutexW` and here that could reset the error.
    let last = unsafe { GetLastError() };
    let mutex = created.map_err(win_err)?;
    // SAFETY: `CreateMutexW` returned a handle, which nothing else owns.
    Ok((unsafe { OwnedHandle::from_raw_handle(mutex.0) }, last == ERROR_ALREADY_EXISTS))
}

// --- the secondary instance ---

#[derive(Debug, PartialEq, Eq)]
enum Forward {
    /// The message is with a verified server.
    Sent,
    /// A server answered but is not ours (other session or user): nothing was written.
    Unverified,
    /// No server within the time, or the write failed.
    Failed,
}

/// Send `message` to the pipe of the first instance, waiting up to `timeout` for it to appear. It is written only
/// to a server that runs as `me` (module documentation, "Trust").
fn forward(pipe: &str, message: &[u8], me: &Identity, timeout: Duration) -> Forward {
    let name = wide(pipe);
    let deadline = Instant::now() + timeout;
    loop {
        // SAFETY: `name` is NUL-terminated and outlives the call. SQOS identification: the server learns who we are
        // and cannot act as us.
        let file = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                GENERIC_WRITE.0,
                FILE_SHARE_MODE(0),
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        };
        match file {
            Ok(h) => {
                // SAFETY: `CreateFileW` returned a new handle, which nothing else owns.
                let file = unsafe { OwnedHandle::from_raw_handle(h.0) };
                let Some(pid) = verify_server(handle(&file), me) else { return Forward::Unverified };
                // The first instance may take the foreground even though this process started it. Only that one.
                // SAFETY: no preconditions.
                let _ = unsafe { AllowSetForegroundWindow(pid) };
                let mut written = 0u32;
                // SAFETY: `file` is a valid pipe handle; `message` and `written` outlive the call.
                let ok = unsafe { WriteFile(handle(&file), Some(message), Some(&mut written), None) }.is_ok();
                return if ok && written as usize == message.len() { Forward::Sent } else { Forward::Failed };
            }
            Err(e) if is_code(&e, ERROR_PIPE_BUSY) => {
                // Every instance is reading another message: wait for one to be free.
                // SAFETY: `name` is NUL-terminated and outlives the call.
                let _ = unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), 100) };
            }
            Err(e) if is_code(&e, ERROR_FILE_NOT_FOUND) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return Forward::Failed,
        }
        if Instant::now() >= deadline {
            return Forward::Failed;
        }
    }
}

// --- the first instance ---

struct Listener {
    stop: OwnedHandle,
    threads: Vec<JoinHandle<()>>,
}

/// One instance of the pipe. The DACL grants `FILE_ALL_ACCESS` to the SID `user` and to nobody else.
fn create_pipe(name: &[u16], first: bool, user: &[u8]) -> io::Result<OwnedHandle> {
    // The ACL: its header plus one ACCESS_ALLOWED_ACE, whose last member (`SidStart`) is the first DWORD of the SID.
    let acl_len = (size_of::<ACL>() + size_of::<ACCESS_ALLOWED_ACE>() - size_of::<u32>() + user.len()).next_multiple_of(4);
    let mut acl_buf = vec![0u32; acl_len / 4];
    let acl = acl_buf.as_mut_ptr().cast::<ACL>();
    // SAFETY: `acl` points at `acl_len` zeroed, DWORD-aligned bytes. `user` is a valid SID (from `token_user_sid`).
    unsafe {
        InitializeAcl(acl, acl_len as u32, ACL_REVISION).map_err(win_err)?;
        AddAccessAllowedAce(acl, ACL_REVISION, FILE_ALL_ACCESS.0, PSID(user.as_ptr().cast_mut().cast())).map_err(win_err)?;
    }
    let mut sd = SECURITY_DESCRIPTOR::default();
    let psd = PSECURITY_DESCRIPTOR((&raw mut sd).cast::<c_void>());
    // SAFETY: `psd` points at a `SECURITY_DESCRIPTOR` that lives past the calls; `acl` outlives them too.
    unsafe {
        // SECURITY_DESCRIPTOR_REVISION
        InitializeSecurityDescriptor(psd, 1).map_err(win_err)?;
        SetSecurityDescriptorDacl(psd, true, Some(acl), false).map_err(win_err)?;
    }
    let attributes = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: psd.0, bInheritHandle: false.into() };
    let first = if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { Default::default() };
    // SAFETY: `name` is NUL-terminated and outlives the call; `attributes`, the descriptor and the ACL are alive
    // during the call (the system copies them).
    let pipe = unsafe {
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED | first,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_INSTANCES,
            0,
            MAX_MESSAGE as u32,
            0,
            Some(&attributes),
        )
    };
    if pipe.is_invalid() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `CreateNamedPipeW` returned a new handle, which nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(pipe.0) })
}

impl Listener {
    fn start(pipe_name: &str, sink: Sink, me: &Identity) -> io::Result<Listener> {
        let name = wide(pipe_name);
        // The first instance fails when the name exists: that is what tells a squatted name from a free one.
        let mut pipes = vec![create_pipe(&name, true, &me.sid)?];
        // Further instances join the pipe that is ours now. When one fails, fewer serve.
        while pipes.len() < PIPE_INSTANCES as usize {
            let Ok(p) = create_pipe(&name, false, &me.sid) else { break };
            pipes.push(p);
        }
        // SAFETY: no preconditions; a manual-reset event, not signalled.
        let stop = unsafe { CreateEventW(None, true, false, None) }.map_err(win_err)?;
        // SAFETY: `CreateEventW` returned a new handle, which nothing else owns.
        let stop = unsafe { OwnedHandle::from_raw_handle(stop.0) };
        // On an error below, dropping the half-built listener stops the threads that already run.
        let mut listener = Listener { stop, threads: Vec::new() };
        for (n, pipe) in pipes.into_iter().enumerate() {
            let (stop, sink) = (listener.stop.try_clone()?, sink.clone());
            listener.threads.push(std::thread::Builder::new().name(format!("nuk-single-instance-{n}")).spawn(move || serve(&pipe, &stop, &sink))?);
        }
        Ok(listener)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: `self.stop` is a valid event handle.
        let _ = unsafe { SetEvent(handle(&self.stop)) };
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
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

/// The pipe thread of one instance: accept a client, read its message, hand it to the sink, repeat until `stop` is set.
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
    use windows::Win32::Security::{
        ACL_SIZE_INFORMATION, AclSizeInformation, DACL_SECURITY_INFORMATION, GetAce, GetAclInformation, GetKernelObjectSecurity,
        GetSecurityDescriptorDacl,
    };

    const SHORT: Duration = Duration::from_millis(300);

    fn test_id(tag: &str) -> String {
        format!("nuk-tests.{tag}.{}", std::process::id())
    }

    fn os(s: &str) -> OsString {
        OsString::from(s)
    }

    fn channel_sink() -> (Sink, mpsc::Receiver<Activation>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let sink: Sink = Arc::new(move |a| {
            let _ = tx.lock().unwrap().send(a);
        });
        (sink, rx)
    }

    fn launch(args: &[&str], cwd: &str) -> Activation {
        Activation { args: args.iter().map(|s| os(s)).collect(), cwd: PathBuf::from(cwd) }
    }

    fn acquire_with(id: &str, launch: &Activation, sink: Sink, timeout: Duration) -> Instance {
        acquire_impl(id, launch, sink, Arc::default(), 0, timeout).unwrap()
    }

    fn acquire_test(id: &str, args: &[&str], cwd: &str, sink: Sink) -> Instance {
        acquire_with(id, &launch(args, cwd), sink, CONNECT_TIMEOUT)
    }

    fn primary(i: Instance) -> InstanceGuard {
        match i {
            Instance::Primary(g) => g,
            Instance::Secondary => panic!("expected Primary"),
        }
    }

    /// A pipe with the expected name and default security, created first: what a squatter does.
    fn squat(pipe: &str) -> OwnedHandle {
        let name = wide(pipe);
        // SAFETY: `name` is NUL-terminated and outlives the call.
        let h = unsafe {
            CreateNamedPipeW(
                PCWSTR(name.as_ptr()),
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_WAIT,
                1,
                0,
                4096,
                0,
                None,
            )
        };
        assert!(!h.is_invalid(), "the squatter must get the name first");
        // SAFETY: a new handle, which nothing else owns.
        unsafe { OwnedHandle::from_raw_handle(h.0) }
    }

    /// A client that connects to the pipe and never writes.
    fn silent_client(pipe: &str) -> OwnedHandle {
        let name = wide(pipe);
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            // SAFETY: `name` is NUL-terminated and outlives the call.
            let h = unsafe { CreateFileW(PCWSTR(name.as_ptr()), GENERIC_WRITE.0, FILE_SHARE_MODE(0), None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None) };
            match h {
                // SAFETY: a new handle, which nothing else owns.
                Ok(h) => return unsafe { OwnedHandle::from_raw_handle(h.0) },
                // An instance that just served a client is not listening again for a moment.
                Err(e) if is_code(&e, ERROR_PIPE_BUSY) && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
                Err(e) => panic!("a silent client connects: {e}"),
            }
        }
    }

    #[test]
    fn roundtrip_activation() {
        let id = test_id("roundtrip");
        let (sink, rx) = channel_sink();
        let guard = primary(acquire_test(&id, &[], "C:\\first", sink));
        assert!(guard.can_activate());

        // A second acquire in the same process is Secondary, and its arguments arrive.
        let (unused, _unused_rx) = channel_sink();
        assert!(matches!(acquire_test(&id, &["--page", "tokens", "with space", "ünï"], "C:\\work dir", unused.clone()), Instance::Secondary));
        let got = rx.recv_timeout(Duration::from_secs(5)).expect("activation within 5 s");
        assert_eq!(got, launch(&["--page", "tokens", "with space", "ünï"], "C:\\work dir"));

        // Malformed and oversized messages are rejected and the listener keeps running.
        let pipe = names(&id).unwrap().pipe;
        let me = Identity::current().unwrap();
        for bad in [b"garbage".to_vec(), vec![b'N', b'U', b'K', b'2', 0xff, 0xff, 0xff, 0xff], vec![0u8; MAX_MESSAGE + 4096]] {
            assert_eq!(forward(&pipe, &bad, &me, CONNECT_TIMEOUT), Forward::Sent, "the server takes the bytes and drops them");
        }
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "rejected messages must not be delivered");
        assert!(matches!(acquire_test(&id, &["again"], "C:\\x", unused), Instance::Secondary));
        let got = rx.recv_timeout(Duration::from_secs(5)).expect("a valid message after the bad ones");
        assert_eq!(got.args, vec![os("again")]);

        // Dropping the guard releases the instance: the next acquire is Primary again.
        drop(guard);
        let (sink2, _rx2) = channel_sink();
        assert!(matches!(acquire_test(&id, &[], "C:\\again", sink2), Instance::Primary(_)));
    }

    /// M4: arguments that are not valid Unicode neither panic nor change on the way.
    #[test]
    fn non_unicode_arguments_roundtrip() {
        let odd = OsString::from_wide(&[0x61, 0xD800, 0x62, 0xDC00, 0xDBFF, 0x63]);
        let lone_low = OsString::from_wide(&[0xDC00]);
        assert!(odd.to_str().is_none());
        let cwd = PathBuf::from(OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xD800]));
        let a = Activation { args: vec![odd.clone(), os(""), lone_low.clone(), os("ok")], cwd };
        assert_eq!(decode(&encode(&a)), Some(a.clone()));
        assert_eq!(a.args_lossy(), vec!["a\u{FFFD}b\u{FFFD}\u{FFFD}c".to_string(), String::new(), "\u{FFFD}".into(), "ok".into()]);

        // End to end through the pipe.
        let id = test_id("non-unicode");
        let (sink, rx) = channel_sink();
        let _guard = primary(acquire_test(&id, &[], "C:\\first", sink));
        let (unused, _rx) = channel_sink();
        assert!(matches!(acquire_with(&id, &a, unused, CONNECT_TIMEOUT), Instance::Secondary));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("activation"), a);
    }

    #[test]
    fn wire_format_roundtrip_and_rejection() {
        let a = launch(&["a", "", "ß"], "C:\\x");
        assert_eq!(decode(&encode(&a)), Some(a.clone()));
        let none = Activation { args: vec![], cwd: PathBuf::new() };
        assert_eq!(decode(&encode(&none)), Some(none));

        let good = encode(&a);
        assert!(decode(b"").is_none());
        assert!(decode(b"NUK").is_none());
        assert!(decode(b"NUK1\0\0\0\0").is_none(), "the old format");
        assert!(decode(b"NUK3\0\0\0\0").is_none());
        assert!(decode(&good[..good.len() - 1]).is_none(), "truncated");
        let mut trailing = good.clone();
        trailing.push(0);
        assert!(decode(&trailing).is_none(), "trailing bytes");
        let mut huge_count = Vec::from(MAGIC.as_slice());
        huge_count.extend_from_slice(&u32::MAX.to_le_bytes());
        huge_count.extend_from_slice(&0u32.to_le_bytes());
        assert!(decode(&huge_count).is_none(), "a count the message cannot hold");
        let mut huge_len = Vec::from(MAGIC.as_slice());
        huge_len.extend_from_slice(&0u32.to_le_bytes());
        huge_len.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge_len).is_none(), "a string longer than the message");
        let mut odd_bytes = Vec::from(MAGIC.as_slice());
        odd_bytes.extend_from_slice(&0u32.to_le_bytes());
        odd_bytes.extend_from_slice(&1u32.to_le_bytes());
        odd_bytes.push(b'x');
        assert!(decode(&odd_bytes).is_none(), "half a UTF-16 unit");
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

    /// M1: a pipe that exists before the first instance starts is a squatter. The first instance still runs, and
    /// says that it cannot be activated.
    #[test]
    fn a_squatted_pipe_means_primary_without_activation() {
        let id = test_id("squat");
        let squatter = squat(&names(&id).unwrap().pipe);
        let (sink, rx) = channel_sink();
        let guard = primary(acquire_with(&id, &launch(&[], "C:\\first"), sink, SHORT));
        assert!(!guard.can_activate(), "the name is taken: no activation");
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
        drop((guard, squatter));
    }

    /// M1: the client writes only to a server that is in its session and runs as its user.
    #[test]
    fn forward_refuses_an_unverified_server() {
        let id = test_id("unverified");
        let (sink, rx) = channel_sink();
        let _guard = primary(acquire_test(&id, &[], "C:\\first", sink));
        let pipe = names(&id).unwrap().pipe;
        let msg = encode(&launch(&["secret"], "C:\\x"));
        let me = Identity::current().unwrap();

        let mut other_user = me.clone();
        *other_user.sid.last_mut().unwrap() ^= 0xff; // another RID: another user
        assert_eq!(forward(&pipe, &msg, &other_user, SHORT), Forward::Unverified);
        let other_session = Identity { session: me.session.wrapping_add(1), ..me.clone() };
        assert_eq!(forward(&pipe, &msg, &other_session, SHORT), Forward::Unverified);
        assert_eq!(forward(&pipe, &msg, &Identity { sid: vec![1, 2, 3], ..me.clone() }, SHORT), Forward::Unverified);
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "an unverified server must not be written to");

        // The same message with the real identity goes through.
        assert_eq!(forward(&pipe, &msg, &me, SHORT), Forward::Sent);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("delivered").args, vec![os("secret")]);
    }

    /// M1: the pipe's DACL has one entry, for the current user.
    #[test]
    fn the_pipe_grants_only_the_current_user() {
        let me = Identity::current().unwrap();
        let name = wide(&names(&test_id("dacl")).unwrap().pipe);
        let pipe = create_pipe(&name, true, &me.sid).unwrap();

        let mut needed = 0u32;
        // SAFETY: a null descriptor asks for the size.
        let _ = unsafe { GetKernelObjectSecurity(handle(&pipe), DACL_SECURITY_INFORMATION.0, None, 0, &mut needed) };
        assert!(needed > 0);
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let psd = PSECURITY_DESCRIPTOR(buf.as_mut_ptr().cast());
        // SAFETY: `buf` holds `needed` bytes.
        unsafe { GetKernelObjectSecurity(handle(&pipe), DACL_SECURITY_INFORMATION.0, Some(psd), needed, &mut needed) }.unwrap();
        let (mut present, mut defaulted) = (false.into(), false.into());
        let mut acl: *mut ACL = std::ptr::null_mut();
        // SAFETY: `psd` is the descriptor just read; the out pointers are valid.
        unsafe { GetSecurityDescriptorDacl(psd, &mut present, &mut acl, &mut defaulted) }.unwrap();
        assert!(present.as_bool() && !acl.is_null(), "an explicit DACL");
        let mut info = ACL_SIZE_INFORMATION::default();
        // SAFETY: `acl` is the DACL inside `buf`; `info` has the size the call is told.
        unsafe { GetAclInformation(acl, (&raw mut info).cast(), size_of::<ACL_SIZE_INFORMATION>() as u32, AclSizeInformation) }.unwrap();
        assert_eq!(info.AceCount, 1, "one entry only");
        let mut ace: *mut c_void = std::ptr::null_mut();
        // SAFETY: index 0 exists (count is 1).
        unsafe { GetAce(acl, 0, &mut ace) }.unwrap();
        // SAFETY: `ace` points at an ACE of the DACL inside `buf`.
        let ace = unsafe { &*ace.cast::<ACCESS_ALLOWED_ACE>() };
        assert_eq!(ace.Header.AceType, 0, "ACCESS_ALLOWED_ACE_TYPE");
        let sid = PSID((&raw const ace.SidStart).cast_mut().cast());
        // SAFETY: the SID sits inside the ACE.
        let sid = unsafe { std::slice::from_raw_parts(sid.0.cast::<u8>(), GetLengthSid(sid) as usize) };
        assert_eq!(sid, me.sid.as_slice(), "the entry is the current user");
        // A second instance with the same DACL joins the first.
        assert!(create_pipe(&name, false, &me.sid).is_ok());
    }

    /// M6: silent clients that hold every pipe instance delay a real activation by about the read timeout, not more.
    #[test]
    fn silent_clients_do_not_block_an_activation() {
        let id = test_id("silent");
        let (sink, rx) = channel_sink();
        let _guard = primary(acquire_test(&id, &[], "C:\\first", sink));
        let pipe = names(&id).unwrap().pipe;

        // One instance blocked: the others serve at once.
        let one = silent_client(&pipe);
        let t0 = Instant::now();
        assert!(matches!(acquire_test(&id, &["one"], "C:\\x", channel_sink().0), Instance::Secondary));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("delivered").args, vec![os("one")]);
        assert!(t0.elapsed() < Duration::from_millis(1500), "took {:?}", t0.elapsed());
        drop(one);

        // Every instance blocked: the real one waits for the first to time out (2 s), then arrives.
        let all: Vec<OwnedHandle> = (0..PIPE_INSTANCES).map(|_| silent_client(&pipe)).collect();
        let t0 = Instant::now();
        let second = acquire_with(&id, &launch(&["all"], "C:\\x"), channel_sink().0, Duration::from_secs(5));
        assert!(matches!(second, Instance::Secondary));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("delivered").args, vec![os("all")]);
        assert!(t0.elapsed() < Duration::from_millis(3500), "took {:?}", t0.elapsed());
        drop(all);
    }

    /// M6: the queue of activations that wait for the UI stops at its cap and drops the oldest.
    #[test]
    fn pending_activations_are_capped() {
        let mut d = Delivery::default();
        for n in 0..(MAX_PENDING + 5) {
            d.push(Activation { args: vec![os(&n.to_string())], cwd: PathBuf::new() });
        }
        assert_eq!(d.pending.len(), MAX_PENDING);
        assert_eq!(d.pending[0].args, vec![os("5")], "the five oldest are gone");
        assert_eq!(d.pending[MAX_PENDING - 1].args, vec![os(&(MAX_PENDING + 4).to_string())]);

        // Through the real sink, with a UI that never becomes ready.
        let delivery = Arc::new(Mutex::new(Delivery::default()));
        let sink = ui_sink(0, delivery.clone());
        for n in 0..100 {
            sink(Activation { args: vec![os(&n.to_string())], cwd: PathBuf::new() });
        }
        assert_eq!(delivery.lock().unwrap().pending.len(), MAX_PENDING);
    }

    /// L3: a mutex that someone else holds, with no pipe behind it, does not keep every launch out.
    #[test]
    fn a_squatted_mutex_does_not_lock_everyone_out() {
        let id = test_id("mutex-squat");
        let (squat_mutex, existed) = create_mutex(&names(&id).unwrap().mutex).unwrap();
        assert!(!existed);
        let (sink, rx) = channel_sink();
        let t0 = Instant::now();
        let guard = primary(acquire_with(&id, &launch(&[], "C:\\first"), sink, SHORT));
        assert!(t0.elapsed() < Duration::from_secs(3), "took {:?}", t0.elapsed());
        // The pipe was free, so this one serves, and a later launch reaches it although the mutex is not ours.
        assert!(guard.can_activate());
        assert!(matches!(acquire_with(&id, &launch(&["late"], "C:\\x"), channel_sink().0, CONNECT_TIMEOUT), Instance::Secondary));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("delivered").args, vec![os("late")]);
        drop((squat_mutex, guard));
    }

    /// L3: the first instance exits while a second one starts: the second becomes the first instead of vanishing.
    #[test]
    fn the_first_instance_exits_during_a_launch() {
        let id = test_id("exit-race");
        let (old_mutex, _) = create_mutex(&names(&id).unwrap().mutex).unwrap();
        let releaser = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(old_mutex);
        });
        let (sink, _rx) = channel_sink();
        let guard = primary(acquire_with(&id, &launch(&["mine"], "C:\\x"), sink, Duration::from_millis(600)));
        releaser.join().unwrap();
        assert!(guard.can_activate());
        drop(guard);
        // And a mutex that is still held after the second look: run anyway.
        let (held, _) = create_mutex(&names(&id).unwrap().mutex).unwrap();
        let (sink2, _rx2) = channel_sink();
        let again = primary(acquire_with(&id, &launch(&[], "C:\\x"), sink2, SHORT));
        drop((held, again));
    }
}
