//! Persisted dashboard settings and named profiles for the native renderer.
//!
//! Defaults mirror the look of the Electron 1.4.x build (green theme, black
//! background, bold Segoe UI labels and monospace values, "Wide" cards).

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const DEFAULT_GROUP_ORDER: &[&str] = &[
    "fps", "cpu", "gpu", "ram", "psu", "fans", "network", "latency", "drives", "app", "other",
];

pub const THEMES: &[(&str, &str, [u8; 3], [u8; 3])] = &[
    ("blue", "Blue", [0x00, 0x66, 0xff], [0x3f, 0x95, 0xff]),
    ("purple", "Purple", [0x8f, 0x2d, 0xff], [0xb8, 0x5c, 0xff]),
    ("green", "Green", [0x00, 0xb8, 0x4f], [0x19, 0xdb, 0x63]),
    ("red", "Red", [0xff, 0x2d, 0x2d], [0xff, 0x59, 0x59]),
    ("cyan", "Cyan", [0x00, 0xc8, 0xff], [0x33, 0xe7, 0xff]),
    ("orange", "Orange", [0xff, 0x7a, 0x00], [0xff, 0xa0, 0x33]),
];

pub fn theme_colors(theme: &str) -> ([u8; 3], [u8; 3]) {
    THEMES
        .iter()
        .find(|(id, ..)| *id == theme)
        .map(|(_, _, accent, light)| (*accent, *light))
        .unwrap_or(([0x00, 0xb8, 0x4f], [0x19, 0xdb, 0x63]))
}

/// The editable palette ("Custom Colors" in settings).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Palette {
    pub font: [u8; 3],
    pub label: [u8; 3],
    pub value: [u8; 3],
    pub graph: [u8; 3],
    pub header: [u8; 3],
    pub icon: [u8; 3],
    pub outline: [u8; 3],
    pub background: [u8; 3],
    pub card: [u8; 3],
    pub settings_panel: [u8; 3],
    pub settings_accent: [u8; 3],
    pub settings_icon: [u8; 3],
}

