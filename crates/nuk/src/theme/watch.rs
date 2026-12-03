//! Live watching of the user theme folder: `notify` events, a debounce thread, and delivery to the UI thread.
//!
//! ```text
//! notify thread ──Msg──▶ worker thread (debounce, read, hash, parse) ──UserFilesChange──▶ sink
//!                                                                          │ production: slint::invoke_from_event_loop
//!                                                                          ▼ UI thread: ThemeStore::apply_user_files
//! ```
//!
//! The worker reads each changed file and parses it ([`UserFile::prepare`]: JSON syntax, top-level keys, the
//! `kit` overlay checked against the leaf table, the diagnostics capped), so the UI thread never parses a
//! changed file. The merge over the base theme stays on the UI thread (`ThemeStore::apply_user_files`): it
//! depends on every theme the changed one extends, and those live in the single-threaded store. It is cheap
//! (the parsed overlay holds valid leaves only) and cached per theme, so a batch merges only the changed
//! themes and those that extend them.

use super::{ThemeStore, UserFile, UserFilesChange, files};
use notify::{EventKind, RecursiveMode, Watcher};
use std::cell::RefCell;
use std::cmp::min;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Weak;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A burst of events is flushed this long after the last event ...
const QUIET: Duration = Duration::from_millis(150);
/// ... and at the latest this long after the first one.
const MAX_WAIT: Duration = Duration::from_secs(1);
/// A file that stays locked is tried this many more times (about 150 ms apart) and then given up.
const BUSY_RETRIES: u8 = 3;

/// Where a batch goes. Production: `invoke_from_event_loop`. Tests: a channel.
pub(crate) type Sink = Box<dyn Fn(UserFilesChange) + Send>;

/// Stops the watcher and its thread when dropped.
pub struct WatchGuard {
    tx: mpsc::Sender<Msg>,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Kept alive: dropping it stops the OS watch.
    _watcher: notify::RecommendedWatcher,
    /// The registry slot of the store (production only).
    key: Option<u64>,
}

impl fmt::Debug for WatchGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WatchGuard").field("running", &!self.stopped.load(Ordering::Relaxed)).finish_non_exhaustive()
    }
}

impl Drop for WatchGuard {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        let _ = self.tx.send(Msg::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        if let Some(key) = self.key {
            REGISTRY.with(|r| r.borrow_mut().remove(&key));
        }
    }
}

/// Why watching could not start.
#[derive(Debug)]
pub enum WatchError {
    /// The store has no user theme folder (`UserDir::None`).
    NoUserDir,
    /// The folder could not be created.
    Io(std::io::Error),
    /// The OS watch could not be set up.
    Notify(notify::Error),
}

impl fmt::Display for WatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WatchError::NoUserDir => f.write_str("the theme store has no user theme folder to watch"),
            WatchError::Io(e) => write!(f, "cannot create the theme folder: {e}"),
            WatchError::Notify(e) => write!(f, "cannot watch the theme folder: {e}"),
        }
    }
}

impl std::error::Error for WatchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WatchError::NoUserDir => None,
            WatchError::Io(e) => Some(e),
            WatchError::Notify(e) => Some(e),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Debounce (pure).
// ---------------------------------------------------------------------------------------------

/// What one flush has to look at.
#[derive(Debug, PartialEq, Eq)]
struct Due {
    paths: Vec<PathBuf>,
    /// The OS lost events (buffer overflow): read the whole folder.
    rescan: bool,
}

/// Collects changed paths; says when they are due: `QUIET` after the last event, `MAX_WAIT` after the first.
#[derive(Debug)]
struct Debounce {
    quiet: Duration,
    max: Duration,
    first: Option<Instant>,
    last: Instant,
    paths: BTreeSet<PathBuf>,
    rescan: bool,
}

impl Debounce {
    fn new(quiet: Duration, max: Duration) -> Self {
        Debounce { quiet, max, first: None, last: Instant::now(), paths: BTreeSet::new(), rescan: false }
    }

    fn mark(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.last = now;
    }

    fn push(&mut self, now: Instant, path: PathBuf) {
        self.paths.insert(path);
        self.mark(now);
    }

    fn push_rescan(&mut self, now: Instant) {
        self.rescan = true;
        self.mark(now);
    }

    /// When the pending events are due, or `None` when nothing is pending.
    fn deadline(&self) -> Option<Instant> {
        let first = self.first?;
        Some(min(self.last + self.quiet, first + self.max))
    }

