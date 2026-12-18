//! The on-screen overlay window, laid out like the Electron `overlay.html`:
//! compact rows, grouped boxes, category cards or grouped single lines.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Shape, Stroke, StrokeKind,
    Vec2,
    text::{LayoutJob, TextFormat},
};

use crate::{
    NativeMonitorApp,
    config::{
        AlertSeverity, OVERLAY_CATEGORIES, OVERLAY_FONT_STEPS, OverlayCorner, OverlaySettings,
        OverlayStyle,
    },
    platform, theme,
};

const WARNING: Color32 = Color32::from_rgb(0xf7, 0xcf, 0x62);
const CRITICAL: Color32 = Color32::from_rgb(0xff, 0x6b, 0x6b);
const BASE_WIDTH: f32 = 360.0;

/// One overlay reading.
pub struct OverlayRow {
    pub group: String,
    pub label: String,
    pub value: String,
    pub alert: Option<AlertSeverity>,
}

/// `normalizeOverlayGroupLabel` + `text-transform: uppercase`.
fn overlay_group_title(group: &str) -> String {
    match group {
        "network" => "NET".into(),
        "latency" => "PING".into(),
        "" => "GENERAL".into(),
        other => other.replace(['-', '_'], " ").to_uppercase(),
    }
}

fn white(alpha: f32) -> Color32 {
    Color32::from_white_alpha((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

struct Fonts {
    label: FontId,
    value: FontId,
    title: FontId,
    line_title: FontId,
    line_value: FontId,
    line_value_alert: FontId,
}

impl Fonts {
    fn new(overlay: &OverlaySettings) -> Self {
        let scale = OVERLAY_FONT_STEPS
            .get(overlay.font_step as usize)
            .map(|(_, scale)| *scale)
            .unwrap_or(1.0);
        let unit = overlay.unit_scale / 100.0;
        let family = |bold: bool| {
            FontFamily::Name(
                if bold {
                    "overlay-bold"
                } else {
                    "overlay-regular"
                }
                .into(),
            )
        };
        Self {
            label: FontId::new(13.0 * scale, family(overlay.bold)),
            value: FontId::new(13.0 * unit, family(true)),
            title: FontId::new(11.0 * scale, family(true)),
            line_title: FontId::new(11.0 * scale, family(true)),
            line_value: FontId::new(12.0 * unit, family(overlay.bold)),
            line_value_alert: FontId::new(12.0 * unit, family(true)),
        }
    }
}

fn title_job(text: &str, font: &FontId, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font.clone(),
            color,
            extra_letter_spacing: font.size * 0.08,
            ..Default::default()
        },
    );
    job
}

impl NativeMonitorApp {
    /// Readings for the overlay, in the user's category order.
    pub(crate) fn overlay_rows(&self) -> Vec<OverlayRow> {
        let overlay = &self.settings.layout.overlay;
        let ids: Vec<String> = if overlay.sensors.is_empty() {
            ["builtin_os_cpu_load", "builtin_os_memory_load"]
                .iter()
                .map(|id| (*id).to_owned())
                .chain(
                    self.snapshot
                        .sensors
                        .iter()
                        .filter(|sensor| sensor.group == "fps" || sensor.group == "gpu")
                        .take(3)
                        .map(|sensor| sensor.id.clone()),
                )
                .collect()
        } else {
            overlay.sensors.clone()
        };
        let mut rows = ids
            .iter()
            .filter_map(|id| self.snapshot.sensor(id))
            .map(|sensor| {
                let mut value = self.value_text(sensor);
                if !overlay.show_units
                    && let Some((number, _)) = value.split_once(' ')
                {
                    value = number.to_owned();
                }
                OverlayRow {
                    group: sensor.group.clone(),
                    label: self.display_name(sensor).to_owned(),
                    value,
                    alert: self.sensor_alert(sensor),
                }
            })
            .collect::<Vec<_>>();
        let rank = |group: &str| {
            overlay
                .category_order
                .iter()
                .position(|key| key == group)
                .or_else(|| OVERLAY_CATEGORIES.iter().position(|key| *key == group))
                .unwrap_or(usize::MAX)
        };
        rows.sort_by_key(|row| rank(&row.group));
        rows
    }

    pub(crate) fn overlay(&mut self, ctx: &egui::Context) {
        let overlay = self.settings.layout.overlay.clone();
        if !overlay.enabled {
            self.overlay_applied = None;
            OVERLAY_FRAME_REMOVED.store(false, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        if self
            .overlay_monitors_at
            .is_none_or(|at| at.elapsed() > Duration::from_secs(3))
        {
            self.overlay_monitors = platform::monitors();
            self.overlay_monitors_at = Some(Instant::now());
        }
        let rows = self.overlay_rows();
        let pixels_per_point = ctx.pixels_per_point().max(0.5);
        let work_area = self
            .overlay_monitors
            .iter()
            .find(|monitor| monitor.device == overlay.display)
            .or_else(|| self.overlay_monitors.iter().find(|monitor| monitor.primary))
            .map(|monitor| {
                let [left, top, right, bottom] = monitor.work_area;
                Rect::from_min_max(
                    Pos2::new(
                        left as f32 / pixels_per_point,
                        top as f32 / pixels_per_point,
                    ),
                    Pos2::new(
                        right as f32 / pixels_per_point,
                        bottom as f32 / pixels_per_point,
                    ),
                )
            })
            .unwrap_or_else(|| {
                Rect::from_min_size(
                    Pos2::ZERO,
                    ctx.input(|input| input.viewport().monitor_size)
                        .unwrap_or(Vec2::new(1920.0, 1080.0)),
                )
            });

        let size = self.overlay_size;
        let position = match overlay.corner {
            OverlayCorner::Custom => overlay
                .custom_position
                .unwrap_or([work_area.left() + 1.0, work_area.top()]),
            OverlayCorner::TopRight | OverlayCorner::BottomRight => [
                work_area.left() + (work_area.width() - size.x - 1.0).max(0.0),
                work_area.top(),
            ],
            _ => [work_area.left() + 1.0, work_area.top()],
        };
        let builder = egui::ViewportBuilder::default()
            .with_title("SiR Overlay")
            .with_decorations(false)
            .with_has_shadow(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_inner_size(size)
            .with_position(position)
            .with_mouse_passthrough(overlay.locked);
        let applied = self.overlay_applied;
        let mut dragged_to: Option<[f32; 2]> = None;
        let mut measured = size;
        let mut shrink_since = self.overlay_shrink_since;
        let max_width = (work_area.width() - 2.0).max(260.0);
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("sir-overlay"),
            builder,
            |ui, _class| {
                let viewport_ctx = ui.ctx().clone();
                if applied.is_none_or(|(applied_position, locked)| {
                    applied_position != position || locked != overlay.locked
                }) {
                    viewport_ctx
                        .send_viewport_cmd(egui::ViewportCommand::MousePassthrough(overlay.locked));
                    if overlay.corner != OverlayCorner::Custom || applied.is_none() {
                        viewport_ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(
                            egui::pos2(position[0], position[1]),
                        ));
                    }
                }
                // Windows 11 draws a thin rounded border around borderless windows; Electron's overlay had none.
                if !OVERLAY_FRAME_REMOVED.load(std::sync::atomic::Ordering::Relaxed)
                    && platform::remove_window_frame("SiR Overlay")
                {
                    OVERLAY_FRAME_REMOVED.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                // Fullscreen games put themselves above "always on top" windows when they
                // take focus; moving the overlay used to be the only way to bring it back.
                // Re-assert its place every second instead.
                thread_local! {
                    static LAST_RAISE: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
                }
                if LAST_RAISE.get().is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
                    LAST_RAISE.set(Some(Instant::now()));
                    platform::keep_window_on_top("SiR Overlay");
                }
                viewport_ctx.request_repaint_after(Duration::from_secs(1));
                let content = paint_overlay(ui, &overlay, &rows, max_width);
                // Electron keeps at least 60 px of height. The width is rounded up to 24 px
                // steps and only shrinks after the content has stayed smaller for two seconds,
                // so values that change length every update do not resize the window each time;
                // every resize of the transparent window risks a frame without its content.
                let needed = Vec2::new(
                    ((content.x / 24.0).ceil() * 24.0).clamp(260.0, max_width),
                    ((content.y + 2.0).max(60.0) / 4.0).ceil() * 4.0,
                );
                let grows = needed.x > size.x + 0.5 || needed.y > size.y + 0.5;
                let smaller = needed.x < size.x - 0.5 || needed.y < size.y - 0.5;
                let wanted = if grows {
                    shrink_since = None;
                    needed.max(size)
                } else if smaller {
                    let since = *shrink_since.get_or_insert_with(Instant::now);
                    if since.elapsed() >= Duration::from_secs(2) {
                        shrink_since = None;
                        needed
                    } else {
                        viewport_ctx.request_repaint_after(Duration::from_millis(500));
                        size
                    }
                } else {
                    shrink_since = None;
                    size
                };
                if (wanted - size).length() > 0.5 {
                    viewport_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(wanted));
                    // Draw the resized window straight away instead of at the next sensor update.
                    viewport_ctx.request_repaint();
                }
                measured = wanted;
                if !overlay.locked {
                    let rect = Rect::from_min_size(ui.max_rect().min, content);
                    let drag =
                        ui.interact(rect, egui::Id::unique("overlay-drag"), egui::Sense::drag());
                    if drag.hovered() {
                        viewport_ctx.set_cursor_icon(egui::CursorIcon::Move);
                    }
                    if drag.drag_started() {
                        viewport_ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if let Some(rect) = viewport_ctx.input(|input| input.viewport().outer_rect)
                        && ((rect.min.x - position[0]).abs() > 2.0
                            || (rect.min.y - position[1]).abs() > 2.0)
                        && applied.is_some()
                    {
                        dragged_to = Some([rect.min.x, rect.min.y]);
                    }
                }
            },
        );
        self.overlay_size = measured;
        self.overlay_shrink_since = shrink_since;
        if let Some(new_position) = dragged_to {
            let layout_overlay = &mut self.settings.layout.overlay;
            layout_overlay.corner = OverlayCorner::Custom;
            layout_overlay.custom_position = Some(new_position);
            self.overlay_applied = Some((new_position, overlay.locked));
            self.mark_dirty();
        } else {
            self.overlay_applied = Some((position, overlay.locked));
        }
    }
}

static OVERLAY_FRAME_REMOVED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Paints the overlay content at the top-left of the viewport and returns its size.
fn paint_overlay(
    ui: &mut egui::Ui,
    overlay: &OverlaySettings,
    rows: &[OverlayRow],
    max_width: f32,
) -> Vec2 {
    let painter = ui.painter().clone();
    let origin = ui.max_rect().min;
    let fonts = Fonts::new(overlay);
    let alpha = overlay.opacity.clamp(0.0, 1.0);
    let background = theme::rgb(overlay.background_color);
    let text = theme::rgb(overlay.text_color);
    let value_color = theme::rgb(overlay.value_color);
    let surface = alpha * 0.09;
    let surface_border = alpha * 0.16;
    let gap = overlay.group_spacing;
    let shell_bg = painter.add(Shape::Noop);
    let content_bg = painter.add(Shape::Noop);

    let layout = |text: &str, font: &FontId, color: Color32| {
        painter.layout_no_wrap(text.to_owned(), font.clone(), color)
    };
    let label_color = text.gamma_multiply(0.92);
    let item_height = |label: &egui::Galley, value: &egui::Galley| {
        (fonts.label.size * 1.2)
            .max(fonts.value.size * 1.2)
            .max(label.size().y)
            .max(value.size().y)
    };

    // Paints one `.overlay-item` row (label left, value right) and returns its height.
    let paint_item = |row: &OverlayRow, left: f32, right: f32, top: f32| -> f32 {
        let value = layout(&row.value, &fonts.value, value_color);
        let mut x = left;
        if let Some(severity) = row.alert {
            let color = if severity == AlertSeverity::Critical {
                CRITICAL
            } else {
                WARNING
            };
            let height = item_height(&layout("Ag", &fonts.label, text), &value);
            painter.line_segment(
                [
                    Pos2::new(left + 1.0, top),
                    Pos2::new(left + 1.0, top + height),
                ],
                Stroke::new(2.0, color),
            );
            x += 10.0;
        }
        let label_space = (right - x - value.size().x - 12.0).max(10.0);
        let mut job =
            LayoutJob::simple_singleline(row.label.clone(), fonts.label.clone(), label_color);
        job.wrap.max_width = label_space;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        let label = painter.layout_job(job);
        let height = item_height(&label, &value);
        // Baseline alignment: both share the row's bottom.
        painter.galley(
            Pos2::new(x, top + height - label.size().y),
            label.clone(),
            label_color,
        );
        painter.galley(
            Pos2::new(right - value.size().x, top + height - value.size().y),
            value,
            value_color,
        );
        height
    };

    let mut groups: Vec<(&str, Vec<&OverlayRow>)> = Vec::new();
    for row in rows {
        match groups.last_mut() {
            Some((group, items)) if *group == row.group => items.push(row),
            _ => groups.push((&row.group, vec![row])),
        }
    }

    let (width, content_height) = if rows.is_empty() {
        let message = layout(
            "No sensors selected or no data available.",
            &FontId::new(12.0 * fonts.label.size / 13.0, fonts.label.family.clone()),
            text.gamma_multiply(0.84),
        );
        let height = message.size().y + 20.0;
        painter.galley(origin + Vec2::new(11.0, 11.0), message, text);
        (BASE_WIDTH, height + 2.0)
    } else {
        match overlay.style {
            OverlayStyle::Compact => {
                let (left, right) = (origin.x + 11.0, origin.x + BASE_WIDTH - 11.0);
                let mut y = origin.y + 11.0;
                for (index, row) in rows.iter().enumerate() {
                    if index > 0 {
                        y += gap;
                    }
                    y += paint_item(row, left, right, y);
                }
                (BASE_WIDTH, y - origin.y + 11.0)
            }
            OverlayStyle::Grouped | OverlayStyle::Category => {
                let category = overlay.style == OverlayStyle::Category;
                let padding = if category { 14.0 } else { 10.0 };
                let mut y = origin.y + 1.0 + padding;
                for (index, (group, items)) in groups.iter().enumerate() {
                    if index > 0 {
                        y += gap;
                    }
                    let group_top = y;
                    let (inner_left, inner_right) = if category {
                        (
                            origin.x + 1.0 + padding + 11.0,
                            origin.x + BASE_WIDTH - 1.0 - padding - 11.0,
                        )
                    } else {
                        (
                            origin.x + 1.0 + padding,
                            origin.x + BASE_WIDTH - 1.0 - padding,
                        )
                    };
                    let card_bg = if category {
                        Some(painter.add(Shape::Noop))
                    } else {
                        None
                    };
                    y += if category { 11.0 } else { 8.0 };
                    let title = painter.layout_job(title_job(
                        &overlay_group_title(group),
                        &fonts.title,
                        text,
                    ));
                    let title_height = title.size().y;
                    painter.galley(Pos2::new(inner_left, y), title, text);
                    y += title_height + 6.0;
                    for (row_index, row) in items.iter().enumerate() {
                        if category {
                            let item_bg = painter.add(Shape::Noop);
                            let top = y;
                            let height =
                                paint_item(row, inner_left + 12.0, inner_right - 12.0, top + 10.0)
                                    + 20.0;
                            painter.set(
                                item_bg,
                                Shape::Rect(egui::epaint::RectShape::new(
                                    Rect::from_min_max(
                                        Pos2::new(inner_left - 1.0, top),
                                        Pos2::new(inner_right + 1.0, top + height + 2.0),
                                    ),
                                    12.0,
                                    white(surface * 0.66),
                                    Stroke::new(1.0, white(surface_border * 0.66)),
                                    StrokeKind::Inside,
                                )),
                            );
                            y += height
                                + 2.0
                                + if row_index + 1 < items.len() {
                                    6.0
                                } else {
                                    0.0
                                };
                        } else {
                            y += paint_item(row, inner_left, inner_right, y);
                        }
                    }
                    y += if category { 11.0 } else { 8.0 };
                    if let Some(card_bg) = card_bg {
                        painter.set(
                            card_bg,
                            Shape::Rect(egui::epaint::RectShape::new(
                                Rect::from_min_max(
                                    Pos2::new(origin.x + 1.0 + padding, group_top),
                                    Pos2::new(origin.x + BASE_WIDTH - 1.0 - padding, y),
                                ),
                                16.0,
                                white(surface * 0.83),
                                Stroke::new(1.0, white(surface_border * 0.83)),
                                StrokeKind::Inside,
                            )),
                        );
                    }
                }
                (BASE_WIDTH, y - origin.y + padding + 1.0)
            }
            OverlayStyle::GroupedLine => {
                // `.overlay-group-line`: TITLE | v1 | v2 ... chunked by the per-category line limit.
                let token_gap = (gap * 0.35).max(4.0);
                let separator = layout(
                    "|",
                    &fonts.line_value,
                    value_color.gamma_multiply(0.6 * 0.95),
                );
                let mut y = origin.y + 1.0 + 8.0;
                let left = origin.x + 1.0 + 10.0;
                let mut widest: f32 = 0.0;
                for (index, (group, items)) in groups.iter().enumerate() {
                    if index > 0 {
                        y += gap;
                    }
                    let critical = items
                        .iter()
                        .any(|row| row.alert == Some(AlertSeverity::Critical));
                    let warning = !critical
                        && items
                            .iter()
                            .any(|row| row.alert == Some(AlertSeverity::Warning));
                    let title_color = if critical {
                        CRITICAL
                    } else if warning {
                        WARNING
                    } else {
                        text
                    };
                    let title = painter.layout_job(title_job(
                        &overlay_group_title(group),
                        &fonts.line_title,
                        title_color,
                    ));
                    let limit = overlay
                        .line_limits
                        .get(*group)
                        .copied()
                        .unwrap_or(8)
                        .clamp(1, 40) as usize;
                    let chunk = items.len().div_ceil(limit).max(1);
                    let line_height =
                        (fonts.line_value.size * 1.3).max(fonts.line_title.size * 1.3);
                    let values_left = left + title.size().x + 8.0 + gap;
                    let title_height = title.size().y;
                    painter.galley(
                        Pos2::new(left, y + (line_height - title_height) / 2.0),
                        title,
                        title_color,
                    );
                    let mut line_y = y;
                    for (line_index, line) in items.chunks(chunk).take(limit).enumerate() {
                        if line_index > 0 {
                            line_y += line_height + 4.0;
                        }
                        let mut x = values_left;
                        for (token_index, row) in line.iter().enumerate() {
                            if token_index > 0 {
                                x += token_gap + 2.0;
                                painter.galley(
                                    Pos2::new(x, line_y + (line_height - separator.size().y) / 2.0),
                                    separator.clone(),
                                    value_color,
                                );
                                x += separator.size().x + 2.0;
                            }
                            let (font, color) = match row.alert {
                                Some(AlertSeverity::Critical) => {
                                    (&fonts.line_value_alert, CRITICAL)
                                }
                                Some(AlertSeverity::Warning) => (&fonts.line_value_alert, WARNING),
                                None => (&fonts.line_value, value_color.gamma_multiply(0.95)),
                            };
                            let galley = layout(&row.value, font, color);
                            let width = galley.size().x;
                            painter.galley(
                                Pos2::new(x, line_y + (line_height - galley.size().y) / 2.0),
                                galley,
                                color,
                            );
                            x += width;
                        }
                        widest = widest.max(x - origin.x);
                    }
                    y = line_y + line_height.max(24.0);
                }
                (
                    (widest + 10.0 + 1.0 + 22.0).max(BASE_WIDTH).min(max_width),
                    y - origin.y + 10.0 + 1.0,
                )
            }
        }
    };

    let rect = Rect::from_min_size(origin, Vec2::new(width, content_height));
    if alpha > 0.0 {
        let fill = background.gamma_multiply(alpha);
        painter.set(
            shell_bg,
            Shape::Rect(egui::epaint::RectShape::filled(
                rect,
                CornerRadius::same(14),
                fill,
            )),
        );
        painter.set(
            content_bg,
            Shape::Rect(egui::epaint::RectShape::new(
                rect,
                14.0,
                fill,
                Stroke::new(1.0, white((alpha * 0.2).min(0.14))),
                StrokeKind::Inside,
            )),
        );
    }
    let _ = Align2::LEFT_TOP;
    rect.size()
}
