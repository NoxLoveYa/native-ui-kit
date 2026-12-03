//! Start with Windows (feature `autostart`): the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value.
//!
//! The same semantics as `auto-launch` 0.6, which `tauri-plugin-autostart` uses:
//!
//! - enabling writes the Run value, and sets the `Explorer\StartupApproved\Run` value to the 12-byte "enabled"
//!   pattern when that key exists;
//! - "enabled" means the Run value exists **and** the StartupApproved value is absent, or its last 8 bytes are
//!   zero (Task Manager's Startup apps page writes there when the user turns an entry off).
//!
//! Current user only, never `HKLM` (no admin rights). **Migration from Better-Mic:** pass the value name the Tauri
//! plugin used (its product name, "Better Mic" [unverified]) so the user's existing setting carries over.
//!
//! **`HKLM` caveat of the Tauri plugin.** `auto-launch` (inside `tauri-plugin-autostart`) may have written its
//! value under `HKEY_LOCAL_MACHINE\...\Run` when Better-Mic ran elevated. This module reads and writes `HKCU`
//! only, so such a value is invisible to [`Autostart::is_enabled`] and stays in place when the user turns the
//! setting off here: the app would start with Windows although the kit says it is off. An installer that
//! elevates can remove that `HKLM` value; the kit never does (it has no admin rights by design).
//!
//! The command is `"<exe>" <args>`, the arguments quoted by the `CommandLineToArgvW` rules (backslashes before a
//! quote are doubled, so a trailing backslash cannot swallow the closing quote). An executable path that is not
//! valid Unicode, or that holds a `"`, is an error: the Run value is text and could not hold it.

use std::io;
use std::path::Path;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_BINARY, REG_OPEN_CREATE_OPTIONS, REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RegCloseKey,
    RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::PCWSTR;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// What the Windows startup manager stores for "enabled" (the same bytes as `auto-launch`).
const APPROVED_ENABLED: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// One autostart entry of the current user.
#[derive(Clone, Debug)]
pub struct Autostart {
    value_name: String,
    command: String,
    run_key: String,
    approved_key: String,
}

impl Autostart {
    /// An entry named `value_name` that starts the current executable with `args`.
    ///
    /// The command is `"<current_exe>" <args…>`, each argument quoted when it needs it. `value_name` must be
    /// 1 to 128 characters without a backslash. Fails when the executable path is not valid Unicode.
    pub fn new(value_name: &str, args: &[&str]) -> io::Result<Autostart> {
        let exe = std::env::current_exe()?;
        Self::with_command(value_name, &command_line(&exe, args)?)
    }

    fn with_command(value_name: &str, command: &str) -> io::Result<Autostart> {
        Self::with_keys(value_name, command, RUN_KEY, APPROVED_KEY)
    }

    /// The real constructor; tests point it at keys under `HKCU\Software\nuk-tests`.
    pub(crate) fn with_keys(value_name: &str, command: &str, run_key: &str, approved_key: &str) -> io::Result<Autostart> {
        if value_name.is_empty() || value_name.chars().count() > 128 || value_name.contains('\\') {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "autostart value name: 1 to 128 characters, no backslash"));
        }
        if command.contains('\0') {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "autostart command contains a NUL"));
        }
        Ok(Autostart { value_name: value_name.into(), command: command.into(), run_key: run_key.into(), approved_key: approved_key.into() })
    }

    /// Run value present, and not turned off in Task Manager.
    pub fn is_enabled(&self) -> io::Result<bool> {
        if self.run_value()?.is_none() {
            return Ok(false);
        }
        let approved = match open(&self.approved_key, KEY_READ)? {
            Some(key) => key.get(&self.value_name)?,
            None => None,
        };
        // Absent = enabled. A value shorter than 8 bytes is not a valid pattern, and counts as enabled
        // (`auto-launch` does the same).
        Ok(approved.is_none_or(|(_, bytes)| bytes.len() < 8 || bytes[bytes.len() - 8..].iter().all(|b| *b == 0)))
    }

    /// Write or remove the Run value. Turning it off also removes the StartupApproved value, so no state of the
    /// entry is left behind.
    pub fn set_enabled(&self, on: bool) -> io::Result<()> {
        if on {
            create(&self.run_key)?.set(&self.value_name, REG_SZ, &wide_bytes(&self.command))?;
            // Only when Windows already has the StartupApproved key; otherwise the Run value alone is enough.
            if let Some(key) = open(&self.approved_key, KEY_READ | KEY_WRITE)? {
                key.set(&self.value_name, REG_BINARY, &APPROVED_ENABLED)?;
            }
            Ok(())
        } else {
            // Both values go even when the first deletion fails; the first error is the one reported.
            let run = match open(&self.run_key, KEY_READ | KEY_WRITE) {
                Ok(Some(key)) => key.delete(&self.value_name),
                Ok(None) => Ok(()),
                Err(e) => Err(e),
            };
            let approved = match open(&self.approved_key, KEY_READ | KEY_WRITE) {
                Ok(Some(key)) => key.delete(&self.value_name),
                Ok(None) => Ok(()),
                Err(e) => Err(e),
            };
            run.and(approved)
        }
    }

    /// The Run value exists but holds another command (the executable moved): call `set_enabled(true)` again.
    pub fn is_stale(&self) -> io::Result<bool> {
        Ok(self.run_value()?.is_some_and(|current| current != self.command))
    }

    fn run_value(&self) -> io::Result<Option<String>> {
        let Some(key) = open(&self.run_key, KEY_READ)? else { return Ok(None) };
        Ok(key.get(&self.value_name)?.map(|(_, bytes)| from_wide_bytes(&bytes)))
    }
}

