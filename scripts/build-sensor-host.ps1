$ErrorActionPreference = 'Stop'

function Get-Sha256Hex([string] $Path) {
  $stream = [System.IO.File]::OpenRead($Path)
  try {
    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    try {
      return ([System.BitConverter]::ToString($sha256.ComputeHash($stream))).Replace('-', '')
    } finally {
      $sha256.Dispose()
    }
  } finally {
    $stream.Dispose()
  }
}

$workspaceRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$hostRoot = Join-Path $workspaceRoot 'sensor-host'
$outputRoot = Join-Path $hostRoot 'bin'
$objectRoot = Join-Path $hostRoot 'obj\lhm-v0.9.6'
$archivePath = Join-Path $objectRoot 'LibreHardwareMonitor.zip'
$pawnIoInstallerCachePath = Join-Path $objectRoot 'PawnIO_setup-2.2.0.exe'
$presentMonCachePath = Join-Path $objectRoot 'PresentMon-2.6.1-x64.exe'
$adlxWrapperCachePath = Join-Path $objectRoot 'ADLXWrapper.dll'
$adlxBindingsCachePath = Join-Path $objectRoot 'ADLXCSharpBind.dll'
$extractRoot = Join-Path $objectRoot 'unpacked'
$sourcePaths = @(
  (Join-Path $hostRoot 'AmdAdlxFanController.cs'),
  (Join-Path $hostRoot 'HardwareDeviceCatalog.cs'),
  (Join-Path $hostRoot 'PresentMonFpsReader.cs'),
  (Join-Path $hostRoot 'PsuReaders.cs'),
  (Join-Path $hostRoot 'Program.cs')
)
$configPath = Join-Path $hostRoot 'SiR.SensorHost.exe.config'
$noticePath = Join-Path $hostRoot 'THIRD-PARTY-NOTICES.md'
$hardwareSupportPath = Join-Path $hostRoot 'HARDWARE-SUPPORT.md'
$watchdogSourcePath = Join-Path $hostRoot 'WatchdogProgram.cs'
$compilerPath = 'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$downloadUrl = 'https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases/download/v0.9.6/LibreHardwareMonitor.zip'
$expectedHash = '086D9F1B5A99E643EDC2CFAAAC16051685B551E4C5AC0B32A57C58C0E529C001'
$pawnIoInstallerUrl = 'https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe'
$pawnIoInstallerExpectedHash = '1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032'
$presentMonUrl = 'https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe'
$presentMonExpectedHash = '809C339627136CB618B1C702A330045614D90BED42A9A4C74F0D817D8142845A'
$adlxSourceCommit = '2bb7729a935b7acc600dfce3a5b6340b6bddb9b1'
$adlxWrapperUrl = "https://raw.githubusercontent.com/Rem0o/FanControl.ADLX/$adlxSourceCommit/Dlls/ADLXWrapper.dll"
$adlxBindingsUrl = "https://raw.githubusercontent.com/Rem0o/FanControl.ADLX/$adlxSourceCommit/Dlls/ADLXCSharpBind.dll"
$adlxWrapperExpectedHash = 'CE742DA3C57A68896D300A45F040906A68990B7B09C5B82FF3883CAF2C155644'
$adlxBindingsExpectedHash = 'B7C39D1EB3E665826BA7121A3D74F952C8519C6AEE877EDF194E47AE625BC7CF'

if (-not (Test-Path -LiteralPath $compilerPath)) {
  throw "The .NET Framework C# compiler was not found at $compilerPath"
}

New-Item -ItemType Directory -Path $objectRoot -Force | Out-Null
New-Item -ItemType Directory -Path $outputRoot -Force | Out-Null

$downloadRequired = $true
if (Test-Path -LiteralPath $archivePath) {
  $currentHash = Get-Sha256Hex $archivePath
  $downloadRequired = $currentHash -ne $expectedHash
}

if ($downloadRequired) {
  Invoke-WebRequest -Headers @{ 'User-Agent' = 'SiR-System-Monitor-Build' } -Uri $downloadUrl -OutFile $archivePath
}

$archiveHash = Get-Sha256Hex $archivePath
if ($archiveHash -ne $expectedHash) {
  throw "LibreHardwareMonitor archive hash mismatch. Expected $expectedHash but received $archiveHash"
}

$pawnIoDownloadRequired = $true
if (Test-Path -LiteralPath $pawnIoInstallerCachePath) {
  $pawnIoCurrentHash = Get-Sha256Hex $pawnIoInstallerCachePath
  $pawnIoDownloadRequired = $pawnIoCurrentHash -ne $pawnIoInstallerExpectedHash
}

if ($pawnIoDownloadRequired) {
  Invoke-WebRequest -Headers @{ 'User-Agent' = 'SiR-System-Monitor-Build' } -Uri $pawnIoInstallerUrl -OutFile $pawnIoInstallerCachePath
}

$pawnIoInstallerHash = Get-Sha256Hex $pawnIoInstallerCachePath
if ($pawnIoInstallerHash -ne $pawnIoInstallerExpectedHash) {
  throw "PawnIO installer hash mismatch. Expected $pawnIoInstallerExpectedHash but received $pawnIoInstallerHash"
}

$presentMonDownloadRequired = $true
if (Test-Path -LiteralPath $presentMonCachePath) {
  $presentMonCurrentHash = Get-Sha256Hex $presentMonCachePath
  $presentMonDownloadRequired = $presentMonCurrentHash -ne $presentMonExpectedHash
}

