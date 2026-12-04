//! `system-appearance`: the Windows appearance settings that change the look of a nuk app.
//!
//! [`follow_system_appearance`] keeps three settings of [`SystemOverrides`] in step with Windows, now and on every change:
//!
//! | Windows setting | Read with | Override |
//! |---|---|---|
//! | Accessibility › Text size | `UISettings.TextScaleFactor` (1.0 to 2.25) | [`SystemOverrides::text_scale_percent`] |
//! | Personalization › Colors › Transparency effects | `UISettings.AdvancedEffectsEnabled` | [`SystemOverrides::transparency`] |
//! | Accessibility › Visual effects › Animation effects | `UISettings.AnimationsEnabled` | [`SystemOverrides::animations`] |
//!
//! The resolver does the rest: transparency off makes the glass `off` and the window material `none` (an opaque page,
//! and the chrome follows the theme's `Applied` event), animations off zeroes the `motion.*` tokens, and the text size
//! scales content text (`font.scale`; chrome text keeps its size, as HIG asks).
//!
//! **Change detection.** `UISettings` raises `TextScaleFactorChanged`, `AdvancedEffectsEnabledChanged` and
//! `AnimationsEnabledChanged` (the last needs Windows 11; without it that one setting is read once, at the call). The
//! events arrive on WinRT threads and carry no value: each one only asks the UI thread to read all three settings again,
//! so a change that raised another event than expected is still picked up. `SystemParametersInfoW` and a
//! `WM_SETTINGCHANGE` listener are not needed.
//!
//! The callback of the low-level [`watch_text_scale`] runs on the WinRT thread, so it must be `Send`. The `follow_*`
//! calls hop to Slint's event loop before they touch the store.

use nuk::theme::{SystemOverrides, ThemeStore};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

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

/// The Windows settings that [`follow_system_appearance`] follows, as Windows reports them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Appearance {
    /// Text size in percent ([`percent_from_factor`] of `TextScaleFactor`): 100 to 225.
    pub text_scale_percent: u16,
    /// `UISettings.AdvancedEffectsEnabled`: the "Transparency effects" switch (also off while Battery saver says so).
    pub transparency: bool,
    /// `UISettings.AnimationsEnabled`: the "Animation effects" switch.
    pub animations: bool,
}

impl Default for Appearance {
    /// A normal desktop: text size 100 %, transparency and animations on (what an unreadable setting counts as).
    fn default() -> Self {
        Appearance { text_scale_percent: TEXT_SCALE_MIN, transparency: true, animations: true }
    }
}

impl Appearance {
    /// `base` with the followed fields (`what`) taken from these settings; the other fields (high contrast, and whatever
    /// is not followed) are kept.
    fn overrides(&self, base: SystemOverrides, what: Follow) -> SystemOverrides {
        let mut o = base;
        if what.text_scale {
            o.text_scale_percent = self.text_scale_percent;
        }
        if what.transparency {
            o.transparency = self.transparency;
        }
        if what.animations {
            o.animations = self.animations;
        }
        o
    }

    /// The settings as the store's [`SystemOverrides`] (the other fields at their defaults).
    pub fn to_overrides(&self) -> SystemOverrides {
        self.overrides(SystemOverrides::default(), Follow::ALL)
    }
}

