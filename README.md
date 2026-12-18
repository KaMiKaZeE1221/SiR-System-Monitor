<div align="center">
  <h1>SiR System Monitor</h1>
  <p><strong>Real-time hardware monitoring for Windows, your desktop, your overlay, and your browser.</strong></p>
  <p>
    <a href="https://github.com/KaMiKaZeE1221/SiR-System-Monitor/releases/latest"><img alt="Version 2.0.5" src="https://img.shields.io/badge/version-2.0.5-f97316?style=for-the-badge"></a>
    <a href="#requirements"><img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=for-the-badge&amp;logo=windows"></a>
    <a href="./LICENSE.txt"><img alt="GNU GPL v3" src="https://img.shields.io/badge/license-GPL--3.0-3DA639?style=for-the-badge"></a>
  </p>
  <p>
    <a href="https://github.com/KaMiKaZeE1221/SiR-System-Monitor/releases/latest">Download</a> ·
    <a href="./CHANGELOG.md">What's new</a> ·
    <a href="./sensor-host/HARDWARE-SUPPORT.md">Hardware support</a> ·
    <a href="./TERMS_OF_SERVICE.md">Terms</a> ·
    <a href="./PRIVACY_POLICY.md">Privacy</a> ·
    <a href="#screenshots">Screenshots</a>
  </p>
</div>

![SiR System Monitor dashboard using the Orange theme](./Screenshots/SiR_System_Monitor_Orange.png)

SiR System Monitor is an open-source Windows desktop app that combines live system telemetry, a configurable sensor dashboard, an on-screen display, alerts, and an optional browser monitor. Its bundled collector handles everyday monitoring without requiring another hardware-monitoring app to remain open.

> [!IMPORTANT]
> Two experimental Rust paths now live beside the stable Electron application. The [Tauri compatibility rebuild](./rust-rewrite/README.md) carries the mature interface and feature set, while the new [native Rust renderer](./rust-native/README.md) removes WebView2 entirely to deliver the memory reduction expected from a Rust rewrite. Version 2.0.0 makes the native Rust renderer the main release; the 1.4.1 Electron build remains available on the Releases page.

## Native Rust build (2.0.x)

