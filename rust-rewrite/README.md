# SiR System Monitor — Rust/Tauri rebuild

This folder contains the side-by-side Tauri compatibility rebuild. It does not
replace the supported Electron 1.4.1 release. It now serves as the full-feature
behavior reference while the no-WebView [native Rust renderer](../rust-native/README.md)
is brought to parity.

## Current preview

The 0.1.0 preview now runs the complete SiR dashboard in WebView2 while Rust
owns the desktop lifecycle and Windows integrations. Its data and settings use
the separate `com.sir.systemmonitor.rustpreview` application directory, so it
cannot overwrite an installed 1.4.1 profile.

| Area | Current state |
|---|---|
| Dashboard, themes, custom colours, layouts and profiles | Mature UI running in Tauri/WebView2 |
| Sensor selection, search, rename, ordering, graphs, alerts and Summary mode | Migrated |
| Built-in and Enhanced sensors | Live through the bundled SiR collector compatibility sidecar |
| PresentMon, ADLX, LibreHardwareMonitor, PawnIO, HID PSU and fan-control hardware bridges | Retained through the sidecar |
| Web Monitor | Native Rust HTTP service with authentication, read-only mode, live payloads and session-stat reset |
| Overlay | Native transparent, always-on-top Tauri window with live updates, sizing, placement, click-through locking, dragging and a global hotkey |
| Tray, close/minimize-to-tray, single-instance handling, startup delay and administrator relaunch | Migrated |
| Discord Rich Presence | Migrated |
| Diagnostics and support bundles | Six native tests plus a privacy-scrubbed ZIP |
| Crash recovery | Heartbeat watchdog with sleep/resume grace and crash-loop protection |
| Renderer recovery | Health acknowledgements, automatic WebView reload and guarded full-process restart |
| Performance controls | Persisted GPU-acceleration troubleshooting mode and cache clearing with settings preservation |
| Readable logging | Timestamped install-directory log with automatic application-data fallback |
| App telemetry | Process-tree memory accounting including WebView2 and the sensor sidecar |
| Updates | Safe GitHub release check and manual download link |
| Installer | Side-by-side x64 NSIS preview installer |

The collector remains a compatibility sidecar intentionally. Replacing proven
vendor and Windows hardware bridges simply to remove every managed component
would reduce hardware coverage and fan-control safety. Individual collector
families can be replaced incrementally where a Rust implementation matches the
existing coverage.

## Memory result and renderer direction

The process-tree measurement matters more than the small Rust host executable.
With the normal collector set active, this optimized preview measured **579.8 MB
working set / 375 MB private memory across 12 processes** on the development
system. WebView2 owns most of that total through its browser, renderer, GPU and
utility processes, so additional JavaScript minification cannot deliver the
intended low-memory result.

The new native renderer displayed the same live standard sensor snapshot at
**202.5 MB working set / 223.5 MB private memory across 5 processes**, without
any Edge/WebView2 processes. This Tauri build remains available as a mature
compatibility preview and parity reference; the native renderer is the actual
low-memory replacement path.

## Remaining release blockers

- Validate fan-control write paths, BIOS handoff, sleep/resume and fault cases
  across a broader AMD, Intel and NVIDIA hardware sample.
- Port or deliberately retire the optional legacy RTSS, AIDA64 and HWiNFO
  shared-memory providers. The bundled native collector and PresentMon path are
  already available.
- Replace the manual update handoff with signed Tauri updater artifacts and a
  release signing key. Electron update packages cannot safely update the Rust
  application.
- Complete installed-upgrade, uninstall, startup elevation and Windows 10/11
  installer testing before promoting this over 1.4.1.

## Build and verify

Rust stable MSVC and Microsoft C++ Build Tools are required.

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-rust-preview.ps1
powershell -ExecutionPolicy Bypass -File .\scripts\build-rust-preview.ps1 -Release
npm run test:rust-preview
npm run rust:bundle
```

The optimized executable is written to:

`rust-rewrite\src-tauri\target\release\sir-system-monitor-rust.exe`

Keep the generated `resources` directory beside a loose executable. It contains
the temporary compatibility sensor host and its hardware-provider files.

To produce the NSIS installer directly with the Tauri CLI after generating the
UI and resources:

```powershell
npx --yes @tauri-apps/cli@2.13.0 build --bundles nsis
```

The installer is written to:

`rust-rewrite\src-tauri\target\release\bundle\nsis\SiR System Monitor Rust Preview_0.1.0_x64-setup.exe`

## Verification completed in this milestone

- Rust unit tests and `cargo clippy --all-targets -- -D warnings` pass.
- The release process starts one UI process, one sensor collector and one crash
  watcher, then removes both child processes during a normal close.
- A forced main-process termination is recovered automatically; the replacement
  process re-establishes one collector and one watchdog and then shuts down
  cleanly.
- The Web Monitor page, live API payload, authentication and session reset are
  covered by native tests.