    /// Take the pending events when they are due at `now`.
    fn take_due(&mut self, now: Instant) -> Option<Due> {
        (self.deadline()? <= now).then(|| self.take()).flatten()
    }

    /// Take the pending events now.
    fn take(&mut self) -> Option<Due> {
        self.first = None;
        let rescan = std::mem::take(&mut self.rescan);
        let paths: Vec<PathBuf> = std::mem::take(&mut self.paths).into_iter().collect();
        (rescan || !paths.is_empty()).then_some(Due { paths, rescan })
    }
}

// ---------------------------------------------------------------------------------------------
// Worker thread.
// ---------------------------------------------------------------------------------------------

enum Msg {
    /// Theme files that were created, changed, renamed or removed.
    Paths(Vec<PathBuf>),
    /// The OS dropped events, or reported an error: read the folder again.
    Rescan,
    /// The watched folder was deleted. Windows ends the watch then.
    DirGone,
    Stop,
}

/// What to deliver for one flush. Reads and parses the files.
struct Flush {
    change: Option<UserFilesChange>,
    /// Files that are still locked: try again soon.
    busy: Vec<PathBuf>,
}

/// `known`: the lowercase stems that count towards the file cap. It starts as the stems of the files the store
/// read at its scan (at most [`files::MAX_FILES`]), so a folder with 70 files does not let a file that the scan
/// left out in later. It is a soft cap: a file that is removed makes room for a new one.
fn flush(dir: &Path, due: Due, known: &mut HashSet<String>) -> Flush {
    if due.rescan {
        let files: Vec<UserFile> = files::scan(dir).into_iter().map(UserFile::prepare).collect();
        *known = files.iter().map(|f| f.stem.to_lowercase()).collect();
        return Flush { change: Some(UserFilesChange::Replace(files)), busy: Vec::new() };
    }

    // One outcome per stem (Windows file names are case-insensitive; an editor's save fires several events).
    let mut outcome: BTreeMap<String, Result<UserFile, ()>> = BTreeMap::new();
    let mut busy = Vec::new();
    for path in due.paths {
        if !files::is_theme_path(&path) {
            continue;
        }
        let Some(stem) = files::stem_of(&path) else { continue };
        let lower = stem.to_lowercase();
        match files::load_file(&path) {
            Ok(file) => {
                if !known.contains(&lower) && known.len() >= files::MAX_FILES {
                    eprintln!("nuk: the theme folder already has {} theme files; ignoring `{stem}.json`", files::MAX_FILES);
                    continue;
                }
                known.insert(lower.clone());
                outcome.insert(lower, Ok(file.prepare()));
            }
            Err(files::Skip::Gone) => {
                known.remove(&lower);
                outcome.insert(lower, Err(()));
            }
            Err(files::Skip::Busy) => busy.push(path),
        }
    }
    let mut upserts = Vec::new();
    let mut removed = Vec::new();
    for (stem, o) in outcome {
        match o {
            Ok(f) => upserts.push(f),
            Err(()) => removed.push(stem),
        }
    }
    let change = (!upserts.is_empty() || !removed.is_empty()).then_some(UserFilesChange::Delta { upserts, removed });
    Flush { change, busy }
}

