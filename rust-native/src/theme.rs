//! Palette, fonts, icons and the custom widgets that reproduce the Electron look
//! (black page, #111 cards with #444 outlines, bold Segoe UI labels, Consolas values,
//! rounded pill buttons and Bootstrap Icons glyphs).
//!
//! This is a small widget kit: not every glyph or helper is used by every screen.
#![allow(dead_code)]

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak,
    Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::config::{Layout, font_scale, theme_colors};

const ICON_FONT: &[u8] = include_bytes!("../assets/bootstrap-icons.ttf");

/// Bootstrap Icons 1.11 code points used by the interface.
pub mod icon {
    pub const GRAPH_UP_ARROW: &str = "\u{F673}";
    pub const CPU: &str = "\u{F2D6}";
    pub const GPU_CARD: &str = "\u{F6E2}";
    pub const MEMORY: &str = "\u{F6E3}";
    pub const PLUG: &str = "\u{F4F7}";
    pub const FAN: &str = "\u{F670}";
    pub const ETHERNET: &str = "\u{F6D5}";
    pub const BROADCAST: &str = "\u{F1D6}";
    pub const BROADCAST_PIN: &str = "\u{F1D5}";
    pub const DEVICE_HDD: &str = "\u{F6F9}";
    pub const ACTIVITY: &str = "\u{F66B}";
    pub const SLIDERS: &str = "\u{F56B}";
    pub const GRID_1X2_FILL: &str = "\u{F3F3}";
    pub const ARROW_COUNTERCLOCKWISE: &str = "\u{F117}";
    pub const GLOBE: &str = "\u{F3EE}";
    pub const DISCORD: &str = "\u{F300}";
    pub const DISPLAY: &str = "\u{F302}";
    pub const CLIPBOARD2_PULSE_FILL: &str = "\u{F72F}";
    pub const BOOK: &str = "\u{F194}";
    pub const GEAR: &str = "\u{F3E5}";
    pub const ARROW_LEFT: &str = "\u{F12F}";
    pub const ARROW_RIGHT: &str = "\u{F138}";
    pub const SEARCH: &str = "\u{F52A}";
    pub const CHEVRON_DOWN: &str = "\u{F282}";
    pub const CHEVRON_UP: &str = "\u{F286}";
    pub const CARET_DOWN_FILL: &str = "\u{F229}";
    pub const CARET_UP_FILL: &str = "\u{F235}";
    pub const PALETTE_FILL: &str = "\u{F4B0}";
    pub const PALETTE2: &str = "\u{F4B2}";
    pub const GRID_3X3_GAP_FILL: &str = "\u{F3F8}";
    pub const FONTS: &str = "\u{F3DA}";
    pub const STARS: &str = "\u{F589}";
    pub const PC_DISPLAY_HORIZONTAL: &str = "\u{F6A5}";
    pub const THERMOMETER_HALF: &str = "\u{F5CD}";
    pub const BRUSH: &str = "\u{F1D8}";
    pub const ARROW_REPEAT: &str = "\u{F130}";
    pub const HDD_STACK_FILL: &str = "\u{F410}";
    pub const EYE_FILL: &str = "\u{F33E}";
    pub const EYE_SLASH: &str = "\u{F340}";
    pub const LIST_CHECK: &str = "\u{F473}";
    pub const BELL_FILL: &str = "\u{F189}";
    pub const SHIELD_CHECK: &str = "\u{F52F}";
    pub const CLOUD_ARROW_UP_FILL: &str = "\u{F296}";
    pub const CLOUD_ARROW_DOWN_FILL: &str = "\u{F294}";
    pub const BOOKMARKS_FILL: &str = "\u{F1A3}";
    pub const CHAT_DOTS: &str = "\u{F24A}";
    pub const WINDOW_STACK: &str = "\u{F6D2}";
    pub const SPEEDOMETER2: &str = "\u{F580}";
    pub const X_LG: &str = "\u{F659}";
    pub const INFO_CIRCLE: &str = "\u{F431}";
    pub const STOPWATCH: &str = "\u{F597}";
    pub const PLUS: &str = "\u{F4FE}";
    pub const DASH: &str = "\u{F2EA}";
    pub const BEZIER2: &str = "\u{F18C}";
    pub const CHECK2_CIRCLE: &str = "\u{F270}";
    pub const BOX_ARROW_UP_RIGHT: &str = "\u{F1C5}";
    pub const SLIDERS2_VERTICAL: &str = "\u{F788}";
    pub const LIFE_PRESERVER: &str = "\u{F467}";
    pub const FILE_EARMARK_ZIP_FILL: &str = "\u{F390}";
    pub const WINDOW: &str = "\u{F620}";
    pub const TRASH3: &str = "\u{F78B}";
    pub const FOLDER2_OPEN: &str = "\u{F3D8}";
    pub const KEY_FILL: &str = "\u{F44E}";
    pub const COPY: &str = "\u{F759}";
    pub const PENCIL: &str = "\u{F4CB}";
    pub const EXCLAMATION_TRIANGLE_FILL: &str = "\u{F33A}";
    pub const CIRCLE_FILL: &str = "\u{F287}";
    pub const CHECK_LG: &str = "\u{F633}";
    pub const CARET_RIGHT_FILL: &str = "\u{F231}";
    pub const SUN_FILL: &str = "\u{F5A1}";
    pub const MOON_STARS_FILL: &str = "\u{F495}";
    pub const LAYOUT_TEXT_WINDOW: &str = "\u{F464}";
    pub const ARROWS_ANGLE_EXPAND: &str = "\u{F14A}";
    pub const TOGGLES: &str = "\u{F5D9}";
    pub const LIST_OL: &str = "\u{F475}";
    pub const LIGHTNING_CHARGE_FILL: &str = "\u{F46C}";
    pub const GRIP_VERTICAL: &str = "\u{F3FE}";
    pub const EYE: &str = "\u{F341}";
    pub const FILE_EARMARK_X: &str = "\u{F38F}";
    pub const SHIELD_LOCK_FILL: &str = "\u{F537}";
    pub const INFO_CIRCLE_FILL: &str = "\u{F430}";
}