impl Palette {
    pub fn for_theme(theme: &str) -> Self {
        let (accent, light) = theme_colors(theme);
        Self {
            font: [0xe0, 0xe0, 0xe0],
            label: [0xe0, 0xe0, 0xe0],
            value: light,
            graph: light,
            header: accent,
            icon: accent,
            outline: [0x44, 0x44, 0x44],
            background: [0x00, 0x00, 0x00],
            card: [0x11, 0x11, 0x11],
            settings_panel: [0x02, 0x02, 0x02],
            settings_accent: accent,
            settings_icon: light,
        }
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::for_theme("green")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertCondition {
    #[default]
    AtLeast,
    Above,
    AtMost,
    Below,
}

impl AlertCondition {
    pub const ALL: [AlertCondition; 4] = [Self::AtLeast, Self::Above, Self::AtMost, Self::Below];

    pub fn symbol(self) -> &'static str {
        match self {
            Self::AtLeast => ">=",
            Self::Above => ">",
            Self::AtMost => "<=",
            Self::Below => "<",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertSeverity {
    #[default]
    Warning,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertRule {
    pub enabled: bool,
    pub condition: AlertCondition,
    pub threshold: f64,
    pub cooldown_seconds: u32,
    pub severity: AlertSeverity,
}

impl Default for AlertRule {
    fn default() -> Self {
        Self {
            enabled: true,
            condition: AlertCondition::AtLeast,
            threshold: 80.0,
            cooldown_seconds: 60,
            severity: AlertSeverity::Warning,
        }
    }
}

impl AlertRule {
    pub fn triggered(&self, value: f64) -> bool {
        self.enabled
            && match self.condition {
                AlertCondition::AtLeast => value >= self.threshold,
                AlertCondition::Above => value > self.threshold,
                AlertCondition::AtMost => value <= self.threshold,
                AlertCondition::Below => value < self.threshold,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayStyle {
    Compact,
    Grouped,
    GroupedLine,
    Category,
}

/// Overlay category keys in their default order (Electron `overlayCategoryOrder`).
pub const OVERLAY_CATEGORIES: &[&str] = &[
    "fps", "cpu", "gpu", "ram", "psu", "fans", "network", "latency", "drives", "other", "app",
];

/// Overlay font-size steps: (label, scale).
pub const OVERLAY_FONT_STEPS: &[(&str, f32)] = &[
    ("Small", 0.88),
    ("Medium", 1.0),
    ("Large", 1.18),
    ("X-Large", 1.32),
    ("XX-Large", 1.5),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlaySettings {
    pub enabled: bool,
    pub sensors: Vec<String>,
    pub corner: OverlayCorner,
    pub custom_position: Option<[f32; 2]>,
    pub style: OverlayStyle,
    pub opacity: f32,
    pub font_size: f32,
    pub locked: bool,
    pub hotkey: String,
    pub show_labels: bool,
    pub show_units: bool,
    pub bold: bool,
    pub text_color: [u8; 3],
    pub value_color: [u8; 3],
    pub background_color: [u8; 3],
    pub font_family: String,
    /// Index into [OVERLAY_FONT_STEPS].
    pub font_step: u8,
    pub group_spacing: f32,
    /// Value size in percent (Electron "Unit scale").
    pub unit_scale: f32,
    pub line_limits: BTreeMap<String, u32>,
    pub category_order: Vec<String>,
    /// Monitor device name; empty means the primary display.
    pub display: String,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            sensors: Vec::new(),
            corner: OverlayCorner::TopLeft,
            custom_position: None,
            style: OverlayStyle::Compact,
            opacity: 0.7,
            font_size: 15.0,
            locked: true,
            hotkey: "Ctrl+Shift+PageUp".into(),
            show_labels: true,
            show_units: true,
            bold: true,
            text_color: [0xff, 0xff, 0xff],
            value_color: [0x19, 0xdb, 0x63],
            background_color: [0x0a, 0x0c, 0x0b],
            font_family: "segoe".into(),
            font_step: 1,
            group_spacing: 0.0,
            unit_scale: 100.0,
            line_limits: BTreeMap::new(),
            category_order: OVERLAY_CATEGORIES
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            display: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebMonitorSettings {
    pub enabled: bool,
    pub auto_start: bool,
    pub allow_lan: bool,
    /// Listen address ("127.0.0.1" local only, "0.0.0.0" all networks, or a specific adapter).
    pub host: String,
    pub port: u16,
    pub require_auth: bool,
    pub auth_token: String,
    pub read_only: bool,
}

impl Default for WebMonitorSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_start: false,
            allow_lan: false,
            host: "127.0.0.1".into(),
            port: 17_381,
            require_auth: false,
            auth_token: String::new(),
            read_only: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanCurvePoint {
    pub temperature: f64,
    pub percent: f64,
}

impl Default for FanCurvePoint {
    fn default() -> Self {
        Self {
            temperature: 50.0,
            percent: 50.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanCurve {
    pub primary_sensor_id: String,
    pub secondary_sensor_id: String,
    pub average: bool,
    pub points: Vec<FanCurvePoint>,
    pub minimum_percent: f64,
    pub hysteresis: f64,
    pub emergency_temperature: f64,
}

impl Default for FanCurve {
    fn default() -> Self {
        Self {
            primary_sensor_id: String::new(),
            secondary_sensor_id: String::new(),
            average: false,
            points: vec![
                FanCurvePoint {
                    temperature: 30.0,
                    percent: 30.0,
                },
                FanCurvePoint {
                    temperature: 50.0,
                    percent: 45.0,
                },
                FanCurvePoint {
                    temperature: 70.0,
                    percent: 70.0,
                },
                FanCurvePoint {
                    temperature: 85.0,
                    percent: 100.0,
                },
            ],
            minimum_percent: 20.0,
            hysteresis: 2.0,
            emergency_temperature: 90.0,
        }
    }
}

impl FanCurve {
    pub fn normalize(&mut self) {
        for point in &mut self.points {
            point.temperature = point.temperature.clamp(0.0, 120.0);
            point.percent = point.percent.clamp(20.0, 100.0);
        }
        self.points
            .sort_by(|a, b| a.temperature.total_cmp(&b.temperature));
        self.points.truncate(8);
        if self.points.len() < 2 {
            self.points = FanCurve::default().points;
        }
        self.minimum_percent = self.minimum_percent.clamp(20.0, 100.0);
        self.hysteresis = self.hysteresis.clamp(0.0, 10.0);
        self.emergency_temperature = self.emergency_temperature.clamp(50.0, 110.0);
    }

    /// Fan percent for a given temperature (linear interpolation, clamped).
    pub fn evaluate(&self, temperature: f64) -> f64 {
        let Some(first) = self.points.first() else {
            return self.minimum_percent;
        };
        let last = self.points.last().unwrap_or(first);
        let value = if temperature <= first.temperature {
            first.percent
        } else if temperature >= last.temperature {
            last.percent
        } else {
            self.points
                .windows(2)
                .find(|pair| {
                    temperature >= pair[0].temperature && temperature <= pair[1].temperature
                })
                .map(|pair| {
                    let span = (pair[1].temperature - pair[0].temperature).max(f64::EPSILON);
                    pair[0].percent
                        + (pair[1].percent - pair[0].percent) * (temperature - pair[0].temperature)
                            / span
                })
                .unwrap_or(last.percent)
        };
        value.max(self.minimum_percent).clamp(20.0, 100.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FanAssignment {
    #[default]
    Bios,
    Global,
    Custom,
    Manual,
}

impl FanAssignment {
    pub const ALL: [FanAssignment; 4] = [Self::Global, Self::Custom, Self::Manual, Self::Bios];

    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "Global Curve",
            Self::Custom => "Custom Curve",
            Self::Manual => "Manual",
            Self::Bios => "BIOS / Automatic",
        }
    }

    pub fn pill(self) -> &'static str {
        match self {
            Self::Global => "Global curve",
            Self::Custom => "Custom curve",
            Self::Manual => "Manual",
            Self::Bios => "BIOS / automatic",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanChannel {
    pub assignment: FanAssignment,
    pub manual_percent: f64,
    pub offset_percent: f64,
    pub curve: FanCurve,
    pub hidden: bool,
    pub collapsed: bool,
    /// Name shown on the fan card instead of the hardware name (empty = hardware name).
    pub display_name: String,
}

impl Default for FanChannel {
    fn default() -> Self {
        Self {
            assignment: FanAssignment::Bios,
            manual_percent: 50.0,
            offset_percent: 0.0,
            curve: FanCurve::default(),
            hidden: false,
            collapsed: false,
            display_name: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanControlSettings {
    pub enabled: bool,
    pub low_rpm_safety: bool,
    pub global: FanCurve,
    pub channels: BTreeMap<String, FanChannel>,
    /// Saved global curves ("Saved Curves" on the Fan Control tab), in the order they were saved.
    pub curve_presets: Vec<FanCurvePreset>,
}

/// A named copy of the global curve: points, temperature sources, safe minimum,
/// hysteresis and emergency temperature.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FanCurvePreset {
    pub name: String,
    pub curve: FanCurve,
}

pub const CURVE_PRESET_NAME_MAX: usize = 48;

fn preset_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > CURVE_PRESET_NAME_MAX {
        return Err(format!(
            "Curve names must be between 1 and {CURVE_PRESET_NAME_MAX} characters."
        ));
    }
    Ok(name.to_owned())
}

impl FanControlSettings {
    /// Index of the saved curve with this name (names compare without case).
    pub fn curve_preset_index(&self, name: &str) -> Option<usize> {
        let name = name.trim();
        self.curve_presets
            .iter()
            .position(|preset| preset.name.eq_ignore_ascii_case(name))
    }

    /// Saves the current global curve under `name`, replacing a saved curve with the
    /// same name. Returns the stored name and whether an existing curve was replaced.
    pub fn save_curve_preset(&mut self, name: &str) -> Result<(String, bool), String> {
        let name = preset_name(name)?;
        let mut curve = self.global.clone();
        curve.normalize();
        let preset = FanCurvePreset {
            name: name.clone(),
            curve,
        };
        if let Some(index) = self.curve_preset_index(&name) {
            self.curve_presets[index] = preset;
            Ok((name, true))
        } else {
            self.curve_presets.push(preset);
            Ok((name, false))
        }
    }

    /// Replaces the global curve with a saved one. Returns false if no curve has that name.
    pub fn apply_curve_preset(&mut self, name: &str) -> bool {
        let Some(index) = self.curve_preset_index(name) else {
            return false;
        };
        self.global = self.curve_presets[index].curve.clone();
        self.global.normalize();
        true
    }

    pub fn rename_curve_preset(&mut self, from: &str, to: &str) -> Result<String, String> {
        let to = preset_name(to)?;
        let index = self
            .curve_preset_index(from)
            .ok_or("That saved curve no longer exists.")?;
        if self
            .curve_preset_index(&to)
            .is_some_and(|other| other != index)
        {
            return Err(format!("A saved curve named {to} already exists."));
        }
        self.curve_presets[index].name = to.clone();
        Ok(to)
    }

    pub fn delete_curve_preset(&mut self, name: &str) -> bool {
        match self.curve_preset_index(name) {
            Some(index) => {
                self.curve_presets.remove(index);
                true
            }
            None => false,
        }
    }

    /// The saved curve the global curve still matches exactly, if any.
    pub fn active_curve_preset(&self) -> Option<&str> {
        self.curve_presets
            .iter()
            .find(|preset| preset.curve == self.global)
            .map(|preset| preset.name.as_str())
    }

    /// Cleans saved curves read from disk or an import: valid ranges, trimmed unique names.
    pub fn normalize_curve_presets(&mut self) {
        let mut kept: Vec<FanCurvePreset> = Vec::new();
        for mut preset in std::mem::take(&mut self.curve_presets) {
            let Ok(name) = preset_name(&preset.name) else {
                continue;
            };
            if kept
                .iter()
                .any(|other| other.name.eq_ignore_ascii_case(&name))
            {
                continue;
            }
            preset.name = name;
            preset.curve.normalize();
            kept.push(preset);
        }
        self.curve_presets = kept;
    }

    /// Builds the request object understood by `SiR.SensorHost`. The host clamps
    /// every value again and restores BIOS control on any fault.
    pub fn to_host_request(&self) -> Value {
        let channels = self
            .channels
            .iter()
            .map(|(control_id, channel)| {
                let (mode, curve) = match channel.assignment {
                    FanAssignment::Global => ("curve", &self.global),
                    FanAssignment::Custom => ("curve", &channel.curve),
                    FanAssignment::Manual => ("manual", &channel.curve),
                    FanAssignment::Bios => ("default", &channel.curve),
                };
                json!({
                    "controlId": control_id,
                    "mode": mode,
                    "manualPercent": channel.manual_percent,
                    "offsetPercent": channel.offset_percent,
                    "primarySensorId": curve.primary_sensor_id,
                    "secondarySensorId": if curve.average { curve.secondary_sensor_id.as_str() } else { "" },
                    "sensorMode": if curve.average { "average" } else { "single" },
                    "minimumPercent": curve.minimum_percent,
                    "hysteresis": curve.hysteresis,
                    "emergencyTemperature": curve.emergency_temperature,
                    "curvePoints": curve.points.iter().map(|point| json!({
                        "temperature": point.temperature,
                        "percent": point.percent
                    })).collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        json!({
            "enabled": self.enabled,
            "lowRpmSafetyEnabled": self.low_rpm_safety,
            "channels": channels
        })
    }
}

/// The appearance and layout captured by a named profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub mode: String,
    pub theme: String,
    pub palette: Palette,
    pub font_family: String,
    pub font_size: String,
    pub bold: bool,
    pub mono_values: bool,
    pub disable_glow: bool,
    pub style: String,
    pub layout_preset: String,
    pub summary_layout_preset: String,
    pub card_width: f32,
    pub card_height: f32,
    pub card_gap: f32,
    /// Custom layout card sizes (width, height) per group, set by dragging a card's corner.
    pub group_sizes: BTreeMap<String, [f32; 2]>,
    /// Summary Mode's own Custom card sizes.
    pub summary_group_sizes: BTreeMap<String, [f32; 2]>,
    /// Resize every card together instead of one at a time.
    pub lock_card_sizes: bool,
    /// Browser View layout preset; empty means the same as Normal mode.
    pub web_layout_preset: String,
    pub web_card_width: f32,
    pub web_card_height: f32,
    pub web_card_gap: f32,
    /// Browser View card order; empty means the dashboard's order.
    pub web_group_order: Vec<String>,
    /// Browser View Custom card sizes (width, height) set by dragging card corners in the page.
    pub web_group_sizes: BTreeMap<String, [f32; 2]>,
    pub temperature_unit: String,
    pub hidden_sensors: BTreeSet<String>,
    pub shown_sensors: BTreeSet<String>,
    pub custom_names: BTreeMap<String, String>,
    pub sensor_order: BTreeMap<String, Vec<String>>,
    pub group_order: Vec<String>,
    pub hidden_groups: BTreeSet<String>,
    pub graph_sensors: BTreeSet<String>,
    pub alerts: BTreeMap<String, AlertRule>,
    /// Master switch: every alert rule is ignored while this is set.
    pub alerts_disabled: bool,
    pub overlay: OverlaySettings,
    pub animations: AnimationSettings,
}

/// Interface animation preferences (saved with profiles, like the original).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimationSettings {
    pub enabled: bool,
    pub settings_dropdowns: bool,
    pub dialogs: bool,
    pub views: bool,
    pub sensor_icons: bool,
    pub settings_icons: bool,
    pub speed: String,
    pub intensity: String,
}

impl Default for AnimationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            settings_dropdowns: true,
            dialogs: true,
            views: true,
            sensor_icons: true,
            settings_icons: true,
            speed: "standard".into(),
            intensity: "balanced".into(),
        }
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            mode: "dark".into(),
            theme: "green".into(),
            palette: Palette::default(),
            font_family: "segoe".into(),
            font_size: "large".into(),
            bold: true,
            mono_values: true,
            disable_glow: false,
            style: "classic".into(),
            layout_preset: "wide".into(),
            summary_layout_preset: "stacked".into(),
            card_width: 420.0,
            card_height: 412.0,
            card_gap: 16.0,
            group_sizes: BTreeMap::new(),
            summary_group_sizes: BTreeMap::new(),
            lock_card_sizes: false,
            web_layout_preset: String::new(),
            web_card_width: 420.0,
            web_card_height: 412.0,
            web_card_gap: 16.0,
            web_group_order: Vec::new(),
            web_group_sizes: BTreeMap::new(),
            temperature_unit: "C".into(),
            hidden_sensors: BTreeSet::new(),
            shown_sensors: BTreeSet::new(),
            custom_names: BTreeMap::new(),
            sensor_order: BTreeMap::new(),
            group_order: DEFAULT_GROUP_ORDER
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            hidden_groups: BTreeSet::new(),
            graph_sensors: BTreeSet::new(),
            alerts: BTreeMap::new(),
            alerts_disabled: false,
            overlay: OverlaySettings::default(),
            animations: AnimationSettings::default(),
        }
    }
}

pub fn font_scale(size: &str) -> f32 {
    match size {
        "small" => 0.92,
        "large" => 1.28,
        "xlarge" => 1.38,
        "xxlarge" => 1.5,
        _ => 1.0,
    }
}

/// (minimum card width, stacked) for a layout preset.
pub fn preset_card_width(preset: &str, custom_width: f32) -> (f32, bool) {
    match preset {
        "compact" => (220.0, false),
        "balanced" => (300.0, false),
        "wide" => (420.0, false),
        "stacked" => (f32::MAX, true),
        _ => (custom_width.clamp(180.0, 900.0), false),
    }
}

impl Layout {
    pub fn normalize(&mut self) {
        let mut seen = BTreeSet::new();
        self.group_order.retain(|group| seen.insert(group.clone()));
        for group in DEFAULT_GROUP_ORDER {
            if !seen.contains(*group) {
                self.group_order.push((*group).to_owned());
            }
        }
        self.card_width = self.card_width.clamp(180.0, 3000.0);
        self.card_height = self.card_height.clamp(160.0, 1600.0);
        self.card_gap = self.card_gap.clamp(4.0, 40.0);
        self.web_card_width = self.web_card_width.clamp(180.0, 900.0);
        self.web_card_height = self.web_card_height.clamp(220.0, 900.0);
        self.web_card_gap = self.web_card_gap.clamp(4.0, 40.0);
        for sizes in [&mut self.group_sizes, &mut self.summary_group_sizes] {
            sizes.retain(|group, _| DEFAULT_GROUP_ORDER.contains(&group.as_str()));
            for [width, height] in sizes.values_mut() {
                *width = width.clamp(180.0, 3000.0);
                *height = height.clamp(160.0, 1600.0);
            }
        }
        self.web_group_sizes
            .retain(|group, _| DEFAULT_GROUP_ORDER.contains(&group.as_str()));
        for [width, height] in self.web_group_sizes.values_mut() {
            *width = width.clamp(180.0, 1600.0);
            *height = height.clamp(220.0, 900.0);
        }
        if !self.web_group_order.is_empty() {
            let mut seen = BTreeSet::new();
            self.web_group_order.retain(|group| {
                DEFAULT_GROUP_ORDER.contains(&group.as_str()) && seen.insert(group.clone())
            });
            for group in DEFAULT_GROUP_ORDER {
                if !seen.contains(*group) {
                    self.web_group_order.push((*group).to_owned());
                }
            }
        }
        self.overlay.opacity = self.overlay.opacity.clamp(0.0, 1.0);
        self.overlay.font_size = self.overlay.font_size.clamp(9.0, 40.0);
        self.overlay.font_step = self
            .overlay
            .font_step
            .min(OVERLAY_FONT_STEPS.len() as u8 - 1);
        self.overlay.group_spacing = self.overlay.group_spacing.clamp(0.0, 32.0).round();
        self.overlay.unit_scale =
            ((self.overlay.unit_scale / 5.0).round() * 5.0).clamp(50.0, 200.0);
        for limit in self.overlay.line_limits.values_mut() {
            *limit = (*limit).clamp(1, 40);
        }
        let mut seen = BTreeSet::new();
        self.overlay
            .category_order
            .retain(|key| OVERLAY_CATEGORIES.contains(&key.as_str()) && seen.insert(key.clone()));
        for key in OVERLAY_CATEGORIES {
            if !seen.contains(*key) {
                self.overlay.category_order.push((*key).to_owned());
            }
        }
        if self.temperature_unit != "F" {
            self.temperature_unit = "C".into();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub format_version: u32,
    pub enhanced_sensors: bool,
    pub show_all_sensors: bool,
    pub hide_unticked: bool,
    pub refresh_interval_ms: u64,
    pub history_seconds: u32,
    pub ping_host: String,
    pub summary_mode: bool,
    pub settings_open: bool,
    pub show_setup_guide: bool,
    /// Show the Fan Control Guide each time Fan Control is opened.
    pub show_fan_guide: bool,
    pub layout: Layout,
    pub fan_control: FanControlSettings,
    pub web_monitor: WebMonitorSettings,
    pub active_profile: String,
    pub profiles: BTreeMap<String, Layout>,
    /// App-behaviour settings carried by an imported Electron backup; applied on import, never saved here.
    #[serde(skip)]
    pub imported_behavior: Option<Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            format_version: 2,
            enhanced_sensors: false,
            show_all_sensors: false,
            hide_unticked: false,
            refresh_interval_ms: 1_000,
            history_seconds: 120,
            ping_host: "8.8.8.8".into(),
            summary_mode: false,
            settings_open: false,
            show_setup_guide: true,
            show_fan_guide: true,
            layout: Layout::default(),
            fan_control: FanControlSettings::default(),
            web_monitor: WebMonitorSettings::default(),
            active_profile: String::new(),
            profiles: BTreeMap::new(),
            imported_behavior: None,
        }
    }
}

impl Settings {
    pub fn normalize(&mut self) {
        // Same ranges as the Electron controls: 1000-5000 ms in 100 ms steps, 10-3600 s history.
        self.refresh_interval_ms = (self.refresh_interval_ms.clamp(1_000, 5_000) / 100) * 100;
        self.history_seconds = self.history_seconds.clamp(10, 3_600);
        // Older native builds stored a LAN switch instead of a listen address.
        if self.web_monitor.host.trim().is_empty() {
            self.web_monitor.host = "127.0.0.1".into();
        }
        if self.web_monitor.allow_lan {
            if self.web_monitor.host == "127.0.0.1" {
                self.web_monitor.host = "0.0.0.0".into();
            }
            self.web_monitor.allow_lan = false;
        }
        self.web_monitor.host = self.web_monitor.host.trim().to_owned();
        self.layout.normalize();
        for profile in self.profiles.values_mut() {
            profile.normalize();
        }
        self.fan_control.global.normalize();
        self.fan_control.normalize_curve_presets();
        for channel in self.fan_control.channels.values_mut() {
            channel.curve.normalize();
            channel.manual_percent = channel.manual_percent.clamp(20.0, 100.0);
            channel.offset_percent = channel.offset_percent.clamp(-50.0, 50.0);
        }
        if self.web_monitor.port < 1_024 {
            self.web_monitor.port = 17_381;
        }
        self.ping_host = self.ping_host.trim().to_owned();
    }

    pub fn load(path: &Path) -> Self {
        let mut settings = fs::read_to_string(path)
            .ok()
            .and_then(|contents| {
                serde_json::from_str::<Settings>(contents.trim_start_matches('\u{feff}')).ok()
            })
            .filter(|settings| settings.format_version >= 2)
            .unwrap_or_default();
        settings.format_version = 2;
        settings.normalize();
        settings
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        write_json_atomically(path, &serde_json::to_vec_pretty(self)?)
    }

    /// Writes every setting except the web access token to `path`.
    pub fn export_all(&self, path: &Path) -> io::Result<()> {
        let mut copy = self.clone();
        copy.web_monitor.auth_token.clear();
        write_json_atomically(
            path,
            &serde_json::to_vec_pretty(&json!({ "sirSettingsFormat": 2, "settings": copy }))?,
        )
    }

    /// Reads and validates an exported settings file without applying it.
    pub fn read_export(path: &Path) -> Result<Settings, String> {
        let contents = fs::read_to_string(path).map_err(|error| error.to_string())?;
        let document: Value = serde_json::from_str(contents.trim_start_matches('\u{feff}'))
            .map_err(|error| error.to_string())?;
        if crate::electron_import::is_electron_export(&document) {
            let (mut imported, behavior) = crate::electron_import::convert(&document);
            imported.imported_behavior = behavior;
            return Ok(imported);
        }
        let value = document.get("settings").cloned().unwrap_or(document);
        let mut imported: Settings = serde_json::from_value(value)
            .map_err(|error| format!("Not a SiR settings file: {error}"))?;
        imported.format_version = 2;
        imported.normalize();
        Ok(imported)
    }

    /// Replaces these settings with an imported copy, keeping the local web access token.
    pub fn apply_import(&mut self, mut imported: Settings) {
        imported.web_monitor.auth_token = self.web_monitor.auth_token.clone();
        *self = imported;
    }

    #[cfg(test)]
    pub fn import_all(&mut self, path: &Path) -> Result<(), String> {
        let imported = Self::read_export(path)?;
        self.apply_import(imported);
        Ok(())
    }

    pub fn save_profile(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.len() > 64 {
            return Err("Profile names must be between 1 and 64 characters.".into());
        }
        self.profiles.insert(name.to_owned(), self.layout.clone());
        self.active_profile = name.to_owned();
        Ok(())
    }

    pub fn rename_profile(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = to.trim();
        if to.is_empty() || to.len() > 64 {
            return Err("Profile names must be between 1 and 64 characters.".into());
        }
        let layout = self
            .profiles
            .remove(from)
            .ok_or("Select a saved profile first.")?;
        self.profiles.insert(to.to_owned(), layout);
        if self.active_profile == from {
            self.active_profile = to.to_owned();
        }
        Ok(())
    }

    pub fn load_profile(&mut self, name: &str) -> bool {
        let Some(layout) = self.profiles.get(name).cloned() else {
            return false;
        };
        self.layout = layout;
        self.layout.normalize();
        self.active_profile = name.to_owned();
        true
    }

    pub fn delete_profile(&mut self, name: &str) {
        self.profiles.remove(name);
        if self.active_profile == name {
            self.active_profile.clear();
        }
    }
}

pub fn write_json_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, bytes)?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip_and_normalize() {
        let mut settings = Settings {
            refresh_interval_ms: 5,
            ..Settings::default()
        };
        settings.layout.group_order = vec!["gpu".into(), "gpu".into()];
        settings.normalize();
        assert_eq!(settings.refresh_interval_ms, 1_000);
        assert_eq!(settings.layout.group_order[0], "gpu");
        assert_eq!(settings.layout.group_order.len(), DEFAULT_GROUP_ORDER.len());
        let text = serde_json::to_string(&settings).unwrap();
        let parsed: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed, settings);
    }

    #[test]
    fn defaults_match_electron_look() {
        let layout = Layout::default();
        assert_eq!(layout.theme, "green");
        assert_eq!(layout.palette.value, [0x19, 0xdb, 0x63]);
        assert_eq!(layout.palette.background, [0, 0, 0]);
        assert!(layout.bold && layout.mono_values);
        assert_eq!(
            preset_card_width(&layout.layout_preset, layout.card_width),
            (420.0, false)
        );
    }

    #[test]
    fn profiles_save_rename_load_delete() {
        let mut settings = Settings::default();
        settings.layout.bold = false;
        settings.save_profile("Gaming").unwrap();
        settings.rename_profile("Gaming", "Games").unwrap();
        settings.layout.bold = true;
        assert!(settings.load_profile("Games"));
        assert!(!settings.layout.bold);
        settings.delete_profile("Games");
        assert!(settings.profiles.is_empty());
        assert!(settings.save_profile("   ").is_err());
    }

    #[test]
    fn settings_export_import() {
        let directory =
            std::env::temp_dir().join(format!("sir-native-test-{}", std::process::id()));
        let mut settings = Settings::default();
        settings
            .layout
            .custom_names
            .insert("a".into(), "Alpha".into());
        settings.web_monitor.auth_token = "secret".into();
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("SiR_Settings_test.json");
        settings.export_all(&path).unwrap();
        assert!(!fs::read_to_string(&path).unwrap().contains("secret"));
        let mut other = Settings::default();
        other.import_all(&path).unwrap();
        assert_eq!(other.layout.custom_names["a"], "Alpha");
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn alert_rules_trigger() {
        let rule = AlertRule {
            condition: AlertCondition::Above,
            threshold: 80.0,
            ..AlertRule::default()
        };
        assert!(rule.triggered(81.0));
        assert!(!rule.triggered(80.0));
        let rule = AlertRule {
            condition: AlertCondition::Below,
            threshold: 10.0,
            ..AlertRule::default()
        };
        assert!(rule.triggered(5.0));
    }

    #[test]
    fn curve_evaluates_and_global_assignment_expands() {
        let curve = FanCurve::default();
        assert_eq!(curve.evaluate(10.0), 30.0);
        assert_eq!(curve.evaluate(60.0), 57.5);
        assert_eq!(curve.evaluate(100.0), 100.0);
        let mut fan = FanControlSettings {
            enabled: true,
            ..FanControlSettings::default()
        };
        fan.global.primary_sensor_id = "cpu-temp".into();
        fan.channels.insert(
            "/lpc/nct6798d/control/0".into(),
            FanChannel {
                assignment: FanAssignment::Global,
                offset_percent: 10.0,
                ..FanChannel::default()
            },
        );
        let request = fan.to_host_request();
        assert_eq!(request["channels"][0]["mode"], "curve");
        assert_eq!(request["channels"][0]["primarySensorId"], "cpu-temp");
        assert_eq!(request["channels"][0]["offsetPercent"], 10.0);
    }

    fn quiet_curve() -> FanCurve {
        FanCurve {
            primary_sensor_id: "cpu-temp".into(),
            secondary_sensor_id: "gpu-temp".into(),
            average: true,
            points: vec![
                FanCurvePoint { temperature: 40.0, percent: 25.0 },
                FanCurvePoint { temperature: 80.0, percent: 90.0 },
            ],
            minimum_percent: 25.0,
            hysteresis: 4.0,
            emergency_temperature: 95.0,
        }
    }

    #[test]
    fn curve_presets_save_apply_rename_delete() {
        let mut fan = FanControlSettings::default();
        assert!(fan.save_curve_preset("   ").is_err());
        assert!(fan.save_curve_preset(&"x".repeat(CURVE_PRESET_NAME_MAX + 1)).is_err());

        // Save: default curve as "Balanced", then a quiet curve.
        assert_eq!(fan.save_curve_preset(" Balanced ").unwrap(), ("Balanced".into(), false));
        assert_eq!(fan.active_curve_preset(), Some("Balanced"));
        fan.global = quiet_curve();
        assert_eq!(fan.active_curve_preset(), None);
        assert_eq!(fan.save_curve_preset("Quiet").unwrap(), ("Quiet".into(), false));
        assert_eq!(fan.active_curve_preset(), Some("Quiet"));
        assert_eq!(fan.curve_presets.len(), 2);

        // Apply replaces every global curve option and reaches the host request.
        assert!(fan.apply_curve_preset("balanced"));
        assert_eq!(fan.global, FanCurve::default());
        assert_eq!(fan.active_curve_preset(), Some("Balanced"));
        assert!(fan.apply_curve_preset("Quiet"));
        assert_eq!(fan.global, quiet_curve());
        fan.channels.insert(
            "c0".into(),
            FanChannel { assignment: FanAssignment::Global, ..FanChannel::default() },
        );
        let request = fan.to_host_request();
        assert_eq!(request["channels"][0]["hysteresis"], 4.0);
        assert_eq!(request["channels"][0]["sensorMode"], "average");
        assert_eq!(request["channels"][0]["curvePoints"][0]["percent"], 25.0);
        assert!(!fan.apply_curve_preset("Missing"));

        // Saving under an existing name (any case) overwrites it in place.
        fan.global.hysteresis = 1.0;
        assert_eq!(fan.save_curve_preset("QUIET").unwrap(), ("QUIET".into(), true));
        assert_eq!(fan.curve_presets.len(), 2);
        assert_eq!(fan.curve_presets[1].curve.hysteresis, 1.0);

        // Rename: refuses a name already used by another curve, allows a case change.
        assert!(fan.rename_curve_preset("QUIET", "balanced").is_err());
        assert_eq!(fan.rename_curve_preset("QUIET", "Silent").unwrap(), "Silent");
        assert_eq!(fan.rename_curve_preset("Silent", "silent").unwrap(), "silent");
        assert!(fan.rename_curve_preset("Missing", "Other").is_err());
        assert_eq!(fan.active_curve_preset(), Some("silent"));

        // Delete.
        assert!(fan.delete_curve_preset("SILENT"));
        assert!(!fan.delete_curve_preset("silent"));
        assert_eq!(fan.curve_presets.len(), 1);
        assert_eq!(fan.active_curve_preset(), None);
    }

    #[test]
    fn old_settings_without_curve_presets_still_load() {
        let directory = std::env::temp_dir()
            .join(format!("sir-native-presets-test-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("settings.json");
        // A 2.0.10 settings file: fan_control has no curve_presets key.
        fs::write(
            &path,
            r#"{"format_version":2,"enhanced_sensors":true,"fan_control":{"enabled":true,"low_rpm_safety":false,
               "global":{"primary_sensor_id":"cpu-temp","points":[{"temperature":35,"percent":30},{"temperature":75,"percent":80}],
               "hysteresis":3},"channels":{}}}"#,
        )
        .unwrap();
        let settings = Settings::load(&path);
        assert!(settings.enhanced_sensors);
        assert!(settings.fan_control.enabled);
        assert_eq!(settings.fan_control.global.primary_sensor_id, "cpu-temp");
        assert_eq!(settings.fan_control.global.hysteresis, 3.0);
        assert!(settings.fan_control.curve_presets.is_empty());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn curve_presets_round_trip_through_export_and_are_cleaned() {
        let directory = std::env::temp_dir()
            .join(format!("sir-native-presets-export-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let mut settings = Settings::default();
        settings.fan_control.global = quiet_curve();
        settings.fan_control.save_curve_preset("Quiet").unwrap();
        settings.fan_control.global = FanCurve::default();
        settings.fan_control.save_curve_preset("Balanced").unwrap();
        let path = directory.join("export.json");
        settings.export_all(&path).unwrap();
        let imported = Settings::read_export(&path).unwrap();
        assert_eq!(imported.fan_control.curve_presets, settings.fan_control.curve_presets);
        assert_eq!(imported.fan_control.active_curve_preset(), Some("Balanced"));

        // Hand-edited files: blank and duplicate names are dropped, values clamped.
        let mut messy = Settings::default();
        messy.fan_control.curve_presets = vec![
            FanCurvePreset { name: " Loud ".into(), curve: FanCurve { hysteresis: 50.0, ..FanCurve::default() } },
            FanCurvePreset { name: "loud".into(), curve: FanCurve::default() },
            FanCurvePreset { name: "  ".into(), curve: FanCurve::default() },
        ];
        messy.normalize();
        assert_eq!(messy.fan_control.curve_presets.len(), 1);
        assert_eq!(messy.fan_control.curve_presets[0].name, "Loud");
        assert_eq!(messy.fan_control.curve_presets[0].curve.hysteresis, 10.0);
        let _ = fs::remove_dir_all(directory);
    }
}
