//! Light or dark.

use crate::SystemTheme;

/// Which colours the window has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Theme {
    /// As the system says, also when it changes while the app runs.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Theme {
    /// `Tokens.dark`, or `None` to leave it: the system theme is wanted and not known.
    pub(crate) fn dark(self, system_dark: Option<bool>) -> Option<bool> {
        match self {
            Theme::System => system_dark,
            Theme::Light => Some(false),
            Theme::Dark => Some(true),
        }
    }

    /// What the OS window is told, for a native title bar. The system menu stays light: docs/ARCHITECTURE.md.
    pub(crate) fn of_window(self) -> Option<SystemTheme> {
        match self {
            Theme::System => None,
            Theme::Light => Some(SystemTheme::Light),
            Theme::Dark => Some(SystemTheme::Dark),
        }
    }
}
