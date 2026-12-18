//! Header bar, sensor card grid and Summary mode.

use eframe::egui::{
    self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::{
    Action, Dialog, NativeMonitorApp, Sensor, View,
    config::{AlertSeverity, preset_card_width},
    format_reading, group_label,
    theme::{self, Theme, icon},
};

const CARD_PAD: f32 = 16.0;
/// Card sizes snap to this grid pitch (the Web Monitor page uses the same step).
pub(crate) const GRID_STEP: f32 = 8.0;

/// Snaps a card size so the size plus the gap after it is a whole number of grid
/// steps; cards placed one after another then always start on the grid.
pub(crate) fn snap_to_grid(size: f32, gap: f32, min: f32, max: f32) -> f32 {
    let min_steps = ((min + gap) / GRID_STEP).ceil();
    let max_steps = ((max + gap) / GRID_STEP).floor().max(min_steps);
    let steps = ((size + gap) / GRID_STEP).round().clamp(min_steps, max_steps);
    steps * GRID_STEP - gap
}
const TITLE_HEIGHT: f32 = 50.0;

impl NativeMonitorApp {
    // ----- header ---------------------------------------------------------

    pub(crate) fn header(&mut self, ui: &mut Ui) {
        let theme = self.theme.clone();
        let rect = ui.max_rect();
        ui.painter().line_segment(
            [
                Pos2::new(rect.left(), rect.bottom() - 0.5),
                Pos2::new(rect.right(), rect.bottom() - 0.5),
            ],
            Stroke::new(
                1.0,
                if theme.dark {
                    Color32::from_rgb(0x26, 0x26, 0x26)
                } else {
                    theme.outline
                },
            ),
        );
        let center_y = rect.center().y;
        let mut x = rect.left() + 20.0;
        if let Some(logo) = &self.logo {
            let logo_rect = Rect::from_min_size(Pos2::new(x, center_y - 24.0), Vec2::splat(48.0));
            ui.painter().image(
                logo.id(),
                logo_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            x += 62.0;
        }

        let summary = self.settings.summary_mode;
        let fan_view = self.view == View::FanControl;
        let web_on = self.web_running;
        let discord_on = self.discord_enabled();
        let overlay_on = self.settings.layout.overlay.enabled;
        let settings_open = self.settings.settings_open;

        let buttons_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 420.0, rect.top()),
            Pos2::new(rect.right() - 20.0, rect.bottom()),
        );
        let mut clicked = None;
        let buttons = ui.scope_builder(egui::UiBuilder::new().max_rect(buttons_rect), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if theme::icon_button(ui, &theme, icon::GEAR, settings_open, "Settings").clicked() {
                    clicked = Some("settings");
                }
                if theme::icon_button(ui, &theme, icon::BOOK, false, "Setup Guide").clicked() {
                    clicked = Some("guide");
                }
                if theme::icon_button(
                    ui,
                    &theme,
                    icon::CLIPBOARD2_PULSE_FILL,
                    false,
                    "Diagnostics",
                )
                .clicked()
                {
                    clicked = Some("diagnostics");
                }
                if theme::pill_button(
                    ui,
                    &theme,
                    icon::DISPLAY,
                    if overlay_on {
                        "Overlay: On"
                    } else {
                        "Overlay: Off"
                    },
                    overlay_on,
                )
                .clicked()
                {
                    clicked = Some("overlay");
                }
                if theme::pill_button(
                    ui,
                    &theme,
                    icon::DISCORD,
                    if discord_on {
                        "Discord: On"
                    } else {
                        "Discord: Off"
                    },
                    discord_on,
                )
                .clicked()
                {
                    clicked = Some("discord");
                }
                // Electron shows "Web: host:port" with an open-in-browser icon while running.
                let web_label = if web_on {
                    format!("Web: {}:{}", self.settings.web_monitor.host, self.settings.web_monitor.port)
                } else {
                    "Web: Off".to_owned()
                };
                let (web, open_web) = theme::pill_button_with_action(
                    ui,
                    &theme,
                    icon::GLOBE,
                    &web_label,
                    web_on,
                    web_on.then_some(icon::BOX_ARROW_UP_RIGHT),
                );
                if open_web {
                    clicked = Some("web-open");
                } else if web.clicked() {
                    clicked = Some("web");
                }
                if summary
                    && !fan_view
                    && theme::pill_button(
                        ui,
                        &theme,
                        icon::ARROW_COUNTERCLOCKWISE,
                        "Reset Stats",
                        false,
                    )
                    .clicked()
                {
                    clicked = Some("reset");
                }
                let (fan_icon, fan_label) = if fan_view {
                    (icon::ARROW_LEFT, "Exit Fan Control")
                } else {
                    (icon::FAN, "Fan Control")
                };
                if theme::pill_button(ui, &theme, fan_icon, fan_label, fan_view).clicked() {
                    clicked = Some("fan");
                }
                let summary_label = if summary && !fan_view {
                    "Exit Summary Mode"
                } else {
                    "Summary Mode"
                };
                let summary_icon = if summary && !fan_view {
                    icon::GRID_3X3_GAP_FILL
                } else {
                    icon::GRID_1X2_FILL
                };
                if theme::pill_button(
                    ui,
                    &theme,
                    summary_icon,
                    summary_label,
                    summary && !fan_view,
                )
                .clicked()
                {
                    clicked = Some("summary");
                }
            });
        });
        // The title gives way to the buttons (ellipsis) when the settings panel narrows the header.
        let title_width = (buttons.response.rect.left() - 16.0 - x).max(40.0);
        let mut job = egui::text::LayoutJob::simple_singleline(
            "SiR System Monitor".to_owned(),
            Theme::fixed_bold(28.0),
            theme.text,
        );
        job.wrap = egui::text::TextWrapping {
            max_width: title_width,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        };
        let title = ui.painter().layout_job(job);
        ui.painter().galley(
            Pos2::new(x, center_y - title.size().y / 2.0),
            title,
            theme.text,
        );
        match clicked {
            Some("settings") => {
                self.settings.settings_open = !settings_open;
                self.mark_dirty();
            }
            Some("guide") => {
                self.dialog = Some(if fan_view { Dialog::FanGuide } else { Dialog::SetupGuide });
            }
            Some("diagnostics") => self.dialog = Some(Dialog::Diagnostics),
            Some("overlay") => {
                self.settings.layout.overlay.enabled = !overlay_on;
                self.mark_dirty();
            }
            Some("discord") => self.set_behavior(
                "enableDiscordRichPresence",
                serde_json::Value::Bool(!discord_on),
            ),
            Some("web-open") => {
                let _ = crate::bridge::open_external(&self.web_url());
            }
            Some("web") => {
                if web_on {
                    self.stop_web_monitor();
                } else {
                    self.start_web_monitor();
                }
                self.mark_dirty();
            }
            Some("reset") => {
                self.history.reset_session();
                self.notify("Session statistics reset.");
            }
            Some("fan") => {
                self.view = if fan_view {
                    View::Dashboard
                } else {
                    View::FanControl
                };
                // Walk new users through fan setup each time they open Fan Control.
                if !fan_view && self.settings.show_fan_guide && self.dialog.is_none() {
                    self.dialog = Some(Dialog::FanGuide);
                }
            }
            Some("summary") => {
                if fan_view {
                    self.view = View::Dashboard;
                    self.settings.summary_mode = true;
                } else {
                    self.settings.summary_mode = !summary;
                }
                self.mark_dirty();
            }
            _ => {}
        }
    }

    // ----- dashboard ------------------------------------------------------

    pub(crate) fn dashboard(&mut self, ui: &mut Ui) {
        let theme = self.theme.clone();
        let groups = self.visible_groups();
        let summary = self.settings.summary_mode;
        let layout = &self.settings.layout;
        let preset = if summary {
            &layout.summary_layout_preset
        } else {
            &layout.layout_preset
        };
        let (min_width, stacked) = preset_card_width(preset, layout.card_width);
        // Custom layout: every card keeps its own width and height (or one shared
        // size while locked) and the cards wrap like text. The other presets
        // stretch equal cards across the window.
        let free_size = preset.as_str() == "custom";
        let gap = layout.card_gap;
        let card_height = layout.card_height;
        let locked = layout.lock_card_sizes;
        let sizes = if summary { layout.summary_group_sizes.clone() } else { layout.group_sizes.clone() };
        let shared_size = Vec2::new(layout.card_width, layout.card_height);
        let size_of = move |group: &str| -> Vec2 {
            let size = match sizes.get(group) {
                Some([width, height]) if !locked => Vec2::new(*width, *height),
                _ => shared_size,
            };
            Vec2::new(
                snap_to_grid(size.x, gap, 180.0, 3000.0),
                snap_to_grid(size.y, gap, 160.0, 1600.0),
            )
        };
        let card_height = if free_size { card_height } else { snap_to_grid(card_height, gap, 220.0, 900.0) };

        let mut actions = Vec::new();
        let mut drop_target: Option<usize> = None;
        // (group, card size when the drag began, total drag) for a corner being dragged.
        let mut resized: Option<(String, Vec2, Vec2)> = None;
        let drag_total = ui.input(|input| {
            match (input.pointer.press_origin(), input.pointer.interact_pos()) {
                (Some(origin), Some(now)) => now - origin,
                _ => Vec2::ZERO,
            }
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(14.0);
            if groups.is_empty() {
                let text = if let Some(error) = &self.last_error {
                    format!("The sensor collector reported an error: {error}")
                } else if self.snapshot.sensors.is_empty() {
                    "Detecting sensors…".to_owned()
                } else {
                    "No sensor groups are visible. Enable them in Settings → Monitoring → Visible Sensors.".to_owned()
                };
                ui.label(RichText::new(text).font(theme.label_font(16.0)).color(theme.muted));
                return;
            }
            let available = (ui.available_width() - 8.0).max(1.0);
            // Card rectangles relative to the top-left of the grid.
            let mut placed: Vec<Rect> = Vec::with_capacity(groups.len());
            if free_size {
                let (mut x, mut y, mut row_height) = (0.0_f32, 0.0_f32, 0.0_f32);
                for group in &groups {
                    let size = size_of(group);
                    let size = Vec2::new(size.x.min(available), size.y);
                    if x > 0.0 && x + size.x > available + 0.5 {
                        x = 0.0;
                        y += row_height + gap;
                        row_height = 0.0;
                    }
                    placed.push(Rect::from_min_size(Pos2::new(x, y), size));
                    x += size.x + gap;
                    row_height = row_height.max(size.y);
                }
            } else {
                let columns = if stacked { 1 } else { (((available + gap) / (min_width + gap)).floor() as usize).max(1) };
                let card_width = (available - gap * (columns - 1) as f32) / columns as f32;
                for index in 0..groups.len() {
                    let (row, column) = (index / columns, index % columns);
                    placed.push(Rect::from_min_size(
                        Pos2::new(column as f32 * (card_width + gap), row as f32 * (card_height + gap)),
                        Vec2::new(card_width, card_height),
                    ));
                }
            }
            let total_height = placed.iter().map(|rect| rect.bottom()).fold(0.0, f32::max) + gap;
            let (grid_rect, _) = ui.allocate_exact_size(Vec2::new(available, total_height), Sense::hover());
            let pointer = ui.input(|input| input.pointer.interact_pos());
            let released = ui.input(|input| input.pointer.any_released());

            for (index, group) in groups.iter().enumerate() {
                let card_rect = placed[index].translate(grid_rect.min.to_vec2());
                if !ui.is_rect_visible(card_rect) {
                    continue;
                }
                let dragging_here = self.dragging_group.as_deref().is_some_and(|dragging| dragging != group)
                    && pointer.is_some_and(|pointer| card_rect.contains(pointer));
                if dragging_here {
                    drop_target = Some(index);
                }
                let (title_drag, grip_drag) = self.sensor_card(ui, &theme, group, card_rect, summary, dragging_here, &mut actions);
                if title_drag.drag_started() {
                    self.dragging_group = Some(group.clone());
                }
                if grip_drag.drag_started() {
                    self.resizing_card = Some((group.clone(), card_rect.size()));
                }
                if grip_drag.dragged()
                    && let Some((resizing, start)) = &self.resizing_card
                    && resizing == group
                {
                    resized = Some((group.clone(), *start, drag_total));
                }
            }
            if released && let Some(group) = self.dragging_group.take()
                && let Some(target) = drop_target
            {
                let target_group = &groups[target];
                let order_index = self.settings.layout.group_order.iter().position(|value| value == target_group).unwrap_or(0);
                actions.push(Action::MoveGroupTo(group, order_index));
            }
            ui.add_space(8.0);
        });
        if self.dragging_group.is_some() && !ui.input(|input| input.pointer.any_down()) {
            self.dragging_group = None;
        }
        if !ui.input(|input| input.pointer.any_down()) {
            self.resizing_card = None;
        }
        // Resizing snaps to the grid, whether cards are locked together or not.
        if let Some((group, start, delta)) = resized {
            let layout = &mut self.settings.layout;
            if free_size {
                let max_width = (ui.available_width() - 8.0).max(180.0);
                let width = snap_to_grid(start.x + delta.x, gap, 180.0, max_width.min(3000.0));
                let height = snap_to_grid(start.y + delta.y, gap, 160.0, 1600.0);
                let current = if layout.lock_card_sizes {
                    Some([layout.card_width, layout.card_height])
                } else {
                    let sizes = if summary { &layout.summary_group_sizes } else { &layout.group_sizes };
                    sizes.get(&group).copied()
                };
                if current != Some([width, height]) {
                    if layout.lock_card_sizes {
                        layout.card_width = width;
                        layout.card_height = height;
                    } else {
                        let sizes = if summary { &mut layout.summary_group_sizes } else { &mut layout.group_sizes };
                        sizes.insert(group, [width, height]);
                    }
                    self.mark_dirty();
                }
            } else {
                let height = snap_to_grid(start.y + delta.y, gap, 220.0, 900.0);
                if layout.card_height != height {
                    layout.card_height = height;
                    self.mark_dirty();
                }
            }
        }
        self.apply_actions(actions);
    }

    /// Paints one card; returns the title (drag-to-reorder) and grip (resize) responses.
    #[allow(clippy::too_many_arguments)]
    fn sensor_card(
        &self,
        ui: &mut Ui,
        theme: &Theme,
        group: &str,
        rect: Rect,
        summary: bool,
        drop_highlight: bool,
        actions: &mut Vec<Action>,
    ) -> (egui::Response, egui::Response) {
        let style = theme.style.as_str();
        let painter = ui.painter().clone();
        let mut fill = theme.card;
        let mut outline = theme.outline;
        let mut radius = 2.0;
        match style {
            "neon" => outline = theme.accent,
            "minimal" => outline = Color32::TRANSPARENT,
            "glass" => {
                fill = if theme.dark {
                    Color32::from_rgb(0x15, 0x1a, 0x17)
                } else {
                    fill
                };
                outline = theme.accent.gamma_multiply(0.35);
                radius = 12.0;
            }
            _ => {}
        }
        if drop_highlight {
            outline = theme.accent_light;
        }
        if style == "neon" && theme.glow {
            painter.rect_stroke(
                rect.expand(2.0),
                radius + 2.0,
                Stroke::new(3.0, theme.accent.gamma_multiply(0.25)),
                StrokeKind::Outside,
            );
        }
        painter.rect(
            rect,
            radius,
            fill,
            Stroke::new(if drop_highlight { 2.0 } else { 1.0 }, outline),
            StrokeKind::Inside,
        );
        if style == "rail" {
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(4.0, rect.height())),
                egui::CornerRadius {
                    nw: 2,
                    sw: 2,
                    ne: 0,
                    se: 0,
                },
                theme.accent,
            );
        }
        if style == "split" {
            painter.rect_filled(
                Rect::from_min_size(
                    rect.min + Vec2::splat(1.0),
                    Vec2::new(rect.width() - 2.0, TITLE_HEIGHT - 4.0),
                ),
                1.0,
                if theme.dark {
                    Color32::from_rgb(0x1b, 0x1b, 0x1b)
                } else {
                    Color32::from_rgb(0xf0, 0xf2, 0xf1)
                },
            );
        }

        // Title.
        let title_y = rect.top() + 26.0;
        let title_font = if style == "terminal" {
            egui::FontId::new(theme.px(17.0), egui::FontFamily::Name("mono".into()))
        } else {
            theme.bold_font(17.0)
        };
        let icon_rect = painter.text(
            Pos2::new(rect.left() + CARD_PAD, title_y),
            Align2::LEFT_CENTER,
            theme::group_icon(group),
            theme.icon_font(16.0),
            theme.icon,
        );
        let job = theme::spaced(group_label(group), 1.2, title_font, theme.title);
        let galley = painter.layout_job(job);
        painter.galley(
            Pos2::new(icon_rect.right() + 9.0, title_y - galley.size().y / 2.0),
            galley,
            theme.title,
        );
        if style != "split" {
            painter.line_segment(
                [
                    Pos2::new(rect.left() + CARD_PAD, rect.top() + TITLE_HEIGHT - 6.0),
                    Pos2::new(rect.right() - CARD_PAD, rect.top() + TITLE_HEIGHT - 6.0),
                ],
                Stroke::new(1.0, theme.title_sep),
            );
        }
        let title_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), TITLE_HEIGHT - 6.0));
        let title_response = ui
            .interact(
                title_rect,
                ui.scope_id().with(("card-title", group)),
                Sense::drag(),
            )
            .on_hover_cursor(egui::CursorIcon::Grab);

        // Rows.
        let body = Rect::from_min_max(
            Pos2::new(rect.left() + CARD_PAD, rect.top() + TITLE_HEIGHT),
            Pos2::new(rect.right() - 8.0, rect.bottom() - 18.0),
        );
        let sensors = self.group_sensors(group, false);
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("card-scroll", group))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let width = ui.available_width() - 8.0;
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, sensor) in sensors.iter().enumerate() {
                        let last = index + 1 == sensors.len();
                        self.sensor_row(ui, theme, sensor, width, summary, last, actions);
                    }
                });
        });

        // Resize grip: drag the corner to change this card's width and height
        // (or every card's, when card sizes are locked together).
        let grip_rect =
            Rect::from_min_size(rect.right_bottom() - Vec2::splat(18.0), Vec2::splat(18.0));
        let grip = ui
            .interact(
                grip_rect,
                ui.scope_id().with(("card-grip", group)),
                Sense::drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
        let corner = rect.right_bottom() - Vec2::new(8.0, 8.0);
        let grip_stroke = Stroke::new(1.5, theme.accent_light);
        painter.line_segment([corner, corner - Vec2::new(0.0, 8.0)], grip_stroke);
        painter.line_segment([corner, corner - Vec2::new(8.0, 0.0)], grip_stroke);
        (title_response, grip)
    }

    #[allow(clippy::too_many_arguments)]
    fn sensor_row(
        &self,
        ui: &mut Ui,
        theme: &Theme,
        sensor: &Sensor,
        width: f32,
        summary: bool,
        last: bool,
        actions: &mut Vec<Action>,
    ) {
        let style = theme.style.as_str();
        let alert = self.sensor_alert(sensor);
        let value_color = match alert {
            Some(AlertSeverity::Critical) => theme.critical,
            Some(AlertSeverity::Warning) => theme.warning,
            None => theme.value,
        };
        let label_font = if style == "terminal" {
            egui::FontId::new(theme.px(16.0), egui::FontFamily::Name("mono".into()))
        } else {
            theme.label_font(17.0)
        };
        let painter = ui.painter().clone();
        let name = self.display_name(sensor).to_owned();

        let (label_galley, value_galley, height) = if summary {
            let label_width = (width * 0.36).max(120.0);
            let label_galley = painter.layout(name, label_font, theme.label, label_width);
            let stats = self.summary_job(
                &painter,
                theme,
                sensor,
                value_color,
                width - label_width - 30.0,
            );
            let value_galley = painter.layout_job(stats);
            let height =
                (label_galley.size().y.max(value_galley.size().y) + 18.0).max(theme.px(42.0));
            (label_galley, value_galley, height)
        } else {
            let value_text = self.value_text(sensor);
            let value_galley =
                painter.layout_no_wrap(value_text, theme.value_font(17.0), value_color);
            let label_width = (width - value_galley.size().x - 14.0).max(60.0);
            let label_galley = painter.layout(name, label_font, theme.label, label_width);
            let height = (label_galley.size().y + 20.0).max(theme.px(43.0));
            (label_galley, value_galley, height)
        };
        let graphed = self.settings.layout.graph_sensors.contains(&sensor.id);
        let graph_height = if graphed && !summary { 34.0 } else { 0.0 };
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, height + graph_height), Sense::click());
        let row_rect = Rect::from_min_size(rect.min, Vec2::new(width, height));
        let center_y = row_rect.center().y;
        let label_height = label_galley.size().y;
        let first_line_height = label_galley
            .rows
            .first()
            .map(|row| row.height())
            .unwrap_or(label_height);
        let baseline = |galley: &egui::Galley| {
            galley.rows.first().map_or(0.0, |row| {
                row.pos.y
                    + row
                        .glyphs
                        .first()
                        .map_or(row.height() * 0.8, |glyph| glyph.pos.y)
            })
        };
        let label_pos = Pos2::new(row_rect.left(), center_y - label_galley.size().y / 2.0);
        let label_baseline = label_pos.y + baseline(&label_galley);
        painter.galley(label_pos, label_galley, theme.label);
        if summary {
            // The stats line shares the first label line's baseline.
            let x = row_rect.left() + (width * 0.36).max(120.0) + 30.0;
            painter.galley(
                Pos2::new(x, label_baseline - baseline(&value_galley)),
                value_galley,
                value_color,
            );
        } else {
            // Values line up with the first line of the label, like the Electron rows.
            let label_top = center_y - label_height / 2.0;
            let first_line = first_line_height.min(label_height);
            let pos = Pos2::new(
                row_rect.right() - value_galley.size().x,
                label_top + (first_line - value_galley.size().y) / 2.0 + 3.0,
            );
            if style == "tags" {
                theme::paint_tag(
                    &painter,
                    Rect::from_min_size(pos, value_galley.size()).expand2(Vec2::new(8.0, 3.0)),
                    value_color,
                );
            }
            painter.galley(pos, value_galley, value_color);
        }
        if graphed
            && !summary
            && let Some(history) = self.history.get(&sensor.id)
        {
            let graph_rect = Rect::from_min_max(
                Pos2::new(rect.left(), row_rect.bottom() - 4.0),
                Pos2::new(rect.right(), rect.bottom() - 6.0),
            );
            sparkline(&painter, graph_rect, &history.samples, theme.graph, theme);
        }
        if !last && style != "minimal" {
            painter.line_segment(
                [
                    Pos2::new(rect.left(), rect.bottom() - 0.5),
                    Pos2::new(rect.right(), rect.bottom() - 0.5),
                ],
                Stroke::new(1.0, theme.row_sep),
            );
        }
        response.context_menu(|ui| {
            if ui.button("Rename…").clicked() {
                actions.push(Action::StartRename(sensor.id.clone()));
                ui.close();
            }
            if ui.button("Hide sensor").clicked() {
                actions.push(Action::ToggleHidden(sensor.id.clone()));
                ui.close();
            }
            if sensor.numeric().is_some() {
                if ui
                    .button(if graphed { "Hide graph" } else { "Show graph" })
                    .clicked()
                {
                    actions.push(Action::ToggleGraph(sensor.id.clone()));
                    ui.close();
                }
                if ui.button("Set alert…").clicked() {
                    actions.push(Action::StartAlert(sensor.id.clone()));
                    ui.close();
                }
            }
            let in_overlay = self.settings.layout.overlay.sensors.contains(&sensor.id);
            if ui
                .button(if in_overlay {
                    "Remove from overlay"
                } else {
                    "Add to overlay"
                })
                .clicked()
            {
                actions.push(Action::ToggleOverlay(sensor.id.clone()));
                ui.close();
            }
            ui.separator();
            ui.label(
                RichText::new(&sensor.id)
                    .font(Theme::fixed_semibold(11.0))
                    .color(theme.muted),
            );
        });
    }

    /// "MIN 3240 MHz • AVG 4005 MHz • MAX 4050 MHz"
    fn summary_job(
        &self,
        painter: &egui::Painter,
        theme: &Theme,
        sensor: &Sensor,
        value_color: Color32,
        wrap: f32,
    ) -> egui::text::LayoutJob {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = wrap.max(100.0);
        // Put the bold label and the monospace value on one baseline (as the browser
        // does): with top alignment a glyph's baseline is `ascent + (line_height - height) / 2`,
        // so pad the line height of whichever font has the smaller ascent.
        let label_font = theme.bold_font(14.0);
        let value_font = theme.value_font(14.5);
        let metrics = |font: &egui::FontId| {
            let galley = painter.layout_no_wrap("M".to_owned(), font.clone(), Color32::WHITE);
            let ascent = galley
                .rows
                .first()
                .and_then(|row| row.glyphs.first())
                .map_or(0.0, |glyph| glyph.pos.y);
            (galley.size().y, ascent)
        };
        let (label_height, label_ascent) = metrics(&label_font);
        let (value_height, value_ascent) = metrics(&value_font);
        let shift = value_ascent - label_ascent;
        let label_line = (shift > 0.0).then_some(label_height + 2.0 * shift);
        let value_line = (shift < 0.0).then_some(value_height - 2.0 * shift);
        let valign = egui::Align::Min;
        let label_format = egui::TextFormat {
            font_id: label_font.clone(),
            color: theme.label,
            valign,
            line_height: label_line,
            ..Default::default()
        };
        let value_format = egui::TextFormat {
            font_id: value_font,
            color: value_color,
            valign,
            line_height: value_line,
            ..Default::default()
        };
        let dot_format = egui::TextFormat {
            font_id: label_font,
            color: theme.muted,
            valign,
            line_height: label_line,
            ..Default::default()
        };
        let history = self
            .history
            .get(&sensor.id)
            .filter(|history| history.count > 0);
        let Some(history) = history else {
            job.append(&self.value_text(sensor), 0.0, value_format);
            return job;
        };
        let unit = &self.settings.layout.temperature_unit;
        let values = [
            ("MIN", history.min),
            ("AVG", history.average().unwrap_or(history.min)),
            ("MAX", history.max),
        ];
        for (index, (label, value)) in values.iter().enumerate() {
            if index > 0 {
                job.append(" • ", 0.0, dot_format.clone());
            }
            job.append(label, 0.0, label_format.clone());
            job.append(
                &format_reading(*value, &sensor.units, unit),
                5.0,
                value_format.clone(),
            );
        }
        job
    }
}