/// The Windows settings now. A setting that cannot be read counts as its default ([`Appearance::default`]).
pub fn current_appearance() -> Appearance {
    use windows::UI::ViewManagement::UISettings;
    let Ok(s) = UISettings::new() else { return Appearance::default() };
    let d = Appearance::default();
    Appearance {
        text_scale_percent: s.TextScaleFactor().map_or(d.text_scale_percent, percent_from_factor),
        transparency: s.AdvancedEffectsEnabled().unwrap_or(d.transparency),
        animations: s.AnimationsEnabled().unwrap_or(d.animations),
    }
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

/// The three events of `UISettings` that [`follow_system_appearance`] listens to. Dropping it removes the handlers.
struct WindowsSubscription {
    settings: windows::UI::ViewManagement::UISettings,
    text_scale: Option<i64>,
    transparency: Option<i64>,
    animations: Option<i64>,
}

impl WindowsSubscription {
    /// `None` when `UISettings` is not available or no event could be subscribed to. One that is missing (an older
    /// Windows has no `AnimationsEnabledChanged`) leaves that setting at the value read by the call.
    fn new(notify: &Arc<dyn Fn() + Send + Sync>) -> Option<Self> {
        use windows::Foundation::TypedEventHandler;
        use windows::UI::ViewManagement::{UISettings, UISettingsAnimationsEnabledChangedEventArgs};
        let settings = UISettings::new().ok()?;
        let plain = || {
            let notify = notify.clone();
            TypedEventHandler::<UISettings, windows::core::IInspectable>::new(move |_, _| {
                notify();
                Ok(())
            })
        };
        let text_scale = settings.TextScaleFactorChanged(&plain()).ok();
        let transparency = settings.AdvancedEffectsEnabledChanged(&plain()).ok();
        let animations = {
            let notify = notify.clone();
            let handler = TypedEventHandler::<UISettings, UISettingsAnimationsEnabledChangedEventArgs>::new(move |_, _| {
                notify();
                Ok(())
            });
            settings.AnimationsEnabledChanged(&handler).ok()
        };
        let sub = WindowsSubscription { settings, text_scale, transparency, animations };
        // With none of the three the guard would watch nothing (and Drop has nothing to undo).
        (sub.text_scale.is_some() || sub.transparency.is_some() || sub.animations.is_some()).then_some(sub)
    }
}

impl Drop for WindowsSubscription {
    fn drop(&mut self) {
        // A handler is already gone when a removal fails (the settings object ended): nothing to do.
        if let Some(t) = self.text_scale {
            let _ = self.settings.RemoveTextScaleFactorChanged(t);
        }
        if let Some(t) = self.transparency {
            let _ = self.settings.RemoveAdvancedEffectsEnabledChanged(t);
        }
        if let Some(t) = self.animations {
            let _ = self.settings.RemoveAnimationsEnabledChanged(t);
        }
    }
}

/// Which of the settings a `follow_*` call feeds to the store.
#[derive(Clone, Copy, Debug)]
struct Follow {
    text_scale: bool,
    transparency: bool,
    animations: bool,
}

impl Follow {
    const ALL: Follow = Follow { text_scale: true, transparency: true, animations: true };
    const TEXT_SCALE: Follow = Follow { text_scale: true, transparency: false, animations: false };
}

/// Where the settings come from: Windows, or a fake in the tests (the machine's settings must not matter to CI).
trait Source {
    /// The settings now.
    fn read(&self) -> Appearance;
    /// Call `notify` (on any thread) whenever a setting may have changed. The returned guard unsubscribes when dropped;
    /// `None` when nothing can be watched.
    fn watch(&self, notify: Arc<dyn Fn() + Send + Sync>) -> Option<Box<dyn Any>>;
}

struct WindowsSettings;

impl Source for WindowsSettings {
    fn read(&self) -> Appearance {
        current_appearance()
    }

    fn watch(&self, notify: Arc<dyn Fn() + Send + Sync>) -> Option<Box<dyn Any>> {
        WindowsSubscription::new(&notify).map(|s| Box::new(s) as Box<dyn Any>)
    }
}

/// How a notification gets to the UI thread: Slint's event loop (the tests run it on the spot).
type Hop = fn(Box<dyn FnOnce() + Send>);

fn hop_to_event_loop(f: Box<dyn FnOnce() + Send>) {
    // Fails only when the event loop has ended: nothing left to update.
    let _ = slint::invoke_from_event_loop(f);
}

/// What the handler needs on the UI thread: the store, where to read from, and what to feed.
struct Followed {
    store: ThemeStore,
    source: Rc<dyn Source>,
    what: Follow,
}

thread_local! {
    /// What [`follow_system_appearance`] feeds, on the UI thread (the one that called it).
    static FOLLOWED: RefCell<Option<Followed>> = const { RefCell::new(None) };
}

/// A live subscription of [`follow_system_appearance`] (or [`follow_text_scale`]). While it is alive the store follows the
/// settings; dropping it, on the thread that made it, removes the handlers and lets go of the store.
pub struct AppearanceWatch {
    _subscription: Box<dyn Any>,
}

impl Drop for AppearanceWatch {
    fn drop(&mut self) {
        // The handler holds a strong handle to the store: let go of it with the guard, so a store (and the windows attached to
        // it) is not kept alive by a subscription that no longer exists.
        FOLLOWED.with(|f| *f.borrow_mut() = None);
    }
}

impl std::fmt::Debug for AppearanceWatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppearanceWatch").finish_non_exhaustive()
    }
}