/// Card icon per dashboard group ("wide" icon set from the Electron build).
pub fn group_icon(group: &str) -> &'static str {
    match group {
        "fps" => icon::GRAPH_UP_ARROW,
        "cpu" => icon::CPU,
        "gpu" => icon::GPU_CARD,
        "ram" => icon::MEMORY,
        "psu" => icon::PLUG,
        "fans" => icon::FAN,
        "network" => icon::ETHERNET,
        "latency" => icon::BROADCAST,
        "drives" => icon::DEVICE_HDD,
        "app" => icon::ACTIVITY,
        _ => icon::SLIDERS,
    }
}

/// Card icon per dashboard group and style: the Web Monitor's `groupIconsByMode`.
pub fn group_icon_for(style: &str, group: &str) -> &'static str {
    let set: [&'static str; 11] = match crate::ui_dashboard::view_mode(style) {
        // fps, cpu, gpu, ram, psu, fans, network, latency, drives, app, other
        "compact" => ["\u{F580}", "\u{F580}", "\u{F15F}", "\u{F2EE}", "\u{F46D}", "\u{F61D}", "\u{F61C}", "\u{F1D6}", "\u{F411}", "\u{F580}", "\u{F589}"],
        "wide" => ["\u{F673}", "\u{F2D6}", "\u{F6E2}", "\u{F6E3}", "\u{F4F7}", "\u{F670}", "\u{F6D5}", "\u{F1D6}", "\u{F6F9}", "\u{F66B}", "\u{F56B}"],
        "terminal" => ["\u{F66B}", "\u{F5C2}", "\u{F6A5}", "\u{F2EB}", "\u{F187}", "\u{F130}", "\u{F6EB}", "\u{F66B}", "\u{F6FA}", "\u{F5C2}", "\u{F70E}"],
        "rail" => ["\u{F45D}", "\u{F2D5}", "\u{F6E2}", "\u{F6E3}", "\u{F4F6}", "\u{F670}", "\u{F3EF}", "\u{F1D5}", "\u{F6F8}", "\u{F6D2}", "\u{F5DB}"],
        "glass" => ["\u{F30C}", "\u{F2D6}", "\u{F6E2}", "\u{F2EE}", "\u{F46F}", "\u{F61D}", "\u{F61C}", "\u{F66B}", "\u{F411}", "\u{F30C}", "\u{F589}"],
        "split" => ["\u{F3F5}", "\u{F2D5}", "\u{F6E2}", "\u{F6E3}", "\u{F4F6}", "\u{F670}", "\u{F6D5}", "\u{F1D6}", "\u{F6F9}", "\u{F3F5}", "\u{F56B}"],
        "status" => ["\u{F52F}", "\u{F2D5}", "\u{F6E2}", "\u{F6E3}", "\u{F4F6}", "\u{F670}", "\u{F882}", "\u{F66B}", "\u{F6F8}", "\u{F52F}", "\u{F270}"],
        _ => ["\u{F3F2}", "\u{F2D5}", "\u{F6E2}", "\u{F6E3}", "\u{F4F6}", "\u{F670}", "\u{F3EE}", "\u{F1D5}", "\u{F6F8}", "\u{F6D2}", "\u{F5DB}"],
    };
    let index = ["fps", "cpu", "gpu", "ram", "psu", "fans", "network", "latency", "drives", "app"]
        .iter()
        .position(|value| *value == group)
        .unwrap_or(10);
    set[index]
}

pub fn rgb(value: [u8; 3]) -> Color32 {
    Color32::from_rgb(value[0], value[1], value[2])
}

pub const FONT_FAMILIES: &[(&str, &str)] = &[
    ("segoe", "Segoe UI"),
    ("arial", "Arial"),
    ("verdana", "Verdana"),
    ("tahoma", "Tahoma"),
    ("georgia", "Georgia"),
    ("calibri", "Calibri"),
    ("trebuchet", "Trebuchet MS"),
    ("cambria", "Cambria"),
    ("garamond", "Garamond"),
    ("consolas", "Consolas"),
    ("monospace", "Courier New"),
];

