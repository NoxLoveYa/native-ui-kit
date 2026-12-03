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
//! # Security model
//!
//! The pipe name is predictable (`\\.\pipe\nuk.<app-id>.<session>`), so neither side takes the other on trust. What
//! is protected: the first instance must only act on arguments that a process of the same user, at the same or a
//! higher integrity level, sent (an elevated app must not be driven by a medium process, a normal one not by a
//! sandboxed low-integrity one), and a second launch must only hand its arguments to such a process. The processes
//! of one user at one integrity level trust each other: they could do the same to each other directly.
//!
//! **The server** (the first instance):
//!
//! - creates the pipe with `FILE_FLAG_FIRST_PIPE_INSTANCE` (a name that is taken means no activation, see
//!   [`InstanceGuard::can_activate`]), `PIPE_REJECT_REMOTE_CLIENTS`, and an explicit security descriptor: the
//!   owner is the current user (not the default owner, the Administrators group, of an elevated token), the one
//!   DACL entry grants that user only what a client needs (`FILE_WRITE_DATA`, `FILE_READ_ATTRIBUTES`,
//!   `READ_CONTROL`, `SYNCHRONIZE`), **not** `FILE_CREATE_PIPE_INSTANCE`, which is the same bit as
//!   `FILE_APPEND_DATA` and so part of `GENERIC_WRITE`: no client can add an instance. The server needs that
//!   right itself to create its second and third instance, so it creates all three with a wider DACL and narrows
//!   every one before it serves (`restrict_pipe`); it fails closed when that does not work;
//! - puts a mandatory label on the pipe at its **own** integrity level, no-write-up. Without one an elevated
//!   server's pipe is implicitly medium, and every medium process of the user could write to it;
//! - after it read a message and before it parses it, impersonates the client (`ImpersonateNamedPipeClient`, at the
//!   identification level the client asked for, reverted on every path), reads the client's token and drops the
//!   message unless the client has the same session and user and an integrity level not below the server's
//!   (`Identity::admits`). Three instances of the pipe serve in parallel and a client that connects and says
//!   nothing, or sends slowly, holds one for at most 2 s (the deadline is checked before every read).
//!
//! **The client** (the second launch) opens the pipe with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` (the
//! server cannot act as the client) and, with the same `Identity::admits` rule, accepts a server only when:
//!
//! - the process behind the pipe (`GetNamedPipeServerProcessId`) runs in the same session, as the same user, at an
//!   integrity level not below the client's (a low-integrity process of the same user cannot squat the name), and
//! - the pipe object is owned by the same user. A process id can be reused after the server is gone; the owner of
//!   the object stays, so an old foreign server whose id a process of ours now has is not taken for ours.
//!
//! Only then does it write, and only then does it allow that one process to take the foreground
//! (`AllowSetForegroundWindow(pid)`). An unverified server gets nothing.
//!
//! **When it fails** (no verified server within 2 s, or one that is not trusted: the first instance just exited, the
//! name is squatted, the first instance runs at a higher level than the second launch can reach) the second launch
//! tries the mutex once more and then runs as an instance of its own, [`Instance::Primary`] without activation. An
//! elevated first instance is therefore not reachable from a non-elevated launch, and the other way round (a
//! stronger launch does not feed a weaker app).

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
    ERROR_PIPE_CONNECTED, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_FLAGS, ACL, ACL_REVISION, ACL_REVISION_DS, AddAccessAllowedAce, AddMandatoryAce, DACL_SECURITY_INFORMATION,
    GetKernelObjectSecurity, GetLengthSid, GetSecurityDescriptorOwner, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation,
    InitializeAcl, InitializeSecurityDescriptor, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    RevertToSelf, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SetKernelObjectSecurity, SetSecurityDescriptorDacl, SetSecurityDescriptorOwner,
    SetSecurityDescriptorSacl, TOKEN_INFORMATION_CLASS, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER, TokenIntegrityLevel, TokenSessionId,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ALL_ACCESS, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_READ_ATTRIBUTES, FILE_SHARE_MODE, FILE_WRITE_DATA, OPEN_EXISTING, PIPE_ACCESS_INBOUND, READ_CONTROL, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, SYNCHRONIZE,
    WRITE_DAC, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, ImpersonateNamedPipeClient, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, GetCurrentProcessId, GetCurrentThread, INFINITE, OpenProcess, OpenProcessToken, OpenThreadToken,
    PROCESS_QUERY_LIMITED_INFORMATION, ResetEvent, SetEvent, WaitForMultipleObjects,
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

/// Does `have` meet `need`? Integrity RIDs order as plain numbers (untrusted 0, low 0x1000, medium 0x2000, high
/// 0x3000, system 0x4000, with levels in between).
fn integrity_at_least(have: u32, need: u32) -> bool {
    have >= need
}

/// The binary SID `S-1-16-<rid>` of an integrity level.
fn integrity_sid(rid: u32) -> [u8; 12] {
    let mut sid = [1, 1, 0, 0, 0, 0, 0, 16, 0, 0, 0, 0];
    sid[8..].copy_from_slice(&rid.to_le_bytes());
    sid
}

/// Who a token belongs to: what the two ends of the pipe have to match.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Identity {
    session: u32,
    /// The binary SID of the token user.
    sid: Vec<u8>,
    /// The mandatory integrity level (RID).
    integrity: u32,
}

impl Identity {
    fn current() -> io::Result<Identity> {
        // SAFETY: no preconditions; the pseudo handle needs no closing.
        let token = process_token(unsafe { GetCurrentProcess() })?;
        Identity::of_token(handle(&token))
    }

    /// The identity behind `token` (a handle with `TOKEN_QUERY`; an impersonation token needs level identification or more).
    fn of_token(token: HANDLE) -> io::Result<Identity> {
        Ok(Identity { session: token_session(token)?, sid: token_sid(token)?, integrity: token_integrity(token)? })
    }

    /// Does this process trust `peer` (the other end of the pipe)? Same session, same user, and an integrity level
    /// that is not lower than ours: a process that runs with less right than we do must neither feed this one nor
    /// be fed by it.
    fn admits(&self, peer: &Identity) -> bool {
        peer.session == self.session && peer.sid == self.sid && integrity_at_least(peer.integrity, self.integrity)
    }
}

