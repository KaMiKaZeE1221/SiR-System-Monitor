//! Settings-sidebar widget kit. Every widget mirrors a control from the Electron
//! `styles.css` (switch rows, `.detection-select`, `.test-btn`, `.settings-note` ...).
//! Sizes are CSS pixels; only font sizes follow the dashboard font-size setting,
//! exactly like `calc(Npx * var(--font-scale))` in the original.
#![allow(clippy::too_many_arguments)]

use std::collections::HashMap;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, Vec2,
    text::{LayoutJob, TextFormat},
};

use crate::theme::{Theme, icon};

// ---------------------------------------------------------------------------
// Fonts and colours
// ---------------------------------------------------------------------------

/// `var(--font-scale)`.
pub fn scale(theme: &Theme) -> f32 {
    theme.scale * 1.28
}

/// `--font-weight-regular` (500, or 700 with Bold Text).
pub fn regular(theme: &Theme, css: f32) -> FontId {
    let size = css * scale(theme);
    if theme.bold {
        Theme::fixed_bold(size)
    } else {
        FontId::new(size, egui::FontFamily::Name("regular".into()))
    }
}

/// `--font-weight-medium` (600, or 700 with Bold Text).
pub fn medium(theme: &Theme, css: f32) -> FontId {
    let size = css * scale(theme);
    if theme.bold {
        Theme::fixed_bold(size)
    } else {
        Theme::fixed_semibold(size)
    }
}

/// `--font-weight-bold`.
pub fn bold(theme: &Theme, css: f32) -> FontId {
    Theme::fixed_bold(css * scale(theme))
}

pub fn icon_font(theme: &Theme, css: f32) -> FontId {
    Theme::fixed_icon(css * scale(theme))
}

/// `--text-secondary`.
pub fn secondary(theme: &Theme) -> Color32 {
    theme.label
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

/// Switch rows, colour rows and other "card" controls.
pub fn card_fill(theme: &Theme) -> Color32 {
    if theme.dark {
        Color32::from_rgb(0x0a, 0x0a, 0x0a)
    } else {
        Color32::from_rgb(0xf6, 0xf7, 0xf6)
    }
}

pub fn card_border(theme: &Theme) -> Color32 {
    if theme.dark {
        Color32::from_rgb(0x2c, 0x2c, 0x2c)
    } else {
        theme.outline
    }
}

/// `.detection-select` and inputs.
pub fn field_fill(theme: &Theme) -> Color32 {
    if theme.dark {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

pub fn field_border(theme: &Theme) -> Color32 {
    if theme.dark {
        Color32::from_rgb(0x38, 0x38, 0x38)
    } else {
        theme.input_border
    }
}

/// `.test-btn`.
pub fn button_fill(theme: &Theme) -> Color32 {
    if theme.dark {
        Color32::from_rgb(0x14, 0x14, 0x14)
    } else {
        Color32::from_rgb(0xf3, 0xf4, 0xf3)
    }
}

pub fn button_border(theme: &Theme) -> Color32 {
    if theme.dark {
        Color32::from_rgb(0x39, 0x39, 0x39)
    } else {
        theme.button_border
    }
}

/// Dark text drawn on the green gradient buttons (`#08111f`).
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x08, 0x11, 0x1f);

/// The two stops of the 135° accent gradient used by active and primary buttons.
pub fn accent_stops(theme: &Theme) -> (Color32, Color32) {
    (
        mix(theme.accent_light, Color32::WHITE, 0.24),
        mix(theme.accent, Color32::BLACK, 0.10),
    )
}

// ---------------------------------------------------------------------------
// Painting helpers
// ---------------------------------------------------------------------------

/// A 2×2 texture holding a diagonal gradient; filtered linearly it gives a smooth 135° blend.
fn gradient_texture(ctx: &egui::Context, from: Color32, to: Color32) -> egui::TextureId {
    let key = Id::unique("sir-kit-gradients");
    let cache_key = (from.to_array(), to.to_array());
    if let Some(id) = ctx.data(|data| {
        data.get_temp::<std::sync::Arc<HashMap<([u8; 4], [u8; 4]), TextureHandle>>>(key)
            .and_then(|map| map.get(&cache_key).map(TextureHandle::id))
    }) {
        return id;
    }
    let middle = mix(from, to, 0.5);
    let image = egui::ColorImage::new([2, 2], vec![from, middle, middle, to]);
    let handle = ctx.load_texture(
        format!("kit-gradient-{cache_key:?}"),
        image,
        egui::TextureOptions::LINEAR,
    );
    let id = handle.id();
    ctx.data_mut(|data| {
        let mut map = data
            .get_temp::<std::sync::Arc<HashMap<([u8; 4], [u8; 4]), TextureHandle>>>(key)
            .map(|map| (*map).clone())
            .unwrap_or_default();
        map.insert(cache_key, handle);
        data.insert_temp(key, std::sync::Arc::new(map));
    });
    id
}

/// A square-cornered rectangle fading from `left` to `right` (a CSS `linear-gradient(90deg, ...)`).
pub fn horizontal_fade(rect: Rect, left: Color32, right: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

/// Rounded rectangle filled with a diagonal gradient.
pub fn paint_gradient(
    ui: &Ui,
    rect: Rect,
    radius: f32,
    from: Color32,
    to: Color32,
    stroke: Stroke,
) {
    let texture = gradient_texture(ui.ctx(), from, to);
    let uv = Rect::from_min_max(Pos2::new(0.25, 0.25), Pos2::new(0.75, 0.75));
    // A textured mesh cannot also carry an untextured stroke, so paint them separately.
    ui.painter().add(
        egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(texture, uv),
    );
    if stroke.width > 0.0 {
        ui.painter()
            .rect_stroke(rect, radius, stroke, StrokeKind::Inside);
    }
}

/// Text laid out with a CSS-style line height and an optional wrap width.
pub fn text_job(
    text: &str,
    font: FontId,
    color: Color32,
    line_height: f32,
    wrap: f32,
) -> LayoutJob {
    let size = font.size;
    let mut job = LayoutJob::default();
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font,
            color,
            line_height: Some((size * line_height).round()),
            valign: Align::Center,
            ..Default::default()
        },
    );
    job.wrap.max_width = wrap;
    job
}

fn galley(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    wrap: f32,
) -> std::sync::Arc<egui::Galley> {
    ui.painter()
        .layout_job(text_job(text, font, color, 1.35, wrap))
}

// ---------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------

/// `.settings-note`: secondary text, 11px, line-height 1.4.
pub fn note(ui: &mut Ui, theme: &Theme, text: &str) {
    note_colored(ui, theme, text, secondary(theme));
}

pub fn note_colored(ui: &mut Ui, theme: &Theme, text: &str, color: Color32) {
    let width = ui.available_width();
    let job = text_job(text, regular(theme, 11.0), color, 1.4, width - 4.0);
    ui.add(egui::Label::new(job).wrap());
}

/// Small bold caption above a field (`.settings-field-stack > span`).
pub fn caption(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(bold(theme, 10.0))
            .color(secondary(theme)),
    );
}