pub const FONT_SIZES: &[(&str, &str)] = &[
    ("small", "Small"),
    ("medium", "Medium"),
    ("large", "Large"),
    ("xlarge", "Extra Large"),
    ("xxlarge", "Huge"),
];

pub const STYLES: &[(&str, &str)] = &[
    ("classic", "Classic"),
    ("neon", "Neon"),
    ("minimal", "Minimal"),
    ("terminal", "Terminal"),
    ("rail", "Accent Rail"),
    ("glass", "Soft Glass"),
    ("split", "Split Header"),
    ("tags", "Status Tags"),
];

/// The resolved colours and fonts for one frame.
#[derive(Clone, Debug)]
pub struct Theme {
    pub scale: f32,
    pub dark: bool,
    pub accent: Color32,
    pub accent_light: Color32,
    pub bg: Color32,
    pub header_bg: Color32,
    pub card: Color32,
    pub outline: Color32,
    pub title_sep: Color32,
    pub row_sep: Color32,
    pub label: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub value: Color32,
    pub graph: Color32,
    pub title: Color32,
    pub icon: Color32,
    pub panel: Color32,
    pub panel_card: Color32,
    pub panel_card_open: Color32,
    pub panel_row: Color32,
    pub settings_accent: Color32,
    pub settings_icon: Color32,
    pub button: Color32,
    pub button_hover: Color32,
    pub button_border: Color32,
    pub input: Color32,
    pub input_border: Color32,
    pub tint: Color32,
    pub warning: Color32,
    pub critical: Color32,
    pub bold: bool,
    pub mono_values: bool,
    pub glow: bool,
    pub style: String,
    pub motion: crate::motion::Motion,
}

impl Theme {
    pub fn from_layout(layout: &Layout, system_dark: bool) -> Self {
        let dark = match layout.mode.as_str() {
            "light" => false,
            "system" => system_dark,
            _ => true,
        };
        let (accent, light) = theme_colors(&layout.theme);
        let palette = &layout.palette;
        let accent = rgb(accent);
        let accent_light = rgb(light);
        let mut theme = Self {
            scale: font_scale(&layout.font_size) / 1.28,
            dark,
            accent,
            accent_light,
            bg: rgb(palette.background),
            header_bg: Color32::from_rgb(0x13, 0x13, 0x13),
            card: rgb(palette.card),
            outline: rgb(palette.outline),
            title_sep: Color32::from_rgb(0x20, 0x20, 0x20),
            row_sep: Color32::from_rgb(0x1c, 0x1c, 0x1c),
            label: rgb(palette.label),
            text: rgb(palette.font),
            muted: Color32::from_rgb(0xa8, 0xad, 0xaa),
            value: rgb(palette.value),
            graph: rgb(palette.graph),
            title: rgb(palette.header),
            icon: rgb(palette.icon),
            panel: rgb(palette.settings_panel),
            panel_card: Color32::from_rgb(0x27, 0x27, 0x27),
            panel_card_open: Color32::from_rgb(0x2b, 0x38, 0x30),
            panel_row: Color32::from_rgb(0x12, 0x12, 0x12),
            settings_accent: rgb(palette.settings_accent),
            settings_icon: rgb(palette.settings_icon),
            button: Color32::from_rgb(0x1c, 0x1c, 0x1c),
            button_hover: Color32::from_rgb(0x26, 0x26, 0x26),
            button_border: Color32::from_rgb(0x33, 0x33, 0x33),
            input: Color32::from_rgb(0x05, 0x05, 0x05),
            input_border: Color32::from_rgb(0x33, 0x33, 0x33),
            tint: accent.gamma_multiply(0.16),
            warning: Color32::from_rgb(0xf7, 0xcf, 0x62),
            critical: Color32::from_rgb(0xff, 0x6b, 0x6b),
            bold: layout.bold,
            mono_values: layout.mono_values,
            glow: !layout.disable_glow,
            style: layout.style.clone(),
            motion: crate::motion::Motion::from_settings(&layout.animations),
        };
        if !dark {
            theme.bg = Color32::from_rgb(0xec, 0xee, 0xed);
            theme.header_bg = Color32::from_rgb(0xff, 0xff, 0xff);
            theme.card = Color32::from_rgb(0xff, 0xff, 0xff);
            theme.outline = Color32::from_rgb(0xc9, 0xce, 0xcb);
            theme.title_sep = Color32::from_rgb(0xe2, 0xe5, 0xe3);
            theme.row_sep = Color32::from_rgb(0xec, 0xee, 0xed);
            theme.label = Color32::from_rgb(0x1d, 0x21, 0x1f);
            theme.text = Color32::from_rgb(0x1d, 0x21, 0x1f);
            theme.muted = Color32::from_rgb(0x5d, 0x64, 0x60);
            theme.value = accent;
            theme.title = accent;
            theme.icon = accent;
            theme.panel = Color32::from_rgb(0xf4, 0xf5, 0xf4);
            theme.panel_card = Color32::from_rgb(0xff, 0xff, 0xff);
            theme.panel_card_open = accent.gamma_multiply(0.12);
            theme.panel_row = Color32::from_rgb(0xfa, 0xfa, 0xfa);
            theme.button = Color32::from_rgb(0xf3, 0xf4, 0xf3);
            theme.button_hover = Color32::from_rgb(0xe6, 0xe9, 0xe7);
            theme.button_border = Color32::from_rgb(0xcf, 0xd3, 0xd0);
            theme.input = Color32::WHITE;
            theme.input_border = Color32::from_rgb(0xc9, 0xce, 0xcb);
            theme.settings_icon = accent;
        }
        theme
    }

