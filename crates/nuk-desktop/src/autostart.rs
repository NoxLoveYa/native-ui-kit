//! Start with the user's session: the `Run` key of `HKEY_CURRENT_USER` (no admin rights).

use std::{io, path::Path};

/// One autostart entry: a name in the `Run` key and the command it runs.
pub struct Autostart {
    #[cfg(windows)]
    name: String,
    #[cfg(windows)]
    command: String,
}

#[cfg(windows)]
impl Autostart {
    /// The entry `name` that runs `exe` (normally `current_exe()`) with `args`. Writes nothing.
    pub fn new(name: &str, exe: &Path, args: &[&str]) -> io::Result<Self> {
        let invalid = |what| io::Error::new(io::ErrorKind::InvalidInput, what);
        let exe = exe
            .to_str()
            .ok_or_else(|| invalid("exe path is not UTF-8"))?;
        if name.is_empty() || exe.contains('"') {
            return Err(invalid("empty name, or a quote in the exe path"));
        }
        if [name, exe].iter().chain(args).any(|s| s.contains('\0')) {
            return Err(invalid("NUL in the name or the command"));
        }
        Ok(Self {
            name: name.to_owned(),
            command: imp::command_line(exe, args),
        })
    }

    /// Whether the entry exists and was not turned off in Task Manager.
    pub fn is_enabled(&self) -> io::Result<bool> {
        imp::is_enabled(&self.name)
    }

    /// Writes or removes the entry. Both forget what Task Manager said about it.
    pub fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        imp::remove(imp::APPROVED, &self.name)?;
        if enabled {
            imp::write(&self.name, &self.command)
        } else {
            imp::remove(imp::RUN, &self.name)
        }
    }

    /// When autostart is on, writes the entry again with this exe path, so a moved portable exe keeps starting.
    /// Returns whether autostart is on. An entry the user turned off in Task Manager stays off.
    pub fn refresh(&self) -> io::Result<bool> {
        let enabled = self.is_enabled()?;
        if enabled {
            self.set_enabled(true)?;
        }
        Ok(enabled)
    }
}

#[cfg(not(windows))]
impl Autostart {
    /// Unsupported on this system.
    pub fn new(_name: &str, _exe: &Path, _args: &[&str]) -> io::Result<Self> {
        crate::unsupported()
    }

    /// Unsupported on this system.
    pub fn is_enabled(&self) -> io::Result<bool> {
        crate::unsupported()
    }

    /// Unsupported on this system.
    pub fn set_enabled(&self, _enabled: bool) -> io::Result<()> {
        crate::unsupported()
    }

    /// Unsupported on this system.
    pub fn refresh(&self) -> io::Result<bool> {
        crate::unsupported()
    }
}

#[cfg(windows)]
mod imp {
    use std::{io, iter};

    use windows_registry::CURRENT_USER;

    pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Where Task Manager and Settings note that a `Run` entry is off.
    pub const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    /// The command line Windows splits back into `exe` and `args`.
    pub fn command_line(exe: &str, args: &[&str]) -> String {
        // The program name is always quoted and takes no escapes.
        let mut line = format!("\"{exe}\"");
        for arg in args {
            line.push(' ');
            if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
                line.push_str(arg);
                continue;
            }
            line.push('"');
            // Backslashes are literal, except before a quote, where each one is doubled.
            let mut slashes = 0;
            for c in arg.chars() {
                if c == '"' {
                    line.extend(iter::repeat_n('\\', slashes + 1));
                }
                slashes = if c == '\\' { slashes + 1 } else { 0 };
                line.push(c);
            }
            line.extend(iter::repeat_n('\\', slashes));
            line.push('"');
        }
        line
    }

    fn not_found(error: &io::Error) -> bool {
        // HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND), for a missing key or value.
        error.raw_os_error() == Some(0x8007_0002_u32 as i32)
    }

    pub fn is_enabled(name: &str) -> io::Result<bool> {
        let run = CURRENT_USER.open(RUN).and_then(|key| key.get_value(name));
        match run.map_err(io::Error::from) {
            Ok(_) => {}
            Err(e) if not_found(&e) => return Ok(false),
            Err(e) => return Err(e),
        }
        let approved = CURRENT_USER
            .open(APPROVED)
            .and_then(|key| key.get_value(name));
        match approved.map_err(io::Error::from) {
            // An odd first byte means off. The last 8 bytes are the time it was turned off, all zero while it is on.
            Ok(value) => Ok(value.first().is_none_or(|b| b & 1 == 0)
                && value.last_chunk::<8>().is_none_or(|time| *time == [0; 8])),
            Err(e) if not_found(&e) => Ok(true),
            Err(e) => Err(e),
        }
    }

    pub fn write(name: &str, command: &str) -> io::Result<()> {
        CURRENT_USER.create(RUN)?.set_string(name, command)?;
        Ok(())
    }

    /// Removes the value `name` of `key`; one that is not there is fine.
    pub fn remove(key: &str, name: &str) -> io::Result<()> {
        let removed = CURRENT_USER
            .options()
            .write()
            .open(key)
            .and_then(|key| key.remove_value(name));
        match removed.map_err(io::Error::from) {
            Err(e) if !not_found(&e) => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr, slice};

    use windows_registry::{CURRENT_USER, Type};
    use windows_sys::Win32::{Foundation::LocalFree, UI::Shell::CommandLineToArgvW};

    use super::*;

    /// Removes the test entry even when an assert fails.
    struct Cleanup(Autostart);

    impl Cleanup {
        fn new(test: &str, exe: &str) -> Self {
            let name = format!("nuk-desktop-test-{test}-{}", std::process::id());
            Self(Autostart::new(&name, Path::new(exe), &["--tray"]).unwrap())
        }
    }

    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = self.0.set_enabled(false);
        }
    }

    fn run_value(auto: &Autostart) -> Option<String> {
        CURRENT_USER
            .open(imp::RUN)
            .unwrap()
            .get_string(&auto.name)
            .ok()
    }

    #[test]
    fn enable_then_disable_round_trip() {
        let auto = Cleanup::new("round-trip", r"C:\nuk test\app.exe");
        assert!(!auto.0.is_enabled().unwrap());

        auto.0.set_enabled(true).unwrap();
        assert!(auto.0.is_enabled().unwrap());
        assert_eq!(
            run_value(&auto.0).as_deref(),
            Some(r#""C:\nuk test\app.exe" --tray"#)
        );

        auto.0.set_enabled(false).unwrap();
        assert!(!auto.0.is_enabled().unwrap());
        assert_eq!(run_value(&auto.0), None, "entry is gone");
        auto.0.set_enabled(false).unwrap();
    }

    #[test]
    fn refresh_rewrites_a_stale_path_and_leaves_off_alone() {
        let stale = Cleanup::new("refresh", r"C:\old-place\app.exe");
        assert!(!stale.0.refresh().unwrap(), "off stays off");
        assert_eq!(run_value(&stale.0), None, "no entry was written");

        stale.0.set_enabled(true).unwrap();
        let moved = Cleanup::new("refresh", r"C:\new-place\app.exe");
        assert!(moved.0.refresh().unwrap());
        let value = run_value(&moved.0).unwrap();
        assert!(value.contains("new-place"), "{value}");
    }

    #[test]
    fn an_entry_turned_off_in_task_manager_stays_off() {
        let old = Cleanup::new("task-manager", r"C:\old-place\app.exe");
        old.0.set_enabled(true).unwrap();
        // What Task Manager writes: 3, then the time of the change.
        let off = [3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
        CURRENT_USER
            .create(imp::APPROVED)
            .unwrap()
            .set_bytes(&old.0.name, Type::Bytes, &off)
            .unwrap();

        let moved = Cleanup::new("task-manager", r"C:\new-place\app.exe");
        assert!(!moved.0.is_enabled().unwrap());
        assert!(!moved.0.refresh().unwrap());
        assert!(run_value(&moved.0).unwrap().contains("old-place"));
        assert!(!moved.0.is_enabled().unwrap());

        moved.0.set_enabled(true).unwrap();
        assert!(moved.0.is_enabled().unwrap(), "turning it on again wins");

        // Off without a time.
        CURRENT_USER
            .create(imp::APPROVED)
            .unwrap()
            .set_bytes(
                &old.0.name,
                Type::Bytes,
                &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            )
            .unwrap();
        assert!(!moved.0.is_enabled().unwrap());
    }

    fn split(line: &str) -> Vec<OsString> {
        let wide: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let mut count = 0;
        // SAFETY: `wide` is NUL-terminated and `count` a valid out pointer.
        let argv = unsafe { CommandLineToArgvW(wide.as_ptr(), &mut count) };
        assert!(!argv.is_null());
        // SAFETY: `argv` holds `count` pointers to NUL-terminated strings.
        let args = unsafe { slice::from_raw_parts(argv, count as usize) }
            .iter()
            .map(|&arg| {
                // SAFETY: as above; the length stops at the NUL.
                let len = (0..).take_while(|&i| unsafe { *arg.add(i) } != 0).count();
                // SAFETY: `len` units before the NUL are readable.
                OsString::from_wide(unsafe { slice::from_raw_parts(arg, len) })
            })
            .collect();
        // SAFETY: CommandLineToArgvW allocated `argv`; it is freed once, after the copies.
        unsafe { LocalFree(argv.cast()) };
        assert_ne!(argv, ptr::null_mut());
        args
    }

    #[test]
    fn windows_splits_the_command_back_into_the_same_arguments() {
        let exe = r"C:\Program Files\App\app.exe";
        let args = [
            "--tray",
            "",
            "two words",
            r#"say "hi""#,
            r"C:\dir\",
            r"C:\my dir\",
            r#"a\"b"#,
        ];
        let split = split(&imp::command_line(exe, &args));
        assert_eq!(split[0], exe);
        assert_eq!(split[1..], args);
    }
}