/// Keep the store's system overrides in step with Windows, now and on every change of the text size (Accessibility ›
/// Text size), the transparency effects and the animation effects. Transparency off turns the glass `off` and the window
/// material `none` (the chrome follows the store); animations off zeroes the motion tokens. The other overrides (high
/// contrast) are kept. A change applies at once, without a restart.
///
/// Call it on the UI thread; hold the guard for as long as the app should follow the settings (dropping it on that
/// thread ends the following and lets go of the store). One store at a time: a second call replaces the first one's
/// store. `None` means the settings could not be read or watched (the store keeps what it had).
///
/// See the module docs for the Windows APIs and how a change is detected.
pub fn follow_system_appearance(store: &ThemeStore) -> Option<AppearanceWatch> {
    follow_with(store, Follow::ALL, Rc::new(WindowsSettings), hop_to_event_loop)
}

/// [`follow_system_appearance`] for the text size only (what this call did before the other two settings were followed).
/// Prefer [`follow_system_appearance`].
pub fn follow_text_scale(store: &ThemeStore) -> Option<AppearanceWatch> {
    follow_with(store, Follow::TEXT_SCALE, Rc::new(WindowsSettings), hop_to_event_loop)
}

fn follow_with(store: &ThemeStore, what: Follow, source: Rc<dyn Source>, hop: Hop) -> Option<AppearanceWatch> {
    apply(store, what, source.read());
    FOLLOWED.with(|f| *f.borrow_mut() = Some(Followed { store: store.clone(), source: source.clone(), what }));
    // The event thread is not the UI thread: hop to the event loop; the store is only touched there.
    let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || hop(Box::new(refresh)));
    let subscription = source.watch(notify);
    if subscription.is_none() {
        // Nothing will ever call the handler, and nobody holds a guard that would let go of the store.
        FOLLOWED.with(|f| *f.borrow_mut() = None);
    }
    subscription.map(|_subscription| AppearanceWatch { _subscription })
}

/// Read the settings again and feed them to the followed store (UI thread).
fn refresh() {
    // Clone the handles out of the cell: applying announces the change to listeners, and one of them may drop the guard.
    let Some((store, source, what)) = FOLLOWED.with(|f| f.borrow().as_ref().map(|x| (x.store.clone(), x.source.clone(), x.what)))
    else {
        return;
    };
    apply(&store, what, source.read());
}

