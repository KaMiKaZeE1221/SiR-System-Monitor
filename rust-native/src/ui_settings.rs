//! The left "Control Panel" settings sidebar. Every section mirrors the markup in the
//! Electron `index.html` (same labels, notes, control types and order).
#![allow(clippy::too_many_arguments)]

use eframe::egui::{
    self, Align2, Color32, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use serde_json::{Value, json};

use crate::{
    Action, Dialog, NativeMonitorApp, bridge,
    config::{
        AlertCondition, AlertRule, AlertSeverity, OVERLAY_CATEGORIES, OVERLAY_FONT_STEPS,
        OverlayCorner, OverlayStyle, Palette, Settings, THEMES,
    },
    kit::{self, ButtonKind, CardStyle, Choice},
    platform,
    theme::{self, FONT_FAMILIES, FONT_SIZES, STYLES, Theme, icon},
};

const GROUPS: &[(&str, &str, &str)] = &[
    (
        "Appearance",
        icon::PALETTE2,
        "Theme, typography, dashboard layout and overlay",
    ),
    (
        "Monitoring",
        icon::ACTIVITY,
        "Sources, sensor visibility, ordering and alerts",
    ),
    (
        "Backup / Restore",
        icon::SHIELD_CHECK,
        "Profiles, settings import and export",
    ),
    (
        "Connectivity",
        icon::BROADCAST,
        "Web Monitor and Discord presence",
    ),
    (
        "App Behavior",
        icon::WINDOW_STACK,
        "Startup, system tray and application updates",
    ),
    (
        "About",
        icon::INFO_CIRCLE,
        "Versions of SiR and the components it uses",
    ),
];

/// (group, section, icon, search keywords)
const SECTIONS: &[(&str, &str, &str, &str)] = &[
    (
        "Appearance",
        "Color Theme",
        icon::PALETTE_FILL,
        "dark light mode follow windows accent blue purple green red cyan orange",
    ),
    (
        "Appearance",
        "Layout",
        icon::GRID_3X3_GAP_FILL,
        "compact balanced wide stacked custom card summary normal mode",
    ),
    (
        "Appearance",
        "Font Settings",
        icon::FONTS,
        "size family bold monospace glow typography",
    ),
    (
        "Appearance",
        "Animations",
        icon::STARS,
        "motion transitions speed intensity dropdowns dialogs icons",
    ),
    (
        "Appearance",
        "On-Screen Overlay",
        icon::PC_DISPLAY_HORIZONTAL,
        "osd hotkey position opacity game display font spacing unit scale line limits category order colors",
    ),
    (
        "Appearance",
        "Temperature Unit",
        icon::THERMOMETER_HALF,
        "celsius fahrenheit",
    ),
    (
        "Appearance",
        "Custom Colors",
        icon::SLIDERS,
        "font sensor name value graph block header icon outline background settings panel accent",
    ),
    (
        "Appearance",
        "Style",
        icon::BRUSH,
        "classic neon minimal terminal accent rail soft glass split header status tags",
    ),
    (
        "Monitoring",
        "Refresh Rate",
        icon::ARROW_REPEAT,
        "interval polling graph history length seconds",
    ),
    (
        "Monitoring",
        "Sensor Sources",
        icon::HDD_STACK_FILL,
        "built-in enhanced hardware pawnio driver rtss msi aida64 hwinfo lhm shared memory",
    ),
    (
        "Monitoring",
        "Ping Host",
        icon::BROADCAST_PIN,
        "latency ping packet loss host ip",
    ),
    (
        "Monitoring",
        "Visible Sensors",
        icon::EYE_FILL,
        "groups show hide cards fps cpu gpu memory psu fans network ping drives app other",
    ),
    (
        "Monitoring",
        "Sensor Selection",
        icon::LIST_CHECK,
        "per sensor rename reorder hide unticked show all overlay search",
    ),
    (
        "Monitoring",
        "Sensor Alerts",
        icon::BELL_FILL,
        "threshold warning critical cooldown condition severity",
    ),
    (
        "Backup / Restore",
        "Backup / Restore",
        icon::CLOUD_ARROW_UP_FILL,
        "export import settings file",
    ),
    (
        "Backup / Restore",
        "Profiles",
        icon::BOOKMARKS_FILL,
        "save apply rename delete profile",
    ),
    (
        "Connectivity",
        "Web Monitor",
        icon::GLOBE,
        "browser view phone lan host port token api read-only auto-start",
    ),
    (
        "Connectivity",
        "Discord Rich Presence",
        icon::CHAT_DOTS,
        "discord status presence",
    ),
    (
        "App Behavior",
        "Startup & Tray",
        icon::WINDOW_STACK,
        "windows startup minimized tray administrator delay close",
    ),
    (
        "App Behavior",
        "Performance",
        icon::SPEEDOMETER2,
        "hardware acceleration cache",
    ),
    (
        "App Behavior",
        "Recovery & Logging",
        icon::SHIELD_CHECK,
        "log logging watchdog crash recovery folder",
    ),
    (
        "App Behavior",
        "App Updates",
        icon::CLOUD_ARROW_DOWN_FILL,
        "update version release github auto-check",
    ),
    (
        "About",
        "Versions",
        icon::INFO_CIRCLE_FILL,
        "about version librehardwaremonitor lhm pawnio presentmon driver",
    ),
];

/// Visible Sensors switches, in the Electron order.
const VISIBLE_GROUPS: &[(&str, &str)] = &[
    ("fps", "FPS"),
    ("cpu", "CPU"),
    ("gpu", "GPU"),
    ("ram", "Memory"),
    ("psu", "PSU"),
    ("fans", "Fans"),
    ("network", "Network"),
    ("latency", "Ping"),
    ("drives", "Drives"),
    ("app", "App"),
    ("other", "Other"),
];

/// Group names used by the selection tree, alerts and overlay order.
fn group_title(group: &str) -> &'static str {
    VISIBLE_GROUPS
        .iter()
        .find(|(key, _)| *key == group)
        .map(|(_, title)| *title)
        .unwrap_or("Other")
}

/// Names used by the overlay category list and line limits ("RAM", not "Memory").
fn overlay_group_name(group: &str) -> &'static str {
    match group {
        "ram" => "RAM",
        "fans" => "Fans",
        "network" => "Network",
        "latency" => "Ping",
        "drives" => "Drives",
        "app" => "App",
        "other" => "Other",
        other => group_title(other),
    }
}

