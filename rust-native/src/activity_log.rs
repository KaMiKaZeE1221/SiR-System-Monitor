//! Readable activity logging, matching what the Electron build wrote to its
//! log file: sensor collector state, FPS capture state, slow reads, sensor
//! sources, fan control, overlay, Summary mode, Web Monitor and every notice
//! the app shows. Each entry is written only when it changes, so the log stays
//! readable.

use std::time::{Duration, Instant};

use serde_json::Value;

use crate::NativeMonitorApp;
use crate::config::FanAssignment;

const GROUP_LABELS: &[(&str, &str)] = &[
    ("fps", "FPS"),
    ("cpu", "CPU"),
    ("gpu", "GPU"),
    ("ram", "RAM"),
    ("psu", "PSU"),
    ("fans", "Fans"),
    ("network", "Network"),
    ("latency", "Ping"),
    ("drives", "Drives"),
    ("other", "Other"),
];

impl NativeMonitorApp {
    /// Writes `message` once per change of `key` (or after `min_interval`, when given).
    pub(crate) fn log_activity(
        &mut self,
        level: &str,
        source: &str,
        key: &str,
        message: &str,
        min_interval: Option<Duration>,
    ) {
        let message = message.split_whitespace().collect::<Vec<_>>().join(" ");
        if message.is_empty() {
            return;
        }
        let signature = format!("{level}:{message}");
        let now = Instant::now();
        if let Some((previous, at)) = self.activity_log.get(key) {
            if *previous == signature {
                return;
            }
            if min_interval.is_some_and(|interval| now.duration_since(*at) < interval) {
                return;
            }
        }
        self.activity_log.insert(key.to_owned(), (signature, now));
        self.bridge.write_system_log(level, source, &message);
    }