/// Store the followed settings without disturbing the other overrides; nothing happens (no re-apply) when nothing changes.
fn apply(store: &ThemeStore, what: Follow, settings: Appearance) {
    let current = store.system_overrides();
    let next = settings.overrides(current, what);
    if next != current {
        store.set_system_overrides(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nuk::theme::{GlassQuality, Persist, ThemeStoreConfig, UserDir, WindowBackdrop};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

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

    /// The mapping from the Windows values to the store's overrides: each setting to its own field, the others kept.
    #[test]
    fn windows_values_map_to_overrides() {
        let off = Appearance { text_scale_percent: 150, transparency: false, animations: false };
        let o = off.to_overrides();
        assert_eq!((o.text_scale_percent, o.transparency, o.animations), (150, false, false));
        assert!(!o.high_contrast);
        assert_eq!(Appearance::default().to_overrides(), SystemOverrides::default());

        // Only the followed fields change; high contrast (nobody feeds it yet) stays as the app set it.
        let mut base = SystemOverrides::default();
        base.high_contrast = true;
        base.animations = false;
        let on = Appearance { text_scale_percent: 125, transparency: false, animations: true };
        let all = on.overrides(base, Follow::ALL);
        assert_eq!((all.text_scale_percent, all.transparency, all.animations, all.high_contrast), (125, false, true, true));
        let text = on.overrides(base, Follow::TEXT_SCALE);
        assert_eq!((text.text_scale_percent, text.transparency, text.animations, text.high_contrast), (125, true, false, true));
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

    /// The three settings can be read on this machine (every getter succeeds, no fallback) and the three change events can
    /// be subscribed to and removed again. Reads only: nothing is changed.
    #[test]
    fn windows_settings_are_readable_and_subscribable() {
        use windows::UI::ViewManagement::UISettings;
        let s = UISettings::new().expect("UISettings is not available");
        let factor = s.TextScaleFactor().expect("TextScaleFactor");
        let effects = s.AdvancedEffectsEnabled().expect("AdvancedEffectsEnabled");
        let animations = s.AnimationsEnabled().expect("AnimationsEnabled");
        let now = current_appearance();
        assert_eq!(now, Appearance { text_scale_percent: percent_from_factor(factor), transparency: effects, animations });
        eprintln!("appearance now: {now:?}");

        let sub = WindowsSubscription::new(&(Arc::new(|| {}) as Arc<dyn Fn() + Send + Sync>)).expect("no event could be subscribed to");
        assert!(sub.text_scale.is_some(), "TextScaleFactorChanged could not be subscribed to");
        assert!(sub.transparency.is_some(), "AdvancedEffectsEnabledChanged could not be subscribed to");
        assert!(sub.animations.is_some(), "AnimationsEnabledChanged could not be subscribed to");
        drop(sub);
    }

    /// A fake for Windows: the test sets the values and raises the change event itself.
    type Notify = Arc<dyn Fn() + Send + Sync>;

    #[derive(Clone, Default)]
    struct Fake {
        values: Arc<Mutex<Option<Appearance>>>,
        notify: Arc<Mutex<Option<Notify>>>,
        subscribed: Arc<AtomicBool>,
    }

    struct FakeSubscription(Arc<AtomicBool>);

    impl Drop for FakeSubscription {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }

    impl Fake {
        fn new(a: Appearance) -> Fake {
            Fake { values: Arc::new(Mutex::new(Some(a))), ..Fake::default() }
        }

        /// What the user does in Windows Settings: the value changes (`set`), then the event is raised (`raise`). The
        /// test's `hop` runs the refresh on the calling thread, where Slint's event loop would run it.
        fn set(&self, a: Appearance) {
            *self.values.lock().unwrap() = Some(a);
        }

        fn raise(&self) {
            let n = self.notify.lock().unwrap().clone();
            if let Some(n) = n {
                n();
            }
        }
    }

    impl Source for Fake {
        fn read(&self) -> Appearance {
            self.values.lock().unwrap().unwrap_or_default()
        }

        fn watch(&self, notify: Arc<dyn Fn() + Send + Sync>) -> Option<Box<dyn Any>> {
            *self.notify.lock().unwrap() = Some(notify);
            self.subscribed.store(true, Ordering::SeqCst);
            Some(Box::new(FakeSubscription(self.subscribed.clone())))
        }
    }

    fn inline(f: Box<dyn FnOnce() + Send>) {
        f();
    }

    fn test_store() -> ThemeStore {
        ThemeStore::new(ThemeStoreConfig::new("dev.nuk.shell-tests").user_dir(UserDir::None).persist(Persist::None)).unwrap()
    }

    fn followed() -> bool {
        FOLLOWED.with(|f| f.borrow().is_some())
    }

    fn counting(store: &ThemeStore) -> Rc<std::cell::Cell<u32>> {
        let n = Rc::new(std::cell::Cell::new(0));
        let c = n.clone();
        store.on_changed(move |ev| {
            if matches!(ev, nuk::theme::ThemeEvent::Applied { .. }) {
                c.set(c.get() + 1);
            }
        });
        n
    }

    /// The live switch: the starting values are applied at the call, and a change re-applies the theme at once (glass `off`
    /// and no window material with transparency off, zero motion with animations off, and back).
    #[test]
    fn a_change_of_the_settings_re_applies_the_theme() {
        let fake = Fake::new(Appearance { text_scale_percent: 100, transparency: false, animations: false });
        let store = test_store();
        let normal = store.resolved();
        assert_eq!(normal.quality, GlassQuality::Full);
        assert_ne!(normal.slint.motion.fast, 0);

        let guard = follow_with(&store, Follow::ALL, Rc::new(fake.clone()), inline).expect("the fake always subscribes");
        // Read at the call.
        let r = store.resolved();
        assert_eq!(r.quality, GlassQuality::Off);
        assert_eq!(r.backdrop, WindowBackdrop::None);
        assert_eq!((r.slint.motion.fast, r.slint.motion.normal, r.slint.motion.slow), (0, 0, 0));
        assert!(!r.slint.motion.spring);

        let applied = counting(&store);
        // Transparency comes back, animations stay off.
        fake.set(Appearance { text_scale_percent: 100, transparency: true, animations: false });
        fake.raise();
        let r = store.resolved();
        assert_eq!(r.quality, GlassQuality::Full);
        assert_eq!(r.backdrop, normal.backdrop);
        assert_eq!(r.slint.motion.fast, 0);
        assert_eq!(applied.get(), 1);
        // Animations come back, the text grows.
        fake.set(Appearance { text_scale_percent: 150, transparency: true, animations: true });
        fake.raise();
        let r = store.resolved();
        assert_eq!(r.slint.motion.fast, normal.slint.motion.fast);
        assert!((r.slint.font.scale - 1.5).abs() < f32::EPSILON);
        assert_eq!(applied.get(), 2);
        // An event without a change does not re-apply the theme.
        fake.raise();
        assert_eq!(applied.get(), 2);
        // Transparency off again.
        fake.set(Appearance { text_scale_percent: 150, transparency: false, animations: true });
        fake.raise();
        assert_eq!(store.resolved().quality, GlassQuality::Off);
        assert_eq!(applied.get(), 3);
        drop(guard);
    }

    /// The text-only call keeps the other settings out of it.
    #[test]
    fn the_text_scale_call_follows_only_the_text_size() {
        let fake = Fake::new(Appearance { text_scale_percent: 200, transparency: false, animations: false });
        let store = test_store();
        let guard = follow_with(&store, Follow::TEXT_SCALE, Rc::new(fake.clone()), inline).unwrap();
        let o = store.system_overrides();
        assert_eq!((o.text_scale_percent, o.transparency, o.animations), (200, true, true));
        fake.set(Appearance { text_scale_percent: 125, transparency: false, animations: false });
        fake.raise();
        let o = store.system_overrides();
        assert_eq!((o.text_scale_percent, o.transparency, o.animations), (125, true, true));
        drop(guard);
    }

    /// Other overrides that the app set stay when a setting changes.
    #[test]
    fn a_change_keeps_the_other_overrides() {
        let fake = Fake::new(Appearance::default());
        let store = test_store();
        let mut o = store.system_overrides();
        o.high_contrast = true;
        store.set_system_overrides(o);
        let guard = follow_with(&store, Follow::ALL, Rc::new(fake.clone()), inline).unwrap();
        fake.set(Appearance { text_scale_percent: 100, transparency: false, animations: true });
        fake.raise();
        let o = store.system_overrides();
        assert!(o.high_contrast && !o.transparency);
        drop(guard);
    }

    /// The guard of the `follow_*` calls owns the strong `ThemeStore` of the handler: it is there while the guard is, and gone
    /// with it (before, the thread-local kept the store, and every window attached to it, alive for the life of the thread).
    /// After that the subscription is gone and a late event changes nothing.
    #[test]
    fn dropping_the_guard_lets_go_of_the_store() {
        let fake = Fake::new(Appearance::default());
        let store = test_store();
        assert!(!followed());
        let guard = follow_with(&store, Follow::ALL, Rc::new(fake.clone()), inline).expect("the fake always subscribes");
        assert!(followed(), "the handler has no store to feed");
        assert!(fake.subscribed.load(Ordering::SeqCst));
        drop(guard);
        assert!(!followed(), "the store is still held after the guard was dropped");
        assert!(!fake.subscribed.load(Ordering::SeqCst), "the subscription outlived the guard");
        // A notification that was already on its way when the guard dropped finds nothing to do.
        fake.set(Appearance { text_scale_percent: 100, transparency: false, animations: false });
        fake.raise();
        assert_eq!(store.system_overrides(), SystemOverrides::default());
    }

    /// A source that cannot be watched leaves no store behind and gives no guard.
    #[test]
    fn a_source_that_cannot_be_watched_gives_no_guard() {
        struct Deaf;
        impl Source for Deaf {
            fn read(&self) -> Appearance {
                Appearance { text_scale_percent: 100, transparency: false, animations: true }
            }
            fn watch(&self, _: Arc<dyn Fn() + Send + Sync>) -> Option<Box<dyn Any>> {
                None
            }
        }
        let store = test_store();
        assert!(follow_with(&store, Follow::ALL, Rc::new(Deaf), inline).is_none());
        assert!(!followed());
        // The value read at the call stays applied.
        assert!(!store.system_overrides().transparency);
    }

    /// The real call (Windows' own source) holds and lets go of the store the same way. Reads only.
    #[test]
    fn the_windows_call_holds_and_releases_the_store() {
        let store = test_store();
        let guard = follow_system_appearance(&store).expect("UISettings events could not be subscribed to");
        assert!(followed());
        drop(guard);
        assert!(!followed());
        let guard = follow_text_scale(&store).expect("TextScaleFactorChanged could not be subscribed to");
        assert!(followed());
        drop(guard);
        assert!(!followed());
    }
}