    /// The Control Panel sidebar draws with the Settings palette: Electron sets `--accent` to
    /// the Settings Accent Color and `--accent-light` to the Settings Icon Color inside `.sidebar`.
    pub fn for_settings(&self) -> Self {
        let mut theme = self.clone();
        let mix = |a: Color32, b: Color32, t: f32| {
            let c = |x: u8, y: u8| (x as f32 * t + y as f32 * (1.0 - t)).round() as u8;
            Color32::from_rgb(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
        };
        theme.accent = self.settings_accent;
        theme.accent_light = self.settings_icon;
        theme.icon = self.settings_icon;
        theme.tint = self.settings_accent.gamma_multiply(0.16);
        theme.panel_card_open = if self.dark {
            mix(self.settings_accent, self.panel_card, 0.12)
        } else {
            self.settings_accent.gamma_multiply(0.12)
        };
        theme
    }

    pub fn px(&self, value: f32) -> f32 {
        (value * self.scale).round()
    }

    pub fn bold_font(&self, size: f32) -> FontId {
        FontId::new(self.px(size), FontFamily::Name("bold".into()))
    }

    pub fn semibold_font(&self, size: f32) -> FontId {
        FontId::new(self.px(size), FontFamily::Name("semibold".into()))
    }

    pub fn regular_font(&self, size: f32) -> FontId {
        FontId::new(self.px(size), FontFamily::Name("regular".into()))
    }

    /// Sensor names and other body text honour the "Bold Text" setting.
    pub fn label_font(&self, size: f32) -> FontId {
        if self.bold {
            self.bold_font(size)
        } else {
            self.semibold_font(size)
        }
    }

    /// Sensor values honour the "Monospace values" setting.
    pub fn value_font(&self, size: f32) -> FontId {
        if self.mono_values {
            FontId::new(
                self.px(size),
                FontFamily::Name(if self.bold { "mono" } else { "mono-regular" }.into()),
            )
        } else {
            self.label_font(size)
        }
    }

    pub fn icon_font(&self, size: f32) -> FontId {
        FontId::new(self.px(size), FontFamily::Name("icons".into()))
    }

    /// Fixed-size fonts for chrome that does not follow the font size setting.
    pub fn fixed_bold(size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("bold".into()))
    }

    pub fn fixed_semibold(size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("semibold".into()))
    }

    pub fn fixed_icon(size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("icons".into()))
    }

    pub fn apply_visuals(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let radius = CornerRadius::same(8);
        visuals.panel_fill = self.bg;
        visuals.window_fill = if self.dark {
            Color32::from_rgb(0x11, 0x11, 0x11)
        } else {
            Color32::WHITE
        };
        visuals.window_stroke = Stroke::new(1.0, self.outline);
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.extreme_bg_color = self.input;
        visuals.faint_bg_color = self.button;
        visuals.hyperlink_color = self.accent_light;
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.55);
        visuals.selection.stroke = Stroke::new(1.0, self.accent_light);
        visuals.text_edit_bg_color = Some(self.input);
        for (widgets, fill, stroke) in [
            (
                &mut visuals.widgets.noninteractive,
                self.card,
                self.title_sep,
            ),
            (
                &mut visuals.widgets.inactive,
                self.button,
                self.button_border,
            ),
            (
                &mut visuals.widgets.hovered,
                self.button_hover,
                self.button_border.gamma_multiply(1.4),
            ),
            (&mut visuals.widgets.active, self.button_hover, self.accent),
            (&mut visuals.widgets.open, self.button_hover, self.accent),
        ] {
            widgets.bg_fill = fill;
            widgets.weak_bg_fill = fill;
            widgets.bg_stroke = Stroke::new(1.0, stroke);
            widgets.corner_radius = radius;
            widgets.expansion = 0.0;
        }
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.bg_fill = self.input;
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(160),
        };
        visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 0,
            color: Color32::from_black_alpha(180),
        };
        ctx.set_visuals(visuals);

        ctx.global_style_mut(|style| {
            use egui::TextStyle;
            let body = self.label_font(15.0);
            style.text_styles = BTreeMap::from([
                (TextStyle::Small, self.semibold_font(12.0)),
                (TextStyle::Body, body.clone()),
                (TextStyle::Button, body),
                (TextStyle::Heading, self.bold_font(22.0)),
                (
                    TextStyle::Monospace,
                    FontId::new(self.px(13.0), FontFamily::Name("mono-regular".into())),
                ),
            ]);
            style.spacing.item_spacing = Vec2::new(8.0, 8.0);
            style.spacing.button_padding = Vec2::new(12.0, 6.0);
            style.spacing.interact_size = Vec2::new(40.0, 32.0);
            style.spacing.combo_height = 320.0;
            style.spacing.scroll.bar_width = 8.0;
            style.spacing.scroll.floating = false;
            style.spacing.slider_width = 200.0;
            style.interaction.selectable_labels = false;
        });
    }
}

