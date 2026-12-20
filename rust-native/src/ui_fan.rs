//! Fan Control view: guarded controls, per-fan cards and Curve Studio.

use eframe::egui::{
    self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use serde_json::Value;

use crate::{
    NativeMonitorApp,
    config::{FanAssignment, FanChannel, FanCurve, FanCurvePoint},
    group_label,
    theme::{self, Theme, icon},
};

struct FanInfo {
    id: String,
    name: String,
    hardware: String,
    writable: bool,
    software: bool,
    status: String,
    rpm: Option<f64>,
    reported: Option<f64>,
    requested: Option<f64>,
    source_temperature: Option<f64>,
}

impl FanInfo {
    fn from_value(value: &Value) -> Option<Self> {
        let id = value.get("id")?.as_str()?.to_owned();
        let protected = value
            .get("protectedDevice")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let available = value
            .get("available")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Some(Self {
            name: value
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Fan")
                .to_owned(),
            hardware: value
                .get("hardwareName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            writable: available && !protected,
            software: value
                .get("controlMode")
                .and_then(Value::as_str)
                .is_some_and(|mode| mode.eq_ignore_ascii_case("software")),
            status: value
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            rpm: value.get("relatedFanRpm").and_then(Value::as_f64),
            reported: value.get("currentValue").and_then(Value::as_f64),
            requested: value.get("requestedPercent").and_then(Value::as_f64),
            source_temperature: value.get("sourceTemperature").and_then(Value::as_f64),
            id,
        })
    }
}

impl NativeMonitorApp {
    pub(crate) fn fan_control(&mut self, ui: &mut Ui) {
        let theme = self.theme.clone();
        let mut fans = self
            .snapshot
            .fan_controls
            .iter()
            .filter_map(FanInfo::from_value)
            .collect::<Vec<_>>();
        // Names given to fans in the Electron app (carried over by importing its backup).
        for fan in &mut fans {
            if let Some(name) = self
                .settings
                .fan_control
                .channels
                .get(&fan.id)
                .map(|channel| channel.display_name.trim())
                .filter(|name| !name.is_empty())
            {
                fan.name = name.to_owned();
            }
        }
        let mut changed = false;
        egui::ScrollArea::vertical().id_salt("fan-scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(14.0);
            let width = ui.available_width() - 10.0;
            changed |= self.fan_header(ui, &theme, width);
            let writable = fans.iter().filter(|fan| fan.writable).count();
            let software = fans.iter().filter(|fan| fan.software).count();
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("{writable} writable controls detected · {software} using software control."))
                    .font(Theme::fixed_bold(14.0))
                    .color(theme.text),
            );
            ui.add_space(6.0);
            changed |= self.fan_controls_card(ui, &theme, &fans, width);
            ui.add_space(14.0);
            changed |= self.saved_curves_card(ui, &theme, width);
            ui.add_space(14.0);
            changed |= self.curve_studio(ui, &theme, &fans, width);
            ui.add_space(10.0);
            ui.horizontal_top(|ui| {
                ui.set_max_width(width);
                ui.label(RichText::new(icon::SHIELD_CHECK).font(Theme::fixed_icon(13.0)).color(theme.accent_light));
                ui.add(egui::Label::new(
                    RichText::new(
                        "Safety: 20% absolute minimum, configurable safe floor, gradual ramping, optional low-RPM recovery pulse, \
                         100% on missing temperature or emergency temperature, heartbeat fallback, and BIOS restoration on normal \
                         shutdown. Pump, AIO, and PSU controls remain protected.",
                    )
                    .font(Theme::fixed_semibold(12.5))
                    .color(theme.muted),
                ).wrap());
            });
            ui.add_space(16.0);
        });
        if changed {
            self.settings.fan_control.global.normalize();
            for channel in self.settings.fan_control.channels.values_mut() {
                channel.curve.normalize();
            }
            self.sync_collector();
            self.mark_dirty();
        }
    }

    fn fan_header(&mut self, ui: &mut Ui, theme: &Theme, width: f32) -> bool {
        let mut changed = false;
        card_frame(theme).show(ui, |ui| {
            ui.set_width(width - 34.0);
            let (full, _) = ui.allocate_exact_size(Vec2::new(width - 34.0, 146.0), Sense::hover());
            let right_rect = Rect::from_min_size(Pos2::new(full.right() - 330.0, full.top()), Vec2::new(330.0, 146.0));
            ui.new_child(egui::UiBuilder::new().max_rect(right_rect)).scope(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if !self.settings.enhanced_sensors {
                        if theme::wide_button(ui, theme, icon::HDD_STACK_FILL, "Enable Enhanced Sensors", true, 330.0).clicked() {
                            self.dialog = Some(crate::Dialog::EnhancedConfirm);
                            changed = true;
                        }
                    } else {
                        changed |= theme::toggle_row(ui, theme, "Enable guarded fan control", &mut self.settings.fan_control.enabled);
                    }
                    changed |= theme::toggle_row(ui, theme, "Low-RPM 100% recovery pulse", &mut self.settings.fan_control.low_rpm_safety);
                    if theme::wide_button(ui, theme, icon::ARROW_COUNTERCLOCKWISE, "Return All Fans to BIOS", false, 330.0).clicked() {
                        for channel in self.settings.fan_control.channels.values_mut() {
                            channel.assignment = FanAssignment::Bios;
                        }
                        changed = true;
                        self.notify("All fans returned to BIOS / automatic control.");
                    }
                });
            });
            let left_rect = Rect::from_min_max(full.min, Pos2::new(right_rect.left() - 20.0, full.bottom()));
            ui.new_child(egui::UiBuilder::new().max_rect(left_rect)).scope(|ui| {
                ui.vertical(|ui| {
                    ui.add_space(42.0);
                    ui.horizontal(|ui| {
                        theme::icon_box(ui, theme, icon::FAN, 40.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                ui.label(theme::spaced("HARDWARE CONTROL", 1.2, Theme::fixed_bold(12.0), theme.accent_light));
                                theme::chip(ui, theme, "EXPERIMENTAL", 9.0);
                            });
                            ui.label(RichText::new("Fan Control").font(Theme::fixed_bold(24.0)).color(theme.text));
                            ui.label(
                                RichText::new("Configure supported fan channels without leaving the live dashboard collector.")
                                    .font(Theme::fixed_semibold(13.0))
                                    .color(theme.text),
                            );
                        });
                    });
                });
            });
        });
        changed
    }

    fn fan_controls_card(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        fans: &[FanInfo],
        width: f32,
    ) -> bool {
        let mut changed = false;
        let hidden_count = fans
            .iter()
            .filter(|fan| {
                self.settings
                    .fan_control
                    .channels
                    .get(&fan.id)
                    .is_some_and(|channel| channel.hidden)
            })
            .count();
        card_frame(theme).show(ui, |ui| {
            ui.set_width(width - 34.0);
            ui.horizontal(|ui| {
                theme::icon_box(ui, theme, icon::SLIDERS, 34.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new("Controls").font(Theme::fixed_bold(18.0)).color(theme.text));
                    ui.label(
                        RichText::new("Assign firmware, manual, or temperature-curve control per channel.")
                            .font(Theme::fixed_semibold(12.5))
                            .color(theme.text),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Collapses the fan cards, like Curve Studio's toggle.
                    let chevron = if self.controls_collapsed { icon::CHEVRON_DOWN } else { icon::CHEVRON_UP };
                    if theme::glyph_button(ui, theme, chevron, 32.0)
                        .on_hover_text(if self.controls_collapsed { "Expand Controls" } else { "Minimize Controls" })
                        .clicked()
                    {
                        self.controls_collapsed = !self.controls_collapsed;
                    }
                    theme::chip(ui, theme, &format!("{}/{}", fans.len() - hidden_count, fans.len()), 12.0);
                    if hidden_count > 0 {
                        let label = if self.show_hidden_fans { "Hide hidden".to_owned() } else { format!("Show {hidden_count} hidden") };
                        if theme::small_button(ui, theme, icon::EYE_FILL, &label, false).clicked() {
                            self.show_hidden_fans = !self.show_hidden_fans;
                        }
                    }
                });
            });
            if self.controls_collapsed {
                return;
            }
            ui.add_space(10.0);
            if fans.is_empty() {
                theme::hint(
                    ui,
                    theme,
                    if self.settings.enhanced_sensors {
                        "No fan controls were reported yet. Run SiR as administrator and make sure the PawnIO hardware access driver is installed (Settings → Monitoring → Sensor Sources)."
                    } else {
                        "Enable Enhanced Hardware Sensors to detect motherboard and GPU fan controls."
                    },
                );
                return;
            }
            let shown = fans
                .iter()
                .filter(|fan| self.show_hidden_fans || !self.settings.fan_control.channels.get(&fan.id).is_some_and(|channel| channel.hidden))
                .collect::<Vec<_>>();
            let gap = 12.0;
            let available = ui.available_width();
            let columns = (((available + gap) / (290.0 + gap)).floor() as usize).clamp(1, 8);
            let card_width = (available - gap * (columns - 1) as f32) / columns as f32;
            for row in shown.chunks(columns) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for fan in row {
                        ui.allocate_ui_with_layout(Vec2::new(card_width, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            changed |= self.fan_card(ui, theme, fan, card_width);
                        });
                    }
                });
                ui.add_space(gap);
            }
        });
        changed
    }

    fn fan_card(&mut self, ui: &mut Ui, theme: &Theme, fan: &FanInfo, width: f32) -> bool {
        let mut changed = false;
        let mut edit_curve = None;
        egui::Frame::new()
            .fill(if theme.dark {
                Color32::from_rgb(0x12, 0x12, 0x12)
            } else {
                theme.panel_row
            })
            .stroke(Stroke::new(1.0, theme.button_border))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                let inner = width - 22.0;
                ui.set_width(inner);
                ui.spacing_mut().item_spacing.y = 6.0;
                let channel = self
                    .settings
                    .fan_control
                    .channels
                    .entry(fan.id.clone())
                    .or_default();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(icon::FAN)
                            .font(Theme::fixed_icon(15.0))
                            .color(theme.accent_light),
                    );
                    ui.label(
                        RichText::new(&fan.name)
                            .font(Theme::fixed_bold(15.0))
                            .color(theme.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if theme::glyph_button(
                            ui,
                            theme,
                            if channel.collapsed {
                                icon::CHEVRON_DOWN
                            } else {
                                icon::CHEVRON_UP
                            },
                            24.0,
                        )
                        .clicked()
                        {
                            channel.collapsed = !channel.collapsed;
                            changed = true;
                        }
                        if fan.writable {
                            theme::chip(ui, theme, channel.assignment.pill(), 10.5);
                        } else {
                            theme::chip(ui, theme, "Protected", 10.5);
                        }
                        if fan.writable
                            && theme::glyph_button(ui, theme, icon::ARROW_COUNTERCLOCKWISE, 24.0)
                                .on_hover_text("Reset this fan to BIOS / automatic")
                                .clicked()
                        {
                            *channel = FanChannel {
                                hidden: channel.hidden,
                                ..FanChannel::default()
                            };
                            changed = true;
                        }
                    });
                });
                ui.label(
                    RichText::new(&fan.hardware)
                        .font(Theme::fixed_semibold(12.0))
                        .color(theme.muted),
                );
                if channel.collapsed {
                    return;
                }
                let command = fan.requested.or(fan.reported);
                ui.horizontal(|ui| {
                    let tile_width = (inner - 8.0) / 2.0;
                    for (value, caption) in [
                        (
                            command
                                .map(|value| format!("{value:.0}%"))
                                .unwrap_or_else(|| "--".into()),
                            "COMMAND",
                        ),
                        (
                            fan.rpm
                                .map(|value| format!("{value:.0}"))
                                .unwrap_or_else(|| "--".into()),
                            "RPM",
                        ),
                    ] {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(tile_width, 56.0), Sense::hover());
                        ui.painter().rect(
                            rect,
                            6.0,
                            theme.input,
                            Stroke::new(1.0, theme.button_border),
                            StrokeKind::Inside,
                        );
                        ui.painter().text(
                            rect.left_top() + Vec2::new(10.0, 22.0),
                            Align2::LEFT_CENTER,
                            value,
                            Theme::fixed_bold(21.0),
                            theme.accent_light,
                        );
                        let caption = ui.painter().layout_job(theme::spaced(
                            caption,
                            1.0,
                            Theme::fixed_bold(9.5),
                            theme.muted,
                        ));
                        ui.painter().galley(
                            rect.left_top() + Vec2::new(10.0, 38.0),
                            caption,
                            theme.muted,
                        );
                    }
                });
                let (bar, _) = ui.allocate_exact_size(Vec2::new(inner, 4.0), Sense::hover());
                ui.painter().rect_filled(bar, 2.0, theme.button_border);
                let fraction = (command.unwrap_or(0.0) / 100.0).clamp(0.0, 1.0) as f32;
                ui.painter().rect_filled(
                    Rect::from_min_size(bar.min, Vec2::new(bar.width() * fraction, bar.height())),
                    2.0,
                    theme.accent_light,
                );

                theme::frame_inset(theme).show(ui, |ui| {
                    ui.set_width(inner - 20.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let title = if fan.status.is_empty() {
                        channel.assignment.label().to_owned()
                    } else {
                        fan.status.clone()
                    };
                    ui.label(
                        RichText::new(title)
                            .font(Theme::fixed_bold(12.5))
                            .color(theme.text),
                    );
                    let mut details = Vec::new();
                    if let Some(requested) = fan.requested {
                        details.push(format!("Requested {requested:.0}%"));
                    }
                    if let Some(reported) = fan.reported {
                        details.push(format!("Reported {reported:.0}%"));
                    }
                    if let Some(rpm) = fan.rpm {
                        details.push(format!("{rpm:.0} RPM"));
                    }
                    if let Some(temperature) = fan.source_temperature {
                        details.push(format!("{temperature:.1} °C source"));
                    }
                    if !details.is_empty() {
                        ui.label(
                            RichText::new(details.join(" · "))
                                .font(Theme::fixed_semibold(11.5))
                                .color(theme.muted),
                        );
                    }
                });
                if !fan.writable {
                    theme::hint(
                        ui,
                        theme,
                        "Pumps, AIOs and PSU fans stay on hardware automatic control.",
                    );
                    return;
                }
                theme::field_label(ui, theme, "Control assignment");
                let options = FanAssignment::ALL
                    .map(|assignment| (format!("{assignment:?}"), assignment.label().to_owned()));
                let mut current = format!("{:?}", channel.assignment);
                if theme::select(
                    ui,
                    ("fan-assignment", &fan.id),
                    inner,
                    &options,
                    &mut current,
                ) {
                    channel.assignment = FanAssignment::ALL
                        .into_iter()
                        .find(|assignment| format!("{assignment:?}") == current)
                        .unwrap_or_default();
                    changed = true;
                }
                if channel.assignment == FanAssignment::Manual {
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut channel.manual_percent, 20.0..=100.0)
                                .suffix(" %")
                                .text("Speed"),
                        )
                        .changed();
                }
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Output offset")
                            .font(Theme::fixed_bold(12.5))
                            .color(theme.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(
                                format!("{:+.0}%", channel.offset_percent).replace("+0%", "0%"),
                            )
                            .font(Theme::fixed_bold(12.5))
                            .color(theme.accent_light),
                        );
                    });
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if theme::glyph_button(ui, theme, icon::DASH, 30.0).clicked() {
                        channel.offset_percent = (channel.offset_percent - 1.0).max(-50.0);
                        changed = true;
                    }
                    let field_width = inner - 2.0 * 30.0 - 12.0;
                    changed |= crate::kit::number_input_styled(
                        ui,
                        theme,
                        egui::Id::unique(("fan-offset", &fan.id)),
                        &mut channel.offset_percent,
                        -50.0..=50.0,
                        0,
                        "0",
                        field_width,
                        crate::kit::FieldStyle::Centered,
                    );
                    if theme::glyph_button(ui, theme, icon::PLUS, 30.0).clicked() {
                        channel.offset_percent = (channel.offset_percent + 1.0).min(50.0);
                        changed = true;
                    }
                });
                ui.label(
                    RichText::new("Added to this fan after its manual or curve value.")
                        .font(Theme::fixed_semibold(10.5))
                        .color(theme.muted),
                );
                let global = channel.assignment == FanAssignment::Global;
                let label = if global {
                    "Edit global curve"
                } else {
                    "Configure temperature curve"
                };
                if theme::wide_button(
                    ui,
                    theme,
                    icon::BEZIER2,
                    &format!("{label}  →"),
                    true,
                    inner,
                )
                .clicked()
                {
                    edit_curve = Some(if global {
                        String::new()
                    } else {
                        fan.id.clone()
                    });
                    if !global && channel.assignment != FanAssignment::Custom {
                        channel.assignment = FanAssignment::Custom;
                        changed = true;
                    }
                }
                let hide_label = if channel.hidden {
                    "Show this fan card"
                } else {
                    "Hide this fan card"
                };
                if theme::wide_button(ui, theme, icon::EYE_SLASH, hide_label, false, inner)
                    .clicked()
                {
                    channel.hidden = !channel.hidden;
                    changed = true;
                }
            });
        if let Some(target) = edit_curve {
            self.curve_target = target;
        }
        changed
    }

    /// "Saved Curves": named copies of the global curve that can be applied in one click.
    fn saved_curves_card(&mut self, ui: &mut Ui, theme: &Theme, width: f32) -> bool {
        let mut changed = false;
        let mut action = None;
        let presets = self.settings.fan_control.curve_presets.clone();
        let active = self
            .settings
            .fan_control
            .active_curve_preset()
            .map(str::to_owned);
        card_frame(theme).show(ui, |ui| {
            ui.set_width(width - 34.0);
            ui.horizontal(|ui| {
                theme::icon_box(ui, theme, icon::BOOKMARKS_FILL, 34.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new("Saved Curves").font(Theme::fixed_bold(18.0)).color(theme.text));
                    ui.label(
                        RichText::new("Save the global curve under a name, then switch every Global Curve fan to it in one click.")
                            .font(Theme::fixed_semibold(12.5))
                            .color(theme.text),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let chevron = if self.saved_curves_collapsed { icon::CHEVRON_DOWN } else { icon::CHEVRON_UP };
                    if theme::glyph_button(ui, theme, chevron, 32.0)
                        .on_hover_text(if self.saved_curves_collapsed { "Expand Saved Curves" } else { "Minimize Saved Curves" })
                        .clicked()
                    {
                        self.saved_curves_collapsed = !self.saved_curves_collapsed;
                    }
                    theme::chip(ui, theme, &format!("{} saved", presets.len()), 12.0);
                    if !presets.is_empty() {
                        let status = match &active {
                            Some(name) => format!("Active: {name}"),
                            None => "Current curve not saved".to_owned(),
                        };
                        theme::chip(ui, theme, &status, 12.0);
                    }
                });
            });
            if self.saved_curves_collapsed {
                return;
            }
            ui.add_space(10.0);

            // Name box + save button.
            let button_width = 230.0;
            let row_width = ui.available_width();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let field = crate::kit::text_input(
                    ui,
                    theme,
                    &mut self.curve_preset_name,
                    "Curve name (e.g. Quiet, Gaming, Full Load)",
                    (row_width - button_width - 10.0).max(160.0),
                );
                let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                let clicked = theme::wide_button(ui, theme, icon::PLUS, "Save current curve", true, button_width)
                    .on_hover_text("Saves the global curve: points, temperature sources, safe minimum, hysteresis and emergency temperature.")
                    .clicked();
                if clicked || enter {
                    action = Some(PresetAction::Save(self.curve_preset_name.clone()));
                }
            });
            ui.add_space(10.0);

            if presets.is_empty() {
                theme::hint(
                    ui,
                    theme,
                    "No saved curves yet. Shape the global curve in Curve Studio below, type a name and press Save current curve.",
                );
                return;
            }
            let gap = 12.0;
            let available = ui.available_width();
            let columns = (((available + gap) / (260.0 + gap)).floor() as usize).clamp(1, 8);
            let tile_width = (available - gap * (columns - 1) as f32) / columns as f32;
            for row in presets.chunks(columns) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for preset in row {
                        let is_active = active.as_deref() == Some(preset.name.as_str());
                        ui.allocate_ui_with_layout(Vec2::new(tile_width, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            if let Some(chosen) = self.curve_preset_tile(ui, theme, preset, is_active, tile_width) {
                                action = Some(chosen);
                            }
                        });
                    }
                });
                ui.add_space(gap);
            }
            theme::hint(
                ui,
                theme,
                "Applying a saved curve replaces the global curve straight away, the same as editing it by hand. Fans on Custom, Manual or BIOS control are not changed.",
            );
        });

        match action {
            Some(PresetAction::Save(name)) => {
                if name.trim().is_empty() {
                    self.notify_error("Type a name for the curve first.");
                } else if let Some(index) = self.settings.fan_control.curve_preset_index(&name) {
                    let existing = self.settings.fan_control.curve_presets[index].name.clone();
                    self.curve_preset_confirm = Some(crate::CurvePresetConfirm::Overwrite(existing));
                    self.dialog = Some(crate::Dialog::CurvePresetConfirm);
                } else {
                    match self.settings.fan_control.save_curve_preset(&name) {
                        Ok((saved, _)) => {
                            self.curve_preset_name.clear();
                            changed = true;
                            self.notify(format!("Global curve saved as {saved}."));
                        }
                        Err(error) => self.notify_error(error),
                    }
                }
            }
            Some(PresetAction::Apply(name)) => {
                if self.settings.fan_control.apply_curve_preset(&name) {
                    // Show the global curve in Curve Studio so the change is visible.
                    self.curve_target.clear();
                    changed = true;
                    let assigned = self
                        .settings
                        .fan_control
                        .channels
                        .values()
                        .filter(|channel| channel.assignment == FanAssignment::Global)
                        .count();
                    let note = if !self.settings.fan_control.enabled {
                        " Guarded fan control is off, so fans stay on BIOS until it is enabled.".to_owned()
                    } else if assigned == 0 {
                        " No fan is assigned to Global Curve yet.".to_owned()
                    } else {
                        format!(" Now driving {assigned} fan{}.", if assigned == 1 { "" } else { "s" })
                    };
                    self.notify(format!("Saved curve {name} applied to the global curve.{note}"));
                }
            }
            Some(PresetAction::Update(name)) => {
                self.curve_preset_confirm = Some(crate::CurvePresetConfirm::Overwrite(name));
                self.dialog = Some(crate::Dialog::CurvePresetConfirm);
            }
            Some(PresetAction::Delete(name)) => {
                self.curve_preset_confirm = Some(crate::CurvePresetConfirm::Delete(name));
                self.dialog = Some(crate::Dialog::CurvePresetConfirm);
            }
            Some(PresetAction::StartRename(name)) => {
                ui.data_mut(|data| data.insert_temp(egui::Id::unique("curve-preset-rename-focus"), true));
                self.curve_preset_rename = Some((name.clone(), name));
            }
            Some(PresetAction::CancelRename) => self.curve_preset_rename = None,
            Some(PresetAction::Rename(from, to)) => {
                match self.settings.fan_control.rename_curve_preset(&from, &to) {
                    Ok(renamed) => {
                        self.curve_preset_rename = None;
                        if renamed != from {
                            changed = true;
                            self.notify(format!("Saved curve {from} renamed to {renamed}."));
                        }
                    }
                    Err(error) => self.notify_error(error),
                }
            }
            None => {}
        }
        changed
    }

    fn curve_preset_tile(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        preset: &crate::config::FanCurvePreset,
        active: bool,
        width: f32,
    ) -> Option<PresetAction> {
        let mut action = None;
        egui::Frame::new()
            .fill(if theme.dark { Color32::from_rgb(0x12, 0x12, 0x12) } else { theme.panel_row })
            .stroke(if active {
                Stroke::new(1.5, theme.accent.gamma_multiply(0.85))
            } else {
                Stroke::new(1.0, theme.button_border)
            })
            .corner_radius(8)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                let inner = width - 22.0;
                ui.set_width(inner);
                ui.spacing_mut().item_spacing.y = 6.0;
                let renaming = self
                    .curve_preset_rename
                    .as_ref()
                    .is_some_and(|(name, _)| *name == preset.name);
                if renaming {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let mut buffer = self.curve_preset_rename.as_ref().map(|(_, buffer)| buffer.clone()).unwrap_or_default();
                        let field = crate::kit::text_input(ui, theme, &mut buffer, "New name", inner - 2.0 * 30.0 - 10.0);
                        // Focus the box once, when Rename was pressed.
                        let focus_key = egui::Id::unique("curve-preset-rename-focus");
                        if ui.data_mut(|data| data.remove_temp::<bool>(focus_key)).unwrap_or(false) {
                            field.request_focus();
                        }
                        let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
                        if let Some((_, stored)) = self.curve_preset_rename.as_mut() {
                            *stored = buffer.clone();
                        }
                        let save = theme::glyph_button(ui, theme, icon::CHECK_LG, 30.0).on_hover_text("Save name").clicked();
                        let cancel = theme::glyph_button(ui, theme, icon::X_LG, 30.0).on_hover_text("Cancel").clicked();
                        if save || enter {
                            action = Some(PresetAction::Rename(preset.name.clone(), buffer));
                        } else if cancel || escape {
                            action = Some(PresetAction::CancelRename);
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icon::BEZIER2).font(Theme::fixed_icon(15.0)).color(theme.accent_light));
                        ui.add(
                            egui::Label::new(RichText::new(&preset.name).font(Theme::fixed_bold(15.0)).color(theme.text))
                                .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if active {
                                theme::chip(ui, theme, "Active", 10.5);
                            }
                        });
                    });
                }
                curve_preview(ui, theme, &preset.curve, inner, active);
                let curve = &preset.curve;
                let source = |id: &str| {
                    // Live sensor, else the cached catalog (sensors not read right now).
                    self.snapshot
                        .sensor(id)
                        .or_else(|| self.sensor_catalog.iter().find(|sensor| sensor.id == id))
                        .map(|sensor| self.display_name(sensor).to_owned())
                        .unwrap_or_else(|| if id.is_empty() { "No temperature source".to_owned() } else { id.to_owned() })
                };
                let mut sources = source(&curve.primary_sensor_id);
                if curve.average {
                    sources = format!("Average of {sources} + {}", source(&curve.secondary_sensor_id));
                }
                ui.add(
                    egui::Label::new(RichText::new(sources).font(Theme::fixed_semibold(11.5)).color(theme.text)).truncate(),
                );
                ui.label(
                    RichText::new(format!(
                        "{} points · min {:.0}% · hysteresis {:.1}\u{a0}°C · emergency\u{a0}{:.0}\u{a0}°C",
                        curve.points.len(),
                        curve.minimum_percent,
                        curve.hysteresis,
                        curve.emergency_temperature
                    ))
                    .font(Theme::fixed_semibold(11.0))
                    .color(theme.muted),
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let glyphs = 3.0 * 30.0 + 3.0 * 6.0;
                    let label = if active { "Applied" } else { "Apply" };
                    if theme::wide_button(ui, theme, icon::CHECK2_CIRCLE, label, true, (inner - glyphs).max(80.0))
                        .on_hover_text("Replace the global curve with this saved curve")
                        .clicked()
                    {
                        action = Some(PresetAction::Apply(preset.name.clone()));
                    }
                    if theme::glyph_button(ui, theme, icon::ARROW_REPEAT, 30.0)
                        .on_hover_text("Update: overwrite this saved curve with the current global curve")
                        .clicked()
                    {
                        action = Some(PresetAction::Update(preset.name.clone()));
                    }
                    if theme::glyph_button(ui, theme, icon::PENCIL, 30.0).on_hover_text("Rename").clicked() {
                        action = Some(PresetAction::StartRename(preset.name.clone()));
                    }
                    if theme::glyph_button(ui, theme, icon::TRASH3, 30.0).on_hover_text("Delete").clicked() {
                        action = Some(PresetAction::Delete(preset.name.clone()));
                    }
                });
            });
        action
    }

    fn temperature_options(&self) -> Vec<(String, String)> {
        let unit = &self.settings.layout.temperature_unit;
        self.snapshot
            .sensors
            .iter()
            .filter(|sensor| sensor.is_temperature() && sensor.numeric().is_some())
            .map(|sensor| {
                (
                    sensor.id.clone(),
                    format!(
                        "{} · {} ({})",
                        group_label(&sensor.group),
                        self.display_name(sensor),
                        sensor.display_value(unit)
                    ),
                )
            })
            .collect()
    }

    fn curve_studio(&mut self, ui: &mut Ui, theme: &Theme, fans: &[FanInfo], width: f32) -> bool {
        let mut changed = false;
        let writable = fans.iter().filter(|fan| fan.writable).collect::<Vec<_>>();
        if !self.curve_target.is_empty() && !writable.iter().any(|fan| fan.id == self.curve_target)
        {
            self.curve_target.clear();
        }
        let temperatures = self.temperature_options();
        card_frame(theme).show(ui, |ui| {
            ui.set_width(width - 34.0);
            ui.horizontal(|ui| {
                theme::icon_box(ui, theme, icon::BEZIER2, 34.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new("Curve Studio").font(Theme::fixed_bold(18.0)).color(theme.text));
                    ui.label(
                        RichText::new("Build the global response or an independent curve for one fan.")
                            .font(Theme::fixed_semibold(12.5))
                            .color(theme.text),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // `.fan-panel-toggle`: collapses the studio body.
                    let chevron = if self.curve_collapsed { icon::CHEVRON_DOWN } else { icon::CHEVRON_UP };
                    if theme::glyph_button(ui, theme, chevron, 32.0).clicked() {
                        self.curve_collapsed = !self.curve_collapsed;
                    }
                    let mut options = vec![(String::new(), "Global Curve · all assigned fans".to_owned())];
                    options.extend(writable.iter().map(|fan| (fan.id.clone(), format!("Custom curve · {}", fan.name))));
                    theme::select(ui, "curve-target", 260.0, &options, &mut self.curve_target);
                    ui.label(RichText::new("Edit\ncurve").font(Theme::fixed_semibold(11.5)).color(theme.muted));
                });
            });
            if self.curve_collapsed {
                return;
            }
            ui.add_space(10.0);

            let target = self.curve_target.clone();
            let target_name = writable.iter().find(|fan| fan.id == target).map(|fan| fan.name.clone());
            let live_temperature = {
                let curve = self.curve_ref(&target);
                let primary = self.snapshot.sensor(&curve.primary_sensor_id).and_then(|sensor| sensor.numeric());
                let secondary = self.snapshot.sensor(&curve.secondary_sensor_id).and_then(|sensor| sensor.numeric());
                match (primary, secondary, curve.average) {
                    (Some(a), Some(b), true) => Some((a + b) / 2.0),
                    (Some(a), _, _) => Some(a),
                    _ => None,
                }
            };
            let available = ui.available_width();
            let left_width = (available * 0.62).floor();
            let right_width = available - left_width - 12.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.allocate_ui_with_layout(Vec2::new(left_width, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::Frame::new()
                        .fill(if theme.dark { Color32::from_rgb(0x0b, 0x0b, 0x0b) } else { theme.panel_row })
                        .stroke(Stroke::new(1.0, theme.accent.gamma_multiply(0.45)))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(left_width - 26.0);
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    let title = target_name.as_ref().map(|name| format!("{name} custom curve")).unwrap_or_else(|| "Global cooling curve".into());
                                    ui.label(RichText::new(title).font(Theme::fixed_bold(15.0)).color(theme.text));
                                    ui.label(
                                        RichText::new(if target_name.is_some() {
                                            "Independent response for this fan only. Drag a point or use the precise fields."
                                        } else {
                                            "Reusable response shared by every fan assigned to Global Curve. Drag a point or use the precise fields."
                                        })
                                        .font(Theme::fixed_semibold(11.5))
                                        .color(theme.muted),
                                    );
                                });
                                if let Some(temperature) = live_temperature {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                        let percent = self.curve_ref(&target).evaluate(temperature);
                                        theme::frame_inset(theme).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                                            ui.spacing_mut().item_spacing.y = 0.0;
                                            ui.vertical(|ui| {
                                                ui.label(RichText::new("Live curve point").font(Theme::fixed_semibold(11.0)).color(theme.text));
                                                ui.label(RichText::new(format!("{temperature:.1} °C → {percent:.0}%")).font(Theme::fixed_bold(13.0)).color(theme.text));
                                            });
                                        });
                                    });
                                }
                            });
                            ui.add_space(8.0);
                            changed |= self.curve_graph(ui, theme, &target, live_temperature);
                        });
                });
                ui.allocate_ui_with_layout(Vec2::new(right_width, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::Frame::new()
                        .fill(if theme.dark { Color32::from_rgb(0x0e, 0x0e, 0x0e) } else { theme.panel_row })
                        .stroke(Stroke::new(1.0, theme.button_border))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(right_width - 22.0);
                            changed |= self.curve_fields(ui, theme, &target, &temperatures, &writable);
                        });
                });
            });
        });
        changed
    }

    fn curve_ref(&self, target: &str) -> &FanCurve {
        if target.is_empty() {
            &self.settings.fan_control.global
        } else {
            self.settings
                .fan_control
                .channels
                .get(target)
                .map(|channel| &channel.curve)
                .unwrap_or(&self.settings.fan_control.global)
        }
    }

    fn curve_mut(&mut self, target: &str) -> &mut FanCurve {
        if target.is_empty() {
            &mut self.settings.fan_control.global
        } else {
            &mut self
                .settings
                .fan_control
                .channels
                .entry(target.to_owned())
                .or_default()
                .curve
        }
    }

    fn curve_graph(&mut self, ui: &mut Ui, theme: &Theme, target: &str, live: Option<f64>) -> bool {
        let mut changed = false;
        let size = Vec2::new(ui.available_width(), 380.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let plot = Rect::from_min_max(
            rect.min + Vec2::new(58.0, 10.0),
            rect.max - Vec2::new(16.0, 40.0),
        );
        let curve = self.curve_ref(target).clone();
        let max_temperature = curve
            .points
            .iter()
            .map(|point| point.temperature)
            .fold(110.0, f64::max);
        let to_screen = |temperature: f64, percent: f64| {
            Pos2::new(
                plot.left() + (temperature / max_temperature) as f32 * plot.width(),
                plot.bottom() - ((percent - 20.0) / 80.0) as f32 * plot.height(),
            )
        };
        let from_screen = |pos: Pos2| {
            (
                ((pos.x - plot.left()) / plot.width()) as f64 * max_temperature,
                20.0 + ((plot.bottom() - pos.y) / plot.height()) as f64 * 80.0,
            )
        };
        let painter = ui.painter_at(rect);
        let grid = Stroke::new(
            1.0,
            if theme.dark {
                Color32::from_rgb(0x2a, 0x2a, 0x2a)
            } else {
                theme.outline
            },
        );
        for percent in [20.0, 40.0, 60.0, 80.0, 100.0] {
            let y = to_screen(0.0, percent).y;
            painter.line_segment(
                [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                grid,
            );
            painter.text(
                Pos2::new(plot.left() - 12.0, y),
                Align2::RIGHT_CENTER,
                format!("{percent:.0}%"),
                Theme::fixed_bold(14.0),
                theme.muted,
            );
        }
        let mut temperature = 0.0;
        while temperature <= max_temperature {
            let x = to_screen(temperature, 20.0).x;
            painter.line_segment(
                [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
                grid,
            );
            painter.text(
                Pos2::new(x, plot.bottom() + 18.0),
                Align2::CENTER_CENTER,
                format!("{temperature:.0}°"),
                Theme::fixed_bold(14.0),
                theme.muted,
            );
            temperature += 20.0;
        }
        let points = curve
            .points
            .iter()
            .map(|point| to_screen(point.temperature, point.percent))
            .collect::<Vec<_>>();
        if theme.glow {
            painter.add(egui::Shape::line(
                points.clone(),
                Stroke::new(12.0, theme.accent.gamma_multiply(0.22)),
            ));
        }
        painter.add(egui::Shape::line(
            points.clone(),
            Stroke::new(4.0, theme.accent_light.lerp_to_gamma(theme.accent, 0.2)),
        ));

        if let Some(live) = live {
            let percent = curve.evaluate(live);
            let pos = to_screen(live.min(max_temperature), percent);
            let dash = Stroke::new(1.5, theme.accent.gamma_multiply(0.9));
            painter.extend(egui::Shape::dashed_line(
                &[Pos2::new(plot.left(), pos.y), pos],
                dash,
                6.0,
                5.0,
            ));
            painter.extend(egui::Shape::dashed_line(
                &[pos, Pos2::new(pos.x, plot.bottom())],
                dash,
                6.0,
                5.0,
            ));
            painter.circle(
                pos,
                10.0,
                theme.accent.gamma_multiply(0.25),
                Stroke::new(2.0, theme.accent.gamma_multiply(0.6)),
            );
            painter.circle_filled(
                pos,
                4.5,
                if theme.dark {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                },
            );
        }

        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        if response.drag_started()
            && let Some(pointer) = pointer
        {
            self.dragging_point = points
                .iter()
                .enumerate()
                .map(|(index, point)| (index, point.distance(pointer)))
                .filter(|(_, distance)| *distance < 18.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(index, _)| index);
        }
        if response.dragged()
            && let (Some(index), Some(pointer)) = (self.dragging_point, pointer)
        {
            let (temperature, percent) = from_screen(pointer.clamp(plot.min, plot.max));
            let curve = self.curve_mut(target);
            let lower = if index == 0 {
                0.0
            } else {
                curve.points[index - 1].temperature + 1.0
            };
            let upper = curve
                .points
                .get(index + 1)
                .map(|point| point.temperature - 1.0)
                .unwrap_or(120.0);
            if let Some(point) = curve.points.get_mut(index) {
                point.temperature = temperature.clamp(lower, upper.max(lower)).round();
                point.percent = percent.clamp(20.0, 100.0).round();
                changed = true;
            }
        }
        if response.drag_stopped() {
            self.dragging_point = None;
        }
        for (index, point) in points.iter().enumerate() {
            let hovered = pointer.is_some_and(|pointer| pointer.distance(*point) < 18.0)
                || self.dragging_point == Some(index);
            painter.circle(
                *point,
                if hovered { 11.0 } else { 9.5 },
                if theme.dark {
                    Color32::from_rgb(0x0b, 0x0b, 0x0b)
                } else {
                    Color32::WHITE
                },
                Stroke::new(3.5, theme.accent_light),
            );
        }
        if points
            .iter()
            .any(|point| pointer.is_some_and(|pointer| pointer.distance(*point) < 18.0))
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        changed
    }

    fn curve_fields(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        target: &str,
        temperatures: &[(String, String)],
        writable: &[&FanInfo],
    ) -> bool {
        let mut changed = false;
        let width = ui.available_width();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if theme::small_button(
                ui,
                theme,
                icon::ARROW_COUNTERCLOCKWISE,
                "Reset curve",
                false,
            )
            .clicked()
            {
                let curve = self.curve_mut(target);
                curve.points = FanCurve::default().points;
                changed = true;
            }
            let full = self.curve_ref(target).points.len() >= 8;
            if theme::small_button(ui, theme, icon::PLUS, "Add point", false).clicked() && !full {
                let curve = self.curve_mut(target);
                let last = curve.points.last().cloned().unwrap_or_default();
                curve.points.push(FanCurvePoint {
                    temperature: (last.temperature + 5.0).min(120.0),
                    percent: last.percent,
                });
                changed = true;
            }
        });
        let curve = self.curve_mut(target);
        theme::field_label(ui, theme, "Primary temperature");
        changed |= theme::select(
            ui,
            ("curve-primary", target),
            width - 8.0,
            temperatures,
            &mut curve.primary_sensor_id,
        );
        changed |= theme::toggle_row(
            ui,
            theme,
            "Average two temperature sensors",
            &mut curve.average,
        );
        if curve.average {
            theme::field_label(ui, theme, "Second temperature");
            changed |= theme::select(
                ui,
                ("curve-secondary", target),
                width - 8.0,
                temperatures,
                &mut curve.secondary_sensor_id,
            );
        }
        let mut remove = None;
        let column_width = (width - 8.0) / 2.0;
        let removable = curve.points.len() > 2;
        let field_width = ((column_width - 18.0 - 18.0 - 14.0 - 22.0 - 24.0) / 2.0).max(40.0);
        for (row, pair) in curve.points.chunks_mut(2).enumerate() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (offset, point) in pair.iter_mut().enumerate() {
                    let index = row * 2 + offset;
                    ui.allocate_ui_with_layout(
                        Vec2::new(column_width - 4.0, 10.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            theme::frame_inset(theme)
                                .inner_margin(egui::Margin::symmetric(6, 6))
                                .show(ui, |ui| {
                                    ui.set_width(column_width - 18.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        let (badge, _) = ui
                                            .allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                        ui.painter().circle_filled(
                                            badge.center(),
                                            9.0,
                                            theme.accent.gamma_multiply(0.25),
                                        );
                                        ui.painter().text(
                                            badge.center(),
                                            Align2::CENTER_CENTER,
                                            (index + 1).to_string(),
                                            Theme::fixed_bold(10.0),
                                            theme.accent_light,
                                        );
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.label(
                                                RichText::new("Temperature")
                                                    .font(Theme::fixed_semibold(10.5))
                                                    .color(theme.muted),
                                            );
                                            changed |= crate::kit::number_input_styled(
                                                ui,
                                                theme,
                                                egui::Id::unique(("curve-temp", target, index)),
                                                &mut point.temperature,
                                                0.0..=120.0,
                                                1,
                                                "",
                                                field_width,
                                                crate::kit::FieldStyle::Compact,
                                            );
                                        });
                                        ui.label(
                                            RichText::new(icon::ARROW_RIGHT)
                                                .font(Theme::fixed_icon(11.0))
                                                .color(theme.accent_light),
                                        );
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.label(
                                                RichText::new("Fan")
                                                    .font(Theme::fixed_semibold(10.5))
                                                    .color(theme.muted),
                                            );
                                            changed |= crate::kit::number_input_styled(
                                                ui,
                                                theme,
                                                egui::Id::unique(("curve-fan", target, index)),
                                                &mut point.percent,
                                                20.0..=100.0,
                                                1,
                                                "",
                                                field_width,
                                                crate::kit::FieldStyle::Compact,
                                            );
                                        });
                                        if removable
                                            && theme::glyph_button(ui, theme, icon::X_LG, 22.0)
                                                .clicked()
                                        {
                                            remove = Some(index);
                                        }
                                    });
                                });
                        },
                    );
                }
            });
        }
        if let Some(index) = remove {
            curve.points.remove(index);
            changed = true;
        }
        for (label, value, range) in [
            ("Safe minimum %", &mut curve.minimum_percent, 20.0..=100.0),
            ("Hysteresis °C", &mut curve.hysteresis, 0.0..=10.0),
            (
                "Emergency °C",
                &mut curve.emergency_temperature,
                50.0..=110.0,
            ),
        ] {
            theme::field_label(ui, theme, label);
            changed |= crate::kit::number_input(
                ui,
                theme,
                egui::Id::unique(("curve-setting", target, label)),
                value,
                range,
                1,
                "",
                width - 8.0,
            );
        }
        if target.is_empty()
            && theme::wide_button(
                ui,
                theme,
                icon::CHECK2_CIRCLE,
                "Assign Global Curve to all writable fans",
                false,
                width - 8.0,
            )
            .clicked()
        {
            for fan in writable {
                self.settings
                    .fan_control
                    .channels
                    .entry(fan.id.clone())
                    .or_default()
                    .assignment = FanAssignment::Global;
            }
            changed = true;
            self.notify("Global curve assigned to every writable fan.");
        }
        changed
    }
}

