//! The app's own settings (`%APPDATA%\<app id>\settings.json`) and the wiring of the settings page.
//!
//! The kit persists the selected theme itself (`%APPDATA%\<app id>\nuk\theme.json`); everything else the user can set
//! is here. Autostart is not stored here: the registry is the truth (it also sees Task Manager's switch).
//!
//! ```json
//! { "version": 1, "close-to-tray": false, "window-material": "theme", "last-pane": "general" }
//! ```
//!
//! `last-pane` is the Settings pane that was open last (HIG: Settings reopens on the most recently viewed pane).

use crate::app::App;
use crate::ui::{AppState, AppWindow};
use nuk::theme::WindowBackdrop;
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What the window material row can say. `Theme` is no override: every theme keeps its own `window-backdrop`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Material {
    #[default]
    Theme,
    Off,
    Acrylic,
    Mica,
    MicaAlt,
}

impl Material {
    pub(crate) const ALL: [Material; 5] = [Material::Theme, Material::Off, Material::Acrylic, Material::Mica, Material::MicaAlt];

    /// The id of the settings file and of the page's Select.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Material::Theme => "theme",
            Material::Off => "none",
            Material::Acrylic => "acrylic",
            Material::Mica => "mica",
            Material::MicaAlt => "mica-alt",
        }
    }

    /// The words of the theme editor's "Window material" row (menu items: Title Case).
    pub(crate) fn label(self) -> &'static str {
        match self {
            Material::Theme => "Theme Default",
            Material::Off => "Off",
            Material::Acrylic => "Acrylic",
            Material::Mica => "Mica",
            Material::MicaAlt => "Mica Alt",
        }
    }

    pub(crate) fn parse(id: &str) -> Option<Material> {
        Material::ALL.into_iter().find(|m| m.id() == id)
    }

    /// The override for `ThemeStore::set_effective_backdrop`.
    pub(crate) fn backdrop(self) -> Option<WindowBackdrop> {
        match self {
            Material::Theme => None,
            Material::Off => Some(WindowBackdrop::None),
            Material::Acrylic => Some(WindowBackdrop::Acrylic),
            Material::Mica => Some(WindowBackdrop::Mica),
            Material::MicaAlt => Some(WindowBackdrop::MicaAlt),
        }
    }
}

/// The panes of the Settings page, in the order of the toolbar's picker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pane {
    #[default]
    General,
    Appearance,
    About,
}

impl Pane {
    /// The id of the settings file and of `AppState.settings-pane`.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Pane::General => "general",
            Pane::Appearance => "appearance",
            Pane::About => "about",
        }
    }

    pub(crate) fn parse(id: &str) -> Option<Pane> {
        [Pane::General, Pane::Appearance, Pane::About].into_iter().find(|p| p.id() == id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    pub(crate) close_to_tray: bool,
    pub(crate) material: Material,
    /// The Settings pane that was open last.
    pub(crate) last_pane: Pane,
}

impl Settings {
    /// `%APPDATA%\<app id>\settings.json`; `None` when `%APPDATA%` is not set.
    pub(crate) fn path(app_id: &str) -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join(app_id).join("settings.json"))
    }

    /// Read leniently: a key that is missing, of the wrong type or unknown gives the default for that key (a newer
    /// version of the app may have written more keys). The second value says what was wrong, for the log.
    pub(crate) fn parse(text: &str) -> (Settings, Option<String>) {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
            return (Settings::default(), Some("not a JSON object; using the defaults".into()));
        };
        let mut s = Settings::default();
        let mut problems = Vec::new();
        match map.get("close-to-tray") {
            Some(Value::Bool(b)) => s.close_to_tray = *b,
            Some(_) => problems.push("close-to-tray is not true or false"),
            None => {}
        }
        match map.get("window-material") {
            Some(Value::String(id)) => match Material::parse(id) {
                Some(m) => s.material = m,
                None => problems.push("window-material is not theme, none, acrylic, mica or mica-alt"),
            },
            Some(_) => problems.push("window-material is not text"),
            None => {}
        }
        match map.get("last-pane") {
            Some(Value::String(id)) => match Pane::parse(id) {
                Some(p) => s.last_pane = p,
                None => problems.push("last-pane is not general, appearance or about"),
            },
            Some(_) => problems.push("last-pane is not text"),
            None => {}
        }
        (s, (!problems.is_empty()).then(|| problems.join("; ")))
    }

    /// A missing file is the normal first start (the defaults, nothing to say).
    pub(crate) fn load(path: &Path) -> (Settings, Option<String>) {
        match std::fs::read_to_string(path) {
            Ok(text) => Settings::parse(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Settings::default(), None),
            Err(e) => (Settings::default(), Some(format!("cannot read {}: {e}; using the defaults", path.display()))),
        }
    }

    pub(crate) fn to_json(&self) -> String {
        let v = json!({ "version": 1, "close-to-tray": self.close_to_tray, "window-material": self.material.id(), "last-pane": self.last_pane.id() });
        // A `json!` object always serializes.
        serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
    }

    /// Written atomically: a temp file in the same folder, then a rename (which replaces on Windows).
    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json())?;
        std::fs::rename(&tmp, path)
    }
}