Version 2.0.0 is the native Rust build, available from the [latest release](https://github.com/KaMiKaZeE1221/SiR-System-Monitor/releases/latest). It looks and works like the Electron app but runs without WebView2/Edge, so it uses a fraction of the memory.

- Download `SiR-System-Monitor-Native-Setup-2.0.5.exe`. It installs as **SiR System Monitor Native** beside the Electron app rather than replacing it; uninstall the 1.4.x app yourself once you have moved over.
- The installer installs or updates the bundled PawnIO 2.2.0 driver, removing an older PawnIO first.
- Bring your setup across with **Settings → Import**: backups exported from 1.4.x are converted automatically.
- Updates come from the same `latest.yml` release feed; the app verifies the installer's SHA-512 before running it.
- Build it yourself from the repository root with `scripts\build-rust-native.ps1`, and the installer with `scripts\build-rust-native-installer.ps1` (needs Rust, the .NET Framework build tools for the sensor host, and NSIS 3). See [`rust-native/README.md`](./rust-native/README.md) and [`rust-native/PARITY.md`](./rust-native/PARITY.md).

## At a glance

| | |
|---|---|
| **Built-in monitoring** | CPU, memory, storage, network, latency, system information, and supported digital PSUs without a separate monitoring app. |
| **Enhanced hardware access** | A bundled LibreHardwareMonitor backend adds supported temperatures, clocks, power, voltage, fans, SMART data, GPUs, and controllers. |
| **A dashboard that fits you** | Choose which sensors appear, search, rename, reorder, resize, group, and include them in the overlay. |
| **Desktop and web layouts** | Give normal and Summary modes their own Compact, Balanced, Wide, Stacked, or freely resized Custom layout in both the app and Web Monitor. |
| **Overlay and alerts** | Keep selected readings over other apps and highlight warning or critical threshold events. |
| **Guarded fan control** | Opt-in manual levels and temperature curves for explicitly supported writable channels, including curves driven by one sensor or the average of two. |
| **App telemetry** | Monitor SiR's own CPU/RAM use, uptime, process/window counts, refresh timing, sensor counts, active alerts, and Web Monitor connections. |
| **Built-in diagnostics** | Run support-oriented checks, copy a combined report, or create a privacy-scrubbed ZIP support bundle directly from the app. |
| **Layered crash recovery** | Automatically restarts a stalled sensor collector, reloads a failed dashboard/GPU renderer, or relaunches the full app after an unrecoverable crash. |
| **Configurable motion** | Independently control settings, dialog, Summary transition, and sensor-card icon animations, with matching Web Monitor behavior. |
| **Profiles and portability** | Save named profiles or export the complete setup to JSON for backup and transfer. |

Sensor groups include **FPS, CPU, GPU, Memory, PSU, Fans, Network, Ping, Drives, App, and Other**. FPS, generated-FPS, and frame-time values appear when an enabled source provides them. Generated FPS requires the game or display driver to expose an explicit generated-frame type to the bundled PresentMon collector; unsupported paths are left at zero rather than estimated.

## What's new in 1.4.1

- Separated fan-safety evaluation from low-level sensor refreshes so a blocked hardware device cannot also block fan recovery.
- Added bounded fan-control leases: stalled refreshes and expired app heartbeats return claimed channels to BIOS/automatic control before the native collector is restarted.
- Changed missing selected-temperature handling to return directly to BIOS and resume the saved curve on recovery; the optional low-RPM recovery pulse remains separately configurable.
- Fixed disappearing fan-control sensors retaining their last software duty, including cases where the retained value was 100%.
- Improved warm sensor-host recovery and timeout logs so a stalled hardware family can be identified from the readable log.
- Corrected CPU core clocks for live BCLK overclocks when a hardware reading is still normalized to a fixed 100 MHz reference, without double-scaling already-correct readings.
- Added an optional, persisted low-RPM recovery-pulse switch for fans with zero-RPM operation or unreliable RPM telemetry; the remaining temperature, heartbeat, stale-data, shutdown, and BIOS fallback protections stay active.
- Kept sensor polling and fan-control leases alive while Windows turns off the display, preventing display power saving from triggering a false 100% fan failsafe.
- Protected normal and Summary card positions and sizes when entering or leaving Fan Control, including custom layouts that were previously vulnerable to hidden zero-width measurements.
- Made Discord status react immediately with a single **Connecting** state and one shared connection attempt while Discord completes its IPC handshake.

See the [full changelog](./CHANGELOG.md) for every change and fix.

## Download

Get the latest Windows installer or portable build from [GitHub Releases](https://github.com/KaMiKaZeE1221/SiR-System-Monitor/releases/latest).

| Build | Best for |
|---|---|
| **Setup** | A normal installation with Start menu, desktop shortcut, launch options, and automatic-update support. |
| **Portable** | Running without a full installation or keeping a self-contained copy. |

### Requirements

- Windows 10 or Windows 11, 64-bit
- Administrator access only when **Enhanced Hardware Sensors**, its bundled low-level hardware-access driver, or **Launch app as administrator** is enabled
- Network access only for update checks, WAN IP lookup, Discord Rich Presence, or clients using the Web Monitor

> [!NOTE]
> Built-in Sensors require no separate monitoring software. Enhanced Hardware Sensors and the PawnIO driver used for protected low-level access are bundled with SiR System Monitor; Windows may request administrator access to install the driver and read supported hardware.

## Quick start

1. Install SiR System Monitor or launch the portable build.
2. Leave **Settings → Monitoring → Sensor Sources → Built-in Sensors** enabled.
3. Open **Monitoring → Visible Sensors** and **Sensor Selection** to choose and arrange the readings you want.
4. Choose separate normal and Summary card presets under **Appearance → Layout**, or select **Custom** for either mode to resize its cards independently.
5. Fine-tune interface motion under **Appearance → Animations**, including the effects mirrored to the Web Monitor.
6. Enable **Enhanced Hardware Sensors** only if you want the additional readings supported by your hardware.
7. Optionally configure the overlay, alerts, guarded fan control, Web Monitor, startup behavior, and a settings profile. Use **Diagnostics → Create Support Bundle** when preparing a privacy-scrubbed support archive.

## Sensor sources

SiR uses an isolated, persistent collector so standard sensor refreshes do not repeatedly launch PowerShell or another full monitoring application.

| Source | External app required? | Typical use |
|---|:---:|---|
| **Built-in Sensors** | No | CPU utilization and overall clock, vendor-neutral base FPS/generated FPS/frame time, memory capacity and activity, storage, network, latency, system data, and supported direct digital PSU telemetry. |
| **Enhanced Hardware Sensors** | No | Supported CPU/GPU temperatures and clocks, power, voltage, fans, motherboard controllers, storage SMART data, and additional hardware telemetry. Administrator access may be required. |
| **App telemetry** | No | SiR private working-set memory (comparable to Task Manager), optional private commit and full working set, CPU, uptime, process count, refresh performance, and sensor/alert counts, summed across SiR and the helper processes it starts. Uses the existing refresh cycle and does not start another collector. |
| **RTSS / MSI** | Yes, optional | Additional FPS, frame-time, and compatible shared-memory telemetry. |
| **AIDA64** | Yes, optional | Extra sensors exposed through AIDA64 shared memory. |
| **HWiNFO / LHM Shared Memory** | Yes, optional | Compatibility access to sensors published by HWiNFO or a running LHM shared-memory provider. |

Only enable compatibility providers you use. This keeps the sensor catalogue cleaner and avoids duplicate readings from overlapping sources.

FPS and frame time use the signed PresentMon component bundled inside the sensor host. It reads Windows presentation events across AMD, NVIDIA, and Intel GPUs without installing a separate application or service. SiR follows the foreground rendering process, retains the last active game while you view the dashboard, and disables unused GPU-duration and input tracing to keep overhead low. One adaptive trace session normally uses the proven base-FPS path and briefly probes PresentMon's frame-type mode; this avoids ETW event loss caused by competing captures while still detecting explicit generated frames. Explicit frame types provide the total displayed FPS when available. PresentMon 2.4.1 identifies AMD AFMF and Intel XeSS-FG directly; the label is prepared for NVIDIA/DLSS frame types when the driver or a later bundled collector exposes one. SiR does not fabricate a generated rate for unreported paths.

The collector also removes retired SiR-owned trace sessions left behind by an interrupted older build or diagnostic capture before starting its active session. This prevents stale Windows ETW sessions from starving FPS capture after an update or crash. Frame-type probes are strictly time-bounded so the stable base capture always resumes, while detected frame-generation state is carried between probes. If the capture process exits or stops producing frames while the game or SiR dashboard is foreground, SiR retries quickly and keeps the last valid reading visible during the short recovery window; held readings are cleared immediately when the game closes.

### Enhanced Hardware Sensors

Enabling Enhanced Hardware Sensors displays a themed confirmation before SiR:

1. Saves the enhanced-sensor setting.
2. Enables **Startup & Tray → Launch app as administrator**.
3. Restarts and asks Windows for administrator access.
4. Installs or updates the bundled PawnIO driver when required for Intel CPU package power and other protected readings.

Availability still depends on the hardware, firmware, driver, Windows permissions, and whether another application has exclusive access to the device.

### Experimental fan control

Open the dedicated **Fan Control** workspace from the dashboard's top action row after enabling Enhanced Hardware Sensors. A step-by-step **Fan Control Guide** opens with it (tick **Don't show this again** to skip it; the header's guide button reopens it). SiR uses writable LibreHardwareMonitor controls for supported motherboard/controller channels, its NVAPI-backed path for NVIDIA GPUs, and a bundled ADLX path for compatible modern AMD Radeon GPUs. Unsupported hardware remains monitoring-only; the FanControl application itself is not required or bundled.

Each eligible channel can remain on **BIOS / Automatic**, use a fixed **Manual Percentage**, follow its own **Temperature Curve**, or use the shared **Global Curve**. Both individual and global curves can use one built-in temperature sensor or average two selected sensors—for example CPU Package and GPU Core—before calculating fan duty. A signed per-fan offset can then tune the final software-controlled output for fans that respond differently. Fan names can be edited in place and reset to their detected names at any time.

The workspace is divided into compact **Controls** and a dedicated **Curve Studio**. Each fan card can be minimized to its name, hardware, command/RPM meters, and duty bar, or hidden completely and restored through **Show hidden fans**. Curve Studio can also be minimized. Select the Global Curve or any writable fan, drag graph points or enter exact values, add or remove points for a two-to-eight-node response, choose one or two temperature inputs, and assign the result. Resetting a curve restores the default response shape while keeping its selected sources and safety limits. Names, offsets, visibility, collapse state, and curves are included in local settings, named profiles, and JSON imports/exports. The interface and implementation are original to SiR System Monitor and do not reuse third-party application code or visual assets.

Fan policy runs inside the persistent sensor host, so it continues while the dashboard is minimized. Normal curve movement is rate-limited and respects a configurable safe minimum. Brief whole-snapshot delays retain the last valid fan command instead of creating a false thermal emergency. If any temperature source required by a selected curve cannot be read, that fan returns directly to BIOS/automatic control and its saved curve resumes automatically when the source recovers. A real emergency temperature still requests 100%, while the optional low-RPM recovery pulse can be disabled for zero-RPM fans or unreliable tachometers. If SiR's heartbeat genuinely expires, a sensor read remains stalled beyond its grace period, fan control is disabled, the host restarts, or the app closes normally, claimed channels return to their default firmware mode. Pump, AIO, and PSU controls are deliberately protected in V1.3.7. AMD ADLX control targets compatible Radeon RX 5000/6000/7000 GPUs with Adrenalin 22.7.1 or newer.

> [!WARNING]
> Fan control is hardware-dependent and experimental. Verify the displayed header and RPM response before relying on a curve, avoid running competing fan-control utilities, and keep firmware fan protection configured.

## Diagnostics and support reports

Open **Diagnostics** from the dashboard's top row. The page contains six allowlisted, read-only support checks:

- **System & App Report** — version, Windows, processor, memory, displays, GPU, permissions, and Electron processes
- **Quick Sensor Check** — built-in sensor groups, startup time, FPS support, PSU coverage, and collector memory
- **Enhanced Hardware Check** — enhanced processor, GPU, motherboard/controller, and peripheral discovery
- **Sensor Startup Timing** — progressive sensor availability during a fresh 12-second discovery window
- **Collector Recovery Check** — confirms a dedicated test collector restarts without losing its catalogue
- **Sensor Performance Benchmark** — an eight-second collector CPU, memory, and request-latency sample

Only one check runs at a time. Longer checks can be cancelled, and every result is appended to one resizable text box that can be copied into a bug report. Diagnostic execution is restricted to fixed bundled scripts and arguments; the page cannot run arbitrary commands.

**Create Support Bundle** first shows a theme-aware warning, then clears the results box and runs all six checks sequentially. Passes, failures, and timeouts are all retained in the report; an explicit cancellation stops the suite and does not create a ZIP. After all checks finish, the app asks where to save a privacy-scrubbed bundle containing the diagnostic results, a fresh system report, settings, sensor catalogue, runtime state, and the sanitized tail of the readable log when logging is enabled.

Crash recovery itself is always active. Optional readable logging is available under **App Behavior → Recovery & Logging**. It records a concise activity timeline covering startup and hardware context, sensor discovery counts and enhanced-collector phases, selected providers and FPS capture state, slow sensor reads, recovery actions, Web Monitor and overlay state, fan-control configuration, profile/settings operations, diagnostics, and support bundles. It deliberately does not write live sensor readings every refresh, keeping the log readable and lightweight. The logger writes a rotating `Logs\logs.txt` beside the installed or portable executable when that location is writable, displays the exact active path, and falls back to the current user's SiR app-data directory when Windows protects the installation folder. Logs rotate at 5 MB with three older files retained.

## Dashboard and appearance

### Sensor controls

Each sensor can be:

- Enabled or hidden
- Included in or excluded from the overlay
- Reordered with drag and drop
- Renamed inline and reset to its original name
- Found quickly with Sensor Selection search
- Used by an alert rule when the sensor is enabled

Right-click a sensor on the dashboard to **Rename** it, **Hide** it, **Show graph** / **Hide graph**, or **Set alert**. Since 2.0.0, a plain click on a sensor row no longer opens its graph; use the right-click menu instead.

### Layouts

Normal mode and Summary Mode each have an independent layout. The desktop dashboard and Web Monitor use the matching choice for the mode currently being viewed.

| Layout | Purpose |
|---|---|
| **Compact** | Fits more cards and data into a smaller area. |
| **Balanced** | A general-purpose balance of density and readability. |
| **Wide** | Gives long sensor names and values more horizontal space. |
| **Stacked** | Uses a more vertical card arrangement. |
| **Custom** | Unlocks independent width and height resizing for each card. |

In **Custom**, drag a card's bottom-right corner to change its width and height; cards wrap onto the next row when they no longer fit. Turn on **Lock card sizes together** (Appearance → Layout) to resize every card at once from any corner, and use **Reset card sizes** to go back to the shared size. The other presets size cards automatically; dragging a corner there changes the shared card height.

Normal and Summary geometry and card order are stored separately, so resizing or moving a Summary card never changes the normal dashboard. Both arrangements and the mode preference are included in profiles and exported settings.

### Themes and styles

- Light, Dark, or Follow Windows appearance, with a separate customizable palette retained for each light/dark mode
- Multiple accent themes plus independent settings-panel background, accent, and icon colors
- `Classic`, `Neon`, `Minimal`, `Terminal`, `Accent Rail`, `Soft Glass`, `Split Header`, and `Status Tags` styles
- Font family, size, bold text, and monospace value controls
- Celsius or Fahrenheit temperature display
- Optional glow-effect disable switch
- Optional settings-animation disable switch

## On-screen overlay

The overlay shows selected readings above other applications and can be toggled from the header or a global hotkey.

- Position and monitor selection
- Font size, scaling, spacing, and opacity
- Configurable category order and per-category line limits
- Single-line grouped layouts that size themselves to fit their contents
- Theme-aware warning and critical alert highlighting

## Web Monitor and API

The optional Web Monitor mirrors the selected dashboard layout in a browser and exposes the same live data as JSON.

| Endpoint | Address |
|---|---|
| Dashboard | `http://<host>:<port>/` |
| JSON API | `http://<host>:<port>/api/monitor` |
| Reset Summary session | `POST http://<host>:<port>/api/session/reset` |

Available controls include:

- Local-only or all-interface binding
- Optional access-token authentication
- Token generation, copying, and rotation
- API-only mode, which disables the HTML dashboard
- Alert highlighting, light/dark appearance, session statistics, and independent normal/Summary layouts mirrored from the desktop app

Access tokens are accepted through:

- Query string: `?token=...`
- Header: `x-sir-token: ...`
- Header: `Authorization: Bearer <token>`

Use `127.0.0.1` for access from the same PC. Use `0.0.0.0` only when another trusted device on the network must connect, then restrict access with the Windows Firewall and an access token.

> [!WARNING]
> Binding to `0.0.0.0` listens on every available network interface. Do not expose the Web Monitor directly to the public internet.

## Alerts, profiles, and saved settings

Sensor Alerts support `>=`, `>`, `<=`, and `<` conditions, configurable cooldowns, and Warning or Critical severity. Triggered sensors are highlighted in the desktop dashboard, overlay, and Web Monitor. Sensors with an enabled alert show a green tick in the sensor list, the **Enable alert for selected sensor** switch takes effect straight away, and **Enable all sensor alerts** pauses every rule at once without deleting them.

Under **Settings → Backup & Restore**, you can:

- Save, apply, rename, and delete named profiles
- Export the current setup to JSON
- Preview an imported profile before applying it
- Apply immediately or apply and reload

Profiles and exports include the Light/Dark/Follow Windows preference, both custom appearance palettes, settings motion preferences, all settings-panel colors, separate normal/Summary layouts, Custom card sizes and card order, sensor choices, alert rules, data sources, Web Monitor options, overlay configuration, startup behavior, and update preferences.

## Digital PSU support

The bundled collector includes read-only telemetry for supported USB digital power supplies. It never changes fan curves, rail configuration, over-current protection, or other PSU settings.

| Family | Supported models / IDs |
|---|---|
| **Thermaltake DPS / iRGB** | USB ID `264A:2329`; the model is queried from the device. |
| **Corsair HXi / RMi** | 15 protocol-compatible IDs covering HX550i through current HX1200i/HX1500i generations and RM550i through RM1000i. |
| **NZXT E-series** | E500, E650, and E850 PMBus-over-HID devices. |

See [Native hardware sensor coverage](./sensor-host/HARDWARE-SUPPORT.md) for the complete USB ID registry, intentionally excluded devices, enhanced controller families, and protocol references.

## Updates

Open **Settings → App Behavior → App Updates** to:

1. Check for updates.
2. Download an available update.
3. Restart to install it.

Automatic startup checks can be disabled. If a release does not include the metadata needed for an in-app download, **Open Latest Release** provides a browser fallback.

## Performance controls

Open **Settings → App Behavior → Performance** to see whether hardware acceleration is on. **Disable hardware acceleration** switches the interface from OpenGL to software rendering after a restart; use it only for GPU-driver or rendering problems. The same preference is retained in profiles and settings exports.

**Clear App Cache** removes the regenerable sensor-catalog cache. It does not remove profiles, layouts, sensor selections, custom names, alerts, or other saved settings.

### Memory use

Measured on the development PC (Ryzen 7 5700X3D, RX 6800 XT) with every collector and about 380 sensors active. "Memory" is what Task Manager shows (private working set):

| Process | 2.0.1 | 2.0.2, a few minutes after launch |
| --- | --- | --- |
| SiR System Monitor (interface) | 86 MB | 34 MB |
| Sensor host (hardware collector) | 45 MB | 30 MB |
| PresentMon (FPS capture) and watchdog | 10 MB | under 10 MB |
| **Total** | **about 141 MB** | **about 65–75 MB** |

Most of the interface's memory belongs to the graphics driver rather than SiR's own data (about 10 MB). From 2.0.2, about a minute after launch and whenever the window goes to the tray, SiR asks Windows to release start-up memory that it and its helpers no longer use, so Task Manager only counts what is actually in use. OpenGL is kept as the renderer because, on the same PC, an empty window used 68 MB with OpenGL against 165 MB with Vulkan and 224 MB with DirectX 12.

The native build draws its interface directly with the GPU instead of embedding a browser engine. The Electron releases and the Tauri preview carried Chromium or WebView2 browser, renderer and GPU processes; on the same system the Tauri preview used 375 MB of private memory across 12 processes. The **APP** card can show SiR's own memory and CPU use live. These figures are from one system and will vary with hardware and the number of sensors.

## Troubleshooting

<details>
<summary><strong>Sensors are missing or still detecting</strong></summary>

- Confirm **Built-in Sensors** is enabled.
- Give enhanced hardware discovery a moment to complete after a cold start; groups are published progressively.
- Try **Enhanced Hardware Sensors** for compatible temperature, fan, clock, voltage, power, GPU, SMART, and controller readings.
- If using RTSS, AIDA64, HWiNFO, or LHM shared memory, make sure that provider is running and its shared-memory output is enabled.
- Another vendor utility may have exclusive access to a USB controller or PSU.
- Check the [hardware support reference](./sensor-host/HARDWARE-SUPPORT.md) for direct PSU and enhanced-controller coverage.

</details>

<details>
<summary><strong>FPS or Frame Time is not updating</strong></summary>

- FPS data appears only when an enabled source exposes it for the running application.
- For RTSS compatibility, start RTSS/MSI Afterburner, enable the RTSS provider in SiR, and confirm RTSS is detecting the target application.
- Check whether another overlay or capture tool is interfering with the same game or OSD source.

</details>

<details>
<summary><strong>The Web Monitor cannot be reached</strong></summary>

- Test `127.0.0.1` from the host PC first.
- Verify the configured host and port under **Settings → Connectivity**.
- For another device on the LAN, bind to `0.0.0.0` and allow the selected port through Windows Firewall.
- Include the correct token when authentication is enabled.

</details>

<details>
<summary><strong>Performance is heavier than expected</strong></summary>

- Keep the refresh interval at `1000 ms` or higher.
- Disable compatibility providers you are not actively using.
- Reduce visible sensor groups or overlay entries if rendering is the bottleneck.
- Use Built-in Sensors alone when low-level enhanced telemetry is not needed.
- Check **App Behavior → Performance** for acceleration and cache status. Leave hardware acceleration enabled unless diagnosing a GPU-driver or rendering issue.

</details>

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_Settings_Layout.png" alt="Independent normal and Summary Mode layout settings"><br><sub><strong>Independent layouts</strong> — choose or customize normal and Summary cards separately</sub></td>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_Settings_Overlay.png" alt="Redesigned on-screen overlay settings"><br><sub><strong>Overlay editor</strong> — placement, sizing, content, ordering, and colors in one workspace</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_SummaryView.png" alt="Summary Mode"><br><sub><strong>Summary Mode</strong> — live minimum and maximum values</sub></td>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_SensorSelection.png" alt="Sensor Selection settings"><br><sub><strong>Sensor Selection</strong> — choose, rename, and arrange readings</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_AppearanceSettings.png" alt="Appearance settings"><br><sub><strong>Appearance</strong> — themes, styles, fonts, layouts, and colors</sub></td>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_WebMonitorSettings.png" alt="Web Monitor settings"><br><sub><strong>Web Monitor</strong> — browser access, API, and security controls</sub></td>
  </tr>
</table>

<details>
<summary><strong>View more color themes</strong></summary>

<table>
  <tr>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_Blue.png" alt="Blue theme"></td>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_Cyan.png" alt="Cyan theme"></td>
  </tr>
  <tr>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_Green.png" alt="Green theme"></td>
    <td width="50%"><img src="./Screenshots/SiR_System_Monitor_Purple.png" alt="Purple theme"></td>
  </tr>
  <tr>
    <td colspan="2"><img src="./Screenshots/SiR_System_Monitor_Red.png" alt="Red theme"></td>
  </tr>
</table>

</details>

More screenshots are available in the [Imgur album](https://imgur.com/a/pkG1Cyb).

## Build from source

### Prerequisites

- Windows 10 or 11, 64-bit
- A current Node.js LTS release and npm
- Windows PowerShell
- The 64-bit .NET Framework C# compiler at `C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe`
- Internet access on the first sensor-host build to download the pinned LibreHardwareMonitor 0.9.6 archive

### Run locally

```powershell
git clone https://github.com/KaMiKaZeE1221/SiR-System-Monitor.git
Set-Location SiR-System-Monitor
npm ci
npm start
```

`npm start` builds the bundled sensor host before launching Electron.

### Useful commands

| Command | Purpose |
|---|---|
| `npm start` | Build the sensor host and run the app. |
| `npm run test:sensors` | Build and run the hardware catalogue and sensor-host integration tests. |
| `npm run test:sensors:enhanced` | Exercise the enhanced sensor path. |
| `npm run test:sensors:startup` | Measure staged sensor startup behavior. |
| `npm run test:layout` | Verify desktop and Web Monitor layout presets. |
| `npm run test:diagnostics-ui` | Verify the end-user diagnostics allowlist, runner, and UI. |
| `npm run test:version` | Verify version consistency across release files. |
| `npm run dist:win` | Build the Windows installer and portable package. |

### Project map

```text
main.js           Electron main process, windows, tray, updates, and web server
app.js            Dashboard behavior, settings, profiles, and sensor rendering
diagnosticsCatalog.js  Allowlisted end-user diagnostic checks and fixed arguments
sensorReader.js   Built-in collector and optional provider aggregation
rtssReader.js     RTSS, AIDA64, HWiNFO, and LHM shared-memory compatibility
sensor-host/      Bundled native sensor collector source and hardware registry
overlay.*         On-screen overlay window, behavior, and styling
scripts/          Build, test, benchmark, and release helpers
Screenshots/      README and project screenshots
```

## License

SiR System Monitor is licensed under the [GNU General Public License v3.0](./LICENSE.txt). Third-party components remain subject to their own licenses and notices.

The official desktop application, Web Monitor, and Discord Rich Presence integration are also described by the [Terms of Service](./TERMS_OF_SERVICE.md) and [Privacy Policy](./PRIVACY_POLICY.md).

---

<div align="center">
  Built by <strong>SiR_KaMiKaZeE</strong> · <a href="https://github.com/KaMiKaZeE1221/SiR-System-Monitor/releases/latest">Latest release</a> · <a href="./CHANGELOG.md">Changelog</a> · <a href="./TERMS_OF_SERVICE.md">Terms</a> · <a href="./PRIVACY_POLICY.md">Privacy</a>
</div>
