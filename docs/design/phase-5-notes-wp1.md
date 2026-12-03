# Phase 5 WP1 notes: quiet mode and the control channel in the kit, app built-in themes, third-party notices

Status: built December 3, 2026, on `f4da3c8` (uncommitted). Spec: `phase-5-app-template.md` §4.9 (`builtin_theme`, B1 to B7), §6 (quiet mode and the channel), §12 WP1, §15 (owner answers). The template written against it: `templates/app/src/{main,control,app}.rs`, `templates/app/Cargo.toml.liquid` (commit `3b6eba4`).

## What was built

- **`nuk-shell` feature `quiet`** (`crates/nuk-shell/src/quiet.rs`, moved from `gallery/src/quiet.rs`, all of it: placement, platform hook, window styles, `show`, `install`, the placement unit tests). Behaviour unchanged. `quiet = ["chrome", "dep:serde_json"]`: the Win32 features it needs (`Gdi`, `HiDpi`, `WindowsAndMessaging`) come with `chrome`.
- **`nuk-shell` feature `control`** (`crates/nuk-shell/src/control.rs`, the generic half of `gallery/src/control.rs`): the stdin reader, the numbering, the result lines, `Reply`, the built-ins `shot`, `pixel`, `quit`, `capture` (PrintWindow), `Picture`, `write_png`. `control = ["quiet", "dep:png", "windows/Win32_Storage_Xps"]`. Both features are off by default; a build without them is unchanged (checked: `cargo build -p nuk-shell --no-default-features --features chrome,renderer-femtovg-wgpu`).
- **The gallery uses them.** `gallery/Cargo.toml`: `nuk-shell` gets `quiet`, `test-control = ["nuk-shell/control"]`, and the `windows` and `png` dependencies are gone. `gallery/src/quiet.rs` is deleted. `gallery/src/control.rs` keeps only the gallery's command table (`page theme inspect reload list diag autostart compare ping demo demo-cmd events glass material geom stats profile perf`). `gallery/src/measure.rs` takes the kit's `Picture`. `main.rs` and `app.rs` call `nuk_shell::quiet`.
- **`ThemeStoreConfig::builtin_theme(stem, json)`** (`crates/nuk/src/theme/mod.rs`) with B1 to B7.
- **`nuk::notices::THIRD_PARTY`** (`crates/nuk/src/notices.rs`).

## The quiet and control API as shipped

```rust
// feature `quiet`
pub mod quiet {
    pub type LogFn = Rc<dyn Fn(&str, serde_json::Value)>;
    pub fn enabled(flag: bool) -> bool;                       // flag, or NUK_QUIET=1 / NUK_NO_ACTIVATE=1
    pub fn platform(on: bool, size: (f32, f32)) -> nuk::platform::Platform;
    pub fn layout(size: (f32, f32)) -> Layout;                // Layout { main, compare, size, target }
    pub fn show<T: ComponentHandle + 'static>(ui: &T, log: LogFn);
    pub fn install(chrome: &Chrome);
    pub fn hwnd_value(window: &slint::Window) -> Option<isize>;
}
// feature `control` (implies `quiet`)
pub mod control {
    pub type Log = LogFn;
    pub struct Options { pub literal_quiet: bool }
    pub enum Answer { Now(Value), Later }
    pub struct Reply { .. }                                   // Send; Reply::send(self, Result<Value, String>) from any thread
    pub struct Target { pub hwnd: isize, pub suffix: Option<String> }
    pub type Targets = Box<dyn Fn() -> Vec<Target>>;
    pub fn start(opts: Options, log: Log, main_hwnd: Box<dyn Fn() -> Option<isize>>,
                 handler: impl Fn(&str, &[&str], Reply) -> Result<Answer, String> + 'static);
    pub fn start_with_targets(opts: Options, log: Log, targets: Targets, handler: impl Fn(..same..) + 'static);
    pub struct Picture { pub width: u32, pub height: u32, pub bgra: Vec<u8> }   // Picture::pixel(x, y) -> Option<[r, g, b, a]>
    pub fn capture(hwnd: isize) -> Result<Picture, String>;   // blocks on the window thread: call from a helper thread
    pub fn write_png(path: &Path, pic: &Picture) -> Result<(), String>;
}
```