// ---------------------------------------------------------------------------
// Switches
// ---------------------------------------------------------------------------

/// The 34×19 switch from the Electron settings rows.
pub fn paint_switch(ui: &Ui, theme: &Theme, rect: Rect, on: bool, t: f32) {
    let painter = ui.painter();
    let off_fill = if theme.dark {
        Color32::from_rgb(0x05, 0x05, 0x05)
    } else {
        Color32::from_rgb(0xe4, 0xe6, 0xe5)
    };
    let on_fill = mix(theme.accent, Color32::BLACK, 0.18);
    let off_border = if theme.dark {
        Color32::from_rgb(0x4a, 0x4a, 0x4a)
    } else {
        theme.outline
    };
    let fill = mix(off_fill, on_fill, t);
    let border = mix(off_border, theme.accent, t);
    painter.rect(
        rect,
        rect.height() / 2.0,
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let knob_off = mix(secondary(theme), Color32::WHITE, 0.18);
    let knob = mix(knob_off, Color32::WHITE, t);
    let x = egui::lerp(
        (rect.left() + 2.0 + 6.5)..=(rect.left() + 2.0 + 6.5 + 15.0),
        t,
    );
    painter.circle_filled(Pos2::new(x, rect.center().y), 6.5, knob);
    let _ = on;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CardStyle {
    Plain,
    /// `.animation-master-row`: accent border and tint.
    Highlight,
}

/// A label + switch "card" (`.settings-switch-row`, `.settings-switch-grid .checkbox-label`).
/// `height` lets a grid give every card in a row the same height.
pub fn paint_switch_card(
    ui: &mut Ui,
    theme: &Theme,
    rect: Rect,
    label: &str,
    on: &mut bool,
    enabled: bool,
    style: CardStyle,
    id: Id,
) -> Response {
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let (mut fill, mut border) = (card_fill(theme), card_border(theme));
        if style == CardStyle::Highlight {
            fill = mix(card_fill(theme), theme.accent, 0.09);
            border = mix(card_border(theme), theme.accent, 0.32);
        }
        if hovered {
            fill = mix(fill, theme.accent, 0.08);
            border = mix(theme.accent, Color32::WHITE, 0.45);
        }
        let alpha = if enabled { 1.0 } else { 0.48 };
        ui.painter().rect(
            rect,
            9.0,
            fill.gamma_multiply(alpha),
            Stroke::new(1.0, border.gamma_multiply(alpha)),
            StrokeKind::Inside,
        );
        let text_width = rect.width() - 18.0 - 34.0 - 9.0;
        let text_color = if enabled {
            theme.text
        } else {
            theme.text.gamma_multiply(0.48)
        };
        let galley = galley(ui, label, medium(theme, 12.0), text_color, text_width);
        ui.painter().galley(
            Pos2::new(rect.left() + 9.0, rect.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
        let switch = Rect::from_min_size(
            Pos2::new(rect.right() - 9.0 - 34.0, rect.center().y - 9.5),
            Vec2::new(34.0, 19.0),
        );
        let t = ui.ctx().animate_bool_with_time(id.with("t"), *on, 0.18);
        if enabled {
            paint_switch(ui, theme, switch, *on, t);
        } else {
            ui.scope(|ui| {
                ui.set_opacity(0.48);
                paint_switch(ui, theme, switch, *on, t);
            });
        }
    }
    response.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

fn switch_card_height(ui: &Ui, theme: &Theme, label: &str, width: f32) -> f32 {
    let text_width = width - 18.0 - 34.0 - 9.0;
    let galley = galley(ui, label, medium(theme, 12.0), theme.text, text_width);
    (galley.size().y + 16.0).max(40.0).round()
}

/// Full-width switch row. Returns true when toggled.
pub fn switch_row(ui: &mut Ui, theme: &Theme, label: &str, on: &mut bool) -> bool {
    switch_row_styled(ui, theme, label, on, true, CardStyle::Plain)
}

pub fn switch_row_styled(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    on: &mut bool,
    enabled: bool,
    style: CardStyle,
) -> bool {
    let width = ui.available_width();
    let height = switch_card_height(ui, theme, label, width);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let id = ui.scope_id().with(("switch-row", label));
    paint_switch_card(ui, theme, rect, label, on, enabled, style, id).changed()
}

/// Number of grid columns for `repeat(auto-fit, minmax(min, 1fr))`.
pub fn columns(width: f32, min: f32, gap: f32) -> usize {
    (((width + gap) / (min + gap)).floor() as usize).max(1)
}

/// `.settings-switch-grid`: cards in auto-fit columns. Returns the index that was toggled.
pub fn switch_grid(
    ui: &mut Ui,
    theme: &Theme,
    min_column: f32,
    items: &mut [(&str, &mut bool)],
    enabled: bool,
) -> Option<usize> {
    let gap = 7.0;
    let width = ui.available_width();
    let count = columns(width, min_column, gap).min(items.len().max(1));
    let column_width = ((width - gap * (count as f32 - 1.0)) / count as f32).floor();
    let mut toggled = None;
    let base = ui.scope_id().with((
        "switch-grid",
        items.first().map(|(label, _)| *label).unwrap_or(""),
    ));
    let previous = ui.spacing().item_spacing.y;
    for (row, chunk) in items.chunks_mut(count).enumerate() {
        let height = chunk
            .iter()
            .map(|(label, _)| switch_card_height(ui, theme, label, column_width))
            .fold(40.0, f32::max);
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        for (column, (label, on)) in chunk.iter_mut().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(
                    row_rect.left() + column as f32 * (column_width + gap),
                    row_rect.top(),
                ),
                Vec2::new(column_width, height),
            );
            if paint_switch_card(
                ui,
                theme,
                rect,
                label,
                on,
                enabled,
                CardStyle::Plain,
                base.with((row, column)),
            )
            .changed()
            {
                toggled = Some(row * count + column);
            }
        }
        ui.add_space(gap - previous);
    }
    ui.add_space(previous - gap);
    toggled
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Normal,
    Primary,
    Danger,
}

/// `.test-btn` drawn into `rect`.
pub fn paint_button(
    ui: &mut Ui,
    theme: &Theme,
    rect: Rect,
    glyph: &str,
    label: &str,
    kind: ButtonKind,
    enabled: bool,
    id: Id,
) -> Response {
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let alpha = if enabled { 1.0 } else { 0.5 };
        let text_color = match kind {
            ButtonKind::Primary => ON_ACCENT,
            ButtonKind::Danger => Color32::from_rgb(0xff, 0x8c, 0x8c),
            ButtonKind::Normal => theme.text,
        };
        match kind {
            ButtonKind::Primary => {
                let (from, to) = accent_stops(theme);
                let (from, to) = if hovered {
                    (
                        mix(from, Color32::WHITE, 0.06),
                        mix(to, Color32::WHITE, 0.06),
                    )
                } else {
                    (from, to)
                };
                paint_gradient(
                    ui,
                    rect,
                    8.0,
                    from.gamma_multiply(alpha),
                    to.gamma_multiply(alpha),
                    Stroke::NONE,
                );
            }
            ButtonKind::Danger => {
                let fill = mix(
                    field_fill(theme),
                    Color32::from_rgb(0xff, 0x35, 0x35),
                    if hovered { 0.14 } else { 0.07 },
                );
                let border = mix(
                    button_border(theme),
                    Color32::from_rgb(0xff, 0x4d, 0x4d),
                    0.38,
                );
                ui.painter().rect(
                    rect,
                    8.0,
                    fill,
                    Stroke::new(1.0, border),
                    StrokeKind::Inside,
                );
            }
            ButtonKind::Normal => {
                let fill = if hovered {
                    mix(button_fill(theme), theme.accent, 0.10)
                } else {
                    button_fill(theme)
                };
                let border = if hovered {
                    mix(button_border(theme), theme.accent, 0.52)
                } else {
                    button_border(theme)
                };
                ui.painter().rect(
                    rect,
                    8.0,
                    fill.gamma_multiply(alpha),
                    Stroke::new(1.0, border.gamma_multiply(alpha)),
                    StrokeKind::Inside,
                );
            }
        }
        let font = medium(theme, 12.0);
        let color = text_color.gamma_multiply(alpha);
        let label_galley = galley(ui, label, font, color, rect.width() - 16.0);
        let icon_galley = (!glyph.is_empty()).then(|| {
            ui.painter()
                .layout_no_wrap(glyph.to_owned(), icon_font(theme, 12.0), color)
        });
        let icon_width = icon_galley
            .as_ref()
            .map(|galley| galley.size().x)
            .unwrap_or(0.0);
        let total = icon_width + label_galley.size().x;
        let mut x = rect.center().x - total / 2.0;
        if let Some(icon_galley) = icon_galley {
            ui.painter().galley(
                Pos2::new(x, rect.center().y - icon_galley.size().y / 2.0),
                icon_galley,
                color,
            );
            x += icon_width;
        }
        ui.painter().galley(
            Pos2::new(x, rect.center().y - label_galley.size().y / 2.0),
            label_galley,
            color,
        );
    }
    response.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
}

fn button_height(ui: &Ui, theme: &Theme, label: &str, width: f32) -> f32 {
    let galley = galley(ui, label, medium(theme, 12.0), theme.text, width - 16.0);
    (galley.size().y + 18.0).max(39.0).round()
}

/// Content-width `.test-btn` (dialog footers): the label plus 18 px padding each side.
pub fn button_auto(ui: &mut Ui, theme: &Theme, label: &str, kind: ButtonKind) -> Response {
    let text = galley(ui, label, medium(theme, 12.0), theme.text, f32::INFINITY)
        .size()
        .x;
    let width = (text + 36.0).ceil().max(90.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 39.0), Sense::hover());
    let id = ui.scope_id().with(("kit-button-auto", label));
    paint_button(ui, theme, rect, "", label, kind, true, id)
}