fn strings(options: &[(&str, &str)]) -> Vec<(String, String)> {
    options
        .iter()
        .map(|(value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect()
}

fn layout_presets() -> Vec<(String, String)> {
    strings(&[
        ("compact", "Compact — 220 px cards"),
        ("balanced", "Balanced — 300 px cards"),
        ("wide", "Wide — 420 px cards"),
        ("stacked", "Stacked — full-width cards"),
        ("custom", "Custom — resize cards freely"),
    ])
}

/// The theme swatch colours from `.theme-btn[data-theme]`.
fn theme_swatch(id: &str) -> Color32 {
    match id {
        "blue" => Color32::from_rgb(0x3f, 0x95, 0xff),
        "purple" => Color32::from_rgb(0xb8, 0x5c, 0xff),
        "green" => Color32::from_rgb(0x19, 0xdb, 0x63),
        "red" => Color32::from_rgb(0xff, 0x59, 0x59),
        "cyan" => Color32::from_rgb(0x33, 0xe7, 0xff),
        _ => Color32::from_rgb(0xff, 0xa0, 0x33),
    }
}

fn overlay_style_key(style: OverlayStyle) -> &'static str {
    match style {
        OverlayStyle::Compact => "compact",
        OverlayStyle::Grouped => "grouped",
        OverlayStyle::GroupedLine => "grouped-line",
        OverlayStyle::Category => "category",
    }
}

fn overlay_style_from(key: &str) -> OverlayStyle {
    match key {
        "grouped" => OverlayStyle::Grouped,
        "grouped-line" => OverlayStyle::GroupedLine,
        "category" => OverlayStyle::Category,
        _ => OverlayStyle::Compact,
    }
}

/// Extra vertical space a `.settings-note` gets above it (`margin-top: 8px`).
fn note_gap(ui: &mut Ui) {
    ui.add_space(8.0 - ui.spacing().item_spacing.y.min(8.0) + 0.0);
}

impl NativeMonitorApp {
    pub(crate) fn settings_panel(&mut self, ui: &mut Ui) {
        let theme = self.theme.for_settings();
        // Right edge line like the Electron sidebar border.
        let full = ui.max_rect();
        ui.painter().line_segment(
            [
                Pos2::new(full.right() + 5.5, full.top() - 10.0),
                Pos2::new(full.right() + 5.5, full.bottom() + 10.0),
            ],
            Stroke::new(1.0, theme.outline),
        );
        let width = ui.available_width() - 6.0;
        self.settings_header(ui, &theme, width);
        ui.add_space(3.0);

        let query = self.settings_search.trim().to_lowercase();
        egui::ScrollArea::vertical()
            .id_salt("settings-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                let mut any = false;
                for (group, glyph, description) in GROUPS {
                    let sections = SECTIONS
                        .iter()
                        .filter(|(section_group, ..)| section_group == group)
                        .filter(|(_, title, _, keywords)| {
                            query.is_empty()
                                || title.to_lowercase().contains(&query)
                                || keywords.contains(&query)
                                || group.to_lowercase().contains(&query)
                        })
                        .collect::<Vec<_>>();
                    if sections.is_empty() {
                        continue;
                    }
                    any = true;
                    let open = !query.is_empty() || self.open_groups.contains(group);
                    egui::Frame::new()
                        .fill(theme.panel_card)
                        .stroke(Stroke::new(
                            1.0,
                            if theme.dark {
                                Color32::from_rgb(0x3a, 0x3a, 0x3a)
                            } else {
                                theme.outline
                            },
                        ))
                        .corner_radius(10)
                        .show(ui, |ui| {
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::click());
                            let painter = ui.painter();
                            if open {
                                painter.rect_filled(
                                    rect.shrink(1.0),
                                    egui::CornerRadius {
                                        nw: 9,
                                        ne: 9,
                                        sw: 0,
                                        se: 0,
                                    },
                                    theme.panel_card_open,
                                );
                            }
                            let box_rect = Rect::from_min_size(
                                Pos2::new(rect.left() + 13.0, rect.center().y - 17.0),
                                Vec2::splat(34.0),
                            );
                            let pulse = crate::motion::focus_pulse(
                                ui.ctx(),
                                ui.scope_id().with(("group-icon", group)),
                                response.hovered(),
                                &theme.motion,
                                theme.motion.settings_icons,
                            );
                            theme::paint_icon_box_animated(painter, &theme, box_rect, glyph, pulse);
                            painter.text(
                                Pos2::new(rect.left() + 60.0, rect.top() + 22.0),
                                Align2::LEFT_CENTER,
                                group,
                                Theme::fixed_bold(17.0),
                                theme.text,
                            );
                            painter.text(
                                Pos2::new(rect.left() + 60.0, rect.top() + 42.0),
                                Align2::LEFT_CENTER,
                                description,
                                Theme::fixed_bold(12.5),
                                theme.label,
                            );
                            let chevron = Rect::from_center_size(
                                Pos2::new(rect.right() - 27.0, rect.center().y),
                                Vec2::splat(28.0),
                            );
                            painter.rect(
                                chevron,
                                6.0,
                                if theme.dark {
                                    Color32::from_rgb(0x16, 0x16, 0x16)
                                } else {
                                    theme.button
                                },
                                Stroke::new(1.0, theme.button_border),
                                StrokeKind::Inside,
                            );
                            painter.text(
                                chevron.center(),
                                Align2::CENTER_CENTER,
                                if open {
                                    icon::CHEVRON_UP
                                } else {
                                    icon::CHEVRON_DOWN
                                },
                                Theme::fixed_icon(13.0),
                                theme.muted,
                            );
                            if response
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                                && query.is_empty()
                            {
                                if open {
                                    self.open_groups.remove(group);
                                } else {
                                    self.open_groups.insert(group);
                                }
                            }
                            let motion = theme.motion.clone();
                            crate::motion::reveal(
                                ui,
                                egui::Id::unique(("settings-group", group)),
                                open,
                                motion.group,
                                motion.disclosure_distance,
                                motion.settings_dropdowns,
                                |ui| {
                                egui::Frame::new()
                                    .fill(theme.panel_row)
                                    .corner_radius(egui::CornerRadius {
                                        nw: 0,
                                        ne: 0,
                                        sw: 9,
                                        se: 9,
                                    })
                                    .inner_margin(egui::Margin {
                                        left: 8,
                                        right: 8,
                                        top: 5,
                                        bottom: 8,
                                    })
                                    .show(ui, |ui| {
                                        ui.set_width(width - 16.0);
                                        for (index, (_, title, glyph, _)) in
                                            sections.iter().enumerate()
                                        {
                                            self.settings_section(
                                                ui,
                                                &theme,
                                                title,
                                                glyph,
                                                index + 1 == sections.len(),
                                                !query.is_empty(),
                                            );
                                        }
                                    });
                                },
                            );
                        });
                }
                if !any {
                    ui.label(
                        RichText::new("No settings match your search.")
                            .font(kit::medium(&theme, 12.0))
                            .color(theme.muted),
                    );
                }
                ui.add_space(12.0);
            });
    }

    fn settings_header(&mut self, ui: &mut Ui, theme: &Theme, width: f32) {
        egui::Frame::new()
            .fill(if theme.dark {
                // `.sidebar .sidebar-header`: settings accent tinted over the panel colour.
                let base = Color32::from_rgb(0x0b, 0x0b, 0x0b);
                let t = 0.07;
                let c = |x: u8, y: u8| (x as f32 * t + y as f32 * (1.0 - t)).round() as u8;
                let a = theme.accent;
                Color32::from_rgb(c(a.r(), base.r()), c(a.g(), base.g()), c(a.b(), base.b()))
            } else {
                theme.panel_card
            })
            .stroke(Stroke::new(1.0, theme.accent.gamma_multiply(0.45)))
            .corner_radius(12)
            .inner_margin(egui::Margin {
                left: 12,
                right: 12,
                top: 10,
                bottom: 10,
            })
            .show(ui, |ui| {
                ui.set_width(width - 24.0);
                ui.horizontal(|ui| {
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                    ui.painter()
                        .rect_filled(logo_rect, 9.0, theme.accent.gamma_multiply(0.8));
                    if let Some(logo) = &self.logo {
                        ui.painter().image(
                            logo.id(),
                            logo_rect.shrink(4.0),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(theme::spaced(
                            "CONTROL PANEL",
                            1.4,
                            Theme::fixed_bold(12.0),
                            theme.accent_light,
                        ));
                        ui.label(
                            RichText::new("Settings")
                                .font(Theme::fixed_bold(22.0))
                                .color(theme.text),
                        );
                        ui.label(
                            RichText::new(
                                "Configure the dashboard, sensors, sharing, and app behavior.",
                            )
                            .font(Theme::fixed_bold(12.5))
                            .color(theme.text),
                        );
                    });
                });
                ui.add_space(2.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.settings_search)
                        .hint_text(
                            RichText::new("Find a setting...")
                                .font(Theme::fixed_semibold(14.0))
                                .color(theme.muted),
                        )
                        .font(Theme::fixed_semibold(14.0))
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin {
                            left: 34,
                            right: 10,
                            top: 9,
                            bottom: 9,
                        }),
                );
                ui.painter().text(
                    Pos2::new(response.rect.left() + 13.0, response.rect.center().y),
                    Align2::LEFT_CENTER,
                    icon::SEARCH,
                    Theme::fixed_icon(15.0),
                    theme.accent_light,
                );
            });
    }

    /// One collapsible section (`.settings-section` with `.settings-toggle-btn`).
    fn settings_section(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        title: &'static str,
        glyph: &str,
        last: bool,
        forced: bool,
    ) {
        let width = ui.available_width();
        let open = forced || self.open_sections.contains(title);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::click());
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, 9.0, theme.accent.gamma_multiply(0.08));
        } else if open {
            painter.rect_filled(rect, 9.0, theme.accent.gamma_multiply(0.07));
        }
        let icon_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 8.0, rect.center().y - 14.0),
            Vec2::splat(28.0),
        );
        painter.rect_filled(
            icon_rect,
            8.0,
            theme.accent.gamma_multiply(if open { 0.16 } else { 0.10 }),
        );
        let pulse = crate::motion::focus_pulse(
            ui.ctx(),
            egui::Id::unique(("section-icon", title)),
            response.hovered(),
            &theme.motion,
            theme.motion.settings_icons,
        );
        crate::motion::paint_icon(
            painter,
            icon_rect.center(),
            glyph,
            kit::icon_font(theme, 13.0),
            theme.settings_icon,
            pulse.0,
            pulse.1,
        );
        let title_galley =
            painter.layout_no_wrap(title.to_owned(), kit::bold(theme, 12.0), theme.text);
        painter.galley(
            Pos2::new(
                icon_rect.right() + 10.0,
                rect.center().y - title_galley.size().y / 2.0,
            ),
            title_galley,
            theme.text,
        );
        painter.text(
            Pos2::new(rect.right() - 20.0, rect.center().y),
            Align2::CENTER_CENTER,
            if open {
                icon::CARET_UP_FILL
            } else {
                icon::CARET_DOWN_FILL
            },
            Theme::fixed_icon(10.0),
            kit::secondary(theme),
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
            && !forced
        {
            if open {
                self.open_sections.remove(title);
            } else {
                self.open_sections.insert(title);
            }
        }
        let motion = theme.motion.clone();
        crate::motion::reveal(
            ui,
            egui::Id::unique(("settings-section", title)),
            open,
            motion.section,
            motion.disclosure_distance,
            motion.settings_dropdowns,
            |ui| {
            // `.settings-section-content`: margin 0 5 8, padding 5 9 13 13, 2px accent rail.
            ui.add_space(0.0);
            let background = ui.painter().add(egui::Shape::Noop);
            let inner = egui::Frame::new()
                .outer_margin(egui::Margin {
                    left: 5,
                    right: 5,
                    top: 0,
                    bottom: 8,
                })
                .inner_margin(egui::Margin {
                    left: 13,
                    right: 9,
                    top: 5,
                    bottom: 13,
                })
                .show(ui, |ui| {
                    ui.set_width(width - 10.0 - 22.0);
                    ui.spacing_mut().item_spacing.y = 9.0;
                    self.section_content(ui, theme, title);
                });
            let content = inner.response.rect.shrink2(Vec2::ZERO);
            let content = Rect::from_min_max(
                Pos2::new(rect.left() + 5.0, content.top()),
                Pos2::new(rect.right() - 5.0, content.bottom() - 8.0),
            );
            // `linear-gradient(90deg, accent 5%, transparent 58%)`.
            let tint_rect = Rect::from_min_max(
                content.min,
                Pos2::new(content.left() + content.width() * 0.58, content.bottom()),
            );
            let texture = kit::horizontal_fade(
                tint_rect,
                theme.accent.gamma_multiply(0.05),
                Color32::TRANSPARENT,
            );
            ui.painter().set(
                background,
                egui::Shape::Vec(vec![
                    texture,
                    egui::Shape::line_segment(
                        [
                            Pos2::new(content.left() + 1.0, content.top()),
                            Pos2::new(content.left() + 1.0, content.bottom() - 4.0),
                        ],
                        Stroke::new(2.0, theme.accent.gamma_multiply(0.42)),
                    ),
                ]),
            );
            },
        );
        if !last {
            let y = ui.cursor().top();
            ui.painter().line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                Stroke::new(
                    1.0,
                    if theme.dark {
                        Color32::from_rgb(0x22, 0x22, 0x22)
                    } else {
                        theme.title_sep
                    },
                ),
            );
        }
    }

    fn section_content(&mut self, ui: &mut Ui, theme: &Theme, title: &str) {
        match title {
            "Color Theme" => self.section_color_theme(ui, theme),
            "Layout" => self.section_layout(ui, theme),
            "Font Settings" => self.section_fonts(ui, theme),
            "Animations" => self.section_animations(ui, theme),
            "On-Screen Overlay" => self.section_overlay(ui, theme),
            "Temperature Unit" => {
                let options = strings(&[("C", "Celsius (°C)"), ("F", "Fahrenheit (°F)")]);
                let width = ui.available_width();
                if kit::select(
                    ui,
                    theme,
                    "temperature-unit",
                    width,
                    &options,
                    &mut self.settings.layout.temperature_unit,
                ) {
                    self.mark_dirty();
                }
            }
            "Custom Colors" => self.section_colors(ui, theme),
            "Style" => {
                let choices = STYLES
                    .iter()
                    .map(|(value, label)| Choice {
                        value,
                        label,
                        glyph: "",
                        dot: None,
                    })
                    .collect::<Vec<_>>();
                if kit::choice_grid(
                    ui,
                    theme,
                    2,
                    38.0,
                    12.0,
                    &choices,
                    &mut self.settings.layout.style,
                ) {
                    self.mark_dirty();
                }
                note_gap(ui);
                kit::note(
                    ui,
                    theme,
                    "Cycle visual style presets for the desktop and web monitor.",
                );
            }
            "Refresh Rate" => self.section_refresh(ui, theme),
            "Sensor Sources" => self.section_sources(ui, theme),
            "Ping Host" => self.section_ping(ui, theme),
            "Visible Sensors" => self.section_visible(ui, theme),
            "Sensor Selection" => self.section_selection(ui, theme),
            "Sensor Alerts" => self.section_alerts(ui, theme),
            "Backup / Restore" => self.section_backup(ui, theme),
            "Profiles" => self.section_profiles(ui, theme),
            "Web Monitor" => self.section_web(ui, theme),
            "Discord Rich Presence" => {
                let options = strings(&[("enabled", "Enabled"), ("disabled", "Disabled")]);
                let mut value = if self.discord_enabled() {
                    "enabled"
                } else {
                    "disabled"
                }
                .to_owned();
                let width = ui.available_width();
                if kit::select(ui, theme, "discord-presence", width, &options, &mut value) {
                    self.set_behavior("enableDiscordRichPresence", Value::Bool(value == "enabled"));
                }
                note_gap(ui);
                kit::note(ui, theme, "Toggle Discord Rich Presence for the app.");
            }
            "Startup & Tray" => self.section_startup(ui, theme),
            "Performance" => self.section_performance(ui, theme),
            "Recovery & Logging" => self.section_logging(ui, theme),
            "App Updates" => self.section_updates(ui, theme),
            "Versions" => self.section_about(ui, theme),
            _ => {}
        }
    }

    // ----- Appearance -----------------------------------------------------

    fn section_color_theme(&mut self, ui: &mut Ui, theme: &Theme) {
        let modes = [
            Choice {
                value: "light",
                label: "Light",
                glyph: icon::SUN_FILL,
                dot: None,
            },
            Choice {
                value: "dark",
                label: "Dark",
                glyph: icon::MOON_STARS_FILL,
                dot: None,
            },
            Choice {
                value: "system",
                label: "Follow Windows",
                glyph: icon::DISPLAY,
                dot: None,
            },
        ];
        if kit::choice_grid(
            ui,
            theme,
            3,
            42.0,
            11.0,
            &modes,
            &mut self.settings.layout.mode,
        ) {
            self.mark_dirty();
        }
        ui.add_space(4.0);
        kit::note(
            ui,
            theme,
            "Follow Windows changes automatically with the Windows app-mode preference. Light and Dark keep independent custom color palettes.",
        );
        let swatches = THEMES
            .iter()
            .map(|(id, name, _, _)| Choice {
                value: id,
                label: name,
                glyph: "",
                dot: Some(theme_swatch(id)),
            })
            .collect::<Vec<_>>();
        let mut chosen = self.settings.layout.theme.clone();
        if kit::choice_grid(ui, theme, 3, 38.0, 12.0, &swatches, &mut chosen) {
            let layout = &mut self.settings.layout;
            let fresh = Palette::for_theme(&chosen);
            layout.theme = chosen;
            layout.palette.value = fresh.value;
            layout.palette.graph = fresh.graph;
            layout.palette.header = fresh.header;
            layout.palette.icon = fresh.icon;
            layout.palette.settings_accent = fresh.settings_accent;
            layout.palette.settings_icon = fresh.settings_icon;
            layout.overlay.value_color = fresh.value;
            self.mark_dirty();
        }
    }

    fn section_layout(&mut self, ui: &mut Ui, theme: &Theme) {
        let presets = layout_presets();
        let mut normal = self.settings.layout.layout_preset.clone();
        let mut summary = self.settings.layout.summary_layout_preset.clone();
        let (a, b) = kit::two_columns(
            ui,
            8.0,
            |ui, width| {
                ui.spacing_mut().item_spacing.y = 6.0;
                kit::caption(ui, theme, "Normal mode");
                kit::select(ui, theme, "layout-normal", width, &presets, &mut normal)
            },
            |ui, width| {
                ui.spacing_mut().item_spacing.y = 6.0;
                kit::caption(ui, theme, "Summary mode");
                kit::select(ui, theme, "layout-summary", width, &presets, &mut summary)
            },
        );
        if a || b {
            self.settings.layout.layout_preset = normal;
            self.settings.layout.summary_layout_preset = summary;
            self.mark_dirty();
        }
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Normal and Summary modes keep separate presets and Custom card sizes.",
        );
        note_gap(ui);
        let custom_active = self.settings.layout.layout_preset == "custom"
            || self.settings.layout.summary_layout_preset == "custom";
        if custom_active {
            let mut locked = self.settings.layout.lock_card_sizes;
            if kit::switch_row(ui, theme, "Lock card sizes together", &mut locked) {
                self.settings.layout.lock_card_sizes = locked;
                self.mark_dirty();
            }
            ui.add_space(4.0);
            kit::note(
                ui,
                theme,
                if locked {
                    "Dragging the corner of any card resizes every card at once."
                } else {
                    "Drag the corner of a card to change its width and height. Turn on the lock to resize all cards at once."
                },
            );
            let has_sizes = !self.settings.layout.group_sizes.is_empty()
                || !self.settings.layout.summary_group_sizes.is_empty();
            if has_sizes
                && kit::button_auto(ui, theme, "Reset card sizes", ButtonKind::Normal).clicked()
            {
                self.settings.layout.group_sizes.clear();
                self.settings.layout.summary_group_sizes.clear();
                self.mark_dirty();
            }
            note_gap(ui);
        }
        self.web_layout_controls(ui, theme);
    }

    /// "Browser View" layout: its own preset, Custom card sizes and card order.
    fn web_layout_controls(&mut self, ui: &mut Ui, theme: &Theme) {
        let width = ui.available_width();
        let mut options = vec![(String::new(), "Same as Normal mode".to_owned())];
        options.extend(layout_presets());
        let mut changed = false;
        ui.spacing_mut().item_spacing.y = 6.0;
        kit::caption(ui, theme, "Browser View");
        let mut preset = self.settings.layout.web_layout_preset.clone();
        if kit::select(ui, theme, "layout-web", width, &options, &mut preset) {
            self.settings.layout.web_layout_preset = preset;
            changed = true;
        }
        if self.settings.layout.web_layout_preset == "custom" {
            let layout = &mut self.settings.layout;
            let field = ((width - 16.0) / 3.0).max(80.0);
            let fields: [(&str, &mut f32, std::ops::RangeInclusive<f64>); 3] = [
                ("Card width", &mut layout.web_card_width, 180.0..=900.0),
                ("Card height", &mut layout.web_card_height, 220.0..=900.0),
                ("Gap", &mut layout.web_card_gap, 4.0..=40.0),
            ];
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (label, value, range) in fields {
                    ui.allocate_ui_with_layout(Vec2::new(field, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        kit::caption(ui, theme, label);
                        let mut number = *value as f64;
                        if kit::number_input(
                            ui,
                            theme,
                            Id::unique(("web-card", label)),
                            &mut number,
                            range.clone(),
                            0,
                            "",
                            field,
                        ) {
                            *value = number as f32;
                            changed = true;
                        }
                    });
                }
            });
            ui.add_space(4.0);
            kit::note(
                ui,
                theme,
                "Drag the green corner of a card in the browser to resize it.",
            );
            if !self.settings.layout.web_group_sizes.is_empty()
                && kit::button_auto(ui, theme, "Reset browser card sizes", ButtonKind::Normal)
                    .clicked()
            {
                self.settings.layout.web_group_sizes.clear();
                changed = true;
            }
        }
        note_gap(ui);
        let mut follow = self.settings.layout.web_group_order.is_empty();
        if kit::switch_row(ui, theme, "Use the dashboard's card order", &mut follow) {
            self.settings.layout.web_group_order = if follow {
                Vec::new()
            } else {
                self.settings.layout.group_order.clone()
            };
            changed = true;
        }
        if !follow {
            let order = self.settings.layout.web_group_order.clone();
            let last = order.len().saturating_sub(1);
            let mut swap: Option<(usize, usize)> = None;
            for (index, group) in order.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::hover());
                ui.painter().rect(
                    rect,
                    6.0,
                    theme.panel_row,
                    Stroke::new(1.0, theme.outline),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 12.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    crate::group_label(group),
                    kit::bold(theme, 12.0),
                    theme.text,
                );
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(
                    Pos2::new(rect.right() - 62.0, rect.top() + 3.0),
                    Pos2::new(rect.right() - 4.0, rect.bottom() - 3.0),
                )));
                child.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if index > 0
                        && theme::glyph_button(ui, theme, icon::CHEVRON_UP, 26.0)
                            .on_hover_text("Move up")
                            .clicked()
                    {
                        swap = Some((index, index - 1));
                    }
                    if index == 0 {
                        ui.add_space(30.0);
                    }
                    if index < last
                        && theme::glyph_button(ui, theme, icon::CHEVRON_DOWN, 26.0)
                            .on_hover_text("Move down")
                            .clicked()
                    {
                        swap = Some((index, index + 1));
                    }
                });
            }
            if let Some((from, to)) = swap {
                self.settings.layout.web_group_order.swap(from, to);
                changed = true;
            }
        }
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "The Browser View (Web Monitor) uses its own layout and card order. Summary Mode in the browser follows the Summary mode preset.",
        );
        if changed {
            self.publish_web_payload();
            self.mark_dirty();
        }
    }

    fn section_fonts(&mut self, ui: &mut Ui, theme: &Theme) {
        let sizes = strings(FONT_SIZES);
        let families = strings(FONT_FAMILIES);
        let mut size = self.settings.layout.font_size.clone();
        let mut family = self.settings.layout.font_family.clone();
        let (a, b) = kit::two_columns(
            ui,
            8.0,
            |ui, width| kit::select(ui, theme, "font-size", width, &sizes, &mut size),
            |ui, width| kit::select(ui, theme, "font-family", width, &families, &mut family),
        );
        let mut changed = a || b;
        self.settings.layout.font_size = size;
        self.settings.layout.font_family = family;
        let layout = &mut self.settings.layout;
        changed |= kit::switch_row(ui, theme, "Bold Text", &mut layout.bold);
        changed |= kit::switch_row(
            ui,
            theme,
            "Use monospace for values",
            &mut layout.mono_values,
        );
        changed |= kit::switch_row(ui, theme, "Disable glow effects", &mut layout.disable_glow);
        if changed {
            self.mark_dirty();
        }
    }

    fn section_animations(&mut self, ui: &mut Ui, theme: &Theme) {
        let animations = &mut self.settings.layout.animations;
        let mut changed = kit::switch_row_styled(
            ui,
            theme,
            "Enable interface animations",
            &mut animations.enabled,
            true,
            CardStyle::Highlight,
        );
        let enabled = animations.enabled;
        let mut items: [(&str, &mut bool); 5] = [
            ("Settings dropdowns", &mut animations.settings_dropdowns),
            ("Menus & dialogs", &mut animations.dialogs),
            ("Dashboard & Summary", &mut animations.views),
            ("Sensor card icons", &mut animations.sensor_icons),
            ("Settings icons", &mut animations.settings_icons),
        ];
        // `#animationFeatureControls` has no `visibility-options` class, so it is a plain stack.
        changed |= kit::switch_grid(ui, theme, f32::MAX, &mut items, enabled).is_some();
        let speeds = strings(&[
            ("calm", "Calm"),
            ("standard", "Standard"),
            ("lively", "Lively"),
        ]);
        let intensities = strings(&[
            ("gentle", "Gentle"),
            ("balanced", "Balanced"),
            ("expressive", "Expressive"),
        ]);
        let mut speed = animations.speed.clone();
        let mut intensity = animations.intensity.clone();
        let (a, b) = kit::two_columns(
            ui,
            8.0,
            |ui, width| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.set_opacity(if enabled { 1.0 } else { 0.48 });
                kit::caption(ui, theme, "Animation speed");
                kit::select_enabled(
                    ui,
                    theme,
                    "animation-speed",
                    width,
                    &speeds,
                    &mut speed,
                    enabled,
                )
            },
            |ui, width| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.set_opacity(if enabled { 1.0 } else { 0.48 });
                kit::caption(ui, theme, "Motion intensity");
                kit::select_enabled(
                    ui,
                    theme,
                    "animation-intensity",
                    width,
                    &intensities,
                    &mut intensity,
                    enabled,
                )
            },
        );
        changed |= a || b;
        let animations = &mut self.settings.layout.animations;
        animations.speed = speed;
        animations.intensity = intensity;
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "These lightweight effects are saved with profiles and apply to both the app and the Web Monitor: settings dropdowns, dialogs and menus, the Dashboard and Summary switch, and card and settings icons when you hover over them.",
        );
        if changed {
            self.mark_dirty();
        }
    }

    fn section_overlay(&mut self, ui: &mut Ui, theme: &Theme) {
        let mut changed = false;

        // Overlay status row.
        {
            let width = ui.available_width();
            let switch_width = ui
                .painter()
                .layout_no_wrap("Enabled".into(), kit::medium(theme, 12.0), theme.text)
                .size()
                .x
                + 9.0
                + 10.0
                + 34.0
                + 9.0
                + 2.0;
            let copy_width = width - 24.0 - switch_width - 12.0;
            let title = ui.painter().layout_job(kit::text_job(
                "Overlay status",
                kit::bold(theme, 12.0),
                theme.text,
                1.3,
                copy_width,
            ));
            let subtitle = ui.painter().layout_job(kit::text_job(
                "Show selected readings above games and desktop apps.",
                kit::regular(theme, 10.0),
                kit::secondary(theme),
                1.3,
                copy_width,
            ));
            let height = (title.size().y + subtitle.size().y + 2.0 + 22.0).max(40.0 + 22.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
            let (from, to) = (
                theme.panel_row.lerp_to_gamma(theme.accent, 0.11),
                Color32::from_rgb(0x03, 0x03, 0x03),
            );
            kit::paint_gradient(ui, rect, 10.0, from, to, Stroke::NONE);
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left() + 1.5, rect.top() + 4.0),
                    Pos2::new(rect.left() + 1.5, rect.bottom() - 4.0),
                ],
                Stroke::new(3.0, theme.accent_light.lerp_to_gamma(Color32::WHITE, 0.28)),
            );
            let text_top = rect.center().y - (title.size().y + subtitle.size().y + 2.0) / 2.0;
            let title_height = title.size().y;
            ui.painter()
                .galley(Pos2::new(rect.left() + 12.0, text_top), title, theme.text);
            ui.painter().galley(
                Pos2::new(rect.left() + 12.0, text_top + title_height + 2.0),
                subtitle,
                kit::secondary(theme),
            );
            let switch_rect = Rect::from_min_size(
                Pos2::new(rect.right() - 12.0 - switch_width, rect.center().y - 20.0),
                Vec2::new(switch_width, 40.0),
            );
            let mut enabled = self.settings.layout.overlay.enabled;
            if kit::paint_switch_card(
                ui,
                theme,
                switch_rect,
                "Enabled",
                &mut enabled,
                true,
                CardStyle::Plain,
                Id::unique("overlay-enabled-switch"),
            )
            .changed()
            {
                self.settings.layout.overlay.enabled = enabled;
                changed = true;
            }
        }

        // Placement & style.
        ui.add_space(4.0);
        kit::cluster_title(
            ui,
            theme,
            icon::LAYOUT_TEXT_WINDOW,
            "Placement & style",
            "Choose how and where the overlay appears.",
        );
        let families = strings(FONT_FAMILIES);
        let positions = strings(&[("top-left", "Top Left"), ("top-right", "Top Right")]);
        let styles = strings(&[
            ("compact", "Compact"),
            ("grouped", "Grouped"),
            ("grouped-line", "Grouped line"),
            ("category", "Category"),
        ]);
        let monitors = platform::monitors();
        let displays = monitors
            .iter()
            .map(|monitor| (monitor.device.clone(), monitor.label.clone()))
            .collect::<Vec<_>>();
        {
            let overlay = &mut self.settings.layout.overlay;
            let mut family = overlay.font_family.clone();
            let mut position = match overlay.corner {
                OverlayCorner::TopRight | OverlayCorner::BottomRight => "top-right",
                _ => "top-left",
            }
            .to_owned();
            let mut style = overlay_style_key(overlay.style).to_owned();
            let mut display = if overlay.display.is_empty() {
                monitors
                    .iter()
                    .find(|monitor| monitor.primary)
                    .map(|monitor| monitor.device.clone())
                    .unwrap_or_default()
            } else {
                overlay.display.clone()
            };
            let (a, b) = kit::two_columns(
                ui,
                9.0,
                |ui, width| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    kit::caption(ui, theme, "Font Style");
                    kit::select(ui, theme, "overlay-font", width, &families, &mut family)
                },
                |ui, width| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    kit::caption(ui, theme, "Position");
                    kit::select(
                        ui,
                        theme,
                        "overlay-position",
                        width,
                        &positions,
                        &mut position,
                    )
                },
            );
            let (c, d) = kit::two_columns(
                ui,
                9.0,
                |ui, width| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    kit::caption(ui, theme, "Style");
                    kit::select(ui, theme, "overlay-style", width, &styles, &mut style)
                },
                |ui, width| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    kit::caption(ui, theme, "Display");
                    kit::select(ui, theme, "overlay-display", width, &displays, &mut display)
                },
            );
            if a {
                overlay.font_family = family;
            }
            if b {
                overlay.corner = if position == "top-right" {
                    OverlayCorner::TopRight
                } else {
                    OverlayCorner::TopLeft
                };
                overlay.custom_position = None;
            }
            if c {
                overlay.style = overlay_style_from(&style);
            }
            if d {
                overlay.display = display;
                overlay.custom_position = None;
                if overlay.corner == OverlayCorner::Custom {
                    overlay.corner = OverlayCorner::TopLeft;
                }
            }
            changed |= a || b || c || d;
        }
        ui.add_space(6.0);
        kit::separator(ui, theme);
        ui.add_space(6.0);

        // Size & arrangement.
        kit::cluster_title(
            ui,
            theme,
            icon::ARROWS_ANGLE_EXPAND,
            "Size & arrangement",
            "Tune density without changing the selected sensors.",
        );
        {
            let overlay = &mut self.settings.layout.overlay;
            let mut step = overlay.font_step as f64;
            let mut spacing = overlay.group_spacing as f64;
            let mut unit = overlay.unit_scale as f64;
            let mut opacity = (overlay.opacity * 100.0).round() as f64;
            let step_label = OVERLAY_FONT_STEPS
                .get(step as usize)
                .map(|(label, _)| *label)
                .unwrap_or("Medium")
                .to_owned();
            let (a, b) = kit::two_columns(
                ui,
                9.0,
                |ui, _| {
                    overlay_slider(
                        ui,
                        theme,
                        "Font size",
                        &step_label,
                        "overlay-font-size",
                        &mut step,
                        0.0..=4.0,
                        1.0,
                    )
                },
                |ui, _| {
                    overlay_slider(
                        ui,
                        theme,
                        "Group spacing",
                        &format!("{spacing:.0} px"),
                        "overlay-spacing",
                        &mut spacing,
                        0.0..=32.0,
                        1.0,
                    )
                },
            );
            let (c, d) = kit::two_columns(
                ui,
                9.0,
                |ui, _| {
                    overlay_slider(
                        ui,
                        theme,
                        "Unit scale",
                        &format!("{unit:.0}%"),
                        "overlay-unit-scale",
                        &mut unit,
                        50.0..=200.0,
                        5.0,
                    )
                },
                |ui, _| {
                    overlay_slider(
                        ui,
                        theme,
                        "Background opacity",
                        &format!("{opacity:.0}%"),
                        "overlay-opacity",
                        &mut opacity,
                        0.0..=100.0,
                        1.0,
                    )
                },
            );
            if a || b || c || d {
                overlay.font_step = step as u8;
                overlay.group_spacing = spacing as f32;
                overlay.unit_scale = unit as f32;
                overlay.opacity = (opacity / 100.0) as f32;
                changed = true;
            }
        }
        changed |= self.overlay_line_limits(ui, theme);
        changed |= self.overlay_category_order(ui, theme);
        ui.add_space(6.0);
        kit::separator(ui, theme);
        ui.add_space(6.0);

        // Content & controls.
        kit::cluster_title(
            ui,
            theme,
            icon::TOGGLES,
            "Content & controls",
            "Choose what the overlay shows and how it is toggled.",
        );
        let apply_hotkey;
        {
            let overlay = &mut self.settings.layout.overlay;
            let mut hotkey = overlay.hotkey.clone();
            let mut bold = overlay.bold;
            let mut units = overlay.show_units;
            let mut unlocked = !overlay.locked;
            let (left, right) = kit::two_columns(
                ui,
                9.0,
                |ui, width| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    kit::caption(ui, theme, "Toggle Hotkey");
                    let response = kit::text_input(ui, theme, &mut hotkey, "Ctrl+Shift+O", width);
                    response.lost_focus()
                },
                |ui, _| {
                    ui.spacing_mut().item_spacing.y = 7.0;
                    let mut toggles: [(&str, &mut bool); 3] = [
                        ("Bold font", &mut bold),
                        ("Show units", &mut units),
                        ("Unlock drag", &mut unlocked),
                    ];
                    kit::switch_grid(ui, theme, 105.0, &mut toggles, true).is_some()
                },
            );
            overlay.hotkey = hotkey;
            overlay.bold = bold;
            overlay.show_units = units;
            overlay.locked = !unlocked;
            apply_hotkey = left;
            changed |= left || right;
        }
        if let Some(error) = &self.hotkey_error {
            kit::note_colored(ui, theme, error, theme.critical);
        }
        ui.add_space(6.0);
        kit::separator(ui, theme);
        ui.add_space(6.0);

        // Overlay colours.
        kit::cluster_title(
            ui,
            theme,
            icon::PALETTE2,
            "Overlay colors",
            "Independent from the dashboard color theme.",
        );
        {
            let overlay = &mut self.settings.layout.overlay;
            let mut colors: [(&str, &mut [u8; 3]); 3] = [
                ("Text", &mut overlay.text_color),
                ("Values", &mut overlay.value_color),
                ("Background", &mut overlay.background_color),
            ];
            changed |= kit::color_grid(ui, theme, 110.0, 7.0, &mut colors);
        }

        // Footer note.
        ui.add_space(4.0);
        let width = ui.available_width();
        let text = "Changes apply immediately. Choose overlay readings from Monitoring → Sensor Selection. Driver-level frame generation that requires exclusive fullscreen, including AFMF on Radeon RX 6000 hardware, can still be suspended by any desktop overlay.";
        let galley = ui.painter().layout_job(kit::text_job(
            text,
            kit::regular(theme, 11.0),
            kit::secondary(theme),
            1.4,
            width - 20.0 - 22.0,
        ));
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(width, galley.size().y + 18.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, 8.0, theme.accent.gamma_multiply(0.07));
        ui.painter().text(
            Pos2::new(rect.left() + 10.0, rect.top() + 9.0 + 9.0),
            Align2::LEFT_CENTER,
            icon::LIGHTNING_CHARGE_FILL,
            kit::icon_font(theme, 11.0),
            theme.accent_light,
        );
        ui.painter().galley(
            Pos2::new(rect.left() + 32.0, rect.top() + 9.0),
            galley,
            kit::secondary(theme),
        );

        if apply_hotkey {
            self.apply_hotkey();
        }
        if changed {
            self.overlay_applied = None;
            self.mark_dirty();
        }
    }

    /// "Per-category line limits" disclosure and its number grid.
    fn overlay_line_limits(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let open_id = Id::unique("overlay-line-limits-open");
        let mut open = ui
            .data(|data| data.get_temp::<bool>(open_id))
            .unwrap_or(false);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 48.0), Sense::hover());
        let response = ui.interact(
            rect,
            Id::unique("overlay-line-limits-toggle"),
            Sense::click(),
        );
        let hovered = response.hovered();
        ui.painter().rect(
            rect,
            9.0,
            if hovered {
                kit::card_fill(theme).lerp_to_gamma(theme.accent, 0.07)
            } else {
                kit::card_fill(theme)
            },
            Stroke::new(
                1.0,
                if hovered {
                    theme.accent.gamma_multiply(0.5)
                } else {
                    kit::card_border(theme)
                },
            ),
            StrokeKind::Inside,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            icon::LIST_OL,
            kit::icon_font(theme, 12.0),
            theme.accent_light,
        );
        let title = ui.painter().layout_no_wrap(
            "Per-category line limits".into(),
            kit::bold(theme, 12.0),
            theme.text,
        );
        let small = ui.painter().layout_no_wrap(
            "Cap dense groups in grouped-line mode.".into(),
            kit::regular(theme, 9.5),
            kit::secondary(theme),
        );
        let top = rect.center().y - (title.size().y + small.size().y + 1.0) / 2.0;
        let title_height = title.size().y;
        ui.painter()
            .galley(Pos2::new(rect.left() + 33.0, top), title, theme.text);
        ui.painter().galley(
            Pos2::new(rect.left() + 33.0, top + title_height + 1.0),
            small,
            kit::secondary(theme),
        );
        ui.painter().text(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            if open {
                icon::CHEVRON_UP
            } else {
                icon::CHEVRON_DOWN
            },
            kit::icon_font(theme, 10.0),
            theme.accent_light,
        );
        ui.painter().text(
            Pos2::new(rect.right() - 28.0, rect.center().y),
            Align2::RIGHT_CENTER,
            if open { "Hide" } else { "Show" },
            kit::medium(theme, 10.0),
            theme.accent_light,
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            open = !open;
            ui.data_mut(|data| data.insert_temp(open_id, open));
        }
        if !open {
            return false;
        }
        let mut changed = false;
        let gap = 7.0;
        let count = kit::columns(width, 104.0, gap);
        let column_width = ((width - gap * (count as f32 - 1.0)) / count as f32).floor();
        let limit_groups: [&str; 11] = [
            "fps", "cpu", "gpu", "ram", "psu", "fans", "network", "latency", "drives", "app",
            "other",
        ];
        let previous = ui.spacing().item_spacing.y;
        for chunk in limit_groups.chunks(count) {
            let height =
                7.0 + kit::medium(theme, 10.0).size * 1.3 + 6.0 + kit::field_height(theme) + 7.0;
            let (row, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
            for (column, key) in chunk.iter().enumerate() {
                let cell = Rect::from_min_size(
                    Pos2::new(row.left() + column as f32 * (column_width + gap), row.top()),
                    Vec2::new(column_width, height),
                );
                ui.painter().rect_filled(cell, 8.0, kit::card_fill(theme));
                ui.painter().text(
                    Pos2::new(cell.center().x, cell.top() + 7.0),
                    Align2::CENTER_TOP,
                    overlay_group_name(key).to_uppercase(),
                    kit::medium(theme, 10.0),
                    theme.text,
                );
                let field = Rect::from_min_size(
                    Pos2::new(
                        cell.left() + 7.0,
                        cell.bottom() - 7.0 - kit::field_height(theme),
                    ),
                    Vec2::new(cell.width() - 14.0, kit::field_height(theme)),
                );
                let mut value = self
                    .settings
                    .layout
                    .overlay
                    .line_limits
                    .get(*key)
                    .copied()
                    .unwrap_or(8) as f64;
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
                if kit::number_input(
                    &mut child,
                    theme,
                    Id::unique(("overlay-line-limit", *key)),
                    &mut value,
                    1.0..=40.0,
                    0,
                    "8",
                    field.width(),
                ) {
                    self.settings
                        .layout
                        .overlay
                        .line_limits
                        .insert((*key).to_owned(), value as u32);
                    changed = true;
                }
            }
            ui.add_space(gap - previous);
        }
        ui.add_space(previous - gap);
        changed
    }

    /// "Category order" drag list.
    fn overlay_category_order(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let mut changed = false;
        let width = ui.available_width();
        let reset_width = 68.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
        let title = ui.painter().layout_no_wrap(
            "Category order".into(),
            kit::bold(theme, 12.0),
            theme.text,
        );
        let small = ui.painter().layout_job(kit::text_job(
            "Drag groups into the order shown on the overlay.",
            kit::regular(theme, 9.5),
            kit::secondary(theme),
            1.3,
            width - reset_width - 10.0,
        ));
        let top = rect.center().y - (title.size().y + small.size().y + 1.0) / 2.0;
        let title_height = title.size().y;
        ui.painter()
            .galley(Pos2::new(rect.left(), top), title, theme.text);
        ui.painter().galley(
            Pos2::new(rect.left(), top + title_height + 1.0),
            small,
            kit::secondary(theme),
        );
        let reset_rect = Rect::from_min_size(
            Pos2::new(rect.right() - reset_width, rect.center().y - 16.0),
            Vec2::new(reset_width, 32.0),
        );
        if kit::paint_button(
            ui,
            theme,
            reset_rect,
            "",
            "Reset",
            ButtonKind::Normal,
            true,
            Id::unique("overlay-order-reset"),
        )
        .clicked()
        {
            self.settings.layout.overlay.category_order = OVERLAY_CATEGORIES
                .iter()
                .map(|key| (*key).to_owned())
                .collect();
            changed = true;
        }

        let gap = 6.0;
        let count = kit::columns(width, 145.0, gap);
        let column_width = ((width - gap * (count as f32 - 1.0)) / count as f32).floor();
        let order = self.settings.layout.overlay.category_order.clone();
        let drag_id = Id::unique("overlay-category-drag");
        let dragging = ui.data(|data| data.get_temp::<usize>(drag_id));
        let mut cells = Vec::new();
        let previous = ui.spacing().item_spacing.y;
        for (row_index, chunk) in order.chunks(count).enumerate() {
            let (row, _) = ui.allocate_exact_size(Vec2::new(width, 35.0), Sense::hover());
            for (column, key) in chunk.iter().enumerate() {
                let index = row_index * count + column;
                let cell = Rect::from_min_size(
                    Pos2::new(row.left() + column as f32 * (column_width + gap), row.top()),
                    Vec2::new(column_width, 35.0),
                );
                cells.push(cell);
                let response = ui.interact(
                    cell,
                    Id::unique(("overlay-category", key.as_str())),
                    Sense::drag(),
                );
                let active = dragging == Some(index);
                ui.painter().rect(
                    cell,
                    8.0,
                    if active {
                        kit::card_fill(theme).lerp_to_gamma(theme.accent, 0.12)
                    } else {
                        kit::card_fill(theme)
                    },
                    Stroke::new(
                        1.0,
                        if active || response.hovered() {
                            theme.accent.gamma_multiply(0.6)
                        } else {
                            kit::card_border(theme)
                        },
                    ),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(cell.left() + 8.0, cell.center().y),
                    Align2::LEFT_CENTER,
                    icon::GRIP_VERTICAL,
                    kit::icon_font(theme, 11.0),
                    kit::secondary(theme),
                );
                ui.painter().text(
                    Pos2::new(cell.left() + 26.0, cell.center().y),
                    Align2::LEFT_CENTER,
                    overlay_group_name(key),
                    kit::bold(theme, 11.0),
                    theme.text,
                );
                ui.painter().text(
                    Pos2::new(cell.right() - 9.0, cell.center().y),
                    Align2::RIGHT_CENTER,
                    (index + 1).to_string(),
                    kit::medium(theme, 10.0),
                    kit::secondary(theme),
                );
                if response.drag_started() {
                    ui.data_mut(|data| data.insert_temp(drag_id, index));
                }
                let response = response.on_hover_cursor(egui::CursorIcon::Grab);
                if response.drag_stopped() {
                    ui.data_mut(|data| data.remove::<usize>(drag_id));
                }
            }
            ui.add_space(gap - previous);
        }
        ui.add_space(previous - gap);
        if let Some(from) = dragging
            && let Some(pointer) = ui.ctx().pointer_interact_pos()
            && let Some(to) = cells.iter().position(|cell| cell.contains(pointer))
            && to != from
        {
            let order = &mut self.settings.layout.overlay.category_order;
            let item = order.remove(from);
            order.insert(to, item);
            ui.data_mut(|data| data.insert_temp(drag_id, to));
            changed = true;
        }
        if dragging.is_some() && !ui.input(|input| input.pointer.any_down()) {
            ui.data_mut(|data| data.remove::<usize>(drag_id));
        }
        changed
    }

    fn section_colors(&mut self, ui: &mut Ui, theme: &Theme) {
        let palette = &mut self.settings.layout.palette;
        let mut items: [(&str, &mut [u8; 3]); 11] = [
            ("Font Color", &mut palette.font),
            ("Sensor Name Color", &mut palette.label),
            ("Sensor Value Color", &mut palette.value),
            ("Graph Color", &mut palette.graph),
            ("Block Header Color", &mut palette.header),
            ("Icon Color", &mut palette.icon),
            ("Outline Color", &mut palette.outline),
            ("Background Color", &mut palette.background),
            ("Settings Panel Color", &mut palette.settings_panel),
            ("Settings Accent Color", &mut palette.settings_accent),
            ("Settings Icon Color", &mut palette.settings_icon),
        ];
        let mut changed = kit::color_grid(ui, theme, 120.0, 8.0, &mut items);
        note_gap(ui);
        kit::note(
            ui,
            theme,
            if theme.dark {
                "Editing the Dark palette."
            } else {
                "Editing the Light palette."
            },
        );
        if kit::button(ui, theme, "", "Reset to Theme Defaults", ButtonKind::Normal).clicked() {
            self.settings.layout.palette = Palette::for_theme(&self.settings.layout.theme);
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    // ----- Monitoring -----------------------------------------------------

    fn section_refresh(&mut self, ui: &mut Ui, theme: &Theme) {
        let mut interval = self.settings.refresh_interval_ms as f64;
        let mut changed = kit::slider(
            ui,
            theme,
            Id::unique("refresh-rate"),
            &mut interval,
            1_000.0..=5_000.0,
            100.0,
            6.0,
            16.0,
            false,
        )
        .changed();
        // `.refresh-value` pill.
        let width = ui.available_width();
        let font = kit::regular(theme, 12.0);
        let height = (font.size * 1.35 + 16.0).round();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        ui.painter().rect_filled(
            rect,
            height / 2.0,
            if theme.dark {
                Color32::from_rgb(0x20, 0x20, 0x20)
            } else {
                theme.button
            },
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("{interval:.0}ms"),
            font,
            kit::secondary(theme),
        );

        ui.add_space(14.0 - 9.0);
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.label(
            RichText::new("Graph history length")
                .font(kit::bold(theme, 10.0))
                .color(kit::secondary(theme)),
        );
        let mut history = self.settings.history_seconds as f64;
        let mut history_changed = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let seconds = ui.painter().layout_no_wrap(
                "seconds".into(),
                kit::bold(theme, 10.0),
                kit::secondary(theme),
            );
            let field_width = ui.available_width() - seconds.size().x - 8.0;
            history_changed = kit::number_input(
                ui,
                theme,
                Id::unique("graph-history"),
                &mut history,
                10.0..=3_600.0,
                0,
                "60",
                field_width,
            );
            ui.label(
                RichText::new("seconds")
                    .font(kit::bold(theme, 10.0))
                    .color(kit::secondary(theme)),
            );
        });
        let width = ui.available_width();
        ui.add(egui::Label::new(kit::text_job(
            "Expanded desktop and Web Monitor graphs retain this duration. Longer ranges are downsampled for smooth rendering.",
            kit::medium(theme, 9.0),
            kit::secondary(theme),
            1.4,
            width,
        )));
        if changed || history_changed {
            changed = true;
            self.settings.refresh_interval_ms = interval as u64;
            self.settings.history_seconds = history as u32;
        }
        if changed {
            self.history
                .set_capacity(crate::history_capacity(&self.settings));
            self.sync_collector();
            self.mark_dirty();
        }
    }

    fn section_sources(&mut self, ui: &mut Ui, theme: &Theme) {
        kit::note(
            ui,
            theme,
            "Built-in sensors need no separate monitoring app. Enhanced access adds temperatures, clocks, power and fans where the hardware permits it. Enabling it asks for confirmation, then restarts the app with administrator privileges.",
        );
        let mut built_in = true;
        let mut enhanced = self.settings.enhanced_sensors;
        let mut rtss = false;
        let mut aida = false;
        let mut hwinfo = false;
        let mut items: [(&str, &mut bool); 5] = [
            ("Built-in Sensors", &mut built_in),
            ("Enhanced Hardware Sensors", &mut enhanced),
            ("RTSS / MSI (Optional)", &mut rtss),
            ("AIDA64 (Optional)", &mut aida),
            ("HWiNFO / LHM Shared Memory (Optional)", &mut hwinfo),
        ];
        match kit::switch_grid(ui, theme, 205.0, &mut items, true) {
            Some(0) => self.notify("Built-in Sensors stay on in the native app; every other source builds on them."),
            Some(1) => {
                if enhanced {
                    self.dialog = Some(Dialog::EnhancedConfirm);
                } else {
                    self.settings.enhanced_sensors = false;
                    self.sync_collector();
                    self.mark_dirty();
                }
            }
            Some(_) => self.notify("RTSS, AIDA64 and HWiNFO shared-memory sources are not part of the native build yet."),
            None => {}
        }
        // Collector, FPS and driver status lines are no longer shown; the driver
        // button still appears when PawnIO is missing or out of date.
        let installed = self.hardware_access["installed"].as_bool().unwrap_or(false);
        let update_available = self.hardware_access["updateAvailable"]
            .as_bool()
            .unwrap_or(false);
        if !installed || update_available {
            note_gap(ui);
            let label = if installed {
                "Update Hardware Access Driver"
            } else {
                "Install Hardware Access Driver"
            };
            if kit::button(ui, theme, "", label, ButtonKind::Primary).clicked() {
                self.save_settings_now();
                match bridge::restart_elevated(&[
                    "--sir-elevation-relaunch-attempted".into(),
                    "--sir-install-hardware-access-driver".into(),
                ]) {
                    Ok(()) => self.quit(),
                    Err(error) => self.notify_error(error),
                }
            }
        }
    }

    fn section_ping(&mut self, ui: &mut Ui, theme: &Theme) {
        let width = ui.available_width();
        let response = kit::text_input(
            ui,
            theme,
            &mut self.ping_host_draft,
            "Host/IP to ping (e.g. 1.1.1.1)",
            width,
        );
        if response.lost_focus() && self.ping_host_draft.trim() != self.settings.ping_host {
            let host = self.ping_host_draft.trim().to_owned();
            self.settings.ping_host = host.clone();
            self.pinger.set_host(&host);
            self.mark_dirty();
        }
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Used for latency stats: current, average, minimum, maximum, and packet loss.",
        );
    }

    fn section_visible(&mut self, ui: &mut Ui, theme: &Theme) {
        let mut flags = VISIBLE_GROUPS
            .iter()
            .map(|(key, _)| !self.settings.layout.hidden_groups.contains(*key))
            .collect::<Vec<_>>();
        let mut items = VISIBLE_GROUPS
            .iter()
            .zip(flags.iter_mut())
            .map(|((_, label), on)| (*label, on))
            .collect::<Vec<_>>();
        if let Some(index) = kit::switch_grid(ui, theme, 112.0, &mut items, true) {
            let key = VISIBLE_GROUPS[index].0;
            if flags[index] {
                self.settings.layout.hidden_groups.remove(key);
            } else {
                self.settings.layout.hidden_groups.insert(key.to_owned());
            }
            self.mark_dirty();
        }
    }

    fn section_selection(&mut self, ui: &mut Ui, theme: &Theme) {
        // Search row: input + Hide Unticked / Show All.
        let width = ui.available_width();
        let pressed = self.settings.hide_unticked;
        let button_label = if pressed { "Show All" } else { "Hide Unticked" };
        let button_width = (ui
            .painter()
            .layout_no_wrap(button_label.into(), kit::medium(theme, 12.0), theme.text)
            .size()
            .x
            + 44.0)
            .max(124.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            kit::text_input(
                ui,
                theme,
                &mut self.sensor_filter,
                "Search sensors or categories...",
                width - button_width - 8.0,
            );
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(button_width, kit::field_height(theme)),
                Sense::hover(),
            );
            let response = ui.interact(rect, Id::unique("hide-unticked"), Sense::click());
            let (fill, border, color) = if pressed {
                (
                    kit::card_fill(theme).lerp_to_gamma(theme.accent, 0.18),
                    theme.accent,
                    theme.accent_light,
                )
            } else if response.hovered() {
                (
                    kit::button_fill(theme).lerp_to_gamma(theme.accent, 0.1),
                    theme.accent.gamma_multiply(0.6),
                    theme.text,
                )
            } else {
                (
                    kit::button_fill(theme),
                    kit::button_border(theme),
                    theme.text,
                )
            };
            ui.painter().rect(
                rect,
                8.0,
                fill,
                Stroke::new(1.0, border),
                StrokeKind::Inside,
            );
            let label =
                ui.painter()
                    .layout_no_wrap(button_label.into(), kit::medium(theme, 12.0), color);
            let glyph = if pressed { icon::EYE } else { icon::EYE_SLASH };
            let total = 14.0 * kit::scale(theme) + 6.0 + label.size().x;
            let x = rect.center().x - total / 2.0;
            ui.painter().text(
                Pos2::new(x, rect.center().y),
                Align2::LEFT_CENTER,
                glyph,
                kit::icon_font(theme, 12.0),
                color,
            );
            ui.painter().galley(
                Pos2::new(
                    x + 14.0 * kit::scale(theme) + 6.0,
                    rect.center().y - label.size().y / 2.0,
                ),
                label,
                color,
            );
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.settings.hide_unticked = !pressed;
                self.mark_dirty();
            }
        });
        ui.add_space(3.0);

        let query = self.sensor_filter.trim().to_lowercase();
        let mut actions = Vec::new();
        let mut changed = false;
        let mut any = false;
        let groups = VISIBLE_GROUPS
            .iter()
            .map(|(key, _)| *key)
            .filter(|key| self.snapshot.groups.contains_key(*key))
            .collect::<Vec<_>>();
        for group in groups {
            let all = self.group_sensors(group, true);
            let total = all.len();
            let ticked = all
                .iter()
                .filter(|sensor| self.sensor_visible(sensor))
                .count();
            let group_match = query.is_empty()
                || group.contains(&query)
                || group_title(group).to_lowercase().contains(&query);
            let rows = all
                .into_iter()
                .filter(|sensor| !self.settings.hide_unticked || self.sensor_visible(sensor))
                .filter(|sensor| {
                    group_match || self.display_name(sensor).to_lowercase().contains(&query)
                })
                .map(|sensor| {
                    (
                        sensor.id.clone(),
                        self.display_name(sensor).to_owned(),
                        self.sensor_visible(sensor),
                        sensor.name.clone(),
                    )
                })
                .collect::<Vec<_>>();
            if rows.is_empty() && !group_match {
                continue;
            }
            any = true;
            let group_enabled = !self.settings.layout.hidden_groups.contains(group);
            let collapsed_id = Id::unique(("sensor-group-collapsed", group));
            let collapsed = ui
                .data(|data| data.get_temp::<bool>(collapsed_id))
                .unwrap_or(false)
                && query.is_empty();
            let block_fill = if theme.dark {
                Color32::from_rgb(0x1b, 0x1b, 0x1b)
            } else {
                Color32::from_rgb(0xf2, 0xf3, 0xf2)
            };
            let block = egui::Frame::new()
                .fill(block_fill)
                .stroke(Stroke::new(
                    1.0,
                    if theme.dark {
                        Color32::from_rgb(0x2d, 0x2d, 0x2d)
                    } else {
                        theme.outline
                    },
                ))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 10.0;
                    if !group_enabled {
                        ui.set_opacity(0.75);
                    }
                    // Category header: checkbox + icon + name + count, then the collapse button.
                    let inner_width = ui.available_width();
                    let toggle_size = 28.0 * kit::scale(theme);
                    let header_height = (kit::medium(theme, 12.0).size * 1.35 + 12.0)
                        .max(toggle_size + 4.0)
                        .max(42.0);
                    let (row, _) = ui
                        .allocate_exact_size(Vec2::new(inner_width, header_height), Sense::hover());
                    let header = Rect::from_min_size(
                        row.min,
                        Vec2::new(inner_width - toggle_size - 6.0, header_height),
                    );
                    let header_response = ui.interact(
                        header,
                        Id::unique(("sensor-group-header", group)),
                        Sense::click(),
                    );
                    ui.painter().rect(
                        header,
                        10.0,
                        if header_response.hovered() {
                            kit::card_fill(theme).lerp_to_gamma(theme.accent, 0.08)
                        } else {
                            kit::card_fill(theme)
                        },
                        Stroke::new(
                            1.0,
                            if header_response.hovered() {
                                theme.accent.gamma_multiply(0.6)
                            } else {
                                kit::card_border(theme)
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    paint_checkbox(
                        ui,
                        theme,
                        Pos2::new(header.left() + 11.0, header.center().y),
                        group_enabled,
                    );
                    let mut x = header.left() + 11.0 + 16.0 + 9.0;
                    ui.painter().text(
                        Pos2::new(x + 10.0, header.center().y),
                        Align2::CENTER_CENTER,
                        theme::group_icon(group),
                        kit::icon_font(theme, 14.0),
                        theme.icon,
                    );
                    x += 28.0;
                    ui.painter().text(
                        Pos2::new(x, header.center().y),
                        Align2::LEFT_CENTER,
                        overlay_group_name(group),
                        kit::bold(theme, 12.0),
                        theme.text,
                    );
                    let count = ui.painter().layout_no_wrap(
                        format!("{ticked}/{total}"),
                        kit::medium(theme, 11.0),
                        kit::secondary(theme),
                    );
                    let pill = Rect::from_min_size(
                        Pos2::new(
                            header.right() - 11.0 - count.size().x - 14.0,
                            header.center().y - count.size().y / 2.0 - 2.0,
                        ),
                        Vec2::new(count.size().x + 14.0, count.size().y + 4.0),
                    );
                    ui.painter().rect(
                        pill,
                        pill.height() / 2.0,
                        Color32::TRANSPARENT,
                        Stroke::new(1.0, kit::card_border(theme).gamma_multiply(1.4)),
                        StrokeKind::Inside,
                    );
                    ui.painter().galley(
                        Pos2::new(pill.left() + 7.0, pill.top() + 2.0),
                        count,
                        kit::secondary(theme),
                    );
                    if header_response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        if group_enabled {
                            self.settings.layout.hidden_groups.insert(group.to_owned());
                        } else {
                            self.settings.layout.hidden_groups.remove(group);
                        }
                        changed = true;
                    }
                    let toggle = Rect::from_min_size(
                        Pos2::new(row.right() - toggle_size, row.top()),
                        Vec2::splat(toggle_size),
                    );
                    let toggle_response = ui.interact(
                        toggle,
                        Id::unique(("sensor-group-toggle", group)),
                        Sense::click(),
                    );
                    ui.painter().rect(
                        toggle,
                        6.0,
                        if theme.dark {
                            Color32::from_rgb(0x11, 0x11, 0x11)
                        } else {
                            Color32::WHITE
                        },
                        Stroke::new(
                            1.0,
                            if toggle_response.hovered() {
                                theme.accent
                            } else {
                                kit::card_border(theme).gamma_multiply(1.3)
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        toggle.center(),
                        Align2::CENTER_CENTER,
                        if collapsed {
                            icon::CARET_RIGHT_FILL
                        } else {
                            icon::CARET_DOWN_FILL
                        },
                        Theme::fixed_icon(9.0 * kit::scale(theme)),
                        if toggle_response.hovered() {
                            theme.accent_light
                        } else {
                            kit::secondary(theme)
                        },
                    );
                    if toggle_response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        ui.data_mut(|data| data.insert_temp(collapsed_id, !collapsed));
                    }
                    if collapsed || rows.is_empty() {
                        return;
                    }
                    // Divider then the sensor rows.
                    let (line, _) =
                        ui.allocate_exact_size(Vec2::new(inner_width, 1.0), Sense::hover());
                    ui.painter().line_segment(
                        [line.left_center(), line.right_center()],
                        Stroke::new(1.0, kit::card_border(theme).gamma_multiply(1.3)),
                    );
                    ui.spacing_mut().item_spacing.y = 8.0;
                    self.sensor_rows(ui, theme, group, &rows, &mut actions, &mut changed);
                });
            let _ = block;
        }
        if !any {
            kit::note(
                ui,
                theme,
                if query.is_empty() {
                    "No other sensors detected"
                } else {
                    "No sensors match your search."
                },
            );
        }
        self.apply_actions(actions);
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Use the checkboxes above to show or hide groups, filter out unticked sensors, and drag individual sensors to reorder them.",
        );
        if kit::button(
            ui,
            theme,
            "",
            "Reset Custom Sensor Names",
            ButtonKind::Normal,
        )
        .clicked()
        {
            self.settings.layout.custom_names.clear();
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    /// Sensor rows of one category block: drag handle, ticked name, Overlay, rename, reset.
    fn sensor_rows(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        group: &str,
        rows: &[(String, String, bool, String)],
        actions: &mut Vec<Action>,
        changed: &mut bool,
    ) {
        let width = ui.available_width();
        let drag_id = Id::unique("sensor-row-drag");
        let dragging = ui.data(|data| data.get_temp::<String>(drag_id));
        let mut row_rects = Vec::new();
        let small = 26.0;
        let rename_width = 30.0;
        let overlay_label =
            ui.painter()
                .layout_no_wrap("Overlay".into(), kit::medium(theme, 11.0), theme.text);
        let overlay_width = 11.0 + 16.0 + 9.0 + overlay_label.size().x + 11.0;
        let actions_width = overlay_width + 8.0 + rename_width + 8.0 + small;
        for (id, name, ticked, original) in rows {
            let handle_width = 14.0;
            // Electron keeps the name pill narrow (~155 px) so long names wrap onto several lines.
            let label_width = (width - 24.0 - handle_width - 10.0 - 8.0 - 10.0 - actions_width)
                .clamp(80.0, 155.0);
            let name_galley = ui.painter().layout_job(kit::text_job(
                name,
                kit::medium(theme, 12.0),
                theme.text,
                1.3,
                label_width - 11.0 - 16.0 - 9.0 - 11.0,
            ));
            let label_height = (name_galley.size().y + 20.0).max(42.0);
            let row_height = label_height + 20.0;
            let (row, _) = ui.allocate_exact_size(Vec2::new(width, row_height), Sense::hover());
            row_rects.push((id.clone(), row));
            let row_response =
                ui.interact(row, Id::unique(("sensor-row", id.as_str())), Sense::drag());
            let is_dragged = dragging.as_deref() == Some(id.as_str());
            if row_response.hovered() || is_dragged {
                ui.painter().rect_filled(
                    row,
                    12.0,
                    Color32::from_white_alpha(if is_dragged { 14 } else { 8 }),
                );
            }
            if row_response.drag_started() {
                ui.data_mut(|data| data.insert_temp(drag_id, id.clone()));
            }
            let mut x = row.left() + 12.0;
            ui.painter().text(
                Pos2::new(x, row.center().y),
                Align2::LEFT_CENTER,
                icon::GRIP_VERTICAL,
                kit::icon_font(theme, 12.0),
                if row_response.hovered() {
                    theme.accent_light
                } else {
                    kit::secondary(theme).gamma_multiply(0.8)
                },
            );
            x += handle_width + 10.0 + 8.0;
            // Ticked name card.
            let label_rect = Rect::from_min_size(
                Pos2::new(x, row.center().y - label_height / 2.0),
                Vec2::new(label_width, label_height),
            );
            let label_response = ui.interact(
                label_rect,
                Id::unique(("sensor-tick", id.as_str())),
                Sense::click(),
            );
            paint_checkbox_card(ui, theme, label_rect, label_response.hovered());
            paint_checkbox(
                ui,
                theme,
                Pos2::new(label_rect.left() + 11.0, label_rect.center().y),
                *ticked,
            );
            ui.painter().galley(
                Pos2::new(
                    label_rect.left() + 11.0 + 16.0 + 9.0,
                    label_rect.center().y - name_galley.size().y / 2.0,
                ),
                name_galley,
                theme.text,
            );
            if self
                .settings
                .layout
                .alerts
                .get(id)
                .is_some_and(|rule| rule.enabled)
            {
                ui.painter().text(
                    Pos2::new(label_rect.right() - 9.0, label_rect.center().y),
                    Align2::RIGHT_CENTER,
                    "✓",
                    kit::bold(theme, 12.0),
                    Color32::from_rgb(0x19, 0xdb, 0x63),
                );
            }
            if label_response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                let layout = &mut self.settings.layout;
                if *ticked {
                    layout.shown_sensors.remove(id);
                    layout.hidden_sensors.insert(id.clone());
                } else {
                    layout.hidden_sensors.remove(id);
                    layout.shown_sensors.insert(id.clone());
                }
                *changed = true;
            }
            x = label_rect.right() + 10.0;
            // Overlay checkbox card.
            let overlay_rect = Rect::from_min_size(
                Pos2::new(x, row.center().y - 21.0),
                Vec2::new(overlay_width, 42.0),
            );
            let overlay_response = ui.interact(
                overlay_rect,
                Id::unique(("sensor-overlay", id.as_str())),
                Sense::click(),
            );
            let in_overlay = self.settings.layout.overlay.sensors.contains(id);
            paint_checkbox_card(ui, theme, overlay_rect, overlay_response.hovered());
            paint_checkbox(
                ui,
                theme,
                Pos2::new(overlay_rect.left() + 11.0, overlay_rect.center().y),
                in_overlay,
            );
            ui.painter().galley(
                Pos2::new(
                    overlay_rect.left() + 11.0 + 16.0 + 9.0,
                    overlay_rect.center().y - overlay_label.size().y / 2.0,
                ),
                overlay_label.clone(),
                theme.text,
            );
            if overlay_response
                .on_hover_text("Show in overlay")
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(Action::ToggleOverlay(id.clone()));
            }
            x = overlay_rect.right() + 8.0;
            // Rename and reset buttons.
            let rename_rect = Rect::from_min_size(
                Pos2::new(x, overlay_rect.top() + 4.0),
                Vec2::new(rename_width, 24.0),
            );
            if small_square(
                ui,
                theme,
                rename_rect,
                icon::PENCIL,
                true,
                Id::unique(("sensor-rename", id.as_str())),
            )
            .on_hover_text("Rename sensor")
            .clicked()
            {
                actions.push(Action::StartRename(id.clone()));
            }
            let renamed = name != original;
            let reset_rect = Rect::from_min_size(
                Pos2::new(rename_rect.right() + 8.0, overlay_rect.top() + 4.0),
                Vec2::new(small, 24.0),
            );
            if small_square(
                ui,
                theme,
                reset_rect,
                icon::ARROW_COUNTERCLOCKWISE,
                renamed,
                Id::unique(("sensor-reset", id.as_str())),
            )
            .on_hover_text("Reset this sensor name")
            .clicked()
                && renamed
            {
                self.settings.layout.custom_names.remove(id);
                *changed = true;
            }
        }
        // Drag reordering within the group.
        if let Some(dragged) = dragging {
            if let Some(pointer) = ui.ctx().pointer_interact_pos()
                && let Some(from) = row_rects.iter().position(|(id, _)| *id == dragged)
                && let Some(to) = row_rects
                    .iter()
                    .position(|(_, rect)| rect.contains(pointer))
                && to != from
            {
                actions.push(Action::MoveSensor(
                    group.to_owned(),
                    dragged.clone(),
                    to as i32 - from as i32,
                ));
            }
            if !ui.input(|input| input.pointer.any_down()) {
                ui.data_mut(|data| data.remove::<String>(drag_id));
            }
        }
    }

    fn section_alerts(&mut self, ui: &mut Ui, theme: &Theme) {
        kit::note(
            ui,
            theme,
            "Create per-sensor threshold alerts with cooldown and severity.",
        );
        note_gap(ui);
        let mut all_on = !self.settings.layout.alerts_disabled;
        if kit::switch_row_styled(
            ui,
            theme,
            "Enable all sensor alerts",
            &mut all_on,
            true,
            CardStyle::Highlight,
        ) {
            self.settings.layout.alerts_disabled = !all_on;
            self.mark_dirty();
            self.notify(if all_on {
                "Sensor alerts enabled."
            } else {
                "All sensor alerts disabled. Your rules are kept."
            });
        }
        note_gap(ui);
        kit::note(ui, theme, "Sensor");
        let mut options = vec![(String::new(), "Select sensor...".to_owned())];
        for (group, _) in VISIBLE_GROUPS {
            for sensor in self.group_sensors(group, false) {
                if sensor.numeric().is_none() {
                    continue;
                }
                let enabled = self
                    .settings
                    .layout
                    .alerts
                    .get(&sensor.id)
                    .is_some_and(|rule| rule.enabled);
                let label = format!(
                    "{}{}: {}",
                    if enabled { kit::TICK_PREFIX } else { "" },
                    overlay_group_name(group),
                    self.display_name(sensor)
                );
                options.push((sensor.id.clone(), label));
            }
        }
        let width = ui.available_width();
        if kit::select(
            ui,
            theme,
            "alert-sensor",
            width,
            &options,
            &mut self.alert_sensor,
        ) {
            self.alert_draft = self
                .settings
                .layout
                .alerts
                .get(&self.alert_sensor)
                .copied()
                .unwrap_or_default();
        }
        // The enable switch applies straight away; the other fields still use Save.
        if kit::switch_row(
            ui,
            theme,
            "Enable alert for selected sensor",
            &mut self.alert_draft.enabled,
        ) {
            if self.alert_sensor.is_empty() {
                self.notify_error("Select a sensor first.");
            } else {
                let enabled = self.alert_draft.enabled;
                let alerts = &mut self.settings.layout.alerts;
                if let Some(rule) = alerts.get_mut(&self.alert_sensor) {
                    rule.enabled = enabled;
                } else if enabled {
                    alerts.insert(self.alert_sensor.clone(), self.alert_draft);
                }
                self.mark_dirty();
                self.notify(if enabled { "Alert enabled." } else { "Alert disabled." });
            }
        }
        note_gap(ui);
        kit::note(ui, theme, "Condition and Threshold");
        let conditions = AlertCondition::ALL
            .iter()
            .map(|condition| (condition.symbol().to_owned(), condition.symbol().to_owned()))
            .collect::<Vec<_>>();
        let mut condition = self.alert_draft.condition.symbol().to_owned();
        let mut threshold = self.alert_draft.threshold;
        kit::two_columns(
            ui,
            8.0,
            |ui, width| {
                kit::select(
                    ui,
                    theme,
                    "alert-condition",
                    width,
                    &conditions,
                    &mut condition,
                );
            },
            |ui, width| {
                kit::number_input(
                    ui,
                    theme,
                    Id::unique("alert-threshold"),
                    &mut threshold,
                    -1.0e9..=1.0e9,
                    1,
                    "Threshold",
                    width,
                );
            },
        );
        self.alert_draft.condition = AlertCondition::ALL
            .into_iter()
            .find(|value| value.symbol() == condition)
            .unwrap_or_default();
        self.alert_draft.threshold = threshold;
        note_gap(ui);
        kit::note(ui, theme, "Cooldown (seconds) and Severity");
        let mut cooldown = self.alert_draft.cooldown_seconds as f64;
        let severities = strings(&[("warning", "Warning"), ("critical", "Critical")]);
        let mut severity = if self.alert_draft.severity == AlertSeverity::Critical {
            "critical"
        } else {
            "warning"
        }
        .to_owned();
        kit::two_columns(
            ui,
            8.0,
            |ui, width| {
                kit::number_input(
                    ui,
                    theme,
                    Id::unique("alert-cooldown"),
                    &mut cooldown,
                    1.0..=3_600.0,
                    0,
                    "Cooldown (sec)",
                    width,
                );
            },
            |ui, width| {
                kit::select(
                    ui,
                    theme,
                    "alert-severity",
                    width,
                    &severities,
                    &mut severity,
                );
            },
        );
        self.alert_draft.cooldown_seconds = cooldown as u32;
        self.alert_draft.severity = if severity == "critical" {
            AlertSeverity::Critical
        } else {
            AlertSeverity::Warning
        };
        let can_save = !self.alert_sensor.is_empty();
        let (save, delete) = kit::button_pair(
            ui,
            theme,
            ("", "Save Alert Rule", ButtonKind::Primary, true),
            ("", "Delete Alert Rule", ButtonKind::Danger, true),
        );
        if save.clicked() {
            if can_save {
                self.settings
                    .layout
                    .alerts
                    .insert(self.alert_sensor.clone(), self.alert_draft);
                self.mark_dirty();
                self.notify("Alert rule saved.");
            } else {
                self.notify_error("Select a sensor first.");
            }
        }
        if delete.clicked() && can_save {
            self.settings.layout.alerts.remove(&self.alert_sensor);
            self.alert_draft = AlertRule::default();
            self.mark_dirty();
            self.notify("Alert rule deleted.");
        }
    }

    // ----- Backup / Restore -----------------------------------------------

    fn section_backup(&mut self, ui: &mut Ui, theme: &Theme) {
        let (export, import) = kit::button_pair(
            ui,
            theme,
            ("", "Export Settings", ButtonKind::Normal, true),
            ("", "Import Settings", ButtonKind::Normal, true),
        );
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Export your settings to a file or import a previously exported settings file.",
        );
        if export.clicked() {
            self.export_settings_dialog();
        }
        if import.clicked() {
            self.import_settings_dialog();
        }
    }

    /// Windows "Save As" dialog, like the Electron download prompt.
    fn export_settings_dialog(&mut self) {
        self.save_settings_now();
        let stamp = crate::iso_timestamp_for_file();
        let picked = rfd::FileDialog::new()
            .set_title("Export Settings")
            .set_directory(platform::user_folder("Downloads"))
            .set_file_name(format!("SiR_Settings_{stamp}.json"))
            .add_filter("JSON", &["json"])
            .save_file();
        let Some(path) = picked else { return };
        let path = if path.extension().is_none() {
            path.with_extension("json")
        } else {
            path
        };
        match self.settings.export_all(&path) {
            Ok(()) => self.notify(format!("Settings exported to {}", path.display())),
            Err(error) => self.notify_error(format!("Failed to export settings: {error}")),
        }
    }

    /// Windows "Open" dialog, then the Import Settings confirmation.
    fn import_settings_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("Import Settings")
            .set_directory(platform::user_folder("Downloads"))
            .add_filter("JSON", &["json"])
            .pick_file();
        let Some(path) = picked else { return };
        match Settings::read_export(&path) {
            Ok(imported) => {
                self.pending_import = Some(Box::new(imported));
                self.dialog = Some(Dialog::ImportSettings);
            }
            Err(error) => self.notify_error(format!("Failed to import settings: {error}")),
        }
    }

    fn section_profiles(&mut self, ui: &mut Ui, theme: &Theme) {
        kit::note(ui, theme, "Profile Name (used for Save/Rename)");
        let width = ui.available_width();
        kit::text_input(
            ui,
            theme,
            &mut self.profile_name,
            "Profile name (e.g. Gaming)",
            width,
        );
        note_gap(ui);
        kit::note(ui, theme, "Saved Profiles (select one to apply)");
        let options = if self.settings.profiles.is_empty() {
            vec![(String::new(), "No profiles saved".to_owned())]
        } else {
            self.settings
                .profiles
                .keys()
                .map(|name| (name.clone(), name.clone()))
                .collect::<Vec<_>>()
        };
        if self.profile_selected.is_empty() && !self.settings.active_profile.is_empty() {
            self.profile_selected = self.settings.active_profile.clone();
        }
        if kit::select(
            ui,
            theme,
            "profile-list",
            width,
            &options,
            &mut self.profile_selected,
        ) {
            self.profile_name = self.profile_selected.clone();
        }
        let mut changed = false;
        let (apply, save) = kit::button_pair(
            ui,
            theme,
            ("", "Apply Profile", ButtonKind::Primary, true),
            ("", "Save Current as Profile", ButtonKind::Primary, true),
        );
        if apply.clicked() {
            let name = self.profile_selected.clone();
            if self.settings.load_profile(&name) {
                self.apply_hotkey();
                changed = true;
                self.notify(format!("Profile {name} applied."));
            }
        }
        if save.clicked() {
            let name = self.profile_name.clone();
            match self.settings.save_profile(&name) {
                Ok(()) => {
                    self.profile_selected = name.trim().to_owned();
                    changed = true;
                    self.notify(format!("Profile {} saved.", name.trim()));
                }
                Err(error) => self.notify_error(error),
            }
        }
        let (rename, delete) = kit::button_pair(
            ui,
            theme,
            ("", "Rename Profile", ButtonKind::Normal, true),
            ("", "Delete Profile", ButtonKind::Danger, true),
        );
        if rename.clicked() {
            let (from, to) = (self.profile_selected.clone(), self.profile_name.clone());
            match self.settings.rename_profile(&from, &to) {
                Ok(()) => {
                    self.profile_selected = to.trim().to_owned();
                    changed = true;
                }
                Err(error) => self.notify_error(error),
            }
        }
        if delete.clicked() {
            let name = self.profile_selected.clone();
            self.settings.delete_profile(&name);
            self.profile_selected.clear();
            changed = true;
        }
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Profiles store your current app setup and can be switched quickly.",
        );
        if changed {
            self.mark_dirty();
        }
    }

    // ----- Connectivity ---------------------------------------------------

    fn section_web(&mut self, ui: &mut Ui, theme: &Theme) {
        let mut running = self.web_running;
        if kit::switch_row(ui, theme, "Enable Browser View", &mut running) {
            if running {
                self.start_web_monitor();
            } else {
                self.stop_web_monitor();
            }
            self.mark_dirty();
        }
        let mut changed = false;
        changed |= kit::switch_row(
            ui,
            theme,
            "Auto-start on app launch",
            &mut self.settings.web_monitor.auto_start,
        );
        {
            let width = ui.available_width();
            let port_width = 110.0;
            let web = &mut self.settings.web_monitor;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                changed |= kit::text_input(
                    ui,
                    theme,
                    &mut web.host,
                    "Host (e.g. 127.0.0.1 or 0.0.0.0)",
                    width - port_width - 8.0,
                )
                .changed();
                let mut port = web.port as f64;
                if kit::number_input(
                    ui,
                    theme,
                    Id::unique("web-port"),
                    &mut port,
                    1_024.0..=65_535.0,
                    0,
                    "17381",
                    port_width,
                ) {
                    web.port = port as u16;
                    changed = true;
                }
            });
        }
        changed |= kit::switch_row(
            ui,
            theme,
            "Require Access Token",
            &mut self.settings.web_monitor.require_auth,
        );
        let width = ui.available_width();
        changed |= kit::text_input(
            ui,
            theme,
            &mut self.settings.web_monitor.auth_token,
            "Access token for remote clients",
            width,
        )
        .changed();
        changed |= kit::switch_row(
            ui,
            theme,
            "Read-only mode (API only)",
            &mut self.settings.web_monitor.read_only,
        );
        let (generate, copy) = kit::button_pair(
            ui,
            theme,
            ("", "Generate New Token", ButtonKind::Normal, true),
            ("", "Copy Token", ButtonKind::Normal, true),
        );
        if generate.clicked() {
            self.settings.web_monitor.auth_token = generate_token();
            changed = true;
        }
        if copy.clicked() {
            ui.ctx()
                .copy_text(self.settings.web_monitor.auth_token.clone());
            self.notify("Token copied.");
        }
        let (apply, open) = kit::button_pair(
            ui,
            theme,
            ("", "Apply Web Settings", ButtonKind::Primary, true),
            ("", "Open in Browser", ButtonKind::Normal, true),
        );
        if apply.clicked() {
            self.save_settings_now();
            if self.web_running || self.settings.web_monitor.enabled {
                self.stop_web_monitor();
                self.start_web_monitor();
            }
            self.notify("Web settings applied.");
        }
        if open.clicked() {
            if self.web_running {
                let _ = bridge::open_external(&self.web_url());
            } else {
                self.notify("Web Monitor is not running. Enable Browser View first.");
            }
        }
        kit::note(ui, theme, &self.web_status.clone());
        let web = &self.settings.web_monitor;
        let local_only = matches!(web.host.trim(), "127.0.0.1" | "localhost" | "::1" | "[::1]");
        if !local_only && !web.require_auth {
            kit::note_colored(
                ui,
                theme,
                "Warning: the Web Monitor is reachable from other devices on your network without an access token.",
                theme.critical,
            );
        }
        note_gap(ui);
        let job = {
            let mut job = egui::text::LayoutJob::default();
            let regular = kit::regular(theme, 11.0);
            let color = kit::secondary(theme);
            let format = |font: egui::FontId| egui::TextFormat {
                font_id: font,
                color,
                ..Default::default()
            };
            job.append("Use host ", 0.0, format(regular.clone()));
            job.append("0.0.0.0", 0.0, format(kit::bold(theme, 11.0)));
            job.append(
                " to allow other devices on your network.",
                0.0,
                format(regular),
            );
            job.wrap.max_width = ui.available_width();
            job
        };
        ui.add(egui::Label::new(job).wrap());
        if changed {
            self.mark_dirty();
        }
    }

    // ----- App Behavior ---------------------------------------------------

    fn section_startup(&mut self, ui: &mut Ui, theme: &Theme) {
        let keys = [
            "launchAtStartup",
            "launchAsAdministrator",
            "startMinimized",
            "minimizeToTray",
            "closeToTray",
        ];
        let labels = [
            "Start app with Windows",
            "Launch app as administrator",
            "Start minimized",
            "Minimize to system tray",
            "Close to system tray",
        ];
        let mut values = keys.map(|key| self.behavior_flag(key));
        let mut items = labels
            .iter()
            .zip(values.iter_mut())
            .map(|(label, value)| (*label, value))
            .collect::<Vec<_>>();
        if let Some(index) = kit::switch_grid(ui, theme, 205.0, &mut items, true) {
            self.set_behavior(keys[index], Value::Bool(values[index]));
        }
        // `.startup-delay-row`.
        let width = ui.available_width();
        let height = 42.0f32.max(kit::field_height(theme) + 6.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        ui.painter().rect(
            rect,
            10.0,
            kit::card_fill(theme),
            Stroke::new(1.0, kit::card_border(theme)),
            StrokeKind::Inside,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 11.0, rect.center().y),
            Align2::LEFT_CENTER,
            "Startup delay (seconds)",
            kit::medium(theme, 12.0),
            theme.text,
        );
        let field = Rect::from_min_size(
            Pos2::new(
                rect.right() - 11.0 - 110.0,
                rect.center().y - kit::field_height(theme) / 2.0,
            ),
            Vec2::new(110.0, kit::field_height(theme)),
        );
        let mut delay = self
            .behavior
            .get("startupDelaySeconds")
            .and_then(Value::as_u64)
            .unwrap_or(0) as f64;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
        if kit::number_input(
            &mut child,
            theme,
            Id::unique("startup-delay"),
            &mut delay,
            0.0..=60.0,
            0,
            "0",
            110.0,
        ) {
            self.set_behavior("startupDelaySeconds", json!(delay as u64));
        }
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Delay app window startup by this many seconds (0-60). Administrator launch takes effect on the next start and displays a Windows UAC prompt.",
        );
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "When close to tray is enabled, use the tray icon menu to quit the app.",
        );
    }

    fn section_performance(&mut self, ui: &mut Ui, theme: &Theme) {
        let mut disabled = self.behavior_flag("disableGpuAcceleration");
        if kit::switch_row(ui, theme, "Disable hardware acceleration", &mut disabled) {
            self.set_behavior("disableGpuAcceleration", Value::Bool(disabled));
        }
        note_gap(ui);
        kit::note(
            ui,
            theme,
            {
                let running_software = crate::SOFTWARE_RENDERING.load(std::sync::atomic::Ordering::Relaxed);
                match (running_software, disabled) {
                    (false, false) => "Hardware acceleration status: Enabled (OpenGL).",
                    (false, true) => "Hardware acceleration status: Software rendering after the next restart.",
                    (true, true) => "Hardware acceleration status: Disabled (software rendering, no GPU memory used).",
                    (true, false) => "Hardware acceleration status: OpenGL after the next restart.",
                }
            },
        );
        let cache = crate::cache_directory();
        let size = crate::directory_size(&cache);
        if kit::button(
            ui,
            theme,
            icon::TRASH3,
            "Clear App Cache",
            ButtonKind::Normal,
        )
        .clicked()
        {
            let _ = std::fs::remove_dir_all(&cache);
            self.notify("App cache cleared.");
        }
        note_gap(ui);
        kit::note(
            ui,
            theme,
            &format!("Cache size: {}", crate::format_bytes(size)),
        );
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Disabling hardware acceleration draws SiR on the processor instead of the graphics card, so it uses almost no GPU memory but more CPU while the window is open. Use it to save GPU memory or for GPU-driver problems; it takes effect after restarting SiR. Clearing the cache removes regenerable sensor-catalog data only; profiles, layouts, sensor choices, and custom names are preserved.",
        );
    }

    fn section_logging(&mut self, ui: &mut Ui, theme: &Theme) {
        let mut logging = self.behavior_flag("enableFileLogging");
        if kit::switch_row(ui, theme, "Enable readable file logging", &mut logging) {
            self.set_behavior("enableFileLogging", Value::Bool(logging));
        }
        let mut advanced = self.behavior_flag("enableAdvancedLogging");
        ui.add_enabled_ui(logging, |ui| {
            if kit::switch_row(ui, theme, "Advanced logging", &mut advanced) {
                self.set_behavior("enableAdvancedLogging", Value::Bool(advanced));
            }
        });
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Advanced logging adds DEBUG entries on top of the standard log: a performance line every 30 seconds (sensor read time, hardware refresh time, devices skipped, sensors in use, SiR CPU and memory), sensors that appear or disappear, every FPS capture switch with its method, memory releases, and window and tray changes. It makes the log grow faster; turn it off when you're done troubleshooting.",
        );
        note_gap(ui);
        let (open, clear) = kit::button_pair(
            ui,
            theme,
            (
                icon::FOLDER2_OPEN,
                " Open Logs Folder",
                ButtonKind::Normal,
                logging,
            ),
            (
                icon::FILE_EARMARK_X,
                " Clear Current Log",
                ButtonKind::Normal,
                logging,
            ),
        );
        if open.clicked() {
            let _ = self.bridge.invoke("logging:open-folder", Vec::new());
        }
        if clear.clicked() {
            let _ = self.bridge.invoke("logging:clear", Vec::new());
            self.notify("Current log cleared.");
        }
        note_gap(ui);
        let status = if logging {
            self.bridge
                .invoke("logging:get-status", Vec::new())
                .ok()
                .and_then(|status| {
                    status
                        .get("filePath")
                        .and_then(Value::as_str)
                        .map(|path| format!("Readable file logging is enabled: {path}"))
                })
                .unwrap_or_else(|| "Readable file logging is enabled.".to_owned())
        } else {
            "Readable file logging is disabled. Crash recovery remains active.".to_owned()
        };
        kit::note(ui, theme, &status);
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Crash recovery is always active. SiR restarts stalled sensor hosts and uses an external watchdog to return fans to BIOS control and restart the application after an unrecoverable crash or hang.",
        );
        note_gap(ui);
        kit::note(
            ui,
            theme,
            "Logs include startup and hardware context, sensor discovery milestones, collector/FPS/provider state, slow-read warnings, recovery actions, and important web, overlay, fan-control, profile, settings, and diagnostic activity. Live sensor values are not written every refresh. Logs rotate automatically at 5 MB. SiR first uses a Logs folder beside the installed executable; if Windows blocks writes there, it reports and uses the per-user app-data Logs folder instead.",
        );
    }

    fn section_about(&mut self, ui: &mut Ui, theme: &Theme) {
        let components = crate::component_versions();
        let pawn_io = match self.hardware_access["version"].as_str() {
            Some(version) if !version.is_empty() => version
                .strip_suffix(".0")
                .filter(|short| short.matches('.').count() >= 2)
                .unwrap_or(version)
                .to_owned(),
            _ => "Not installed".to_owned(),
        };
        let bundled = self.hardware_access["bundledVersion"].as_str().unwrap_or("").to_owned();
        let rows: [(&str, String, String); 4] = [
            (
                "SiR System Monitor",
                env!("CARGO_PKG_VERSION").to_owned(),
                "This app".to_owned(),
            ),
            (
                "LibreHardwareMonitor",
                components.lhm.clone().unwrap_or_else(|| "Not found".into()),
                "Hardware sensor library used by the sensor host".to_owned(),
            ),
            (
                "PawnIO driver",
                pawn_io,
                if bundled.is_empty() {
                    "Low-level hardware access driver".to_owned()
                } else {
                    format!("Low-level hardware access driver; SiR includes {bundled}")
                },
            ),
            (
                "PresentMon",
                components.present_mon.clone().unwrap_or_else(|| "Not found".into()),
                "FPS and frame time capture".to_owned(),
            ),
        ];
        let width = ui.available_width();
        for (name, version, detail) in rows {
            egui::Frame::new()
                .fill(kit::card_fill(theme))
                .stroke(Stroke::new(1.0, kit::card_border(theme)))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    let inner = width - 24.0;
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(inner - 130.0);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new(name)
                                    .font(kit::bold(theme, 13.0))
                                    .color(theme.text),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(detail)
                                        .font(kit::medium(theme, 11.5))
                                        .color(kit::secondary(theme)),
                                )
                                .wrap(),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(version)
                                    .font(kit::bold(theme, 13.0))
                                    .color(theme.accent_light),
                            );
                        });
                    });
                });
        }
    }

    fn section_updates(&mut self, ui: &mut Ui, theme: &Theme) {
        let mut auto = self.behavior_flag("autoCheckForUpdates");
        if kit::switch_row(ui, theme, "Auto-check for updates on startup", &mut auto) {
            self.set_behavior("autoCheckForUpdates", Value::Bool(auto));
        }
        let release_url = self
            .update_status
            .as_ref()
            .and_then(|status| status.as_ref().ok())
            .and_then(|status| status["releaseUrl"].as_str())
            .map(str::to_owned);
        let ctx = ui.ctx().clone();
        let (check, open) = kit::button_pair(
            ui,
            theme,
            (
                "",
                "Check for Updates",
                ButtonKind::Primary,
                self.update_receiver.is_none(),
            ),
            (
                "",
                "Open Latest Release",
                ButtonKind::Normal,
                release_url.is_some(),
            ),
        );
        if check.clicked() {
            self.check_for_updates(&ctx);
        }
        if open.clicked()
            && let Some(url) = release_url
        {
            let _ = bridge::open_external(&url);
        }
        let available = self
            .update_status
            .as_ref()
            .and_then(|status| status.as_ref().ok())
            .filter(|status| status["updateAvailable"].as_bool().unwrap_or(false))
            .cloned();
        if let Some(status) = &available {
            note_gap(ui);
            let ready = matches!(self.update_installer, Some(Ok(_)));
            let downloading = self.update_download.is_some();
            let (download, install) = kit::button_pair(
                ui,
                theme,
                ("", "Download Update", ButtonKind::Primary, !downloading && !ready),
                ("", "Install and Restart", ButtonKind::Primary, ready),
            );
            if download.clicked() {
                self.download_update(&ctx);
            }
            if install.clicked() {
                self.install_update();
            }
            let size = status["size"].as_u64().unwrap_or(0);
            let progress = match (&self.update_download, &self.update_installer) {
                (Some((bytes, _)), _) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                    let bytes = bytes.load(std::sync::atomic::Ordering::Relaxed);
                    Some(if size > 0 {
                        format!("Downloading... {:.0}% of {:.1} MB", bytes as f64 * 100.0 / size as f64, size as f64 / 1_048_576.0)
                    } else {
                        format!("Downloading... {:.1} MB", bytes as f64 / 1_048_576.0)
                    })
                }
                (None, Some(Ok(_))) => Some(
                    "The installer is downloaded and its checksum matches. Install and Restart closes SiR, returns fans to BIOS control and opens the installer."
                        .to_owned(),
                ),
                (None, Some(Err(error))) => Some(error.clone()),
                _ => None,
            };
            if let Some(progress) = progress {
                note_gap(ui);
                kit::note(ui, theme, &progress);
            }
        }
        let text = match &self.update_status {
            _ if self.update_receiver.is_some() => "Checking for updates...".to_owned(),
            Some(Ok(status)) if status["updateAvailable"].as_bool().unwrap_or(false) => {
                format!(
                    "Update available: version {} (you have {}).",
                    status["latestVersion"].as_str().unwrap_or("?"),
                    env!("CARGO_PKG_VERSION")
                )
            }
            Some(Ok(_)) => format!(
                "You are on the latest version ({}).",
                env!("CARGO_PKG_VERSION")
            ),
            Some(Err(error)) => format!("Update check failed: {error}"),
            None => "Update check not run yet.".to_owned(),
        };
        note_gap(ui);
        kit::note(ui, theme, &text);
    }
}

