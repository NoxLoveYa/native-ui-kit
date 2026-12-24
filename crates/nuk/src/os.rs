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

/// The flags of the high contrast setting, `None` when the OS gives no answer.
#[cfg(windows)]
fn contrast_flags() -> Option<u32> {
    use windows_sys::Win32::UI::{
        Accessibility::HIGHCONTRASTW,
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    };

    // SAFETY: HIGHCONTRASTW is plain data; all-zero is a valid empty value.
    let mut contrast: HIGHCONTRASTW = unsafe { std::mem::zeroed() };
    contrast.cbSize = size_of::<HIGHCONTRASTW>() as u32;
    // SAFETY: SPI_GETHIGHCONTRAST writes one HIGHCONTRASTW of the size given, which outlives the call.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            (&raw mut contrast).cast(),
            0,
        )
    };
    (ok != 0).then_some(contrast.dwFlags)
}

/// Apps are set to dark in the settings of Windows. A value nobody has set means light, and so does high contrast, as
/// winit has it for the window.
#[cfg(windows)]
pub(crate) fn apps_dark() -> Option<bool> {
    use windows_sys::Win32::{
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        UI::Accessibility::HCF_HIGHCONTRASTON,
    };

    if contrast_flags().is_some_and(|flags| flags & HCF_HIGHCONTRASTON != 0) {
        return Some(false);
    }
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

#[cfg(all(test, windows))]
mod tests {
    /// The setting itself belongs to the desktop, so only that Windows takes the question.
    #[test]
    fn windows_answers_about_high_contrast() {
        assert!(super::contrast_flags().is_some());
    }
}