// ---------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------

fn font_files(family: &str) -> (&'static str, &'static str, &'static str) {
    match family {
        "arial" => ("arial.ttf", "arialbd.ttf", "arialbd.ttf"),
        "verdana" => ("verdana.ttf", "verdanab.ttf", "verdanab.ttf"),
        "tahoma" => ("tahoma.ttf", "tahomabd.ttf", "tahomabd.ttf"),
        "georgia" => ("georgia.ttf", "georgiab.ttf", "georgiab.ttf"),
        "calibri" => ("calibri.ttf", "calibrib.ttf", "calibrib.ttf"),
        "trebuchet" => ("trebuc.ttf", "trebucbd.ttf", "trebucbd.ttf"),
        "cambria" => ("cambria.ttc", "cambriab.ttf", "cambriab.ttf"),
        "garamond" => ("GARA.TTF", "GARABD.TTF", "GARABD.TTF"),
        "consolas" => ("consola.ttf", "consolab.ttf", "consolab.ttf"),
        "monospace" => ("cour.ttf", "courbd.ttf", "courbd.ttf"),
        _ => ("segoeui.ttf", "segoeuib.ttf", "seguisb.ttf"),
    }
}

fn windows_font(name: &str) -> Option<Vec<u8>> {
    let directory = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    std::fs::read(directory.join("Fonts").join(name)).ok()
}

/// Installs the chosen family plus Consolas and Bootstrap Icons. System fonts are
/// read from %WINDIR%\Fonts so the binary does not carry them; egui's bundled
/// fonts stay as a fallback for missing files and extra glyphs.
pub fn install_fonts(ctx: &egui::Context, family: &str, overlay_family: &str) {
    let mut definitions = FontDefinitions::default();
    let fallback = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mono_fallback = definitions
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    definitions.font_data.insert(
        "bootstrap-icons".into(),
        Arc::new(FontData::from_static(ICON_FONT).tweak(FontTweak {
            y_offset_factor: 0.12,
            ..FontTweak::default()
        })),
    );

    let (regular, bold, semibold) = font_files(family);
    let mut load = |key: &str, file: &str| -> Option<String> {
        let bytes = windows_font(file)?;
        definitions
            .font_data
            .insert(key.to_owned(), Arc::new(FontData::from_owned(bytes)));
        Some(key.to_owned())
    };
    let regular = load("ui-regular", regular);
    let bold = load("ui-bold", bold).or_else(|| regular.clone());
    let semibold = load("ui-semibold", semibold).or_else(|| bold.clone());
    let mono_bold = load("mono-bold", "consolab.ttf");
    let mono_regular = load("mono-regular", "consola.ttf").or_else(|| mono_bold.clone());
    let (overlay_regular, overlay_bold, _) = font_files(overlay_family);
    let overlay_regular = load("overlay-regular", overlay_regular).or_else(|| regular.clone());
    let overlay_bold = load("overlay-bold", overlay_bold).or_else(|| overlay_regular.clone());

    let chain = |primary: Option<String>, rest: &[String]| -> Vec<String> {
        primary
            .into_iter()
            .chain(std::iter::once("bootstrap-icons".to_owned()))
            .chain(rest.iter().cloned())
            .collect()
    };
    let families = &mut definitions.families;
    families.insert(
        FontFamily::Name("regular".into()),
        chain(regular.clone(), &fallback),
    );
    families.insert(
        FontFamily::Name("bold".into()),
        chain(bold.clone(), &fallback),
    );
    families.insert(
        FontFamily::Name("semibold".into()),
        chain(semibold, &fallback),
    );
    families.insert(
        FontFamily::Name("overlay-regular".into()),
        chain(overlay_regular, &fallback),
    );
    families.insert(
        FontFamily::Name("overlay-bold".into()),
        chain(overlay_bold, &fallback),
    );
    families.insert(
        FontFamily::Name("mono".into()),
        chain(mono_bold, &mono_fallback),
    );
    families.insert(
        FontFamily::Name("mono-regular".into()),
        chain(mono_regular, &mono_fallback),
    );
    families.insert(
        FontFamily::Name("icons".into()),
        std::iter::once("bootstrap-icons".to_owned())
            .chain(fallback.iter().cloned())
            .collect(),
    );
    families.insert(FontFamily::Proportional, chain(regular, &fallback));
    if let Some(monospace) = families
        .get(&FontFamily::Name("mono-regular".into()))
        .cloned()
    {
        families.insert(FontFamily::Monospace, monospace);
    }
    ctx.set_fonts(definitions);
}