fn worker(dir: PathBuf, rx: mpsc::Receiver<Msg>, mut known: HashSet<String>, sink: Sink) {
    let mut debounce = Debounce::new(QUIET, MAX_WAIT);
    let mut attempts: HashMap<PathBuf, u8> = HashMap::new();
    loop {
        let msg = match debounce.deadline() {
            Some(d) => rx.recv_timeout(d.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
        };
        let now = Instant::now();
        match msg {
            Ok(Msg::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Ok(Msg::Paths(paths)) => paths.into_iter().for_each(|p| debounce.push(now, p)),
            Ok(Msg::Rescan) => debounce.push_rescan(now),
            Ok(Msg::DirGone) => {
                // Deliver what is pending, then stop: Windows ended the watch with the folder.
                if let Some(change) = debounce.take().and_then(|due| flush(&dir, due, &mut known).change) {
                    sink(change);
                }
                eprintln!("nuk: the theme folder {} was deleted; watching stopped (reload() recreates it)", dir.display());
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if let Some(due) = debounce.take_due(Instant::now()) {
            let paths = due.paths.clone();
            let f = flush(&dir, due, &mut known);
            for p in paths.iter().filter(|p| !f.busy.contains(p)) {
                attempts.remove(p);
            }
            for p in f.busy {
                let n = attempts.entry(p.clone()).or_insert(0);
                *n += 1;
                if *n > BUSY_RETRIES {
                    attempts.remove(&p);
                    eprintln!("nuk: {} stays locked by another program; ignoring this change", p.display());
                } else {
                    debounce.push(Instant::now(), p);
                }
            }
            if let Some(change) = f.change {
                sink(change);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Starting.
// ---------------------------------------------------------------------------------------------

/// Watch `dir` (created if missing) and hand every batch to `sink` from the worker thread. `known`: the stems
/// the folder scan read (see [`flush`]).
pub(crate) fn start_with_sink(dir: &Path, known: HashSet<String>, sink: Sink) -> Result<WatchGuard, WatchError> {
    files::ensure_dir(dir).map_err(WatchError::Io)?;

    let (tx, rx) = mpsc::channel::<Msg>();
    let handler_tx = tx.clone();
    let watched = dir.to_path_buf();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| match res {
        Ok(ev) => {
            if matches!(ev.kind, EventKind::Access(_)) {
                return;
            }
            if ev.need_rescan() {
                let _ = handler_tx.send(Msg::Rescan);
            }
            if matches!(ev.kind, EventKind::Remove(_)) && ev.paths.iter().any(|p| p == &watched) {
                let _ = handler_tx.send(Msg::DirGone);
                return;
            }
            let paths: Vec<PathBuf> = ev.paths.into_iter().filter(|p| files::is_theme_path(p)).collect();
            if !paths.is_empty() {
                let _ = handler_tx.send(Msg::Paths(paths));
            }
        }
        Err(e) => {
            eprintln!("nuk: theme folder watcher error: {e}");
            let _ = handler_tx.send(if watched.exists() { Msg::Rescan } else { Msg::DirGone });
        }
    })
    .map_err(WatchError::Notify)?;
    watcher.watch(dir, RecursiveMode::NonRecursive).map_err(WatchError::Notify)?;

    let owned = dir.to_path_buf();
    let thread = std::thread::Builder::new()
        .name("nuk-theme-watch".into())
        .spawn(move || worker(owned, rx, known, sink))
        .map_err(WatchError::Io)?;
    Ok(WatchGuard { tx, stopped: Arc::new(AtomicBool::new(false)), thread: Some(thread), _watcher: watcher, key: None })
}

thread_local! {
    /// Stores that are being watched, by key. The store is `!Send`, so the delivery closure only carries the key.
    static REGISTRY: RefCell<HashMap<u64, Weak<RefCell<super::Inner>>>> = RefCell::new(HashMap::new());
}

static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

/// UI thread: apply a batch to the store registered under `key`.
fn deliver(key: u64, change: UserFilesChange) {
    let store = REGISTRY.with(|r| r.borrow().get(&key).and_then(ThemeStore::upgrade));
    if let Some(store) = store {
        store.apply_user_files(change);
    }
}

/// `ThemeStore::watch`: watch the store's user folder; batches reach the store on the UI thread.
pub(crate) fn start(store: &ThemeStore) -> Result<WatchGuard, WatchError> {
    let dir = store.user_dir().ok_or(WatchError::NoUserDir)?;
    let key = NEXT_KEY.fetch_add(1, Ordering::Relaxed);
    REGISTRY.with(|r| r.borrow_mut().insert(key, store.downgrade()));

    // The guard's flag is shared with the sink, so a batch that is already queued on the event loop is
    // dropped after the guard is gone.
    let stopped = Arc::new(AtomicBool::new(false));
    let flag = stopped.clone();
    let sink: Sink = Box::new(move |change| {
        if flag.load(Ordering::Relaxed) {
            return;
        }
        let flag = flag.clone();
        let queued = slint::invoke_from_event_loop(move || {
            if !flag.load(Ordering::Relaxed) {
                deliver(key, change);
            }
        });
        if let Err(e) = queued {
            eprintln!("nuk: theme change not delivered (is Platform::init() done?): {e}");
        }
    });

    match start_with_sink(&dir, store.file_stems(), sink) {
        Ok(mut guard) => {
            guard.stopped = stopped;
            guard.key = Some(key);
            Ok(guard)
        }
        Err(e) => {
            REGISTRY.with(|r| r.borrow_mut().remove(&key));
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests;