/// Full-width `.test-btn`.
pub fn button(ui: &mut Ui, theme: &Theme, glyph: &str, label: &str, kind: ButtonKind) -> Response {
    button_enabled(ui, theme, glyph, label, kind, true)
}

pub fn button_enabled(
    ui: &mut Ui,
    theme: &Theme,
    glyph: &str,
    label: &str,
    kind: ButtonKind,
    enabled: bool,
) -> Response {
    let width = ui.available_width();
    let height = button_height(ui, theme, label, width);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let id = ui.scope_id().with(("kit-button", label));
    paint_button(ui, theme, rect, glyph, label, kind, enabled, id)
}

/// `.web-monitor-actions.action-grid-two`: two buttons side by side. Returns (left, right).
pub fn button_pair(
    ui: &mut Ui,
    theme: &Theme,
    left: (&str, &str, ButtonKind, bool),
    right: (&str, &str, ButtonKind, bool),
) -> (Response, Response) {
    let gap = 8.0;
    let width = ui.available_width();
    let column = ((width - gap) / 2.0).floor();
    let height =
        button_height(ui, theme, left.1, column).max(button_height(ui, theme, right.1, column));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let left_rect = Rect::from_min_size(rect.min, Vec2::new(column, height));
    let right_rect = Rect::from_min_size(
        Pos2::new(rect.right() - column, rect.top()),
        Vec2::new(column, height),
    );
    let base = ui.scope_id().with(("button-pair", left.1, right.1));
    let a = paint_button(
        ui,
        theme,
        left_rect,
        left.0,
        left.1,
        left.2,
        left.3,
        base.with(0),
    );
    let b = paint_button(
        ui,
        theme,
        right_rect,
        right.0,
        right.1,
        right.2,
        right.3,
        base.with(1),
    );
    (a, b)
}

