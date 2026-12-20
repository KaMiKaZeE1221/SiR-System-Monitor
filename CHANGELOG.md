# Changelog

## 2.0.11 - 2026-12-20

- **Saved fan curves.** Fan Control has a new **Saved Curves** card, between Controls and Curve Studio. Type a name and press **Save current curve** to keep the global curve (its points, temperature sources, safe minimum, hysteresis and emergency temperature). Each saved curve shows a small preview; **Apply** switches the global curve to it straight away, so every fan on Global Curve follows it, the same as editing the curve by hand. The saved curve the global curve still matches is marked **Active**. Saved curves can be updated with the current curve, renamed in place, or deleted; replacing or deleting one asks first. Saved curves are kept in your settings and included in settings Export/Import; settings from older versions load unchanged.
- **Controls and Saved Curves can be minimized**, like Curve Studio: the arrow button at the right of each card's header folds it down to its title and expands it again.
- **Thermaltake PSU sensors keep working alongside SiR RGB Commander.** Both apps talk to the PSU over the same USB link, and Windows passes each app's replies to the other. SiR used to treat a reply meant for the RGB app as a PSU error and lose its PSU readings; it now skips replies that don't answer its own request (for up to 0.8 s) and keeps reading.

## 2.0.10 - 2026-12-20

- **Disable hardware acceleration now works, and uses almost no GPU memory.** The switch (Settings → App Behavior → Performance) used to stop SiR from opening. It now draws SiR on the processor with Windows' built-in software renderer: about 1 MB of GPU memory instead of about 100 MB, for roughly 2-3% CPU while the window is open and none while it is in the tray. The overlay is drawn with a solid background in this mode. If software rendering cannot start, SiR switches back to OpenGL by itself.
- **Fewer redraws.** Ping results now appear with the regular sensor update instead of redrawing the window separately, and each update draws once instead of twice, which halves how often SiR redraws.

## 2.0.9 - 2026-12-20

- **Tray icon clicks fixed.** A single left click on the tray icon no longer opens the menu; double-click opens SiR, and right click still shows the menu.

## 2.0.8 - 2026-12-19