if ($presentMonDownloadRequired) {
  Invoke-WebRequest -Headers @{ 'User-Agent' = 'SiR-System-Monitor-Build' } -Uri $presentMonUrl -OutFile $presentMonCachePath
}

$presentMonHash = Get-Sha256Hex $presentMonCachePath
if ($presentMonHash -ne $presentMonExpectedHash) {
  throw "PresentMon executable hash mismatch. Expected $presentMonExpectedHash but received $presentMonHash"
}

$adlxWrapperDownloadRequired = $true
if (Test-Path -LiteralPath $adlxWrapperCachePath) {
  $adlxWrapperCurrentHash = Get-Sha256Hex $adlxWrapperCachePath
  $adlxWrapperDownloadRequired = $adlxWrapperCurrentHash -ne $adlxWrapperExpectedHash
}

if ($adlxWrapperDownloadRequired) {
  Invoke-WebRequest -Headers @{ 'User-Agent' = 'SiR-System-Monitor-Build' } -Uri $adlxWrapperUrl -OutFile $adlxWrapperCachePath
}

$adlxWrapperHash = Get-Sha256Hex $adlxWrapperCachePath
if ($adlxWrapperHash -ne $adlxWrapperExpectedHash) {
  throw "ADLXWrapper.dll hash mismatch. Expected $adlxWrapperExpectedHash but received $adlxWrapperHash"
}

$adlxBindingsDownloadRequired = $true
if (Test-Path -LiteralPath $adlxBindingsCachePath) {
  $adlxBindingsCurrentHash = Get-Sha256Hex $adlxBindingsCachePath
  $adlxBindingsDownloadRequired = $adlxBindingsCurrentHash -ne $adlxBindingsExpectedHash
}

if ($adlxBindingsDownloadRequired) {
  Invoke-WebRequest -Headers @{ 'User-Agent' = 'SiR-System-Monitor-Build' } -Uri $adlxBindingsUrl -OutFile $adlxBindingsCachePath
}

$adlxBindingsHash = Get-Sha256Hex $adlxBindingsCachePath
if ($adlxBindingsHash -ne $adlxBindingsExpectedHash) {
  throw "ADLXCSharpBind.dll hash mismatch. Expected $adlxBindingsExpectedHash but received $adlxBindingsHash"
}

$resolvedObjectRoot = [System.IO.Path]::GetFullPath($objectRoot).TrimEnd('\') + '\'
$resolvedExtractRoot = [System.IO.Path]::GetFullPath($extractRoot)
if (-not $resolvedExtractRoot.StartsWith($resolvedObjectRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
  throw "Refusing to refresh sensor-host dependencies outside $resolvedObjectRoot"
}
if (Test-Path -LiteralPath $resolvedExtractRoot) {
  Remove-Item -LiteralPath $resolvedExtractRoot -Recurse -Force
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::ExtractToDirectory($archivePath, $resolvedExtractRoot)
# Remove the previous LibreHardwareMonitor dependencies first: its dependency set changes
# between versions.
Get-ChildItem -LiteralPath $outputRoot -Filter '*.dll' | Remove-Item -Force
Get-ChildItem -LiteralPath $extractRoot -Filter '*.dll' | Copy-Item -Destination $outputRoot -Force
$staleAdlxBindingsPath = Join-Path $outputRoot 'ADLXBindings.dll'
if (Test-Path -LiteralPath $staleAdlxBindingsPath) {
  Remove-Item -LiteralPath $staleAdlxBindingsPath -Force
}
Copy-Item -LiteralPath $adlxWrapperCachePath -Destination $outputRoot -Force
Copy-Item -LiteralPath $adlxBindingsCachePath -Destination $outputRoot -Force
Copy-Item -LiteralPath $pawnIoInstallerCachePath -Destination (Join-Path $outputRoot 'PawnIO_setup.exe') -Force
Copy-Item -LiteralPath $presentMonCachePath -Destination (Join-Path $outputRoot 'PresentMon.exe') -Force
Copy-Item -LiteralPath $configPath -Destination (Join-Path $outputRoot 'SiR.SensorHost.exe.config') -Force
Copy-Item -LiteralPath $noticePath -Destination (Join-Path $outputRoot 'THIRD-PARTY-NOTICES.md') -Force
Copy-Item -LiteralPath $hardwareSupportPath -Destination (Join-Path $outputRoot 'HARDWARE-SUPPORT.md') -Force

$libraryPath = Join-Path $outputRoot 'LibreHardwareMonitorLib.dll'
$hidSharpPath = Join-Path $outputRoot 'HidSharp.dll'
$executablePath = Join-Path $outputRoot 'SiR.SensorHost.exe'
$watchdogExecutablePath = Join-Path $outputRoot 'SiR.Watchdog.exe'

& $compilerPath `
  /nologo `
  /target:exe `
  /platform:x64 `
  /optimize+ `
  /out:$executablePath `
  /reference:System.Core.dll `
  /reference:System.Management.dll `
  /reference:System.Web.Extensions.dll `
  /reference:$libraryPath `
  /reference:$hidSharpPath `
  $sourcePaths

if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $executablePath)) {
  throw 'Sensor host compilation failed.'
}

& $compilerPath `
  /nologo `
  /target:winexe `
  /platform:anycpu `
  /optimize+ `
  /out:$watchdogExecutablePath `
  /reference:System.Core.dll `
  /reference:System.Management.dll `
  $watchdogSourcePath

if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $watchdogExecutablePath)) {
  throw 'Crash watchdog compilation failed.'
}

Write-Output "Built $executablePath"
Write-Output "Built $watchdogExecutablePath"
