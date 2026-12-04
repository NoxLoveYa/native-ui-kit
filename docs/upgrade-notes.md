# Upgrade notes

## v0.1.0

The first tagged release. It is the kit after the HIG redesign ("v2" in the design documents); no earlier version was
tagged.

### Tested with

| Component | Version |
|---|---|
| Rust | 1.100.1 (`rust-toolchain.toml`; crates declare `rust-version = "1.100"`) |
| Slint | 1.19.1, pinned with `=1.19.1` (`slint`, `slint-build`) |
| Renderer | femtovg-wgpu on wgpu 30 (30.0.2), Direct3D 12 |
| winit | 0.30.13 (through Slint's `unstable-winit-030`) |
| `windows` crate | 0.62 (0.62.2) |
| `rfd` | 0.18 (feature `dialogs`) |
| `notify` | 9 (feature `theme-watch`) |
| cargo-generate | 0.26.0 (the template) |
| OS | Windows 11 |

An app must use the same Slint version as the kit: two Slint versions in one build do not mix.

### Tag policy

- Releases are git tags `vX.Y.Z` on `https://github.com/NoxLoveYa/native-ui-kit`. The crates are not published to
  crates.io.
- Apps pin a tag in `Cargo.toml` (`tag = "v0.1.0"`). A tag never moves. Moving to a new release is an edit of the three
  dependency lines (`nuk`, `nuk-shell`, `nuk-build`).
- Before 1.0, a minor version (`v0.2.0`) may break APIs and theme files; a patch version (`v0.1.1`) does not. Each
  release adds a section here with its breaking changes and what to do.
- A Slint upgrade is always a release of its own, with its own section here.
- To work against an unreleased kit, keep the tag in `Cargo.toml` and use a `[patch."https://github.com/NoxLoveYa/native-ui-kit"]`
  section in `.cargo/config.toml` that points at a local checkout (see the README, "Versioning").

### Theme files: the v1 → v2 token rename

Theme files have `schema-version: 2`. Version 2 renamed the colour roles to Apple's HIG names and renamed four type
sizes. **Old files keep loading**: a file with `schema-version: 1`, or without the key, is read through the mapping
below and gets one info note in its diagnostics. The theme editor saves every file it writes as version 2. To convert a
file by hand, rename the keys and set `"schema-version": 2`.

| v1 key (in `kit`) | v2 key |
|---|---|
| `bg` | `window-background` |
| `surface` | `grouped-background` |
| `field` | `text-background` |
| `line` | `separator` |
| `line-strong` | `border` |
| `text` | `label` |
| `dim` | `label-secondary` |
| `faint` | `label-tertiary` |
| `text-on-glass` | `label-on-glass` |
| `dim-on-glass` | `label-secondary-on-glass` |
| `danger` | `system-red` |
| `on-danger` | `on-system-red` |
| `warn` | `system-orange` |
| `focus` | `focus-indicator` |
| `font.caption` | `font.footnote` |
| `font.small` | `font.subheadline` |
| `font.title` | `font.title3` |
| `font.display` | `font.title1` |

Removed:

| v1 key | What happens to it |
|---|---|
| `radius.pill` | `true` becomes `radius.capsule-from: 0` (every control a capsule); `false` becomes `999` (none). |
| `font.label-tracking` | Dropped (the uppercase labels it served are gone). |

New in v2: `fill`, `selected-content-background`, `knob`, `system-green`, `radius.group`, `radius.sheet`,
`radius.capsule-from`, `size.control-mini`, `size.control-large`, `size.control-xl`, `size.form-row`, `size.sidebar`,
`size.icon-large`, `font.callout`, `font.title2`, `font.large-title`, `font.weight-bold`, `font.leading`,
`font.leading-loose`, `motion.spring`, `glass.scroll-edge`. A v1 file gets them from its base theme.

Every other key kept its name. The rules when names mix:

- In a v2 file, a v1 key is still read, with a deprecation warning.
- When a file sets both names, the v2 key wins and the v1 key is ignored with a warning.
- `ThemeStoreConfig::builtin_theme` accepts a v1 file (the info note is not a warning). A v1 key in a built-in theme that
  declares `schema-version: 2` is a warning, and `ThemeStore::new` fails on it (a built-in theme must load without a
  warning): rename the key, or leave the file at version 1.

### Values that changed

Themes that set these keep their own values; themes that inherit them get the new ones.

| Key | Before | v0.1.0 |
|---|---|---|
| `size.control` | 32 | 28 |
| `size.control-small` | 28 | 24 |
| `size.row` | 32 | 28 |
| `size.titlebar` | 44 | 48 |
| `space.xxl` | 28 | 24 |
| `font.title1` (`display`) | 20 | 22 |
| `motion.normal` | 150 | 200 |
| `radius.control` | 10 | 7 |
| `radius.surface` | 14 | 12 |
| `grouped-background` (Dark / Light) | `#ffffff09` / `#ffffff59` | `#ffffff0d` / `#ffffffcc` |

### Slint code that read tokens

- `Theme.t.<v1 name>` no longer exists: use the v2 name (`Theme.t.text` → `Theme.t.label`, and so on, the table above).
- `Theme.t.radius.pill` and `Theme.t.font.label-tracking` are gone. Use `Theme.radius-for(height)` for a control's corner.
- New helpers: `KitText` and `TextStyle` (`@nuk/type.slint`), `Motion` (`@nuk/motion.slint`), `ButtonMetrics`
  (`@nuk/button.slint`).

### Rust API

- `SystemOverrides` gained `text_scale_percent` and is `#[non_exhaustive]`: build it from `SystemOverrides::default()`
  and set fields, or read `store.system_overrides()` and change one.
- `Severity` gained `Info` and is `#[non_exhaustive]`: match it with a `_` arm.
- `nuk_shell::appearance::follow_system_appearance(&store)` follows the Windows text size, Transparency effects and
  Animation effects live. An app that called `follow_text_scale` (text size only) can switch to it; `follow_text_scale`
  stays. The guard type is now `AppearanceWatch` (`TextScaleWatch` is only the guard of the low-level `watch_text_scale`).

### Widget defaults that changed

| Widget | Change | Old behaviour |
|---|---|---|
| Card | The disclosure chevron sits at the leading edge (`chevron-start: true`). | `chevron-start: false` |
| Dialog | Alert layout, 300 px wide; `initial-focus: auto` (the primary button, or Cancel when it is destructive). | `panel-width: 460px`, `initial-focus: DialogFocus.cancel` |
| Drawer | 300 px wide, inspector look. | `panel-width: 460px` |
| ToggleRow | A form row: no background or hover fill. Put it in a `FormSection`, `first: true` on the first row. | — |
| Segmented | Equal-width segments; the checked label is no longer accent. | `equal-width: false` |
| Select | Pop-up button look; rows 24 px. | — |
| Menu | Rows 24 px, sentence-case headings, accent highlight; `min-panel-width` 280. | `min-panel-width: 320px` |
| ProgressBar | `bar-height` 6. | `bar-height: 4px` |

### Generated apps

An app made from an earlier template is not updated in place. `templates/README.md` ("v1 → v2") lists the six files that
changed and what changed in each. The simplest path is to generate a new app and move your pages over.