fn handle(h: &OwnedHandle) -> HANDLE {
    HANDLE(h.as_raw_handle())
}

/// The token of a process (a valid process handle with query access, or the pseudo handle).
fn process_token(process: HANDLE) -> io::Result<OwnedHandle> {
    let mut token = HANDLE::default();
    // SAFETY: the caller's `process` is valid; `token` receives a new handle.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.map_err(win_err)?;
    // SAFETY: `OpenProcessToken` returned a new handle, which nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(token.0) })
}

/// The token of the calling thread while it impersonates, queryable.
fn thread_token() -> io::Result<OwnedHandle> {
    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of the current thread is valid; `token` receives a new handle. `openasself = true`:
    // the access check runs as the process, because an identification-level token cannot pass one.
    unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut token) }.map_err(win_err)?;
    // SAFETY: `OpenThreadToken` returned a new handle, which nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(token.0) })
}

/// `GetTokenInformation` into a buffer that is 8-aligned (which `TOKEN_USER` and `TOKEN_MANDATORY_LABEL` need). Any
/// pointer in the data points into the same buffer.
fn token_info(token: HANDLE, class: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
    let mut len = 0u32;
    // SAFETY: a null buffer asks for the needed size, which lands in `len`.
    let _ = unsafe { GetTokenInformation(token, class, None, 0, &mut len) };
    if len == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buf` holds at least `len` bytes.
    unsafe { GetTokenInformation(token, class, Some(buf.as_mut_ptr().cast()), len, &mut len) }.map_err(win_err)?;
    Ok(buf)
}

/// A copy of the bytes of a valid SID.
///
/// # Safety
/// `sid` must point at a valid, readable SID.
unsafe fn copy_sid(sid: PSID) -> Vec<u8> {
    // SAFETY: the caller promises a valid SID, so `GetLengthSid` gives its byte length.
    let n = unsafe { GetLengthSid(sid) } as usize;
    // SAFETY: the `n` bytes of the SID are readable.
    unsafe { std::slice::from_raw_parts(sid.0.cast::<u8>(), n) }.to_vec()
}

/// The token user, as a binary SID.
fn token_sid(token: HANDLE) -> io::Result<Vec<u8>> {
    let buf = token_info(token, TokenUser)?;
    // SAFETY: the call filled `buf` with a `TOKEN_USER`, whose SID points into the same buffer (alive here).
    Ok(unsafe { copy_sid((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid) })
}

/// The mandatory integrity level of the token (the last sub-authority of its integrity SID).
fn token_integrity(token: HANDLE) -> io::Result<u32> {
    let buf = token_info(token, TokenIntegrityLevel)?;
    // SAFETY: the call filled `buf` with a `TOKEN_MANDATORY_LABEL`, whose SID points into the same buffer (alive here).
    let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid };
    // SAFETY: `sid` is a valid SID; the sub-authority count is read before an index is derived from it.
    unsafe {
        match *GetSidSubAuthorityCount(sid) {
            0 => Err(io::Error::from(io::ErrorKind::InvalidData)),
            n => Ok(*GetSidSubAuthority(sid, u32::from(n) - 1)),
        }
    }
}

/// The session the token belongs to.
fn token_session(token: HANDLE) -> io::Result<u32> {
    let buf = token_info(token, TokenSessionId)?;
    // The first four bytes of the buffer are the `u32` session id.
    Ok(buf[0] as u32)
}

/// The owner SID of a kernel object (`handle` needs `READ_CONTROL`).
fn object_owner(object: HANDLE) -> io::Result<Vec<u8>> {
    let mut needed = 0u32;
    // SAFETY: a null descriptor asks for the size.
    let _ = unsafe { GetKernelObjectSecurity(object, OWNER_SECURITY_INFORMATION.0, None, 0, &mut needed) };
    if needed == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
    let psd = PSECURITY_DESCRIPTOR(buf.as_mut_ptr().cast());
    // SAFETY: `buf` holds `needed` bytes.
    unsafe { GetKernelObjectSecurity(object, OWNER_SECURITY_INFORMATION.0, Some(psd), needed, &mut needed) }.map_err(win_err)?;
    let (mut owner, mut defaulted) = (PSID::default(), false.into());
    // SAFETY: `psd` is the descriptor just read; the out pointers are valid.
    unsafe { GetSecurityDescriptorOwner(psd, &mut owner, &mut defaulted) }.map_err(win_err)?;
    if owner.0.is_null() {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    // SAFETY: the owner SID sits inside `buf` (alive here).
    Ok(unsafe { copy_sid(owner) })
}

/// Is the server of `pipe` ours? Gives its process id when it is. Both checks must pass:
///
/// - the process behind the pipe runs in our session, as our user, at an integrity level not below ours (a low
///   integrity process of the same user could otherwise squat the name);
/// - the pipe object itself is owned by our user. A process id can be reused once the server is gone, the owner
///   of the object cannot: an old server of another user whose id now belongs to one of our processes is refused.
///   (The write goes to the pipe, not to the process, so a reused id also cannot receive the message.)
fn verify_server(pipe: HANDLE, me: &Identity) -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: `pipe` is a valid pipe handle and `pid` a valid out pointer.
    unsafe { GetNamedPipeServerProcessId(pipe, &mut pid) }.ok()?;
    // SAFETY: plain query; the handle is owned below. A server of another user (or higher integrity) is not
    // openable, which also counts as "not ours".
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    // SAFETY: `OpenProcess` returned a new handle, which nothing else owns.
    let process = unsafe { OwnedHandle::from_raw_handle(process.0) };
    let token = process_token(handle(&process)).ok()?;
    if !me.admits(&Identity::of_token(handle(&token)).ok()?) {
        return None;
    }
    (object_owner(pipe).ok()? == me.sid).then_some(pid)
}

/// The thread impersonates the client of a pipe for as long as this value lives, and reverts on every path.
struct Impersonating;

impl Impersonating {
    /// `pipe` is the server end, after it read from the client.
    fn client_of(pipe: HANDLE) -> Option<Impersonating> {
        // SAFETY: `pipe` is a valid pipe handle.
        unsafe { ImpersonateNamedPipeClient(pipe) }.ok()?;
        Some(Impersonating)
    }
}

impl Drop for Impersonating {
    fn drop(&mut self) {
        // SAFETY: no preconditions.
        if unsafe { RevertToSelf() }.is_err() {
            // The thread keeps the client's token. The client connected with identification level, so the token
            // cannot be used to act, but say so.
            eprintln!("nuk-shell: single instance: RevertToSelf failed");
        }
    }
}

/// Is the client of `pipe`, whose message the server has just read, one that this process trusts (`Identity::admits`)?
/// The client's token is read under identification-level impersonation.
fn client_is_trusted(pipe: HANDLE, me: &Identity) -> bool {
    let Some(_impersonating) = Impersonating::client_of(pipe) else { return false };
    let Ok(token) = thread_token() else { return false };
    Identity::of_token(handle(&token)).is_ok_and(|client| me.admits(&client))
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
        // and cannot act as us. Access: write data, and read the owner. Not `GENERIC_WRITE`, which on a pipe also
        // carries `FILE_CREATE_PIPE_INSTANCE`.
        let file = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                CLIENT_ACCESS,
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

/// What a client needs on the pipe: write the message, read the owner (`verify_server`), wait on the handle, and the
/// attributes (`CreateFileW` always asks for `FILE_READ_ATTRIBUTES`). Not `FILE_CREATE_PIPE_INSTANCE`, the right to
/// add an instance, which is the same bit as `FILE_APPEND_DATA` and so also part of `GENERIC_WRITE`: a client must
/// not open the pipe with that.
const CLIENT_ACCESS: u32 = FILE_WRITE_DATA.0 | FILE_READ_ATTRIBUTES.0 | READ_CONTROL.0 | SYNCHRONIZE.0;
/// The DACL while the server creates its instances: creating the second and third checks the access of the new server
/// handle (`FILE_CREATE_PIPE_INSTANCE`, read, `WRITE_DAC`, ...) against the first instance's DACL, so the user gets
/// everything. It is replaced by [`CLIENT_ACCESS`] (`restrict_pipe`) before the first client is served.
const CREATION_ACCESS: u32 = FILE_ALL_ACCESS.0;
/// `SYSTEM_MANDATORY_LABEL_NO_WRITE_UP`: a process of lower integrity cannot open the object for writing.
const LABEL_NO_WRITE_UP: u32 = 1;

/// Build a security descriptor and pass it to `f`: owner `user`, a DACL with one entry (`access` for `user`), and,
/// when `label` is given, a SACL with a mandatory label of that integrity level and no-write-up.
fn with_descriptor<R>(user: &[u8], access: u32, label: Option<u32>, f: impl FnOnce(PSECURITY_DESCRIPTOR) -> R) -> io::Result<R> {
    let user_sid = PSID(user.as_ptr().cast_mut().cast());
    // The DACL: its header plus one ACCESS_ALLOWED_ACE, whose last member (`SidStart`) is the first DWORD of the SID.
    let acl_len = (size_of::<ACL>() + size_of::<ACCESS_ALLOWED_ACE>() - size_of::<u32>() + user.len()).next_multiple_of(4);
    let mut acl_buf = vec![0u32; acl_len / 4];
    let acl = acl_buf.as_mut_ptr().cast::<ACL>();
    // SAFETY: `acl` points at `acl_len` zeroed, DWORD-aligned bytes. `user` is a valid SID (from `token_sid`).
    unsafe {
        InitializeAcl(acl, acl_len as u32, ACL_REVISION).map_err(win_err)?;
        AddAccessAllowedAce(acl, ACL_REVISION, access, user_sid).map_err(win_err)?;
    }
    // The SACL: its header plus one mandatory label ACE (4 bytes header, 4 bytes policy, the SID).
    let label_sid = label.map(integrity_sid);
    let sacl_len = (size_of::<ACL>() + 8 + label_sid.map_or(0, |s| s.len())).next_multiple_of(4);
    let mut sacl_buf = vec![0u32; sacl_len / 4];
    let sacl = sacl_buf.as_mut_ptr().cast::<ACL>();
    if let Some(sid) = &label_sid {
        // SAFETY: `sacl` points at `sacl_len` zeroed, DWORD-aligned bytes; `sid` is a valid SID.
        unsafe {
            InitializeAcl(sacl, sacl_len as u32, ACL_REVISION_DS).map_err(win_err)?;
            AddMandatoryAce(sacl, ACL_REVISION_DS, ACE_FLAGS(0), LABEL_NO_WRITE_UP, PSID(sid.as_ptr().cast_mut().cast())).map_err(win_err)?;
        }
    }
    let mut sd = SECURITY_DESCRIPTOR::default();
    let psd = PSECURITY_DESCRIPTOR((&raw mut sd).cast::<c_void>());
    // SAFETY: `psd` points at a `SECURITY_DESCRIPTOR` that lives past the calls; the ACLs and the SID outlive them too.
    unsafe {
        // SECURITY_DESCRIPTOR_REVISION
        InitializeSecurityDescriptor(psd, 1).map_err(win_err)?;
        SetSecurityDescriptorOwner(psd, Some(user_sid), false).map_err(win_err)?;
        SetSecurityDescriptorDacl(psd, true, Some(acl), false).map_err(win_err)?;
        if label_sid.is_some() {
            SetSecurityDescriptorSacl(psd, true, Some(sacl), false).map_err(win_err)?;
        }
    }
    Ok(f(psd))
}

/// One instance of the pipe. Owner and only DACL entry: the SID `user` ([`CREATION_ACCESS`] for now, see
/// `restrict_pipe`). Mandatory label: integrity level `label`, no-write-up, so a process below that level cannot open it
/// at all (an elevated server gets a label above medium here; without it the object is implicitly medium).
fn create_pipe(name: &[u16], first: bool, user: &[u8], label: u32) -> io::Result<OwnedHandle> {
    let first = if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { Default::default() };
    // `WRITE_DAC` on the handle: `restrict_pipe` replaces the DACL through it.
    let mode = PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED | first | FILE_FLAGS_AND_ATTRIBUTES(WRITE_DAC.0);
    with_descriptor(user, CREATION_ACCESS, Some(label), |psd| {
        let attributes =
            SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: psd.0, bInheritHandle: false.into() };
        // SAFETY: `name` is NUL-terminated and outlives the call; `attributes` and the descriptor are alive during the
        // call (the system copies them).
        let pipe = unsafe {
            CreateNamedPipeW(
                PCWSTR(name.as_ptr()),
                mode,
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
    })?
}

/// Replace the DACL of an instance by a single entry, [`CLIENT_ACCESS`] for `user`: from now on no client, not even
/// one of the same user, may add an instance of the pipe (`FILE_CREATE_PIPE_INSTANCE`).
fn restrict_pipe(pipe: &OwnedHandle, user: &[u8]) -> io::Result<()> {
    with_descriptor(user, CLIENT_ACCESS, None, |psd| {
        // SAFETY: `pipe` is a valid handle with `WRITE_DAC`; `psd` is a valid descriptor with a DACL.
        unsafe { SetKernelObjectSecurity(handle(pipe), DACL_SECURITY_INFORMATION, psd) }.map_err(win_err)
    })?
}

impl Listener {
    fn start(pipe_name: &str, sink: Sink, me: &Identity) -> io::Result<Listener> {
        Listener::start_labelled(pipe_name, sink, me, me.integrity)
    }

    /// `label` is the integrity level of the pipe's mandatory label, which is [`Identity::integrity`] for a real
    /// listener; the tests lower it to let a low-integrity client in and see that the server turns it away.
    fn start_labelled(pipe_name: &str, sink: Sink, me: &Identity, label: u32) -> io::Result<Listener> {
        let name = wide(pipe_name);
        // The first instance fails when the name exists: that is what tells a squatted name from a free one.
        let mut pipes = vec![create_pipe(&name, true, &me.sid, label)?];
        // Further instances join the pipe that is ours now. When one fails, fewer serve.
        while pipes.len() < PIPE_INSTANCES as usize {
            let Ok(p) = create_pipe(&name, false, &me.sid, label) else { break };
            pipes.push(p);
        }
        // Every instance, before any client is served. Failing here fails the whole listener: no pipe rather than
        // one that anybody of the user's processes could add instances to.
        for p in &pipes {
            restrict_pipe(p, &me.sid)?;
        }
        // SAFETY: no preconditions; a manual-reset event, not signalled.
        let stop = unsafe { CreateEventW(None, true, false, None) }.map_err(win_err)?;
        // SAFETY: `CreateEventW` returned a new handle, which nothing else owns.
        let stop = unsafe { OwnedHandle::from_raw_handle(stop.0) };
        // On an error below, dropping the half-built listener stops the threads that already run.
        let mut listener = Listener { stop, threads: Vec::new() };
        for (n, pipe) in pipes.into_iter().enumerate() {
            let (stop, sink, me) = (listener.stop.try_clone()?, sink.clone(), me.clone());
            listener.threads.push(std::thread::Builder::new().name(format!("nuk-single-instance-{n}")).spawn(move || serve(&pipe, &stop, &sink, &me))?);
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

/// The pipe thread of one instance: accept a client, read its message, check who sent it (`client_is_trusted`), hand
/// it to the sink, repeat until `stop` is set. A message from a client that is not trusted is dropped unparsed.
fn serve(pipe: &OwnedHandle, stop: &OwnedHandle, sink: &Sink, me: &Identity) {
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
            && let Some(bytes) = read_message(pipe, &read_event, stop, READ_TIMEOUT)
            && client_is_trusted(handle(pipe), me)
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

/// Read until the client closes. `None` when the message is too big, takes longer than `timeout`, or the thread is
/// stopping.
fn read_message(pipe: &OwnedHandle, event: &OwnedHandle, stop: &OwnedHandle, timeout: Duration) -> Option<Vec<u8>> {
    let deadline = Instant::now() + timeout;
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        // A client that trickles bytes never leaves a read pending (each read finds data at once), so the deadline
        // has to be looked at here and not only while waiting.
        if Instant::now() >= deadline {
            return None;
        }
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
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, WAIT_EVENT};
    use windows::Win32::Storage::FileSystem::{FILE_APPEND_DATA, FILE_CREATE_PIPE_INSTANCE};
    use windows::Win32::Security::{
        ACL_SIZE_INFORMATION, AclSizeInformation, CREATE_RESTRICTED_TOKEN_FLAGS, LABEL_SECURITY_INFORMATION, CreateRestrictedToken, DuplicateTokenEx, GetAce,
        GetAclInformation, GetSecurityDescriptorDacl, GetSecurityDescriptorSacl, SECURITY_IMPERSONATION_LEVEL,
        SetTokenInformation, TOKEN_ACCESS_MASK, TOKEN_ADJUST_DEFAULT, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_TYPE, TokenImpersonation,
        TokenPrimary,
    };
    use windows::Win32::System::Threading::{
        CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, DETACHED_PROCESS, PROCESS_INFORMATION, STARTUPINFOW, SetThreadToken, TerminateProcess,
        WaitForSingleObject,
    };
    use windows::core::PWSTR;

    const SHORT: Duration = Duration::from_millis(300);
    const IL_LOW: u32 = 0x1000;
    const IL_MEDIUM: u32 = 0x2000;
    const IL_HIGH: u32 = 0x3000;
    const IL_SYSTEM: u32 = 0x4000;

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
            let h = unsafe { CreateFileW(PCWSTR(name.as_ptr()), CLIENT_ACCESS, FILE_SHARE_MODE(0), None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None) };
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

    // --- N1/N2: who may talk to whom ---

    /// The entries of an object's ACL as (type, mask, SID), for the DACL or the SACL (`LABEL_SECURITY_INFORMATION`).
    fn acl_entries(object: HANDLE, info: u32, sacl: bool) -> Vec<(u8, u32, Vec<u8>)> {
        let mut needed = 0u32;
        // SAFETY: a null descriptor asks for the size.
        let _ = unsafe { GetKernelObjectSecurity(object, info, None, 0, &mut needed) };
        assert!(needed > 0);
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let psd = PSECURITY_DESCRIPTOR(buf.as_mut_ptr().cast());
        // SAFETY: `buf` holds `needed` bytes.
        unsafe { GetKernelObjectSecurity(object, info, Some(psd), needed, &mut needed) }.unwrap();
        let (mut present, mut defaulted) = (false.into(), false.into());
        let mut acl: *mut ACL = std::ptr::null_mut();
        // SAFETY: `psd` is the descriptor just read; the out pointers are valid.
        unsafe {
            if sacl {
                GetSecurityDescriptorSacl(psd, &mut present, &mut acl, &mut defaulted)
            } else {
                GetSecurityDescriptorDacl(psd, &mut present, &mut acl, &mut defaulted)
            }
        }
        .unwrap();
        assert!(present.as_bool() && !acl.is_null(), "an explicit ACL");
        let mut size = ACL_SIZE_INFORMATION::default();
        // SAFETY: `acl` is the ACL inside `buf`; `size` has the size the call is told.
        unsafe { GetAclInformation(acl, (&raw mut size).cast(), size_of::<ACL_SIZE_INFORMATION>() as u32, AclSizeInformation) }.unwrap();
        (0..size.AceCount)
            .map(|i| {
                let mut ace: *mut c_void = std::ptr::null_mut();
                // SAFETY: `i` is below the count.
                unsafe { GetAce(acl, i, &mut ace) }.unwrap();
                // SAFETY: `ace` points at an ACE inside `buf`; every ACE type used here is header, mask, SID.
                let ace = unsafe { &*ace.cast::<ACCESS_ALLOWED_ACE>() };
                // SAFETY: the SID sits inside the ACE.
                let sid = unsafe { copy_sid(PSID((&raw const ace.SidStart).cast_mut().cast())) };
                (ace.Header.AceType, ace.Mask, sid)
            })
            .collect()
    }

    /// N1b: no entry of the pipe's DACL carries the right to add an instance, the owner is the user, and the label is
    /// at the server's integrity level with no-write-up. A further instance is refused once the DACL is narrowed.
    #[test]
    fn the_pipe_grants_the_user_no_right_to_add_instances() {
        let me = Identity::current().unwrap();
        let name = wide(&names(&test_id("dacl")).unwrap().pipe);
        let first = create_pipe(&name, true, &me.sid, me.integrity).unwrap();
        // While the server builds its instances, the creating DACL lets the second one join the first.
        let second = create_pipe(&name, false, &me.sid, me.integrity).unwrap();
        for p in [&first, &second] {
            restrict_pipe(p, &me.sid).unwrap();
        }

        for p in [&first, &second] {
            let dacl = acl_entries(handle(p), DACL_SECURITY_INFORMATION.0, false);
            assert_eq!(dacl.len(), 1, "one entry only");
            let (kind, mask, sid) = &dacl[0];
            assert_eq!(*kind, 0, "ACCESS_ALLOWED_ACE_TYPE");
            assert_eq!(sid, &me.sid, "the entry is the current user");
            assert_eq!(*mask, CLIENT_ACCESS, "write data, read attributes and control, synchronize, and nothing else");
            assert_eq!(mask & (FILE_CREATE_PIPE_INSTANCE.0 | FILE_APPEND_DATA.0), 0, "no right to add an instance");
            assert_eq!(mask & 0xf000_0000, 0, "no generic rights");
            assert_eq!(object_owner(handle(p)).unwrap(), me.sid, "the owner is the user, whoever the token's default owner is");

            let label = acl_entries(handle(p), LABEL_SECURITY_INFORMATION.0, true);
            assert_eq!(label.len(), 1);
            let (kind, policy, sid) = &label[0];
            assert_eq!(*kind, 0x11, "SYSTEM_MANDATORY_LABEL_ACE_TYPE");
            assert_eq!(*policy, LABEL_NO_WRITE_UP);
            assert_eq!(sid.as_slice(), integrity_sid(me.integrity), "the label is the server's own level");
        }

        // The user's own process cannot add another instance any more.
        let e = create_pipe(&name, false, &me.sid, me.integrity).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(ERROR_ACCESS_DENIED.0 as i32), "{e}");
    }

    /// N1: the real listener ends with the narrowed DACL on every instance, and a client that opens with the access
    /// `forward` asks for gets in.
    #[test]
    fn the_listener_serves_with_the_narrowed_dacl() {
        let id = test_id("narrowed");
        let (sink, rx) = channel_sink();
        let guard = primary(acquire_test(&id, &[], "C:\\first", sink));
        assert!(guard.can_activate());
        let pipe = names(&id).unwrap().pipe;
        // The DACL of the instance a client reaches, read through the client's own handle (it opens with
        // `READ_CONTROL`): one entry, and not the one the instances were created with.
        let client = open_client(&pipe).unwrap();
        let dacl = acl_entries(handle(&client), DACL_SECURITY_INFORMATION.0, false);
        assert_eq!(dacl.len(), 1);
        assert_eq!(dacl[0].1, CLIENT_ACCESS, "the listener narrows the instances before it serves");
        drop(client);
        raw_send(&pipe, &encode(&launch(&["narrow"], "C:\\x"))).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("delivered").args, vec![os("narrow")]);
    }

    /// Open the pipe the way `forward` does (same access and SQOS flags), without checking the server.
    fn open_client(pipe: &str) -> io::Result<OwnedHandle> {
        let name = wide(pipe);
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            // SAFETY: `name` is NUL-terminated and outlives the call.
            let h = unsafe {
                CreateFileW(
                    PCWSTR(name.as_ptr()),
                    CLIENT_ACCESS,
                    FILE_SHARE_MODE(0),
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    None,
                )
            };
            match h {
                // SAFETY: a new handle, which nothing else owns.
                Ok(h) => return Ok(unsafe { OwnedHandle::from_raw_handle(h.0) }),
                Err(e) if is_code(&e, ERROR_PIPE_BUSY) && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
                Err(e) => return Err(win_err(e)),
            }
        }
    }

    /// Open the pipe with `open_client` and write `message`, without checking the server.
    fn raw_send(pipe: &str, message: &[u8]) -> io::Result<()> {
        let file = open_client(pipe)?;
        let mut written = 0u32;
        // SAFETY: `file` is a valid pipe handle; `message` and `written` outlive the call.
        unsafe { WriteFile(handle(&file), Some(message), Some(&mut written), None) }.map_err(win_err)
    }

    /// `S-1-16-<rid>` as the integrity level of `token`.
    fn set_integrity(token: HANDLE, rid: u32) {
        let sid = integrity_sid(rid);
        // The structure, immediately followed by nothing: the SID is referenced by pointer.
        let label = TOKEN_MANDATORY_LABEL { Label: windows::Win32::Security::SID_AND_ATTRIBUTES { Sid: PSID(sid.as_ptr().cast_mut().cast()), Attributes: 0x20 } };
        // SAFETY: `token` has `TOKEN_ADJUST_DEFAULT`; `label` and the SID it points at live past the call. The size is
        // the structure plus the SID, as `TOKEN_MANDATORY_LABEL` is documented.
        unsafe { SetTokenInformation(token, TokenIntegrityLevel, (&raw const label).cast(), (size_of::<TOKEN_MANDATORY_LABEL>() + sid.len()) as u32) }
            .unwrap();
    }

    /// A copy of the process token, at integrity level `rid`: an impersonation token for a thread, or a primary one
    /// (also stripped of privileges and group rights, `CreateRestrictedToken`) to start a process with.
    fn token_at(rid: u32, kind: TOKEN_TYPE) -> OwnedHandle {
        let mut own = HANDLE::default();
        // SAFETY: the pseudo handle is valid; `own` receives a new handle.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT, &mut own) }.unwrap();
        // SAFETY: a new handle, which nothing else owns.
        let own = unsafe { OwnedHandle::from_raw_handle(own.0) };
        let mut new = HANDLE::default();
        if kind == TokenPrimary {
            // SAFETY: `own` is a valid token with `TOKEN_DUPLICATE`; `new` receives a new handle.
            unsafe { CreateRestrictedToken(handle(&own), CREATE_RESTRICTED_TOKEN_FLAGS(1), None, None, None, &mut new) }.unwrap();
        } else {
            // 0x02000000: MAXIMUM_ALLOWED.
            // SAFETY: as above.
            unsafe { DuplicateTokenEx(handle(&own), TOKEN_ACCESS_MASK(0x0200_0000), None, SECURITY_IMPERSONATION_LEVEL(2), kind, &mut new) }.unwrap();
        }
        // SAFETY: a new handle, which nothing else owns.
        let new = unsafe { OwnedHandle::from_raw_handle(new.0) };
        set_integrity(handle(&new), rid);
        new
    }

    /// Run `f` on this thread with a low-integrity impersonation token: whoever it connects to sees a low client.
    fn as_low<R>(f: impl FnOnce() -> R) -> R {
        struct Revert;
        impl Drop for Revert {
            fn drop(&mut self) {
                // SAFETY: no thread token handle is passed, which ends the impersonation.
                unsafe { SetThreadToken(None, None) }.unwrap();
            }
        }
        let token = token_at(IL_LOW, TokenImpersonation);
        // SAFETY: `None` is the calling thread; `token` is a valid impersonation token.
        unsafe { SetThreadToken(None, Some(handle(&token))) }.unwrap();
        let _revert = Revert;
        f()
    }

    /// The integrity comparison: `have >= need`, as numbers, across the levels Windows defines.
    #[test]
    fn integrity_levels_order_as_numbers() {
        let levels = [0, IL_LOW, 0x1100, IL_MEDIUM, 0x2100, IL_HIGH, IL_SYSTEM];
        for (i, &need) in levels.iter().enumerate() {
            for (j, &have) in levels.iter().enumerate() {
                assert_eq!(integrity_at_least(have, need), j >= i, "have {have:#x}, need {need:#x}");
            }
        }
        assert_eq!(integrity_sid(IL_MEDIUM), [1, 1, 0, 0, 0, 0, 0, 16, 0x00, 0x20, 0, 0], "S-1-16-8192");
        assert_eq!(integrity_sid(IL_HIGH), [1, 1, 0, 0, 0, 0, 0, 16, 0x00, 0x30, 0, 0], "S-1-16-12288");
    }

    /// N1a/N2: the trust decision, on made-up identities (no elevation needed).
    #[test]
    fn admits_decides_by_session_user_and_integrity() {
        let me = Identity { session: 2, sid: vec![1, 1, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0], integrity: IL_MEDIUM };
        assert!(me.admits(&me.clone()), "the same identity");
        assert!(me.admits(&Identity { integrity: IL_HIGH, ..me.clone() }), "a stronger peer of the same user");
        assert!(me.admits(&Identity { integrity: IL_SYSTEM, ..me.clone() }));
        assert!(!me.admits(&Identity { integrity: IL_LOW, ..me.clone() }), "a low peer");
        assert!(!me.admits(&Identity { integrity: 0, ..me.clone() }), "an untrusted peer");
        assert!(!me.admits(&Identity { integrity: IL_MEDIUM - 1, ..me.clone() }), "just below ours is below");
        let other_user = Identity { sid: vec![1, 1, 0, 0, 0, 0, 0, 5, 22, 0, 0, 0], ..me.clone() };
        assert!(!me.admits(&other_user));
        assert!(!me.admits(&Identity { session: 3, ..me.clone() }), "another session");
        // An elevated process (high) admits no medium peer, but a high one.
        let elevated = Identity { integrity: IL_HIGH, ..me.clone() };
        assert!(!elevated.admits(&me));
        assert!(elevated.admits(&elevated.clone()));
    }

    /// The real token reads: user, session and integrity of this process, and of a low copy of its token.
    #[test]
    fn identity_reads_the_token() {
        let me = Identity::current().unwrap();
        assert_eq!(me.session, current_session());
        assert!(me.integrity >= IL_LOW, "a process at untrusted level could not run this test: {:#x}", me.integrity);
        assert!(me.integrity <= IL_SYSTEM);
        assert_eq!(me.sid[0], 1, "a SID, revision 1");

        for kind in [TokenImpersonation, TokenPrimary] {
            let token = token_at(IL_LOW, kind);
            let low = Identity::of_token(handle(&token)).unwrap();
            assert_eq!(low.integrity, IL_LOW);
            assert_eq!((low.session, &low.sid), (me.session, &me.sid), "same user and session, lower level");
            assert!(!me.admits(&low) || me.integrity == IL_LOW);
        }
        // Under impersonation, the thread token is what `client_is_trusted` reads.
        let seen = as_low(|| Identity::of_token(handle(&thread_token().unwrap())).unwrap());
        assert_eq!(seen.integrity, IL_LOW);
        // And the impersonation is over.
        assert!(thread_token().is_err(), "the thread must be back to the process token");
    }

    /// N1a: a process of a lower level cannot even open the pipe: the mandatory label has no-write-up. (A pipe of an
    /// elevated server is labelled high, so that a medium process of the same user cannot write to it.)
    #[test]
    fn a_low_integrity_client_cannot_open_the_pipe() {
        let id = test_id("low-open");
        let (sink, rx) = channel_sink();
        let _guard = primary(acquire_test(&id, &[], "C:\\first", sink));
        let pipe = names(&id).unwrap().pipe;
        let msg = encode(&launch(&["from-low"], "C:\\x"));
        let e = as_low(|| raw_send(&pipe, &msg)).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(ERROR_ACCESS_DENIED.0 as i32), "{e}");
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        // The same message at the server's own level goes through.
        raw_send(&pipe, &msg).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("delivered").args, vec![os("from-low")]);
    }

    /// N1a: the server's own check. The label is lowered to let a low-integrity client in (as it would be in an
    /// elevated server whose label was missing): its message is written, read, and dropped unparsed, and the same
    /// instance serves the next, trusted client (so the impersonation was reverted).
    #[test]
    fn the_server_drops_a_message_from_a_low_integrity_client() {
        let id = test_id("low-client");
        let me = Identity::current().unwrap();
        if me.integrity <= IL_LOW {
            return; // nothing lower to test with
        }
        let pipe = names(&id).unwrap().pipe;
        let (sink, rx) = channel_sink();
        let _listener = Listener::start_labelled(&pipe, sink, &me, IL_LOW).unwrap();

        let msg = encode(&launch(&["from-low"], "C:\\x"));
        // Several rounds: the three instances each see a low client, and each must revert.
        for _ in 0..4 {
            as_low(|| raw_send(&pipe, &msg)).expect("the low label lets the client in and write");
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "a low-integrity client must not be believed");
        }
        for n in 0..4 {
            assert_eq!(forward(&pipe, &encode(&launch(&["from-me", &n.to_string()], "C:\\y")), &me, CONNECT_TIMEOUT), Forward::Sent);
            let got = rx.recv_timeout(Duration::from_secs(5)).expect("a trusted message after the refused ones");
            assert_eq!(got.args, vec![os("from-me"), os(&n.to_string())]);
        }
    }

    /// N2: the helper process of `a_low_integrity_server_is_not_verified`: it squats the pipe name with default
    /// security and waits to be killed. Does nothing unless the parent started it.
    #[test]
    #[ignore = "helper process of a_low_integrity_server_is_not_verified"]
    fn low_integrity_squatter_child() {
        let Some(pipe) = std::env::var_os("NUK_TEST_SQUAT_PIPE") else { return };
        let squat = squat(pipe.to_str().unwrap());
        // Take one client after the other, reading nothing, for a minute at most.
        let end = Instant::now() + Duration::from_secs(60);
        while Instant::now() < end {
            // SAFETY: `squat` is a valid pipe handle (not overlapped, so the call blocks until a client connects).
            let _ = unsafe { ConnectNamedPipe(handle(&squat), None) };
            std::thread::sleep(Duration::from_millis(50));
            // SAFETY: as above.
            let _ = unsafe { DisconnectNamedPipe(handle(&squat)) };
        }
    }

    /// A child process that is killed (and waited for) when dropped.
    struct Child(OwnedHandle);

    impl Drop for Child {
        fn drop(&mut self) {
            // SAFETY: a valid process handle with terminate and synchronize access (`CreateProcessAsUserW`).
            unsafe {
                let _ = TerminateProcess(handle(&self.0), 1);
                let _: WAIT_EVENT = WaitForSingleObject(handle(&self.0), 5000);
            }
        }
    }

    /// Start this test binary as the helper, with a low-integrity primary token and no console.
    fn spawn_low_integrity_squatter(pipe: &str) -> io::Result<Child> {
        let token = token_at(IL_LOW, TokenPrimary);
        let exe = std::env::current_exe()?;
        let mut cmd = wide(&format!("\"{}\" --exact single_instance::tests::low_integrity_squatter_child --ignored", exe.display()));
        let mut env: Vec<u16> = Vec::new();
        let extra = [(OsString::from("NUK_TEST_SQUAT_PIPE"), OsString::from(pipe))];
        for (k, v) in std::env::vars_os().chain(extra) {
            env.extend(k.encode_wide().chain([u16::from(b'=')]).chain(v.encode_wide()).chain([0]));
        }
        env.push(0);
        let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let mut pi = PROCESS_INFORMATION::default();
        // SAFETY: `cmd` is a NUL-terminated, writable buffer; `env` a double-NUL-terminated block; both outlive the
        // call. `token` is a primary token with `TOKEN_ASSIGN_PRIMARY | TOKEN_DUPLICATE | TOKEN_QUERY`.
        unsafe {
            CreateProcessAsUserW(
                Some(handle(&token)),
                PCWSTR::null(),
                Some(PWSTR(cmd.as_mut_ptr())),
                None,
                None,
                false,
                DETACHED_PROCESS | CREATE_UNICODE_ENVIRONMENT,
                Some(env.as_ptr().cast()),
                PCWSTR::null(),
                &si,
                &mut pi,
            )
        }
        .map_err(win_err)?;
        // SAFETY: `CreateProcessAsUserW` returned two new handles, which nothing else owns.
        drop(unsafe { OwnedHandle::from_raw_handle(pi.hThread.0) });
        // SAFETY: as above.
        Ok(Child(unsafe { OwnedHandle::from_raw_handle(pi.hProcess.0) }))
    }

    /// N2a: a low-integrity process of the same user that squats the pipe name is not believed. The control: with the
    /// integrity requirement lowered to its level, the same server passes (so the refusal is about the level).
    #[test]
    fn a_low_integrity_server_is_not_verified() {
        let me = Identity::current().unwrap();
        if me.integrity <= IL_LOW {
            return;
        }
        let pipe = names(&test_id("low-squat")).unwrap().pipe;
        let _child = spawn_low_integrity_squatter(&pipe).expect("a low-integrity helper process starts");
        let msg = encode(&launch(&["for-the-squatter"], "C:\\x"));
        // The helper needs a moment to start and create the pipe; `forward` waits for the name.
        assert_eq!(forward(&pipe, &msg, &me, Duration::from_secs(15)), Forward::Unverified, "the message must not be written");
        let as_low_user = Identity { integrity: IL_LOW, ..me.clone() };
        assert_eq!(forward(&pipe, &msg, &as_low_user, Duration::from_secs(5)), Forward::Sent, "control: user, session and owner match");
    }

    /// N2b: `verify_server` also reads the pipe object's owner. The real server owns its pipe as the user (set
    /// explicitly, so an elevated server, whose default owner is the Administrators group, passes too).
    ///
    /// Not testable here: a pipe with a different owner. Setting an owner other than the token user or a group of
    /// the token needs `SeRestorePrivilege`, which a test does not have, so the refusal itself is covered by the
    /// decision `owner == me.sid` only.
    #[test]
    fn the_server_owns_its_pipe_as_the_user() {
        let id = test_id("owner");
        let me = Identity::current().unwrap();
        let (sink, _rx) = channel_sink();
        let _guard = primary(acquire_test(&id, &[], "C:\\first", sink));
        let pipe = names(&id).unwrap().pipe;
        assert_eq!(forward(&pipe, &encode(&launch(&[], "C:\\x")), &me, SHORT), Forward::Sent);

        let name = wide(&names(&test_id("owner2")).unwrap().pipe);
        let p = create_pipe(&name, true, &me.sid, me.integrity).unwrap();
        assert_eq!(object_owner(handle(&p)).unwrap(), me.sid);
    }

    /// N4: the deadline is looked at at the top of the read loop, not only while a read is pending. A message that
    /// is already in the pipe (every read finds data at once, none ever waits) is refused after the deadline. Without
    /// the check, a read that never waits never meets the deadline, and the same bytes were taken as a message.
    #[test]
    fn the_read_deadline_holds_when_no_read_waits() {
        let me = Identity::current().unwrap();
        let name = wide(&names(&test_id("deadline")).unwrap().pipe);
        let server = create_pipe(&name, true, &me.sid, me.integrity).unwrap();
        let pipe = names(&test_id("deadline")).unwrap().pipe;
        // Several chunks, written and closed before the server reads anything.
        let message = encode(&launch(&["x"; 3000], "C:\\x"));
        assert!(message.len() > 3 * 4096 && message.len() <= MAX_MESSAGE);
        {
            let client = open_client(&pipe).unwrap();
            let mut written = 0u32;
            // SAFETY: `client` is a valid pipe handle; the buffer and `written` outlive the call.
            unsafe { WriteFile(handle(&client), Some(&message), Some(&mut written), None) }.unwrap();
            assert_eq!(written as usize, message.len());
        }
        let (connect_event, read_event, stop) = (new_event().unwrap(), new_event().unwrap(), new_event().unwrap());
        let mut ov = OVERLAPPED { hEvent: handle(&connect_event), ..Default::default() };
        // SAFETY: `server` is a valid overlapped pipe handle; the client has written and closed, so the call answers at once.
        let connect = unsafe { ConnectNamedPipe(handle(&server), Some(&mut ov)) };
        assert!(connect.is_err_and(|e| is_code(&e, ERROR_PIPE_CONNECTED) || is_code(&e, ERROR_NO_DATA)), "the call answers at once");

        assert_eq!(read_message(&server, &read_event, &stop, Duration::ZERO), None, "past the deadline before the first read");
        // The data is still in the pipe (the refused read took none), so with time, it is the whole message.
        assert_eq!(read_message(&server, &read_event, &stop, READ_TIMEOUT).as_deref(), Some(message.as_slice()));
    }

    /// N4: a client that sends one byte every 20 ms is cut off by the server at the read deadline, and the instance
    /// serves the next client.
    #[test]
    fn a_trickling_client_is_cut_off_at_the_deadline() {
        let id = test_id("trickle");
        let (sink, rx) = channel_sink();
        let _guard = primary(acquire_test(&id, &[], "C:\\first", sink));
        let pipe = names(&id).unwrap().pipe;

        let file = open_client(&pipe).unwrap();
        let t0 = Instant::now();
        let cut_off = loop {
            let mut written = 0u32;
            // SAFETY: `file` is a valid pipe handle; the buffer and `written` outlive the call.
            if unsafe { WriteFile(handle(&file), Some(b"x"), Some(&mut written), None) }.is_err() {
                break t0.elapsed();
            }
            assert!(t0.elapsed() < Duration::from_secs(5), "the server never cut the client off");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(cut_off >= READ_TIMEOUT - Duration::from_millis(200), "cut off after {cut_off:?}, before the deadline");
        assert!(cut_off < READ_TIMEOUT + Duration::from_millis(1500), "cut off after {cut_off:?}");
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err(), "a trickle is never delivered");
        drop(file);
        raw_send(&pipe, &encode(&launch(&["after"], "C:\\x"))).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("delivered").args, vec![os("after")]);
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
