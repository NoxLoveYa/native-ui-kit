//! The settings of the system the kit follows. Windows only: elsewhere nothing is known.

/// Apps are set to dark in the system, or `None` where that is not known (all but Windows).
pub fn system_dark() -> Option<bool> {
    apps_dark()
}

/// The system asks for no animation, or `None` where that is not known (all but Windows).
pub fn system_reduced_motion() -> Option<bool> {
    cfg!(windows).then(reduced_motion)
}

/// "Show animations in Windows" is off. An answer the OS refuses to give counts as on.
#[cfg(windows)]
pub(crate) fn reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    let mut animations: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL (an i32) through the pointer, which outlives the call.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&raw mut animations).cast(),
            0,
        )
    };
    ok != 0 && animations == 0
}

/// Apps are set to dark in the settings of Windows. A value nobody has set means light.
#[cfg(windows)]
pub(crate) fn apps_dark() -> Option<bool> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

    let mut light: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: both names are NUL-terminated, the value is limited to a DWORD by the flag and `size`, and every pointer
    // outlives the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut light).cast(),
            &mut size,
        )
    };
    Some(status == 0 && light == 0)
}

#[cfg(not(windows))]
pub(crate) fn reduced_motion() -> bool {
    false
}

#[cfg(not(windows))]
pub(crate) fn apps_dark() -> Option<bool> {
    None
}
