# Theming

How the kit's look is stored, loaded, checked and changed. Code: `crates/nuk/src/theme/` (Rust), `crates/nuk/ui/tokens.slint`
(the Slint side), `crates/nuk/themes/` (the built-in themes and `schema.json`).

- [Tokens](#tokens)
- [Theme files](#theme-files)
- [The theme folder and live reload](#the-theme-folder-and-live-reload)
- [Contrast floors](#contrast-floors)
- [Window material](#window-material)
- [Glass quality and system overrides](#glass-quality-and-system-overrides)
- [The theme editor](#the-theme-editor)
- [App tokens and app themes](#app-tokens-and-app-themes)
- [Reading tokens in Slint](#reading-tokens-in-slint)

## Tokens

A theme sets the **kit tokens** (the `kit` object of a theme file, the `Theme.t` global in Slint) and, optionally, the
app's own tokens (the `app` object, see [App tokens](#app-tokens-and-app-themes)).

Names are schema version 2: the colour roles of Apple's HIG. The v1 name in the last column still loads (see
[Schema versions](#schema-versions)). Values are the two built-ins, Liquid Dark / Liquid Light.

### Colours

Every colour is `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.

| Token (v2) | Role | Liquid Dark | Liquid Light | v1 name |
|---|---|---|---|---|
| `window-background` | Page tint over the window material | `#090b0e80` | `#f6f8fb66` | `bg` |
| `grouped-background` | Form sections, banners, tab panels | `#ffffff0d` | `#ffffffcc` | `surface` |
| `fill` | Bordered control body, badges | `#ffffff1f` | `#ffffffe6` | (new) |
| `fill-hover` | Hover overlay | `#ffffff0f` | `#0000000a` | same |
| `fill-pressed` | Pressed overlay | `#ffffff17` | `#00000014` | same |
| `selected-content-background` | Selected sidebar and list row | `#ffffff1a` | `#0000001a` | (new) |
| `text-background` | Text field, checkbox and radio fill | `#00000038` | `#ffffffb3` | `field` |
| `track` | Slider, switch-off, meter and tab tracks | `#ffffff1f` | `#0000001f` | same |
| `thumb` | Tab and segmented thumb | `#ffffff14` | `#ffffffe6` | same |
| `knob` | Switch knob, slider thumb | `#f5f7fa` | `#ffffff` | (new) |
| `separator` | Row hairlines, button hairline | `#ffffff12` | `#0000001a` | `line` |
| `border` | Field, checkbox and off-switch border (3:1) | `#ffffff5c` | `#00000070` | `line-strong` |
| `label` | Primary text | `#eceff3` | `#14171c` | `text` |
| `label-secondary` | Descriptions, section headers | `#98a2b0` | `#4a5260` | `dim` |
| `label-tertiary` | Placeholders, footers, hints | `#86909f` | `#5c6572` | `faint` |
| `label-on-glass` | Text on regular and thick glass | `#eef1f5` | `#14171c` | `text-on-glass` |
| `label-secondary-on-glass` | Secondary text on glass | `#b8c0cc` | `#4a5260` | `dim-on-glass` |
| `accent` | Prominent fills, indicators, sidebar icons | `#2ee6d6` | `#077066` | same |
| `accent-soft` | Checked toggle button, open trigger | `#2ee6d61f` | `#07706614` | same |
| `on-accent` | Text and glyphs on `accent` | `#041311` | `#ffffff` | same |
| `system-red` | Destructive, error | `#ff5c6c` | `#c0293a` | `danger` |
| `on-system-red` | Text on `system-red` | `#1a0306` | `#ffffff` | `on-danger` |
| `system-orange` | Warning | `#ffb84d` | `#945300` | `warn` |
| `system-green` | Success | `#4cd97b` | `#1b7a3e` | (new) |
| `focus-indicator` | Focus ring | `#2ee6d6` | `#077066` | `focus` |
| `scrollbar-thumb` | Scroll bar thumb | `#ffffff5c` | `#00000070` | same |
| `scrollbar-thumb-hover` | Scroll bar thumb under the pointer | `#ffffff8c` | `#00000099` | same |

Use the accent on fills and indicators (prominent buttons, switch and checkbox "on", slider fill, selection markers,
focus), not as a text colour. The one accent text the kit draws is the toast's Undo link.

### Radius, space, size

Lengths are logical pixels. Both built-ins use the same values. The range is what the loader clamps to.

| Token | Value | Range | Use | v1 |
|---|---|---|---|---|
| `radius.control` | 7 | 0–32 | Regular (28 px) rounded rectangle; other heights scale from it | same |
| `radius.inner` | 6 | 0–24 | Rows, tooltips, inner corners; floor of concentric radii | same |
| `radius.group` | 10 | 0–32 | FormSection, Card, Banner, TabPanel | (new) |
| `radius.surface` | 12 | 0–32 | Popover, menu, select list | same |
| `radius.sheet` | 16 | 0–32 | Sheet, Dialog, overlay inspector and sidebar | (new) |
| `radius.capsule-from` | 34 | 0–999 | A control at least this tall is a capsule. 0: every control is a capsule; 999: none | replaces `radius.pill` |
| `space.xxs` … `space.xxl` | 2, 4, 8, 12, 16, 20, 24 | 0–64 | The 4 px spacing grid | `xxl` was 28 |
| `size.control-mini` | 20 | 16–64 | Mini button | (new) |
| `size.control-small` | 24 | 16–64 | Small button, menu rows | same (was 28) |
| `size.control` | 28 | 16–64 | Regular control height | same (was 32) |
| `size.control-large` | 34 | 16–96 | Large button (a capsule) | (new) |
| `size.control-xl` | 44 | 16–96 | Extra large button (a capsule) | (new) |
| `size.row` | 28 | 16–64 | Sidebar and list rows | same (was 32) |
| `size.form-row` | 40 | 24–96 | FormRow minimum height | (new) |
| `size.titlebar` | 48 | 28–64 | Unified title bar | same (was 44) |
| `size.caption-button` | 46 | 32–64 | Caption button width | same |
| `size.sidebar` | 220 | 120–480 | Sidebar width | (new) |
| `size.icon`, `icon-small`, `icon-large` | 16, 12, 20 | 8–48 | Icon sizes | `icon-large` new |

A control's corner radius is `Theme.radius-for(height)`: a capsule (half the height) from `radius.capsule-from` up, else
`radius.control` scaled to the height (mini 5, small 6, regular 7).

### Type

| Token | Value | Range | v1 |
|---|---|---|---|
| `font.family` | `JetBrainsMono Nerd Font` | text, up to 64 characters | same |
| `font.footnote` | 10 | 8–48 | `font.caption` |
| `font.subheadline` | 11 | 8–48 | `font.small` |
| `font.callout` | 12 | 8–48 | (new) |
| `font.body` | 13 | 8–48 | same |
| `font.title3` | 15 | 8–48 | `font.title` |
| `font.title2` | 17 | 8–48 | (new) |
| `font.title1` | 22 | 8–48 | `font.display` (was 20) |
| `font.large-title` | 26 | 8–48 | (new) |
| `font.weight-regular`, `-medium`, `-semibold`, `-bold` | 400, 500, 600, 700 | 100–900 | `weight-bold` new |
| `font.leading` | 0.93 | 0.7–1.6 | Line height factor of one- and two-line labels (new) |
| `font.leading-loose` | 1.0 | 0.7–1.6 | Line height factor of paragraphs (new) |

The bundled font has Regular, SemiBold and Bold faces; weight 500 renders as Regular. `font.label-tracking` (v1) is gone:
a monospace keeps a zero letter spacing. The render form adds `font.scale` (1.0 to 2.0, the system text size; not a
theme key). The text styles built on these sizes are in [`widgets/type-and-motion.md`](widgets/type-and-motion.md).

### Motion

| Token | Value | Range | Use | v1 |
|---|---|---|---|---|
| `motion.fast` | 120 | 0–2000 ms | Colour and opacity changes | same |
| `motion.normal` | 200 | 0–2000 ms | Knob, thumb, chevron, popover in | was 150 |
| `motion.slow` | 300 | 0–2000 ms | Sheet, alert, sidebar, inspector | same |
| `motion.spring` | `true` | bool | Spatial moves overshoot slightly | (new) |

The easing curves are constants in `motion.slint` (Slint needs number literals for `cubic-bezier`). Nothing animates on
a static screen.

### Focus ring, window material

| Token | Value | Range |
|---|---|---|
| `focus-ring.width` | 2 | 1–4 |
| `focus-ring.offset` | 2 | 0–4 |
| `window-backdrop` | `mica` | `mica`, `mica-alt`, `acrylic`, `none` |

### Glass

Only `glass.slint` reads these. Shared values apply to every level unless the level sets its own.

| Token | What it is |
|---|---|
| `glass.quality` | `full`, `reduced` (no blur, almost opaque tints) or `off` (flat fills, no window material) |
| `glass.legibility.backdrop` | The worst backdrop the floor assumes (Dark: white; Light: black) |
| `glass.legibility.mode` | `enforce` (raise tints to the floor) or `warn` (only report) |
| `glass.noise` | Dither strength, 0–0.08 |
| `glass.rim.*` | `width`, `inner`, `mid`, `end`, `outer` (the outer hairline) |
| `glass.specular.*` | `intensity`, `angle`, `spread`, `back`, `color` |
| `glass.lens.*` | `refraction`, `depth`, `fringe` (reserved for a later lens backend) |
| `glass.shadow.*`, `glass.glow.*` | `color`, `blur`, `offset-y`, `spread` |
| `glass.scrim` | The dimming colour under dialogs, sheets and overlays |
| `glass.scroll-edge` | Height of the scroll-edge fade under the title bar (0: a 1 px `separator` line instead) |
| `glass.levels.<level>.*` | Per level (`regular`, `thick`, `lite`, `clear`, `solid`): `blur`, `tint`, `sheen`, and overrides of `rim`, `specular`, `shadow`, `glow` |

Where each level is used: `lite` on the sidebar, toolbar groups, buttons, cards and segmented tracks; `regular` on
popovers, menus, select lists and toasts; `thick` on sheets, alerts and the overlay inspector; `clear` over media;
`solid` is what `glass.quality: off` draws everywhere.

## Theme files

```json
{
  "$schema": "./schema.json",
  "schema-version": 2,
  "name": "Ocean",
  "mode": "dark",
  "extends": "builtin:liquid-dark",
  "kit": {
    "accent": "#3aa0ff",
    "accent-soft": "#3aa0ff1f",
    "focus-indicator": "#3aa0ff",
    "window-backdrop": "mica-alt",
    "radius": { "capsule-from": 0 },
    "glass": { "levels": { "regular": { "tint": "#0d1a2acc" } } }
  },
  "app": { "hero-a": "#3aa0ff" }
}
```

| Key | Rule |
|---|---|
| `$schema` | Optional. `./schema.json` lets an editor validate the file (the store writes `schema.json` into the theme folder). |
| `schema-version` | Optional. `2` today. Missing or `1`: read through the v1 mapping. Above 2: the theme is broken. |
| `name` | Required. 1 to 64 characters. Shown in pickers. |
| `mode` | Required. `dark` or `light`. Picks the default base and the dark or light window tint. |
| `extends` | Optional. A theme id: `liquid-dark`, `builtin:liquid-dark`, `user:<stem>`, or an app built-in. Default: `builtin:liquid-dark` for dark, `builtin:liquid-light` for light. Up to 4 hops. A cycle or an unknown id breaks the theme. |
| `kit` | Optional. Merged key by key over the base theme's `kit`. Scalars replace. |
| `app` | Optional. Merged over the base's `app`, whose root is the app's registered defaults. |

Loading rules:

- A JSON syntax error, a missing `name` or `mode`, a bad `extends` or a newer `schema-version` is an **error**: the theme
  is listed as broken and cannot be selected.
- An unknown key, a value of the wrong type, a bad colour or an out-of-range number is a **warning**: the key is
  ignored, the value falls back to the base, or the number is clamped. The theme loads.
- A v1 file read through the mapping gets one **info** note. It counts as healthy.
- A theme is data only: no includes, paths, URLs, images or fonts from disk. `font.family` is a family name.

`ThemeStore::themes()` lists every theme with its `ThemeStatus` (`Ok`, `Warnings(n)`, `Broken(n)`);
`ThemeStore::diagnostics(&id)` gives each problem with its JSON path.

### Schema versions

Version 2 (the HIG redesign) renamed 18 tokens, added 21 and removed 2. A file without `schema-version`, or with `1`, is
read through the mapping:

- every v1 name is read under its v2 name (the tables above, and [`upgrade-notes.md`](upgrade-notes.md));
- `radius.pill: true` becomes `radius.capsule-from: 0`, `false` becomes `999`;
- `font.label-tracking` is dropped;
- the theme gets one info note ("N keys read under the schema-version 2 names …; saving in the theme editor writes
  schema-version 2") and stays `Ok`. A v1 file that uses no renamed key loads silently.

In a file that says `schema-version: 2`, a v1 key is still read, with a deprecation warning. When both the v1 and the v2
key are set, the v2 key wins and the v1 key is ignored with a warning. The theme editor always saves version 2.

## The theme folder and live reload

With the `theme-files` feature (`ThemeStoreConfig::new(app_id)` defaults):

| What | Where |
|---|---|
| User themes | `%APPDATA%\<app-id>\themes\*.json`. Up to 64 files, each up to 256 KiB. Only regular files (no links). `schema.json` is reserved. |
| Theme ids | `user:<file stem, lowercased>`. A user file never shadows a built-in. |
| Persisted selection | `%APPDATA%\<app-id>\nuk\theme.json`, written atomically on an explicit `select()` only, never on a fallback. |
| App id | `^[A-Za-z0-9._-]{1,64}$` (`ThemeStore::new` refuses anything else). |

`ThemeStoreConfig` options: `user_dir(UserDir::AppData | Custom(path) | None)`, `persist(Persist::KitFile | None)`,
`new_file_policy(NewFilePolicy::ListOnly | Select)`, `default_theme(id)`, `app_defaults(..)`, `builtin_theme(..)`.

**Startup.** The persisted theme if it loads, else `default_theme` (default `builtin:liquid-dark`). When the persisted
theme is broken or gone the store sends `ThemeEvent::Fallback`; a listener registered after `ThemeStore::new` asks for
it with `store.startup_fallback()`.

**Switching.** `store.select(&id)` applies the theme to every attached window on the UI thread, then persists it. It is
all or nothing: a broken or unknown theme changes nothing and returns an error. `ThemeEvent::Applied` reports the time
the apply took.

**Live reload** (feature `theme-watch`). `let _guard = store.watch()?;` after `Platform::init()`. A worker thread reads,
hashes and parses changed files; the UI thread merges them.

- Changes are delivered 150 ms after the last file event, and 1 s after the first one at the latest.
- A changed file that still loads re-applies at once.
- A file that breaks while selected keeps its last good tokens on screen (no flash while an editor saves half a file);
  it is listed as broken.
- A deleted selected file falls back to the default theme.
- A new file is listed (`NewFilePolicy::ListOnly`, the default) or selected (`Select`, if it is not broken).
- A file still locked by an editor is retried.
- Dropping the guard stops the watcher.

`store.reload()` rescans the folder by hand. `store.add_theme_json(stem, json)` adds a theme from a string without a
file (it is never persisted).

## Contrast floors

The kit keeps WCAG AA for text (4.5:1) and UI parts and focus (3:1). Two floors in the resolver enforce it at run time;
a table of required pairs checks the themes.

**Glass legibility floor.** For the `regular`, `thick` and `clear` levels, the resolver finds the lowest tint alpha from
which `label-on-glass` and `label-secondary-on-glass` reach 4.5:1 and `focus-indicator` reaches 3:1 over
`glass.legibility.backdrop` (white behind dark themes, black behind light ones), at that alpha and at every higher one.
With `glass.legibility.mode: enforce` (the built-ins) a tint below the floor is raised to it; with `warn` it is only
reported (`Resolved::legibility`). The built-in tints are above their floors, so they draw unchanged.

**Page floor.** The page (`window-background` over the window material) has a floor by material:

| Material | Floor |
|---|---|
| `none` | `window-background` is drawn opaque, always. |
| `mica` | No floor. Pairs are judged over three reference Mica colours per mode (typical, darkest, lightest). |
| `mica-alt` | The lowest `window-background` alpha at which every required page pair passes over Mica Alt's references. Liquid Dark: 121 (its own 128 is above). Liquid Light: 183. |
| `acrylic` | The same search over the worst desktop behind the blur (white for dark themes, black for light). Liquid Dark: 237. Liquid Light: 243. |

`enforce` raises the alpha to the floor; `warn` reports it (`Resolved::page`). On Acrylic the scroll edge is a hard
1 px line, because the desktop has no stable colour to fade from.

**Required pairs.** `nuk::theme::contrast::check(&kit, mode)` evaluates 57 pairs (49 required, 8 advisory): text pairs
(`T1`–`T26`), glass pairs (`G1`–`G5`), UI pairs (`U1`–`U18`) and advisory ones (`A1`–`A8`). Each result has the typical
and worst ratio over the material's references and a pass flag. Both built-ins pass every required pair for every
material (test `builtins_meet_contrast_floors`). The theme editor's Check pane shows the same table for the theme being
edited. A few rules the table encodes:

- The accent is not body text on a selection: selected rows keep `label` text and put the accent on the icon.
- The switch "on" state is the filled track; the "off" state is the `border` ring. No state relies on colour alone.
- `contrast::ratio(a, b)` and `contrast::over(top, under)` are public for an app's own pairs (the template's test checks
  the hero band text this way).

## Window material

`window-backdrop` picks the system material behind the window: `mica`, `mica-alt`, `acrylic` or `none`. It needs
`nuk-shell` with `chrome`:

```rust
let chrome = nuk_shell::chrome::Chrome::install(&ui, ChromeOptions::default());
chrome.follow_theme(&store);
```

`follow_theme` sets the backdrop, the dark or light tint and the caption metrics from the theme now and on every
`Applied` and `Previewed` event, so a theme switch or the editor's live preview changes the material at once.

- `glass.quality: off` has no material (the page is opaque).
- If `Platform::init` could not get Direct3D 12, a transparent window would show black: the chrome draws no backdrop
  and the store composes every page opaque (`ThemeStore::set_effective_backdrop`).
- An inactive window shows Mica's flat fallback colour; the page floors are computed for that and for the active range.

## Glass quality and system overrides

The effective glass quality is the lowest of three:

1. the theme's `glass.quality`;
2. the app's ceiling, `store.set_glass_quality(GlassQuality::Reduced)` (for a "Glass effects" setting);
3. the system override: `transparency: false` means `off`.

`SystemOverrides` (start from `SystemOverrides::default()` and change fields; it is `#[non_exhaustive]`):

| Field | Default | Effect |
|---|---|---|
| `transparency` | `true` | `false`: glass `off`, no window material |
| `animations` | `true` | `false`: `motion.*` become 0 and `motion.spring` false |
| `text_scale_percent` | `100` | Content text scales by `percent / 100`, capped at 2.0 |
| `high_contrast` | `false` | Stored, no effect yet |

```rust
let mut o = store.system_overrides();
o.animations = false;
store.set_system_overrides(o);
```

`nuk_shell::appearance::follow_system_appearance(&store)` (feature `system-appearance`; the gallery and the app template
call it) keeps `text_scale_percent`, `transparency` and `animations` in step with Windows, now and on every change, so
Settings › Personalization › Colors › Transparency effects and Settings › Accessibility › Visual effects › Animation
effects take effect in a running app: the glass turns `off`, the chrome drops the window material (the `Applied` event
reaches `follow_theme`), the motion tokens become 0. See [`shell.md`](shell.md#system-appearance-system-appearance). An app
without the feature reads the settings itself and calls `set_system_overrides` as above.

## The theme editor

The editor is a kit widget (`ThemeEditor` in `@nuk/theme-editor.slint`) driven by a Rust model
(`nuk::theme::edit::ThemeEditor`, feature `theme-edit`). It needs a user theme folder (`UserDir::AppData` or `Custom`).
Wiring, properties and keys: [`widgets/theme-editor.md`](widgets/theme-editor.md).

What it does:

- Lists the built-ins (read-only, with a lock) and the user themes (with their problems). **Duplicate** makes an editable
  copy that `extends` the original.
- Shows every token of the open theme as a row in a pane: Colours, Glass, Layout, Type, Motion, App (when the app has
  tokens), Check (the contrast table) and Issues (the diagnostics). Rows show whether a value is inherited or
  overridden, and reset to the base.
- Undo and redo every edit. **Live Preview** shows the draft in every window that follows the selection, chrome
  included, without selecting or persisting it.
- **Save** writes only what differs from the base, as `schema-version: 2`, atomically, and hands the result to the store
  so the watcher's echo changes nothing. A rename renames the file and updates the `extends` of the themes that depend on
  it. **Delete** asks first. **Use This Theme** selects it.
- Notices when the open file changes on disk: a clean draft reloads, a dirty one asks.

## App tokens and app themes

### App tokens

An app declares its own tokens in Slint and gets them from the same theme files:

```slint
// ui/app-tokens.slint
@rust-attr(derive(nuk::__private::serde::Deserialize))
@rust-attr(serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields))
export struct AppTokens { hero-a: color, hero-b: color, on-hero: color }

export global AppTheme {
    in property <AppTokens> t: { hero-a: #2ee6d6, hero-b: #8a6dff, on-hero: #0b0d10 };
}
```

```slint
// ui/app.slint
export { AppTheme, AppTokens } from "app-tokens.slint";
```

```rust
mod ui {
    slint::include_modules!();
    nuk::glue!(AppWindow, app = AppTheme: AppTokens);
}

let cfg = ThemeStoreConfig::new(app_id)
    .app_defaults("dark", include_str!("../themes/app-dark.json"))     // { "hero-a": "#2ee6d6", ... }
    .app_defaults("light", include_str!("../themes/app-light.json"));
```

- `app_defaults(tag, json)`: `tag` is `"dark"`, `"light"` or a kit built-in id. Later calls win per key.
- A theme file overrides app tokens in its `app` object. An `app` key that does not fit the Slint struct is a warning
  and falls back to the default.
- In the `app` section a string that is a colour literal becomes a colour; anything else keeps its JSON type. Lengths
  are numbers of logical pixels.
- `store.app_tokens::<MyRustStruct>()` reads them in Rust, if the app needs them there.
- Keep a test that the default files fit the struct (the template's `app_token_files_match_the_struct`).

### App built-in themes

```rust
let cfg = ThemeStoreConfig::new(app_id)
    .builtin_theme("my-app-dark", include_str!("../themes/brand-dark.json"))
    .builtin_theme("my-app-light", include_str!("../themes/brand-light.json"))
    .default_theme("builtin:my-app-dark");
```

An app built-in is an ordinary theme file that `extends` `builtin:liquid-dark` or `builtin:liquid-light` and loads
without a warning (a v1 file is fine: its info note is not a warning). The stem matches `^[a-z0-9-]{1,48}$` and is not a
kit built-in's. Otherwise `ThemeStore::new` fails with `StoreError::Builtin`. App built-ins are listed after the kit's,
persisted like them, may be the default, may be extended by user themes, and open read-only in the editor. App token
defaults stay keyed by `dark`, `light` or the kit built-in an app theme extends.

## Reading tokens in Slint

```slint
import { Theme } from "@nuk/tokens.slint";

Rectangle {
    background: Theme.t.grouped-background;
    border-radius: Theme.t.radius.group;
    Text { text: "Hello"; color: Theme.t.label; font-size: Theme.t.font.body; }
}
```

- `Theme.t` is the resolved render form: floors applied, glass levels flattened, `font.scale` and `glass.page` added.
- `Theme.radius-for(h)` gives the corner radius of a control `h` tall.
- Read `Theme.t.glass.*` only through `GlassSurface`. Put content inside a `GlassSurface`; do not draw rims, tints, blur
  or shadows yourself, so a later glass backend can replace the drawing.
- For content text that should follow the system text size, use `KitText` (see
  [`widgets/type-and-motion.md`](widgets/type-and-motion.md)).