    /// Called for every sensor snapshot.
    pub(crate) fn log_runtime_state(&mut self, diagnostics: &Value, read: Duration) {
        let flag = |key: &str| diagnostics.get(key).and_then(Value::as_bool) == Some(true);
        let number = |key: &str| diagnostics.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        let text = |key: &str| {
            diagnostics
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let enhanced = self.settings.enhanced_sensors;
        let providers = if enhanced {
            "Built-in, Enhanced hardware"
        } else {
            "Built-in"
        };

        let counts = GROUP_LABELS
            .iter()
            .map(|(group, label)| (*label, self.snapshot.groups.get(*group).map_or(0, Vec::len)))
            .collect::<Vec<_>>();
        let total: usize = counts.iter().map(|(_, count)| count).sum();
        let listed = counts
            .iter()
            .filter(|(_, count)| *count > 0)
            .map(|(label, count)| format!("{label} {count}"))
            .collect::<Vec<_>>();
        let collector = if flag("enhancedInitializing") {
            "discovering"
        } else if flag("enhancedAvailable") {
            "ready"
        } else if enhanced {
            "unavailable"
        } else {
            "disabled"
        };
        let ready = |key: &str| if flag(key) { "ready" } else { "pending" };
        let phases = if enhanced {
            format!(
                " Phases: processor {}, graphics {}, board {}, peripherals {}.",
                ready("enhancedProcessorAvailable"),
                ready("enhancedGraphicsAvailable"),
                ready("enhancedBoardAvailable"),
                ready("enhancedPeripheralAvailable")
            )
        } else {
            String::new()
        };
        let recovering = flag("recovering");
        let warning = text("warning");
        let message = format!(
            "Collector {collector}; providers {providers}; {} standard + {} enhanced; {total} grouped sensors ({}).{phases}{}{}",
            number("standardSensorCount") as u64,
            number("enhancedSensorCount") as u64,
            if listed.is_empty() {
                "none".to_owned()
            } else {
                listed.join(", ")
            },
            if recovering {
                " The last valid snapshot is being retained while the collector recovers."
            } else {
                ""
            },
            if warning.is_empty() {
                String::new()
            } else {
                format!(" Warning: {warning}")
            }
        );
        let level = if recovering || !warning.is_empty() {
            "WARN"
        } else {
            "INFO"
        };
        self.log_activity(level, "Sensors", "sensor-runtime-state", &message, None);

        if read >= Duration::from_secs(5) {
            let message = format!("Slow sensor read detected: {} ms.", read.as_millis());
            self.log_activity(
                "WARN",
                "Performance",
                "slow-sensor-read",
                &message,
                Some(Duration::from_secs(60)),
            );
        }

        if !diagnostics.is_null() {
            let error = text("nativeFpsError");
            let application = text("nativeFpsApplication");
            let state = if !error.is_empty() {
                format!("error: {error}")
            } else if flag("nativeFpsPaused") {
                "paused; no FPS or frame time sensor is in use".to_owned()
            } else if !application.is_empty() {
                format!(
                    "capturing {application} (PID {})",
                    number("nativeFpsProcessId") as u64
                )
            } else if flag("nativeFpsRunning") {
                "ready; waiting for a foreground 3D application".to_owned()
            } else if flag("nativeFpsAvailable") {
                "starting".to_owned()
            } else {
                "unavailable".to_owned()
            };
            // The capture method is left out: it switches every 30 s while frame generation
            // is probed, which would log the same state over and over.
            let method = [text("nativeFpsGpuVendor")]
                .into_iter()
                .filter(|value| !value.is_empty())
                .collect::<Vec<_>>();
            let method = if method.is_empty() {
                String::new()
            } else {
                format!(" ({})", method.join(", "))
            };
            let generation = if flag("nativeFrameGenerationActive") {
                let kind = text("nativeFrameGenerationMethod");
                format!(
                    " Frame generation active: {}.",
                    if kind.is_empty() {
                        "detected".to_owned()
                    } else {
                        kind
                    }
                )
            } else {
                String::new()
            };
            let level = if error.is_empty() { "INFO" } else { "WARN" };
            self.log_activity(
                level,
                "FPS",
                "fps-runtime-state",
                &format!("PresentMon {state}{method}.{generation}"),
                None,
            );
        }

        self.log_setting_states();
    }

    /// Logs switches the user changes anywhere in the app (written once per change).
    fn log_setting_states(&mut self) {
        let sources = if self.settings.enhanced_sensors {
            "Built-in, Enhanced hardware"
        } else {
            "Built-in"
        };
        self.log_activity(
            "INFO",
            "Sensors",
            "provider-selection",
            &format!("Sensor sources: {sources}."),
            None,
        );

        let fan = &self.settings.fan_control;
        let software = fan
            .channels
            .values()
            .filter(|channel| channel.assignment != FanAssignment::Bios)
            .count();
        let message = format!(
            "Fan control {}; {} configured channel{}, {software} under software control.",
            if fan.enabled { "enabled" } else { "disabled" },
            fan.channels.len(),
            if fan.channels.len() == 1 { "" } else { "s" }
        );
        self.log_activity("INFO", "Fan Control", "fan-control-state", &message, None);

        let overlay = &self.settings.layout.overlay;
        let message = format!(
            "On-screen overlay {} ({} sensors).",
            if overlay.enabled {
                "enabled"
            } else {
                "disabled"
            },
            overlay.sensors.len()
        );
        self.log_activity("INFO", "Overlay", "overlay-state", &message, None);

        let message = format!(
            "Summary mode {}.",
            if self.settings.summary_mode {
                "on"
            } else {
                "off"
            }
        );
        self.log_activity("INFO", "Dashboard", "summary-mode", &message, None);

        let web = &self.settings.web_monitor;
        let message = if self.web_running {
            format!(
                "Web service running on {}:{}; authentication {}; API-only mode {}.",
                web.host,
                web.port,
                if web.require_auth {
                    "required"
                } else {
                    "disabled"
                },
                if web.read_only { "on" } else { "off" }
            )
        } else {
            "Web service is stopped.".to_owned()
        };
        self.log_activity("INFO", "Web Monitor", "web-monitor-state", &message, None);
    }
}