/// One `.overlay-slider-row` card: caption + value pill, then the slider.
fn overlay_slider(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    output: &str,
    id: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
) -> bool {
    let width = ui.available_width();
    let caption = ui
        .painter()
        .layout_no_wrap(label.to_owned(), kit::bold(theme, 10.0), theme.text);
    let pill_text = ui.painter().layout_no_wrap(
        output.to_owned(),
        egui::FontId::new(
            9.0 * kit::scale(theme),
            egui::FontFamily::Name("mono".into()),
        ),
        theme.accent_light,
    );
    let header_height = caption.size().y.max(pill_text.size().y + 6.0);
    let height = 9.0 + header_height + 6.0 + 18.0 + 10.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect_filled(rect, 9.0, kit::card_fill(theme));
    let header_center = rect.top() + 9.0 + header_height / 2.0;
    ui.painter().galley(
        Pos2::new(rect.left() + 10.0, header_center - caption.size().y / 2.0),
        caption,
        theme.text,
    );
    let pill = Rect::from_min_size(
        Pos2::new(
            rect.right() - 10.0 - pill_text.size().x - 12.0,
            header_center - pill_text.size().y / 2.0 - 3.0,
        ),
        Vec2::new(pill_text.size().x + 12.0, pill_text.size().y + 6.0),
    );
    ui.painter().rect_filled(
        pill,
        pill.height() / 2.0,
        theme
            .accent
            .gamma_multiply(0.11)
            .lerp_to_gamma(Color32::BLACK, 0.3),
    );
    ui.painter().galley(
        Pos2::new(pill.left() + 6.0, pill.top() + 3.0),
        pill_text,
        theme.accent_light,
    );
    let slider_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.bottom() - 10.0 - 18.0),
        Vec2::new(width - 20.0, 18.0),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(slider_rect));
    kit::slider(
        &mut child,
        theme,
        Id::unique(("overlay-slider", id)),
        value,
        range,
        step,
        4.0,
        14.0,
        true,
    )
    .changed()
}