- `handler(cmd, words, reply)`: `cmd` is the first word of the line, `words` the rest split on whitespace. `Err(text)` becomes an `"ok":false` line. `Answer::Later` means the handler kept `reply` (the gallery's `stats`, `profile`, `perf` do). Built-ins run before the handler, and the handler never sees `shot`, `pixel` or `quit`.
- Wire format unchanged (byte-compatible with the gallery scripts): `{"t":…,"ev":"control","n":<n>,"cmd":"<line as read>","ok":true,"result":{…}}` or `"ok":false,"error":"…"`. `shot` result: `{"files":[{path, compare, width, height}]}`.
- **Security rules kept.**
  - `start` does nothing and logs `control-refused` (field `why`) when `Options::literal_quiet` is false. Nothing is installed and no reader thread starts.
  - The channel never calls a focus API and moves no cursor.
  - Quiet mode: windows are created inactive and without a taskbar button, on the second monitor. `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` are set before the first show and again after winit's `apply_diff` (after `ShowWindow`, on every window event, and at +50 ms and +400 ms). The 2 s fallback is a no-op once shown.
  - `bring_to_front` stays the app's own suppression (the gallery's `App::bring_to_front`, the template's `App::bring_to_front`). The kit does not call it anywhere.

### Differences from what the template calls, and from §6.1

The template compiles against the shipped API without a change. A scratch example with the exact call shapes of `templates/app/src/{main,control,app}.rs` (`quiet::enabled`, `platform`, `install`, `show` with `Rc::new(move |ev, data| …)`, `hwnd_value`, `control::start` with the `Box::new(move || …)` main-window closure and the `move |cmd, words, _reply|` handler returning `.map(Answer::Now)`) passed `cargo check -p nuk-shell --features control` and was deleted. The template's `test-control = ["nuk-shell/quiet", "nuk-shell/control"]` is right (`control` already implies `quiet`; both lines are harmless). Differences from the §6.1 text, for WP3 to reconcile in the spec:

1. **Two additions.** `Target`, `Targets` and `start_with_targets`: the gallery's `shot` also writes the compare window (`<stem>-compare.png`, `"compare": true` in the result), so the kit takes a list of windows. `start` is `start_with_targets` with one main window.
2. **`Picture::pixel` returns `Option<[r, g, b, a]>`** (RGBA, bounds-checked), not BGRA.
3. **`control-ready` carries `{"builtin": "shot pixel quit"}`** instead of the gallery's old list of every command. No script reads it (`common.ps1` waits for the event name).
4. **`Log` is `quiet::LogFn`** (one type for `quiet::show` and `control::start`).
5. §6.1's table says `start(opts, log, handler)`; its code block has the four-argument form. The four-argument form is what shipped.

## `builtin_theme`

```rust
ThemeStoreConfig::new(app_id)
    .builtin_theme("my-app-dark", include_str!("../themes/brand-dark.json"))
    .default_theme("builtin:my-app-dark")
```

- **Where it lives.** `ThemeStoreConfig.app_builtins: Vec<(String, &'static str)>`; `ThemeStore::new` loads them after the kit's two, with one new function (`app_builtin` in `theme/mod.rs`) that parses the file and calls `parse::compose(header, Some(base), app_strict)` over the kit built-in it extends, exactly as a user theme is composed. They go into the same `builtins` and `builtin_built` vectors. **`resolve`, the compose rules and `edit.rs` are untouched**, so the stop rule of §12 did not trigger and the §4.9 fallback is not needed. The only other sites: the `default_theme` check in `new` and `doc_of` (below).
- **Listing.** Kit built-ins first, then the app's in call order, ids `builtin:<stem>`, `Origin::Builtin`, `ThemeStatus::Ok` (B1).
- **Loading rules** (`StoreError::Builtin { id, message }`, B4, B7): the stem is `^[a-z0-9-]{1,48}$`, not a kit built-in's stem, not used twice. The file must load with no diagnostic at all (a warning, a clamped value, a bad colour and an unknown key are all refused). It must `extends` a kit built-in; the base cannot be a user theme or another app theme (an app theme cannot be a base of an app theme). With `app_defaults` registered, unknown `app` keys warn, so they are refused.
- **The rest of the store treats it as a built-in.** B2: select persists `builtin:<stem>` and a new store restores it; an app that stops shipping it gets the default and a `Fallback` while the saved id stays. B5: a user theme may `extends: builtin:<stem>` (chain depth 2, inside the limit of 4; if the app stops shipping it the user theme is `Broken(1)`). B6: `default_theme` may name it; a stem nobody ships is `StoreError::DefaultTheme`.
- **App token defaults.** A theme takes the `app_defaults` of the kit built-in it extends (`"dark"`, `"light"` tags work by mode), and its own `app` section merges over them. Tags `builtin:<app stem>` in `app_defaults` are still refused (`StoreError::AppDefaults`): the template does not use them.
- **The editor** (B3, test in `edit/tests.rs`). `ThemeStore::doc_of` returns, for an app built-in, the **merged** kit (the kit built-in's values under the app theme's) and the file's own `app` section, with `extends: None`. The editor then opens it as it opens a kit built-in: one complete document, read-only, previewed when opened, the Check tab works, `set`, `save`, `delete` give `ReadOnly`. Duplicate writes `extends: builtin:<stem>` and no overrides; the copy opens editable with the app theme's values inherited. **Known limitation:** the "inherited from …" line of a user theme that extends an app built-in names the app theme for every value (also for those that come from Liquid underneath), because the editor's chain stops at a built-in. The values are right.
- **Messages.** `StoreError::Builtin`'s `Display` lost the words "(kit bug)", since it can now be the app's file. The doc comment says so. No test matched that text.
- **Test accents.** An orange `#ff8a00` brand accent fails the contrast pair "accent on the thumb: checked Segmented label" (3.94:1); the B3 test uses `#ffc83d`. The template's own test T1 catches the same thing by pair name.

## `nuk::notices::THIRD_PARTY`

A `&str` built with `concat!` and `include_str!("../ui/fonts/OFL.txt")`, 169 lines, longest 117 characters (the lines are hard-wrapped at 120; a narrower view wraps them itself). Content in order:

1. **native-ui-kit**: "Copyright (c) 2026 native-ui-kit contributors. Licensed under MIT OR Apache-2.0; you may use it under either licence", then the MIT permission text (the permission notice must travel with binaries).
2. **JetBrainsMono Nerd Font (SIL OFL 1.1)**: which files, JetBrains Mono 2.304, Nerd Fonts v3.5.1, then the whole of `OFL.txt` (title "SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007", "Copyright 2020 The JetBrains Mono Project Authors").
3. **Icon sets of the patched font**: the 14-row table of `ui/fonts/README.md` (Codicons CC BY 4.0, Devicons MIT, extraglyphs MIT, Font Awesome CC BY 4.0, Font Awesome Extension MIT, Font Logos unlicensed, MaterialDesign Apache 2.0, Octicons MIT, Seti and original MIT, Pomicons OFL 1.1 (Reserved Font Name), Powerline Extra MIT, Powerline Symbols MIT, Power Symbols IEC MIT, Weather Icons OFL 1.1), with the sentence that the program uses none of them.
4. **Lucide (ISC)**: the ISC text of `ui/icons/NOTICE.md`, with "icons redrawn from Lucide carry this notice". No bundled icon is a Lucide icon yet (that file says so); the text is in so the first one needs no code change.

Not in it: the Slint notice (it depends on the app's own licence choice; the template's About card adds it) and a repository URL for the kit (none exists yet; add it when the remote does).

Tests (`notices.rs`): the OFL text is contained whole and its title is there; every row of the font README's table is in; the MIT permission text and copyright line equal `LICENSE-MIT`; the ISC text equals `ui/icons/NOTICE.md`; no line is over 120 characters. A change to any of the four source files fails a test, so the text cannot drift.

## Checks

```
RUSTFLAGS=-D warnings cargo build --workspace --all-targets                      Finished
cargo clippy --workspace --all-targets -- -D warnings                            Finished
cargo clippy -p nuk-shell --no-default-features --features control,renderer-femtovg-wgpu --all-targets -- -D warnings   Finished
cargo clippy -p nuk-shell --no-default-features --features quiet,renderer-femtovg-wgpu --all-targets -- -D warnings     Finished
cargo clippy -p nuk-gallery --all-targets --features test-control -- -D warnings Finished
cargo build -p nuk-shell --no-default-features --features chrome,renderer-femtovg-wgpu   Finished (quiet and control off)
cargo build -p nuk-gallery --features test-control                               Finished
cargo test --workspace                                                           all ok (nuk 197 passed, nuk-shell 41, gallery 14)
cargo test -p nuk --features theme-edit                                          181 passed (B1 to B7, notices, B3)
cargo test -p nuk-shell --features chrome,tray,autostart,single-instance,dialogs,quiet,control,renderer-femtovg-wgpu   49 passed
cargo test -p nuk-gallery --features test-control                                23 passed
cargo test -p nuk-tests --test slint | Select-String "^(FAIL|SKIP)"              (nothing)
```

Tests added: `b1_app_built_ins_are_listed_after_the_kit_s`, `app_built_ins_take_the_app_defaults_of_their_base`, `b4_a_bad_app_built_in_is_refused`, `b5_a_user_theme_may_extend_an_app_built_in`, `b6_default_theme_may_name_an_app_built_in`, `b7_a_bad_or_clashing_stem_is_refused` (`theme/tests.rs`); `b2_an_app_built_in_is_persisted_and_restored` (`theme/files/tests.rs`); `b3_an_app_built_in_is_read_only_and_duplicates_as_an_extension` (`theme/edit/tests.rs`, with a `build_with` helper); four tests in `notices.rs`; seven in `control.rs` (built-in parsing, a shot path with spaces, bad lines and the app's commands, RGBA and the pixel bounds, the suffix path, a PNG written and read back, the channel refuses to start without the literal flag); the placement tests moved with `quiet.rs`.

GUI checks, each through `gallery\scripts\run-watched.ps1` (builds into `target\gui-test`, watcher on):

| Script | Result | Watcher |
|---|---|---|
| `check-themes.ps1` | 23 PASS, `0 check(s) failed` | exit 0, 0 foreground-pid changes, 0 cursor-clip changes |
| `check-compare.ps1` | 11 PASS, `0 check(s) failed` (both windows inactive, shot of both, `-compare.png` written) | exit 0, 0 changes |
| `check-autostart.ps1` | 6 PASS, `0 check(s) failed` (no Run value left) | exit 0, 0 changes |
| `check-phase4.ps1` | 10 sub-scripts, each `0 check(s) failed` | **exit 2**, see below |

**The `check-phase4` watcher exit 2 was not the gallery.** The watcher saw the foreground process change from `a game` (pid 38568) to another app window (pid 26508, `another app`) at one instant during the `check-phase3 perf` part, and the cursor clip of the game (`0,0,2560,1440`) released with it. That is the owner changing window on a machine in use. The gallery log of that run has `quiet-shown` with `fg_pid_before == fg_pid_after == 38568`, and `quiet-settled` at +50 ms and +400 ms with `fg_pid` 38568. Across the gallery logs of these runs there are 34 `quiet-shown` lines, none with a foreground change, and no `quiet-fallback`. pid 26508 is another app process, not a gallery process. Noted as the brief says, and continued. The scripts' own checks all passed; I did not rerun `check-phase4` (the owner is in a game and a rerun would only repeat the same load).

The shots the scripts write go to `docs\design\phase-*-shots\`, which are git-ignored; `git status` shows only the files below.

## Files changed

- `crates/nuk-shell/Cargo.toml`: features `quiet`, `control`; optional `serde_json`, `png`.
- `crates/nuk-shell/src/lib.rs`: the two modules, docs.
- `crates/nuk-shell/src/quiet.rs` (new, moved), `crates/nuk-shell/src/control.rs` (new).
- `crates/nuk/src/lib.rs`: `pub mod notices`. `crates/nuk/src/notices.rs` (new).
- `crates/nuk/src/theme/mod.rs`: `builtin_theme`, `app_builtin`, the `default_theme` check, `doc_of`, docs of `StoreError::Builtin`.
- `crates/nuk/src/theme/{tests.rs,files/tests.rs,edit/tests.rs}`: B1 to B7.
- `gallery/Cargo.toml`, `gallery/src/{main.rs,app.rs,control.rs,measure.rs}`; `gallery/src/quiet.rs` deleted.
- `Cargo.lock`: `nuk-shell` gains `png` and `serde_json`, the gallery loses `png` and `windows` (no new package).
- `docs/design/phase-5-notes-wp1.md` (this file).

## Left for WP3 and the orchestrator

- Reconcile §6.1 in the spec with section "Differences" above.
- `docs/design/phase-2-skeleton-notes.md` ("Gallery: quiet mode", "Test channel") still says `gallery/src/quiet.rs` and `gallery/src/control.rs`: both moved in part (not edited here, not in WP1's file list).
- The `-D warnings` template build and the generated `T1` test are WP2/WP3's; I could not run them (cargo-generate is not installed here).