/// Choice buttons (`.appearance-mode-btn`, `.theme-btn`, `.style-btn`) in `count` columns.
/// `dots` gives a glowing swatch per option (theme buttons); `glyphs` an icon per option.
pub struct Choice<'a> {
    pub value: &'a str,
    pub label: &'a str,
    pub glyph: &'a str,
    pub dot: Option<Color32>,
}

pub fn choice_grid(
    ui: &mut Ui,
    theme: &Theme,
    count: usize,
    min_height: f32,
    font_css: f32,
    choices: &[Choice<'_>],
    current: &mut String,
) -> bool {
    let gap = 8.0;
    let width = ui.available_width();
    let column_width = ((width - gap * (count as f32 - 1.0)) / count as f32).floor();
    let font = medium(theme, font_css);
    let mut changed = false;
    let base = ui.scope_id().with((
        "choice-grid",
        choices.first().map(|choice| choice.value).unwrap_or(""),
    ));
    for (row, chunk) in choices.chunks(count).enumerate() {
        let height = chunk
            .iter()
            .map(|choice| {
                let extra = if choice.glyph.is_empty() && choice.dot.is_none() {
                    0.0
                } else {
                    24.0
                };
                (galley(
                    ui,
                    choice.label,
                    font.clone(),
                    theme.text,
                    column_width - 14.0 - extra,
                )
                .size()
                .y + 16.0)
                    .max(min_height)
            })
            .fold(min_height, f32::max)
            .round();
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        for (column, choice) in chunk.iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(
                    row_rect.left() + column as f32 * (column_width + gap),
                    row_rect.top(),
                ),
                Vec2::new(column_width, height),
            );
            let response = ui.interact(rect, base.with((row, column)), Sense::click());
            let active = *current == choice.value;
            let hovered = response.hovered();
            let text_color = if active { ON_ACCENT } else { theme.text };
            if active {
                let (from, to) = accent_stops(theme);
                paint_gradient(
                    ui,
                    rect,
                    9.0,
                    from,
                    to,
                    Stroke::new(1.0, mix(theme.accent_light, Color32::WHITE, 0.28)),
                );
            } else {
                let fill = if hovered {
                    mix(button_fill(theme), theme.accent, 0.12)
                } else if theme.dark {
                    Color32::from_rgb(0x16, 0x16, 0x16)
                } else {
                    button_fill(theme)
                };
                let border = if hovered {
                    mix(theme.accent, Color32::WHITE, 0.28)
                } else {
                    if theme.dark {
                        Color32::from_rgb(0x3c, 0x3c, 0x3c)
                    } else {
                        theme.button_border
                    }
                };
                ui.painter().rect(
                    rect,
                    9.0,
                    fill,
                    Stroke::new(1.0, border),
                    StrokeKind::Inside,
                );
            }
            let has_lead = !choice.glyph.is_empty() || choice.dot.is_some();
            let label_galley = ui.painter().layout_job({
                let mut job = text_job(
                    choice.label,
                    font.clone(),
                    text_color,
                    1.15,
                    column_width - 14.0 - if has_lead { 24.0 } else { 0.0 },
                );
                job.halign = Align::Center;
                job
            });
            let lead_width = if has_lead {
                if choice.dot.is_some() {
                    9.0 + 7.0
                } else {
                    14.0 * scale(theme) + 7.0
                }
            } else {
                0.0
            };
            let total = lead_width + label_galley.size().x;
            let mut x = rect.center().x - total / 2.0;
            if let Some(dot) = choice.dot {
                ui.painter().circle_filled(
                    Pos2::new(x + 4.5, rect.center().y),
                    7.0,
                    dot.gamma_multiply(0.18),
                );
                ui.painter()
                    .circle_filled(Pos2::new(x + 4.5, rect.center().y), 4.5, dot);
                x += lead_width;
            } else if !choice.glyph.is_empty() {
                ui.painter().text(
                    Pos2::new(x, rect.center().y),
                    Align2::LEFT_CENTER,
                    choice.glyph,
                    icon_font(theme, 12.0),
                    text_color,
                );
                x += lead_width;
            }
            // `halign: Center` lays the galley out around x = 0, so offset by half its width.
            ui.painter().galley(
                Pos2::new(
                    x + label_galley.size().x / 2.0,
                    rect.center().y - label_galley.size().y / 2.0,
                ),
                label_galley,
                text_color,
            );
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
                && !active
            {
                *current = choice.value.to_owned();
                changed = true;
            }
        }
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
    ui.add_space(ui.spacing().item_spacing.y - gap);
    changed
}

