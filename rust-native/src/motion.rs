//! Interface animations (Appearance → Animations), ported from the Electron
//! build and the Web Monitor page: speed and intensity presets, the icon
//! "focus" wiggle on hover, settings disclosure reveals, dialog entrances and
//! the Dashboard ↔ Summary card transition.

use eframe::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, Ui, UiBuilder, Vec2, epaint::TextShape,
};

use crate::config::AnimationSettings;

/// Resolved animation preferences for one frame.
#[derive(Clone, Debug)]
pub struct Motion {
    pub settings_dropdowns: bool,
    pub dialogs: bool,
    pub views: bool,
    pub sensor_icons: bool,
    pub settings_icons: bool,
    /// Seconds.
    pub focus: f32,
    pub dialog: f32,
    pub view: f32,
    pub group: f32,
    pub section: f32,
    /// Radians.
    pub focus_rotate: f32,
    pub focus_scale: f32,
    pub view_distance: f32,
    pub view_scale: f32,
    pub dialog_distance: f32,
    pub disclosure_distance: f32,
}

impl Motion {
    pub fn from_settings(settings: &AnimationSettings) -> Self {
        // Same presets as Electron's ANIMATION_SPEED_PRESETS / ANIMATION_INTENSITY_PRESETS.
        let (focus, dialog, view, group, section) = match settings.speed.as_str() {
            "calm" => (0.65, 0.32, 0.44, 0.42, 0.36),
            "lively" => (0.38, 0.18, 0.26, 0.25, 0.22),
            _ => (0.50, 0.24, 0.34, 0.32, 0.28),
        };
        let (rotate, scale, view_distance, view_scale, dialog_distance, disclosure) =
            match settings.intensity.as_str() {
                "gentle" => (-4.0_f32, 1.10, 6.0, 0.992, 12.0, 3.0),
                "expressive" => (-12.0, 1.28, 15.0, 0.976, 28.0, 8.0),
                _ => (-8.0, 1.20, 10.0, 0.985, 20.0, 5.0),
            };
        let on = settings.enabled;
        Self {
            settings_dropdowns: on && settings.settings_dropdowns,
            dialogs: on && settings.dialogs,
            views: on && settings.views,
            sensor_icons: on && settings.sensor_icons,
            settings_icons: on && settings.settings_icons,
            focus,
            dialog,
            view,
            group,
            section,
            focus_rotate: rotate.to_radians(),
            focus_scale: scale,
            view_distance,
            view_scale,
            dialog_distance,
            disclosure_distance: disclosure,
        }
    }
}

impl Default for Motion {
    fn default() -> Self {
        Self::from_settings(&AnimationSettings::default())
    }
}

/// `cubic-bezier(.22, .61, .36, 1)` is close to a cubic ease-out.
pub fn ease_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

fn now(ctx: &egui::Context) -> f64 {
    ctx.input(|input| input.time)
}

/// The icon "focus" keyframes (`sensor-card-icon-focus`): when `hovered` turns
/// on, the icon tilts and grows to 45% of the run, then settles back.
/// Returns (angle in radians, scale).
pub fn focus_pulse(ctx: &egui::Context, id: Id, hovered: bool, motion: &Motion, enabled: bool) -> (f32, f32) {
    let key = id.with("focus-pulse");
    let (was_hovered, start) = ctx.data(|data| data.get_temp::<(bool, f64)>(key)).unwrap_or((false, f64::NEG_INFINITY));
    let time = now(ctx);
    let start = if hovered && !was_hovered && enabled { time } else { start };
    ctx.data_mut(|data| data.insert_temp(key, (hovered, start)));
    if !enabled {
        return (0.0, 1.0);
    }
    let t = ((time - start) as f32 / motion.focus.max(0.05)).max(0.0);
    if t >= 1.0 {
        return (0.0, 1.0);
    }
    ctx.request_repaint();
    let amount = if t < 0.45 { ease_out(t / 0.45) } else { 1.0 - ease_out((t - 0.45) / 0.55) };
    (motion.focus_rotate * amount, 1.0 + (motion.focus_scale - 1.0) * amount)
}