/// One argument for a command line that `CommandLineToArgvW` (and the MSVC runtime) reads back unchanged: quoted
/// when it is empty or holds white space or a quote; a run of backslashes is doubled before a quote and before the
/// closing quote, and left alone elsewhere.
fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\x0b', '"']) {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            c => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

fn command_line(exe: &Path, args: &[&str]) -> io::Result<String> {
    let exe = exe.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "autostart: the executable path is not valid Unicode"))?;
    // A path cannot hold `"` on Windows; refuse rather than build a command that reads differently.
    if exe.contains('"') {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "autostart: the executable path holds a quote"));
    }
    // The executable path is always quoted, so `C:\Program Files\...` survives. It is the first token, which
    // `CommandLineToArgvW` reads without backslash escapes, so the path goes in as it is.
    let mut s = format!("\"{exe}\"");
    for a in args {
        s.push(' ');
        s.push_str(&quote(a));
    }
    Ok(s)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_bytes(s: &str) -> Vec<u8> {
    wide(s).into_iter().flat_map(u16::to_le_bytes).collect()
}

fn from_wide_bytes(b: &[u8]) -> String {
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|u| *u != 0).collect();
    String::from_utf16_lossy(&units)
}

fn check(e: WIN32_ERROR) -> io::Result<()> {
    if e == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(e.0 as i32)) }
}

/// An open registry key (closed on drop).
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a key this struct opened and closes exactly once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Open a subkey of `HKCU`; `Ok(None)` when it does not exist.
fn open(subkey: &str, access: REG_SAM_FLAGS) -> io::Result<Option<Key>> {
    let name = wide(subkey);
    let mut hkey = HKEY::default();
    // SAFETY: `name` is NUL-terminated and outlives the call; `hkey` receives the handle.
    let err = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(name.as_ptr()), None, access, &mut hkey) };
    if err == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    check(err)?;
    Ok(Some(Key(hkey)))
}