// ---------------------------------------------------------------------------
// Fields
// ---------------------------------------------------------------------------

fn paint_field_frame(ui: &Ui, theme: &Theme, rect: Rect, focused: bool, hovered: bool) {
    let border = if focused {
        theme.accent
    } else if hovered {
        mix(theme.accent_light, Color32::WHITE, 0.3)
    } else {
        field_border(theme)
    };
    ui.painter().rect(
        rect,
        8.0,
        field_fill(theme),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    if focused {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            9.5,
            Stroke::new(3.0, theme.accent.gamma_multiply(0.16)),
            StrokeKind::Outside,
        );
    }
}

pub fn field_height(theme: &Theme) -> f32 {
    (12.0 * scale(theme) * 1.35 + 18.0).max(39.0).round()
}

/// `.detection-select` text input of the given width.
pub fn text_input(
    ui: &mut Ui,
    theme: &Theme,
    text: &mut String,
    placeholder: &str,
    width: f32,
) -> Response {
    text_input_ex(ui, theme, text, placeholder, width, false)
}

pub fn text_input_ex(
    ui: &mut Ui,
    theme: &Theme,
    text: &mut String,
    placeholder: &str,
    width: f32,
    password: bool,
) -> Response {
    text_input_styled(
        ui,
        theme,
        text,
        placeholder,
        width,
        password,
        FieldStyle::Normal,
    )
}

/// Visual variants of the text field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FieldStyle {
    /// `.detection-select`: black field, left-aligned text.
    Normal,
    /// Fan-card offset field: black field, centred value.
    Centered,
    /// Curve point inputs: small grey browser-default number field.
    Compact,
}

