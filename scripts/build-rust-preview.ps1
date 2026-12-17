param(
  [switch]$Release,
  [switch]$Bundle
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$previewRoot = Join-Path $root 'rust-rewrite'
$tauriRoot = Join-Path $previewRoot 'src-tauri'
$resourceRoot = Join-Path $tauriRoot 'resources\sensor-host'
$sensorHostRoot = Join-Path $root 'sensor-host\bin'
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'

& node.exe (Join-Path $PSScriptRoot 'build-rust-ui.js')
if ($LASTEXITCODE -ne 0) {
  throw "Rust UI generation failed with exit code $LASTEXITCODE."
}

if (-not (Test-Path -LiteralPath $cargo)) {
  throw 'Rust is not installed. Install Rust stable MSVC with rustup first.'
}
if (-not (Test-Path -LiteralPath (Join-Path $sensorHostRoot 'SiR.SensorHost.exe'))) {
  & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'build-sensor-host.ps1')
}

New-Item -ItemType Directory -Force -Path $resourceRoot | Out-Null
Copy-Item -Path (Join-Path $sensorHostRoot '*') -Destination $resourceRoot -Recurse -Force

$vsWhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vsInstall = if (Test-Path -LiteralPath $vsWhere) {
  & $vsWhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
} else {
  $null
}
if (-not $vsInstall) {
  throw 'Microsoft C++ Build Tools with Desktop development for C++ are required.'
}

$devShell = Join-Path $vsInstall 'Common7\Tools\VsDevCmd.bat'
$cargoArguments = if ($Release) { 'build --release' } else { 'build' }
$command = '"' + $devShell + '" -arch=x64 -host_arch=x64 >nul && "' + $cargo + '" ' + $cargoArguments
Push-Location -LiteralPath $tauriRoot
try {
  & cmd.exe /d /s /c $command
  if ($LASTEXITCODE -ne 0) {
    throw "Rust preview build failed with exit code $LASTEXITCODE."
  }
} finally {
  Pop-Location
}

$configuration = if ($Release) { 'release' } else { 'debug' }
$outputRoot = Join-Path $tauriRoot "target\$configuration"
$outputResources = Join-Path $outputRoot 'resources\sensor-host'
New-Item -ItemType Directory -Force -Path $outputResources | Out-Null
Copy-Item -Path (Join-Path $sensorHostRoot '*') -Destination $outputResources -Recurse -Force

Write-Host "Built $(Join-Path $outputRoot 'sir-system-monitor-rust.exe')"
Write-Host "Copied runtime sensor resources to $outputResources"

if ($Bundle) {
  if (-not $Release) {
    throw 'The Rust installer can only be bundled from a release build. Add -Release.'
  }
  $bundleCommand = '"' + $devShell + '" -arch=x64 -host_arch=x64 >nul && set "PATH=' + (Split-Path $cargo) + ';%PATH%" && npx --yes @tauri-apps/cli@2.13.0 build --bundles nsis'
  Push-Location -LiteralPath $tauriRoot
  try {
    & cmd.exe /d /s /c $bundleCommand
    if ($LASTEXITCODE -ne 0) {
      throw "Rust preview installer build failed with exit code $LASTEXITCODE."
    }
  } finally {
    Pop-Location
  }
  Write-Host "Built $(Join-Path $outputRoot 'bundle\nsis\SiR System Monitor Rust Preview_0.1.0_x64-setup.exe')"
}