enum PresetAction {
    Save(String),
    Apply(String),
    Update(String),
    Delete(String),
    StartRename(String),
    Rename(String, String),
    CancelRename,
}

/// Small read-only drawing of a saved curve (same axes as Curve Studio: 0-110 °C, 20-100%).
fn curve_preview(ui: &mut Ui, theme: &Theme, curve: &FanCurve, width: f32, active: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect(rect, 6.0, theme.input, Stroke::new(1.0, theme.button_border), StrokeKind::Inside);
    let plot = rect.shrink2(Vec2::new(8.0, 7.0));
    let max_temperature = curve.points.iter().map(|point| point.temperature).fold(110.0, f64::max);
    let to_screen = |temperature: f64, percent: f64| {
        Pos2::new(
            plot.left() + (temperature / max_temperature) as f32 * plot.width(),
            plot.bottom() - ((percent - 20.0) / 80.0) as f32 * plot.height(),
        )
    };
    let grid = Stroke::new(1.0, if theme.dark { Color32::from_rgb(0x26, 0x26, 0x26) } else { theme.outline });
    for percent in [40.0, 60.0, 80.0] {
        let y = to_screen(0.0, percent).y;
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], grid);
    }
    // Flat before the first point and after the last, as the curve evaluates.
    let mut points = Vec::with_capacity(curve.points.len() + 2);
    if let Some(first) = curve.points.first() {
        points.push(to_screen(0.0, first.percent));
    }
    points.extend(curve.points.iter().map(|point| to_screen(point.temperature, point.percent)));
    if let Some(last) = curve.points.last() {
        points.push(to_screen(max_temperature, last.percent));
    }
    let color = if active { theme.accent_light } else { theme.accent_light.gamma_multiply(0.75) };
    if theme.glow && active {
        painter.add(egui::Shape::line(points.clone(), Stroke::new(7.0, theme.accent.gamma_multiply(0.2))));
    }
    painter.add(egui::Shape::line(points, Stroke::new(2.5, color)));
    for point in &curve.points {
        painter.circle_filled(to_screen(point.temperature, point.percent), 3.0, color);
    }
}

fn card_frame(theme: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(theme.card)
        .stroke(Stroke::new(
            1.0,
            if theme.dark {
                Color32::from_rgb(0x2c, 0x2c, 0x2c)
            } else {
                theme.outline
            },
        ))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(16))
}
