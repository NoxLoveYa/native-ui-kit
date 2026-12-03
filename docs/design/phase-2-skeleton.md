# Phase 2: the kit skeleton (build spec)

Status: design, December 2, 2026. Nothing here is built. A dev builds Phase 2 from this file, in the work packages of section 12.

Inputs:

- `<workspace>\native-ui-kit-design\DESIGN.md`: all of it, mainly §3, §4a–4d, and risks R1, R6 and R7.
- `docs\design\liquid-glass.md`: the token shape (§3) and the `GlassSurface` contract (§1.5), including the owner decisions at its top.
- `spikes\README.md` and `spikes\slint-preview\Cargo.toml` (spike S-A).
- Read only: Better-Mic `TitleBar.tsx`, `Popover.tsx`, `Toast.tsx`, `src-tauri\Cargo.toml`, `tauri.conf.json`, and the `:root` block of `styles.css`.
- Local sources in `%USERPROFILE%\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\`: `slint-1.19.1`, `slint-build-1.19.1`, `i-slint-core-1.19.1`, `i-slint-compiler-1.19.1`, `i-slint-backend-winit-1.19.1`, `i-slint-backend-selector-1.19.1`, `i-slint-backend-testing-1.19.1`, `i-slint-renderer-skia-1.19.1`, `i-slint-renderer-femtovg-1.19.1`, `winit-0.30.13`, `wgpu-hal-30.0.2`, `wgpu-types-30.0.2`, `rfd-0.18.0`, `auto-launch-0.6.0`.

Claim marks as in DESIGN.md:

- **[V]**: checked in the named local source, or on crates.io, docs.rs or Microsoft Learn, on 2026-12-02.
- **[V-3p]**: checked against a third-party source.
- **[U]**: unverified. The work package that first depends on the claim must confirm it.

## 0. Owner decisions applied

2026-12-03: Skia dropped; femtovg-wgpu is the only renderer.

These decisions override DESIGN.md and liquid-glass.md wherever the documents disagree.

| Decision | Effect in this spec |
|---|---|
| No Neon theme | Two built-in themes only: `liquid-dark` (default) and `liquid-light`. The Neon-only tokens are dropped: `accent-glow`, `toast-accent-edge` and the `warn` legibility mode default. `glass.glow` stays in the schema for user themes. |
| Default renderer femtovg-wgpu (S-A passed every row; Skia failed private bytes) | `nuk` default feature = `renderer-femtovg-wgpu`. ~~`renderer-skia` is opt-in.~~ Skia was dropped on 2026-12-03: there is no `renderer-skia` feature. |
| Mica for the Liquid themes | `window-backdrop: "mica"` in both theme files. `nuk-shell` `chrome` applies it. |
| 14 px corners, capsule buttons | `radius.surface = 14`, `radius.pill = true`. Window corners are DWM's own (`DWMWCP_ROUND`, about 8 px); DWM cannot draw 14 px window corners [V winit `CornerPreference`]. |
| Refraction later (opt-in `nuk-glass`; a Slint fork later) | Glass is drawn **only** inside `ui/glass.slint` (`GlassSurface`). Lens tokens are Rust-only. See 8.3 for the rules that keep the implementation swappable. |
| Earlier decisions in the brief | Slint `~1.19` (lock 1.19.1); Rust 1.100.1; Windows 11 only; MIT OR Apache-2.0; git-tag dependency; `windows` 0.62 only; JSON themes with `kit` and `app` sections, user folder, live switch; `nuk::glue!`; per-file imports; `links = "nuk"`. |

---

## 1. Recommendation (what Phase 2 builds)

1. **Workspace with 5 members:** `crates/nuk`, `crates/nuk-build`, `crates/nuk-shell`, `gallery` (bin `nuk-gallery`) and `tests` (`nuk-tests`, test-only). `spikes/` stays outside the workspace.
2. **Tokens:** hand-written Rust types in `nuk` (file form, with Rust-only keys) and hand-written Slint structs in `ui/tokens.slint` (render form, no Rust-only keys). They are joined **by name, through serde**. `tokens.slint` puts `@rust-attr(derive(Deserialize))` on its structs, so the struct that Slint generates in the app crate deserializes straight from the JSON value that `nuk` builds. Unknown and missing fields are hard errors at that step (`deny_unknown_fields`). So drift between Rust and Slint fails the parity test by field name, and swapped fields cannot happen. [V: `@rust-attr` before `export struct`, `i-slint-compiler-1.19.1/parser/document.rs:56-82`; `slint::Color` serde, `i-slint-core-1.19.1/graphics/color.rs:59`.]
3. **`ThemeStore` is not generic.** It holds JSON values and typed `KitTokens`. App tokens reach the app's own Slint struct through the same serde path, so the app writes no Rust struct for them. This replaces DESIGN §4c's `ThemeStore<A: AppTokensTrait>`.
4. **`nuk::glue!(AppWindow)`** is about 25 lines of expansion: `impl nuk::theme::ThemeTarget` with two `from_value` calls. No field lists.
5. **`nuk-shell` choices:**
   - Tray: **Slint `SystemTrayIcon`** (`Shell_NotifyIconW`, handles `TaskbarCreated`) [V]. Not the `tray-icon` crate.
   - Autostart: **own code on the `HKCU\…\Run` registry key with `windows` 0.62**, with the same semantics as `auto-launch` 0.6 (used by the Tauri plugin), including `StartupApproved\Run` [V]. No extra crate.
   - Single instance: a **named mutex plus a named pipe** that carries the second instance's arguments.
   - Dialogs: **`rfd` 0.18 async**, with the parent window set.
   - Chrome: Slint's own `no-frame`, `resize-border-width` and `WindowMoveArea` [V], plus a small Win32 subclass that only answers `HTMAXBUTTON` for snap layouts. winit sets the DWM backdrop, corners and shadow.
6. **Renderer and GPU:** `nuk::platform::Platform::init()` selects winit + femtovg-wgpu + `require_d3d()`. Slint 1.19.1 then makes a DirectComposition swapchain (`DxgiFromVisual`), the only DX12 swapchain kind with alpha, which Mica needs [V `i-slint-core-1.19.1/graphics/wgpu_30.rs:19-27`, `wgpu-hal-30.0.2/src/dx12/adapter.rs:1363-1375`].

---

## 2. Requirements and constraints found

| # | Requirement | Source |
|---|---|---|
| Q1 | An app that does not use a family must not compile it. Features and crates follow §3a. `nuk` has no default features except the renderer. All `nuk-shell` features are off by default. | Brief; DESIGN §3a |
| Q2 | Thin generics only (§3a rule 2): generic entry points wrap non-generic inner functions. | DESIGN §3a |
| Q3 | `.slint` sources are shipped from `crates/nuk/ui` through `links = "nuk"` / `DEP_NUK_UI_DIR`. Import per file. No barrel file. | Brief; DESIGN §3b, §4a |
| Q4 | Theme files are untrusted input. A user may drop any file into the folder. | Brief (users drop files) |
| Q5 | Live theme switch in ≤ 100 ms, no restart. | DESIGN §6.3 S-B row; liquid-glass G13 |
| Q6 | Keyboard and screen reader: caption buttons are named and invocable through UIA (DESIGN S-B Narrator item 8). | DESIGN §6.3 |
| Q7 | Snap layouts: the maximize button answers `WM_NCHITTEST` with `HTMAXBUTTON`. Apps should allow a minimum width of 500 epx or less, or snap zones fail. | [V] [Microsoft Learn, snap layouts](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu) |
| Q8 | Done = `cargo build --workspace` and `cargo test --workspace` pass with no warnings in kit crates; the gallery runs; dropping a theme file into the folder switches the look live. | Brief |
| C1 | `unstable-winit-030` only in `nuk-shell/chrome`. `unstable-wgpu-30` and the WGSL shim line (`wgpu = { version = "30", default-features = false, features = ["wgsl"] }`) only in `nuk-video` / `nuk-glass` (later phases). Phase 2 compiles no WGSL, so no crate in Phase 2 carries the shim. | Brief; spikes README |
| C2 | The `windows` crate is 0.62 only. Slint 1.19.1 itself already uses `windows` 0.62 on Windows [V `i-slint-core-1.19.1/Cargo.toml:490`], so `nuk-shell` adds modules, not a second crate. `rfd` uses `windows-sys` 0.61, which is a different crate and allowed. | Brief |

---

## 3. Workspace and crate tree

```
native-ui-kit/
├─ Cargo.toml                    workspace (3.1)
├─ Cargo.lock                    committed (gallery and tests are reproducible)
├─ rust-toolchain.toml           [toolchain] channel = "1.100.1"
├─ slint-project.json            {"edition":"1.19","main":"gallery/ui/gallery.slint",
│                                 "library-paths":{"nuk":"crates/nuk/ui","app":"gallery/ui"}}   (LSP and live preview only)
├─ LICENSE-MIT  LICENSE-APACHE
├─ crates/
│  ├─ nuk/
│  │  ├─ Cargo.toml  build.rs    links = "nuk"; build.rs prints cargo::metadata=ui_dir=<abs>/ui
│  │  ├─ themes/                 schema.json, liquid-dark.json, liquid-light.json   (inside the crate: include_str! and `cargo vendor` work)
│  │  ├─ src/
│  │  │  ├─ lib.rs               re-exports, `glue!`, `__private`
│  │  │  ├─ platform.rs          Platform (backend + renderer + D3D selection)
│  │  │  └─ theme/
│  │  │     ├─ mod.rs            ThemeStore, ThemeTarget, ids, events
│  │  │     ├─ tokens.rs         KitTokens (file form), SlintKit (render form), Rgba
│  │  │     ├─ parse.rs          merge, unknown-key walk, ranges, normalize, diagnostics
│  │  │     ├─ resolve.rs        KitTokens + overrides → SlintKit (Phase 2: identity + level normalization)
│  │  │     ├─ files.rs          (feature theme-files) discovery, size caps, persisted selection
│  │  │     └─ watch.rs          (feature theme-watch) notify + debounce
│  │  └─ ui/                     tokens.slint, glass.slint, chrome.slint, title-bar.slint (Phase 2 only)
│  ├─ nuk-build/  Cargo.toml  src/lib.rs
│  └─ nuk-shell/
│     ├─ Cargo.toml
│     └─ src/ lib.rs  window.rs  tray.rs  autostart.rs  single_instance.rs  dialogs.rs
│                 chrome/{mod.rs, hit_test.rs, subclass.rs, dwm.rs}
├─ gallery/
│  ├─ Cargo.toml  build.rs
│  ├─ src/ main.rs  app.rs  pages.rs  shell.rs
│  ├─ ui/ gallery.slint  tray.slint  app-tokens.slint  parts/*.slint  pages/*.slint  assets/app.png
│  └─ themes-sample/ ocean.json  broken.json
├─ tests/                        package nuk-tests (test-only)
│  ├─ Cargo.toml  build.rs  src/lib.rs  ui/probe.slint  tests/slint.rs (harness = false)
├─ spikes/                       unchanged; each spike keeps its own empty [workspace]
└─ docs/design/
```

**Deviation from DESIGN §4a:** the theme files move from the repo root `themes/` to `crates/nuk/themes/`. Reason: `include_str!` paths outside the crate break when an app vendors its dependencies (`cargo vendor` copies only the package directory) [U for git dependencies; true for `cargo package`]. DESIGN §7 open question 7 (offline builds) makes vendoring likely. The "window.rs in nuk" from §4a moves to `nuk-shell` (`chrome`), and `toast.rs` / `focus.rs` come in Phase 3.

### 3.1 Root `Cargo.toml`

```toml
[workspace]
resolver = "3"
members = ["crates/nuk", "crates/nuk-build", "crates/nuk-shell", "gallery", "tests"]
exclude = ["spikes"]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.100"
license = "MIT OR Apache-2.0"
publish = false

[workspace.dependencies]
nuk        = { path = "crates/nuk", default-features = false }
nuk-build  = { path = "crates/nuk-build" }
nuk-shell  = { path = "crates/nuk-shell" }
slint      = { version = "~1.19", default-features = false, features = ["std", "compat-1-18"] }
slint-build = "~1.19"
i-slint-backend-testing = "~1.19"     # tests only; internal Slint crate, pinned to the same 1.19.x by the lock file
serde      = { version = "1", features = ["derive"] }
serde_json = "1"
serde_path_to_error = "0.1"
notify     = "9"
windows    = "0.62"
raw-window-handle = "0.6"
rfd        = { version = "0.18", default-features = false }
tempfile   = "3"

[workspace.lints.rust]
missing_docs = "warn"
unreachable_pub = "warn"
unsafe_op_in_unsafe_fn = "deny"

[workspace.lints.clippy]
undocumented_unsafe_blocks = "warn"

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true
panic = "unwind"
```

Versions: `serde` 1.0.229, `serde_json` 1.0.154, `notify` 9.0.0, `rfd` 0.18.0 (latest, 2026-11-07), `raw-window-handle` 0.6.2, `slint` / `i-slint-backend-testing` 1.19.1 are the latest stable on crates.io [V crates.io API 2026-12-02]. `windows` is at 0.101 upstream; the kit stays on 0.62 by decision.

### 3.2 `crates/nuk/Cargo.toml`

```toml
[package]
name = "nuk"
description = "native-ui-kit core: design tokens, theme store, platform setup and the kit's .slint sources"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true
links = "nuk"
build = "build.rs"

[features]
default = ["renderer-femtovg-wgpu"]
renderer-femtovg-wgpu = ["slint/renderer-femtovg-wgpu"]
theme-files = []                          # user theme folder, persisted selection (std::fs only)
theme-watch = ["theme-files", "dep:notify"]

[dependencies]
slint = { workspace = true, features = ["backend-winit", "accessibility", "serde"] }
serde = { workspace = true }
serde_json = { workspace = true }
serde_path_to_error = { workspace = true }
notify = { workspace = true, optional = true }

[dev-dependencies]
tempfile = { workspace = true }

[lints]
workspace = true
```

`build.rs`:

```rust
fn main() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("ui");
    println!("cargo::metadata=ui_dir={}", dir.display());   // → DEP_NUK_UI_DIR in direct dependents' build scripts
    println!("cargo::rerun-if-changed=build.rs");
}
```

- `serde_json` is not optional: the built-in themes are JSON through `include_str!` (decision), so JSON parsing is always compiled. `theme-files` only adds the disk code, and `theme-watch` adds `notify`.
- A crate with `links` must have a build script and must be unique in the dependency graph. Apps get one `nuk` only, which is the intent.
- Apps that depend on `nuk` with default features get femtovg-wgpu. Skia was dropped (2026-12-03): there is no `renderer-skia` feature, no `Renderer` enum and no `NUK_RENDERER` variable.

### 3.3 `crates/nuk-build/Cargo.toml`

```toml
[package]
name = "nuk-build"
description = "Build-script helper: compiles an app's .slint files with the @nuk and @app libraries"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
slint-build = { workspace = true }

[lints]
workspace = true
```

### 3.4 `crates/nuk-shell/Cargo.toml`

```toml
[package]
name = "nuk-shell"
description = "Windows platform services for nuk apps: window chrome, tray, autostart, single instance, dialogs"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[features]
default = []
chrome = [
  "slint/unstable-winit-030", "dep:raw-window-handle", "dep:windows",
  "windows/Win32_Foundation", "windows/Win32_Graphics_Dwm", "windows/Win32_Graphics_Gdi",
  "windows/Win32_UI_Controls", "windows/Win32_UI_HiDpi", "windows/Win32_UI_Input_KeyboardAndMouse",
  "windows/Win32_UI_Shell", "windows/Win32_UI_WindowsAndMessaging",
]
tray = ["slint/system-tray"]
autostart = ["dep:windows", "windows/Win32_Foundation", "windows/Win32_System_Registry"]
single-instance = [
  "dep:windows", "windows/Win32_Foundation", "windows/Win32_Security", "windows/Win32_Storage_FileSystem",
  "windows/Win32_System_Pipes", "windows/Win32_System_RemoteDesktop", "windows/Win32_System_Threading",
  "windows/Win32_UI_WindowsAndMessaging",
]
dialogs = ["dep:rfd", "slint/raw-window-handle-06"]

[dependencies]
nuk = { workspace = true }                       # default-features = false: no renderer forced
slint = { workspace = true, features = ["backend-winit"] }
windows = { workspace = true, optional = true }
raw-window-handle = { workspace = true, optional = true }
rfd = { workspace = true, optional = true }

[lints]
workspace = true
```

- `slint/system-tray` and `slint/raw-window-handle-06` exist in 1.19.1 [V `slint-1.19.1/Cargo.toml.orig:91,97`]. `unstable-winit-030` implies `backend-winit` [V same file:309].
- `nuk-shell` is the only kit crate with `unsafe`. Every `unsafe` block has a `// SAFETY:` comment (`undocumented_unsafe_blocks`).

### 3.5 `gallery/Cargo.toml`

```toml
[package]
name = "nuk-gallery"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[features]
default = ["renderer-femtovg-wgpu"]
renderer-femtovg-wgpu = ["nuk/renderer-femtovg-wgpu"]

[dependencies]
nuk = { workspace = true, features = ["theme-files", "theme-watch"] }
nuk-shell = { workspace = true, features = ["chrome", "tray", "autostart", "single-instance", "dialogs"] }
slint = { workspace = true, features = ["backend-winit", "accessibility"] }
serde_json = { workspace = true }

[build-dependencies]
nuk-build = { workspace = true }

[lints]
workspace = true
```

`src/main.rs` starts with `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`. The generated Slint module is included as `mod ui { #![allow(missing_docs, unreachable_pub, clippy::all)] slint::include_modules!(); }`, because generated code must not trip the workspace lints.

### 3.6 `tests/Cargo.toml`

```toml
[package]
name = "nuk-tests"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
nuk = { workspace = true }
slint = { workspace = true }
serde_json = { workspace = true }

[dev-dependencies]
i-slint-backend-testing = { workspace = true }

[build-dependencies]
nuk-build = { workspace = true }

[[test]]
name = "slint"
path = "tests/slint.rs"
harness = false          # one thread, one Slint platform; prints PASS/FAIL per check and exits 1 on failure

[lints]
workspace = true
```

---

## 4. Tokens

### 4.1 Rules

- **Units in JSON:** lengths are logical px numbers. Durations are integer milliseconds. Angles are degrees (CSS conic convention: 0 = top, clockwise). Intensities run 0–1. Colours are strings `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, case-insensitive.
- **Two forms.** The *file form* (`nuk::theme::KitTokens`) has every key, including the Rust-only ones. The *render form* (`SlintKit` in Rust, `KitTokens` in `tokens.slint`) has only what widgets read, with levels resolved.
- **Rust-only keys** (never in `tokens.slint`): `window-backdrop` (read by `nuk-shell` chrome), `glass.quality`, `glass.legibility.*` (resolver inputs, Phase 3/4), `glass.lens.*` (`nuk-glass`, later). Keeping lens and quality out of Slint is what lets a later glass backend change without a token break (8.3).
- **Widgets read only `Theme.t`** (the effective values), as liquid-glass §3.1 requires.
- **Slint struct names carry the `Kit` prefix** (`KitTokens`, `KitGlassLevel` …), so they never collide with app structs once an app re-exports them.

### 4.2 Token table (normative)

R = Rust-only. Values are Liquid Dark / Liquid Light. A value marked **[P]** is a placeholder chosen here (not from liquid-glass.md or Better-Mic). It needs the owner's or the Phase 4 editor's sign-off.

| JSON path | Slint field | Type, range | Dark | Light |
|---|---|---|---|---|
| `bg` | `bg` | colour | `#0b0e1266` [P] | `#f6f8fb73` [P] |
| `surface` | `surface` | colour | `#ffffff08` [P] | `#ffffff59` [P] |
| `line` | `line` | colour | `#ffffff14` [P] | `#0000001a` [P] |
| `line-strong` | `line-strong` | colour | `#ffffff24` (Better-Mic `--line-strong`) | `#0000002e` [P] |
| `text` | `text` | colour | `#eceff3` | `#14171c` |
| `dim` | `dim` | colour | `#8a94a3` | `#4a5260` |
| `faint` | `faint` | colour | `#636e7e` | `#6b7482` |
| `text-on-glass` | `text-on-glass` | colour | `#eef1f5` | `#14171c` |
| `dim-on-glass` | `dim-on-glass` | colour | `#b8c0cc` | `#4a5260` |
| `accent` | `accent` | colour | `#2ee6d6` | `#0fa89b` |
| `accent-soft` | `accent-soft` | colour | `#2ee6d61f` | `#0fa89b1f` |
| `on-accent` | `on-accent` | colour | `#041311` | `#041311` (6.4:1 on `#0fa89b`, computed WCAG; white would give 3.0:1) |
| `danger` | `danger` | colour | `#ff5c6c` | `#d32f3f` [P] |
| `warn` | `warn` | colour | `#ffb84d` | `#a85f00` [P] |
| `focus` | `focus` | colour (focus ring) | `#2ee6d6` | `#0b7f75` [P] |
| `fill-hover` | `fill-hover` | colour | `#ffffff0f` (liquid-glass §2: white 6%) | `#0000000a` [P] |
| `fill-pressed` | `fill-pressed` | colour | `#ffffff1a` [P] | `#00000014` [P] |
| `scrollbar-thumb` / `-hover` | same | colour | `#ffffff1f` / `#ffffff38` (Better-Mic) | `#00000026` / `#00000040` [P] |
| `radius.{control, surface, inner}` | `radius.*` | length 0–32 (`inner` 0–24) | 10 / 14 / 6 | same |
| `radius.pill` | `radius.pill` | bool | true | true |
| `space.{xxs, xs, s, m, l, xl, xxl}` | `space.*` | length 0–64 | 2, 4, 8, 12, 16, 20, 28 (Better-Mic spacings) | same |
| `size.control` / `control-small` / `row` | `size.*` | length 16–64 | 32 / 28 / 32 | same |
| `size.titlebar` | `size.titlebar` | length 28–64 | 44 (Better-Mic `--titlebar`) | same |
| `size.caption-button` | `size.caption-button` | length 32–64 | 46 | same |
| `size.icon` / `icon-small` | `size.*` | length 8–48 | 16 / 12 | same |
| `font.family` | `font.family` | string, 1–64 chars | `Segoe UI Variable Text` | same |
| `font.{caption, small, body, title, display}` | `font.*` | length 8–48 | 10, 11, 13, 15, 20 | same |
| `font.{weight-regular, weight-medium, weight-semibold}` | `font.*` | int 100–900 | 400, 500, 600 | same |
| `font.label-tracking` | `font.label-tracking` | length 0–4 | 1.1 (0.1 em at 11 px) | same |
| `motion.{fast, normal, slow}` | `motion.*` | duration 0–2000 ms | 120, 150, 300 | same |
| `focus-ring.{width, offset}` | `focus-ring.*` | length 1–4 / 0–4 | 2 / 2 | same |
| `window-backdrop` | R | `mica` \| `mica-alt` \| `acrylic` \| `none` | `mica` | `mica` |
| `glass.quality` | R | `full` \| `reduced` \| `off` | `full` | `full` |
| `glass.legibility.backdrop` / `.mode` | R | colour / `enforce` \| `warn` | `#ffffff` / `enforce` | `#000000` / `enforce` |
| `glass.noise` | `glass.noise` | float 0–0.08 | 0.02 | 0.015 |
| `glass.rim.{width, inner, mid, end, outer}` | per level | length 1–4; colours | 1.5, `#ffffff40`, `#ffffff14`, `#ffffff00`, `#00000059` | 1.5, `#ffffffcc`, `#ffffff4d`, `#ffffff00`, `#0000001f` |
| `glass.specular.{intensity, angle, spread, back, color}` | per level | 0–1, 0–359, 10–120, 0–1, colour | 0.35, 315, 50, 0.4, `#ffffff` | 0.5, 315, 50, 0.3, `#ffffff` |
| `glass.lens.{refraction, depth, fringe}` | R | 0–1, 4–32, 0–1 | 0.55, 14, 0.3 | 0.55, 14, 0.25 |
| `glass.shadow.{color, blur, offset-y, spread}` | per level | colour, 0–64, −32–32, −32–32 | `#00000073`, 24, 8, 0 | `#0000002e`, 24, 8, 0 |
| `glass.glow.{color, blur, offset-y, spread}` | per level | same as shadow | `#00000000`, 0, 0, 0 | same |
| `glass.scrim` | `glass.scrim` | colour | `#00000073` | `#0000003d` |
| `glass.levels.<regular\|thick\|lite\|clear\|solid>.{blur, tint, sheen}` | `glass.<level>.*` | blur 0–24, colour, sheen 0–0.2 | see 4.6 | see 4.7 |
| `glass.levels.<level>.{rim, specular, shadow, glow}` | merged into `glass.<level>` | optional partial overrides | none | none |

Totals (computed from this table): 53 file-form leaves outside `glass`. The render form has 159 leaves: 52 outside `glass`, plus `noise`, `scrim` and 5 levels × 21.

### 4.3 `crates/nuk/ui/tokens.slint`

```slint
// Design tokens. The ONLY file every kit widget imports. Values: resolved Liquid Dark (the live preview shows it).
// Do not edit field names without the same change in nuk::theme::SlintKit (the parity test enforces it).

@rust-attr(derive(nuk::__private::serde::Deserialize))
@rust-attr(serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields))
export struct KitShadow { color: color, blur: length, offset-y: length, spread: length }

@rust-attr(derive(nuk::__private::serde::Deserialize))
@rust-attr(serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields))
export struct KitRim { width: length, inner: color, mid: color, end: color, outer: color }

@rust-attr(derive(nuk::__private::serde::Deserialize))
@rust-attr(serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields))
export struct KitSpecular { intensity: float, angle: float, spread: float, back: float, color: color }

@rust-attr(derive(nuk::__private::serde::Deserialize))
@rust-attr(serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields))
export struct KitGlassLevel { blur: length, tint: color, sheen: float, rim: KitRim, specular: KitSpecular, shadow: KitShadow, glow: KitShadow }

@rust-attr(derive(nuk::__private::serde::Deserialize))
@rust-attr(serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields))
export struct KitGlass { noise: float, scrim: color, regular: KitGlassLevel, thick: KitGlassLevel, lite: KitGlassLevel, clear: KitGlassLevel, solid: KitGlassLevel }

// KitRadius { control: length, surface: length, inner: length, pill: bool }
// KitSpace  { xxs, xs, s, m, l, xl, xxl: length }
// KitSize   { control, control-small, row, titlebar, caption-button, icon, icon-small: length }
// KitFont   { family: string, caption, small, body, title, display: length, weight-regular, weight-medium, weight-semibold: int, label-tracking: length }
// KitMotion { fast, normal, slow: duration }
// KitFocusRing { width: length, offset: length }
// (each with the same two @rust-attr lines)

@rust-attr(derive(nuk::__private::serde::Deserialize))
@rust-attr(serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields))
export struct KitTokens {
    bg: color, surface: color, line: color, line-strong: color,
    text: color, dim: color, faint: color, text-on-glass: color, dim-on-glass: color,
    accent: color, accent-soft: color, on-accent: color, danger: color, warn: color, focus: color,
    fill-hover: color, fill-pressed: color, scrollbar-thumb: color, scrollbar-thumb-hover: color,
    radius: KitRadius, space: KitSpace, size: KitSize, font: KitFont, motion: KitMotion,
    focus-ring: KitFocusRing, glass: KitGlass,
}

export global Theme {
    // Default = resolved liquid-dark.json, written out in full (the test helper in 11.3 prints it).
    in property <KitTokens> t: {
        bg: #0b0e1266, surface: #ffffff08, /* … every field … */
        glass: { noise: 0.02, scrim: #00000073,
                 regular: { blur: 8px, tint: #121821c7, sheen: 0.05,
                            rim: { width: 1.5px, inner: #ffffff40, mid: #ffffff14, end: #ffffff00, outer: #00000059 },
                            specular: { intensity: 0.35, angle: 315, spread: 50, back: 0.4, color: #ffffff },
                            shadow: { color: #00000073, blur: 24px, offset-y: 8px, spread: 0px },
                            glow: { color: #00000000, blur: 0px, offset-y: 0px, spread: 0px } },
                 /* thick, lite, clear, solid */ },
    };
}
```

Notes:

- `angle` and `spread` are `float` degrees, not `angle`, to keep serde plain. Widgets write `Theme.t.glass.regular.specular.angle * 1deg`.
- Slint maps `length` → `f32`, `duration` → `i64` ms, `int` → `i32`, `color` → `slint::Color`, `string` → `SharedString`. `slint::Color` derives serde as `{red, green, blue, alpha}` (u8) with the `slint/serde` feature [V `color.rs:59-66`]. `nuk` enables `slint/serde`, and it unifies into the app's `slint`.
- The `@rust-attr` path `nuk::__private::serde` means **apps must not rename the `nuk` dependency**.
- Generated structs derive `PartialEq, Debug, Clone` [V `i-slint-compiler-1.19.1/generator/rust.rs:890`]. The parity test relies on `PartialEq`.

### 4.4 Rust types (`crates/nuk/src/theme/tokens.rs`)

```rust
/// 8-bit sRGB colour with alpha. Deserializes from "#rgb" | "#rgba" | "#rrggbb" | "#rrggbbaa".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba { pub r: u8, pub g: u8, pub b: u8, pub a: u8 }
impl Rgba { pub fn to_slint(self) -> slint::Color; pub fn parse(s: &str) -> Option<Rgba>; }

/// File form: every key, after merge + normalize. Deserialize only.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct KitTokens {
    pub bg: Rgba, pub surface: Rgba, /* … the 19 colours of 4.2 … */
    pub radius: Radius, pub space: Space, pub size: Size, pub font: Font, pub motion: Motion,
    pub focus_ring: FocusRing,
    pub window_backdrop: WindowBackdrop,          // Rust-only
    pub glass: GlassTokens,
}
pub struct GlassTokens {                          // same derives
    pub quality: GlassQuality,                    // Rust-only
    pub legibility: Legibility,                   // Rust-only { backdrop: Rgba, mode: LegibilityMode }
    pub noise: f32, pub rim: Rim, pub specular: Specular,
    pub lens: Lens,                               // Rust-only { refraction, depth, fringe: f32 }
    pub shadow: Shadow, pub glow: Shadow, pub scrim: Rgba,
    pub levels: Levels,                           // { regular, thick, lite, clear, solid: Level }, Level complete after normalize
}
pub enum WindowBackdrop { Mica, MicaAlt, Acrylic, None }   // serde kebab-case
pub enum GlassQuality { Full, Reduced, Off }
pub enum LegibilityMode { Enforce, Warn }

/// Render form, the mirror of tokens.slint's KitTokens. Serialize only. Colours are slint::Color.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct SlintKit { /* exactly the fields of tokens.slint, recursively (SlintGlass, SlintGlassLevel, …) */ }
```

`resolve(&KitTokens, &SystemOverrides) -> Resolved { slint: SlintKit, backdrop: WindowBackdrop, mode: Mode }` builds the render form. In Phase 2 it copies values and maps levels. The legibility floor, the quality ladder and system overrides (liquid-glass §4) are Phase 3/4. `SystemOverrides` already exists as an empty-effect struct `{ transparency: bool, high_contrast: bool, animations: bool }`, so `nuk-shell/system-appearance` can plug in later without an API change.

### 4.5 Theme files, merge rules, and diagnostics

File layout:

```json
{
  "$schema": "./schema.json",
  "schema-version": 1,
  "name": "Ocean",
  "mode": "dark",
  "extends": "liquid-dark",
  "kit": { "accent": "#3aa0ff", "glass": { "levels": { "regular": { "tint": "#0d1a2acc" } } } },
  "app": { "stripe-a": "#203040" }
}
```

| Key | Rule |
|---|---|
| `schema-version` | Optional, default 1. A value above the supported version is an **Error**. |
| `name` | Required. String, 1–64 chars. Shown in pickers. |
| `mode` | Required. `dark` \| `light`. It picks the default base and the DWM dark attribute. |
| `extends` | Optional. A theme id (`liquid-dark`, `builtin:liquid-dark`, `user:<stem>`). Default: `builtin:liquid-dark` for dark, `builtin:liquid-light` for light. Chains up to 4 deep. A cycle or an unknown id is an **Error**. |
| `kit` | Optional object. Deep-merged **over** the base's merged `kit`. |
| `app` | Optional object. Deep-merged over the base's merged `app`, whose root is the app's registered defaults (5.3). |

Pipeline per theme, run off the UI thread for user files:

1. **Read:** files ≤ 256 KiB, UTF-8, at most 64 `*.json` files per folder. `schema.json` is reserved and skipped. Anything else is ignored silently.
2. **Parse** with `serde_json` into a `Value`. A syntax error is an **Error** (the theme is listed as broken; line and column in the message).
3. **Merge:** the base chain's `kit` (complete, because built-ins are complete) ← this file's `kit`. Objects merge key by key. Scalars and arrays replace.
4. **Unknown keys:** every path in the overlay that is absent from the base → **Warning** `unknown key 'kit.acent'`, and the key is removed. Unknown top-level keys warn too, except `$schema`.
5. **Ranges and types per leaf**, data-driven by one table `const LEAVES: &[(&str /* path, '*' = any level */, Kind)]` (`Kind::Colour | Length(min, max) | Float(min, max) | Int(min, max) | Duration(max) | Bool | Str(max_len) | Enum(&[&str])`):
   - out of range → clamp, **Warning**;
   - wrong type or bad colour → replace with the base value, **Warning**.
6. **Normalize:** for each level, `level.rim = merge(glass.rim, level.rim)`, and the same for `specular`, `shadow` and `glow`.
7. **Deserialize** into `KitTokens` with `serde_path_to_error`. After steps 4–6 this cannot fail for user files. A failure here is a kit bug, reported as an **Error** with the path.
8. **App section:** steps 3–5 against the app defaults. Unknown keys warn only when the app registered defaults. Its types are checked against the app's Slint struct through `ThemeTarget::check_app` (5.2) once a target is attached; each failure is a **Warning** with the path, and that key falls back to the base value.

Severity: **Error** = the theme cannot be selected (`ThemeStatus::Broken`). **Warning** = the theme loads (`ThemeStatus::Warnings(n)`). Built-ins must produce zero diagnostics (test).

```rust
pub struct Diagnostic { pub severity: Severity, pub theme: ThemeId, pub file: Option<PathBuf>, pub path: String, pub message: String }
pub enum Severity { Error, Warning }
```

**Security (Q4):** a theme file is data only: no includes, no paths, no URLs, no images, no fonts loaded from disk (`font.family` is a name, ≤ 64 chars). The size and count caps bound memory. Deep-merge recursion is bounded by the base's shape (depth ≤ 6).

### 4.6 `crates/nuk/themes/liquid-dark.json` (ships as-is)

```json
{
  "$schema": "./schema.json",
  "schema-version": 1,
  "name": "Liquid Dark",
  "mode": "dark",
  "kit": {
    "bg": "#0b0e1266", "surface": "#ffffff08", "line": "#ffffff14", "line-strong": "#ffffff24",
    "text": "#eceff3", "dim": "#8a94a3", "faint": "#636e7e",
    "text-on-glass": "#eef1f5", "dim-on-glass": "#b8c0cc",
    "accent": "#2ee6d6", "accent-soft": "#2ee6d61f", "on-accent": "#041311",
    "danger": "#ff5c6c", "warn": "#ffb84d", "focus": "#2ee6d6",
    "fill-hover": "#ffffff0f", "fill-pressed": "#ffffff1a",
    "scrollbar-thumb": "#ffffff1f", "scrollbar-thumb-hover": "#ffffff38",
    "radius": { "control": 10, "surface": 14, "inner": 6, "pill": true },
    "space": { "xxs": 2, "xs": 4, "s": 8, "m": 12, "l": 16, "xl": 20, "xxl": 28 },
    "size": { "control": 32, "control-small": 28, "row": 32, "titlebar": 44, "caption-button": 46, "icon": 16, "icon-small": 12 },
    "font": { "family": "Segoe UI Variable Text", "caption": 10, "small": 11, "body": 13, "title": 15, "display": 20,
              "weight-regular": 400, "weight-medium": 500, "weight-semibold": 600, "label-tracking": 1.1 },
    "motion": { "fast": 120, "normal": 150, "slow": 300 },
    "focus-ring": { "width": 2, "offset": 2 },
    "window-backdrop": "mica",
    "glass": {
      "quality": "full",
      "legibility": { "backdrop": "#ffffff", "mode": "enforce" },
      "noise": 0.02,
      "rim": { "width": 1.5, "inner": "#ffffff40", "mid": "#ffffff14", "end": "#ffffff00", "outer": "#00000059" },
      "specular": { "intensity": 0.35, "angle": 315, "spread": 50, "back": 0.4, "color": "#ffffff" },
      "lens": { "refraction": 0.55, "depth": 14, "fringe": 0.3 },
      "shadow": { "color": "#00000073", "blur": 24, "offset-y": 8, "spread": 0 },
      "glow": { "color": "#00000000", "blur": 0, "offset-y": 0, "spread": 0 },
      "scrim": "#00000073",
      "levels": {
        "regular": { "blur": 8,  "tint": "#121821c7", "sheen": 0.05 },
        "thick":   { "blur": 12, "tint": "#121821d9", "sheen": 0.04 },
        "lite":    { "blur": 0,  "tint": "#ffffff0a", "sheen": 0.04 },
        "clear":   { "blur": 1,  "tint": "#0a0d121f", "sheen": 0.08 },
        "solid":   { "blur": 0,  "tint": "#161b22ff", "sheen": 0.0 }
      }
    }
  }
}
```

### 4.7 `crates/nuk/themes/liquid-light.json`

The same keys. The values that differ from 4.6:

```json
{
  "$schema": "./schema.json", "schema-version": 1, "name": "Liquid Light", "mode": "light",
  "kit": {
    "bg": "#f6f8fb73", "surface": "#ffffff59", "line": "#0000001a", "line-strong": "#0000002e",
    "text": "#14171c", "dim": "#4a5260", "faint": "#6b7482",
    "text-on-glass": "#14171c", "dim-on-glass": "#4a5260",
    "accent": "#0fa89b", "accent-soft": "#0fa89b1f", "on-accent": "#041311",
    "danger": "#d32f3f", "warn": "#a85f00", "focus": "#0b7f75",
    "fill-hover": "#0000000a", "fill-pressed": "#00000014",
    "scrollbar-thumb": "#00000026", "scrollbar-thumb-hover": "#00000040",
    "radius": …, "space": …, "size": …, "font": …, "motion": …, "focus-ring": …   (identical to 4.6)
    "window-backdrop": "mica",
    "glass": {
      "quality": "full",
      "legibility": { "backdrop": "#000000", "mode": "enforce" },
      "noise": 0.015,
      "rim": { "width": 1.5, "inner": "#ffffffcc", "mid": "#ffffff4d", "end": "#ffffff00", "outer": "#0000001f" },
      "specular": { "intensity": 0.5, "angle": 315, "spread": 50, "back": 0.3, "color": "#ffffff" },
      "lens": { "refraction": 0.55, "depth": 14, "fringe": 0.25 },
      "shadow": { "color": "#0000002e", "blur": 24, "offset-y": 8, "spread": 0 },
      "glow": { "color": "#00000000", "blur": 0, "offset-y": 0, "spread": 0 },
      "scrim": "#0000003d",
      "levels": {
        "regular": { "blur": 8,  "tint": "#f6f8fbcc", "sheen": 0.06 },
        "thick":   { "blur": 12, "tint": "#f6f8fbe0", "sheen": 0.05 },
        "lite":    { "blur": 0,  "tint": "#ffffff59", "sheen": 0.05 },
        "clear":   { "blur": 1,  "tint": "#ffffff24", "sheen": 0.08 },
        "solid":   { "blur": 0,  "tint": "#f6f8fbff", "sheen": 0.0 }
      }
    }
  }
}
```

The dev writes the shipped file in full (no `…`). Both are embedded with `include_str!("../../themes/liquid-dark.json")` from `src/theme/mod.rs`.

### 4.8 `crates/nuk/themes/schema.json`

JSON Schema draft 2020-12, written by hand from table 4.2:

- `$id: "https://nuk.local/theme.schema.json"` (an identifier, never fetched).
- Top level: `required: ["name", "mode"]`; properties `$schema`, `schema-version`, `name`, `mode`, `extends`, `kit`, `app` (`app` is `{"type":"object"}`, open).
- Inside `kit`, every object has `"additionalProperties": false` and **no `required`**, because partial themes are valid. So editors flag typos, while the runtime only warns (4.5 step 4).
- Colours: `{"type":"string","pattern":"^#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$"}`. Numbers carry `minimum` / `maximum` from table 4.2. Enums use `enum`. `$defs` holds `colour`, `shadow`, `rim`, `specular` and `level`.
- The store writes a copy of `schema.json` into the user theme folder when it is missing or older (by content), so `"$schema": "./schema.json"` works there too.

Drift guard (test `schema_matches_leaves`): the set of leaf paths and ranges in `schema.json` equals `LEAVES` (4.5 step 5), and equals the leaf set of `liquid-dark.json`.

---

## 5. `ThemeStore`

### 5.1 Discovery folder

**`%APPDATA%\<app-id>\themes\`** (Roaming), read from the `APPDATA` environment variable.

- `<app-id>` is the app's reverse-DNS identifier, validated against `^[A-Za-z0-9._-]{1,64}$`. Better-Mic's would be `dev.bettermic.app`, which is the folder its Tauri build already uses for config (Tauri's app config dir is `%APPDATA%\<identifier>` [U]).
- The store creates the folder on first use and writes `schema.json` into it.
- Persisted selection: **`%APPDATA%\<app-id>\nuk\theme.json`** = `{"version":1,"selected":"user:ocean"}`. It is written atomically (temp file + `std::fs::rename`, which replaces on Windows) and only on an explicit `select()`, never on a fallback.
- Theme ids: `builtin:<stem>` and `user:<file stem, lowercased>`. A user file can never shadow a built-in.

### 5.2 API (`nuk::theme`)

```rust
pub struct ThemeId(String);                       // Display, FromStr ("liquid-dark" → "builtin:liquid-dark")
pub enum Mode { Dark, Light }
pub enum Origin { Builtin, User(PathBuf) }
pub enum ThemeStatus { Ok, Warnings(usize), Broken(usize) }
pub struct ThemeInfo { pub id: ThemeId, pub name: String, pub mode: Mode, pub origin: Origin, pub status: ThemeStatus }

pub enum ThemeEvent {
    ListChanged,                                  // a file appeared, changed, broke, or disappeared
    Applied { id: ThemeId, elapsed: Duration },   // after every successful apply (also re-applies of an edited file)
    Fallback { wanted: ThemeId, used: ThemeId },  // selected theme broken or gone
}

pub enum UserDir { AppData, Custom(PathBuf), None }      // AppData/Custom need feature theme-files
pub enum Persist { KitFile, None }                        // KitFile needs theme-files; None = the app persists via on_changed
pub enum NewFilePolicy { ListOnly, Select }               // what a newly dropped file does (watch only)

pub struct ThemeStoreConfig { /* private fields */ }
impl ThemeStoreConfig {
    pub fn new(app_id: &str) -> Self;                     // defaults: UserDir::AppData if theme-files else None,
                                                          // Persist::KitFile if theme-files else None,
                                                          // NewFilePolicy::ListOnly, default theme builtin:liquid-dark
    pub fn user_dir(self, d: UserDir) -> Self;
    pub fn persist(self, p: Persist) -> Self;
    pub fn new_file_policy(self, p: NewFilePolicy) -> Self;
    pub fn default_theme(self, id: &str) -> Self;
    /// App token defaults. `theme` = "dark" | "light" | a builtin id. Later calls win per key.
    pub fn app_defaults(self, theme: &str, json: &'static str) -> Self;
}

pub struct ThemeStore { /* Rc<RefCell<Inner>>: UI thread only, !Send */ }
impl ThemeStore {
    pub fn new(cfg: ThemeStoreConfig) -> Result<ThemeStore, StoreError>;   // loads built-ins (+ user dir), reads persisted id
    /// Thin generic: boxes `ui.as_weak()` into a non-generic applier, then applies the current theme at once.
    pub fn attach<T>(&self, ui: &T) -> Result<(), ApplyError> where T: ThemeTarget + slint::ComponentHandle + 'static;
    /// Same, but this component always shows `id` (gallery compare window).
    pub fn attach_fixed<T>(&self, ui: &T, id: &ThemeId) -> Result<(), ApplyError> where T: ThemeTarget + slint::ComponentHandle + 'static;
    pub fn themes(&self) -> Vec<ThemeInfo>;               // built-ins first, then user themes by name
    pub fn selected(&self) -> ThemeId;
    pub fn select(&self, id: &ThemeId) -> Result<(), SelectError>;   // Broken / Unknown → Err, nothing changes
    pub fn diagnostics(&self, id: &ThemeId) -> Vec<Diagnostic>;
    pub fn kit(&self) -> KitTokens;                       // typed, selected theme (clone; about 1 KB)
    pub fn resolved(&self) -> Resolved;                   // what was last applied (backdrop, mode, SlintKit)
    pub fn app_value(&self) -> serde_json::Value;         // merged app section of the selected theme
    pub fn app_tokens<A: serde::de::DeserializeOwned>(&self) -> Result<A, serde_json::Error>;  // thin wrapper over app_value
    pub fn reload(&self);                                 // rescan the user dir now
    pub fn set_system_overrides(&self, o: SystemOverrides);   // Phase 3 effect; stored and re-applied now
    pub fn on_changed(&self, f: impl FnMut(&ThemeEvent) + 'static);
    pub fn user_dir(&self) -> Option<PathBuf>;
    #[cfg(feature = "theme-watch")]
    pub fn watch(&self) -> Result<WatchGuard, WatchError>;    // needs Platform::init() first (uses invoke_from_event_loop)
}

/// Implemented in the app crate by nuk::glue!.
pub trait ThemeTarget {
    fn apply(&self, kit: &serde_json::Value, app: &serde_json::Value) -> Result<(), ApplyError>;
    fn check_app(&self, app: &serde_json::Value) -> Vec<(String /* path */, String /* message */)>;
}
```

Behaviour:

- **Startup:** the persisted id, if it loads, else `default_theme`. A broken persisted theme → `Fallback` event, plus a diagnostic visible through `diagnostics()`.
- **Apply:** `resolve` → `serde_json::to_value(&SlintKit)` → every attached target's `apply` → `Applied { elapsed }`. A target whose `Weak` no longer upgrades is dropped. An `ApplyError` from a **kit** value is a parity bug: the store logs it with `eprintln!` and returns it from `select`. An app-section error falls back to the base app value with a Warning.
- **Live switch:** `select()` applies at once on the UI thread. Target: ≤ 100 ms from call to the next `AfterRendering` (Q5); `Applied.elapsed` measures the apply part.
- **Thin generics (Q2):** `attach`, `attach_fixed` and `app_tokens` are the only generic functions. Each is a few lines that call non-generic inner code with `Box<dyn Fn(&Value, &Value) -> Result<(), ApplyError>>` or `&Value`.

### 5.3 `theme-watch`

- `notify::recommended_watcher` on the user dir with `RecursiveMode::NonRecursive` [V docs.rs notify 9.0.0].
- Events go to a debounce thread (std `mpsc`, `recv_timeout`). After **150 ms** with no new event, or **1 s** after the first event at the latest, the thread re-reads only the changed `*.json` paths, then parses and merges them off the UI thread. The result is plain data (`Send`).
- Delivery: `slint::invoke_from_event_loop` with a closure that finds the store through a `thread_local!` registry (`HashMap<u64, Weak<RefCell<Inner>>>`), because the store is `!Send`.
- On delivery:
  - update the list → `ListChanged`;
  - if the selected theme's file changed and still loads → re-apply;
  - if it broke → keep the last good tokens on screen and mark it Broken (no fallback flash while an editor saves half a file);
  - if it was deleted → fallback to the default;
  - a new file with `NewFilePolicy::Select` and status not Broken → `select()`, which also persists.
- Sharing violation on read (an editor still writing) → one retry after 100 ms, then a Warning.
- The folder must exist before watching: Windows ends a directory watch when the directory is deleted [V notify docs, "Changes to watched paths"]. If the folder is deleted, the guard logs once and stops. `reload()` recreates it.
- `WatchGuard` drop stops the watcher and the thread.
- Testability: the delivery sink is a `Box<dyn Fn(Batch) + Send>`. Production wraps `invoke_from_event_loop`. Tests pass a channel.

### 5.4 App tokens (how `AppTokens` plugs in)

The app declares its tokens in Slint, with the same two attribute lines:

```slint
// app ui/app-tokens.slint
@rust-attr(derive(nuk::__private::serde::Deserialize))
@rust-attr(serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields))
export struct AppTokens { meter-green: color, meter-amber: color, meter-red: color }
export global AppTheme { in property <AppTokens> t: { meter-green: #36d145, meter-amber: #ffb84d, meter-red: #ff5c6c }; }
```

- Rust: `ThemeStoreConfig::app_defaults("dark", include_str!("../themes/app-dark.json"))`, and the same for `"light"`.
- Values in the `app` section use the same JSON units. Before the hand-off, the store converts every string that is a valid colour literal (`#rgb`…`#rrggbbaa`) into `{red, green, blue, alpha}`. So **in the `app` section, a string that looks like a colour is a colour**. Documented in the theming guide.
- An app that needs its tokens in Rust calls `store.app_tokens::<MyRustStruct>()` (optional).

---

## 6. `nuk::glue!`

### 6.1 Requirements on the app's main `.slint` file

```slint
export { Theme, KitTokens } from "@nuk/tokens.slint";      // always
export { AppTheme, AppTokens } from "@app/app-tokens.slint"; // only with app tokens
export { WindowChrome } from "@nuk/chrome.slint";          // only with nuk-shell/chrome
```

Globals must be exported from the main file to be reachable from Rust [U: assumed from Slint's global docs]. Whether nested `Kit*` structs also need exporting is [U]. If the build fails with "cannot find type `KitRim`", export all `Kit*` structs. WP1 settles this and fixes the list in the theming guide.

### 6.2 Exact expansion

```rust
#[macro_export]
macro_rules! glue {
    ($ui:ident) => {
        impl $crate::theme::ThemeTarget for $ui {
            fn apply(&self, kit: &$crate::__private::Value, _app: &$crate::__private::Value)
                -> ::core::result::Result<(), $crate::theme::ApplyError>
            {
                let t: KitTokens = $crate::__private::from_value(kit)?;
                <$ui as ::slint::ComponentHandle>::global::<Theme>(self).set_t(t);
                ::core::result::Result::Ok(())
            }
            fn check_app(&self, _app: &$crate::__private::Value) -> $crate::__private::Vec<($crate::__private::String, $crate::__private::String)> {
                $crate::__private::Vec::new()
            }
        }
    };
    ($ui:ident, app = $global:ident : $tokens:ident) => {
        impl $crate::theme::ThemeTarget for $ui {
            fn apply(&self, kit: &$crate::__private::Value, app: &$crate::__private::Value)
                -> ::core::result::Result<(), $crate::theme::ApplyError>
            {
                let t: KitTokens = $crate::__private::from_value(kit)?;
                let a: $tokens = $crate::__private::from_value(app)?;
                let h = self;
                <$ui as ::slint::ComponentHandle>::global::<Theme>(h).set_t(t);
                <$ui as ::slint::ComponentHandle>::global::<$global>(h).set_t(a);
                ::core::result::Result::Ok(())
            }
            fn check_app(&self, app: &$crate::__private::Value) -> $crate::__private::Vec<($crate::__private::String, $crate::__private::String)> {
                $crate::__private::check_keys::<$tokens>(app)   // tries each top-level key alone; returns (path, message) per failing key
            }
        }
    };
}
```

```rust
#[doc(hidden)]
pub mod __private {
    pub use serde;  pub use serde_json::Value;  pub use std::{string::String, vec::Vec};
    /// Thin generic: serde_path_to_error over a borrowed Value; the error carries the JSON path.
    pub fn from_value<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, crate::theme::ApplyError>;
    pub fn check_keys<T: serde::de::DeserializeOwned>(v: &Value) -> Vec<(String, String)>;
}
```

Use in the app, in the module that holds the generated code:

```rust
mod ui {
    #![allow(missing_docs, unreachable_pub, clippy::all)]
    slint::include_modules!();
    nuk::glue!(GalleryWindow, app = AppTheme: AppTokens);
}
```

- One `glue!` per window type. The gallery's compare window is a second instance of the same type, so it needs none.
- The macro has no field list, so a token added in Rust and Slint needs no glue change.
- Phase 3 adds arms (`toast = …`) for the Toast and model bridges of DESIGN §4c, without changing these arms.

### 6.3 Parity, by construction and by test

| Drift | Caught by |
|---|---|
| Field in `SlintKit` (Rust) but not in `tokens.slint` | `deny_unknown_fields` on the generated struct → `ApplyError` naming the field. Test P2. |
| Field in `tokens.slint` but not in `SlintKit` | serde "missing field" → `ApplyError` naming the field. Test P2. |
| Same name, different type (e.g. `int` vs `length`) | serde type error with its path. Test P2. |
| `tokens.slint` default literal differs from `liquid-dark.json` | Test P1: `ui.global::<Theme>().get_t() == from_value(resolved liquid-dark)` before any apply (`PartialEq`). |
| Swapped fields (`rim.inner` ↔ `rim.mid`) | Impossible: the mapping is by name. |
| File form vs render form in Rust (`KitTokens` → `SlintKit`) | Compile time: `resolve` builds `SlintKit` with exhaustive struct literals and destructures `KitTokens` without `..`. |
| `schema.json` vs `LEAVES` vs `liquid-dark.json` | Test `schema_matches_leaves` (4.8). |

---

## 7. `nuk-build`

```rust
/// Compile `main` (relative to CARGO_MANIFEST_DIR) with the @nuk library from DEP_NUK_UI_DIR
/// and the @app library at "<crate>/ui". Edition 1.19.
pub fn compile(main: impl AsRef<Path>) -> Result<(), Error>;
pub fn compile_with(main: impl AsRef<Path>, cfg: Config) -> Result<(), Error>;

#[derive(Default)]
pub struct Config {
    pub app_dir: Option<PathBuf>,                  // default <manifest>/ui ; None + no dir = no @app library
    pub extra_libraries: Vec<(String, PathBuf)>,   // e.g. ("video", DEP_NUK_VIDEO_UI_DIR) later
    pub slint: Option<slint_build::CompilerConfiguration>,  // escape hatch; library paths and edition are added on top
}
/// The kit's ui directory, from DEP_NUK_UI_DIR.
pub fn ui_dir() -> Result<PathBuf, Error>;
pub fn ui_dir_from(var: Option<std::ffi::OsString>) -> Result<PathBuf, Error>;   // pure, for tests

pub enum Error { MissingNukDependency, UiDirNotFound(PathBuf), Slint(slint_build::CompileError) }
```

- Implementation: `CompilerConfiguration::new().with_library_paths({"nuk": ui_dir, "app": app_dir, ..extra}).with_edition((1, 19))`, then `slint_build::compile_with_config` [V `slint-build-1.19.1/lib.rs:157-183, 427`]. A library given here replaces the project file's library of the same name [V lib.rs:154].
- It prints `cargo::rerun-if-env-changed=DEP_NUK_UI_DIR` and `cargo::rerun-if-changed=<ui_dir>`.
- `MissingNukDependency` message: "nuk-build must run in the build script of a crate that depends on `nuk` as a normal dependency (DEP_NUK_UI_DIR is unset)". Cargo passes `DEP_<links>_<key>` only to direct dependents [U: Cargo reference, `links`].
- No style is set. Kit files do not import `std-widgets.slint`. An app that does gets Slint's default style.

---

## 8. Kit `.slint` files in Phase 2

Only four files: `tokens.slint` (4.3), `glass.slint`, `chrome.slint` and `title-bar.slint`. Each imports only `tokens.slint` and the files it names. No barrel file.

### 8.1 `chrome.slint` (the Rust ↔ Slint contract of the window chrome)

```slint
export global WindowChrome {
    in property <bool> maximized;           // Rust: winit Resized → slint::Window::is_maximized()
    in property <bool> active: true;        // Rust: Focused(bool)
    in property <bool> maximizable: true;   // Rust: ChromeOptions::maximizable; TitleBar hides the button when false
    in property <bool> max-hover;           // Rust: WM_NCMOUSEMOVE over HTMAXBUTTON (Slint gets no mouse there)
    in property <bool> max-pressed;         // Rust: WM_NCLBUTTONDOWN on HTMAXBUTTON
    callback minimize();
    callback toggle-maximize();
    callback close();                        // → CloseRequested, so the app's close handler (close-to-tray) runs
    callback system-menu(x: length, y: length);   // window-relative logical position
}
```

### 8.2 `title-bar.slint`: the TitleBar contract

```slint
import { Theme } from "tokens.slint";
import { WindowChrome } from "chrome.slint";
import { GlassSurface, Material } from "glass.slint";

/// Draggable caption area: move (WindowMoveArea), double-click = maximize, right-click = system menu.
export component TitleDragArea inherits WindowMoveArea { … TouchArea { double-clicked; pointer-event } }

export component TitleBar inherits Rectangle {
    in property <string> title;             // drawn at the left when non-empty
    in property <image> icon;               // 16 px, optional
    in property <bool> show-minimize: true;
    // The maximize button shows when WindowChrome.maximizable is true.
    height: Theme.t.size.titlebar;
    // Layout: [ TitleDragArea behind ( icon, title, @children ) ] [ min ][ max ][ close ]
    // @children = the app's content (Better-Mic: brand dot + status, Preview/Mute/Start, Settings).
    // Empty space and Text inside the children area stay draggable: they do not take pointer events.
}
```

| Part | Contract |
|---|---|
| Height | `Theme.t.size.titlebar`. Caption buttons are full height and `Theme.t.size.caption-button` wide, flush top-right, in the order **min, max, close**. Rust's hit test assumes this geometry (9.5). |
| Drag | `WindowMoveArea` starts a system move after a drag threshold, so children stay clickable [V `i-slint-compiler-1.19.1/builtin_elements.rs:2335-2383`, `i-slint-core-1.19.1/items/input_items.rs:291-366`]. Double-click → `WindowChrome.toggle-maximize()` (when maximizable). Right button up → `WindowChrome.system-menu(x, y)`. |
| Caption buttons | Not in the Tab order, like native caption buttons. Each has `accessible-role: button`, `accessible-label` ("Minimize", "Maximize" / "Restore", "Close") and `accessible-action-default` (Q6). Glyphs are 10×10 `Path`s (Better-Mic's paths). Close hover = `#c42b1c` with a white glyph (the Windows 11 close red). Other hovers use `Theme.t.fill-hover` / `fill-pressed`. The max button shows hover and press from `WindowChrome.max-hover` / `max-pressed` **or** its own TouchArea (keyboard and UIA path). |
| Inactive window | Glyphs and title use `Theme.t.faint` when `WindowChrome.active` is false. |
| Surface | `GlassSurface { material: lite; radius: 0; elevated: false; }` (liquid-glass §2: title bar = lite). |

The app's root window follows this pattern (documented in the theming guide and used by the gallery):

```slint
export component GalleryWindow inherits Window {
    no-frame: true;                         // [V builtin_elements.rs:2289]
    background: transparent;                // alpha swapchain → Mica shows through
    resize-border-width: 6px;               // Slint's in-client resize band [V builtin_elements.rs:2295; drag_resize_window.rs]
    min-width: 480px;                       // ≤ 500 epx for snap layouts (Q7)
    default-font-family: Theme.t.font.family;
    default-font-size: Theme.t.font.body;
    Rectangle { background: Theme.t.bg; }   // tint over Mica
    VerticalLayout { TitleBar { … } … }
}
```

### 8.3 `glass.slint`: the `GlassSurface` placeholder, and the rule that keeps glass swappable

```slint
export enum Material { regular, thick, lite, clear, solid, auto }
export component GlassSurface {
    in property <Material> material: Material.regular;     // auto → regular here; widgets map auto themselves (liquid-glass §2)
    in property <length> radius: Theme.t.radius.surface;
    in property <bool> elevated: true;
    @children
}
```

The Phase 2 body is a placeholder: one `Rectangle` with `backdrop-blur: level.blur`, `background: level.tint`, a 1 px `level.rim.inner` border, `border-radius: radius`, and a `drop-shadow-*` from `level.shadow` when `elevated`. Phase 3 replaces the body with the layers of liquid-glass §1.5 (noise, rim build R1/R2/R3, specular conic ring) and keeps the interface.

Rules that keep a later glass backend (the S-D result, `nuk-glass` lenses, or the planned Slint fork) a drop-in:

1. **Only `glass.slint` reads `Theme.t.glass.*`.** Widgets put content inside `GlassSurface` and never draw rims, tints or blur themselves. Code review checks this, and so does WP1's grep check.
2. **`GlassSurface`'s interface carries only intent** (`material`, `radius`, `elevated`), no rendering parameters. A fork that adds a refraction property adds it inside `glass.slint`.
3. **Lens and quality tokens stay Rust-only.** A new glass backend reads them from `ThemeStore::kit()` without a `tokens.slint` change.
4. New render-form tokens for a new backend are additive (a new field in `KitGlassLevel` is a minor kit bump and touches only `tokens.slint`, `SlintKit` and the theme files).

---

## 9. `nuk::platform` and `nuk-shell`

### 9.1 `nuk::platform` (in `nuk`; no unstable features)

```rust
// Skia dropped 2026-12-03: femtovg-wgpu is the only renderer, so there is no `Renderer` enum.
pub struct Platform { /* d3d: bool, customize: Option<Box<dyn FnOnce(slint::BackendSelector) -> slint::BackendSelector>> */ }
impl Platform {
    pub fn new() -> Self;          // femtovg-wgpu; d3d: true
    pub fn require_d3d(self, on: bool) -> Self;
    /// Escape hatch for nuk-video / nuk-glass (require_wgpu_30) and hooks; runs last.
    pub fn customize(self, f: impl FnOnce(slint::BackendSelector) -> slint::BackendSelector + 'static) -> Self;
    pub fn init(self) -> Result<(), slint::PlatformError>;
}
```

`init`:

1. `BackendSelector::new().backend_name("winit").renderer_name("femtovg-wgpu")`. These names worked in S-A [V spikes README].
2. `.require_d3d()` [V `i-slint-backend-selector-1.19.1/api.rs:116`]. With it, both renderers create a wgpu DX12 surface: Skia through `direct3d_wgpu_surface_factory` [V `i-slint-renderer-skia-1.19.1/lib.rs:286-299`], and FemtoVG through the same `init_instance_adapter_device_queue_surface` with `RequestedGraphicsAPI::Direct3D` → `Backends::DX12` [V `i-slint-core-1.19.1/graphics/wgpu_30.rs:192-201`, `i-slint-renderer-femtovg-1.19.1/wgpu.rs:372-378`].
3. Slint's default backend options set `Dx12SwapchainKind::DxgiFromVisual` unless `WGPU_DX12_PRESENTATION_SYSTEM` is set [V wgpu_30.rs:19-27]. That is the only DX12 swapchain kind with alpha modes; the HWND kind offers `Opaque` only [V `wgpu-hal-30.0.2/src/dx12/adapter.rs:1363-1375`]. A transparent `Window.background` then gets `PreMultiplied` [V `i-slint-renderer-skia-1.19.1/wgpu_30_surface.rs:57-65`, femtovg `wgpu.rs:21-35`].
4. `customize`, then `.select()`. If `select()` fails with D3D required (no DX12 adapter), retry once without it and set a flag: `Platform::transparent_ok() == false`. `nuk-shell` chrome then uses `Backdrop::None`.

Without `require_d3d`, wgpu may pick Vulkan on Windows, and a Vulkan Win32 surface usually offers only opaque alpha [U], so Mica would show black.

### 9.2 Tray (feature `tray`): Slint `SystemTrayIcon`

**Choice: Slint's `SystemTrayIcon` element, not the `tray-icon` crate.**

- On Windows it is `Shell_NotifyIconW` directly. It re-adds the icon on `TaskbarCreated` (Explorer restart). `clicked` fires on left click and the right click opens the `Menu`. The menu is reactive. A visible tray keeps the event loop alive [V `i-slint-compiler-1.19.1/builtin_elements.rs:4237-4431`, `i-slint-core-1.19.1/items/system_tray/windows.rs`].
- It adds no crate (`windows` 0.62 is already there).
- Its limits: one `Menu`; a tray component does not share globals with the window [V same doc]; no double-click callback. Better-Mic needs left-click → show and a menu, which fit.

The kit ships no tray `.slint`, because the menu is app-specific. The app writes `export component AppTray inherits SystemTrayIcon { … }`. Rust helpers:

```rust
pub mod tray {
    /// Close button hides the window while `enabled` is true; otherwise it quits the event loop.
    pub fn close_to_tray(window: &slint::Window, enabled: std::rc::Rc<std::cell::Cell<bool>>);
}
pub mod window {
    /// show(), set_minimized(false), and winit focus_window() when the chrome feature is on.
    pub fn bring_to_front(window: &slint::Window);
}
```

`close_to_tray` uses `Window::on_close_requested` → `CloseRequestResponse::HideWindow`, or `slint::quit_event_loop()` + `HideWindow` [V `i-slint-core-1.19.1/api.rs:458-463, 530`].

### 9.3 Autostart (feature `autostart`): own registry code

**Choice: the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value, written with `windows` 0.62 `Win32_System_Registry`.**

It matches what `tauri-plugin-autostart` does through `auto-launch` 0.6 [V `auto-launch-0.6.0/src/windows.rs`]:

- write the Run value;
- set the `Explorer\StartupApproved\Run` value to the 12-byte "enabled" pattern if that key exists;
- "enabled" means the Run value exists **and** the StartupApproved value is absent or its last 8 bytes are zero (Task Manager can disable it).

HKCU only, never HKLM (no admin). No crate added.

```rust
pub struct Autostart { /* value name, command line */ }
impl Autostart {
    /// command = "\"<current_exe>\" <args…>" (each arg quoted if it has spaces)
    pub fn new(value_name: &str, args: &[&str]) -> std::io::Result<Autostart>;
    pub fn is_enabled(&self) -> std::io::Result<bool>;
    pub fn set_enabled(&self, on: bool) -> std::io::Result<()>;
    /// The Run value exists but points to another command (the exe moved): call set_enabled(true) again.
    pub fn is_stale(&self) -> std::io::Result<bool>;
}
```

- Migration note for Better-Mic: pass the same value name the Tauri plugin used (its product name, "Better Mic" [U]), so the user's existing setting carries over.
- `value_name` is validated: 1–128 chars, no `\`.
- Tests use a private constructor with a test key under `HKCU\Software\nuk-tests\…`, which they delete.

### 9.4 Single instance (feature `single-instance`): named mutex + named pipe

**Choice: a mutex for ownership and a pipe for activation.** The pipe is chosen over finding a window plus `WM_COPYDATA` for three reasons:

- it does not depend on a window existing (the app may sit hidden in the tray or still be starting);
- it needs no window class or subclass;
- it is testable headless in one process.

```rust
pub enum Instance { Primary(InstanceGuard), Secondary }
pub struct Activation { pub args: Vec<OsString>, pub cwd: PathBuf }   // audit M4: lossless; args_lossy() -> Vec<String>
/// Call first in main(), before Platform::init(). Secondary: args already forwarded; return from main.
pub fn acquire(app_id: &str) -> std::io::Result<Instance>;
impl InstanceGuard {
    /// Call on the UI thread after Platform::init(). Activations queued before this call are delivered then.
    pub fn on_activate(&self, f: impl FnMut(Activation) + 'static);
    /// false when the pipe name was taken by someone else: this instance runs, but gets no activations.
    pub fn can_activate(&self) -> bool;
}
```

Mechanism:

1. **App id:** validated with `^[A-Za-z0-9._-]{1,64}$` (it goes into kernel object names).
2. **Mutex:** `CreateMutexW(None, true, "Local\\nuk.<app-id>.instance")`. If `GetLastError() == ERROR_ALREADY_EXISTS`, this is the secondary instance. `Local\` scopes it to the user's session. The handle lives in `InstanceGuard` and is released on drop or process exit.
3. **Primary:** starts three listener threads, one per instance of the pipe `\\.\pipe\nuk.<app-id>.<session-id>` (`ProcessIdToSessionId`), so a client that connects and says nothing holds one instance for at most the 2 s read deadline.
   - The pipe is created `PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED`, with `FILE_FLAG_FIRST_PIPE_INSTANCE` on the first instance, `PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS`, and an **explicit security descriptor** (audit N1), not the default one:
     - owner: the current user (not the token's default owner, which is the Administrators group when elevated);
     - DACL: one entry, the user, with `FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | READ_CONTROL | SYNCHRONIZE` and **no `FILE_CREATE_PIPE_INSTANCE`** (= `FILE_APPEND_DATA`, part of `GENERIC_WRITE`), so no client can add an instance. Creating the second and third instance needs the right to add one, so all three are created with `FILE_ALL_ACCESS` for the user and then narrowed with `SetKernelObjectSecurity` (`WRITE_DAC` on the handle) before the first client is served. If that fails, no pipe (fail closed);
     - SACL: a mandatory label at the server's **own** integrity level with no-write-up. Without it an elevated server's pipe is implicitly medium and any medium process of the user could write to it.
   - Loop: `ConnectNamedPipe`, read one message (overlapped, 2 s deadline for the whole message, checked before every read, audit N4), **check the client**, `DisconnectNamedPipe`. The check: `ImpersonateNamedPipeClient` (the client connected with SQOS identification, which is enough to read its token; reverted on every path by a guard), `OpenThreadToken`, and `Identity::admits`: same session, same token user, and `TokenIntegrityLevel` not below the server's own. A message from a client that fails the check is dropped without being parsed.
   - Messages go to a queue until `on_activate` registers. Then each is delivered with `slint::invoke_from_event_loop` to a `thread_local` callback. The queue holds at most 16 activations; the oldest go first.
   - If `FILE_FLAG_FIRST_PIPE_INSTANCE` fails (name squatted), log once and run without activation (`InstanceGuard::can_activate()` is false).
4. **Secondary:** `CreateFileW` with `FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | READ_CONTROL | SYNCHRONIZE` (not `GENERIC_WRITE`, which carries `FILE_CREATE_PIPE_INSTANCE`) and `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`, retried every 100 ms for up to 2 s (`WaitNamedPipeW` on `ERROR_PIPE_BUSY`), because the primary may still be starting. It writes **only to a verified server** (audit M1, N2):
   - the process behind the pipe (`GetNamedPipeServerProcessId`) is in the same session, has the same token user and an integrity level not below the client's (`Identity::admits`, the same rule as on the server side; a low-integrity process of the same user cannot squat the name);
   - the pipe object is owned by the same user (`GetKernelObjectSecurity` with `READ_CONTROL`): a reused process id does not make an old foreign server ours, the owner of the object stays.
   Then `AllowSetForegroundWindow(pid)` for that one process (so the primary may take the foreground; not `ASFW_ANY`) [U: foreground-lock rules], write the message, close, return `Secondary`.
   If no verified server is reached within 2 s (it exited, the name is squatted, the server is not trusted, or the primary runs at a level the secondary cannot reach, e.g. elevated), the secondary tries the mutex once more and then returns **`Primary` without activation**, not `Secondary` (a launch that vanishes into an unreachable instance would lose the user's arguments, and a squatter could suppress the app).
5. **Wire format:** `b"NUK2"`, u32 LE argument count, then the working directory and each argument as a u32 LE length in UTF-16 code units and the units (u16 LE). UTF-16, so a Windows argument that is not valid Unicode arrives unchanged (audit M4): `Activation.args` is `Vec<OsString>`, `args_lossy()` gives `Vec<String>`. Total ≤ 128 KiB. The reader rejects anything malformed or oversized, and never panics.

Security model in one line: the pipe talks only to processes of the same user and session at the same or a higher integrity level, in both directions, and nothing can add instances to it or write to it from below. Tests (`single_instance.rs`): the DACL read back (no `FILE_CREATE_PIPE_INSTANCE`, owner, label), a low-integrity token on a thread against the real pipe (refused at open by the label) and against a pipe whose label is lowered (read, then dropped by the server check), and a low-integrity helper process that squats the name (not verified). Not tested: a pipe owned by a different user (needs `SeRestorePrivilege` to set), and an elevated server (the tests run at medium; the label and check use the token's own level, covered by the decision-table test).

The default reaction is the app's: the gallery calls `bring_to_front` and logs the args.

### 9.5 Window chrome (feature `chrome`)

Split of duties:

| Need | Done by | Mark |
|---|---|---|
| Frameless | Slint `Window.no-frame: true` → winit `set_decorations(false)`. winit then takes the whole window as client area in `WM_NCCALCSIZE` and clamps a maximized window to the work area. | [V `winitwindowadapter.rs:2158`; winit `event_loop.rs:1162-1199`] |
| Drag, Aero Snap by dragging | `WindowMoveArea` in `TitleDragArea` → winit `drag_window()` → a native move with `HTCAPTION`. | [V `winitwindowadapter.rs:2311`; winit `window.rs:523-525`] |
| Double-click to maximize, system menu | `TitleDragArea` TouchArea → `WindowChrome.toggle-maximize` / `system-menu` → Rust: `slint::Window::set_maximized`, winit `show_window_menu(LogicalPosition)`. | [V core `api.rs:583-598`; winit `window.rs:1555`] |
| Min / close | `WindowChrome.minimize` → `set_minimized(true)`. `close` → `window.dispatch_event(WindowEvent::CloseRequested)`. | [V `api.rs:598, 631`] |
| Resize borders | Slint `resize-border-width` (in-client band, cursor changes, `drag_resize_window`). | [V `drag_resize_window.rs`] |
| **Snap layouts flyout** | Win32 subclass answers `WM_NCHITTEST` with `HTMAXBUTTON` over the max button. Neither winit nor Slint does this. | [V MS Learn] |
| Mica / acrylic | winit `set_system_backdrop(BackdropType::MainWindow / TabbedWindow / TransientWindow / None)`, plus `DwmExtendFrameIntoClientArea(hwnd, MARGINS{-1,-1,-1,-1})` while the backdrop is not `None`. | [V winit `platform/windows.rs:22-52, 284`]; extend-frame need [V-3p] (several Win32 write-ups; MS's Win32 Mica sample is [U]) |
| Mica tint follows the theme | winit `Window::set_theme(Some(Dark/Light))` (sets `DWMWA_USE_IMMERSIVE_DARK_MODE`). | [U whether winit 0.30 sets that attribute for undecorated windows; fallback: `DwmSetWindowAttribute(20)` directly] |
| Rounded corners | `set_corner_preference(CornerPreference::Round)`. | [V `platform/windows.rs:85-106, 304`] |
| Shadow / 1 px DWM border | `set_undecorated_shadow(true)`. | [V `platform/windows.rs:279`; known 1 px top-line hack, `event_loop.rs:1182-1196`] |
| Transparent erase | Slint 1.19.1 already subclasses the HWND to clear `WM_ERASEBKGND` to transparent while presenting with alpha. The kit's subclass chains beside it (`SetWindowSubclass` ids differ). | [V `winitwindowadapter.rs:183-259`] |

Rust API:

```rust
pub enum Backdrop { Mica, MicaAlt, Acrylic, None }          // From<nuk::theme::WindowBackdrop>
pub struct ChromeOptions { pub backdrop: Backdrop, pub dark: bool, pub maximizable: bool, pub snap_layouts: bool }
impl Default for ChromeOptions { /* Mica, dark, true, true */ }

pub struct Chrome { /* Rc<Shared> */ }
impl Chrome {
    /// Thin generic. Registers callbacks on WindowChrome, installs the winit event filter now, and
    /// (via slint::spawn_local + window().winit_window().await) applies DWM attributes and the subclass
    /// as soon as the winit window exists.
    pub fn install<T>(ui: &T, opts: ChromeOptions) -> Chrome where T: ChromeTarget + slint::ComponentHandle + 'static;
    pub fn set_backdrop(&self, b: Backdrop);
    pub fn set_dark(&self, dark: bool);
    pub fn set_maximizable(&self, on: bool);
    /// Logical px; normally fed from the theme (size.caption-button, size.titlebar).
    pub fn set_caption_metrics(&self, caption_button_width: f32, titlebar_height: f32);
    /// Subscribes to ThemeStore: backdrop, dark/light and caption metrics follow every Applied event.
    pub fn follow_theme(&self, store: &nuk::theme::ThemeStore);
    /// winit allows ONE window event filter per window [V lib.rs:1299-1313]; chrome owns it and chains this one.
    pub fn on_window_event(&self, f: impl FnMut(&slint::Window, &slint::winit_030::winit::event::WindowEvent) -> slint::winit_030::EventResult + 'static);
}

/// Implemented in the app crate by nuk_shell::chrome_glue!(AppWindow).
pub trait ChromeTarget {
    fn set_chrome_state(&self, s: ChromeState);           // maximized, active, maximizable, max_hover, max_pressed
    fn on_chrome_actions(&self, a: std::rc::Rc<dyn ChromeActions>);
}
pub trait ChromeActions { fn minimize(&self); fn toggle_maximize(&self); fn close(&self); fn system_menu(&self, x: f32, y: f32); }
```

`chrome_glue!(AppWindow)` expands to `impl nuk_shell::chrome::ChromeTarget for AppWindow`, which:

- forwards `set_chrome_state` to the five `WindowChrome` setters;
- wires `on_minimize`, `on_toggle_maximize`, `on_close` and `on_system_menu` to `ChromeActions` (the same pattern as 6.2, with `<AppWindow as ::slint::ComponentHandle>::global::<WindowChrome>`).

Win32 subclass (`chrome/subclass.rs`, installed with `SetWindowSubclass` on the winit HWND, from `raw-window-handle` 0.6 `RawWindowHandle::Win32`):

| Message | Action |
|---|---|
| `WM_NCHITTEST` | `r = DefSubclassProc(..)`. If `r == HTCLIENT`, `snap_layouts && maximizable`, and `hit_test::is_max_button(pt_client_px, client_w_px, metrics, dpi_scale, maximized)` → return `HTMAXBUTTON`. Otherwise return `r`. `is_max_button`: x in `[W − 2·cw, W − cw)`, y in `[0, th)`, and when not maximized y ≥ the resize band (6 px × scale), so the top edge still resizes. `cw` and `th` are logical × `GetDpiForWindow/96`. |
| `WM_NCMOUSEMOVE` | hover = (`wparam == HTMAXBUTTON`). First time: `TrackMouseEvent(TME_LEAVE \| TME_NONCLIENT)`. |
| `WM_NCMOUSELEAVE` | hover = false, pressed = false. |
| `WM_NCLBUTTONDOWN` with `HTMAXBUTTON` | pressed = true; **return 0** (no default caption-button tracking loop). |
| `WM_NCLBUTTONUP` with `HTMAXBUTTON` | if pressed: toggle maximize. pressed = false. Return 0. |
| `WM_NCDESTROY` | `RemoveWindowSubclass`, free the boxed state (Slint's own pattern). |

- State changes are applied with `slint::Timer::single_shot(Duration::ZERO, …)`, never inside the window procedure, so no Slint code re-enters from a nested Win32 message.
- `hit_test.rs` is a pure function, unit-tested.
- Winit event filter: `Resized` → `maximized = window.is_maximized()`; `Focused(b)` → `active = b`; then the chained app filter. `ScaleFactorChanged` needs nothing (the hit test reads the DPI per message).
- Keyboard: Alt+F4 and Win+arrows are native. Alt+Space system menu on a frameless winit window is [U]. If it does not work, WP3 adds `WM_SYSKEYDOWN VK_SPACE` with Alt → `show_window_menu` at the title bar origin.
- Rendering of the button glyphs stays in Slint. Only hover and press for the mouse come from Win32.

Order of calls in `main` (the gallery's, and the pattern for apps):

```rust
let guard = match nuk_shell::single_instance::acquire(APP_ID)? { Instance::Primary(g) => g, Instance::Secondary => return Ok(()) };
nuk::platform::Platform::new().init()?;
let ui = ui::GalleryWindow::new()?;
let store = ThemeStore::new(ThemeStoreConfig::new(APP_ID).new_file_policy(NewFilePolicy::Select)
    .app_defaults("dark", include_str!("../themes/app-dark.json")).app_defaults("light", include_str!("../themes/app-light.json")))?;
store.attach(&ui)?;
let _watch = store.watch()?;
let chrome = Chrome::install(&ui, ChromeOptions::default());
chrome.follow_theme(&store);
guard.on_activate({ let w = ui.as_weak(); move |a| if let Some(ui) = w.upgrade() { nuk_shell::window::bring_to_front(ui.window()); /* log a.args */ } });
let tray = ui::GalleryTray::new()?;  /* on_show, on_quit, theme submenu */  tray.show()?;
nuk_shell::tray::close_to_tray(ui.window(), close_to_tray.clone());
ui.show()?;
slint::run_event_loop_until_quit()?;   // [U name in 1.19; else run_event_loop() — the tray keeps the loop alive]
```

Whether DWM attributes applied right after window creation cause a one-frame flash before Mica appears is [U]. WP3 checks it. If it flashes, apply backdrop and corners through `BackendSelector::with_winit_window_attributes_hook` (`with_system_backdrop`, `with_corner_preference`, `with_undecorated_shadow`) [V api.rs:177; winit `platform/windows.rs:509-537`] via `Platform::customize`. Caveat: the hook applies to every window Slint creates.

### 9.6 Dialogs (feature `dialogs`): `rfd` 0.18

```rust
pub struct FileFilter<'a> { pub name: &'a str, pub extensions: &'a [&'a str] }
pub struct FileOptions<'a> { pub title: Option<&'a str>, pub start_dir: Option<&'a Path>, pub file_name: Option<&'a str>, pub filters: &'a [FileFilter<'a>] }
// Each builds the dialog synchronously (parent handle taken now), then returns a 'static future.
pub fn pick_file(parent: &slint::Window, o: FileOptions<'_>) -> impl Future<Output = Option<PathBuf>> + 'static;
pub fn pick_files(parent: &slint::Window, o: FileOptions<'_>) -> impl Future<Output = Vec<PathBuf>> + 'static;
pub fn pick_folder(parent: &slint::Window, title: Option<&str>, start_dir: Option<&Path>) -> impl Future<Output = Option<PathBuf>> + 'static;
pub fn save_file(parent: &slint::Window, o: FileOptions<'_>) -> impl Future<Output = Option<PathBuf>> + 'static;
pub enum MessageKind { Info, Warning, Error }
pub enum MessageButtons { Ok, OkCancel, YesNo }
pub fn message(parent: Option<&slint::Window>, kind: MessageKind, title: &str, text: &str, b: MessageButtons) -> impl Future<Output = bool> + 'static;
/// explorer.exe /select,"<path>" (PathField "Open"); the path is passed as one argument, never through a shell.
pub fn reveal_in_explorer(path: &Path) -> std::io::Result<()>;
```

- `rfd::AsyncFileDialog::set_parent(&W: HasWindowHandle + HasDisplayHandle)` [V `rfd-0.18.0/src/file_dialog.rs:271`]. It takes `slint::Window::window_handle()` (needs `slint/raw-window-handle-06`) [V `api.rs:825`].
- Apps call these inside `slint::spawn_local(async move { … })`.
- Async is used, not the blocking `FileDialog`, so no nested modal loop runs inside a Slint callback. That rfd's Windows async path runs the dialog on its own thread, with the owner disabled, is [U]; WP3 checks it.
- `message` is for fatal paths before the UI exists. In-app dialogs are the kit `Dialog` (Phase 3).

---

## 10. Gallery

### 10.1 Structure

| File | Content |
|---|---|
| `ui/gallery.slint` | `GalleryWindow`: the window pattern of 8.2. `TitleBar` (title "nuk gallery"; actions: theme switcher, "Compare" toggle). Left nav list of pages. Right: page area. Footer status line (theme, apply time, diagnostics count). Re-exports `Theme`, `KitTokens`, `AppTheme`, `AppTokens` and `WindowChrome`. |
| `ui/app-tokens.slint` | `AppTokens { stripe-a: color, stripe-b: color, patch-grey: color }` + `AppTheme` (an example of app tokens, used for the glass backdrop board). |
| `ui/parts/*.slint` | Gallery-local building blocks: `NavItem`, `ThemeChip`, `Swatch`, `PageHeader`, `StripeBoard`. They are not kit widgets and do not use `std-widgets.slint`. |
| `ui/pages/themes.slint` | Theme list with status badges; the diagnostics list (severity, file, path, message) of the selected entry; "Open themes folder" (`reveal_in_explorer`); "Reload". |
| `ui/pages/tokens.slint` | Every colour token as a swatch with its name; radius, spacing and size scales drawn to scale; the type scale; motion durations as animated bars. |
| `ui/pages/glass.slint` | `StripeBoard` (stripes, white, black and grey patches) with one `GlassSurface` per material, so the five levels can be compared. |
| `ui/pages/shell.slint` | Buttons: pick file, pick folder, save file, message; autostart switch (a test value name `nuk-gallery`); close-to-tray toggle; last activation args; chrome state readout. |
| `ui/pages/placeholder.slint` | One card per Phase 3 widget of DESIGN §7 "Kit v0.1" (Icon, Button, Switch, ToggleRow, Slider, Select, Popover, Menu, Toast, Card, Banner, Dialog, Meter, TextField): name, "Phase 3", and an empty `GlassSurface` of the material that widget will use. |
| `ui/tray.slint` | `GalleryTray inherits SystemTrayIcon`: icon `assets/app.png`, tooltip, `clicked` → show; menu: Show, Theme ▸ (a `for` over `in property <[string]> themes`; a check mark on the current one if `MenuItem` supports `checked` in 1.19 [U], else a "• " prefix), Quit. |
| `src/main.rs` | The 9.5 sequence, plus CLI args: `--page <id>`, `--theme <id>`, `--compare`, `--themes-dir <path>` (→ `UserDir::Custom`). |
| `src/app.rs` | Builds the Slint models (`[ThemeRow]`, `[DiagRow]`, `[PageRow]`) from `ThemeStore` and refreshes them on `ThemeEvent`. |
| `src/pages.rs` | The page registry `const PAGES: &[(&str id, &str title, Status)]`. Phase 3 adds a widget by adding a `.slint` page plus one row. |
| `src/shell.rs` | Wires the shell page to `nuk-shell`. |
| `themes-sample/ocean.json` | A partial dark theme (`extends: liquid-dark`; accent, two glass tints, one app key). Used in the done check. |
| `themes-sample/broken.json` | Has an unknown key, an out-of-range value and a bad colour (3 Warnings) and loads. Used in the diagnostics check. |

### 10.2 Showing each widget in both themes

`Theme` is a global, so one window shows one theme. **Compare mode** opens a second `GalleryWindow` instance:

- Slint gives each component instance its own globals [V: the `SystemTrayIcon` docs say so for separate instances].
- It is attached with `store.attach_fixed(&w2, other theme)`: Liquid Light when the main window shows a dark theme, and the reverse.
- The two windows share the page: page changes go both ways through Rust.
- The second window has the same chrome (its own `Chrome::install`).

`--compare --page <id>` opens both side by side for screenshots. Phase 3's screenshot and accessibility workflow uses this mode.

---

## 11. Tests

### 11.1 Headless (run by `cargo test --workspace`)

| Crate | Test | What it proves |
|---|---|---|
| `nuk` | `rgba_parse` | The 4 colour forms; rejects `#12`, `red`, `#gggggg`. |
| `nuk` | `builtins_complete_and_clean` | Both built-ins deserialize alone (no base) and produce **zero** diagnostics. |
| `nuk` | `merge_partial_user_theme` | A partial theme inherits every missing key from its base; scalars replace; objects merge. |
| `nuk` | `unknown_keys_warn_and_drop` | `kit.acent` → 1 Warning with path; the theme loads. |
| `nuk` | `ranges_clamp_and_bad_values_fall_back` | Out of range → clamped + Warning; bad colour → base value + Warning. |
| `nuk` | `extends_chain_cycle_unknown` | A 3-deep chain works; a cycle → Error; an unknown id → Error; depth 5 → Error. |
| `nuk` | `schema_version_newer_is_error` | `schema-version: 2` → Broken. |
| `nuk` | `normalize_level_overrides` | A partial `levels.thick.rim` merges over `glass.rim`. |
| `nuk` | `schema_matches_leaves` | `schema.json` ↔ `LEAVES` ↔ `liquid-dark.json` (4.8). |
| `nuk` | `slint_value_shape` | Colours are `{red, green, blue, alpha}`; Rust-only keys are absent; levels are flattened. |
| `nuk` | `app_colour_strings_convert` | `#hex` strings in `app` become colour objects; other strings stay. |
| `nuk` (theme-files) | `discovery_ids_caps_reserved` | `user:<stem>` lowercased; > 256 KiB skipped with a diagnostic; `schema.json` skipped; non-json ignored; broken JSON listed as Broken. |
| `nuk` (theme-files) | `persist_select_and_fallback` | `select` writes `nuk\theme.json` atomically; restart restores it; a deleted file → `Fallback`, and the persisted id is not overwritten. |
| `nuk` (theme-watch) | `debounce_batches` | Pure debounce logic: events at t = 0, 50 and 120 ms → one batch at 270 ms; a stream → flushed at 1 s. |
| `nuk` (theme-watch) | `watch_real_fs` | A real `notify` watcher on a temp dir with a channel sink: a written file arrives within 5 s. |
| `nuk-build` | `ui_dir_from_none_is_missing_dependency` | The error message from 7. |
| `nuk-shell` (single-instance) | `roundtrip_activation` | Unique app id; the first `acquire` → Primary; a second `acquire` in the same process → Secondary; args and cwd arrive through a test sink. Malformed and oversized messages are rejected. |
| `nuk-shell` (autostart) | `run_key_roundtrip` | On a test key: enable → `is_enabled`; a disabled StartupApproved pattern → false; disable → removed. Cleans up. |
| `nuk-shell` (chrome) | `hit_test_max_button` | Inside or outside the rect at scales 1.0, 1.5 and 2.0; the top resize band excluded when not maximized; included when maximized; never when `maximizable == false`. |
| `nuk-tests` | `slint` (harness = false, `i_slint_backend_testing::init_no_event_loop()` [V `i-slint-backend-testing-1.19.1/lib.rs:37`]) | **P0:** `ui/probe.slint` imports every kit `.slint` file (compile smoke). **P1:** `Theme.t` default == resolved liquid-dark (6.3). **P2:** apply liquid-dark, then liquid-light, through `glue!`: no `ApplyError`; a probe property bound to `Theme.t.accent` changes. **P3:** app tokens: defaults applied; a user app key overrides; a wrong-typed app key → diagnostic with its path; the theme still applies. **P4:** TitleBar: find the buttons by accessible label ("Minimize", "Maximize", "Close") and invoke their default action [U: `ElementHandle` search API names in 1.19.1]; the Rust `WindowChrome` callbacks fire; with `maximizable = false` no "Maximize" element exists. **P5:** a `ThemeStore` with two attached probes (one `attach_fixed`) applies different accents to each. |

Each `nuk-tests` check prints `PASS <name>` or `FAIL <name>: <reason>`. The binary exits with 1 on any failure.

### 11.2 Not headless (manual, in the gallery; listed in each WP check)

Mica and the dark/light tint, rounded corners, shadow, snap layouts flyout on max-button hover, drag, double-click, system menu, resize, tray icon and menu, autostart in Task Manager, single-instance activation from a second launch, file dialogs (modal, owner disabled), live file drop.

### 11.3 Helper (ignored test)

`cargo test -p nuk -- --ignored print_tokens_slint_default` prints the full `Theme.t` default literal from `liquid-dark.json`. The dev pastes it into `tokens.slint`, and test P1 keeps it honest.

---

## 12. Work packages

Order: **WP1 → (WP2 ∥ WP3) → WP4.** Each WP owns exactly the files listed. Nobody else edits them. A WP that needs a change in another WP's file asks the orchestrator.

### WP1: workspace, tokens, `ThemeStore` core, glue, `nuk-build`, parity tests

| Owns | |
|---|---|
| Root | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `slint-project.json`, `LICENSE-MIT`, `LICENSE-APACHE` |
| `crates/nuk` | `Cargo.toml`, `build.rs`, `themes/*` (schema + 2 themes), `src/lib.rs`, `src/platform.rs`, `src/theme/{mod.rs, tokens.rs, parse.rs, resolve.rs}`, `ui/tokens.slint`, `ui/glass.slint` |
| `crates/nuk-build` | everything |
| `tests/` | everything, with probe checks P0–P3 and P5. The P4 stub prints `SKIP P4 (WP3)`. |
| Stubs (handed over later) | `crates/nuk-shell/{Cargo.toml (no features yet), src/lib.rs}` (empty documented lib) → WP3. `gallery/{Cargo.toml, build.rs, src/main.rs, ui/gallery.slint}` (a window showing `Theme.t.accent`) → WP4. |

Steps: the workspace and stubs; `Rgba` and the types; `LEAVES` and the parse pipeline (4.5); the two theme files and the schema; `resolve`; `ThemeStore` without disk (`UserDir::None`, `Persist::None`); `ThemeTarget` and `glue!`; `Platform`; `nuk-build`; `tokens.slint` (field list from 4.2, default from the 11.3 helper); `glass.slint` placeholder; `nuk-tests`.

Check:

```powershell
$env:RUSTFLAGS="-D warnings"; cargo build --workspace; cargo test --workspace; Remove-Item Env:RUSTFLAGS
cargo test -p nuk; cargo test -p nuk-tests --test slint        # P0, P1, P2, P3, P5 print PASS
cargo tree -p nuk -e normal -i notify                          # "did not match any packages": notify absent without theme-watch
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   # no hits (rule 8.3.1)
```

Also confirm the two [U]s of WP1: the export list of 6.1, and `require_d3d` with femtovg-wgpu. Run the gallery stub once and confirm the window opens on DX12 (`WGPU` log or `RUST_LOG`), else apply the 9.1 fallback.

### WP2: disk themes, persisted selection, `theme-watch`

| Owns | `crates/nuk/src/theme/files.rs`, `crates/nuk/src/theme/watch.rs`, and the `theme-files` / `theme-watch` tests of 11.1. In `src/theme/mod.rs` it owns only the bodies of the `#[cfg(feature = "theme-files")]` and `#[cfg(feature = "theme-watch")]` hooks. WP1 writes those hooks as empty functions with the final signatures: `UserDir` / `Persist` disk branches, `NewFilePolicy`, `watch()`, `reload()`. |
|---|---|

Check:

```powershell
cargo test -p nuk --features theme-watch
$env:RUSTFLAGS="-D warnings"; cargo build -p nuk --features theme-watch
```

Then by hand, with a scratch program, or with WP1's gallery stub built with `--themes-dir`: copy `ocean.json` into the folder, select it, edit its accent, save, and the colour changes within 1 s. Delete it → fallback to Liquid Dark. Write half a file → the look stays, the status shows Broken, and completing the file recovers it.

### WP3: `nuk-shell` (chrome, tray, autostart, single instance, dialogs) and the chrome `.slint` files

| Owns | `crates/nuk-shell/**`; `crates/nuk/ui/chrome.slint`, `crates/nuk/ui/title-bar.slint`; the P4 check in `tests/tests/slint.rs` and the lines that import the two new files in `tests/ui/probe.slint` (coordinated with WP1's file: only those additions). |
|---|---|

Steps:

1. `hit_test.rs` and its test.
2. `chrome.slint` and `title-bar.slint`.
3. `chrome_glue!`, `Chrome::install`, `subclass.rs`, `dwm.rs`.
4. `window::bring_to_front`, `tray::close_to_tray`.
5. `autostart`, `single_instance`, `dialogs`.

Check:

```powershell
cargo test -p nuk-shell --all-features
cargo test -p nuk-tests --test slint                       # P4 PASS
$env:RUSTFLAGS="-D warnings"; cargo build -p nuk-shell --all-features
foreach ($f in "chrome","tray","autostart","single-instance","dialogs") { cargo build -p nuk-shell --no-default-features --features $f }   # each feature alone compiles
```

Manual checks, on a temporary test window in `crates/nuk-shell/examples/chrome.rs`, owned by WP3:

- Mica visible (dark and light tint), rounded corners, shadow.
- Hovering the max button shows the snap layouts flyout; clicking it maximizes and restores; its hover highlight shows.
- Drag; double-click; right-click system menu; resize from all edges.
- No flash at startup (else apply the 9.5 hook variant).
- File dialog is modal to the window.
- A second launch of the example forwards args and brings the first to front.

Record the [U] outcomes of 9.4 and 9.5 in `docs/design/phase-2-skeleton-notes.md` (owned by WP3).

### WP4: gallery

| Owns | `gallery/**` (takes over the WP1 stubs). |
|---|---|

Check, which is also the **phase done check**:

```powershell
$env:RUSTFLAGS="-D warnings"; cargo build --workspace; Remove-Item Env:RUSTFLAGS   # no warnings in kit crates
cargo test --workspace                                                             # all PASS
cargo run -p nuk-gallery
```

Then by hand:

1. The window opens with Mica and Liquid Dark. The theme chip switches to Liquid Light at once. The footer shows an apply time ≤ 100 ms.
2. `Copy-Item gallery\themes-sample\ocean.json "$env:APPDATA\dev.nuk.gallery\themes\"`. Within 1 s the gallery lists **and selects** Ocean, and the accent changes (`NewFilePolicy::Select`). Edit the accent in the copied file and save → it updates live.
3. Copy `broken.json` → it is listed with 3 warnings, and the diagnostics page shows the paths.
4. `--compare --page glass` shows both themes side by side.
5. Tray: left-click shows the window; the Theme submenu switches themes; Quit exits. Close with close-to-tray on hides the window.
6. A second `cargo run -p nuk-gallery -- --page tokens` brings the first window to front and logs the args.
7. The Shell page dialogs and the autostart switch work (check Task Manager → Startup apps, then switch it off again).
8. ~~`cargo build -p nuk-gallery --no-default-features --features renderer-skia` builds (opt-in renderer).~~ Dropped 2026-12-03: Skia is not supported.

---

## 13. Risks

| # | Risk | Mitigation |
|---|---|---|
| P-R1 | `unstable-winit-030` (chrome) can change in a Slint minor release (DESIGN R1). | Contained in `nuk-shell/chrome`, about 400 lines. `~1.19` pin; one kit tag per Slint bump. |
| P-R2 | `require_d3d` + femtovg-wgpu combination untested [U]; Vulkan would break Mica. | WP1 confirms. 9.1 fallback: no D3D → `Backdrop::None` with an opaque `bg`. |
| P-R3 | The `WM_NC*` handling for the max button may interact with winit's own mouse tracking (stale hover in Slint when the pointer moves from the max button to client area). | winit gets `WM_MOUSELEAVE` / `CursorLeft` on the client → non-client switch [U]. WP3 manual check; the fix stays in `subclass.rs`. |
| P-R4 | `@rust-attr` serde derive on generated structs couples app builds to `nuk::__private::serde` paths; renaming the `nuk` dependency breaks it. | Documented rule. A failure is a compile error, not a silent bug. |
| P-R5 | `i-slint-backend-testing` is an internal crate whose API may change in a patch release. | Test-only; locked by `Cargo.lock`; the P4 search-API calls are isolated in one helper. |
| P-R6 | Placeholder colours [P] (bg, surface, light danger/warn/focus) may miss contrast targets. | Owner question 1. The Phase 4 editor's contrast readout re-checks them. |
| P-R7 | Mica needs `DwmExtendFrameIntoClientArea(-1)` with winit's undecorated-shadow hack: 1 px line or double border [U]. | WP3 tries {shadow on/off} × {extend −1 / 0}, picks the clean one, and records it in the notes. |
| P-R8 | One-frame white or black flash before DWM attributes apply [U]. | 9.5 attributes-hook variant. |
| P-R9 | Better-Mic's min width is 720 px, above the 500 epx that snap zones need (Q7). | Owner question 2. |

## 14. Questions for the owner

**Answered 2026-12-02:**
1. Ship the [P] placeholder colours in v0.1; Phase 4 tunes them.
2. Default minimum window width is **500 px** in the kit and template; apps may raise it.
3. Keep `NewFilePolicy::ListOnly` as the app default; the gallery uses `Select`.

Original questions:

1. **Placeholder colours.** May the [P] values of 4.2 ship in v0.1 until the Phase 4 editor (with its contrast readout) tunes them? They are `bg`, `surface`, `line`, `fill-pressed`, and Light's `danger`, `warn`, `focus` and scrollbar colours.
2. **Minimum window width.** Microsoft recommends ≤ 500 epx (better 330) for snap layouts to work. Better-Mic is 720 × 520 today. Lower it in the Slint port, or accept that some snap zones will not fit?
3. **A dropped theme file in apps.** The gallery auto-selects a newly dropped file (that is how the done check reads). For apps the default is "list it, do not switch" (`NewFilePolicy::ListOnly`), so a stray file cannot restyle a running app. Keep that default?

## 15. Edits for the orchestrator (not made here)

- **DESIGN §4a:**
  - themes live in `crates/nuk/themes/` (two files, no Neon);
  - `nuk` features are `renderer-femtovg-wgpu` (default), `theme-files`, `theme-watch` (no `window-chrome`);
  - `window.rs` → `nuk-shell` feature `chrome`;
  - `tests/` is the `nuk-tests` package.
- **DESIGN §3a:** `nuk-shell` features are `chrome`, `tray`, `autostart`, `single-instance`, `dialogs` (`file-drop` and `system-appearance` come later). `window-effects` is renamed `chrome`.
- **DESIGN §4c:**
  - `ThemeStore` is not generic; app tokens are a Slint struct with the serde `@rust-attr`;
  - `glue!` forms are `nuk::glue!(Win)` and `nuk::glue!(Win, app = AppTheme: AppTokens)`;
  - chrome uses `nuk_shell::chrome_glue!(Win)`;
  - the parity mechanism is 6.3.
- **liquid-glass.md §3.1:** add the non-glass keys of table 4.2. The `glow` key stays (no theme uses it now). `toast-accent-edge` is dropped with Neon.
