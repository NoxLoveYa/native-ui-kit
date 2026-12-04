//! `system-appearance`: the Windows appearance settings that change the look of a nuk app.
//!
//! HIG redesign WP1 adds the first one: the **text size** (Settings › Accessibility › Text size), read through
//! `Windows.UI.ViewManagement.UISettings.TextScaleFactor` (a factor from 1.0 to 2.25) and its
//! `TextScaleFactorChanged` event. [`follow_text_scale`] feeds it to the store as
//! [`SystemOverrides::text_scale_percent`], and the resolver scales the content font sizes by it (`font.scale` of
//! the render form). Chrome text keeps its size, as HIG asks.
//!
//! The change event arrives on a WinRT thread; the callback of [`watch_text_scale`] runs there, so it must be `Send`.
//! [`follow_text_scale`] hops to Slint's event loop before it touches the store.

use nuk::theme::{SystemOverrides, ThemeStore};
use std::cell::RefCell;

/// The smallest text scale (no scaling).
pub const TEXT_SCALE_MIN: u16 = 100;
/// The largest text scale Windows offers (225 %).
pub const TEXT_SCALE_MAX: u16 = 225;

/// A Windows text-scale factor (1.0 to 2.25) as a whole percentage in [`TEXT_SCALE_MIN`]..=[`TEXT_SCALE_MAX`]. A
/// value that is not finite is 100.
pub fn percent_from_factor(factor: f64) -> u16 {
    if !factor.is_finite() {
        return TEXT_SCALE_MIN;
    }
    (factor * 100.0).round().clamp(f64::from(TEXT_SCALE_MIN), f64::from(TEXT_SCALE_MAX)) as u16
}

/// The user's text size now, in percent. 100 when it cannot be read (a service the OS has not started, a session
/// without the WinRT classes).
pub fn text_scale_percent() -> u16 {
    use windows::UI::ViewManagement::UISettings;
    UISettings::new().and_then(|s| s.TextScaleFactor()).map_or(TEXT_SCALE_MIN, percent_from_factor)
}

/// A live subscription to the text-size setting. Dropping it removes the handler.
pub struct TextScaleWatch {
    settings: windows::UI::ViewManagement::UISettings,
    token: i64,
}

impl Drop for TextScaleWatch {
    fn drop(&mut self) {
        // The handler is already gone when this fails (the settings object ended): nothing to do.
        let _ = self.settings.RemoveTextScaleFactorChanged(self.token);
        // [`follow_text_scale`] keeps a strong handle to the store for the handler: let go of it with the guard, so a store
        // (and the windows attached to it) is not kept alive by a subscription that no longer exists.
        FOLLOWED.with(|f| *f.borrow_mut() = None);
    }
}

impl std::fmt::Debug for TextScaleWatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextScaleWatch").finish_non_exhaustive()
    }
}

/// Call `on_change(percent)` whenever the user changes the text size. `on_change` runs on a WinRT thread. `None` when
/// the settings object or the event is not available.
pub fn watch_text_scale(on_change: impl Fn(u16) + Send + 'static) -> Option<TextScaleWatch> {
    use windows::Foundation::TypedEventHandler;
    use windows::UI::ViewManagement::UISettings;
    let settings = UISettings::new().ok()?;
    let handler = TypedEventHandler::<UISettings, windows::core::IInspectable>::new(move |sender, _| {
        // Read through the sender: it is the object that raised the event.
        let percent = sender.as_ref().and_then(|s| s.TextScaleFactor().ok()).map_or(TEXT_SCALE_MIN, percent_from_factor);
        on_change(percent);
        Ok(())
    });
    let token = settings.TextScaleFactorChanged(&handler).ok()?;
    Some(TextScaleWatch { settings, token })
}

thread_local! {
    /// The store that [`follow_text_scale`] feeds, on the UI thread (the one that called it).
    static FOLLOWED: RefCell<Option<ThemeStore>> = const { RefCell::new(None) };
}

/// Set `text_scale_percent` of the store's system overrides to the current setting, and keep it current. Call it on the
/// UI thread; hold the guard for as long as the app should follow the setting (dropping it on that thread ends the following and
/// lets go of the store). The other overrides are kept. One store at a time: a second call replaces the first one's store.
pub fn follow_text_scale(store: &ThemeStore) -> Option<TextScaleWatch> {
    set_percent(store, text_scale_percent());
    FOLLOWED.with(|f| *f.borrow_mut() = Some(store.clone()));
    let watch = watch_text_scale(|percent| {
        // The event thread is not the UI thread: hop to the event loop; the store is only touched there.
        let _ = slint::invoke_from_event_loop(move || {
            FOLLOWED.with(|f| {
                if let Some(store) = f.borrow().as_ref() {
                    set_percent(store, percent);
                }
            });
        });
    });
    if watch.is_none() {
        // Nothing will ever call the handler, and nobody holds a guard that would let go of the store.
        FOLLOWED.with(|f| *f.borrow_mut() = None);
    }
    watch
}

/// Store `percent` without disturbing the other overrides; nothing happens (no re-apply) when it is already set.
fn set_percent(store: &ThemeStore, percent: u16) {
    let mut o: SystemOverrides = store.system_overrides();
    if o.text_scale_percent != percent {
        o.text_scale_percent = percent;
        store.set_system_overrides(o);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factor_to_percent() {
        assert_eq!(percent_from_factor(1.0), 100);
        assert_eq!(percent_from_factor(1.5), 150);
        assert_eq!(percent_from_factor(2.25), 225);
        assert_eq!(percent_from_factor(1.234), 123);
        // out of range and not a number
        assert_eq!(percent_from_factor(0.5), 100);
        assert_eq!(percent_from_factor(3.0), 225);
        assert_eq!(percent_from_factor(f64::NAN), 100);
        assert_eq!(percent_from_factor(f64::INFINITY), 100);
    }

    /// Spike S4 (HIG redesign): the factor can be read, it is in the documented range, and the change event can be
    /// subscribed to (the handler is removed again when the guard drops). Reads only: nothing is changed.
    #[test]
    fn s4_text_scale_is_readable_and_subscribable() {
        let p = text_scale_percent();
        assert!((TEXT_SCALE_MIN..=TEXT_SCALE_MAX).contains(&p), "{p}");
        let watch = watch_text_scale(|_| {});
        assert!(watch.is_some(), "TextScaleFactorChanged could not be subscribed to");
        drop(watch);
        eprintln!("S4: TextScaleFactor now = {p} %");
    }

    /// The guard of `follow_text_scale` owns the strong `ThemeStore` of the handler: it is there while the guard is, and gone with
    /// it (before, the thread-local kept the store, and every window attached to it, alive for the life of the thread).
    #[test]
    fn dropping_the_guard_lets_go_of_the_store() {
        use nuk::theme::{Persist, ThemeStoreConfig, UserDir};
        let followed = || FOLLOWED.with(|f| f.borrow().is_some());
        let store = ThemeStore::new(ThemeStoreConfig::new("dev.nuk.shell-tests").user_dir(UserDir::None).persist(Persist::None)).unwrap();
        assert!(!followed());
        let guard = follow_text_scale(&store).expect("TextScaleFactorChanged could not be subscribed to");
        assert!(followed(), "the handler has no store to feed");
        drop(guard);
        assert!(!followed(), "the store is still held after the guard was dropped");
    }
}
