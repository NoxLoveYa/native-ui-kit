//! One instance per Windows user session, told apart by an app id.
//!
//! The id names kernel objects (`Local\<id>` is the lock), so it is non-empty, has no backslash and does not end in
//! `.launched`, the name of the launch signal. A build that should run beside the installed one takes another id.

use std::io;

/// What [`acquire`] found.
pub enum Instance {
    /// No other instance: keep the guard for as long as the app runs.
    First(InstanceGuard),
    /// Another instance runs: this process should exit.
    AlreadyRunning,
}

/// Holds the instance lock, and the launch callback, until dropped.
///
/// An app drops it as the first step of quitting: a launch while it still shuts down then starts anew, instead of
/// signalling an instance that will show nothing and exiting.
pub struct InstanceGuard {
    // First, so the callback is gone before the lock is free.
    #[cfg(windows)]
    _listener: Option<imp::Listener>,
    #[cfg(windows)]
    _lock: std::os::windows::io::OwnedHandle,
}

/// Takes the lock only, for an app that has its own way to reach the running instance. Such an app calls
/// [`allow_any_foreground`](crate::window::allow_any_foreground) before it asks for a window.
pub fn acquire(app_id: &str) -> io::Result<Instance> {
    #[cfg(windows)]
    return imp::acquire(app_id);
    #[cfg(not(windows))]
    {
        let _ = app_id;
        crate::unsupported()
    }
}

/// Takes the lock and listens for later launches. In the first instance `on_launch` runs, on a thread of this crate,
/// each time the app is launched again (launches that arrive while it runs may count as one); a panic in it is logged
/// and the next launch calls it again. A later instance tells the first one, lets it take the foreground, and gets
/// [`Instance::AlreadyRunning`].
///
/// An instance that runs as administrator is found but can not be told about a launch by one that does not.
pub fn acquire_with_signal(
    app_id: &str,
    on_launch: impl FnMut() + Send + 'static,
) -> io::Result<Instance> {
    #[cfg(windows)]
    return imp::acquire_with_signal(app_id, on_launch);
    #[cfg(not(windows))]
    {
        let _ = (app_id, on_launch);
        crate::unsupported()
    }
}

#[cfg(windows)]
mod imp {
    use std::{
        io,
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        panic::{self, AssertUnwindSafe},
        ptr,
        thread::{self, JoinHandle},
    };

