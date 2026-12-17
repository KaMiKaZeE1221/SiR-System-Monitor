//! Converts a settings backup exported by the Electron build (1.x,
//! `{ formatVersion, appVersion, exportedAt, data: { <localStorage keys> } }`)
//! into native settings. Most values were stored in localStorage, so they
//! arrive either as JSON values or as JSON encoded inside strings.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::config::{
    AlertCondition, AlertRule, AlertSeverity, DEFAULT_GROUP_ORDER, FanAssignment, FanChannel,
    FanCurve, FanCurvePoint, OVERLAY_CATEGORIES, OverlayCorner, OverlayStyle, Settings,
};

/// True when `document` looks like an Electron export.
pub fn is_electron_export(document: &Value) -> bool {
    document.get("data").is_some_and(Value::is_object) && document.get("settings").is_none()
}

/// Builds native settings from the export's `data` object. App-behaviour
/// settings (startup, tray, logging, Discord) are returned separately because
/// the native app keeps them in their own file.
pub fn convert(document: &Value) -> (Settings, Option<Value>) {
    let empty = Map::new();
    let data = document
        .get("data")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let get = |key: &str| data.get(key).map(decode);
    let text = |key: &str| get(key).and_then(|value| value.as_str().map(str::to_owned));
    let flag = |key: &str| get(key).and_then(|value| as_bool(&value));
    let number = |key: &str| get(key).and_then(|value| as_f64(&value));

    let mut settings = Settings::default();
    let layout = &mut settings.layout;

    // ----- appearance
    if let Some(mode) = text("displayMode") {
        layout.mode = mode;
    }
    if let Some(theme) = text("theme") {
        layout.palette = crate::config::Palette::for_theme(&theme);
        layout.theme = theme;
    }
    let palette_source = get("customColorPalettesV1")
        .and_then(|palettes| {
            palettes
                .get(if layout.mode == "light" {
                    "light"
                } else {
                    "dark"
                })
                .cloned()
        })
        .or_else(|| get("customColors"));
    if let Some(colors) = palette_source.as_ref().and_then(Value::as_object) {
        let palette = &mut layout.palette;
        for (key, target) in [
            ("font", &mut palette.font),
            ("sensorLabel", &mut palette.label),
            ("sensorValue", &mut palette.value),
            ("graph", &mut palette.graph),
            ("blockHeader", &mut palette.header),
            ("icon", &mut palette.icon),
            ("outline", &mut palette.outline),
            ("background", &mut palette.background),
            ("settingsPanel", &mut palette.settings_panel),
            ("settingsPanelAccent", &mut palette.settings_accent),
            ("settingsPanelIcon", &mut palette.settings_icon),
        ] {
            if let Some(color) = colors.get(key).and_then(Value::as_str).and_then(hex) {
                *target = color;
            }
        }
    }
    if let Some(family) = text("fontFamily") {
        layout.font_family = family;
    }
    if let Some(size) = text("fontSize") {
        layout.font_size = size;
    }
    if let Some(bold) = flag("fontBold") {
        layout.bold = bold;
    }
    if let Some(mono) = flag("valueFontMonospace") {
        layout.mono_values = mono;
    }
    if let Some(glow) = flag("disableGlowEffects") {
        layout.disable_glow = glow;
    }
    if let Some(style) = text("viewMode") {
        layout.style = match style.as_str() {
            "standard" => "classic",
            "compact" => "neon",
            "wide" => "minimal",
            "status" => "tags",
            "terminal" | "rail" | "glass" | "split" => style.as_str(),
            _ => "classic",
        }
        .to_owned();
    }
    if let Some(preset) = text("layoutPreset") {
        layout.layout_preset = preset;
    }
    if let Some(preset) = text("summaryLayoutPreset") {
        layout.summary_layout_preset = preset;
    }
    if let Some(config) = get("customLayoutConfig") {
        if let Some(width) = config.get("minCardWidth").and_then(as_f64) {
            layout.card_width = width as f32;
        }
        if let Some(height) = config.get("cardHeight").and_then(as_f64) {
            layout.card_height = height as f32;
        }
        if let Some(gap) = config.get("gap").and_then(as_f64) {
            layout.card_gap = gap as f32;
        }
    }
    if let Some(unit) = text("temperatureUnit") {
        layout.temperature_unit = unit.to_uppercase();
    }
    if let Some(animations) = get("animationSettings") {
        let target = &mut layout.animations;
        let read = |key: &str| animations.get(key).and_then(as_bool);
        target.enabled = read("enabled").unwrap_or(target.enabled);
        target.settings_dropdowns = read("settingsDropdowns").unwrap_or(target.settings_dropdowns);
        target.dialogs = read("dialogs").unwrap_or(target.dialogs);
        target.views = read("viewTransitions").unwrap_or(target.views);
        target.sensor_icons = read("sensorIcons").unwrap_or(target.sensor_icons);
        target.settings_icons = read("settingsIcons").unwrap_or(target.settings_icons);
        if let Some(speed) = animations.get("speed").and_then(Value::as_str) {
            target.speed = speed.to_owned();
        }
        if let Some(intensity) = animations.get("intensity").and_then(Value::as_str) {
            target.intensity = intensity.to_owned();
        }
    }

    // ----- sensors
    if let Some(selection) = get("sensorSelection").as_ref().and_then(Value::as_object) {
        for (id, value) in selection {
            match as_bool(value) {
                Some(true) => {
                    layout.shown_sensors.insert(id.clone());
                }
                Some(false) => {
                    layout.hidden_sensors.insert(id.clone());
                }
                None => {}
            }
        }
    }
    if let Some(names) = get("sensorCustomNames").as_ref().and_then(Value::as_object) {
        for (id, name) in names {
            if let Some(name) = name.as_str().filter(|name| !name.trim().is_empty()) {
                layout.custom_names.insert(id.clone(), name.to_owned());
            }
        }
    }
    if let Some(order) = get("sensorOrderByGroup")
        .as_ref()
        .and_then(Value::as_object)
    {
        for (group, ids) in order {
            layout.sensor_order.insert(group.clone(), strings(ids));
        }
    }
    if let Some(order) = get("windowOrder") {
        let mut groups = Vec::new();
        for key in strings(&order) {
            let group = group_key(&key);
            if DEFAULT_GROUP_ORDER.contains(&group.as_str()) && !groups.contains(&group) {
                groups.push(group);
            }
        }
        if !groups.is_empty() {
            layout.group_order = groups;
        }
    }
    // A group is hidden when its "Visible Sensors" switch or its Sensor Selection box is off.
    for (key, group) in [
        ("showFps", "fps"),
        ("showCpu", "cpu"),
        ("showGpu", "gpu"),
        ("showRam", "ram"),
        ("showPsu", "psu"),
        ("showFans", "fans"),
        ("showNetwork", "network"),
        ("showLatency", "latency"),
        ("showDrives", "drives"),
        ("showApp", "app"),
        ("showExternal", "other"),
    ] {
        if flag(key) == Some(false) {
            layout.hidden_groups.insert(group.to_owned());
        }
    }
    if let Some(categories) = get("sensorCategorySelection")
        .as_ref()
        .and_then(Value::as_object)
    {
        for (group, value) in categories {
            if as_bool(value) == Some(false) {
                layout.hidden_groups.insert(group.clone());
            }
        }
    }
    if let Some(graphs) = get("graphExpandedSensors") {
        layout.graph_sensors = strings(&graphs).into_iter().collect();
    }
    if let Some(rules) = get("sensorAlertRules").as_ref().and_then(Value::as_object) {
        for (id, rule) in rules {
            let defaults = AlertRule::default();
            layout.alerts.insert(
                id.clone(),
                AlertRule {
                    enabled: rule.get("enabled").and_then(as_bool).unwrap_or(true),
                    condition: match rule.get("operator").and_then(Value::as_str).unwrap_or(">=") {
                        ">" => AlertCondition::Above,
                        "<=" => AlertCondition::AtMost,
                        "<" => AlertCondition::Below,
                        _ => AlertCondition::AtLeast,
                    },
                    threshold: rule
                        .get("threshold")
                        .and_then(as_f64)
                        .unwrap_or(defaults.threshold),
                    cooldown_seconds: rule
                        .get("cooldownSec")
                        .and_then(as_f64)
                        .map_or(defaults.cooldown_seconds, |value| value.max(0.0) as u32),
                    severity: if rule.get("severity").and_then(Value::as_str) == Some("critical") {
                        AlertSeverity::Critical
                    } else {
                        AlertSeverity::Warning
                    },
                },
            );
        }
    }

    // ----- overlay
    let overlay = &mut layout.overlay;
    if let Some(enabled) = flag("overlayEnabled") {
        overlay.enabled = enabled;
    }
    if let Some(selection) = get("overlaySensorSelection")
        .as_ref()
        .and_then(Value::as_object)
    {
        // Keep the dashboard order where it is known, then the rest.
        let chosen: BTreeSet<&String> = selection
            .iter()
            .filter(|(_, value)| as_bool(value) == Some(true))
            .map(|(id, _)| id)
            .collect();
        let mut ordered = Vec::new();
        for group in &layout.group_order {
            for id in layout.sensor_order.get(group).into_iter().flatten() {
                if chosen.contains(id) && !ordered.contains(id) {
                    ordered.push(id.clone());
                }
            }
        }
        for id in chosen {
            if !ordered.contains(id) {
                ordered.push(id.clone());
            }
        }
        overlay.sensors = ordered;
    }
    if let Some(step) = text("overlayFontSize") {
        overlay.font_step = match step.as_str() {
            "small" => 0,
            "large" => 2,
            "xlarge" => 3,
            "xxlarge" => 4,
            _ => 1,
        };
    }
    if let Some(family) = text("overlayFontFamily") {
        overlay.font_family = family;
    }
    if let Some(bold) = flag("overlayFontBold") {
        overlay.bold = bold;
    }
    if let Some(color) = text("overlayTextColor").as_deref().and_then(hex) {
        overlay.text_color = color;
    }
    if let Some(color) = text("overlayValueColor").as_deref().and_then(hex) {
        overlay.value_color = color;
    }
    if let Some(color) = text("overlayBackgroundColor").as_deref().and_then(hex) {
        overlay.background_color = color;
    }
    if let Some(opacity) = number("overlayOpacity") {
        overlay.opacity = (opacity / 100.0) as f32;
    }
    if let Some(spacing) = number("overlayGroupSpacing") {
        overlay.group_spacing = spacing as f32;
    }
    if let Some(scale) = number("overlayScale") {
        overlay.unit_scale = scale as f32;
    }
    if let Some(units) = flag("overlayShowUnits") {
        overlay.show_units = units;
    }
    if let Some(style) = text("overlayStyle") {
        overlay.style = match style.as_str() {
            "grouped" => OverlayStyle::Grouped,
            "grouped-line" => OverlayStyle::GroupedLine,
            "category" => OverlayStyle::Category,
            _ => OverlayStyle::Compact,
        };
    }
    if let Some(position) = text("overlayPosition") {
        overlay.corner = match position.as_str() {
            "top-right" => OverlayCorner::TopRight,
            "bottom-left" => OverlayCorner::BottomLeft,
            "bottom-right" => OverlayCorner::BottomRight,
            _ => OverlayCorner::TopLeft,
        };
    }
    if flag("overlayCustomPositionEnabled") == Some(true)
        && let (Some(x), Some(y)) = (number("overlayCustomX"), number("overlayCustomY"))
    {
        overlay.corner = OverlayCorner::Custom;
        overlay.custom_position = Some([x as f32, y as f32]);
    }
    if let Some(hotkey) = text("overlayHotkey").filter(|hotkey| !hotkey.trim().is_empty()) {
        overlay.hotkey = hotkey;
    }
    if let Some(unlock) = flag("overlayDragUnlock") {
        overlay.locked = !unlock;
    }
    if let Some(limits) = get("overlayGroupLineLimits")
        .as_ref()
        .and_then(Value::as_object)
    {
        for (group, limit) in limits {
            if let Some(limit) = as_f64(limit) {
                overlay
                    .line_limits
                    .insert(group.clone(), limit.max(1.0) as u32);
            }
        }
    }
    if let Some(order) = get("overlayCategoryOrder") {
        let order: Vec<String> = strings(&order)
            .into_iter()
            .filter(|key| OVERLAY_CATEGORIES.contains(&key.as_str()))
            .collect();
        if !order.is_empty() {
            overlay.category_order = order;
        }
    }

    // ----- monitoring, sharing, fans
    if let Some(hide) = flag("sensorHideUnticked") {
        settings.hide_unticked = hide;
    }
    if let Some(summary) = flag("summaryMode") {
        settings.summary_mode = summary;
    }
    if let Some(rate) = number("refreshRate") {
        settings.refresh_interval_ms = rate as u64;
    }
    if let Some(seconds) = number("graphHistorySeconds") {
        settings.history_seconds = seconds as u32;
    }
    if let Some(host) = text("latencyHost").filter(|host| !host.trim().is_empty()) {
        settings.ping_host = host;
    }
    if let Some(enhanced) =
        get("providerSelection").and_then(|providers| providers.get("enhanced").and_then(as_bool))
    {
        settings.enhanced_sensors = enhanced;
    }
    if let Some(web) = get("webMonitorSettings") {
        let target = &mut settings.web_monitor;
        target.enabled = web
            .get("enabled")
            .and_then(as_bool)
            .unwrap_or(target.enabled);
        target.auto_start = web
            .get("autoStart")
            .and_then(as_bool)
            .unwrap_or(target.auto_start);
        if let Some(host) = web
            .get("host")
            .and_then(Value::as_str)
            .filter(|host| !host.trim().is_empty())
        {
            target.host = host.to_owned();
        }
        if let Some(port) = web.get("port").and_then(as_f64) {
            target.port = port.clamp(1_024.0, 65_535.0) as u16;
        }
        target.require_auth = web
            .get("requireAuth")
            .and_then(as_bool)
            .unwrap_or(target.require_auth);
        target.read_only = web
            .get("readOnlyApiMode")
            .and_then(as_bool)
            .unwrap_or(target.read_only);
    }
    if let Some(fan) = get("fanControlSettingsV1") {
        let target = &mut settings.fan_control;
        target.enabled = fan.get("enabled").and_then(as_bool).unwrap_or(false);
        target.low_rpm_safety = fan
            .get("lowRpmSafetyEnabled")
            .and_then(as_bool)
            .unwrap_or(false);
        if let Some(curve) = fan.get("globalCurve") {
            target.global = curve_from(curve);
        }
        if let Some(channels) = fan.get("channels").and_then(Value::as_object) {
            for (id, channel) in channels.iter().filter(|(id, _)| !id.starts_with("__")) {
                let assignment = match channel
                    .get("mode")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                {
                    "global" => FanAssignment::Global,
                    "manual" => FanAssignment::Manual,
                    "curve" | "custom" => FanAssignment::Custom,
                    _ => FanAssignment::Bios,
                };
                target.channels.insert(
                    id.clone(),
                    FanChannel {
                        assignment,
                        manual_percent: channel
                            .get("manualPercent")
                            .and_then(as_f64)
                            .unwrap_or(50.0),
                        offset_percent: channel
                            .get("offsetPercent")
                            .and_then(as_f64)
                            .unwrap_or(0.0),
                        curve: curve_from(channel),
                        hidden: channel.get("hidden").and_then(as_bool).unwrap_or(false),
                        collapsed: channel.get("collapsed").and_then(as_bool).unwrap_or(false),
                        display_name: channel
                            .get("displayName")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_owned(),
                    },
                );
            }
        }
    }

    settings.normalize();
    let behavior = get("appBehaviorSettings").filter(Value::is_object);
    (settings, behavior)
}