/// Paints a glyph centred on `center`, rotated and scaled about its centre.
pub fn paint_icon(
    painter: &egui::Painter,
    center: Pos2,
    glyph: &str,
    font: FontId,
    color: Color32,
    angle: f32,
    scale: f32,
) -> Rect {
    if angle == 0.0 && scale == 1.0 {
        return painter.text(center, Align2::CENTER_CENTER, glyph, font, color);
    }
    let font = FontId::new(font.size * scale, font.family);
    let galley = painter.layout_no_wrap(glyph.to_owned(), font, color);
    let half = galley.size() / 2.0;
    let rotation = egui::emath::Rot2::from_angle(angle);
    let pos = center - rotation * half;
    let rect = Rect::from_center_size(center, galley.size());
    painter.add(TextShape::new(pos, galley, color).with_angle(angle));
    rect
}

/// Paints a glyph whose left edge sits at `left` (vertically centred on `y`),
/// with the focus animation applied about its centre.
pub fn paint_icon_left(
    painter: &egui::Painter,
    left: Pos2,
    glyph: &str,
    font: FontId,
    color: Color32,
    angle: f32,
    scale: f32,
) -> Rect {
    let width = painter.layout_no_wrap(glyph.to_owned(), font.clone(), color).size().x;
    let size = font.size;
    paint_icon(painter, Pos2::new(left.x + width / 2.0, left.y), glyph, font, color, angle, scale);
    Rect::from_center_size(Pos2::new(left.x + width / 2.0, left.y), Vec2::new(width, size))
}

/// Shows `add_contents` while `open`, revealing and hiding it with a height,
/// fade and slide animation (`.settings-section-content` disclosure).
pub fn reveal(
    ui: &mut Ui,
    id: Id,
    open: bool,
    duration: f32,
    distance: f32,
    animate: bool,
    add_contents: impl FnOnce(&mut Ui),
) {
    let t = ui.ctx().animate_bool_with_time_and_easing(
        id.with("reveal"),
        open,
        if animate { duration } else { 0.0 },
        egui::emath::easing::cubic_out,
    );
    if t <= 0.0 {
        return;
    }
    let height_key = id.with("reveal-height");
    if t >= 1.0 {
        let response = ui.scope(add_contents).response;
        ui.ctx().data_mut(|data| data.insert_temp(height_key, response.rect.height()));
        return;
    }
    let full = ui.ctx().data(|data| data.get_temp::<f32>(height_key)).unwrap_or(240.0);
    let visible = (full * t).max(0.0);
    let top = ui.cursor().min;
    let width = ui.available_width();
    let offset = -(1.0 - t) * distance;
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(top + Vec2::new(0.0, offset), Vec2::new(width, f32::INFINITY)))
            .layout(*ui.layout()),
    );
    child.set_clip_rect(Rect::from_min_size(top, Vec2::new(width, visible)).intersect(ui.clip_rect()));
    child.multiply_opacity(t);
    add_contents(&mut child);
    let measured = child.min_rect().height();
    ui.ctx().data_mut(|data| data.insert_temp(height_key, measured));
    ui.allocate_exact_size(Vec2::new(width, visible), egui::Sense::hover());
}

/// 0 → 1 progress of an entrance that restarts whenever the element was not
/// shown on the previous frame.
pub fn appear(ctx: &egui::Context, id: Id, duration: f32, animate: bool) -> f32 {
    let key = id.with("appear");
    let pass = ctx.cumulative_pass_nr();
    let time = now(ctx);
    let (last_pass, start) = ctx.data(|data| data.get_temp::<(u64, f64)>(key)).unwrap_or((u64::MAX - 1, time));
    let start = if last_pass.wrapping_add(1) < pass || last_pass == u64::MAX - 1 { time } else { start };
    ctx.data_mut(|data| data.insert_temp(key, (pass, start)));
    if !animate {
        return 1.0;
    }
    let t = ((time - start) as f32 / duration.max(0.05)).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    ease_out(t)
}

/// A modal that fades, rises and scales in (`.setup-guide-dialog`).
pub fn modal<R>(
    ctx: &egui::Context,
    id: Id,
    motion: &Motion,
    frame: egui::Frame,
    backdrop: Color32,
    content: impl FnOnce(&mut Ui) -> R,
) -> egui::ModalResponse<R> {
    let t = appear(ctx, id, motion.dialog, motion.dialogs);
    let area = egui::Modal::default_area(id)
        .fade_in(false)
        .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, (1.0 - t) * motion.dialog_distance));
    egui::Modal::new(id)
        .area(area)
        .frame(egui::Frame::NONE)
        .backdrop_color(backdrop.gamma_multiply(t))
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            frame.show(ui, content).inner
        })
}
