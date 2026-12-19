param(
    [switch]$Debug
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$manifest = Join-Path $repoRoot 'rust-native\Cargo.toml'
$sensorBuild = Join-Path $repoRoot 'scripts\build-sensor-host.ps1'

& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $sensorBuild
if ($LASTEXITCODE -ne 0) {
    throw "Sensor-host build failed with exit code $LASTEXITCODE."
}

$cargoArguments = @('build', '--manifest-path', $manifest)
if (-not $Debug) {
    $cargoArguments += '--release'
}
& cargo @cargoArguments
if ($LASTEXITCODE -ne 0) {
    throw "Native Rust build failed with exit code $LASTEXITCODE."
}

$profile = if ($Debug) { 'debug' } else { 'release' }
$outputDirectory = Join-Path $repoRoot "rust-native\target\$profile"
$sensorOutput = Join-Path $outputDirectory 'sensor-host'
if (Test-Path -LiteralPath $sensorOutput) {
    Remove-Item -LiteralPath $sensorOutput -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $sensorOutput | Out-Null
Copy-Item -Path (Join-Path $repoRoot 'sensor-host\bin\*') -Destination $sensorOutput -Recurse -Force

$executable = Join-Path $outputDirectory 'sir-system-monitor-native.exe'
Write-Host "Built $executable"
Write-Host "Copied runtime sensor resources to $sensorOutput"