// ---------------------------------------------------------------------------
// Widgets
// ---------------------------------------------------------------------------

fn text_width(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

/// Header pill button: optional icon + bold label, green fill when active.
pub fn pill_button(ui: &mut Ui, theme: &Theme, glyph: &str, label: &str, active: bool) -> Response {
    pill_button_with_action(ui, theme, glyph, label, active, None).0
}

/// A header pill with an optional trailing icon after a divider (Electron's
/// `.web-monitor-open-icon`). Returns the response and whether the trailing icon was clicked.
pub fn pill_button_with_action(
    ui: &mut Ui,
    theme: &Theme,
    glyph: &str,
    label: &str,
    active: bool,
    trailing: Option<&str>,
) -> (Response, bool) {
    let font = Theme::fixed_bold(15.0);
    let icon_font = Theme::fixed_icon(16.0);
    let icon_width = if glyph.is_empty() {
        0.0
    } else {
        text_width(ui, glyph, icon_font.clone()) + 9.0
    };
    let label_width = text_width(ui, label, font.clone());
    // margin-left 8 + divider + padding-left 8 + icon.
    let trailing_width = trailing.map_or(0.0, |glyph| 17.0 + text_width(ui, glyph, Theme::fixed_icon(14.0)));
    let size = Vec2::new(icon_width + label_width + trailing_width + 30.0, 40.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let trailing_rect = Rect::from_min_max(Pos2::new(rect.right() - 15.0 - trailing_width, rect.top()), rect.right_bottom());
    let trailing_clicked = trailing.is_some()
        && response.clicked()
        && response.interact_pointer_pos().is_some_and(|pos| trailing_rect.contains(pos));
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let painter = ui.painter();
        let (fill, stroke, color) = if active {
            (
                if hovered {
                    theme.accent_light
                } else {
                    theme.accent_light.lerp_to_gamma(theme.accent, 0.25)
                },
                theme.accent_light,
                Color32::from_rgb(0x06, 0x12, 0x0a),
            )
        } else {
            (
                if hovered {
                    theme.button_hover
                } else {
                    theme.button
                },
                if hovered {
                    theme.button_border.gamma_multiply(1.5)
                } else {
                    theme.button_border
                },
                theme.text,
            )
        };
        if active {
            // `.monitoring-mode-btn.active`: 135deg accent-light/white to accent/black gradient.
            let from = crate::kit::mix(
                theme.accent_light,
                Color32::WHITE,
                if hovered { 0.30 } else { 0.24 },
            );
            let to = crate::kit::mix(theme.accent, Color32::BLACK, 0.12);
            crate::kit::paint_gradient(
                ui,
                rect,
                12.0,
                from,
                to,
                Stroke::new(
                    1.0,
                    crate::kit::mix(theme.accent_light, Color32::WHITE, 0.28),
                ),
            );
            let _ = (fill, stroke);
        } else {
            painter.rect(
                rect,
                12.0,
                fill,
                Stroke::new(1.0, stroke),
                StrokeKind::Inside,
            );
        }
        let painter = ui.painter();
        let mut x = rect.left() + 15.0;
        if !glyph.is_empty() {
            painter.text(
                Pos2::new(x, rect.center().y),
                Align2::LEFT_CENTER,
                glyph,
                icon_font,
                color,
            );
            x += icon_width;
        }
        painter.text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
        if let Some(glyph) = trailing {
            let divider_x = x + label_width + 8.5;
            painter.line_segment(
                [Pos2::new(divider_x, rect.center().y - 9.0), Pos2::new(divider_x, rect.center().y + 9.0)],
                Stroke::new(1.0, color.gamma_multiply(0.45)),
            );
            let hovered_icon = response.hover_pos().is_some_and(|pos| trailing_rect.contains(pos));
            painter.text(
                Pos2::new(divider_x + 8.5, rect.center().y),
                Align2::LEFT_CENTER,
                glyph,
                Theme::fixed_icon(14.0),
                if hovered_icon { color } else { color.gamma_multiply(0.82) },
            );
        }
    }
    let hovered_icon = response.hover_pos().is_some_and(|pos| trailing.is_some() && trailing_rect.contains(pos));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let response = if hovered_icon { response.on_hover_text("Open in Browser") } else { response };
    (response, trailing_clicked)
}

/// Square icon-only header button.
pub fn icon_button(
    ui: &mut Ui,
    theme: &Theme,
    glyph: &str,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(40.0, 40.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (fill, stroke, color) = if active {
            (
                theme.accent_light.lerp_to_gamma(theme.accent, 0.25),
                theme.accent_light,
                Color32::from_rgb(0x06, 0x12, 0x0a),
            )
        } else {
            (
                if hovered {
                    theme.button_hover
                } else {
                    theme.button
                },
                theme.button_border,
                theme.text,
            )
        };
        ui.painter().rect(
            rect,
            12.0,
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            Theme::fixed_icon(18.0),
            color,
        );
    }
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Small square glyph button used inside cards (close, reset, collapse, remove).
pub fn glyph_button(ui: &mut Ui, theme: &Theme, glyph: &str, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            theme.button_hover
        } else {
            theme.input
        };
        ui.painter().rect(
            rect,
            6.0,
            fill,
            Stroke::new(1.0, theme.button_border),
            StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            Theme::fixed_icon(size * 0.5),
            theme.text,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Full-width dark button with an optional leading icon ("Hide this fan card",
/// "Clear Results", "Got it" ...). `accent` draws the green outlined variant.
pub fn wide_button(
    ui: &mut Ui,
    theme: &Theme,
    glyph: &str,
    label: &str,
    accent: bool,
    width: f32,
) -> Response {
    let height = 36.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (fill, stroke, color) = if accent {
            (
                if hovered {
                    theme.accent.gamma_multiply(0.3)
                } else {
                    theme.accent.gamma_multiply(0.14)
                },
                theme.accent.gamma_multiply(0.8),
                theme.accent_light,
            )
        } else {
            (
                if hovered {
                    theme.button_hover
                } else {
                    theme.button
                },
                theme.button_border,
                theme.text,
            )
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            8.0,
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        let font = Theme::fixed_bold(14.0);
        let icon_font = Theme::fixed_icon(14.0);
        let icon_width = if glyph.is_empty() {
            0.0
        } else {
            text_width(ui, glyph, icon_font.clone()) + 7.0
        };
        let total = icon_width + text_width(ui, label, font.clone());
        let mut x = rect.center().x - total / 2.0;
        if !glyph.is_empty() {
            painter.text(
                Pos2::new(x, rect.center().y),
                Align2::LEFT_CENTER,
                glyph,
                icon_font,
                color,
            );
            x += icon_width;
        }
        painter.text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Compact text button sized to its content.
pub fn small_button(
    ui: &mut Ui,
    theme: &Theme,
    glyph: &str,
    label: &str,
    accent: bool,
) -> Response {
    let font = Theme::fixed_bold(13.0);
    let icon_font = Theme::fixed_icon(13.0);
    let icon_width = if glyph.is_empty() {
        0.0
    } else {
        text_width(ui, glyph, icon_font.clone()) + 6.0
    };
    let width = icon_width + text_width(ui, label, font.clone()) + 22.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (fill, stroke, color) = if accent {
            (
                theme
                    .accent
                    .gamma_multiply(if hovered { 0.35 } else { 0.18 }),
                theme.accent,
                theme.accent_light,
            )
        } else {
            (
                if hovered {
                    theme.button_hover
                } else {
                    theme.button
                },
                theme.button_border,
                theme.text,
            )
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            7.0,
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        let mut x = rect.left() + 11.0;
        if !glyph.is_empty() {
            painter.text(
                Pos2::new(x, rect.center().y),
                Align2::LEFT_CENTER,
                glyph,
                icon_font,
                color,
            );
            x += icon_width;
        }
        painter.text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// iOS-style switch drawn like the Electron toggles.
pub fn toggle_switch(ui: &mut Ui, theme: &Theme, on: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(response.id, *on);
        let off = if theme.dark {
            Color32::from_rgb(0x3a, 0x3a, 0x3a)
        } else {
            Color32::from_rgb(0xc4, 0xc8, 0xc6)
        };
        let fill = off.lerp_to_gamma(theme.accent_light.lerp_to_gamma(theme.accent, 0.3), t);
        ui.painter().rect_filled(rect, 10.0, fill);
        let x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), t);
        ui.painter()
            .circle_filled(Pos2::new(x, rect.center().y), 7.0, Color32::WHITE);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Checkbox drawn as a green square with a check mark.
pub fn check_box(ui: &mut Ui, theme: &Theme, checked: &mut bool, label: &str) -> Response {
    let font = theme.label_font(14.0);
    let galley = ui.painter().layout(
        label.to_owned(),
        font,
        theme.text,
        ui.available_width() - 30.0,
    );
    let size = Vec2::new(26.0 + galley.size().x, galley.size().y.max(20.0));
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let box_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 9.0, rect.top() + 10.0),
            Vec2::splat(16.0),
        );
        if *checked {
            ui.painter().rect_filled(
                box_rect,
                3.0,
                theme.accent_light.lerp_to_gamma(theme.accent, 0.3),
            );
            ui.painter().text(
                box_rect.center(),
                Align2::CENTER_CENTER,
                icon::CHECK_LG,
                Theme::fixed_icon(13.0),
                Color32::from_rgb(0x06, 0x12, 0x0a),
            );
        } else {
            ui.painter().rect(
                box_rect,
                3.0,
                theme.input,
                Stroke::new(1.0, theme.button_border.gamma_multiply(1.6)),
                StrokeKind::Inside,
            );
        }
        ui.painter().galley(
            Pos2::new(
                rect.left() + 26.0,
                rect.top() + (rect.height() - galley.size().y) / 2.0,
            ),
            galley,
            theme.text,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Label on the left, switch on the right, inside a bordered row.
pub fn toggle_row(ui: &mut Ui, theme: &Theme, label: &str, on: &mut bool) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(theme.input)
        .stroke(Stroke::new(1.0, theme.button_border))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(theme.label_font(14.0))
                        .color(theme.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed = toggle_switch(ui, theme, on).changed();
                });
            });
        });
    changed
}

/// A row of choice buttons; returns true when the selection changed.
pub fn segmented(
    ui: &mut Ui,
    theme: &Theme,
    options: &[(&str, &str)],
    current: &mut String,
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (id, label) in options {
            let selected = current == id;
            if small_button(ui, theme, "", label, selected).clicked() && !selected {
                *current = (*id).to_owned();
                changed = true;
            }
        }
    });
    changed
}