fn sparkline(
    painter: &egui::Painter,
    rect: Rect,
    samples: &std::collections::VecDeque<f32>,
    color: Color32,
    theme: &Theme,
) {
    painter.rect_filled(
        rect,
        3.0,
        if theme.dark {
            Color32::from_rgb(0x0a, 0x0a, 0x0a)
        } else {
            theme.bg
        },
    );
    if samples.len() < 2 {
        return;
    }
    let (min, max) = samples
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), value| {
            (lo.min(*value), hi.max(*value))
        });
    let span = if (max - min).abs() < f32::EPSILON {
        1.0
    } else {
        max - min
    };
    let step = rect.width() / (samples.len() - 1) as f32;
    let points = samples
        .iter()
        .enumerate()
        .map(|(index, value)| {
            Pos2::new(
                rect.left() + index as f32 * step,
                rect.bottom() - 3.0 - ((value - min) / span) * (rect.height() - 6.0),
            )
        })
        .collect::<Vec<_>>();
    painter.line(points, Stroke::new(1.5, color));
}

#[cfg(test)]
mod tests {
    use super::{GRID_STEP, snap_to_grid};

    #[test]
    fn card_sizes_land_on_the_grid() {
        for gap in [4.0, 14.0, 16.0, 21.0] {
            for size in [150.0, 181.0, 333.3, 420.0, 999.0] {
                let snapped = snap_to_grid(size, gap, 180.0, 3000.0);
                assert!(snapped >= 180.0);
                assert_eq!(((snapped + gap) % GRID_STEP).abs(), 0.0);
                assert!((snapped - size).abs() <= GRID_STEP || size < 180.0);
            }
        }
    }
}