/// A dark checkbox-label card (`.checkbox-label`).
fn paint_checkbox_card(ui: &Ui, theme: &Theme, rect: Rect, hovered: bool) {
    let fill = if hovered {
        kit::card_fill(theme).lerp_to_gamma(theme.accent, 0.1)
    } else {
        kit::card_fill(theme)
    };
    let border = if hovered {
        theme.accent.lerp_to_gamma(Color32::WHITE, 0.45)
    } else {
        kit::card_border(theme)
    };
    ui.painter().rect(
        rect,
        10.0,
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
}

/// A native-looking 16px checkbox tinted with the accent colour (`accent-color`).
fn paint_checkbox(ui: &Ui, theme: &Theme, left_center: Pos2, checked: bool) {
    let rect = Rect::from_min_size(
        Pos2::new(left_center.x, left_center.y - 8.0),
        Vec2::splat(16.0),
    );
    if checked {
        ui.painter().rect_filled(rect, 3.0, theme.accent);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon::CHECK_LG,
            Theme::fixed_icon(13.0),
            Color32::BLACK,
        );
    } else {
        ui.painter().rect(
            rect,
            3.0,
            if theme.dark {
                Color32::from_rgb(0x3b, 0x3b, 0x3b)
            } else {
                Color32::WHITE
            },
            Stroke::new(1.0, Color32::from_rgb(0x76, 0x76, 0x76)),
            StrokeKind::Inside,
        );
    }
}