fn curve_from(value: &Value) -> FanCurve {
    let defaults = FanCurve::default();
    let points: Vec<FanCurvePoint> = value
        .get("curvePoints")
        .and_then(Value::as_array)
        .map(|points| {
            points
                .iter()
                .filter_map(|point| {
                    Some(FanCurvePoint {
                        temperature: point.get("temperature").and_then(as_f64)?,
                        percent: point.get("percent").and_then(as_f64)?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    FanCurve {
        primary_sensor_id: value
            .get("primarySensorId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        secondary_sensor_id: value
            .get("secondarySensorId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        average: value.get("sensorMode").and_then(Value::as_str) == Some("average"),
        points: if points.len() >= 2 {
            points
        } else {
            defaults.points
        },
        minimum_percent: value
            .get("minimumPercent")
            .and_then(as_f64)
            .unwrap_or(defaults.minimum_percent),
        hysteresis: value
            .get("hysteresis")
            .and_then(as_f64)
            .unwrap_or(defaults.hysteresis),
        emergency_temperature: value
            .get("emergencyTemperature")
            .and_then(as_f64)
            .unwrap_or(defaults.emergency_temperature),
    }
}

/// localStorage values are strings; JSON objects, arrays, numbers and booleans
/// inside them are decoded, anything else stays a string.
fn decode(value: &Value) -> Value {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                serde_json::from_str(trimmed).unwrap_or_else(|_| value.clone())
            } else {
                value.clone()
            }
        }
        _ => value.clone(),
    }
}

fn as_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) => match text.trim() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        Value::Number(number) => number.as_f64().map(|number| number != 0.0),
        _ => None,
    }
}

fn as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
    .filter(|number: &f64| number.is_finite())
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// "fpsGroup" → "fps", "externalGroup" → "other".
fn group_key(window: &str) -> String {
    let key = window.strip_suffix("Group").unwrap_or(window);
    if key == "external" {
        "other".to_owned()
    } else {
        key.to_owned()
    }
}

fn hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    let digits = match digits.len() {
        3 => digits
            .chars()
            .flat_map(|digit| [digit, digit])
            .collect::<String>(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let channel = |index: usize| u8::from_str_radix(&digits[index..index + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Converts a real backup: SIR_ELECTRON_BACKUP=in.json SIR_NATIVE_OUT=out.json cargo test convert_file -- --ignored
    #[test]
    #[ignore]
    fn convert_file() {
        let input = std::env::var("SIR_ELECTRON_BACKUP").unwrap();
        let output = std::env::var("SIR_NATIVE_OUT").unwrap();
        let mut settings =
            crate::config::Settings::read_export(std::path::Path::new(&input)).unwrap();
        settings.imported_behavior = None;
        settings.export_all(std::path::Path::new(&output)).unwrap();
    }
    #[test]
    fn converts_electron_backup() {
        let document = json!({
            "formatVersion": 2,
            "appVersion": "1.4.1",
            "data": {
                "theme": "green",
                "viewMode": "wide",
                "fontSize": "large",
                "fontBold": "true",
                "temperatureUnit": "c",
                "sensorSelection": "{\"a\":true,\"b\":false}",
                "sensorCustomNames": "{\"a\":\"Alpha\"}",
                "overlaySensorSelection": "{\"a\":true,\"b\":false}",
                "showFps": "false",
                "windowOrder": "[\"cpuGroup\",\"fpsGroup\",\"externalGroup\",\"appGroup\"]",
                "overlayOpacity": "40",
                "overlayStyle": "grouped-line",
                "overlayFontSize": "xlarge",
                "sensorAlertRules": "{\"a\":{\"enabled\":true,\"operator\":\"<\",\"threshold\":5,\"cooldownSec\":30,\"severity\":\"critical\"}}",
                "fanControlSettingsV1": "{\"enabled\":true,\"channels\":{\"c0\":{\"mode\":\"global\",\"displayName\":\"Rear Fan\",\"offsetPercent\":25},\"__sir_global_curve__\":{\"mode\":\"default\"}},\"globalCurve\":{\"primarySensorId\":\"t\",\"secondarySensorId\":\"u\",\"sensorMode\":\"average\",\"hysteresis\":0.5,\"curvePoints\":[{\"temperature\":0,\"percent\":20},{\"temperature\":85,\"percent\":100}]}}",
                "appBehaviorSettings": "{\"closeToTray\":true}"
            }
        });
        assert!(is_electron_export(&document));
        let (settings, behavior) = convert(&document);
        let layout = &settings.layout;
        assert_eq!(layout.style, "minimal");
        assert_eq!(layout.temperature_unit, "C");
        assert!(layout.shown_sensors.contains("a") && layout.hidden_sensors.contains("b"));
        assert_eq!(layout.custom_names["a"], "Alpha");
        assert_eq!(layout.overlay.sensors, vec!["a".to_owned()]);
        assert!(layout.hidden_groups.contains("fps"));
        assert_eq!(
            &layout.group_order[..3],
            &["cpu".to_owned(), "fps".to_owned(), "other".to_owned()]
        );
        assert_eq!(layout.overlay.opacity, 0.4);
        assert_eq!(layout.overlay.style, OverlayStyle::GroupedLine);
        assert_eq!(layout.overlay.font_step, 3);
        assert_eq!(layout.alerts["a"].condition, AlertCondition::Below);
        let fans = &settings.fan_control;
        assert!(fans.enabled && fans.global.average);
        assert_eq!(fans.global.hysteresis, 0.5);
        assert_eq!(fans.channels.len(), 1);
        assert_eq!(fans.channels["c0"].assignment, FanAssignment::Global);
        assert_eq!(fans.channels["c0"].display_name, "Rear Fan");
        assert_eq!(behavior.unwrap()["closeToTray"], true);
    }
}
