//! The Browser View (Web Monitor) page and its data. The page is the Electron
//! build's own web view, and the payload has the same shape Electron sent, so the
//! browser follows the app's theme, colours, fonts, style, layout, order,
//! names, graphs, alerts and Summary statistics.

use eframe::egui::Color32;
use serde_json::{Value, json};

use crate::config::{AlertSeverity, preset_card_width};
use crate::{NativeMonitorApp, Sensor, format_reading, normalize_units};

const WEB_PAGE: &str = include_str!("web_page.html");
const WEB_LOGO: &[u8] = include_bytes!("../assets/web_logo.png");

/// The page with the app logo embedded (used for the header and the tab icon).
pub fn web_page_html() -> String {
    WEB_PAGE.replace(
        "__SIR_LOGO__",
        &format!("data:image/png;base64,{}", base64(WEB_LOGO)),
    )
}

/// Native style ids → the Electron `viewMode` names the page understands.
fn view_mode(style: &str) -> &str {
    match style {
        "neon" => "compact",
        "minimal" => "wide",
        "tags" => "status",
        "terminal" | "rail" | "glass" | "split" => style,
        _ => "standard",
    }
}

fn css(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

impl NativeMonitorApp {
    pub(crate) fn web_payload(&self) -> Value {
        let layout = &self.settings.layout;
        let unit = layout.temperature_unit.as_str();
        let visible = self.visible_groups();
        let mut groups = serde_json::Map::new();
        for group in crate::config::DEFAULT_GROUP_ORDER {
            let sensors = if visible.iter().any(|value| value == group) {
                self.group_sensors(group, false)
                    .into_iter()
                    .map(|sensor| self.web_sensor(sensor, unit))
                    .collect()
            } else {
                Vec::new()
            };
            groups.insert((*group).to_owned(), Value::Array(sensors));
        }

        let theme = &self.theme;
        let layout_config = |preset: &str, width: f32, height: f32, gap: f32| {
            let (min_width, stacked) = preset_card_width(preset, width);
            let min_width = if stacked { width } else { min_width };
            // Custom cards can be resized in the page down to 180 px; the setting is their default width.
            json!({
                "minCardWidth": if preset == "custom" { 180.0 } else { min_width },
                "defaultCardWidth": min_width,
                "cardHeight": height,
                "gap": gap,
                "stacked": stacked
            })
        };
        // The Browser View has its own layout (Settings > Layout > Browser View); empty follows Normal mode.
        let (web_preset, web_config) = if layout.web_layout_preset.is_empty() {
            (
                layout.layout_preset.as_str(),
                layout_config(
                    &layout.layout_preset,
                    layout.card_width,
                    layout.card_height,
                    layout.card_gap,
                ),
            )
        } else {
            (
                layout.web_layout_preset.as_str(),
                layout_config(
                    &layout.web_layout_preset,
                    layout.web_card_width,
                    layout.web_card_height,
                    layout.web_card_gap,
                ),
            )
        };
        let web_order: Vec<String> = if layout.web_group_order.is_empty() {
            visible.clone()
        } else {
            layout
                .web_group_order
                .iter()
                .filter(|group| visible.contains(group))
                .cloned()
                .collect()
        };
        // Card sizes dragged in the page apply only to the Browser View's own Custom layout.
        let resizable = web_preset == "custom" && !layout.web_layout_preset.is_empty();
        let group_layout: serde_json::Map<String, Value> = if resizable {
            layout
                .web_group_sizes
                .iter()
                .map(|(group, [width, height])| {
                    (group.clone(), json!({ "width": width, "height": height }))
                })
                .collect()
        } else {
            serde_json::Map::new()
        };
        let palette = json!({
            "bgPrimary": css(theme.bg),
            "bgSecondary": css(theme.card),
            "bgTertiary": css(theme.title_sep),
            "textPrimary": css(theme.text),
            "textSecondary": css(theme.muted),
            "sensorLabel": css(theme.label),
            "sensorValue": css(theme.value),
            "iconColor": css(theme.icon),
            "graphColor": css(theme.graph),
            "blockHeaderColor": css(theme.title),
            "borderColor": css(theme.outline),
            "accent": css(theme.accent),
            "accentLight": css(theme.accent_light)
        });
        let animations = &layout.animations;
        json!({
            "app": "SiR System Monitor",
            "version": env!("CARGO_PKG_VERSION"),
            "updatedAt": if self.snapshot.captured_at_ms > 0 { self.snapshot.captured_at_ms } else { now_ms() },
            "mode": "builtin",
            "external": "N/A",
            "groups": groups,
            "settings": {
                "theme": layout.theme,
                "fontSize": layout.font_size,
                "fontFamily": layout.font_family,
                "valueMonospace": layout.mono_values,
                "fontBold": layout.bold,
                "disableGlow": layout.disable_glow,
                "animations": {
                    "enabled": animations.enabled,
                    "settingsDropdowns": animations.settings_dropdowns,
                    "dialogs": animations.dialogs,
                    "viewTransitions": animations.views,
                    "sensorIcons": animations.sensor_icons,
                    "settingsIcons": animations.settings_icons,
                    "speed": animations.speed,
                    "intensity": animations.intensity
                },
                "temperatureUnit": unit.to_lowercase(),
                "displayMode": if theme.dark { "dark" } else { "light" },
                "displayModePreference": layout.mode,
                "summaryMode": self.settings.summary_mode,
                "viewMode": view_mode(&layout.style),
                "layoutPreset": web_preset,
                "layoutConfig": web_config,
                "summaryLayoutPreset": layout.summary_layout_preset,
                "summaryLayoutConfig": layout_config(&layout.summary_layout_preset, layout.card_width, layout.card_height, layout.card_gap),
                "groupOrder": web_order,
                "summaryGroupOrder": web_order,
                "groupLayout": group_layout,
                "resizable": resizable,
                "summaryGroupLayout": {},
                "palette": palette
            }
        })
    }

    fn web_sensor(&self, sensor: &Sensor, unit: &str) -> Value {
        let raw = sensor.numeric();
        let (value, units) = match raw {
            Some(number) => {
                let (value, units) = normalize_units(number, &sensor.units, unit);
                (json!(value), units)
            }
            None => (sensor.value.clone(), sensor.units.clone()),
        };
        // Graph points use the same scale as the current reading.
        let convert = |sample: f64| -> f64 {
            match raw {
                Some(_) if sensor.is_temperature() => {
                    normalize_units(sample, &sensor.units, unit).0
                }
                Some(number) if number != 0.0 => sample * value.as_f64().unwrap_or(number) / number,
                _ => sample,
            }
        };
        let expanded = self.settings.layout.graph_sensors.contains(&sensor.id);
        let history = self.history.get(&sensor.id);
        let points = match (expanded, history) {
            (true, Some(history)) => {
                let count = history.samples.len() as i64;
                let step = self.settings.refresh_interval_ms as i64;
                let end = self.snapshot.captured_at_ms;
                history
                    .samples
                    .iter()
                    .enumerate()
                    .map(|(index, sample)| json!({ "ts": end - (count - 1 - index as i64) * step, "value": convert(*sample as f64) }))
                    .collect::<Vec<_>>()
            }
            _ => Vec::new(),
        };
        let summary = match (raw, history.filter(|history| history.count > 0)) {
            (Some(_), Some(history)) => {
                let average = history.average().unwrap_or(history.min);
                json!({
                    "min": convert(history.min),
                    "average": convert(average),
                    "max": convert(history.max),
                    "minFormatted": format_reading(history.min, &sensor.units, unit),
                    "averageFormatted": format_reading(average, &sensor.units, unit),
                    "maxFormatted": format_reading(history.max, &sensor.units, unit),
                    "count": history.count
                })
            }
            (Some(_), None) => json!({ "min": null, "average": null, "max": null, "count": 0 }),
            _ => Value::Null,
        };
        json!({
            "id": sensor.id,
            "name": self.display_name(sensor),
            "value": value,
            "units": units,
            "formatted": self.value_text(sensor),
            "alertSeverity": match self.sensor_alert(sensor) {
                Some(AlertSeverity::Critical) => "critical",
                Some(AlertSeverity::Warning) => "warning",
                None => "",
            },
            "expanded": expanded,
            "history": points,
            "summary": summary
        })
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let triple = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(TABLE[(triple >> (18 - index * 6) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_is_the_electron_web_view() {
        let page = web_page_html();
        assert!(page.contains("/api/monitor") && page.contains("applySyncedSettings"));
        assert!(page.contains("data:image/png;base64,iVBOR"));
        assert!(!page.contains("__SIR_LOGO__") && !page.contains("${"));
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(view_mode("minimal"), "wide");
    }
}
