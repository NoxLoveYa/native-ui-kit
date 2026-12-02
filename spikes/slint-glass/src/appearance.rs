//! Windows appearance settings (design doc 4.2): Transparency effects (`UISettings.AdvancedEffectsEnabled` + its changed event),
//! high contrast (`SPI_GETHIGHCONTRAST`) and the system colours for the generated high-contrast theme. `--simulate` overrides.

use crate::theme::Rgba;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Appearance {
    pub transparency: bool,
    pub high_contrast: bool,
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::Win32::Graphics::Gdi::{GetSysColor, COLOR_HIGHLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT};
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    use windows::UI::ViewManagement::UISettings;

    pub fn high_contrast() -> bool {
        let mut hc = HIGHCONTRASTW { cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
        let ok = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some((&mut hc as *mut HIGHCONTRASTW).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
        ok.is_ok() && (hc.dwFlags.0 & HCF_HIGHCONTRASTON.0) != 0
    }

    pub fn transparency() -> bool {
        UISettings::new().and_then(|s| s.AdvancedEffectsEnabled()).unwrap_or(true)
    }

    fn colour(idx: windows::Win32::Graphics::Gdi::SYS_COLOR_INDEX) -> Rgba {
        let c = unsafe { GetSysColor(idx) };
        Rgba([(c & 0xff) as u8, ((c >> 8) & 0xff) as u8, ((c >> 16) & 0xff) as u8, 255])
    }

    pub fn hc_colours() -> [Rgba; 3] {
        [colour(COLOR_WINDOW), colour(COLOR_WINDOWTEXT), colour(COLOR_HIGHLIGHT)]
    }

    /// Subscribes to `AdvancedEffectsEnabledChanged`; `cb` runs on a WinRT thread. The returned guard keeps the settings object alive.
    pub fn subscribe(cb: impl Fn() + Send + 'static) -> Option<UISettings> {
        use windows::Foundation::TypedEventHandler;
        let s = UISettings::new().ok()?;
        let h = TypedEventHandler::<UISettings, windows::core::IInspectable>::new(move |_, _| {
            cb();
            Ok(())
        });
        s.AdvancedEffectsEnabledChanged(&h).ok()?;
        Some(s)
    }
}

#[cfg(windows)]
pub use win::{hc_colours, subscribe};

pub fn read() -> Appearance {
    #[cfg(windows)]
    {
        Appearance { transparency: win::transparency(), high_contrast: win::high_contrast() }
    }
    #[cfg(not(windows))]
    {
        Appearance { transparency: true, high_contrast: false }
    }
}

/// `--simulate transparency-off|high-contrast|none`.
pub fn simulate(name: &str, base: Appearance) -> Option<Appearance> {
    match name {
        "none" => Some(base),
        "transparency-off" => Some(Appearance { transparency: false, ..base }),
        "high-contrast" => Some(Appearance { high_contrast: true, ..base }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulate_overrides() {
        let base = Appearance { transparency: true, high_contrast: false };
        assert_eq!(simulate("transparency-off", base), Some(Appearance { transparency: false, high_contrast: false }));
        assert_eq!(simulate("high-contrast", base), Some(Appearance { transparency: true, high_contrast: true }));
        assert_eq!(simulate("none", base), Some(base));
        assert_eq!(simulate("bogus", base), None);
    }
}
