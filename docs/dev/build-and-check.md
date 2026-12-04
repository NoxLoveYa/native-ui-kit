# Build and check: the standard sequence

Every agent and every package check uses this sequence. It builds **two** cargo worlds (about 334 s cold with the test
runs, about 104 s after a small edit, measured on E: on a quiet machine). The old sequence built 6 to 7 worlds
(about 610 s cold, 213 s per edit) and one world cost 18 GB of disk; with the dev profile below it is 7 GB.

## The sequence

```powershell
$env:CARGO_BUILD_WARNINGS = "deny"
cargo clippy --workspace --all-targets
cargo test --workspace > "$env:TEMP\nuk-test.log"; $code = $LASTEXITCODE
Select-String '^(FAIL|SKIP) |test result' "$env:TEMP\nuk-test.log"
Remove-Item Env:CARGO_BUILD_WARNINGS
```

- `cargo clippy` is world 1 (check build). `cargo test` is world 2 (test build, which also runs the Slint harness).
- The pass condition: `$code` is 0, no `FAIL` and no `SKIP` line, every `test result` is `ok`.
- A package that owns check ids reads its own lines from the same log:
  `Select-String '^(PASS|FAIL|SKIP) (<ids>)' "$env:TEMP\nuk-test.log"`.
- The Slint harness (`tests/tests/slint.rs`, `harness = false`) prints one `PASS`/`FAIL`/`SKIP` line per check. Read those
  lines from the run above. Do not run it a second time.

Short aliases (`.cargo/config.toml`, aliases only): `cargo kit-lint` is the clippy line, `cargo kit-test` is the test
line, `cargo kit-gui` builds the gallery with the test channel in the same world as `cargo kit-test` and `cargo kit-lint`
(`cargo build --workspace --features nuk-gallery/test-control`).

## GUI scripts

Run every GUI script through the watcher. Nothing else starts the gallery:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-themes.ps1
```

`run-watched.ps1` takes the GUI lock (a `Local\` mutex: per logon session, not machine-wide), builds the gallery with
`cargo build --workspace --features nuk-gallery/test-control --message-format=json-render-diagnostics` in the normal
`target` (the artifact stream on stdout, the compiler's errors and warnings as text on stderr), copies the
`nuk-gallery` executable it reports to `target\gui-test\nuk-gallery.exe` (so a later workspace build cannot swap the exe
in the middle of a run), points `NUK_GALLERY_EXE` at the copy and runs the watcher around the script. The scripts run
quiet: no focus API, no UI Automation, no input injection. On watcher exit code 2, look at the `quiet-shown` line: if the
gallery did not take the focus, note it and continue.

`check-hig.ps1` is the HIG acceptance (every `shots-hig-wp*.ps1`, the objective picture checks, the perf A/B on the Typical screen, a picture of every page of the gallery); `check-phase4.ps1` is the Phase 3 and 4 regression and writes its pictures where `NUK_SHOTS_DIR` points (default `docs\design\phase-4-shots`; the HIG acceptance used `docs\design\phase-hig-shots\p4`, so the Phase 4 pictures stay as the "before"). Both exit non-zero when any script prints a FAIL line.

The perf A/B (`check-hig.ps1`, `check-phase3.ps1`, and `check-phase4.ps1` through it) needs a release gallery with the test channel. It is
built by `Build-TestGallery -Release` (`gallery\scripts\build-test-gallery.ps1`) into the normal `target\release`, and the
exe is copied to `target\gui-test\nuk-gallery-release.exe`. Nothing else builds release.

## Done check only

The acceptance of a phase or a wave adds the two default-feature builds, to prove the apps' default builds still compile:

```powershell
cargo check -p nuk-gallery
cargo check -p nuk-tests
```

Do not run them in a package check: they are two more worlds.

## Rules

- **Never set `RUSTFLAGS`.** A different `RUSTFLAGS` recompiles everything. Deny warnings with
  `$env:CARGO_BUILD_WARNINGS = "deny"` (it does not change the compiler flags). Do not put it in a config file.
- **Never use a private `CARGO_TARGET_DIR` or `--target-dir`.** One `target` for the whole workspace. Two agents that
  need it at once wait for cargo's lock: that is cheaper than a second 7 GB world. (The template samples keep their own
  `target\template-check\target` because they are separate workspaces.)
- **Never run `cargo test --workspace --test slint`.** `--test` selects test targets only, which changes the set of
  built targets and is another world. The harness already ran inside `cargo test --workspace`.
- **Read the harness lines from the same test run** instead of running it twice.
- **Keep the global `jobs = 8`** of `~/.cargo/config.toml`. Do not pass `-j`, and do not set `build.jobs` here.
- **Do not run `-p <crate>` builds with another feature set.** Different `-p` feature sets fork the heavy stack
  (`windows` to fontique, i-slint-core and wgpu-hal): each fork is a full compile and 7 GB of disk. The workspace
  commands unify the features once. `tests/Cargo.toml` therefore carries the `windows` feature `Win32_Storage_Xps`, so
  `--features nuk-gallery/test-control` is the same world as the plain workspace build.
- **Do not add a `#[test]` to the `nuk-tests` library.** Its library has `test = false`; a check goes into
  `tests/tests/checks/` and runs in the Slint harness.
- **Do not put a linker, rustflags, a profile or `build.warnings` in `.cargo/config.toml`.** The template samples under
  `target\template-check\` read it too. Profiles live in the root `Cargo.toml` (`[profile.dev]` has
  `debug = "line-tables-only"`, dependencies have no debug info; `[profile.release]` is unchanged, and apps are their own
  `[workspace]`, so they never read the dev profile).

## Follow-up (not done)

Move the unit tests out of the gallery bin (`gallery/src`), so the gallery bin is not compiled a second time as a test
target. The gallery bin holds 33 MB of generated Slint code, and compiling it takes about 64 s on one core in each of the
check, test and build worlds. A lib crate for the testable gallery code (or moving those tests into `nuk-tests`) removes
one of those compiles.
