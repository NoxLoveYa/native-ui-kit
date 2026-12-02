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
    /// The command is `"<current_exe>" <args…>`, each argument quoted when it has spaces. `value_name` must be
    /// 1 to 128 characters without a backslash.
    pub fn new(value_name: &str, args: &[&str]) -> io::Result<Autostart> {
        let exe = std::env::current_exe()?;
        Self::with_command(value_name, &command_line(&exe, args))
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

    /// Write or remove the Run value.
    pub fn set_enabled(&self, on: bool) -> io::Result<()> {
        if on {
            create(&self.run_key)?.set(&self.value_name, REG_SZ, &wide_bytes(&self.command))?;
            // Only when Windows already has the StartupApproved key; otherwise the Run value alone is enough.
            if let Some(key) = open(&self.approved_key, KEY_READ | KEY_WRITE)? {
                key.set(&self.value_name, REG_BINARY, &APPROVED_ENABLED)?;
            }
            Ok(())
        } else {
            match open(&self.run_key, KEY_READ | KEY_WRITE)? {
                Some(key) => key.delete(&self.value_name),
                None => Ok(()),
            }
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

fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_string();
    }
    format!("\"{}\"", arg.replace('"', "\\\""))
}

fn command_line(exe: &Path, args: &[&str]) -> String {
    let mut s = quote(&exe.to_string_lossy());
    // The executable path is always quoted, so `C:\Program Files\...` survives.
    if !s.starts_with('"') {
        s = format!("\"{s}\"");
    }
    for a in args {
        s.push(' ');
        s.push_str(&quote(a));
    }
    s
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
    use windows::Win32::System::Registry::RegDeleteTreeW;

    /// A private subtree of HKCU, deleted on drop (also when the test fails).
    struct TestKeys {
        root: String,
    }

    impl TestKeys {
        fn new(tag: &str) -> TestKeys {
            TestKeys { root: format!(r"Software\nuk-tests\autostart-{tag}-{}", std::process::id()) }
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
            let name = wide(&self.root);
            // SAFETY: `name` is NUL-terminated and outlives the call.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(name.as_ptr())) };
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

        a.set_enabled(false).unwrap();
        assert!(!a.is_enabled().unwrap());
        assert!(!a.is_stale().unwrap());
        a.set_enabled(false).unwrap(); // already gone: not an error
        assert!(open(&keys.run(), KEY_READ).unwrap().is_some_and(|k| k.get("nuk test").unwrap().is_none()));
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
        assert_eq!(command_line(exe, &[]), r#""C:\Program Files\nuk\app.exe""#);
        assert_eq!(command_line(Path::new(r"C:\app.exe"), &["--tray", "a b", ""]), r#""C:\app.exe" --tray "a b" """#);
        assert_eq!(command_line(Path::new(r"C:\app.exe"), &[r#"say "hi""#]), r#""C:\app.exe" "say \"hi\"""#);
    }
}