- **SiR keeps running when you leave a Remote Desktop session.** While no Remote Desktop client is connected, Windows gives the session no display, and drawing the window then ended the app (the watchdog's restart failed for the same reason). SiR now switches to running without a window as soon as the session disconnects, and also starts that way if it is launched while disconnected: sensors, alerts, fan control, Discord and the Web Monitor keep working. When you connect again, the window comes back on its own. If SiR ever stops unexpectedly, the reason (a panic, or a crash with the module it happened in) is now written to the log.
- **Bundled components updated to their latest stable releases:** PresentMon 2.4.1 → 2.6.1 (FPS and frame time capture), the egui/eframe interface library 0.38.0 → 0.38.1, and the ureq (downloads and update checks), zip (support bundles), windows-sys and sha2 libraries to their current major versions. LibreHardwareMonitor stays on 0.9.6, its latest stable release, and PawnIO 2.2.0 and the AMD ADLX fan-control wrapper are already current.
- **New Settings → About section** showing the versions of SiR System Monitor, LibreHardwareMonitor, the installed PawnIO driver (and the version SiR includes) and PresentMon.
- **Animations settings now take effect straight away.** The switches, Animation speed and Motion intensity were saved but the app kept using the values it started with until it was restarted.
- **The Control Panel follows your theme colour.** The Control Panel header and the open category headers used a fixed green; they now use the Settings Accent and Icon colours, which change with the theme, as they did in the Electron version.

## 2.0.7 - 2026-12-19

- **Appearance → Animations is back, and every switch now works in the app.** Settings groups and sections slide open and closed, dialogs and menus fade and slide in, dropdowns open with a short reveal, switching between Dashboard and Summary animates the cards, and card and settings icons pulse when you hover over them. Speed (Calm, Standard, Lively) and Intensity (Gentle, Balanced, Expressive) use the same timings as the Web Monitor. Animations are on by default.
- **Card styles now match the Web Monitor.** Each Sensor Card Style (Neon, Minimal, Glass, Tags, Terminal, Rail, Split and Classic) now draws its cards the way the Web Monitor page does: the same corner radius, borders, shadows and glow, gradient fills, Rail accent bar, Split header band, Glass highlight, Tags LIVE badge, Terminal dashed rows, and the same per-style card icons. Row dividers use the same colour as the page, and sensors in alert get the page's coloured label, value and side bar.
- Warning and critical colours now match the Web Monitor.

## 2.0.6 - 2026-12-19

- **Card grid snapping is back.** Resizing a card now snaps to a fine 8 px grid, whether cards are locked together or not, so cards line up exactly and can still be sized precisely. Card positions land on the same grid. The Web Monitor page uses the same 8 px grid for its Custom layout (it was 36 columns wide before), so the app and the page behave the same.
- **Web Monitor card icons no longer animate on their own.** They used to take turns animating as if the mouse were over them; now an icon only animates while you hover its card.
- **Sensor Alerts:** each sensor with an enabled alert now has a green tick in the sensor list. **Enable alert for selected sensor** applies immediately (no Save needed); Save is still used for the condition, threshold, cooldown and severity. New **Enable all sensor alerts** switch turns every alert off at once and keeps your rules.
- **Fan Control Guide:** opening Fan Control shows an in-depth setup walkthrough in the same style as the Setup Guide, with a **Don't show this again** box. The header's guide button reopens it while Fan Control is open.
- Removed the **Appearance → Animations** settings: none of its switches had any effect in the native app.
- The collector, FPS capture and hardware-driver status lines under Sensor Sources are no longer shown. The driver install/update button still appears when PawnIO is missing or out of date.

## 2.0.5 - 2026-12-18

- **Overlay stays on top of fullscreen games.** Borderless and flip-model fullscreen games push "always on top" windows behind themselves when they take focus, so the overlay disappeared until it was dragged. It now puts itself back on top every second without taking focus. It leaves games in exclusive fullscreen alone, because raising any window over them makes Windows minimize the game; no ordinary window can show over exclusive fullscreen, so use borderless or windowed fullscreen in the game to see the overlay.
- New **Advanced logging** switch under Recovery & Logging. It adds DEBUG entries to the readable log: a performance line every 30 seconds (sensor read time, hardware refresh time, devices skipped, sensors in use, SiR CPU and memory), sensors that appear or disappear, every FPS capture change with its method, memory releases, and window and tray changes.
- **No more Windows title bar on the overlay.** Windows could paint its own title bar (minimize, maximize, close) over the overlay while it was dragged or when focus changed, and it flickered on its own. The overlay window no longer has any title-bar styles, and Windows is no longer allowed to paint one.

## 2.0.4 - 2026-12-18

- PresentMon now only runs while an FPS or frame time sensor is in use (on a card, the overlay, a graph or an alert). Otherwise it is stopped completely, so it no longer searches for games or captures frames you are not looking at. It starts again as soon as you show an FPS sensor, and it runs while Settings is open so Sensor Selection still lists live values.
- The activity log no longer repeats the FPS state every time capture switches between the v1 and v2 methods. That switch is the 30-second frame-generation check.

## 2.0.3 - 2026-12-18

- Faster sensor reads: SiR now tells the sensor host which sensors are in use (cards, overlay, graphs, alerts, fan-curve sources and controlled fans). Hardware with none of them in use, such as RAM modules or a drive you don't show, is refreshed every 30 seconds instead of every refresh. On the development PC this cut the hardware read from about 195 ms to about 155 ms. Everything stays fully live while Settings or Fan Control is open, so Sensor Selection always shows current values.
- Sensor host diagnostics now include how long the last hardware refresh took and how many devices it skipped.

## 2.0.2 - 2026-12-18

- **WAN IP** is back in the Network sensors. It looks up your public address from `api.ipify.org` in the background, every ten minutes (every minute until the first success), like the Electron build did. The network sensors are now named **WAN IP** and **LAN IP** by default.
- The **App** group has its own card again: SiR CPU and memory use (Task Manager's figure, summed across SiR and its sensor host, PresentMon and watchdog), private commit, working set, peak memory, process count, uptime, refresh interval, last sensor read time, detected and enabled sensor counts, and active alerts. Existing App sensor choices and custom names from Electron carry over.
- Lower memory use: about a minute after launch, and each time the window goes to the tray, SiR asks Windows to release start-up memory that it and its helpers no longer use (mostly graphics-driver and .NET start-up data). In testing, Task Manager memory for SiR went from about 121 MB to about 65 MB, with no change in behaviour; anything still needed is reloaded straight away.
- Cards in the **Custom** layout can be resized in width as well as height, each on its own: drag a card's bottom-right corner. Cards wrap onto the next row when they no longer fit. Normal and Summary modes keep separate card sizes.
- New **Lock card sizes together** switch under **Appearance → Layout**: while it is on, dragging any card's corner resizes every card at once. **Reset card sizes** returns all cards to the shared size.
- Note (since 2.0.0): clicking a sensor row no longer opens its graph. Right-click the sensor and choose **Show graph** (or **Hide graph**) instead; the same menu has Rename, Hide sensor and Set alert.
- README: memory figures re-measured (about 141 MB in 2.0.1, about 65–75 MB in 2.0.2 in Task Manager terms) and the Performance section no longer refers to Chromium.

## 2.0.1 - 2026-12-17

- Fixed **Minimize to tray** leaving the app on the taskbar when **Start minimized** is also on. The window was being shown after its first frame while the app still believed it was in the tray; it now stays hidden until opened from the tray. Minimizing is also caught directly from the title bar, taskbar or Win+Down, so it goes to the tray every time.
- FPS now only follows games. A program counts as a game when it shows a fullscreen or borderless window covering a whole monitor, or when it runs from a game library folder (Steam, Epic, GOG, Xbox, Riot, EA, Ubisoft, Rockstar, Amazon, itch). Desktop apps that draw frames, media players and OBS are no longer picked up.
- FPS reacts much faster. Windows only handed frame data to PresentMon in one-second bursts; the sensor host now flushes the capture session ten times a second from its own thread and averages over the last 0.75 s instead of 1.2 s, so FPS changes show up on the next refresh.
- FPS capture recovers on its own again when it stalls while another window (this app, a browser, Discord) is in front of the game.
- Discord Rich Presence matches the Electron build again: `Desktop dashboard | v2.0.1`, elapsed time, the SiR artwork with a version tooltip, and a **Project** button. It no longer shows `SiR System Monitor Native`.

## 2.0.0 - 2026-12-17 (native Rust build)

The native Rust rebuild is now the main release. It installs as its own app (**SiR System Monitor Native**) beside the 1.4.x Electron build, uses far less memory, and runs no WebView2/Edge processes. Existing 1.4.x installs are offered it through their normal update check; use **Settings → Import** with a 1.4.x backup to bring your setup across. 2.0.0-beta.1 remains available as a pre-release.

### Added
- Native Windows app built with Rust (`eframe`/`egui`), matching the Electron dashboard's look, themes, styles, layout presets, Summary mode, graphs, alerts, overlay, Fan Control, profiles, Web Monitor, Discord Rich Presence, tray, hotkeys, and settings workspaces. See [`rust-native/PARITY.md`](./rust-native/PARITY.md) for the item-by-item comparison.
- Native NSIS installer (`SiR-System-Monitor-Native-Setup-<version>.exe`) with the bundled PawnIO 2.2.0 driver installer ticked by default.
- **Import** and **Export** use the standard Windows file dialogs, and Import accepts backups exported from the Electron 1.4.x app directly (sensors, names, layouts, alerts, overlay, fan-control channels and Web Monitor settings carry over).
- Browser View (Web Monitor page) now has its own layout under **Settings → Layout**, with its own preset, Custom card sizes and card order. In Custom, cards can be resized from the web page by dragging the green corner, and the sizes are saved in the app.
- In-app updater that reads `latest.yml` from the newest GitHub release (the same file the Electron build uses), downloads the installer, verifies its SHA-512, and closes SiR cleanly (fans back to BIOS control) before running it. The native installer build now writes `latest.yml` beside the setup file.
- Every card you have active now appears immediately at launch. The sensor list from the last run is cached, and its rows show -- until the collector has found them again.
- The **Web: On** header button shows the address it is serving (Web: host:port) with an open-in-browser shortcut, like the Electron build.
- Detailed readable logging to match the Electron build: collector state, per-group sensor counts, enhanced-sensor phases, slow reads, PresentMon state, setting changes, and app notices.

### Changed
- The Web Monitor serves the Electron build's own web page and follows the main app's theme, colours, fonts, style and layout.
- The Web Monitor can bind to any address you type (LAN IPs, `0.0.0.0`, IPv6), at your own risk; a warning shows when it is reachable from other devices without an access token.
- The overlay window resizes far less often (width grows in steps and only shrinks after values have stayed shorter for two seconds).

### Fixed
- Removed the border, rounded corners, drop shadow and 1 px top line Windows 11 drew around the transparent overlay.
- Fixed two crashes when the settings panel or setup guide opened in a very small window.
- Fixed **Minimize to tray** not working: the window now hides to the tray when minimized and comes back from the tray icon.
- Fixed the bundled PawnIO 2.2.0 failing to install when an older PawnIO was already present. The installer (and the in-app driver install) now removes the older version silently first, and skips the step when PawnIO is already up to date.

## 1.4.1 - 2026-11-22

### Changed
- Kept the monitoring renderer scheduled when Windows powers off the display so sensor refreshes and fan-control safety leases continue without preventing normal interface animations from pausing when hidden.
- Discord Rich Presence now publishes an immediate **Connecting** state, reuses one in-progress IPC connection attempt, and exposes its current status to a newly loaded dashboard instead of remaining visually stale while Discord responds.
- Separated the native fan-safety timer from the low-level enhanced-hardware refresh lock, allowing heartbeat and stale-sensor protection to run even while a hardware polling call is blocked.
- Added a seven-second sensor-refresh and application-heartbeat lease for software-controlled fans. Expired leases now return every claimed channel to BIOS/automatic control before the renderer terminates an unresponsive sensor host.
- Changed missing selected-temperature handling to return the affected channel directly to BIOS/automatic control, with no temporary 100% command, and automatically resume its saved curve when every required source is readable again.
- Added a bounded grace period for an enhanced snapshot already in progress. Active fan channels retain their last valid command through brief network-adapter, high-CPU, or other whole-snapshot delays; genuinely stalled reads still hand control to BIOS before collector termination.
- Changed low-RPM stall handling to retain the existing five-second 100% safety attempt, then return the channel to BIOS control after ten seconds if the RPM reading remains below 100.
- Reduced the normal timeout for an already-running enhanced collector from twelve to nine seconds while retaining the full twelve-second startup allowance; active non-default fan control now receives a separate thirty-second ceiling so brief host delays do not force a restart.

### Fixed
- Fixed GPU and motherboard fan control falling into a 100% safety response when display power saving throttled the monitoring renderer even though Windows itself remained awake.
- Fixed normal and Summary sensor-card positions or sizes occasionally being overwritten after visiting Fan Control. Hidden dashboard geometry is no longer persisted, resize gestures remain bound to the mode in which they began, and the active layout is restored explicitly when returning.
- Fixed Discord status taking several seconds to visibly react after enabling the integration and prevented overlapping connection attempts during retries or rapid toggles.
- Fixed enhanced AMD core-clock readings that could remain normalized to a fixed 100 MHz reference after a BCLK overclock. The native host now rebuilds affected clocks directly from the current core multiplier and measured bus clock, producing approximately 4.09 GHz for a 40.5x multiplier at 101 MHz BCLK, while avoiding double-correction when the source is already accurate.
- Added a persisted **Low-RPM 100% recovery pulse** option to Fan Control. It remains enabled by default but can be disabled for intentional zero-RPM fans or unreliable tachometer readings without disabling missing-temperature, emergency-temperature, stale-data, heartbeat, shutdown, or BIOS-handoff protections.
- Fixed the overall **CPU Clock Speed** row using the all-core average even when individual enhanced core clocks were available. It now follows the fastest corrected current non-effective core reading, while the separate average and effective-clock sensors remain available.
- Fixed a stalled enhanced sensor refresh blocking the fan-control heartbeat behind the same native lock and leaving the last software fan command latched.
- Fixed a fan-control sensor disappearing from enumeration without releasing its previously claimed control, including channels left at the 100% failsafe duty.
- Fixed persistent missing temperature or RPM readings holding fans at 100% indefinitely instead of handing control back to the motherboard, GPU firmware, or BIOS.
- Fixed a roughly nine-second standard or enhanced sensor delay being mistaken for a dead fan-control heartbeat, which could restart the collector and briefly send controlled fans to 100% during partial hardware rediscovery.
- Improved sensor-host recovery logs with the last native hardware-refresh phase, making intermittent device-family stalls identifiable in readable logs and support reports.

## 1.4.0 - 2026-10-06

### Added
- Added an always-on external crash watchdog that restarts SiR after an unrecoverable main-process crash or prolonged application hang, with sleep/resume protection and a three-restarts-per-five-minutes crash-loop limit.
- Added renderer health checks and automatic dashboard recovery after renderer crashes, GPU-process failures, or a window that remains unresponsive.
- Added **App Behavior → Recovery & Logging** with opt-in readable, rotating text logs, the exact active path, Open Logs Folder, Clear Current Log, explanatory tooltips, and profile/export/import persistence.
- Added sanitized readable logs to support bundles when readable logging is enabled, plus recovery and logging state to the System & App diagnostic report.

### Changed
- Readable logs use `Logs\\logs.txt` beside the installed or portable executable when writable, rotate at 5 MB, retain three older files, and transparently report a per-user app-data fallback when Windows denies writes to the install directory.
- Crash recovery now works in layers: the native collector is restarted independently, renderer/GPU failures reload the dashboard, and the external watcher restarts the complete application only when in-process recovery is no longer possible.

### Fixed
- Fixed a timed-out native sensor-host request leaving the stalled process alive, causing later refreshes to remain wedged with blank cards, zero detected sensors, and an unresponsive interface after high CPU load or a GPU-driver timeout.
- Fixed repeated failed sensor reads targeting the same hung collector instead of terminating it, retaining the last valid snapshot with an explicit recovery diagnostic, and starting a clean collector on the next retry.

## 1.3.9 - 2026-09-28

### Added
- Added a persisted **Graph history length** setting under **Monitoring → Refresh Rate**, configurable from 10 seconds to 60 minutes and included in named profiles and settings exports/imports.
- Added a live Curve Studio operating-point marker with temperature and interpolated fan percentage, refreshed at the user's selected monitoring interval without rebuilding the curve editor.
- Added a frame-generation FPS reading as an independent selectable sensor, plus frame-generation state, method, generated-rate, displayed-rate, and captured-frame diagnostics for support reports.

### Changed
- Changed frame capture to one adaptive PresentMon session: it keeps the proven v1 timing stream for base **FPS**, briefly probes v2 frame types for generated frames, and never runs competing trace sessions.
- Renamed the visible PresentMon sensors to **FPS**, **Frame Time**, and a method-aware frame-generation name such as **AFMF FPS**, **XeSS-FG FPS**, or **DLSS Frame Generation FPS**.
- Changed the frame-generation FPS sensor to report total displayed FPS (application-rendered plus generated frames) rather than generated frames alone.
- Made the desktop overlay less disruptive to driver frame generation by using the normal floating topmost level, avoiding repeated topmost reassertion, and skipping unchanged window-bound updates on every refresh.
- Downsampled long graph histories only for drawing and Web Monitor transfer, retaining the selected time window while keeping SVG and browser update costs bounded.
- Made generated-frame recognition vendor-neutral for explicit PresentMon frame types. AMD AFMF is supported by the bundled PresentMon build; other methods appear when their driver or game instrumentation reports a distinct frame type.

### Fixed
- Fixed expanded graphs being permanently limited to the most recent 120 samples even when a longer time window was desired.
- Fixed the Global Cooling Curve showing only a changing source-temperature label while the plotted curve itself gave no visual indication of the current operating position.
- Fixed FPS, frame time, and generated FPS remaining at zero because simultaneous PresentMon sessions competed for ETW events and accumulated large event-loss counts. The collector now falls back automatically when frame-type mode emits no compatible rows and preserves the latest reading during mode changes.
- Fixed orphaned legacy or diagnostic PresentMon trace sessions surviving an interrupted capture and starving later FPS collectors. Startup now identifies and closes those retired SiR-owned sessions before beginning the active capture.
- Fixed ordinary overlay refreshes repeatedly changing the OSD window's z-order and bounds, which could force unnecessary Windows composition-path transitions.

## 1.3.8 - 2026-09-08

### Added
- Added a dedicated **App Behavior → Performance** section with current hardware-acceleration state, restart-required feedback, Chromium cache size, and explanatory tooltips.
- Added a persisted **Disable hardware acceleration** compatibility switch equivalent to the `SIR_DISABLE_GPU_ACCELERATION=1` troubleshooting launch option. The preference is included in named profiles and settings exports/imports.
- Added a theme-aware **Clear App Cache** action that removes regenerable Chromium HTTP and compiled-code caches while preserving profiles, layouts, sensor choices, custom names, alerts, and other settings.

### Changed
- Enabled Chromium hardware acceleration by default so the dashboard's transform- and opacity-based motion uses the compositor efficiently. Troubleshooting launches can opt out with `SIR_DISABLE_GPU_ACCELERATION=1` (or the legacy `SIR_ENABLE_GPU_ACCELERATION=0`).
- Batched desktop sensor DOM updates into one animation-frame pass per accepted refresh and applied the same scheduling model to the Web Monitor.
- Kept existing sensor rows mounted while live labels, formatted values, alert classes, and Summary statistics change instead of regenerating their markup.
- Isolated expanded graph calculations and path updates from ordinary sensor values in a follow-up animation frame on both desktop and web.
- Changed animation activity tracking to pause motion only while the document is hidden, rather than whenever another application has focus. Sensor collection, alert evaluation, OSD delivery, and Web Monitor publishing remain active while hidden or minimized.
- Restricted sensor-card hover feedback to compositor-friendly `transform` and `opacity` transitions and strengthened card paint containment.

### Fixed
- Fixed recurring sensor values, expanded graphs, and Summary statistics causing avoidable row or group reconstruction during normal refreshes.
- Fixed visible dashboard animations being suspended merely because the user focused another application.

## 1.3.7 - 2026-09-07

### Added
- Added opt-in experimental fan control for motherboard and GPU channels that LibreHardwareMonitor explicitly exposes as writable.
- Added per-channel BIOS/Automatic, Manual Percentage, and Temperature Curve modes with live requested duty, reported control, source temperature, status, and related fan RPM telemetry.
- Added selectable built-in temperature sources for every curve, including an option to average two independently selected temperature sensors.
- Added editable fan curves, configurable safe minimum duty, hysteresis, and emergency-temperature controls.
- Added editable fan names directly on the Fan Control page, with a per-channel reset button that restores the detected hardware name.
- Added persistent per-fan card minimization, card hiding with a Show Hidden recovery action, and whole Curve Studio minimization for tidier fan-control layouts.
- Added a signed per-fan output offset from -50% to +50%, applied safely after that fan's manual or curve calculation without reducing emergency or missing-sensor failsafe output.
- Added a reusable Global Curve that can be assigned to every writable fan at once and can follow either one temperature sensor or the average of two.
- Added curve-point add/remove controls for building curves with two to eight nodes, plus a themed reset action that restores the default curve shape without discarding source or safety choices.
- Added fan-control capability information to the sensor host and existing enhanced diagnostic report so support bundles identify writable, protected, and unavailable channels.
- Added fan-control configuration, interpolation, persistence, protocol, UI, and safety regression coverage.
- Added a bundled, hash-pinned AMD ADLX fan-control backend for compatible Radeon RX 5000, 6000, and 7000 GPUs, it should work on older GPUs from both Nvidia, Intel and AMD via LibreHardwareMonitor.

### Changed
- Fan curves run in the persistent sensor host instead of the Electron renderer, so control continues while the dashboard is hidden or minimized.
- Fan-control settings and per-channel curves are stored with the rest of the user's settings and are included in named profiles and JSON exports/imports.
- Fan names, offsets, hidden/collapsed card choices, and Curve Studio state now travel with the same saved settings, named profiles, and JSON imports/exports.
- Pump, AIO, and PSU channels remain protected under hardware or BIOS control in this first release.
- Moved Fan Control from the Settings pane into a dedicated dashboard workspace opened from the top action row, with matching themed view transitions and a clearer responsive channel layout.
- Reworked the dedicated workspace into original SiR Controls and Curve Studio boards, separating compact live fan cards from detailed curve editing while removing the redundant Temperature Sources board.
- Added a large visual curve graph with draggable control points, precise numeric point fields, per-fan editor selection, and one-click curve assignment.
- Aligned the live mode badge with the fan-name reset control and made the two Fan Control header actions equal in width and height.
- Routed modern AMD GPU fan commands and automatic-mode restoration through ADLX while retaining LibreHardwareMonitor's NVAPI-backed NVIDIA path and existing motherboard/controller controls.

### Fixed
- Added a 15-second app-heartbeat fallback that returns every channel claimed by SiR to BIOS control if the renderer stops communicating.
- Added missing-temperature and low-RPM stall failsafes that immediately request 100%, plus gradual ramp-up/ramp-down behavior during normal curve changes.
- Ensured disabling fan control, restoring all channels, closing the app normally, or restarting the sensor host returns SiR-controlled channels to their default firmware mode.
- Fixed the Fan Control master toggle reverting to off while its confirmation was open, which prevented accepted settings and subsequent channel changes from reaching the native host.
- Fixed the dedicated Fan Control workspace being mounted inside the hidden Diagnostics modal, causing its header button to change state without displaying the workspace.
- Fixed the dashboard grid remaining visible above the dedicated Fan Control workspace because its grid display rule overrode the view's hidden state.
- Fixed the one-second telemetry refresh rebuilding Curve Studio while a graph node was being dragged, which released the grabbed node before the edit was complete.
- Fixed collapsed fan cards stretching to the full height of an expanded card elsewhere in the same responsive row.
- Fixed compatible modern AMD GPUs reporting a software fan command without changing the physical fan because the older Overdrive5 write path did not support the card.
- Fixed normal window, tray, administrator-restart, and update-install exits not waiting for the native sensor host to restore every claimed fan channel to BIOS/automatic control before Electron closed.

## 1.3.6 - 2026-09-06

### Fixed
- Fixed expanded sensor graphs remaining visible after clicking their sensor row to close them.
- Fixed the low-overhead in-place renderer retaining stale graph markup and expanded styling until Summary Mode or another structural view change forced a full redraw.

## 1.3.5 - 2026-07-23

### Added
- Added **Light**, **Dark**, and **Follow Windows** appearance modes. Follow Windows reacts to the Windows app-mode preference without restarting the app.
- Added independent custom-color palettes for Light and Dark modes. Both palettes, the selected appearance mode, and Follow Windows are included in settings profiles and exported settings.
- Added a true running **Average** beside Minimum and Maximum in desktop and Web Monitor Summary Mode.
- Added **Reset Stats** controls for the running Summary session in the desktop app and Web Monitor.
- Added display-mode, Summary statistics, web synchronization, profile persistence, and pointer-drag regression coverage.
- Added application and Discord integration Terms of Service and Privacy Policy documents, linked from the README.

### Changed
- Replaced native HTML card drag-and-drop with pointer-based visual-grid placement, an exact insertion marker, movement threshold, drag cancellation, and stable edge auto-scroll.
- Card order is now resolved from the cards' rendered rows and columns, making normal, Summary, mixed-width, and dense Custom layouts considerably more predictable.
- Stacked desktop layouts now route mouse-wheel and trackpad input over sensor cards to the main dashboard scroller, matching the Web Monitor's page-scrolling behavior.
- Refined Discord Rich Presence to use a stable application-session timestamp and valid activity fields, with a lower-frequency refresh and no fabricated party/player count.

### Fixed
- Fixed the active **Exit Summary Mode** button retaining white text on a bright theme background.
- Fixed sensor cards intermittently ignoring a drop, landing beside the wrong card, or becoming difficult to move while the dashboard was scrolling.
- Fixed Stacked layout requiring users to find empty background space or drag the scrollbar because card-level scroll regions trapped wheel input.
- Fixed custom colors being represented by only one shared dark palette when switching between light and dark appearances.

## 1.3.4 - 2026-07-23

### Changed
- Kept native sensor collection, sensor histories, alert evaluation, Web Monitor publishing, and OSD delivery active at the selected refresh interval while the desktop window is minimized or hidden.
- Moved the monitoring refresh clock to Electron's main process so Chromium's hidden-page timer throttling cannot progressively delay a long-running minimized OSD.
- Retained the V1.3.3 background performance safeguards: hidden dashboard DOM painting and interface animations remain suspended until the window is visible again.

### Fixed
- Fixed minimizing or hiding the desktop window stopping OSD values from updating when the Web Monitor service was off.
- Fixed the hidden-window optimization pausing hardware sensor reads instead of pausing only desktop rendering work.

## 1.3.3 - 2026-07-23

### Added
- Added Windows-native `PROCESS_MEMORY_COUNTERS_EX2` private-working-set sampling for every Electron process, with a safe Electron private-commit fallback on unsupported Windows versions.
- Added V1.3.3 performance regression coverage for background throttling, inactive animation suspension, off-screen motion, hidden Web Monitor polling, in-place sensor updates, runtime-metric caching, and native memory aggregation.

### Changed
- Restored Chromium background throttling for the main and overlay windows instead of forcing every renderer timer and frame to run at full speed in the background.
- Paused interface animation while the desktop window is unfocused and deferred dashboard painting only while it is truly hidden or minimized. Visible sensor values and alert styling continue updating when another app has focus; hidden dashboards catch up immediately when shown.
- Limited continuous icon motion to icons inside or near the visible viewport. Settings icons are also paused while the settings sidebar or their parent disclosure is closed.
- Changed normal sensor cards to update labels, values, and alert styling in place instead of rebuilding every sensor row on each refresh. Expanded graphs and Summary Mode retain their complete rendering paths.
- Cached Electron process metrics for one second so fast sensor refresh settings do not repeatedly enumerate and resample the same app processes.
- Hidden Web Monitor tabs now skip polling and animation work until visible again, while visible browser dashboards keep their normal one-second refresh.

### Fixed
- Fixed **SiR Memory Usage** reporting aggregate private commit while claiming to match Task Manager. It now reports Windows private working set, while the former value remains available as the separate **SiR Private Commit** sensor.
- Fixed sensor-card hover causing avoidable CPU spikes through repeated DOM replacement, unnecessary shadow-transition tracking, and unrestricted off-screen icon animation.
- Fixed animations continuing at full speed when the app was behind another window or minimized to the tray.

## 1.3.2 - 2026-07-22

### Added
- Added a dedicated **Appearance → Animations** section with a master interface-motion switch and separate controls for settings dropdowns, menus and dialogs, dashboard/Summary transitions, and sensor-card icons.
- Added symmetric fade-and-fly motion to Help, Diagnostics, update, import, and confirmation dialogs.
- Added lightweight dashboard-to-Summary transitions and subtle sensor-card header icon motion in both the desktop app and Web Monitor.
- Added a separate **Settings icons** animation option that applies the same lightweight live and hover motion across settings categories, dropdowns, controls, and inline icons. Motion inside collapsed content is paused to avoid unnecessary rendering work.
- Added Calm, Standard, and Lively animation-speed presets plus Gentle, Balanced, and Expressive motion-intensity presets. Both settings apply across desktop disclosures, dialogs, Summary transitions, settings icons, sensor-card icons, and matching Web Monitor effects.
- Added **Create Support Bundle** to Diagnostics. It produces a standard ZIP containing a fresh system report, current diagnostic output, settings, sensor catalogue, and runtime state after redacting user/computer names, profile paths, network identifiers, credentials, custom hosts, and custom sensor names.
- Added a reusable theme-aware in-app dialog for confirmations and status messages so support and profile workflows follow the selected theme and custom color palette.

### Changed
- Restored smooth open and close motion for both main settings categories and their individual setting sections, using measured content heights so short and tall panels animate consistently without clipping.
- Added subtle active-state motion to settings category and section icons while keeping the effects lightweight and scoped to the settings panel.
- Moved the former settings-animation preference out of Font Settings and migrated it into the unified animation configuration. All animation choices are saved locally, included in profiles/imports/exports, and synchronized with the Web Monitor where the matching interface is available.
- Changed **Create Support Bundle** to warn before running all six curated diagnostics sequentially, clear the previous results, preserve every pass/failure/timeout in the combined report, and create the ZIP only after the suite finishes. Explicit cancellation stops the suite without creating a bundle.
- Expanded **Sensor Startup Timing** output with individual processor, graphics, motherboard, and peripheral availability times plus the slowest snapshot-response duration, making hidden collector stalls directly visible in support reports.

### Fixed
- Fixed the V1.2.9/V1.3.0 settings redesign overriding accordion transitions with immediate `display: none` behavior.
- Fixed Windows' reduced-motion preference silently overriding an unchecked `Disable settings animations` option, which made dropdowns open and close instantly even though the settings sidebar still animated. The in-app option is now authoritative.
- Fixed category and subsection closing motion appearing nearly instant by replacing the unreliable CSS `height: auto` transition with measured numeric `max-height` transitions and matching open/close durations and easing.
- Fixed modal close actions removing Help and Diagnostics immediately instead of allowing a matching fly-out animation to finish.
- Fixed settings icons shifting inside their tiles while animated by moving the transform from each icon's layout box to its Bootstrap glyph pseudo-element.
- Fixed settings-profile save, validation, rename, and delete actions opening native white Windows dialogs instead of theme-aware app dialogs.
- Fixed direct USB PSU polling blocking the complete sensor snapshot for roughly eight seconds when a sequence of HID requests timed out. Thermaltake, Corsair, and NZXT polling now runs independently in the background, never blocks the primary sensor response, and retains the last valid reading for up to 15 seconds across transient device timeouts.

## 1.3.1 - 2026-07-22

### Added
- Added a first-class App sensor group for SiR's own CPU and memory usage, process/window counts, uptime, refresh and update timings, hardware sensor counts, active alerts, and Web Monitor connections.
- Added App to Visible Sensors, Sensor Selection, per-sensor naming/reset and ordering, overlays, alerts, normal and Summary layouts, Web Monitor, profiles, and exported settings.
- Added a Diagnostics button to the dashboard header with a themed support page, one-at-a-time execution, cancellation, combined copyable results, and a resizable output box.
- Added six curated end-user diagnostics: System & App Report, Quick Sensor Check, Enhanced Hardware Check, Sensor Startup Timing, Collector Recovery Check, and Sensor Performance Benchmark.
- Added diagnostics allowlist/runner/UI regression coverage and Task Manager-comparable app-memory coverage.

### Changed
- App telemetry is sampled through Electron's in-process metrics API on the existing sensor refresh cycle, without another background process or independent polling timer.
- Diagnostic scripts run through the bundled Electron runtime with fixed arguments, bounded output, per-check timeouts, and no arbitrary command or script-path access.
- Renamed the optional detailed memory sensor to `SiR Working Set Memory` so shared working-set pages remain available without being confused with Task Manager's primary app-memory figure.

### Fixed
- Fixed `SiR Memory Usage` adding every Electron process's full working set, which counted shared Chromium/Electron pages and could report roughly 440-450 MB when Task Manager showed about 120 MB. It now uses aggregate private memory on Windows and falls back to working set only when private memory is unavailable.

## 1.3.0 - 2026-07-22

### Added
- Added an independent Summary Mode layout selector under Appearance, with Compact, Balanced, Wide, Stacked, and Custom choices matching normal mode.
- Added independent Summary Mode card ordering so cards can be rearranged without changing their normal dashboard order.
- Added dedicated settings-panel background, accent, and icon colors while keeping the rest of the dashboard palette independent.
- Added current settings-layout and overlay-editor screenshots to the README.
- Carried forward the V1.2.9 Intel RAPL diagnostics for domains that do not report usable energy-counter data.
- Carried forward the V1.2.9 automatic GPU-vendor and FPS capture-method diagnostics, including AMD displayed-frame timing and presented-frame fallback.
- Carried forward the V1.2.9 individual reset-name button beside every detected sensor rename control.
- Carried forward the V1.2.9 persistent `Hide Unticked` / `Show All` Sensor Selection filter, including profile and export support.
- Carried forward the V1.2.9 settings-wide search that opens matching controls without overwriting saved accordion state.

### Changed
- Normal and Summary modes now keep separate layout presets, Custom layout configurations, per-card dimensions, and card order.
- The Web Monitor payload now carries both normal and Summary card geometry/order and applies the correct arrangement when browser Summary Mode is toggled.
- Extended settings profiles and exported settings to include Summary layout configuration, Summary card sizes/order, and all settings-panel colors.
- Carried forward the V1.2.9 validation that publishes Intel CPU Package, Cores, Memory/DRAM, and Platform/PSys power sensors only after their RAPL domains produce a valid reading.
- Carried forward the V1.2.9 move of Sensor Sources into Monitoring and removal of the separate Data Sources group.
- Carried forward the V1.2.9 36-column Custom layout with fine width control and dense packing below shorter cards in the desktop app and Web Monitor.
- Carried forward the V1.2.9 Sensor Sources diagnostics that distinguish active Intel package power from optional unavailable processor/platform domains.
- Carried forward the V1.2.9 settings-workspace redesign with flat category surfaces, responsive fields, modern switches, and clearer action hierarchy.
- Carried forward the V1.2.9 single-surface On-Screen Overlay editor for placement, sizing, arrangement, content, and colors.

### Fixed
- Fixed resizing cards in Summary Mode also changing the corresponding cards in the normal dashboard.
- Fixed Web Monitor Summary Mode inheriting the normal dashboard's card dimensions or order instead of its own layout.
- Carried forward the V1.2.9 fix for unsupported Intel Memory and Platform power domains appearing permanently as `0 W` sensors.
- Carried forward the V1.2.9 AMD native FPS/frame-time fixes using installed-adapter detection, hybrid/display tracking, and displayed/presented/QPC timing fallbacks.
- Carried forward the V1.2.9 PresentMon cleanup and stale ETW-session recovery fix for forced capture shutdowns and Windows error 1450.
- Carried forward the V1.2.9 Custom layout fixes for coarse width jumps and blank areas below shorter cards.
- Carried forward the V1.2.9 fix for AMD and NVIDIA Native FPS/Frame Time samples being discarded because capture-relative and system-wide timestamps were compared incorrectly.

## 1.2.9 - 2026-07-21

### Added
- Added explicit diagnostics for Intel RAPL domains that do not report usable energy-counter data.
- Added automatic GPU-vendor and FPS capture-method diagnostics, with AMD displayed-frame timing and presented-frame fallback.
- Added an individual reset-name button beside every detected sensor's rename button.
- Added a persistent `Hide Unticked` / `Show All` control beside Sensor Selection search. It combines with search, hides empty categories, and is included in settings profiles and exports.
- Added settings-wide search that locates and opens matching controls across every category without overwriting the user's saved accordion state.

### Changed
- Intel CPU Package, Cores, Memory/DRAM, and Platform/PSys power sensors are now published only after their corresponding RAPL energy counters produce a valid reading.
- Moved Sensor Sources into the Monitoring group and removed the separate Data Sources group.
- Reworked Custom card sizing into a 36-column, fine-grained dense layout shared by the desktop app and Web Monitor. Shorter cards can now have later cards packed directly beneath them instead of reserving the tallest card's full row.
- Updated the Sensor Sources status to distinguish an active Intel package-power sensor from optional processor/platform domains that are not exposed by the current CPU, firmware, or driver.
- Redesigned the complete settings workspace with one surface per category, flat expandable setting rows, clearer category descriptions, modern switch controls, responsive field grids, and a neutral/primary action hierarchy.
- Rebuilt On-Screen Overlay settings as a single structured editor with placement, sizing, arrangement, content, and color sections instead of the previous triple-nested card layout.

### Fixed
- Fixed unsupported Intel CPU Memory and Platform power domains appearing as permanent `0 W` sensors. Valid domains remain available after their first real sample, and a later genuine zero remains visible instead of being mistaken for an unsupported sensor.
- Fixed native FPS and frame time remaining at zero on affected AMD systems by detecting installed adapters, enabling hybrid/display tracking for AMD, and preferring `MsBetweenDisplayChange` with `MsBetweenPresents` and QPC timing as fallbacks.
- Fixed forced PresentMon shutdowns leaving abandoned ETW trace sessions that could eventually prevent new captures from starting with Windows error 1450. The sensor host now shuts down its trace cleanly and recovers orphaned SiR sessions before starting.
- Fixed Custom layout width resizing jumping by entire large grid columns and fixed blank vertical areas beneath shorter cards.
- Fixed Native FPS and Native Frame Time remaining at zero across AMD and NVIDIA systems because capture-relative PresentMon timestamps were being compared with the system-wide stopwatch timeline and discarded before a valid sample window could form.

## 1.2.8 - 2026-07-21

### Added
- Added a lightweight persisted sensor catalogue so enabled sensor rows can appear immediately as `Detecting...` during cold enhanced-hardware discovery without presenting stale readings as live data.
- Added startup timing, forced collector recovery, enabled-alert filtering, sensor catalogue cache, enhanced-administrator migration, and window visibility regression coverage.

### Changed
- Split enhanced hardware discovery into independent processor, graphics, motherboard/controller, and storage/network phases so one slow hardware family no longer blocks every enhanced sensor group.
- Reduced the native sensor-host failure retry delay from ten seconds to 1.5 seconds and temporarily retains the latest valid snapshot during a transient collector restart.
- Enhanced Hardware Sensors now also enables `Launch app as administrator`, including one-time migration for existing installations and normalization of legacy profiles/imported settings.
- Updated the themed Enhanced Hardware Sensors confirmation to explain that Windows will request administrator access on future launches.
- Sensor Alert selection now contains only individually enabled sensors from enabled categories and refreshes immediately when those selections change.

### Fixed
- Fixed enhanced sensor cards disappearing for roughly ten seconds after applying or switching profiles by avoiding unnecessary reloads and gracefully closing the collector before required reloads.
- Fixed cold-launch sensor visibility by progressively publishing each detected hardware family and preserving placeholder rows until live values arrive.
- Fixed a startup window race where a manually opened window could minimize itself back to the tray when sensor detection completed.
- Fixed normal non-tray launches remaining hidden until the full sensor catalogue had loaded; the main window now appears at DOM readiness.

## 1.2.7 - 2026-07-21

### Added
- Added a lightweight persisted sensor catalogue so enabled sensor rows can appear immediately as `Detecting...` during cold enhanced-hardware discovery without presenting stale readings as live data.
- Added startup timing, forced collector recovery, enabled-alert filtering, sensor catalogue cache, enhanced-administrator migration, and window visibility regression coverage.
- Added a consent-driven, hash-verified bundled PawnIO driver installer for Intel RAPL package-power and other protected Enhanced Hardware Sensor readings, with driver and package-power diagnostics in Data Sources.
- Added signed, hash-verified PresentMon 2.4.1 presentation-event capture to the native sensor host, providing common `Native FPS` and `Native Frame Time` sensors for AMD, NVIDIA, and Intel GPUs without a separate installation.

### Changed
- Split enhanced hardware discovery into independent processor, graphics, motherboard/controller, and storage/network phases so one slow hardware family no longer blocks every enhanced sensor group.
- Reduced the native sensor-host failure retry delay from ten seconds to 1.5 seconds and temporarily retains the latest valid snapshot during a transient collector restart.
- Enhanced Hardware Sensors now also enables `Launch app as administrator`, including one-time migration for existing installations and normalization of legacy profiles/imported settings.
- Updated the themed Enhanced Hardware Sensors confirmation to explain that Windows will request administrator access on future launches.
- Sensor Alert selection now contains only individually enabled sensors from enabled categories and refreshes immediately when those selections change.
- Changed CPU aggregate power selection to use sensor type and prefer the package-power domain instead of relying on ambiguous label matching.

### Fixed
- Fixed enhanced sensor cards disappearing for roughly ten seconds after applying or switching profiles by avoiding unnecessary reloads and gracefully closing the collector before required reloads.
- Fixed cold-launch sensor visibility by progressively publishing each detected hardware family and preserving placeholder rows until live values arrive.
- Fixed a startup window race where a manually opened window could minimize itself back to the tray when sensor detection completed.
- Fixed normal non-tray launches remaining hidden until the full sensor catalogue had loaded; the main window now appears at DOM readiness.
- Fixed **Enable Browser View** not immediately starting or stopping the Web Monitor, and synchronized the header Web button with the requested runtime state so it can enable a service whose settings checkbox was previously off.
- Serialized Web Monitor start/stop transitions to prevent rapid setting and header changes from racing each other.
- Fixed Intel CPU package-power readings being absent or represented by invalid zero sensors when the required low-level driver was unavailable, and disambiguated CPU sensors that share a base name across temperature, voltage, clock, and power types.
- Fixed native FPS being limited to AMD's vendor-specific LibreHardwareMonitor sensor; FPS now follows the foreground rendering process across supported GPU vendors and keeps the last active game selected while the dashboard is focused.
- Fixed custom sensor names not updating in the Web Monitor until SiR was restarted; rename changes are now applied to and immediately republished in the live browser payload.

## 1.2.6 - 2026-07-21

### Added
- Added the bundled `SiR.SensorHost` collector for CPU load, memory, drive, and network telemetry without a separate monitoring application.
- Added optional Enhanced Hardware Sensors using the bundled LibreHardwareMonitor library for supported GPU, temperature, clock, power, voltage, fan, and FPS readings.
- Added isolated line-delimited JSON IPC between Electron and the persistent sensor host.
- Added sensor-host build, integration-test, benchmark, and packaging support.
- Added a searchable Sensor Selection list.
- Added a built-in overall CPU Clock Speed sensor, with enhanced average-clock data used when available.
- Enabled native enhanced telemetry for supported digital PSUs and clearly labelled motherboard +12 V, +5 V, and +3.3 V rails.
- Added direct native USB telemetry for Thermaltake DPS/iRGB PSUs using VID `264A`, PID `2329`, including AC input voltage, rail voltage/current/power, total output power, temperature, and fan speed.
- Added protocol-aware, read-only native telemetry for 15 Corsair HXi/RMi USB IDs, covering HX550i through current HX1200i/HX1500i generations.
- Added native PMBus-over-HID telemetry for NZXT E500, E650, and E850 digital PSUs, including five output rails, temperature, fan speed, and total output power.
- Added an auditable hardware support registry and packaged `HARDWARE-SUPPORT.md` covering direct PSU IDs, intentional incompatible-protocol exclusions, and common enhanced-mode controller families.
- Added an administrator restart confirmation when enabling Enhanced Hardware Sensors.
- Changed the Enhanced Hardware Sensors confirmation to an in-app dialog that follows the selected theme and custom colors.
- Added shared Compact, Balanced, Wide, and Stacked sensor-card layout presets under Appearance.
- Added a Custom layout mode that enables card resize handles and preserves its manual geometry separately from fixed presets.
- Added layout preset, card order, card dimensions, graph state, sidebar width, and complete overlay preference coverage to settings profiles and exported settings.
- Added a saved Startup & Tray option to request administrator privileges whenever the app launches.

### Changed
- Changed the default data source to Built-in Sensors; RTSS, AIDA64, HWiNFO, and LHM shared-memory sources are now optional compatibility providers.
- Added curated default selection for built-in sensors so expanded hardware discovery does not flood the dashboard.
- Moved standard sensor sampling away from synchronous per-refresh PowerShell processes.
- Corrected network transferred-data units and added automatic binary scaling for B/s through TB/s and MB through TB.
- Changed built-in memory read/write telemetry to useful Windows memory activity rates and added automatic B/s through TB/s scaling across desktop, web, and overlay views.
- Corrected Sensor Selection category collapsing while a search is active.
- Applied the SiR product name, AppUserModelID, and icon identity to Windows task grouping and Electron subprocesses.
- Unified desktop and Web Monitor card width, height, spacing, padding, and box sizing so both views follow the selected layout consistently.
- Changed active Web Monitor, Discord, and Overlay header controls to follow the selected theme accent instead of using hard-coded green styling.
- Kept direct PSU polling telemetry-only, cached sub-second repeat requests, and throttled unavailable-device retries to protect host and application performance.

### Fixed
- Fixed installed builds missing `resources/app-update.yml`, and added a writable GitHub-feed fallback so update checks no longer fail with a local `ENOENT` error.
- Fixed sensor reordering being disabled by an active Sensor Selection search.
- Fixed filtered reordering so hidden sensors retain their relative positions.
- Stabilized drag edge-scrolling and allowed mouse-wheel, trackpad, arrow-key, and page-key scrolling while a sensor is grabbed.
- Removed the obsolete Web Monitor empty-state instruction that referred to MSI mode.
- Fixed grouped-line overlay values being clipped by measuring the longest configured line and widening the OSD panel without wrapping it.
- Fixed the grouped-line overlay briefly collapsing and re-expanding on every sensor refresh.
- Fixed the installer finish-page administrator option by launching through the desktop user with an explicit elevation request and application-side fallback.

## 1.2.5 - 2026-05-13

### Added
- Added named Settings Profiles in `Backup / Restore`:
  - Save current settings as a profile
  - Apply selected profile
  - Rename selected profile
  - Delete selected profile
- Added clearer profile UX labels to distinguish:
  - profile name input (used for Save/Rename)
  - saved profile selector (used for Apply)
- Added safer Web Monitor controls under Connectivity:
  - `Require Access Token` toggle
  - `Read-only mode (API only)` toggle
  - `Generate New Token` action
  - `Copy Token` action
- Added live bind-risk warning text when using wide host bindings (`0.0.0.0` / `::`).
- Added per-sensor alert rules in Monitoring:
  - condition operator
  - threshold
  - cooldown
  - severity (`Warning` / `Critical`)
- Added visual alert-state highlighting for triggered sensors in:
  - main dashboard cards
  - overlay rows/groups
  - web monitor rows
- Added `Disable glow effects` appearance toggle to globally remove glow/shadow effects across desktop and web monitor UI.

### Changed
- Expanded web monitor settings model to persist auth token requirement and API-only mode.
- Updated `Open in Browser` behavior to include token query when token auth is enabled.
- Updated web monitor status text to indicate API-only runtime mode.
- Updated README documentation for profiles and web monitor security options.
- Updated Sensor Alerts UX with clearer field labeling and enabled-rule indicators.
- Updated Discord Rich Presence state text to show running app version as `vX.X.X`.
- Removed the clickable web monitor URL text line from Connectivity (kept `Open in Browser` button).
- Expanded dashboard card resizing support to include Summary Mode card width/height adjustments.
- Increased dashboard width-resize granularity with tighter snap behavior and finer grid minimum sizing.
- Reworked web monitor header controls so browser-open action is integrated into the existing `Web` toggle button.
- Updated web monitor dashboard layout density so browser cards use single-span layout and better match desktop per-row packing.
- Updated web monitor header branding icon source to higher-quality PNG rendering.
- Updated card width persistence to store effective pixel width for better cross-view mapping.

### Fixed
- Fixed a startup initialization regression that could prevent telemetry rendering after profile feature integration.
- Fixed profile rename flow by moving to explicit input-based rename behavior.
- Fixed settings temperature unit display mojibake (`Â°C` / `Â°F` -> `°C` / `°F`).
- Fixed web monitor layout over-spanning by mapping desktop card widths to web spans instead of using raw desktop span values.
- Fixed missing web monitor tab favicon by restoring explicit favicon/shortcut icon links with ICO-first fallback.

## 1.2.4 - 2026-05-12

### Added
- Added an auto-check-for-updates toggle in settings so update checks can be enabled/disabled by preference.
- Added configurable startup delay support with user-selected delay time before monitor initialization.
- Expanded the Setup Guide with more in-depth onboarding content and clearer setup instructions.
- Added `Overlay Category Order` controls in Overlay Settings with drag-and-drop ordering and reset-to-default support.

### Changed
- Updated webview ping labeling to use `Ping` terminology consistently instead of `Latency`.
- Enhanced Setup Guide dropdown hover styling with glow feedback for better visual affordance.
- Added an outer glow treatment to category windows and their contained settings sections for stronger visual grouping.
- Improved settings sidebar header branding mark (larger icon with reduced internal empty space) for clearer visual balance.
- Updated Overlay Settings structure to use the same full accordion section behavior as the rest of the settings UI.
- Extended settings export/import coverage to include overlay category ordering preferences.
- Added a focused desktop performance pass to reduce renderer CPU usage:
  - cached overlay category order in-memory instead of repeated per-tick `localStorage` reads
  - skipped web payload rebuild work while Web Monitor is not running
  - precomputed sensor display labels/formatted values once per update cycle for reuse in render/signature paths
  - cached active temperature unit in-memory for hot-path value normalization

### Fixed
- Fixed webview ping status icon rendering so it no longer appears as a plain green dot and now reflects the intended ping icon behavior.
- Fixed Overlay Settings dropdown arrow/toggle behavior and partial container rendering mismatch in the On-Screen Overlay section.
- Added clearer drag insertion indicators for overlay category reordering (before/after drop target lines) to make placement intent visible while dragging.
- Fixed an app termination edge case where the overlay could remain active after the main app closed by explicitly shutting down overlay window/hotkey during quit/close lifecycle hooks.

## 1.2.3 - 2026-05-12

### Added
- Added a dedicated `Ping` sensor group (main UI + overlay) with live metrics:
  - Current
  - Average
  - Minimum
  - Maximum
  - Packet Loss
- Added `Latency Host` setting to configure the target used for ping sampling.
- Added per-category overlay line-limit controls (FPS/CPU/GPU/RAM/PSU/Fans/Network/Ping/Drives/Other).
- Added an `Advanced` toggle to show/hide per-category overlay line-limit controls.
- Added broad tooltip coverage across settings and key header controls to improve discoverability.
- Added top-level collapsible dropdowns for main settings categories:
  - Appearance
  - Monitoring
  - Backup / Restore
  - Data Sources
  - Connectivity
  - App Behavior

### Changed
- Renamed `Latency` presentation labels to `Ping` across the main UI and overlay.
- Reworked overlay grouped-line rendering to support per-category line limits.
- Refined overlay grouped-line layout/alignment so single-line and multi-line group displays are consistently aligned.
- Reworked settings visual hierarchy from a heavy accordion stack toward a cleaner tree-like structure.
- Improved settings spacing and transition behavior for smoother expansion/collapse at both group and section levels.
- Enhanced hover styling for select dropdowns with accent glow feedback.
- Improved overlay per-category limit layout and responsiveness for better readability.
- Increased main dashboard panel width-resize granularity (finer horizontal resizing steps).
- Added panel width snapping with tuned step sizing for cleaner drag control.
- Reworked Setup Guide modal into icon-based dropdown sections for cleaner onboarding flow.
- Updated README documentation for Ping group support and overlay/ping settings additions.
- Finalized panel width resize behavior so cards reflow neighbors (no overlap) while keeping finer drag control.

### Fixed
- Fixed overlay grouped-line misalignment when line limits were set to 1.
- Fixed settings panel overlap/crowding issues in per-category overlay limit controls.
- Fixed sensor order drift when providers (notably AIDA) expose sensors late by preserving saved order entries instead of pruning missing sensors immediately.

### Backup / Export
- Updated settings export coverage to include newer overlay and ping-related settings, including:
  - per-category overlay line limits
  - advanced line-limit panel expanded/collapsed state
  - ping host target setting

## 1.2.2 - 2026-05-11

### Added
- Added overlay position unlock mode (`Unlock overlay position`) so the overlay can be temporarily dragged and repositioned.
- Added persisted custom overlay coordinates so dragged overlay position is restored.

### Changed
- Reorganized the Overlay Settings `Other` section into a cleaner layout (hotkey row + compact toggle cards).
- Restored and expanded README structure with full Table of Contents and current feature documentation.
- Updated setup/network guidance to clarify `0.0.0.0` can allow WAN/public exposure depending on firewall/router/public networking.

### Fixed
- Fixed setup/update/import modal close glyph rendering to display a proper `×` instead of mojibake.
- Fixed overlay grouped-line vertical text alignment so value text better matches label baseline.


## 1.2.1 - 2026-05-11

### Added
- Added a dedicated `FPS` sensor group card in the main dashboard, including FPS and Frame Time as first-class sensors.
- Added `FPS` visibility toggle under Visible Sensors so the FPS panel can be shown/hidden like CPU/GPU/RAM groups.
- Added robust global overlay hotkey support with broader key capture and accelerator fallbacks (including harder combinations and numpad variants).
- Added `NET` short label behavior for Network group title in overlay grouped-line mode.
- Added NSIS installer detail patch workflow and `dist:win` build path to improve installer detail output reliability.

### Changed
- Reworked RTSS shared-memory parsing to read real app entries and select actively updating sources, improving FPS/Frame Time correctness.
- Updated frame-time merge behavior to avoid stale/latching provider values and prefer live-derived values when needed.
- Improved grouped-line overlay readability with separators between values and adjusted spacing to reduce value collisions.
- Tightened overlay screen-edge positioning (top/left) to reduce offset from display edges.
- Refined overlay hotkey registration paths and startup registration behavior.
- Reorganized Overlay Settings UI:
  - Replaced overlay font-size dropdown with a slider.
  - Moved overlay font style controls into Overlay Settings.
  - Improved option alignment and consistency across overlay controls.
- Removed the Detection Mode dropdown from Settings (shared-memory mode is now implicit/fixed).
- Added a dedicated header Setup Guide button next to the Settings gear for faster access.
- Refreshed Setup Guide copy and visual styling to match the current UI language and layout.

### Fixed
- Fixed frame-time freezing behavior after RTSS launch in debug/live paths.
- Fixed provider/source handling so FPS and Frame Time paths behave consistently with source selection.
- Fixed overlay toggle hotkey state synchronization and re-enable behavior.
- Fixed multiple key-capture normalization issues that caused unreliable hotkey registration.
- Fixed installer build failure caused by invalid `beforePack` hook wiring.
- Fixed installer detail panel scripting pipeline so NSIS detail output hooks are correctly injected during packaging.
- Fixed overlay sensor row alignment when `Font Size` and `Unit Scale` differ, so names and values stay visually aligned.

### Removed
- Removed debug toggle/button and debug panel from the main UI.
- Removed AFMF compatibility toggle from overlay settings after review.

## 1.2.0 - 2026-05-7

### Added New Features
- Overlay System — Added a persistent, always‑on‑top transparent overlay for real‑time sensor display.
- Enable/Disable Toggle — Users can now activate or deactivate the overlay with a single checkbox.
- Font Controls — Introduced font size presets (including X‑Large), font family selection, and optional bold styling.
- Position Selector — Overlay can now be anchored to screen corners, including Top Left.
- Style Modes — Added “Grouped line” display mode for structured sensor grouping.
- Hotkey Support — Early implementation of a toggle hotkey (WIP, Doesn't Function Yet!).
- Monitor Selection — Users can choose which display the overlay appears on.

### Added Customization Improvements
- Group Spacing Slider — Fine‑tune spacing between grouped sensor lines.
- Unit Scale Slider — Adjust scaling of measurement units for readability.
- Background Opacity — Smooth slider for transparency control.
- Show Units Toggle — Optional display of measurement units.

### Added Visual Enhancements
- Text Color Picker — Choose custom text color.
- Value Color Picker — Separate color control for numeric values.
- Background Color Picker — Customize overlay background tint.

### Added General Improvements
- Instant Apply — All overlay changes now apply immediately without restarting the app.
- Sensor Integration — Overlay automatically uses the user’s selected sensors for display.

## 1.1.9 - 2026-04-26

### Added
- Added a full visual overhaul for the Settings sidebar with cleaner section hierarchy, richer spacing, and theme-aware control styling.
- Added per-style selection buttons in Appearance so each visual mode can be chosen directly.
- Added themed header action styling so `Summary Mode`, `Web`, `Discord`, and the settings gear share a matching control treatment.
- Added icons to the `Summary Mode` header control and active-state feedback when summary mode is enabled.

### Changed
- Reorganized the Settings panel into a more polished control-panel layout while preserving existing functionality and saved settings behavior.
- Improved preset theme colors so the built-in theme palette appears more saturated and closer to the intended color names.
- Updated theme switching so theme-driven custom colors refresh correctly when changing presets.
- Reworked style selection from a text-based cycle action into direct buttons for `Classic`, `Neon`, `Minimal`, and `Terminal`.
- Improved dropdown/select styling to better match the app theme and remain readable against the dark UI.
- Adjusted Sensor Selection category layout to a single-column flow to avoid overlap issues while expanding groups.
- Adjusted Discord recoonect and activity interval down to 5 seconds from 15 seconds, this should help it re-register in the event of a disconnect or toggle.

### Removed
- Removed the `Glass` theme and its related code paths.
- Removed the temporary settings overview strip from the redesigned sidebar after review.

### Packaging
- Built Windows release artifacts for `1.1.9` under `V1.1.9` (NSIS installer, portable executable, blockmap, and `latest.yml`).



## 1.1.8 - 2026-04-04

### Added
- **Header Toggle Buttons**: Added clickable toggle buttons to the app header for quick access to Web Monitor and Discord Rich Presence features.
  - Web Monitor button shows "Web: Off" when disabled, and "Web: {host}:{port}" when running (green).
  - Discord button shows "Discord: Off" when disabled, "Discord: On" when enabled but disconnected, and "Discord: On" (green) when connected.

### Changed
- **Cleaner Settings UI**: Removed the Discord presence status indicator pill from the Settings sidebar under Connectivity. Status is now displayed via the header toggle button instead.
- **Streamlined Web Monitor Toggle**: The Web Monitor toggle button in the header provides quick on/off access to the Web Monitor feature.

### Packaging
- Release packaging for v1.1.8: artifacts produced under `dist_release_118` (NSIS installer, portable executable, and blockmap).



## 1.1.5 - 2026-03-11
### Added
- Export / Import settings with a simplified import flow and a Backup & Restore option.
- Embedded the SiR icon as the Web Monitor favicon and improved web monitor metadata.
- Scrollable release notes area in the in-app updater dialog.

### Changed
- Replaced the textual `Monitoring Mode` header button with a compact settings gear icon that opens/closes the Settings sidebar and swapped the header action order so `Summary Mode` appears before Settings.
- Removed `Low Overhead Mode` and cleaned up related code paths (summary population now runs continuously in normal mode).
- Renamed the Web Monitor small indicator from `Live` to `Sharing` for clarity when publishing the web view.

### UI
- Removed the Import modal preview and tightened modal footer button spacing.
- Reduced spacing between the update prompt and the changelog box; changelog content is now contained in a scrollable area.

### Packaging
- Release packaging for v1.1.5: artifacts produced under `dist_release_115` (NSIS installer, portable executable, and blockmap).

### Fixed
- Prevented new installs from auto-launching in Summary Mode (defaults to Monitoring).
- Removed unintended bar/graph icon next to the header app icon.
- Ensured packaged Windows icon uses the circle `SiR_SM_Circle.ico` asset.

## 1.1.4 - 2026-03-08

### Added
- Settings → Connectivity: Discord Rich Presence dropdown allowing users to enable or disable Rich Presence without uninstalling the app.

### Changed
- Discord Rich Presence implemented using an in-repo IPC helper to avoid native build dependencies; presence is disabled immediately when turned off in settings.


## 1.1.2 - 2026-03-07

### Added
- Added per-sensor custom naming in Sensor Selection with inline rename editing.
- Added `Reset Custom Sensor Names` control to clear all custom sensor name overrides.

### Changed
- Changed sensor reordering in Sensor Selection to drag-and-drop only by removing up/down arrow controls.
- Improved inline rename field sizing and spacing so text is fully visible while editing.

### Fixed
- Fixed HWiNFO DRAM bandwidth sensors to appear in the Memory section instead of CPU.
- Renamed HWiNFO DRAM bandwidth labels to `Memory Read` and `Memory Write`.
- Fixed sensor rename interaction reliability by replacing dialog-dependent behavior with inline editor flow in Sensor Selection.

## 1.1.1 - 2026-03-07

### Added
- Added temperature unit selector under Appearance settings:
  - Celsius (°C)
  - Fahrenheit (°F)
- Added persistent temperature unit preference so selected unit is remembered across app restarts.

### Changed
- Updated temperature rendering pipeline so converted units are applied consistently across desktop cards, summary values, graph labels, and web monitor payload data.

### Fixed
- Fixed a renderer initialization regression introduced during temperature-unit integration that could prevent sensor updates and disable top-right header button actions.

## 1.1.0 - 2026-03-07

### Added
- Added expanded style preset system for desktop and web monitor views with multiple visual variants:
  - Classic
  - Neon
  - Minimal
  - Glass
  - Terminal
- Added per-style group icon sets, synced between desktop and browser views.

### Changed
- Updated the header toggle label from `View` to `Style` to better reflect full visual preset switching.
- Updated style mode switching to sync through the web payload so browser and desktop stay visually aligned.

### Fixed
- Fixed theme switching so accent-driven colors (sensor value, icon, graph, and block header) correctly update when changing color themes.
- Fixed color picker synchronization after theme switches/resets so controls always reflect active applied colors.
- Fixed remaining hard-coded color paths in style presets so custom color settings and themes affect all style variants more consistently.

## 1.0.9 - 2026-03-07

### Changed
- Updated post-download updater messaging to clearly instruct users to press `Restart to Install` after download completes.

### Fixed
- Fixed Web Monitor updates pausing while the desktop app window is minimized by disabling renderer background throttling.
- Fixed Web Summary layout spacing to better match desktop Summary Mode and reduce sensor-name truncation.
- Fixed Web Summary fallback for static sensors (for example `LAN IP`, `WAN IP`, and `Memory Timings`) so they show current values instead of `Collecting summary...`.
- Fixed Web Summary unit handling for network sensors so fan values reliably show `RPM` and total upload/download are treated as totals.
- Fixed Web Summary conversion for total upload/download values to switch from `MB` to `GB` when totals exceed `1024 MB`.

## 1.0.8 - 2026-03-06

### Changed
- Refined browser Summary Mode layout and spacing to better align with the desktop Summary Mode presentation.
- Updated network display labels for readability with long values:
  - `External IP Address` → `WAN IP`
  - `Primary IP Address` → `LAN IP`

### Fixed
- Fixed browser Summary Mode fallback text for static sensors so values are shown instead of `Collecting summary...` when appropriate.
- Fixed browser Summary Mode unit behavior for network sensors, including total upload/download handling and fan unit consistency.
- Fixed browser Summary Mode total upload/download display conversion from `MB` to `GB` once values exceed `1024 MB`.

## 1.0.7 - 2026-03-06

### Changed
- Improved graph performance by updating graph history only when a sensor graph is actually expanded/visible.
- Graph history data is now cleared for sensors whose graph is not expanded to reduce background memory/work.
- Reworked the sensor refresh scheduler to use drift-corrected timing for more consistent 1000ms update cadence.
- Shortened network label text for long values:
  - `External IP Address` → `WAN IP`
  - `Primary IP Address` → `LAN IP`
- Increased Web Monitor layout width to better match desktop panel sizing and reduce cramped card rendering in browser view.

### Fixed
- Fixed unnecessary background graph-history accumulation when no graphs were open.
- Updated README release asset naming to match updater-safe artifact names.
- Fixed occasional apparent "every other second" UI skips by forcing scheduler-driven renders when due.
- Fixed RAM timing display truncation (for example `18-22-22-42` no longer collapsing to `18.00`).

## 1.0.6 - 2026-03-06

### Added
- Added GitHub release updater integration with manual in-app flow:
  - Check for Updates
  - Download Update
  - Restart and Install after download
- Added update status modal and updater state handling in settings.
- Added `Open Latest Release` fallback path for release-page updates.
- Added resizable settings sidebar width via drag handle, with persisted width.
- Added app version to desktop window title (`SiR System Monitor v<version>`).
- Added app version to Web Monitor header metadata line.

### Changed
- Switched update behavior to user-driven/manual (no automatic download/install).
- Updated no-update status text to `No Updates Found`.
- Increased default desktop window size to `1600x900`.
- Setup Guide checkbox (`Don't show this again on startup`) moved to top.
- Setup Guide modal content is now explicitly scrollable.
- Standardized installer artifact names to updater-safe format:
  - `SiR-System-Monitor-Setup-<version>.exe`
  - `SiR-System-Monitor-Portable-<version>.exe`

### Fixed
- Fixed `Open Latest Release` button behavior with reliable fallback URL handling.
- Fixed update download 404 caused by release asset filename mismatch.
- Fixed package bloat regression by excluding `dist*` outputs from packaged app files.
- Restored expected installer size range after output-folder inclusion issue.

## 1.0.5 - 2026-03-05 (estimated)

### Added
- Added desktop `Low Overhead Mode` toggle in the header controls.
- Added per-color customization controls in Settings:
  - Font color
  - Sensor name color
  - Sensor value color
  - Icon color
  - Graph color
  - Sensor block header color
  - Outline color
  - Background color
- Added `Reset to Theme Defaults` action for color customization.
- Added tooltip coverage for major settings/actions and dynamic sensor ordering controls.

### Changed
- Restored `Summary Mode` as a standalone desktop button.
- Summary statistics now populate continuously in normal mode (not dependent on opening Summary tab/view).
- While Low Overhead Mode is active:
  - Monitoring Mode is forced on.
  - Summary stat population is disabled.
  - Summary controls are hidden/locked (desktop and browser view).
- Web monitor header now shows friendly mode label (`Shared Memory`) with last update time.

### Fixed
- Prevented browser Summary mode activation while Low Overhead Mode is enabled.
- Suppressed zero-value external web text like `FPS: 0 | Frame Time: 0.00ms`.
- Fixed sensor selection category collapse/expand button visibility at very large font sizes.
- Fixed title and mode buttons to correctly follow font color customization.
- Fixed desktop Monitoring/Summary/Low Overhead button outlines to follow configured outline color.
- Fixed browser Summary button outline to follow configured outline color.
- Fixed graph line and sensor block header color channels to follow custom color settings across desktop and web.

## 1.0.4 - 2026-03-04 (estimated)

### Added
- Added initial in-app update checker UI in App Behavior settings.
- Added GitHub repository metadata/publish configuration used by update checks.
- Added update status messaging pipeline between main and renderer process.

### Changed
- Updated Electron runtime to `40.7.0`.
- Refined update UX from basic status-only checks toward modal-driven flow.

### Fixed
- Improved handling for missing updater metadata (`latest.yml`) by showing fallback guidance.
- Removed obsolete `Restart to Install Update` sidebar path once modal flow replaced it.

## 1.0.3 - 2026-03-03 (estimated)

### Added
- Added Web Monitor runtime controls in settings (enable, host/port, open URL).
- Added browser-accessible monitor view and JSON endpoint.
- Added setup guide modal for shared-memory provider onboarding.

### Changed
- Improved grouped sensor rendering and category organization for CPU/GPU/RAM/PSU/Fans/Network/Drives/Other.
- Improved persisted app behavior options (startup/minimized/tray integration).

### Fixed
- Fixed tray/minimize/close behavior edge cases.
- Fixed intermittent stale UI refresh behavior under lower activity.

## 1.0.2 - 2026-03-02 (estimated)

### Added
- Added sensor selection panel with per-sensor visibility control.
- Added sensor ordering controls with persisted order.
- Added graph expansion/history for selected sensor rows.

### Changed
- Improved refresh cadence and rendering stability for large sensor lists.
- Improved summary mode readability and group layout behavior.

### Fixed
- Fixed several sensor value formatting and ordering consistency issues.

## 1.0.1 - 2026-03-01 (estimated)

### Added
- Added initial settings sidebar structure and grouped cards layout.
- Added shared-memory provider toggles (RTSS/AIDA64/HWiNFO/LHM).
- Added installer and portable packaging pipeline.

### Changed
- Improved base theme defaults and typography scaling.

### Fixed
- Fixed early startup/runtime stability issues in packaged builds.

## 1.0.0 - 2026-02-29 (estimated)

### Added
- Initial public baseline release of SiR System Monitor.
