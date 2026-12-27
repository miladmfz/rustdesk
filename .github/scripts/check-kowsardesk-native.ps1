# Native library check only. The release workflow also builds the Flutter shell and hardware codecs.
[CmdletBinding()]
param(
    [string]$VcpkgRoot = $env:VCPKG_ROOT,
    [string]$ClangDir = $env:LIBCLANG_PATH,
    [switch]$InstallDependencies,
    [switch]$Build,
    [switch]$Test
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
if (!$VcpkgRoot) { $VcpkgRoot = Join-Path (Split-Path $root) 'kd-vcpkg' }
if (!$ClangDir) { $ClangDir = Join-Path $VcpkgRoot 'downloads/tools/clang/clang-15.0.6/bin' }
$old = @($env:VCPKG_ROOT, $env:LIBCLANG_PATH, $env:BINDGEN_EXTRA_CLANG_ARGS)
Push-Location $root
try {
    $env:VCPKG_ROOT = (Resolve-Path $VcpkgRoot).Path
    if ($InstallDependencies) {
        $baseline = (Get-Content vcpkg.json -Raw | ConvertFrom-Json).'vcpkg-configuration'.'default-registry'.baseline
        if ((git -C $VcpkgRoot rev-parse HEAD) -ne $baseline) { throw "Use the pinned vcpkg revision $baseline" }
        & "$VcpkgRoot/vcpkg.exe" install --classic --triplet x64-windows-static --host-triplet x64-windows-static --overlay-ports=res/vcpkg --overlay-triplets=res/vcpkg-triplets opus libvpx libyuv aom libjpeg-turbo
        if ($LASTEXITCODE) { throw 'Native dependency build failed' }
    }
    $env:LIBCLANG_PATH = (Resolve-Path $ClangDir).Path
    if (!(Test-Path "$ClangDir/libclang.dll")) { throw "Provide -ClangDir containing libclang.dll" }
    # libclang may locate the Windows SDK without discovering the MSVC runtime headers.
    $vswhere = "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe"
    if (Test-Path $vswhere) {
        $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($vs) {
            $version = (Get-Content "$vs/VC/Auxiliary/Build/Microsoft.VCToolsVersion.default.txt" -Raw).Trim()
            $include = "$vs/VC/Tools/MSVC/$version/include".Replace('\','/')
            if (Test-Path "$include/vcruntime.h") {
                $env:BINDGEN_EXTRA_CLANG_ARGS = "$env:BINDGEN_EXTRA_CLANG_ARGS -isystem `"$include`""
            }
        }
    }
    foreach ($name in 'bridge_generated.rs','bridge_generated.io.rs') {
        if (!(Test-Path "src/$name")) { throw "Restore src/$name from matching bridge-artifact first" }
    }
    if ($Build -and $Test) { throw 'Choose one of -Build or -Test' }
    if ($Build) {
        cargo build --locked --lib --features flutter -j 4
    } elseif ($Test) {
        cargo test --locked --lib --features flutter kd_dual::tests -j 4
    } else {
        cargo check --locked --lib --features flutter -j 4
    }
    if ($LASTEXITCODE) { throw 'Native Rust check failed' }
} finally {
    $env:VCPKG_ROOT, $env:LIBCLANG_PATH, $env:BINDGEN_EXTRA_CLANG_ARGS = $old
    Pop-Location
}