pub fn text_input_styled(
    ui: &mut Ui,
    theme: &Theme,
    text: &mut String,
    placeholder: &str,
    width: f32,
    password: bool,
    style: FieldStyle,
) -> Response {
    let compact = style == FieldStyle::Compact;
    let height = if compact { 20.0 } else { field_height(theme) };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let font = if compact {
        bold(theme, 10.5)
    } else {
        regular(theme, 12.0)
    };
    let inner = rect.shrink2(Vec2::new(if compact { 3.0 } else { 11.0 }, 0.0));
    let align = if style == FieldStyle::Centered {
        egui::Align2::CENTER_CENTER
    } else {
        egui::Align2::LEFT_CENTER
    };
    let edit = egui::TextEdit::singleline(text)
        .frame(egui::Frame::NONE)
        .font(font.clone())
        .text_color(theme.text)
        .password(password)
        .hint_text(
            egui::RichText::new(placeholder)
                .font(font)
                .color(secondary(theme).gamma_multiply(0.75)),
        )
        .align(align)
        .margin(egui::Margin::ZERO)
        .desired_width(inner.width());
    // Paint the frame first so the editor draws on top of it.
    let frame_index = ui.painter().add(egui::Shape::Noop);
    // A child Ui keeps the parent cursor where `allocate_exact_size` left it, so a
    // following widget in a horizontal row keeps its gap.
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    // Keep the editor no taller than the field so its text stays centred.
    child.spacing_mut().interact_size.y = inner.height().min(child.spacing().interact_size.y);
    let response = child.add(edit);
    let border = if response.has_focus() {
        theme.accent
    } else if response.hovered() {
        mix(theme.accent_light, Color32::WHITE, 0.3)
    } else {
        field_border(theme)
    };
    let (radius, fill, border) = if compact {
        let fill = if theme.dark {
            Color32::from_rgb(0x3b, 0x3b, 0x3b)
        } else {
            Color32::WHITE
        };
        (
            2.0,
            fill,
            if response.has_focus() {
                theme.accent
            } else {
                Color32::from_gray(if theme.dark { 0x85 } else { 0x76 })
            },
        )
    } else {
        (8.0, field_fill(theme), border)
    };
    ui.painter().set(
        frame_index,
        egui::epaint::RectShape::new(
            rect,
            radius,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        ),
    );
    response
}

/// Number input that keeps the typed text while focused and clamps on commit.
pub fn number_input(
    ui: &mut Ui,
    theme: &Theme,
    id: Id,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    decimals: usize,
    placeholder: &str,
    width: f32,
) -> bool {
    number_input_styled(
        ui,
        theme,
        id,
        value,
        range,
        decimals,
        placeholder,
        width,
        FieldStyle::Normal,
    )
}

/// `number_input` with a field style. Decimals are a maximum: trailing zeros are
/// dropped the way a browser `<input type=number>` shows `0.5` and `20`.
pub fn number_input_styled(
    ui: &mut Ui,
    theme: &Theme,
    id: Id,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    decimals: usize,
    placeholder: &str,
    width: f32,
    style: FieldStyle,
) -> bool {
    let buffer_id = id.with("buffer");
    let format = |value: f64| {
        if decimals == 0 {
            format!("{value:.0}")
        } else {
            let text = format!("{value:.decimals$}");
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        }
    };
    let mut text = ui
        .data(|data| data.get_temp::<String>(buffer_id))
        .unwrap_or_else(|| {
            if value.is_nan() {
                String::new()
            } else {
                format(*value)
            }
        });
    let response = ui
        .push_id(id, |ui| {
            text_input_styled(ui, theme, &mut text, placeholder, width, false, style)
        })
        .inner;
    let mut changed = false;
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(buffer_id, text.clone()));
    } else {
        ui.data_mut(|data| data.remove::<String>(buffer_id));
    }
    if response.lost_focus()
        && let Ok(parsed) = text.trim().parse::<f64>()
    {
        let clamped = parsed.clamp(*range.start(), *range.end());
        if (clamped - *value).abs() > f64::EPSILON || value.is_nan() {
            *value = clamped;
            changed = true;
        }
    }
    changed
}

/// `.detection-select` drop-down. Returns true when the selection changed.
/// Start an option label with this to show a green tick beside it.
pub const TICK_PREFIX: &str = "\u{F633} ";

/// Paints an option label, drawing a leading [TICK_PREFIX] in the accent color.
fn paint_option_label(ui: &Ui, theme: &Theme, pos: Pos2, label: &str, font: &FontId, color: Color32) {
    let painter = ui.painter();
    match label.strip_prefix(TICK_PREFIX) {
        Some(rest) => {
            let tick = painter.text(pos, Align2::LEFT_CENTER, icon::CHECK_LG, font.clone(), theme.accent_light);
            painter.text(Pos2::new(tick.right() + 6.0, pos.y), Align2::LEFT_CENTER, rest, font.clone(), color);
        }
        None => {
            painter.text(pos, Align2::LEFT_CENTER, label, font.clone(), color);
        }
    }
}

pub fn select(
    ui: &mut Ui,
    theme: &Theme,
    id: impl std::hash::Hash + std::fmt::Debug,
    width: f32,
    options: &[(String, String)],
    current: &mut String,
) -> bool {
    select_enabled(ui, theme, id, width, options, current, true)
}