/// Open or create a subkey of `HKCU`.
fn create(subkey: &str) -> io::Result<Key> {
    let name = wide(subkey);
    let mut hkey = HKEY::default();
    // SAFETY: `name` is NUL-terminated and outlives the call; `hkey` receives the handle.
    let err = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(name.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPEN_CREATE_OPTIONS(0),
            KEY_READ | KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    check(err)?;
    Ok(Key(hkey))
}

impl Key {
    fn get(&self, name: &str) -> io::Result<Option<(REG_VALUE_TYPE, Vec<u8>)>> {
        let name = wide(name);
        let mut ty = REG_VALUE_TYPE(0);
        let mut size = 0u32;
        // SAFETY: `name` is NUL-terminated; a null data pointer asks for the size only.
        let err = unsafe { RegQueryValueExW(self.0, PCWSTR(name.as_ptr()), None, Some(&mut ty), None, Some(&mut size)) };
        if err == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(err)?;
        let mut buf = vec![0u8; size as usize];
        // SAFETY: `buf` has `size` bytes, which the call reads as the capacity and updates to the bytes written.
        let err = unsafe { RegQueryValueExW(self.0, PCWSTR(name.as_ptr()), None, Some(&mut ty), Some(buf.as_mut_ptr()), Some(&mut size)) };
        if err == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(err)?;
        buf.truncate(size as usize);
        Ok(Some((ty, buf)))
    }

    fn set(&self, name: &str, ty: REG_VALUE_TYPE, data: &[u8]) -> io::Result<()> {
        let name = wide(name);
        // SAFETY: `name` is NUL-terminated; `data` is a valid slice for the duration of the call.
        check(unsafe { RegSetValueExW(self.0, PCWSTR(name.as_ptr()), None, ty, Some(data)) })
    }

    /// Delete a value; a value that is not there is fine.
    fn delete(&self, name: &str) -> io::Result<()> {
        let name = wide(name);
        // SAFETY: `name` is NUL-terminated.
        let err = unsafe { RegDeleteValueW(self.0, PCWSTR(name.as_ptr())) };
        if err == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(err) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};
    use windows::Win32::System::Registry::{RegDeleteKeyW, RegDeleteTreeW};

    const TESTS_PARENT: &str = r"Software\nuk-tests";

    /// One `TestKeys` at a time, so a test that deletes the shared parent never races another that creates under it.
    static KEYS_LOCK: Mutex<()> = Mutex::new(());

    /// A private subtree of HKCU, deleted on drop (also when the test fails), and its parent key with it when that
    /// is empty then.
    struct TestKeys {
        root: String,
        _lock: MutexGuard<'static, ()>,
    }

    impl TestKeys {
        fn new(tag: &str) -> TestKeys {
            TestKeys {
                root: format!(r"{TESTS_PARENT}\autostart-{tag}-{}", std::process::id()),
                _lock: KEYS_LOCK.lock().unwrap_or_else(|e| e.into_inner()),
            }
        }
        fn cleanup(&self) {
            let name = wide(&self.root);
            // SAFETY: `name` is NUL-terminated and outlives the call.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(name.as_ptr())) };
            let parent = wide(TESTS_PARENT);
            // SAFETY: `parent` is NUL-terminated and outlives the call. `RegDeleteKeyW` refuses a key that still
            // has subkeys, so only an empty parent goes.
            let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(parent.as_ptr())) };
        }
        fn run(&self) -> String {
            format!(r"{}\Run", self.root)
        }
        fn approved(&self) -> String {
            format!(r"{}\Approved", self.root)
        }
    }

    impl Drop for TestKeys {
        fn drop(&mut self) {
            self.cleanup();
        }
    }

    #[test]
    fn run_key_roundtrip() {
        let keys = TestKeys::new("roundtrip");
        let a = Autostart::with_keys("nuk test", r#""C:\Program Files\nuk\app.exe" --tray"#, &keys.run(), &keys.approved()).unwrap();

        assert!(!a.is_enabled().unwrap(), "nothing written yet");
        assert!(!a.is_stale().unwrap());

        // No StartupApproved key: the Run value alone enables it.
        a.set_enabled(true).unwrap();
        assert!(a.is_enabled().unwrap());
        assert!(!a.is_stale().unwrap());
        assert!(open(&keys.approved(), KEY_READ).unwrap().is_none(), "set_enabled must not create the StartupApproved key");

        // With the key present, enabling writes the 12-byte pattern.
        let approved = create(&keys.approved()).unwrap();
        a.set_enabled(true).unwrap();
        assert_eq!(approved.get("nuk test").unwrap().unwrap().1, APPROVED_ENABLED);
        assert!(a.is_enabled().unwrap());

        // Task Manager turned it off: the last 8 bytes are not zero.
        approved.set("nuk test", REG_BINARY, &[0x03, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert!(!a.is_enabled().unwrap());
        // A value too short to be a pattern counts as enabled.
        approved.set("nuk test", REG_BINARY, &[0x03, 0, 0]).unwrap();
        assert!(a.is_enabled().unwrap());
        // Enabling again resets it.
        approved.set("nuk test", REG_BINARY, &[0x03, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        a.set_enabled(true).unwrap();
        assert!(a.is_enabled().unwrap());

        // The Run value points to another command: stale.
        let moved = Autostart::with_keys("nuk test", r#""D:\moved\app.exe""#, &keys.run(), &keys.approved()).unwrap();
        assert!(moved.is_stale().unwrap());
        assert!(moved.is_enabled().unwrap());

        // L6: turning it off removes the Run value and the StartupApproved value (a Task Manager "off" included).
        approved.set("nuk test", REG_BINARY, &[0x03, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        a.set_enabled(false).unwrap();
        assert!(!a.is_enabled().unwrap());
        assert!(!a.is_stale().unwrap());
        assert!(approved.get("nuk test").unwrap().is_none(), "the StartupApproved value is gone");
        a.set_enabled(false).unwrap(); // already gone: not an error
        assert!(open(&keys.run(), KEY_READ).unwrap().is_some_and(|k| k.get("nuk test").unwrap().is_none()));
        // A value of another name in StartupApproved is not touched.
        approved.set("other", REG_BINARY, &APPROVED_ENABLED).unwrap();
        a.set_enabled(false).unwrap();
        assert!(approved.get("other").unwrap().is_some());
    }

    /// D4: no `HKCU\Software\nuk-tests` is left behind once the last test key is gone.
    #[test]
    fn test_keys_remove_their_empty_parent() {
        let keys = TestKeys::new("parent");
        drop(create(&keys.run()).unwrap());
        assert!(open(TESTS_PARENT, KEY_READ).unwrap().is_some());
        // Still holding the lock: no other test makes a sibling key meanwhile.
        keys.cleanup();
        assert!(open(TESTS_PARENT, KEY_READ).unwrap().is_none(), "an empty parent key was left behind");
    }

    #[test]
    fn value_name_and_command_are_validated() {
        assert!(Autostart::with_command("", "x").is_err());
        assert!(Autostart::with_command("a\\b", "x").is_err());
        assert!(Autostart::with_command(&"n".repeat(129), "x").is_err());
        assert!(Autostart::with_command(&"n".repeat(128), "x").is_ok());
        assert!(Autostart::with_command("ok", "a\0b").is_err());
    }

    #[test]
    fn command_line_quotes() {
        let exe = Path::new(r"C:\Program Files\nuk\app.exe");
        assert_eq!(command_line(exe, &[]).unwrap(), r#""C:\Program Files\nuk\app.exe""#);
        assert_eq!(command_line(Path::new(r"C:\app.exe"), &["--tray", "a b", ""]).unwrap(), r#""C:\app.exe" --tray "a b" """#);
        assert_eq!(command_line(Path::new(r"C:\app.exe"), &[r#"say "hi""#]).unwrap(), r#""C:\app.exe" "say \"hi\"""#);
        // Backslashes: doubled before a quote and before the closing quote, otherwise left alone.
        assert_eq!(quote(r"C:\dir\"), r"C:\dir\", "no space or quote: as it is");
        assert_eq!(quote(r"C:\my dir\"), r#""C:\my dir\\""#);
        assert_eq!(quote(r#"a\"b"#), r#""a\\\"b""#);
        assert_eq!(quote(r"a\b c"), r#""a\b c""#);
    }

    /// L4: what `command_line` writes is read back argument for argument by `CommandLineToArgvW`.
    #[test]
    fn command_line_roundtrips_through_command_line_to_argv() {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        use windows::Win32::UI::Shell::CommandLineToArgvW;

        let args = [
            "plain",
            "",
            "a b",
            "tab\there",
            r"C:\dir\",
            r"C:\my dir\",
            r"C:\my dir\\",
            r#"say "hi""#,
            r#"back\"quote"#,
            r#"two\\"quotes"#,
            r#"ends with quote""#,
            r#""leading"#,
            r#"\\server\share\ x"#,
            "ünï çödé",
            "--theme=user:ocean",
        ];
        for exe in [r"C:\Program Files\nuk\app.exe", r"C:\app.exe", r"D:\päth with ünï\x.exe"] {
            let line = command_line(Path::new(exe), &args).unwrap();
            let wide_line = wide(&line);
            let mut count = 0i32;
            // SAFETY: `wide_line` is NUL-terminated; the result is read below and freed with `LocalFree`.
            let argv = unsafe { CommandLineToArgvW(PCWSTR(wide_line.as_ptr()), &mut count) };
            assert!(!argv.is_null());
            // SAFETY: `argv` holds `count` valid NUL-terminated wide strings.
            let parsed: Vec<String> = (0..count as usize).map(|i| unsafe { argv.add(i).read().to_string() }.unwrap()).collect();
            // SAFETY: `argv` came from `CommandLineToArgvW`, which says to free it with `LocalFree`.
            unsafe { LocalFree(Some(HLOCAL(argv.cast()))) };
            let mut expected = vec![exe.to_string()];
            expected.extend(args.iter().map(|a| a.to_string()));
            assert_eq!(parsed, expected, "line: {line}");
        }
    }

    /// L4: a path that is not valid Unicode (or holds a quote) is refused, not turned into something else.
    #[test]
    fn command_line_refuses_bad_executable_paths() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        use std::path::PathBuf;
        let odd = PathBuf::from(OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xD800, 0x2e, 0x65, 0x78, 0x65]));
        assert_eq!(command_line(&odd, &[]).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert!(command_line(Path::new("C:\\a\"b.exe"), &[]).is_err());
    }
}
