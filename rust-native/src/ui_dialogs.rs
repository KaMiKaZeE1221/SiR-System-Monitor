//! Diagnostics, Setup Guide and rename dialogs.

use eframe::egui::{self, Align2, Color32, Pos2, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::{
    CollectorJob, Dialog, NativeMonitorApp, platform,
    theme::{self, Theme, icon},
};

const GUIDE: &[(&str, &str, &[&str])] = &[
    (
        icon::HDD_STACK_FILL,
        "1) Choose Sensor Providers",
        &[
            "**Built-in Sensors** provides CPU load, memory, drives, network and FPS telemetry without another monitoring app.",
            "**Enhanced Hardware Sensors** adds supported GPU, temperature, clock, power, voltage, and fan readings.",
            "Enable it in **Settings → Monitoring → Sensor Sources**. Most enhanced readings need administrator rights and the PawnIO driver.",
            "If several sources expose similar sensors, keep one preferred source first to avoid duplicate categories while building your layout.",
        ],
    ),
    (
        icon::SLIDERS2_VERTICAL,
        "2) Optional Provider Details",
        &[
            "**Built-in Sensors** automatically detects AMD, NVIDIA, and Intel adapters for native **FPS** and **Frame Time** through the bundled PresentMon collector.",
            "**RTSS, AIDA64 and HWiNFO** shared-memory sources are not part of the native build yet.",
            "**Enhanced access** depends on hardware, firmware, Windows security settings, and permissions.",
            "**If values look stale:** wait a few refresh cycles, then restart SiR so the sensor host reinitializes.",
        ],
    ),
    (
        icon::GRID_1X2_FILL,
        "3) Build Your Layout",
        &[
            "Use **Visible Sensors** to show/hide whole groups (FPS, CPU, GPU, Memory, PSU, Fans, Network, Ping, Drives, Other).",
            "Use **Sensor Selection** for per-sensor visibility, ordering and renaming.",
            "Drag a card by its title to reorder it, and drag the corner grip to resize it. Sizes snap to a fine 8 px grid (the Web Monitor uses the same grid), and cards locked together resize as one.",
            "Use **Summary Mode** for a session overview with minimum, average and maximum values.",
            "Right-click a sensor row to rename it, graph it, add it to the overlay or set an alert.",
        ],
    ),
    (
        icon::PC_DISPLAY_HORIZONTAL,
        "4) Overlay Setup",
        &[
            "Enable the overlay in **Appearance → On-Screen Overlay** or with the header button.",
            "Configure style, position, font size, colors, and background opacity.",
            "Set a global **Toggle Hotkey** to quickly show/hide the overlay in games or on the desktop.",
            "Unlock the overlay to drag it anywhere; it remembers the custom position.",
        ],
    ),
    (
        icon::GLOBE,
        "5) Web Monitor & Sharing",
        &[
            "Enable **Web Monitor** in Connectivity, then open the provided URL.",
            "Local-only access listens on **127.0.0.1**. Allowing other devices listens on **0.0.0.0**, which can also expose the port beyond your LAN if firewall or router rules allow it.",
            "If remote devices cannot connect, check Windows Firewall inbound rules for the selected port.",
            "Use an access token when sharing on a network you do not fully control.",
        ],
    ),
    (
        icon::CLOUD_ARROW_DOWN_FILL,
        "6) Update & Startup Controls",
        &[
            "Use **Auto-check for updates on startup** to check GitHub releases each launch.",
            "**Startup Delay** is usually unnecessary, but can help slow logins.",
            "After changing startup/tray behavior, do one full restart to confirm the launch behavior.",
        ],
    ),
    (
        icon::LIFE_PRESERVER,
        "7) Troubleshooting Missing/Stale Sensors",
        &[
            "Enable **Enhanced Hardware Sensors** for supported temperatures, clocks, power, voltage, and fans.",
            "For native FPS/Frame Time issues, run SiR as administrator and make sure the game is actively presenting frames.",
            "If a single group is empty, verify that group is enabled in **Visible Sensors** and not filtered out in **Sensor Selection**.",
            "If only Ping looks wrong, verify the configured Ping Host and wait for several samples before judging min/avg/max.",
            "Use **Diagnostics** to build a support report.",
        ],
    ),
    (
        icon::CHECK2_CIRCLE,
        "8) Final Validation Checklist",
        &[
            "CPU/RAM values update without another monitoring app.",
            "CPU/GPU/FPS/Ping groups show changing values (not static zeros).",
            "Overlay toggle and hotkey both work as expected.",
            "Web monitor opens and displays live updates.",
            "Settings exported successfully as a recovery point.",
        ],
    ),
];

/// In-depth Fan Control walkthrough, shown when Fan Control is opened.
const FAN_GUIDE_INTRO: &[&str] = &[
    "**Fan Control is experimental.** SiR only writes to fans you assign; every other fan stays on BIOS / automatic control, and **Return All Fans to BIOS** undoes everything at once.",
    "**Recommended order:** enable Enhanced Sensors → turn on guarded fan control → identify each fan → choose an assignment → build a curve → set the safety values → test under load.",
];

const FAN_GUIDE: &[(&str, &str, &[&str])] = &[
    (
        icon::HDD_STACK_FILL,
        "1) Before You Start",
        &[
            "Fan control needs **Enhanced Hardware Sensors**. Use **Enable Enhanced Sensors** in the Fan Control header; SiR restarts with administrator rights.",
            "The **PawnIO** low-level hardware driver must be installed (Settings → Monitoring → Sensor Sources shows an install button if it is missing).",
            "Only channels your motherboard or GPU lets software write are listed as writable. **Pumps, AIOs and PSU fans are protected** and always stay on hardware automatic control.",
            "If no writable controls are detected, your board's fan chip may not be supported or may be locked by firmware; leave fan control to the BIOS in that case.",
        ],
    ),
    (
        icon::SHIELD_CHECK,
        "2) Turn On Guarded Fan Control",
        &[
            "Switch on **Enable guarded fan control** in the header. Nothing changes until you give a fan an assignment other than **BIOS / Automatic**.",
            "**Low-RPM 100% recovery pulse** briefly runs a fan at full speed if it stalls or reads a very low RPM, so it can spin back up.",
            "**Return All Fans to BIOS** hands every fan back to the motherboard immediately. Fans also return to BIOS when SiR closes normally.",
        ],
    ),
    (
        icon::FAN,
        "3) Identify Each Fan",
        &[
            "The **Controls** card lists every channel with its live RPM and the command SiR is sending.",
            "To find out which header is which, set one fan to **Manual**, move its **Speed** slider, and watch which fan's RPM (or which physical fan) changes.",
            "Use **Hide this fan card** for empty headers or fans you never want to touch; **Show hidden** brings them back.",
        ],
    ),
    (
        icon::SLIDERS,
        "4) Choose an Assignment",
        &[
            "**BIOS / Automatic**: the motherboard controls the fan as if SiR were not running.",
            "**Manual**: a fixed speed from the **Speed** slider (20% to 100%). Good for testing or for a fan you want constant.",
            "**Global Curve**: follows one shared temperature curve. Assign it to case fans that should react together.",
            "**Custom Curve**: this fan gets its own independent curve, for example a CPU cooler that follows CPU temperature while case fans follow GPU temperature.",
            "**Output offset** adds or removes up to 50% on top of the manual or curve value, handy for evening out fans of different sizes on the same curve.",
            "**Assign Global Curve to all writable fans** (in Curve Studio) is a quick way to start.",
        ],
    ),
    (
        icon::BEZIER2,
        "5) Build a Curve in Curve Studio",
        &[
            "Pick **Global Curve** or a fan's **Custom curve** in the **Edit curve** list, or press **Edit global curve / Configure temperature curve** on a fan card.",
            "Choose the **Primary temperature** the fan should follow (for example CPU Tctl/Tdie or GPU hotspot). Tick **Average two temperature sensors** to blend in a second sensor.",
            "Drag the points on the graph, or type exact values in the **Temperature** and **Fan** fields. **Add point** allows up to 8 points; **Reset curve** restores the default.",
            "The **Live curve point** shows the current temperature and the speed the curve asks for right now.",
            "Keep the curve rising from left to right: a gentle slope at idle temperatures and a steeper climb toward your limit.",
        ],
    ),
    (
        icon::THERMOMETER_HALF,
        "6) Safety Values",
        &[
            "**Safe minimum %** is the lowest speed a curve may command. SiR never goes below an absolute floor of 20%.",
            "**Hysteresis °C** stops fans from pulsing up and down when the temperature sits right on a curve point; 2 to 3 °C works well.",
            "**Emergency °C**: at or above this temperature the fan jumps to 100%. Fans also go to 100% if their temperature sensor stops reporting.",
            "Speed changes ramp gradually, and a heartbeat returns fans to BIOS control if SiR stops responding.",
        ],
    ),
    (
        icon::ACTIVITY,
        "7) Test and Fine-Tune",
        &[
            "Run a game or a stress test and watch temperatures and RPM on the dashboard (add the fans to the overlay to see them in-game).",
            "If a fan is too loud at idle, lower the first curve points; if temperatures climb too high under load, raise the upper points or lower Emergency °C.",
            "Export a settings backup once you are happy (Settings → Backup / Restore).",
            "You can reopen this guide any time with the **?** guide button in the header while Fan Control is open.",
        ],
    ),
];

impl NativeMonitorApp {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        match self.dialog {
            Some(Dialog::Diagnostics) => self.diagnostics_dialog(ctx),
            Some(Dialog::SetupGuide) => self.setup_guide(ctx, false),
            Some(Dialog::FanGuide) => self.setup_guide(ctx, true),
            Some(Dialog::ImportSettings) => self.import_dialog(ctx),
            Some(Dialog::EnhancedConfirm) => self.enhanced_confirm_dialog(ctx),
            Some(Dialog::CurvePresetConfirm) => self.curve_preset_confirm_dialog(ctx),
            _ => {}
        }
        self.rename_dialog(ctx);
    }

    /// Confirms replacing or deleting a saved fan curve (Fan Control → Saved Curves).
    fn curve_preset_confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.curve_preset_confirm.clone() else {
            self.dialog = None;
            return;
        };
        let theme = self.theme.clone();
        let width = (ctx.content_rect().width() - 80.0).min(520.0);
        let (glyph, title, body, confirm, kind) = match &pending {
            crate::CurvePresetConfirm::Overwrite(name) => (
                icon::ARROW_REPEAT,
                "Replace saved curve?",
                format!(
                    "The saved curve \"{name}\" will be replaced with the current global curve (points, temperature sources, safe minimum, hysteresis and emergency temperature). Its old settings can't be brought back."
                ),
                "Replace",
                crate::kit::ButtonKind::Primary,
            ),
            crate::CurvePresetConfirm::Delete(name) => (
                icon::TRASH3,
                "Delete saved curve?",
                format!(
                    "The saved curve \"{name}\" will be deleted. The global curve your fans are using now is not changed."
                ),
                "Delete",
                crate::kit::ButtonKind::Danger,
            ),
        };
        let mut choice = None;
        let response = crate::motion::modal(ctx, egui::Id::unique("curve-preset-confirm"), &theme.motion, self.modal_frame(), Color32::from_black_alpha(150), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            if self.dialog_header(ui, Some(glyph), title, None, width) {
                choice = Some(false);
            }
            egui::Frame::new().inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                ui.set_width(width - 32.0);
                ui.add(egui::Label::new(RichText::new(body).font(Theme::fixed_semibold(15.0)).color(theme.text)).wrap());
            });
            let y = ui.cursor().top();
            let rect = ui.max_rect();
            ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, theme.button_border));
            egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 12, bottom: 14 }).show(ui, |ui| {
                ui.set_width(width - 32.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if crate::kit::button_auto(ui, &theme, confirm, kind).clicked() {
                        choice = Some(true);
                    }
                    if crate::kit::button_auto(ui, &theme, "Cancel", crate::kit::ButtonKind::Normal).clicked() {
                        choice = Some(false);
                    }
                });
            });
        });
        if response.should_close() && choice.is_none() {
            choice = Some(false);
        }
        let Some(accepted) = choice else { return };
        self.dialog = None;
        self.curve_preset_confirm = None;
        if !accepted {
            return;
        }
        match pending {
            crate::CurvePresetConfirm::Overwrite(name) => {
                match self.settings.fan_control.save_curve_preset(&name) {
                    Ok((saved, _)) => {
                        self.curve_preset_name.clear();
                        self.mark_dirty();
                        self.notify(format!("Saved curve {saved} updated with the current global curve."));
                    }
                    Err(error) => self.notify_error(error),
                }
            }
            crate::CurvePresetConfirm::Delete(name) => {
                if self.settings.fan_control.delete_curve_preset(&name) {
                    if self.curve_preset_rename.as_ref().is_some_and(|(renaming, _)| *renaming == name) {
                        self.curve_preset_rename = None;
                    }
                    self.mark_dirty();
                    self.notify(format!("Saved curve {name} deleted."));
                }
            }
        }
    }

    /// `#enhancedSensorsConfirmModal`.
    fn enhanced_confirm_dialog(&mut self, ctx: &egui::Context) {
        let theme = self.theme.clone();
        let width = (ctx.content_rect().width() - 80.0).min(620.0);
        let mut choice = None;
        let response = crate::motion::modal(ctx, egui::Id::unique("enhanced-confirm-dialog"), &theme.motion, self.modal_frame(), Color32::from_black_alpha(150), |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                if self.dialog_header(ui, Some(icon::SHIELD_LOCK_FILL), "Enable Enhanced Hardware Sensors?", None, width) {
                    choice = Some(false);
                }
                egui::Frame::new().inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    ui.set_width(width - 32.0);
                    ui.spacing_mut().item_spacing.y = 12.0;
                    for paragraph in [
                        "Enhanced Hardware Sensors reads low-level temperatures, fan speeds, clocks, power, and other hardware data.",
                        "Where required, SiR will install or update its bundled PawnIO hardware-access driver. This driver is needed for Intel CPU package power and other protected low-level readings; no separate monitoring application is installed.",
                    ] {
                        ui.label(RichText::new(paragraph).font(Theme::fixed_semibold(15.0)).color(theme.text));
                    }
                    theme::frame_highlight(&theme).show(ui, |ui| {
                        ui.set_width(width - 56.0);
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new(icon::ARROW_REPEAT).font(Theme::fixed_icon(16.0)).color(theme.accent_light));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "SiR System Monitor will also enable Launch app as administrator under Startup & Tray, then close and restart with administrator privileges. Windows will show a User Account Control prompt now and on future launches.",
                                    )
                                    .font(Theme::fixed_semibold(14.0))
                                    .color(theme.text),
                                )
                                .wrap(),
                            );
                        });
                    });
                });
                let y = ui.cursor().top();
                let rect = ui.max_rect();
                ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, theme.button_border));
                egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 12, bottom: 14 }).show(ui, |ui| {
                    ui.set_width(width - 32.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if crate::kit::button_auto(ui, &theme, "Enable & Restart", crate::kit::ButtonKind::Normal).clicked() {
                            choice = Some(true);
                        }
                        if crate::kit::button_auto(ui, &theme, "Cancel", crate::kit::ButtonKind::Normal).clicked() {
                            choice = Some(false);
                        }
                    });
                });
            });
        if response.should_close() && choice.is_none() {
            choice = Some(false);
        }
        let Some(accepted) = choice else { return };
        self.dialog = None;
        if !accepted {
            return;
        }
        self.settings.enhanced_sensors = true;
        self.set_behavior("launchAsAdministrator", serde_json::Value::Bool(true));
        self.save_settings_now();
        if crate::bridge::is_elevated() {
            self.sync_collector();
            return;
        }
        match crate::bridge::restart_elevated(&[
            "--sir-elevation-relaunch-attempted".into(),
            "--sir-install-hardware-access-driver".into(),
        ]) {
            Ok(()) => self.quit(),
            Err(error) => {
                self.settings.enhanced_sensors = false;
                self.save_settings_now();
                self.notify_error(format!("The administrator restart was cancelled. Enhanced Hardware Sensors remains disabled. ({error})"));
            }
        }
    }

    /// `#importSettingsModal`: shown after a settings file is picked.
    fn import_dialog(&mut self, ctx: &egui::Context) {
        let theme = self.theme.clone();
        let width = (ctx.content_rect().width() - 80.0).min(560.0);
        let mut choice = None;
        let response = crate::motion::modal(ctx, egui::Id::unique("import-settings-dialog"), &theme.motion, self.modal_frame(), Color32::from_black_alpha(150), |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                if self.dialog_header(ui, None, "Import Settings", None, width) {
                    choice = Some(0);
                }
                egui::Frame::new().inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    ui.set_width(width - 32.0);
                    theme::frame_highlight(&theme).show(ui, |ui| {
                        ui.set_width(width - 56.0);
                        ui.label(
                            RichText::new("Settings file loaded. Choose an action below to apply the imported settings.")
                                .font(Theme::fixed_bold(15.0))
                                .color(theme.text),
                        );
                    });
                });
                let y = ui.cursor().top();
                let rect = ui.max_rect();
                ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, theme.button_border));
                egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 12, bottom: 14 }).show(ui, |ui| {
                    ui.set_width(width - 32.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if crate::kit::button_auto(ui, &theme, "Cancel", crate::kit::ButtonKind::Normal).clicked() {
                            choice = Some(0);
                        }
                        if crate::kit::button_auto(ui, &theme, "Apply & Reload", crate::kit::ButtonKind::Normal).clicked() {
                            choice = Some(2);
                        }
                        if crate::kit::button_auto(ui, &theme, "Apply Now", crate::kit::ButtonKind::Normal).clicked() {
                            choice = Some(1);
                        }
                    });
                });
            });
        if response.should_close() && choice.is_none() {
            choice = Some(0);
        }
        let Some(choice) = choice else { return };
        self.dialog = None;
        let Some(imported) = self.pending_import.take() else {
            return;
        };
        if choice == 0 {
            return;
        }
        let mut imported = *imported;
        let behavior = imported.imported_behavior.take();
        self.settings.apply_import(imported);
        // An Electron backup also carries the startup/tray/logging/Discord switches.
        if let Some(serde_json::Value::Object(values)) = behavior {
            let discord = values.get("enableDiscordRichPresence").cloned();
            if let Some(current) = self.behavior.as_object_mut() {
                for (key, value) in values {
                    if current.contains_key(&key) {
                        current.insert(key, value);
                    }
                }
            }
            // One save for all of them; the Discord key also starts or stops rich presence.
            let value = discord.unwrap_or_else(|| {
                self.behavior
                    .get("enableDiscordRichPresence")
                    .cloned()
                    .unwrap_or(false.into())
            });
            self.set_behavior("enableDiscordRichPresence", value);
        }
        self.ping_host_draft = self.settings.ping_host.clone();
        self.pinger.set_host(&self.settings.ping_host);
        self.history
            .set_capacity(crate::history_capacity(&self.settings));
        self.sync_collector();
        self.apply_hotkey();
        self.overlay_applied = None;
        self.save_settings_now();
        if choice == 2 {
            // "Reload": rebuild fonts/theme and restart services from the saved file.
            self.font_family_applied.clear();
            if self.web_running {
                self.stop_web_monitor();
                self.start_web_monitor();
            }
            self.notify("Settings imported and reloaded.");
        } else {
            self.notify("Settings imported.");
        }
    }

    fn modal_frame(&self) -> egui::Frame {
        let theme = &self.theme;
        egui::Frame::new()
            .fill(if theme.dark {
                Color32::from_rgb(0x12, 0x12, 0x12)
            } else {
                Color32::WHITE
            })
            .stroke(Stroke::new(
                1.0,
                if theme.dark {
                    Color32::from_rgb(0x3a, 0x3a, 0x3a)
                } else {
                    theme.outline
                },
            ))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(0))
    }

    fn dialog_header(
        &self,
        ui: &mut Ui,
        glyph: Option<&str>,
        title: &str,
        subtitle: Option<&str>,
        width: f32,
    ) -> bool {
        let theme = &self.theme;
        let mut close = false;
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 16,
                right: 16,
                top: 14,
                bottom: 10,
            })
            .show(ui, |ui| {
                ui.set_width(width - 32.0);
                ui.horizontal(|ui| {
                    if let Some(glyph) = glyph {
                        ui.label(
                            RichText::new(glyph)
                                .font(Theme::fixed_icon(21.0))
                                .color(theme.accent_light),
                        );
                    }
                    ui.label(
                        RichText::new(title)
                            .font(Theme::fixed_bold(24.0))
                            .color(theme.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = theme::glyph_button(ui, theme, icon::X_LG, 26.0).clicked();
                    });
                });
                if let Some(subtitle) = subtitle {
                    ui.label(
                        RichText::new(subtitle)
                            .font(Theme::fixed_bold(15.0))
                            .color(theme.label),
                    );
                }
            });
        let y = ui.cursor().top();
        let rect = ui.max_rect();
        ui.painter().line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, theme.button_border),
        );
        close
    }

    fn diagnostics_dialog(&mut self, ctx: &egui::Context) {
        let theme = self.theme.clone();
        let screen = ctx.content_rect();
        let width = (screen.width() - 80.0).min(1080.0);
        let height = (screen.height() - 70.0).min(900.0);
        let mut close = false;
        let response = crate::motion::modal(ctx, egui::Id::unique("diagnostics-dialog"), &theme.motion, self.modal_frame(), Color32::from_black_alpha(150), |ui| {
                ui.set_width(width);
                ui.set_max_height(height);
                ui.spacing_mut().item_spacing.y = 0.0;
                close |= self.dialog_header(
                    ui,
                    Some(icon::CLIPBOARD2_PULSE_FILL),
                    "Diagnostics",
                    Some("Run safe, read-only checks and copy the combined results into a support report."),
                    width,
                );
                egui::Frame::new().inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    ui.set_width(width - 32.0);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    theme::frame_highlight(&theme).show(ui, |ui| {
                        ui.set_width(width - 56.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(icon::INFO_CIRCLE).font(Theme::fixed_icon(18.0)).color(theme.accent_light));
                            ui.label(
                                RichText::new(
                                    "Only one check runs at a time. Sensor timing and benchmark checks can temporarily add a small amount of CPU usage while they collect results.",
                                )
                                .font(Theme::fixed_bold(19.0))
                                .color(theme.text),
                            );
                        });
                    });
                    let entries = self.diagnostics_list.clone();
                    let gap = 10.0;
                    let column_width = (width - 32.0 - gap * 2.0) / 3.0;
                    for row in entries.chunks(3) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for entry in row {
                                let id = entry["id"].as_str().unwrap_or_default().to_owned();
                                let label = entry["label"].as_str().unwrap_or(&id).to_owned();
                                let description = entry["description"].as_str().unwrap_or("").to_owned();
                                let glyph = match entry["icon"].as_str().unwrap_or("") {
                                    "bi-speedometer2" => icon::SPEEDOMETER2,
                                    "bi-cpu" => icon::CPU,
                                    "bi-stopwatch" => icon::STOPWATCH,
                                    "bi-arrow-repeat" => icon::ARROW_REPEAT,
                                    "bi-activity" => icon::ACTIVITY,
                                    _ => icon::INFO_CIRCLE,
                                };
                                let (rect, response) = ui.allocate_exact_size(Vec2::new(column_width, 112.0), Sense::click());
                                let busy = self.diagnostics_busy > 0;
                                let fill = if response.hovered() && !busy { theme.button_hover } else { theme.panel_card };
                                ui.painter().rect(rect, 8.0, fill, Stroke::new(1.0, theme.button_border), StrokeKind::Inside);
                                let icon_rect = egui::Rect::from_min_size(rect.min + Vec2::new(14.0, 14.0), Vec2::splat(28.0));
                                ui.painter().rect_filled(icon_rect, 6.0, theme.accent.gamma_multiply(0.16));
                                ui.painter().text(icon_rect.center(), Align2::CENTER_CENTER, glyph, Theme::fixed_icon(15.0), theme.accent_light);
                                ui.painter().text(rect.min + Vec2::new(55.0, 23.0), Align2::LEFT_CENTER, &label, Theme::fixed_bold(17.0), theme.text);
                                let galley = ui.painter().layout(description, Theme::fixed_bold(14.0), theme.label, column_width - 70.0);
                                ui.painter().galley(rect.min + Vec2::new(55.0, 38.0), galley, theme.label);
                                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !busy {
                                    self.diagnostics_busy += 1;
                                    self.diagnostics_status = format!("Running {label}…");
                                    self.collector.submit(CollectorJob::RunDiagnostic(id));
                                }
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        let busy = self.diagnostics_busy > 0;
                        if busy {
                            ui.spinner();
                        } else {
                            ui.label(RichText::new(icon::CIRCLE_FILL).font(Theme::fixed_icon(7.0)).color(theme.text));
                        }
                        ui.allocate_ui(Vec2::new(150.0, 40.0), |ui| {
                            ui.label(RichText::new(&self.diagnostics_status).font(Theme::fixed_bold(15.0)).color(theme.text));
                        });
                        ui.add_enabled_ui(false, |ui| {
                            theme::wide_button(ui, &theme, "", "Cancel Running Check", false, ui.available_width());
                        });
                    });
                    let output_height = (height - 520.0).max(160.0);
                    egui::Frame::new()
                        .fill(if theme.dark { Color32::BLACK } else { theme.input })
                        .stroke(Stroke::new(1.0, theme.button_border))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(width - 58.0);
                            egui::ScrollArea::vertical().id_salt("diagnostics-output").max_height(output_height).min_scrolled_height(output_height).show(ui, |ui| {
                                ui.set_min_height(output_height);
                                let text = if self.diagnostics_output.is_empty() {
                                    "Diagnostic results will appear here. Run several checks to build one combined support report."
                                } else {
                                    &self.diagnostics_output
                                };
                                ui.add(egui::Label::new(RichText::new(text).font(egui::FontId::new(12.5, egui::FontFamily::Name("mono-regular".into()))).color(theme.text)).wrap());
                            });
                        });
                });
                let y = ui.cursor().top();
                let rect = ui.max_rect();
                ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, theme.button_border));
                egui::Frame::new().inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    ui.horizontal(|ui| {
                        let button_width = (width - 28.0 - 30.0) / 4.0;
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if theme::wide_button(ui, &theme, "", "Clear Results", false, button_width).clicked() {
                            self.diagnostics_output.clear();
                            self.diagnostics_status = "Ready to run a diagnostic.".into();
                        }
                        if theme::wide_button(ui, &theme, icon::FILE_EARMARK_ZIP_FILL, "Create Support Bundle", false, button_width).clicked() {
                            self.diagnostics_busy += 1;
                            self.diagnostics_status = "Creating support bundle…".into();
                            self.refresh_runtime_stats();
                            let payload = self.support_payload();
                            self.collector.submit(CollectorJob::SupportBundle { payload, output_directory: platform::user_folder("Downloads") });
                        }
                        if theme::wide_button(ui, &theme, "", "Copy Results", false, button_width).clicked() {
                            ui.ctx().copy_text(self.diagnostics_output.clone());
                            self.notify("Diagnostic results copied.");
                        }
                        if theme::wide_button(ui, &theme, "", "Close", false, button_width).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if close || response.should_close() {
            self.dialog = None;
        }
    }

    /// The Setup Guide, or (with `fan`) the Fan Control Guide in the same style.
    fn setup_guide(&mut self, ctx: &egui::Context, fan: bool) {
        let (title, intro, sections, dont_show_label) = if fan {
            ("Fan Control Guide", FAN_GUIDE_INTRO, FAN_GUIDE, "Don't show this again")
        } else {
            (
                "Setup Guide",
                &[
                    "**Quick start:** keep Built-in Sensors enabled, optionally enable Enhanced Hardware Sensors, then fine-tune with Sensor Selection and Overlay Settings.",
                    "**Recommended setup order:** launch SiR -> verify built-in groups -> optionally enable enhanced sensors -> tune overlay/web monitor -> save a backup export.",
                ][..],
                GUIDE,
                "Don't show this again on startup",
            )
        };
        let theme = self.theme.clone();
        let screen = ctx.content_rect();
        let width = (screen.width() - 80.0).clamp(320.0, 760.0);
        let height = (screen.height() - 60.0).clamp(240.0, 900.0);
        let mut close = false;
        let response = crate::motion::modal(ctx, egui::Id::unique(if fan { "fan-guide" } else { "setup-guide" }), &theme.motion, self.modal_frame(), Color32::from_black_alpha(150), |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                close |= self.dialog_header(ui, None, title, None, width);
                egui::ScrollArea::vertical().id_salt("guide-scroll").max_height(height - 140.0).auto_shrink([false, true]).show(ui, |ui| {
                    egui::Frame::new().inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                        ui.set_width(width - 40.0);
                        ui.spacing_mut().item_spacing.y = 12.0;
                        theme::frame_inset(&theme).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                            ui.set_width(width - 62.0);
                            let flag = if fan { &mut self.settings.show_fan_guide } else { &mut self.settings.show_setup_guide };
                            let mut dont_show = !*flag;
                            if theme::check_box(ui, &theme, &mut dont_show, dont_show_label).changed() {
                                *flag = !dont_show;
                                self.mark_dirty();
                            }
                        });
                        for text in intro {
                            theme::frame_highlight(&theme).show(ui, |ui| {
                                ui.set_width(width - 66.0);
                                ui.add(egui::Label::new(rich_job(text, Theme::fixed_bold(18.5), Theme::fixed_bold(18.5), theme.text, width - 66.0)).wrap());
                            });
                        }
                        for (index, (glyph, title, items)) in sections.iter().enumerate() {
                            let open_set = if fan { &mut self.fan_guide_open } else { &mut self.guide_open };
                            let open = open_set.contains(&index);
                            egui::Frame::new()
                                .fill(theme.panel_card.gamma_multiply(if theme.dark { 0.6 } else { 1.0 }))
                                .stroke(Stroke::new(1.0, theme.button_border))
                                .corner_radius(8)
                                .show(ui, |ui| {
                                    ui.set_width(width - 42.0);
                                    ui.spacing_mut().item_spacing.y = 6.0;
                                    let (rect, response) = ui.allocate_exact_size(Vec2::new(width - 42.0, 46.0), Sense::click());
                                    let painter = ui.painter();
                                    painter.text(Pos2::new(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, glyph, Theme::fixed_icon(17.0), theme.accent_light);
                                    painter.text(Pos2::new(rect.left() + 40.0, rect.center().y), Align2::LEFT_CENTER, title, Theme::fixed_bold(18.5), theme.text);
                                    painter.text(
                                        Pos2::new(rect.right() - 18.0, rect.center().y),
                                        Align2::CENTER_CENTER,
                                        if open { icon::CARET_UP_FILL } else { icon::CARET_DOWN_FILL },
                                        Theme::fixed_icon(11.0),
                                        theme.accent_light,
                                    );
                                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        if open {
                                            open_set.remove(&index);
                                        } else {
                                            open_set.insert(index);
                                        }
                                    }
                                    if open {
                                        egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 14, top: 0, bottom: 12 }).show(ui, |ui| {
                                            for item in *items {
                                                ui.horizontal_top(|ui| {
                                                    ui.label(RichText::new("•").font(Theme::fixed_bold(15.0)).color(theme.accent_light));
                                                    ui.add(egui::Label::new(rich_job(item, Theme::fixed_semibold(15.0), Theme::fixed_bold(15.0), theme.text, width - 100.0)).wrap());
                                                });
                                            }
                                        });
                                    }
                                });
                        }
                    });
                });
                let y = ui.cursor().top();
                let rect = ui.max_rect();
                ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, theme.button_border));
                egui::Frame::new().inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    if theme::wide_button(ui, &theme, "", "Got it", false, width - 28.0).clicked() {
                        close = true;
                    }
                });
            });
        if close || response.should_close() {
            self.dialog = None;
        }
    }

    fn rename_dialog(&mut self, ctx: &egui::Context) {
        let Some((id, mut buffer)) = self.rename.take() else {
            return;
        };
        let theme = self.theme.clone();
        let mut keep = true;
        let mut save = false;
        let mut reset = false;
        let original = self
            .snapshot
            .sensor(&id)
            .map(|sensor| sensor.name.clone())
            .unwrap_or_default();
        let response = crate::motion::modal(ctx, egui::Id::unique("rename-sensor"), &theme.motion, self.modal_frame().inner_margin(egui::Margin::same(16)), Color32::from_black_alpha(100), |ui| {
                ui.set_width(380.0);
                ui.label(
                    RichText::new("Rename sensor")
                        .font(Theme::fixed_bold(20.0))
                        .color(theme.text),
                );
                theme::hint(ui, &theme, &format!("Original name: {original}"));
                let edit = theme::text_field(ui, &theme, &mut buffer, &original, 360.0);
                edit.request_focus();
                if edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                ui.horizontal(|ui| {
                    save |= theme::small_button(ui, &theme, icon::CHECK_LG, "Save", true).clicked();
                    reset = theme::small_button(
                        ui,
                        &theme,
                        icon::ARROW_COUNTERCLOCKWISE,
                        "Restore original",
                        false,
                    )
                    .clicked();
                    if theme::small_button(ui, &theme, "", "Cancel", false).clicked() {
                        keep = false;
                    }
                });
            });
        if response.should_close() {
            keep = false;
        }
        if save {
            let name = buffer.trim().to_owned();
            if name.is_empty() || name == original {
                self.settings.layout.custom_names.remove(&id);
            } else {
                self.settings.layout.custom_names.insert(id.clone(), name);
            }
            self.mark_dirty();
            keep = false;
        }
        if reset {
            self.settings.layout.custom_names.remove(&id);
            self.mark_dirty();
            keep = false;
        }
        if keep {
            self.rename = Some((id, buffer));
        }
    }
}

/// Minimal `**bold**` markup to a wrapped layout job.
fn rich_job(
    text: &str,
    regular: egui::FontId,
    bold: egui::FontId,
    color: Color32,
    width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    for (index, part) in text.split("**").enumerate() {
        if part.is_empty() {
            continue;
        }
        let font = if index % 2 == 1 {
            bold.clone()
        } else {
            regular.clone()
        };
        job.append(
            part,
            0.0,
            egui::TextFormat {
                font_id: font,
                color,
                ..Default::default()
            },
        );
    }
    job
}