pub fn select_enabled(
    ui: &mut Ui,
    theme: &Theme,
    id: impl std::hash::Hash + std::fmt::Debug,
    width: f32,
    options: &[(String, String)],
    current: &mut String,
    enabled: bool,
) -> bool {
    let height = field_height(theme);
    let id = ui.scope_id().with(("kit-select", id));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let selected = options
        .iter()
        .find(|(value, _)| value == current)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| {
            options
                .first()
                .filter(|_| current.is_empty())
                .map(|(_, label)| label.clone())
                .unwrap_or_else(|| current.clone())
        });
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    paint_field_frame(ui, theme, rect, open, enabled && response.hovered());
    let color = if enabled {
        theme.text
    } else {
        theme.text.gamma_multiply(0.45)
    };
    let font = regular(theme, 12.0);
    let galley = ui
        .painter()
        .layout(selected, font.clone(), color, f32::INFINITY);
    let clip = rect.shrink2(Vec2::new(11.0, 0.0));
    ui.painter().with_clip_rect(clip).galley(
        Pos2::new(clip.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    if !enabled {
        ui.painter()
            .rect_filled(rect, 8.0, Color32::from_black_alpha(70));
    }
    let mut changed = false;
    if enabled {
        let popup_frame = egui::Frame::new()
            .fill(if theme.dark {
                Color32::from_rgb(0x11, 0x11, 0x11)
            } else {
                Color32::WHITE
            })
            .stroke(Stroke::new(1.0, field_border(theme)))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(4));
        let popup_id = egui::Popup::default_response_id(&response);
        egui::Popup::menu(&response)
            .width(width)
            .frame(egui::Frame::NONE)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                // Menus & dialogs animation: the list fades and slides open.
                let t = crate::motion::appear(ui.ctx(), popup_id, theme.motion.dialog, theme.motion.dialogs);
                ui.multiply_opacity(t);
                ui.add_space(-(1.0 - t) * theme.motion.disclosure_distance);
                popup_frame.show(ui, |ui| {
                ui.set_min_width(width - 8.0);
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (value, label) in options {
                            let item_height = (font.size * 1.35 + 12.0).round();
                            let (item, item_response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), item_height),
                                Sense::click(),
                            );
                            let selected = value == current;
                            if item_response.hovered() || selected {
                                ui.painter().rect_filled(
                                    item,
                                    5.0,
                                    if item_response.hovered() {
                                        theme.accent.gamma_multiply(0.55)
                                    } else {
                                        theme.accent.gamma_multiply(0.22)
                                    },
                                );
                            }
                            paint_option_label(
                                ui,
                                theme,
                                Pos2::new(item.left() + 9.0, item.center().y),
                                label,
                                &font,
                                theme.text,
                            );
                            if item_response.clicked() && !selected {
                                *current = value.clone();
                                changed = true;
                            }
                        }
                    });
                });
            });
    }
    response.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    });
    changed
}

/// Two equal columns (`.settings-field-grid`).
pub fn two_columns<R>(
    ui: &mut Ui,
    gap: f32,
    mut left: impl FnMut(&mut Ui, f32) -> R,
    mut right: impl FnMut(&mut Ui, f32) -> R,
) -> (R, R) {
    let width = ui.available_width();
    let column = ((width - gap) / 2.0).floor();
    let mut results = (None, None);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        results.0 = Some(
            ui.vertical(|ui| {
                ui.set_width(column);
                left(ui, column)
            })
            .inner,
        );
        results.1 = Some(
            ui.vertical(|ui| {
                ui.set_width(column);
                right(ui, column)
            })
            .inner,
        );
    });
    (
        results.0.expect("left column"),
        results.1.expect("right column"),
    )
}

// ---------------------------------------------------------------------------
// Sliders and colour rows
// ---------------------------------------------------------------------------

/// `.refresh-slider`: 6px track, 16px accent thumb.
pub fn slider(
    ui: &mut Ui,
    theme: &Theme,
    id: Id,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    track: f32,
    thumb: f32,
    ring: bool,
) -> Response {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, thumb.max(18.0)), Sense::hover());
    let mut response = ui.interact(rect, id, Sense::click_and_drag());
    let (min, max) = (*range.start(), *range.end());
    let usable = rect.shrink2(Vec2::new(thumb / 2.0, 0.0));
    if (response.dragged() || response.clicked())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let t = ((pointer.x - usable.left()) / usable.width()).clamp(0.0, 1.0) as f64;
        let raw = min + t * (max - min);
        let stepped = ((raw - min) / step).round() * step + min;
        let next = stepped.clamp(min, max);
        if (next - *value).abs() > f64::EPSILON {
            *value = next;
            response.mark_changed();
        }
    }
    let t = ((*value - min) / (max - min)).clamp(0.0, 1.0) as f32;
    let track_rect = Rect::from_center_size(rect.center(), Vec2::new(width, track));
    let track_fill = if theme.dark {
        Color32::from_rgb(0x2a, 0x2a, 0x2a)
    } else {
        Color32::from_rgb(0xd6, 0xda, 0xd8)
    };
    ui.painter()
        .rect_filled(track_rect, track / 2.0, track_fill);
    let center = Pos2::new(usable.left() + usable.width() * t, rect.center().y);
    if ring {
        ui.painter()
            .circle_filled(center, thumb / 2.0 + 3.0, theme.accent.gamma_multiply(0.14));
        ui.painter().circle(
            center,
            thumb / 2.0,
            theme.accent,
            Stroke::new(2.0, mix(theme.accent_light, Color32::WHITE, 0.24)),
        );
    } else {
        ui.painter()
            .circle_filled(center, thumb / 2.0, theme.accent);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A colour swatch row (`.color-picker-row`). Returns true when the colour changed.
pub fn paint_color_card(
    ui: &mut Ui,
    theme: &Theme,
    rect: Rect,
    label: &str,
    color: &mut [u8; 3],
    id: Id,
) -> bool {
    ui.painter().rect(
        rect,
        8.0,
        card_fill(theme),
        Stroke::new(1.0, card_border(theme)),
        StrokeKind::Inside,
    );
    let swatch_size = Vec2::new(34.0, 24.0);
    let text_width = rect.width() - 18.0 - swatch_size.x - 14.0;
    // Single words are clipped like the Electron label (`Backgroun|`); phrases wrap.
    let galley = if label.contains(' ') {
        galley(ui, label, medium(theme, 12.0), theme.text, text_width)
    } else {
        ui.painter()
            .layout_no_wrap(label.to_owned(), medium(theme, 12.0), theme.text)
    };
    let text_clip = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.left() + 9.0 + text_width + 4.0, rect.bottom()),
    );
    ui.painter().with_clip_rect(text_clip).galley(
        Pos2::new(rect.left() + 9.0, rect.center().y - galley.size().y / 2.0),
        galley,
        theme.text,
    );
    let swatch = Rect::from_min_size(
        Pos2::new(
            rect.right() - 9.0 - swatch_size.x,
            rect.center().y - swatch_size.y / 2.0,
        ),
        swatch_size,
    );
    let mut changed = false;
    let mut builder = ui.new_child(egui::UiBuilder::new().max_rect(swatch).id_salt(id));
    builder.spacing_mut().interact_size = swatch_size;
    let mut value = Color32::from_rgb(color[0], color[1], color[2]);
    let response = egui::widgets::color_picker::color_edit_button_srgba(
        &mut builder,
        &mut value,
        egui::color_picker::Alpha::Opaque,
    );
    if response.changed() {
        *color = [value.r(), value.g(), value.b()];
        changed = true;
    }
    // The native colour input draws a light frame around its swatch.
    ui.painter().rect_stroke(
        swatch,
        4.0,
        Stroke::new(
            1.0,
            Color32::from_gray(if theme.dark { 0x76 } else { 0x99 }),
        ),
        StrokeKind::Inside,
    );
    changed
}

