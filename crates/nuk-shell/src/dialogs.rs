//! File and message dialogs that are modal to a Slint window (feature `dialogs`), on `rfd` 0.18.
//!
//! The async API is used, not the blocking one, so no nested modal loop runs inside a Slint callback. Call these
//! inside `slint::spawn_local(async move { … })`. Each function builds the dialog **synchronously** (the parent's
//! window handle is taken now, on the calling thread) and returns a `'static` future, so the window need not be
//! borrowed across the `await`.
//!
//! ```ignore
//! let w = ui.as_weak();
//! slint::spawn_local(async move {
//!     let Some(ui) = w.upgrade() else { return };
//!     let fut = nuk_shell::dialogs::pick_file(ui.window(), FileOptions { title: Some("Open"), ..Default::default() });
//!     drop(ui);
//!     if let Some(path) = fut.await { /* ... */ }
//! }).unwrap();
//! ```

use rfd::{AsyncFileDialog, AsyncMessageDialog, MessageDialogResult};
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};

/// One entry of a dialog's file type list.
#[derive(Clone, Copy, Debug)]
pub struct FileFilter<'a> {
    /// Shown to the user, e.g. `"Images"`.
    pub name: &'a str,
    /// Extensions without the dot, e.g. `&["png", "jpg"]`.
    pub extensions: &'a [&'a str],
}

/// Options shared by the file dialogs.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileOptions<'a> {
    /// Dialog title.
    pub title: Option<&'a str>,
    /// Folder the dialog opens in.
    pub start_dir: Option<&'a Path>,
    /// Pre-filled file name (save dialogs).
    pub file_name: Option<&'a str>,
    /// File type list.
    pub filters: &'a [FileFilter<'a>],
}

/// Kind of a message dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
    /// Information.
    Info,
    /// Warning.
    Warning,
    /// Error.
    Error,
}

/// Buttons of a message dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageButtons {
    /// OK only.
    Ok,
    /// OK and Cancel.
    OkCancel,
    /// Yes and No.
    YesNo,
}

fn file_dialog(parent: &slint::Window, o: &FileOptions<'_>) -> AsyncFileDialog {
    let mut d = AsyncFileDialog::new().set_parent(&parent.window_handle());
    if let Some(t) = o.title {
        d = d.set_title(t);
    }
    if let Some(p) = o.start_dir {
        d = d.set_directory(p);
    }
    if let Some(n) = o.file_name {
        d = d.set_file_name(n);
    }
    for f in o.filters {
        d = d.add_filter(f.name, f.extensions);
    }
    d
}

/// Pick one file. `None` when the user cancels.
pub fn pick_file(parent: &slint::Window, o: FileOptions<'_>) -> impl Future<Output = Option<PathBuf>> + 'static {
    let d = file_dialog(parent, &o);
    async move { d.pick_file().await.map(|h| h.path().to_path_buf()) }
}

/// Pick several files. Empty when the user cancels.
pub fn pick_files(parent: &slint::Window, o: FileOptions<'_>) -> impl Future<Output = Vec<PathBuf>> + 'static {
    let d = file_dialog(parent, &o);
    async move { d.pick_files().await.unwrap_or_default().into_iter().map(|h| h.path().to_path_buf()).collect() }
}

/// Pick a folder. `None` when the user cancels.
pub fn pick_folder(parent: &slint::Window, title: Option<&str>, start_dir: Option<&Path>) -> impl Future<Output = Option<PathBuf>> + 'static {
    let d = file_dialog(parent, &FileOptions { title, start_dir, ..FileOptions::default() });
    async move { d.pick_folder().await.map(|h| h.path().to_path_buf()) }
}

/// Choose where to save a file. `None` when the user cancels.
pub fn save_file(parent: &slint::Window, o: FileOptions<'_>) -> impl Future<Output = Option<PathBuf>> + 'static {
    let d = file_dialog(parent, &o);
    async move { d.save_file().await.map(|h| h.path().to_path_buf()) }
}

/// A native message box, `true` for OK or Yes. Meant for fatal paths before the UI exists; in-app dialogs are
/// the kit's `Dialog` (Phase 3). `parent` is optional for that reason.
pub fn message(
    parent: Option<&slint::Window>,
    kind: MessageKind,
    title: &str,
    text: &str,
    buttons: MessageButtons,
) -> impl Future<Output = bool> + 'static {
    let level = match kind {
        MessageKind::Info => rfd::MessageLevel::Info,
        MessageKind::Warning => rfd::MessageLevel::Warning,
        MessageKind::Error => rfd::MessageLevel::Error,
    };
    let buttons = match buttons {
        MessageButtons::Ok => rfd::MessageButtons::Ok,
        MessageButtons::OkCancel => rfd::MessageButtons::OkCancel,
        MessageButtons::YesNo => rfd::MessageButtons::YesNo,
    };
    let mut d = AsyncMessageDialog::new().set_level(level).set_title(title).set_description(text).set_buttons(buttons);
    if let Some(p) = parent {
        d = d.set_parent(&p.window_handle());
    }
    async move { matches!(d.show().await, MessageDialogResult::Ok | MessageDialogResult::Yes) }
}

/// Open Explorer with `path` selected (`explorer.exe /select,"<path>"`). The path is passed as one argument and
/// never goes through a shell.
///
/// The path must be absolute (a drive or UNC prefix) and must not hold a `"`: Explorer parses its own command
/// line, and a quote inside the path would end the token and let the rest act as further switches. Anything else
/// is an [`io::ErrorKind::InvalidInput`] error and Explorer is not started.
pub fn reveal_in_explorer(path: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    let arg = explorer_select_arg(path)?;
    // `/select,<path>` must reach explorer.exe as one command-line token with the path quoted by us: std's
    // quoting of an argument with spaces would put the quotes in the wrong place. `raw_arg` hands the exact text over.
    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.raw_arg(arg);
    cmd.spawn().map(|_| ())
}

/// The argument `/select,"<path>"`, built without losing a character of a path that is not valid Unicode.
fn explorer_select_arg(path: &Path) -> io::Result<std::ffi::OsString> {
    use std::os::windows::ffi::OsStrExt;
    let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidInput, format!("reveal_in_explorer: {why}"));
    if !path.is_absolute() {
        return Err(bad("the path is not absolute"));
    }
    if path.as_os_str().encode_wide().any(|u| u == u16::from(b'"')) {
        return Err(bad("the path holds a quote"));
    }
    let mut arg = std::ffi::OsString::from("/select,\"");
    arg.push(path);
    arg.push("\"");
    Ok(arg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explorer_argument_is_one_quoted_token() {
        let arg = explorer_select_arg(Path::new(r"C:\My Files\a,b.txt")).unwrap();
        assert_eq!(arg, std::ffi::OsString::from(r#"/select,"C:\My Files\a,b.txt""#));
        assert!(explorer_select_arg(Path::new(r"\\server\share\x.txt")).is_ok());
    }

    /// L7: relative paths and paths that hold a quote never reach Explorer.
    #[test]
    fn explorer_refuses_relative_and_quoted_paths() {
        for bad in [
            r"relative\x.txt",
            "x.txt",
            r"\no-drive\x.txt",
            r"C:drive-relative.txt",
            r#"C:\a" /root,"C:\Windows"#,
            r#"C:\a"b"#,
            "C:",
            "\"",
            "",
        ] {
            let e = explorer_select_arg(Path::new(bad)).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::InvalidInput, "{bad:?}");
            assert_eq!(reveal_in_explorer(Path::new(bad)).unwrap_err().kind(), io::ErrorKind::InvalidInput, "{bad:?}");
        }
    }
}
