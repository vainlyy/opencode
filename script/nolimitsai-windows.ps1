#Requires -Version 7.3
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

if (-not $IsWindows -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw 'Run this build in native x64 PowerShell on Windows.'
}

$root = Split-Path -Parent $PSScriptRoot
$cli = Join-Path $root 'packages/cli'
$desktop = Join-Path $root 'packages/desktop'
$out = Join-Path $root 'dist/nolimitsai-beta'

# Initialize the x64 compiler, SDK tools, headers and library search paths together.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Visual Studio with the x64 C++ build tools is required.' }
Import-Module (Join-Path $vs 'Common7/Tools/Microsoft.VisualStudio.DevShell.dll')
Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64'
Get-Command -CommandType Application -Name bun.exe, cargo.exe, rustc.exe, cl.exe, rc.exe, mt.exe, fxc.exe, dxc.exe |
    Select-Object Name, Source

$env:OPENCODE_VERSION = '2.6.6-nolimits.1'
$env:OPENCODE_CHANNEL = 'beta'
Push-Location $cli
try {
    bun run script/build.ts --single --skip-install --skip-web-ui
} finally {
    Pop-Location
}

$cliDir = Join-Path $cli 'dist/cli-windows-x64'
$manifest = Get-Content -LiteralPath (Join-Path $cliDir 'package.json') -Raw | ConvertFrom-Json
if ($manifest.version -cne $env:OPENCODE_VERSION) {
    throw "Unexpected CLI package version: $($manifest.version)"
}
$cliExe = Join-Path $cliDir 'bin/opencode.exe'
if ((Get-Item -LiteralPath $cliExe).Length -eq 0) { throw "Empty CLI: $cliExe" }

$env:OPENCODE_RUNE_BUILD_CHANNEL = $env:OPENCODE_CHANNEL
$env:OPENCODE_RUNE_BUNDLE_ID = 'net.nolimitsai.desktop.beta'
$env:OPENCODE_RUNE_VERSION = $env:OPENCODE_VERSION
$env:OPENCODE_RUNE_WINDOW_TITLE = 'NoLimitsAI Beta'
# Keep locales embedded in the standalone exe instead of the installer's i18n directory.
$env:OPENCODE_RUNE_BUNDLE_ASSETS = '0'
$env:CARGO_TARGET_DIR = Join-Path $desktop 'target'
Push-Location $desktop
try {
    if ((rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') {
        throw 'The desktop requires a native x86_64-pc-windows-msvc Rust toolchain.'
    }
    cargo build --locked -p opencode-desktop --profile release-quick --no-default-features --features embed-plugins
} finally {
    Pop-Location
}

$app = Join-Path $env:CARGO_TARGET_DIR 'release-quick/opencode-desktop.exe'
if ((Get-Item -LiteralPath $app).Length -eq 0) { throw "Empty desktop: $app" }
$name = "NoLimitsAI-Beta-$env:OPENCODE_VERSION-windows-x64.zip"
$zip = Join-Path $out $name
New-Item -ItemType Directory -Force -Path $out | Out-Null
$stage = [IO.Directory]::CreateTempSubdirectory('nolimitsai-beta-').FullName
try {
    Copy-Item -LiteralPath $app -Destination $stage
    Copy-Item -LiteralPath $cliExe -Destination (Join-Path $stage 'opencode-cli.exe')
    Set-Content -LiteralPath (Join-Path $stage 'opencode-cli.version') -Value $manifest.version -Encoding ascii
    Copy-Item -LiteralPath (Join-Path $desktop 'apps/desktop/assets/icon-dev/art-512.png') -Destination (Join-Path $stage 'notification-icon.png')
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $desktop 'LICENSE') -Destination (Join-Path $stage 'LICENSE-desktop')
    Copy-Item -LiteralPath (Join-Path $desktop 'THIRD_PARTY_NOTICES.md') -Destination $stage
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -Force
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}

$sha = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$zip.sha256", "$sha  $name`n")
Write-Host "$sha  $name"
