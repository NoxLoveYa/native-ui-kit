# How the kit is built

One look and one set of widgets for several desktop apps (Rust and Slint 1.19). The look is that of led-setter: warm
neutrals, no accent colour, no borders, Hanken Grotesk, dark and light. `docs/DESIGN.md` is the rule for every size,
colour, state and key.

## Parts

| Path | What it is |
|---|---|
| `crates/nuk/ui/` | The Slint library `@nuk`: tokens, font, widgets (`parts/`), window frame and screens (`shell/`). `nuk.slint` exports all of it. |
| `crates/nuk/src/` | The Rust side: window frame, theme, reduced motion, messages. Feature `testing`: windows without a screen, input and pictures. |
| `crates/nuk-build/` | One call for `build.rs` that makes `@nuk` known to the Slint compiler. |
| `gallery/` | Shows every widget in every state. Its tests are the kit's tests. |
| `template/` | The smallest app. Copy it to start a new one. |

An app compiles the `.slint` files of the kit together with its own, so each app has its own generated types. The kit
therefore never names a generated type: `nuk::glue!(MainWindow)` writes the few lines that connect them.

## What belongs in the kit

A widget is here when it means nothing about one app: no keyboard, no video, no transcript. What an app adds itself goes
in as children, as text, or as an image. A widget only one app uses stays in that app until a second one needs it.

- The kit has no enum of screens. An app has its own, and tells the bar the names of its places.
- Pictures on cards belong to a `group`, a string the app chooses. The kit tells the app size and visibility through
  the global `Covers`; the app draws.
- The kit picks no renderer. Apps turn on `renderer-software` or another one of Slint in their own `Cargo.toml`.

## The contract between Slint and Rust

Rust reaches the kit only through these globals. The main `.slint` file of an app exports them.

| Global | For Rust |
|---|---|
| `Tokens` | `dark`, `reduced-motion` |
| `Frame` | `custom` (the app draws its frame), callbacks `drag`, `menu(x, y)`, `resize(ResizeEdge)`, `minimise`, `toggle-maximise`, `close` |
| `Shell` | `toast-open`, `toast-text`, `toast-action`, `toast-error`, callback `toast-clicked`; for the app: callbacks `back`, `escape`, `save`, `veiled(bool)`, `theme-changed` |
| `CardMenu`, `Covers` | For the app, not for the kit's Rust |

```rust
slint::include_modules!();
nuk::glue!(MainWindow);

fn main() -> Result<(), slint::PlatformError> {
    nuk::install_backend();              // before the first window
    let window = MainWindow::new()?;
    let kit = nuk::attach(&window);      // frame, reduced motion, messages
    kit.set_theme(nuk::Theme::System);
    kit.toast("Saved");
    window.run()
}
```

## How an app uses it

```toml
[dependencies]
nuk = { git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v2.0.0" }

[build-dependencies]
nuk-build = { git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v2.0.0" }
```