/// Small caption above a field ("Primary temperature", "Control assignment").
pub fn field_label(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(Theme::fixed_bold(13.0))
            .color(theme.text),
    );
}

pub fn hint(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(Theme::fixed_semibold(12.0))
            .color(theme.muted),
    );
}

/// Rounded green-tinted square holding an icon (settings groups, fan header ...).
pub fn icon_box(ui: &mut Ui, theme: &Theme, glyph: &str, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon_box(ui.painter(), theme, rect, glyph);
    response
}

pub fn paint_icon_box(painter: &egui::Painter, theme: &Theme, rect: Rect, glyph: &str) {
    paint_icon_box_animated(painter, theme, rect, glyph, (0.0, 1.0));
}

/// [paint_icon_box] with the hover focus animation (angle, scale) applied to the glyph.
pub fn paint_icon_box_animated(painter: &egui::Painter, theme: &Theme, rect: Rect, glyph: &str, pulse: (f32, f32)) {
    painter.rect(
        rect,
        7.0,
        theme.accent.gamma_multiply(0.14),
        Stroke::new(1.0, theme.accent.gamma_multiply(0.3)),
        StrokeKind::Inside,
    );
    crate::motion::paint_icon(
        painter,
        rect.center(),
        glyph,
        Theme::fixed_icon(rect.height() * 0.5),
        theme.settings_icon,
        pulse.0,
        pulse.1,
    );
}

