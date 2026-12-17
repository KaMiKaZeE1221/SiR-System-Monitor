# Native (Rust) vs Electron parity list

Compared on 2026-12-17: I captured each screen of the Electron build (v1.4.1) and
the native build side by side at 1920×1032, then went through every one of them.
✓ = now matches Electron · ≈ = matches in layout, with a small, deliberate
difference · ✗ = not ported yet.

## Settings › Backup / Restore
| Item | Status | Notes |
|---|---|---|
| Export Settings opens the Windows **Save** dialog | ✓ | Starts in Downloads, default name `SiR_Settings_<timestamp>.json`, JSON filter |
| Import Settings opens the Windows **Open** dialog | ✓ | JSON filter, then the Electron "Import Settings" confirm dialog (Apply Now / Apply & Reload / Cancel) |
| Profiles: name field, saved list, Apply / Save / Rename / Delete | ✓ | |

## Settings › Appearance
| Item | Status | Notes |
|---|---|---|
| Color Theme: Light / Dark / Follow Windows, accent swatches | ✓ | |
| Layout: Normal and Summary mode selects, notes | ✓ | |
| Font Settings: font, size, bold text, monospace values, glow | ✓ | |
| Animations: single-column switch stack, as Electron renders it | ✓ | Electron's grid lacks the `visibility-options` class, so it shows one column |
| On-Screen Overlay: status row, Placement & style (style, position, display, font), sliders, line limits, category order (drag), content & controls, overlay colours | ✓ | Category style, Display picker, font step, group spacing, unit scale, per-group line limits and category order were added |
| Overlay colour cards | ✓ | Single-word labels clip like Electron's ("Backgroun…") instead of wrapping; swatches have the native colour-input frame |
| Temperature Unit, Custom Colors, Style presets | ✓ | |

## Settings › Monitoring
| Item | Status | Notes |
|---|---|---|
| Refresh Rate slider (1000 to 5000 ms) and graph history length | ✓ | The note now wraps at the panel width |
| Sensor Sources: Built-in and Enhanced switches, driver status, Install/Update Hardware Access Driver | ✓ | Enhanced asks for confirmation, then restarts as administrator, as Electron does |
| Sensor Sources: RTSS / MSI, AIDA64, HWiNFO / LHM shared memory | ✗ | The switches are shown and saved, but those providers aren't ported to the native collector yet |
| Ping Host, Visible Sensors | ✓ | |
| Sensor Selection: search, Hide Unticked, group cards, per-sensor rows with Overlay, rename and reset | ✓ | Name pills now wrap at Electron's width; grip and pencil icons use the icon font |
| Sensor Alerts | ✓ | The sensor picker shows short group names (RAM, Fans, Ping) |

## Settings › Connectivity
| Item | Status | Notes |
|---|---|---|
| Web Monitor: switches, host + port, token, read-only, Generate/Copy, Apply, Open in Browser | ✓ | Fixed the host/port row so the port box keeps its gap and reaches the right edge; Open in Browser stays clickable (it tells you when the monitor is stopped) |
| Discord Rich Presence | ✓ | |

## Settings › App Behavior
| Item | Status | Notes |
|---|---|---|
| Startup & Tray switches, startup delay | ✓ | |
| Performance: disable hardware acceleration, Clear App Cache, cache size | ≈ | The note says "sensor-catalog data" instead of "Chromium web data", because the native app has no Chromium cache |
| Recovery & Logging, App Updates | ✓ | |

## Dashboard header and Summary mode
| Item | Status | Notes |
|---|---|---|
| Summary Mode button uses `grid-1x2`; Exit Summary Mode uses `grid-3x3-gap` | ✓ | |
| Active mode buttons (Exit Summary / Exit Fan Control) use the Electron accent gradient | ✓ | |
| Title gives way (ellipsis) when the settings panel narrows the header | ✓ | It used to draw underneath the buttons |
| Summary rows: MIN / AVG / MAX on one baseline with the sensor name | ✓ | The values used to sit a few pixels high |

## Fan Control
| Item | Status | Notes |
|---|---|---|
| Hero card, guarded switch, low-RPM pulse, Return All Fans to BIOS | ✓ | |
| Controls cards (command/RPM tiles, assignment, output offset) | ✓ | The offset is now a typed, centred field like Electron's (it was a drag box) |
| Curve Studio: target select **with collapse button** | ✓ | The collapse button was missing |
| Curve point editor | ✓ | Small grey number fields, as in Electron (they were large drag boxes) |
| Safe minimum / Hysteresis / Emergency | ✓ | Plain typed fields showing `20`, `0.5`, `90` (they were drag boxes showing `20.0`) |
| Safety note | ✓ | Wraps instead of being cut off |

## Dialogs
| Item | Status | Notes |
|---|---|---|
| Setup Guide | ≈ | Step 2 reads "optionally enable enhanced sensors" because the compatibility sources aren't ported yet |
| Diagnostics | ≈ | The card descriptions describe the native checks (for example "Rust runtime" instead of "Electron processes") |
| Import Settings, Enhanced Sensors confirm | ✓ | Same text and buttons as Electron |

## Not ported yet (behaviour, not looks)
- RTSS / MSI Afterburner, AIDA64 and HWiNFO / LHM shared-memory providers.
- Migrating settings from an existing Electron install automatically on first launch. Importing an Electron backup file (Settings → Import) **is** supported: `src/electron_import.rs` maps its appearance, layout, sensor selection, names, order, alerts, overlay, providers, web monitor, fan control (including fan names) and app-behaviour settings. Electron settings with no native equivalent (window sizes, sidebar width, summary card sizes, colour palettes for the other display mode) are skipped.
- A signed auto-updater. The update check works, but installing still goes through the release page.
- Overlay display names come from Windows, so some monitors show a generic "Display N" name.