/// `.sensor-order-btn`: small square button (rename ✎ and reset ↺).
fn small_square(
    ui: &mut Ui,
    theme: &Theme,
    rect: Rect,
    glyph: &str,
    enabled: bool,
    id: Id,
) -> egui::Response {
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && response.hovered();
    let alpha = if enabled { 1.0 } else { 0.45 };
    ui.painter().rect(
        rect,
        5.0,
        if theme.dark {
            Color32::from_rgb(0x11, 0x11, 0x11)
        } else {
            Color32::WHITE
        },
        Stroke::new(
            1.0,
            if hovered {
                theme.accent
            } else {
                kit::card_border(theme).gamma_multiply(1.4 * alpha)
            },
        ),
        StrokeKind::Inside,
    );
    let font = if glyph.chars().all(|c| (c as u32) >= 0xF000) {
        kit::icon_font(theme, 11.0)
    } else {
        kit::regular(theme, 12.0)
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        font,
        if hovered {
            theme.accent_light
        } else {
            theme.text.gamma_multiply(alpha)
        },
    );
    response.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
}

fn generate_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let state = std::collections::hash_map::RandomState::new();
    let mut parts = String::new();
    for salt in 0..2u64 {
        let mut hasher = state.build_hasher();
        hasher.write_u64(salt);
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or_default(),
        );
        hasher.write_u32(std::process::id());
        parts.push_str(&format!("{:016x}", hasher.finish()));
    }
    parts
}
