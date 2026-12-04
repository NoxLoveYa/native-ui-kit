# Executable sizes of the HIG redesign (WP7): a throwaway one-Button app built outside the workspace (a Window, KitRoot and one Button;
# `nuk` + `slint` only, the repo's Cargo.lock, release with the kit's profile: opt-level 3, thin LTO, codegen-units 1, strip), the release
# gallery (the test-control build the perf A/B uses) and the template samples of the last proof. It builds nothing but the one-Button app.
#   powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\measure-exe-sizes.ps1
# The app lives in target\template-check\size-min (git-ignored) and shares the template samples' CARGO_TARGET_DIR
# (target\template-check\target: separate workspaces, docs\dev\build-and-check.md), so the dependencies are built once.
# Before v2 (Phase 4 WP1b, no SemiBold face): the same app was 24 048 640 B.
$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = (Resolve-Path (Join-Path $Here "..\..")).Path
$Dir = Join-Path $Root "target\template-check\size-min"
$Target = Join-Path $Root "target\template-check\target"
$kit = ($Root -replace "\\", "/")
New-Item -ItemType Directory -Force (Join-Path $Dir "src"), (Join-Path $Dir "ui") | Out-Null
@"
[package]
name = "size-min"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[dependencies]
nuk = { path = "$kit/crates/nuk", default-features = false, features = ["renderer-femtovg-wgpu"] }
slint = { version = "=1.19.1", default-features = false, features = ["std", "compat-1-18", "backend-winit", "accessibility"] }

[build-dependencies]
nuk-build = { path = "$kit/crates/nuk-build" }

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true
panic = "unwind"
"@ | Set-Content (Join-Path $Dir "Cargo.toml") -Encoding ascii
"fn main() {`n    nuk_build::compile(`"ui/app.slint`").expect(`"compiling ui/app.slint`");`n}" | Set-Content (Join-Path $Dir "build.rs") -Encoding ascii
"slint::include_modules!();`n`nfn main() {`n    let ui = AppWindow::new().unwrap();`n    ui.run().unwrap();`n}" | Set-Content (Join-Path $Dir "src\main.rs") -Encoding ascii
@"
import { Theme } from "@nuk/tokens.slint";
import { KitRoot } from "@nuk/root.slint";
import { Button } from "@nuk/button.slint";

export component AppWindow inherits Window {
    default-font-family: Theme.t.font.family;
    default-font-size: Theme.t.font.body;
    KitRoot {
        Button { text: "Go"; }
    }
}
"@ | Set-Content (Join-Path $Dir "ui\app.slint") -Encoding ascii
Copy-Item (Join-Path $Root "Cargo.lock") (Join-Path $Dir "Cargo.lock") -Force

Push-Location $Dir
try {
    $env:CARGO_TARGET_DIR = $Target
    $env:CARGO_BUILD_WARNINGS = "deny"
    # cargo writes its progress to stderr: with "Stop" that would end the script at the first line
    $ErrorActionPreference = "Continue"
    & cargo build --release 2>&1 | ForEach-Object { "$_" } | Select-Object -Last 4
    $code = $LASTEXITCODE
    $ErrorActionPreference = "Stop"
    if ($code -ne 0) { throw "cargo build --release failed in $Dir" }
} finally {
    Remove-Item Env:CARGO_TARGET_DIR, Env:CARGO_BUILD_WARNINGS -ErrorAction SilentlyContinue
    Pop-Location
}

function Size([string]$label, [string]$path) {
    if (Test-Path $path) {
        $n = (Get-Item $path).Length
        "{0,-52} {1,12:N0} B  {2,6:N2} MiB" -f $label, $n, ($n / 1MB)
    } else { "{0,-52} (not built)" -f $label }
}
"---- sizes (release, strip) ----"
Size "one-Button app (v2, with SemiBold)" (Join-Path $Target "release\size-min.exe")
"{0,-52} {1,12:N0} B  {2,6:N2} MiB" -f "one-Button app (Phase 4 WP1b, before v2)", 24048640, (24048640 / 1MB)
Size "release gallery + test-control" (Join-Path $Root "target\gui-test\nuk-gallery-release.exe")
foreach ($n in "tpl-full", "tpl-minimal", "tpl-rf") { Size "template sample $n (WP6 proof)" (Join-Path $Root "target\template-check\bin\$n.exe") }
