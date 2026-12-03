//! Identity of the app. Generated from the template's placeholders; edit freely.

/// The single-instance name, the `%APPDATA%\<app id>\` folder (settings, themes) and, in a test run, the autostart name.
/// `^[A-Za-z0-9._-]{1,64}$`: the kit refuses anything else.
pub const APP_ID: &str = "{{app_id}}";
/// The window title, the tray tooltip, the About card and the "Start with Windows" entry.
pub const DISPLAY_NAME: &str = "{{display_name}}";
/// The About card and the version info of the exe.
pub const PUBLISHER: &str = "{{publisher}}";
/// The copyright year of the About card.
pub const YEAR: &str = "{{year}}";
/// The licence lines of the About card (empty: none).
{%- if license == "gpl-3.0" %}
pub const LICENSE_NOTICE: &str = "GPL-3.0-or-later. This program comes with ABSOLUTELY NO WARRANTY; it is free software, and you may redistribute it under the terms of the GNU General Public License, version 3 or later.";
{%- else %}
pub const LICENSE_NOTICE: &str = "";
{%- endif %}