/// Outlined chip ("EXPERIMENTAL", "Global curve", "6/8").
pub fn chip(ui: &mut Ui, theme: &Theme, text: &str, size: f32) -> Response {
    let font = Theme::fixed_bold(size);
    let width = text_width(ui, text, font.clone()) + 14.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, size + 10.0), Sense::hover());
    ui.painter().rect(
        rect,
        (size + 10.0) / 2.0,
        theme.accent.gamma_multiply(0.12),
        Stroke::new(1.0, theme.accent.gamma_multiply(0.7)),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        theme.accent_light,
    );
    response
}

/// Spaced-out uppercase text like the card titles ("C P U" letter spacing).
pub fn spaced(text: &str, spacing: f32, font: FontId, color: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    );
    job
}

pub fn frame_card(theme: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.outline))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(14))
}

/// Dark rounded panel used inside cards and dialogs.
pub fn frame_inset(theme: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(if theme.dark {
            Color32::from_rgb(0x0b, 0x0b, 0x0b)
        } else {
            Color32::from_rgb(0xf6, 0xf7, 0xf6)
        })
        .stroke(Stroke::new(1.0, theme.button_border))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(10))
}

/// Green callout box ("Quick start: ...").
pub fn frame_highlight(theme: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(theme.accent.gamma_multiply(0.18))
        .stroke(Stroke::new(1.0, theme.accent.gamma_multiply(0.75)))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 10))
}

/// Styled text field.
pub fn text_field(
    ui: &mut Ui,
    theme: &Theme,
    text: &mut String,
    hint_text: &str,
    width: f32,
) -> Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint_text)
            .font(Theme::fixed_semibold(14.0))
            .text_color(theme.text)
            .desired_width(width)
            .margin(egui::Margin::symmetric(10, 8)),
    )
}

/// Styled drop-down list. Returns true when the selection changed.
pub fn select(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    width: f32,
    options: &[(String, String)],
    current: &mut String,
) -> bool {
    let mut changed = false;
    let selected = options
        .iter()
        .find(|(value, _)| value == current)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| {
            if current.is_empty() {
                "Select…".to_owned()
            } else {
                current.clone()
            }
        });
    egui::ComboBox::from_id_salt(id)
        .selected_text(egui::RichText::new(selected).font(Theme::fixed_bold(14.0)))
        .width(width)
        .height(360.0)
        .show_ui(ui, |ui| {
            for (value, label) in options {
                if ui
                    .selectable_label(
                        current == value,
                        egui::RichText::new(label).font(Theme::fixed_semibold(14.0)),
                    )
                    .clicked()
                    && current != value
                {
                    *current = value.clone();
                    changed = true;
                }
            }
        });
    changed
}

/// Rounded pill for value tags in the "Status Tags" style.
pub fn paint_tag(painter: &egui::Painter, rect: Rect, color: Color32) {
    painter.rect(
        rect,
        rect.height() / 2.0,
        color.gamma_multiply(0.14),
        Stroke::new(1.0, color.gamma_multiply(0.6)),
        StrokeKind::Inside,
    );
}
