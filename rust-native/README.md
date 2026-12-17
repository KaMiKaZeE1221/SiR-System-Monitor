# SiR System Monitor native Rust renderer

This is the no-WebView desktop renderer being built alongside the Tauri compatibility preview.

The compatibility preview proved that moving the host process to Rust does not materially reduce total memory while the desktop UI still runs in WebView2. This renderer uses `eframe`/`egui` directly and therefore starts no Edge/WebView2 browser, renderer, GPU, or utility processes.

Status (2.0.0-beta.1, published as a GitHub pre-release): the dashboard, themes and styles, layout presets and Summary mode, graphs, alerts, overlay, Fan Control, profiles, Import/Export (including Electron 1.4.x backups), Web Monitor with its own Browser View layout, Discord Rich Presence, tray, hotkeys, logging and the in-app updater are all native. [`PARITY.md`](./PARITY.md) lists every item compared with the Electron app and what is not ported yet.

Build from the repository root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-rust-native.ps1
```

The build command compiles the sensor compatibility resources, produces the
optimized native executable, and copies the sensor sidecar beside it.

Build the installer (NSIS 3) and its `latest.yml` into `V<version>\`:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-rust-native-installer.ps1
```

Publishing a release: attach both the setup `.exe` and `latest.yml` to the GitHub release. The app reads `releases/latest/download/latest.yml`, so only the newest non-pre-release is offered to users.

The first measured live run used **202.5 MB total working set / 223.5 MB private
memory across 5 processes**, compared with **579.8 MB / 375 MB across 12
processes** for the optimized Tauri/WebView2 compatibility preview on the same
system. Both runs included the standard sensor host and PresentMon path.
