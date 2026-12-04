# Build-TestGallery: builds the gallery with the stdin control channel (cargo feature `test-control`) in the normal
# `target` folder, and returns the path of a COPY of the exe in target\gui-test. The copy is what a GUI run starts: a
# later `cargo build` (a plain one overwrites the exe without the channel) cannot swap it out in the middle of a run.
#
# Dot-source it:   . (Join-Path $Here "build-test-gallery.ps1")      ($Here = this folder)
#
# Debug: `cargo build --workspace --features nuk-gallery/test-control`, the same build world as `cargo kit-gui`,
# `cargo kit-test` and `cargo kit-lint` (docs/dev/build-and-check.md), so nothing is compiled twice.
# -Release (the perf A/B only): `cargo build --release -p nuk-gallery --features test-control` into the normal
# `target\release`. No private CARGO_TARGET_DIR / --target-dir.
function Build-TestGallery([string]$Root, [switch]$Release) {
    Push-Location $Root
    try {
        if ($Release) { $cargoArgs = @("build", "-q", "--release", "-p", "nuk-gallery", "--features", "test-control", "--message-format=json") }
        else { $cargoArgs = @("build", "-q", "--workspace", "--features", "nuk-gallery/test-control", "--message-format=json") }
        # stdout is the JSON stream; stderr (progress, diagnostics) goes to the console.
        $lines = @(& cargo @cargoArgs)
        if ($LASTEXITCODE -ne 0) { throw "building the test-control gallery failed (cargo $($cargoArgs -join ' '))" }
    } finally { Pop-Location }
    $exe = $null
    foreach ($line in $lines) {
        if (-not ($line -like '{*')) { continue }
        $m = $line | ConvertFrom-Json
        if ($m.reason -eq "compiler-artifact" -and $m.target.name -eq "nuk-gallery" -and $m.target.kind -contains "bin" -and $m.executable) { $exe = $m.executable }
    }
    if (-not $exe) { throw "cargo reported no nuk-gallery executable" }   # a fresh build still reports its artifacts
    $dest = Join-Path $Root $(if ($Release) { "target\gui-test\nuk-gallery-release.exe" } else { "target\gui-test\nuk-gallery.exe" })
    New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
    Copy-Item $exe $dest -Force
    return $dest
}