{%- if dialogs %}

/// A file name for an imported theme that does not exist yet in `dir`: the slug of `wanted`, then `-2`, `-3`, ...
/// `None` after 64 tries.
pub(crate) fn free_stem(dir: &Path, wanted: &str) -> Option<String> {
    let mut slug: String = wanted
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        slug = "theme".into();
    }
    slug.truncate(48);
    let taken = |stem: &str| dir.join(format!("{stem}.json")).exists();
    if !taken(&slug) {
        return Some(slug);
    }
    (2..=64).map(|n| format!("{slug}-{n}")).find(|s| !taken(s))
}
{%- endif %}

/// Connect the callbacks of `AppState` to the app.
pub(crate) fn wire(app: &Rc<App>, ui: &AppWindow) {
    let s = ui.global::<AppState>();
    s.on_page_changed({
        let app = Rc::downgrade(app);
        move |id| {
            if let Some(app) = app.upgrade() {
                app.show_page(&id);
            }
        }
    });
    s.on_pane_changed({
        let app = Rc::downgrade(app);
        move |id| {
            if let Some(app) = app.upgrade() {
                // A refused id only puts the picker back (`set_pane` refreshes); the test channel shows the reason.
                let _ = app.set_pane(&id);
            }
        }
    });
    s.on_select_theme({
        let app = Rc::downgrade(app);
        move |id| {
            if let Some(app) = app.upgrade() {
                app.select_theme(&id);
            }
        }
    });
    s.on_choose_material({
        let app = Rc::downgrade(app);
        move |id| {
            if let Some(app) = app.upgrade() {
                app.choose_material(&id);
            }
        }
    });
    {%- if theme_editor %}
    s.on_edit_themes({
        let app = Rc::downgrade(app);
        move || {
            if let Some(app) = app.upgrade() {
                app.show_page("themes");
            }
        }
    });
    {%- endif %}
    s.on_open_themes_folder({
        let app = Rc::downgrade(app);
        move || {
            if let Some(app) = app.upgrade() {
                app.open_themes_folder();
            }
        }
    });
    {%- if dialogs %}
    s.on_import_theme({
        let app = Rc::downgrade(app);
        move || {
            if let Some(app) = app.upgrade() {
                app.import_theme();
            }
        }
    });
    {%- endif %}
    s.on_reload_themes({
        let app = Rc::downgrade(app);
        move || {
            if let Some(app) = app.upgrade() {
                app.reload();
            }
        }
    });
    {%- if autostart %}
    s.on_autostart_toggled({
        let app = Rc::downgrade(app);
        move |on| {
            if let Some(app) = app.upgrade() {
                app.set_autostart(on);
            }
        }
    });
    {%- endif %}
    {%- if tray %}
    s.on_close_to_tray_toggled({
        let app = Rc::downgrade(app);
        move |on| {
            if let Some(app) = app.upgrade() {
                app.set_close_to_tray(on);
            }
        }
    });
    {%- endif %}
    s.on_toast_demo({
        let app = Rc::downgrade(app);
        move || {
            if let Some(app) = app.upgrade() {
                app.toast(format!("Hello from {}", crate::meta::DISPLAY_NAME));
            }
        }
    });
}