pub fn color_card_height(ui: &Ui, theme: &Theme, label: &str, width: f32) -> f32 {
    if !label.contains(' ') {
        return 39.0;
    }
    let text_width = width - 18.0 - 34.0 - 14.0;
    (galley(ui, label, regular(theme, 12.0), theme.text, text_width)
        .size()
        .y
        + 14.0)
        .max(39.0)
        .round()
}

/// `.color-custom-grid`: colour rows in auto-fit columns.
pub fn color_grid(
    ui: &mut Ui,
    theme: &Theme,
    min_column: f32,
    gap: f32,
    items: &mut [(&str, &mut [u8; 3])],
) -> bool {
    let width = ui.available_width();
    let count = columns(width, min_column, gap).min(items.len().max(1));
    let column_width = ((width - gap * (count as f32 - 1.0)) / count as f32).floor();
    let mut changed = false;
    let base = ui.scope_id().with((
        "color-grid",
        items.first().map(|(label, _)| *label).unwrap_or(""),
    ));
    let previous = ui.spacing().item_spacing.y;
    for (row, chunk) in items.chunks_mut(count).enumerate() {
        let height = chunk
            .iter()
            .map(|(label, _)| color_card_height(ui, theme, label, column_width))
            .fold(39.0, f32::max);
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        for (column, (label, color)) in chunk.iter_mut().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(
                    row_rect.left() + column as f32 * (column_width + gap),
                    row_rect.top(),
                ),
                Vec2::new(column_width, height),
            );
            changed |= paint_color_card(ui, theme, rect, label, color, base.with((row, column)));
        }
        ui.add_space(gap - previous);
    }
    ui.add_space(previous - gap);
    changed
}

/// Icon + bold title + small subtitle (`.overlay-cluster-title`).
pub fn cluster_title(ui: &mut Ui, theme: &Theme, glyph: &str, title: &str, subtitle: &str) {
    let width = ui.available_width();
    let title_galley = galley(ui, title, bold(theme, 12.0), theme.text, width - 39.0);
    let subtitle_galley = galley(
        ui,
        subtitle,
        regular(theme, 9.5),
        secondary(theme),
        width - 39.0,
    );
    let height = (title_galley.size().y + subtitle_galley.size().y + 1.0).max(30.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - 15.0),
        Vec2::splat(30.0),
    );
    ui.painter()
        .rect_filled(icon_rect, 8.0, theme.accent.gamma_multiply(0.10));
    ui.painter().text(
        icon_rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        icon_font(theme, 12.0),
        theme.accent_light,
    );
    let text_top = rect.center().y - (title_galley.size().y + subtitle_galley.size().y + 1.0) / 2.0;
    let x = rect.left() + 39.0;
    let title_height = title_galley.size().y;
    ui.painter()
        .galley(Pos2::new(x, text_top), title_galley, theme.text);
    ui.painter().galley(
        Pos2::new(x, text_top + title_height + 1.0),
        subtitle_galley,
        secondary(theme),
    );
}

/// Thin separator line used between overlay clusters.
pub fn separator(ui: &mut Ui, theme: &Theme) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, card_border(theme).gamma_multiply(0.9)),
    );
}
