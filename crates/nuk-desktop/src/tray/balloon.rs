//! A notification, shown from a second, hidden notification icon of the control window: the tray shows no second
//! icon, and the shell tells that window about a click (`tray-icon` would swallow it).

use std::{mem, ptr};

use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::{
            NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_STATE, NIIF_INFO, NIM_ADD, NIM_DELETE, NIS_HIDDEN,
            NOTIFYICONDATAW, Shell_NotifyIconW,
        },
        WindowsAndMessaging::LoadIconW,
    },
};

use super::{IconImage, Notice};

/// `uID` of the hidden icon.
const ID: u32 = 1;

/// Copies `text` into a fixed UTF-16 field, cut to fit with a closing NUL.
fn fill(field: &mut [u16], text: &str) {
    let room = field.len() - 1;
    for (slot, unit) in field.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
    }
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    // SAFETY: NOTIFYICONDATAW is plain data; all-zero is a valid empty value.
    let mut data: NOTIFYICONDATAW = unsafe { mem::zeroed() };
    data.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = ID;
    data
}

/// Removes the hidden icon, and the notification with it.
pub fn remove(window: HWND) {
    let data = data(window);
    // SAFETY: `data` is initialised; deleting an icon that is not there fails harmlessly.
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

/// Shows `notice`; the shell then sends `message` to `window`. Returns whether it took it.
pub fn show(window: HWND, message: u32, image: &IconImage, notice: &Notice) -> bool {
    remove(window);
    let mut data = data(window);
    data.uFlags = NIF_MESSAGE | NIF_STATE | NIF_INFO;
    data.uCallbackMessage = message;
    data.dwState = NIS_HIDDEN;
    data.dwStateMask = NIS_HIDDEN;
    data.dwInfoFlags = NIIF_INFO;
    if let IconImage::Resource(id) = image {
        // SAFETY: a null module name gives this exe's handle; the resource id is passed as a pointer value the way
        // `MAKEINTRESOURCE` does. A missing icon leaves a null handle, which the shell accepts.
        data.hIcon = unsafe {
            LoadIconW(
                GetModuleHandleW(ptr::null()),
                usize::from(*id) as *const u16,
            )
        };
        data.uFlags |= NIF_ICON;
    }
    fill(&mut data.szInfoTitle, &notice.title);
    fill(&mut data.szInfo, &notice.text);
    // SAFETY: `data` is fully initialised and outlives the call.
    let shown = unsafe { Shell_NotifyIconW(NIM_ADD, &data) } != 0;
    if !shown {
        log::warn!("cannot show the notification {:?}", notice.title);
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_is_cut_and_still_ends_with_nul() {
        let mut field = [0; 4];
        fill(&mut field, "abcdef");
        assert_eq!(field, [97, 98, 99, 0]);
    }
}