    use windows_sys::Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
        },
        System::Threading::{
            CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForMultipleObjects,
        },
    };

    use super::{Instance, InstanceGuard};

    /// The thread that runs the launch callback; dropping it ends the thread.
    pub struct Listener {
        stop: OwnedHandle,
        thread: Option<JoinHandle<()>>,
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            set(&self.stop);
            // A callback that drops the guard must not wait for its own thread.
            if let Some(thread) = self.thread.take()
                && thread.thread().id() != thread::current().id()
                && thread.join().is_err()
            {
                log::warn!("the launch listener panicked");
            }
        }
    }

    fn object_name(app_id: &str, suffix: &str) -> io::Result<Vec<u16>> {
        // `x.launched` as an id would take the signal of `x` for its lock.
        if app_id.is_empty() || app_id.contains(['\\', '\0']) || app_id.ends_with(".launched") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "an app id is not empty, has no backslash and does not end in .launched",
            ));
        }
        Ok(format!("Local\\{app_id}{suffix}")
            .encode_utf16()
            .chain([0])
            .collect())
    }

    /// Takes over a handle a `Create*W` call just returned.
    fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a new handle that nothing else closes.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    /// An auto-reset event, not signalled; `name` is null or NUL-terminated.
    fn event(name: *const u16) -> io::Result<OwnedHandle> {
        // SAFETY: `name` is as documented; null security attributes mean the default.
        owned(unsafe { CreateEventW(ptr::null(), 0, 0, name) })
    }

    fn set(event: &OwnedHandle) {
        // SAFETY: the handle is open for as long as `event` is borrowed.
        if unsafe { SetEvent(event.as_raw_handle()) } == 0 {
            log::warn!("cannot set an event: {}", io::Error::last_os_error());
        }
    }

    /// The lock, or `None` when another process has it.
    fn lock(app_id: &str) -> io::Result<Option<OwnedHandle>> {
        let name = object_name(app_id, "")?;
        // SAFETY: `name` is NUL-terminated; null security attributes mean the default.
        let handle = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
        // SAFETY: reads the calling thread's last error, set by CreateMutexW just above.
        let error = unsafe { GetLastError() };
        match owned(handle) {
            Ok(handle) => Ok((error != ERROR_ALREADY_EXISTS).then_some(handle)),
            // It exists, made by an instance that runs as administrator.
            Err(_) if error == ERROR_ACCESS_DENIED => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn acquire(app_id: &str) -> io::Result<Instance> {
        Ok(match lock(app_id)? {
            Some(lock) => Instance::First(InstanceGuard {
                _listener: None,
                _lock: lock,
            }),
            None => Instance::AlreadyRunning,
        })
    }

    pub fn acquire_with_signal(
        app_id: &str,
        mut on_launch: impl FnMut() + Send + 'static,
    ) -> io::Result<Instance> {
        let name = object_name(app_id, ".launched")?;
        // The event before the lock: whoever finds the lock taken then holds the same event as the first instance,
        // and a signal sent before that one waits stays set.
        let launched = event(name.as_ptr());
        let Some(lock) = lock(app_id)? else {
            match launched {
                Ok(launched) => {
                    crate::window::allow_any_foreground();
                    set(&launched);
                }
                Err(e) => log::warn!("cannot tell the running instance: {e}"),
            }
            return Ok(Instance::AlreadyRunning);
        };
        let launched = launched?;
        let stop = event(ptr::null())?;
        let stopped = stop.try_clone()?;
        let thread = thread::Builder::new()
            .name("nuk-desktop-instance".into())
            .spawn(move || {
                let handles = [stopped.as_raw_handle(), launched.as_raw_handle()];
                // Anything but the second handle (stop, or a failed wait) ends the thread.
                // SAFETY: both handles are owned by this closure and outlive the loop.
                while unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) }
                    == WAIT_OBJECT_0 + 1
                {
                    // The listener outlives a callback that panics. What it captured is its own concern.
                    if panic::catch_unwind(AssertUnwindSafe(&mut on_launch)).is_err() {
                        log::warn!("the launch callback panicked");
                    }
                }
            })?;
        Ok(Instance::First(InstanceGuard {
            _listener: Some(Listener {
                stop,
                thread: Some(thread),
            }),
            _lock: lock,
        }))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::{process::Command, sync::mpsc, time::Duration};

    use super::*;

    /// Set for the copy of this test binary that plays the second launch.
    const SECOND: &str = "NUK_DESKTOP_TEST_SECOND";

    fn id(test: &str) -> String {
        format!("nuk-desktop-test-{test}-{}", std::process::id())
    }

    #[test]
    fn the_lock_is_taken_until_the_guard_drops() {
        let id = id("lock");
        let first = acquire(&id).unwrap();
        assert!(matches!(first, Instance::First(_)));
        assert!(matches!(acquire(&id).unwrap(), Instance::AlreadyRunning));
        assert!(matches!(
            acquire_with_signal(&id, || {}).unwrap(),
            Instance::AlreadyRunning
        ));
        drop(first);
        assert!(matches!(acquire(&id).unwrap(), Instance::First(_)));
    }

    #[test]
    fn a_second_process_is_told_to_exit_and_the_first_is_called() {
        if let Ok(id) = std::env::var(SECOND) {
            let second = acquire_with_signal(&id, || {}).unwrap();
            assert!(matches!(second, Instance::AlreadyRunning));
            return;
        }
        let id = id("launch");
        let (tx, rx) = mpsc::channel();
        // Panics each time: the next launch must still be heard.
        let first = acquire_with_signal(&id, move || {
            let _ = tx.send(());
            panic!("a launch callback that panics");
        })
        .unwrap();
        assert!(matches!(first, Instance::First(_)));

        for _ in 0..2 {
            let status = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "single_instance::tests::a_second_process_is_told_to_exit_and_the_first_is_called",
                ])
                .env(SECOND, &id)
                .status()
                .unwrap();
            assert!(status.success());
            rx.recv_timeout(Duration::from_secs(60))
                .expect("the first instance is called");
        }

        // The listening thread ends with the guard and drops the callback, so the channel closes.
        drop(first);
        assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }

    #[test]
    fn an_app_id_that_can_not_name_an_object_is_refused() {
        for bad in ["", r"a\b", "a\0b", "a.launched"] {
            let Err(error) = acquire(bad) else {
                panic!("{bad:?} was taken");
            };
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        }
    }
}
