#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod models {
    use serde::Deserialize;
    use serde_json::Value;

    #[derive(Debug, Deserialize)]
    pub struct HostResponse {
        pub id: Option<u64>,
        pub ok: Option<bool>,
        pub snapshot: Option<Value>,
        pub error: Option<String>,
        #[serde(rename = "type")]
        pub message_type: Option<String>,
    }
}

/// Product identity used by the modules shared with the Tauri compatibility build.
pub(crate) mod branding {
    pub const APP_NAME: &str = "SiR System Monitor Native";
    pub const BACKEND: &str = "Native Rust (egui/OpenGL, no WebView2)";
    pub const STARTUP_VALUE_NAME: &str = "SiR System Monitor Native";
    pub const USER_AGENT: &str = "SiR-System-Monitor-Native";
    pub const SUPPORT_BUNDLE_PREFIX: &str = "SiR-System-Monitor-Native-Support";
}

#[allow(dead_code)]
#[path = "../../rust-rewrite/src-tauri/src/bridge.rs"]
mod bridge;
#[allow(dead_code)]
#[path = "../../rust-rewrite/src-tauri/src/diagnostics.rs"]
mod diagnostics;
#[allow(dead_code)]
#[path = "../../rust-rewrite/src-tauri/src/discord.rs"]
mod discord;
#[allow(dead_code)]
#[path = "../../rust-rewrite/src-tauri/src/sensor_host.rs"]
mod sensor_host;
#[allow(dead_code)]
#[path = "../../rust-rewrite/src-tauri/src/watchdog.rs"]
mod watchdog;

mod activity_log;
mod collector;
mod config;
mod electron_import;
mod history;
mod kit;
mod motion;
mod overlay;
mod ping;
mod platform;
mod theme;
mod ui_dashboard;
mod ui_dialogs;
mod ui_fan;
mod ui_settings;
mod updater;
mod web_view;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::PathBuf,
    sync::{
        Arc,
        atomic::AtomicU64,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

/// Bytes downloaded so far, and where the finished, verified installer result arrives.
type UpdateDownload = (Arc<AtomicU64>, Receiver<Result<PathBuf, String>>);

use eframe::egui::{self, RichText, Vec2};
use serde_json::{Value, json};

use bridge::BridgeState;
use collector::{Collector, CollectorConfig, CollectorJob, CollectorMessage};
use config::{AlertRule, AlertSeverity, Settings};
use discord::DiscordPresence;
use history::HistoryStore;
use platform::InstanceGuard;
use theme::Theme;

use web_view::web_page_html;

// ---------------------------------------------------------------------------
// Snapshot model
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Sensor {
    id: String,
    name: String,
    value: Value,
    units: String,
    group: String,
    default_enabled: bool,
}

impl Sensor {
    fn from_value(value: &Value) -> Option<Self> {
        Some(Self {
            id: value.get("id")?.as_str()?.to_owned(),
            name: value
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Sensor")
                .to_owned(),
            value: value.get("value").cloned().unwrap_or(Value::Null),
            units: value
                .get("units")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            group: value
                .get("group")
                .and_then(Value::as_str)
                .unwrap_or("other")
                .to_owned(),
            default_enabled: value
                .get("defaultEnabled")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        })
    }

    fn numeric(&self) -> Option<f64> {
        self.value.as_f64().filter(|value| value.is_finite())
    }

    fn is_temperature(&self) -> bool {
        matches!(
            self.units
                .trim_start_matches('°')
                .to_ascii_lowercase()
                .as_str(),
            "c"
        )
    }

    fn display_value(&self, temperature_unit: &str) -> String {
        match &self.value {
            Value::Null => "--".to_owned(),
            Value::String(text) if text.trim().is_empty() => "--".to_owned(),
            Value::String(text) => text.trim().to_owned(),
            Value::Bool(value) => value.to_string(),
            value => match value.as_f64() {
                Some(number) => format_reading(number, &self.units, temperature_unit),
                None => value.to_string(),
            },
        }
    }
}

/// Mirrors `formatSensorNumericValue` from the Electron build: unit-specific
/// decimals, °C/°F conversion and binary scaling of bytes and byte rates.
fn format_reading(number: f64, units: &str, temperature_unit: &str) -> String {
    if !number.is_finite() {
        return "--".to_owned();
    }
    let (value, units) = normalize_units(number, units, temperature_unit);
    let lower = units.to_ascii_lowercase();
    let decimals = if units.is_empty() {
        if value.abs() >= 100.0 { 0 } else { 2 }
    } else {
        match lower.as_str() {
            "rpm" | "fps" | "%" | "mhz" | "khz" | "hz" | "s" | "processes" | "windows"
            | "sensors" | "alerts" | "connections" => 0,
            _ => 2,
        }
    };
    if units.is_empty() {
        format!("{value:.decimals$}")
    } else {
        format!("{value:.decimals$} {units}")
    }
}

fn normalize_units(number: f64, units: &str, temperature_unit: &str) -> (f64, String) {
    let plain = units.trim_start_matches('°').to_ascii_lowercase();
    if plain == "c" && temperature_unit == "F" {
        return (number * 9.0 / 5.0 + 32.0, "°F".to_owned());
    }
    if plain == "c" {
        return (number, "°C".to_owned());
    }
    let scale = |value: f64, suffix: &str, start: usize| {
        const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
        let mut scaled = value;
        let mut unit = start;
        while scaled.abs() >= 1024.0 && unit < UNITS.len() - 1 {
            scaled /= 1024.0;
            unit += 1;
        }
        (scaled, format!("{}{suffix}", UNITS[unit]))
    };
    match units {
        "B/s" => scale(number, "/s", 0),
        "B" => scale(number, "", 0),
        "KB/s" => scale(number, "/s", 1),
        _ => (number, units.to_owned()),
    }
}

fn sensor_catalog_path() -> PathBuf {
    platform::config_dir().join("sensor-catalog.json")
}

fn load_sensor_catalog() -> Vec<Sensor> {
    std::fs::read_to_string(sensor_catalog_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| value.get("sensors").and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(Sensor::from_value)
        .map(|sensor| Sensor { value: Value::Null, ..sensor })
        .collect()
}

fn save_sensor_catalog(sensors: &[Sensor]) {
    let list: Vec<Value> = sensors
        .iter()
        .map(|sensor| json!({ "id": sensor.id, "name": sensor.name, "units": sensor.units, "group": sensor.group, "defaultEnabled": sensor.default_enabled }))
        .collect();
    let path = sensor_catalog_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, json!({ "version": 1, "sensors": list }).to_string());
}

#[derive(Clone, Debug, Default)]
struct Snapshot {
    sensors: Vec<Sensor>,
    groups: BTreeMap<String, Vec<usize>>,
    fan_controls: Vec<Value>,
    captured_at_ms: i64,
    #[allow(dead_code)]
    enhanced_ready: bool,
    /// The collector has finished discovering sensors (no enhanced family still initializing).
    discovery_done: bool,
}

impl Snapshot {
    fn from_value(value: Value) -> Self {
        let sensors = value
            .get("sensors")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Sensor::from_value)
            .collect::<Vec<_>>();
        let mut snapshot = Self {
            sensors,
            groups: BTreeMap::new(),
            fan_controls: value
                .get("fanControls")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            captured_at_ms: value
                .get("timestamp")
                .and_then(Value::as_i64)
                .unwrap_or_default(),
            enhanced_ready: value
                .get("diagnostics")
                .and_then(|diagnostics| diagnostics.get("enhancedAvailable"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            discovery_done: value.get("diagnostics").is_some_and(|diagnostics| {
                let flag = |key: &str| diagnostics.get(key).and_then(Value::as_bool).unwrap_or(false);
                let initializing = flag("enhancedInitializing") || flag("enhancedCoreInitializing") || flag("enhancedPeripheralInitializing");
                let found = diagnostics.get("enhancedSensorCount").and_then(Value::as_u64).unwrap_or(0) > 0;
                !flag("enhancedRequested") || (!initializing && (found || !flag("enhancedAvailable")))
            }),
        };
        snapshot.regroup();
        snapshot
    }

    fn from_catalog(sensors: Vec<Sensor>) -> Self {
        let mut snapshot = Self { sensors, ..Self::default() };
        snapshot.regroup();
        snapshot
    }

    fn regroup(&mut self) {
        self.groups.clear();
        for (index, sensor) in self.sensors.iter().enumerate() {
            self.groups
                .entry(sensor.group.clone())
                .or_default()
                .push(index);
        }
    }

    /// Adds the PING card readings produced by the native ICMP sampler.
    fn add_ping(&mut self, stats: &ping::PingStats) {
        if stats.host.is_empty() {
            return;
        }
        let host = &stats.host;
        let rows = [
            (
                "ping_current",
                format!("Current ({host})"),
                stats.current,
                "ms",
            ),
            (
                "ping_average",
                format!("Average ({host})"),
                stats.average,
                "ms",
            ),
            (
                "ping_minimum",
                format!("Minimum ({host})"),
                stats.minimum,
                "ms",
            ),
            (
                "ping_maximum",
                format!("Maximum ({host})"),
                stats.maximum,
                "ms",
            ),
            (
                "ping_loss",
                format!("Packet Loss ({host})"),
                stats.loss_percent,
                "%",
            ),
        ];
        self.sensors.retain(|sensor| sensor.group != "latency");
        for (id, name, value, units) in rows {
            self.sensors.push(Sensor {
                id: id.to_owned(),
                name,
                value: value
                    .map(Value::from)
                    .unwrap_or_else(|| Value::String("Detecting...".into())),
                units: units.to_owned(),
                group: "latency".to_owned(),
                default_enabled: true,
            });
        }
        self.regroup();
    }

    /// Replaces the APP card readings (SiR's own resource use and collector timing).
    fn set_app(&mut self, rows: Vec<(&str, &str, f64, &str, bool)>) {
        self.sensors.retain(|sensor| sensor.group != "app");
        for (id, name, value, units, default_enabled) in rows {
            self.sensors.push(Sensor {
                id: id.to_owned(),
                name: name.to_owned(),
                value: Value::from((value * 100.0).round() / 100.0),
                units: units.to_owned(),
                group: "app".to_owned(),
                default_enabled,
            });
        }
        self.regroup();
    }

    fn sensor(&self, id: &str) -> Option<&Sensor> {
        self.sensors.iter().find(|sensor| sensor.id == id)
    }
}

fn group_label(group: &str) -> &str {
    match group {
        "fps" => "FPS",
        "cpu" => "CPU",
        "gpu" => "GPU",
        "ram" => "MEMORY",
        "psu" => "PSU",
        "fans" => "FANS",
        "network" => "NETWORK",
        "latency" => "PING",
        "drives" => "DRIVES",
        "app" => "APP",
        _ => "OTHER",
    }
}

// ---------------------------------------------------------------------------
// Application
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Dashboard,
    FanControl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialog {
    Diagnostics,
    SetupGuide,
    FanGuide,
    ImportSettings,
    EnhancedConfirm,
    CurvePresetConfirm,
}

/// A Saved Curves change that replaces or removes a saved curve, so it is confirmed first.
#[derive(Clone, Debug, PartialEq)]
enum CurvePresetConfirm {
    Overwrite(String),
    Delete(String),
}

enum UiEvent {
    ShowWindow,
    ToggleOverlay,
    Quit,
}

enum Action {
    ToggleHidden(String),
    ToggleGraph(String),
    ToggleOverlay(String),
    StartRename(String),
    StartAlert(String),
    MoveGroupTo(String, usize),
    MoveSensor(String, String, i32),
}

struct TrayHandles {
    _icon: tray_icon::TrayIcon,
}

struct NativeMonitorApp {
    settings: Settings,
    settings_path: PathBuf,
    dirty_since: Option<Instant>,
    bridge: Arc<BridgeState>,
    behavior: Value,
    collector: Collector,
    pinger: ping::Pinger,
    snapshot: Snapshot,
    /// Sensors seen last time, shown as placeholder rows until the collector has found them again,
    /// so every active card appears straight away at launch (Electron's sensor catalog cache).
    sensor_catalog: Vec<Sensor>,
    /// Once the collector's sensor list is complete, the live list replaces the cached one.
    catalog_settled: bool,
    started_at: Instant,
    app_usage: platform::app_usage::Sampler,
    /// The in-use sensor list last sent to the collector.
    active_sensor_ids: Option<Arc<Vec<String>>>,
    /// Sensor ids seen in the last snapshot, for advanced logging of added/removed sensors.
    logged_sensor_ids: Option<std::collections::BTreeSet<String>>,
    /// When to release idle start-up memory: a minute after launch and shortly after
    /// each move to the tray.
    trim_at: Option<Instant>,
    history: HistoryStore,
    last_error: Option<String>,
    last_read: Duration,
    discord: Arc<DiscordPresence>,
    watchdog: Option<watchdog::CrashWatchdog>,
    _tray: Option<TrayHandles>,
    ui_events: Receiver<UiEvent>,
    hotkeys: Option<global_hotkey::GlobalHotKeyManager>,
    registered_hotkey: Option<global_hotkey::hotkey::HotKey>,
    hotkey_error: Option<String>,
    instance: InstanceGuard,
    window_hidden: bool,
    minimize_hook: bool,
    paint_while_hidden: bool,
    exiting: bool,

    // Appearance
    theme: Theme,
    appearance_key: String,
    font_family_applied: String,
    logo: Option<egui::TextureHandle>,

    // Views and dialogs
    view: View,
    dialog: Option<Dialog>,
    rename: Option<(String, String)>,
    notice: Option<(String, Instant, bool)>,
    alert_fired: HashMap<String, Instant>,
    /// Last message written per activity-log key (see activity_log.rs).
    activity_log: HashMap<String, (String, Instant)>,

    // Dashboard interaction
    dragging_group: Option<String>,
    /// Card corner being dragged: (group, card size when the drag began).
    resizing_card: Option<(String, egui::Vec2)>,

    // Settings panel
    settings_search: String,
    open_groups: BTreeSet<&'static str>,
    open_sections: BTreeSet<&'static str>,
    sensor_filter: String,
    alert_sensor: String,
    alert_draft: AlertRule,
    profile_name: String,
    profile_selected: String,
    pending_import: Option<Box<Settings>>,
    ping_host_draft: String,
    runtime_stats: Value,
    runtime_stats_at: Option<Instant>,
    hardware_access: Value,
    update_receiver: Option<Receiver<Result<Value, String>>>,
    update_status: Option<Result<Value, String>>,
    /// Bytes downloaded so far and the result of the running installer download.
    update_download: Option<UpdateDownload>,
    update_installer: Option<Result<PathBuf, String>>,
    web_running: bool,
    web_status: String,

    // Fan control
    show_hidden_fans: bool,
    curve_target: String,
    curve_collapsed: bool,
    controls_collapsed: bool,
    saved_curves_collapsed: bool,
    dragging_point: Option<usize>,
    /// Name box of the Saved Curves card.
    curve_preset_name: String,
    /// Saved curve being renamed in place: (current name, edit buffer).
    curve_preset_rename: Option<(String, String)>,
    /// Overwrite or delete waiting for the user's confirmation.
    curve_preset_confirm: Option<CurvePresetConfirm>,

    // Dialogs
    diagnostics_list: Vec<Value>,
    diagnostics_output: String,
    diagnostics_busy: usize,
    diagnostics_status: String,
    guide_open: BTreeSet<usize>,
    fan_guide_open: BTreeSet<usize>,

    overlay_applied: Option<([f32; 2], bool)>,
    overlay_size: Vec2,
    /// When the overlay content first became smaller than its window (shrinks wait a moment).
    overlay_shrink_since: Option<Instant>,
    overlay_monitors: Vec<platform::Monitor>,
    overlay_monitors_at: Option<Instant>,
}

impl NativeMonitorApp {
    /// `headless`: no window exists (a disconnected Remote Desktop session), so there is
    /// no tray icon or hotkey, which both need a window message loop.
    fn new(
        ctx: egui::Context,
        bridge: Arc<BridgeState>,
        instance: InstanceGuard,
        watchdog: Option<watchdog::CrashWatchdog>,
        start_hidden: bool,
        headless: bool,
    ) -> Self {
        let settings_path = platform::config_dir().join("native-settings.json");
        let settings = Settings::load(&settings_path);

        let repaint = ctx.clone();
        let collector = Collector::start(
            sensor_host_directory(),
            CollectorConfig {
                enhanced: settings.enhanced_sensors,
                interval: Duration::from_millis(settings.refresh_interval_ms),
                fan_control: settings.fan_control.to_host_request(),
                // Everything stays live until the first snapshot tells us what exists.
                active_sensor_ids: None,
            },
            // A non-zero delay asks for one redraw; `request_repaint` always draws twice.
            move || repaint.request_repaint_after(Duration::from_millis(1)),
        );
        // Ping results are shown with the next sensor update (same interval) rather than
        // waking the window on their own: every wake costs a redraw, and in software
        // rendering each redraw costs real CPU time.
        let pinger = ping::Pinger::start(
            &settings.ping_host,
            Duration::from_millis(settings.refresh_interval_ms),
            || {},
        );

        let (event_sender, ui_events) = mpsc::channel();
        let tray = if headless {
            None
        } else {
            create_tray(&ctx, event_sender.clone())
        };
        let hotkeys = if headless {
            None
        } else {
            global_hotkey::GlobalHotKeyManager::new().ok()
        };
        {
            let sender = event_sender.clone();
            let ctx = ctx.clone();
            global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(
                move |event: global_hotkey::GlobalHotKeyEvent| {
                    if event.state == global_hotkey::HotKeyState::Pressed {
                        let _ = sender.send(UiEvent::ToggleOverlay);
                        ctx.request_repaint();
                    }
                },
            ));
        }

        let behavior = bridge
            .invoke("app-behavior:get", Vec::new())
            .unwrap_or_else(|_| json!({}));
        let discord = Arc::new(DiscordPresence::new());
        if bridge.discord_enabled() {
            let discord = Arc::clone(&discord);
            thread::spawn(move || {
                discord.set_enabled(true);
            });
        }

        let logo = window_icon().map(|icon| {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            ctx.load_texture(
                "sir-logo",
                image,
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
            )
        });
        let theme = Theme::from_layout(&settings.layout, true);
        let history_capacity = history_capacity(&settings);
        let show_guide = settings.show_setup_guide;
        let ping_host_draft = settings.ping_host.clone();
        let mut app = Self {
            history: HistoryStore::new(history_capacity),
            window_hidden: start_hidden && tray.is_some(),
            minimize_hook: false,
            _tray: tray,
            settings,
            settings_path,
            dirty_since: None,
            bridge,
            behavior,
            collector,
            pinger,
            snapshot: Snapshot::from_catalog(load_sensor_catalog()),
            sensor_catalog: load_sensor_catalog(),
            catalog_settled: false,
            started_at: Instant::now(),
            app_usage: platform::app_usage::Sampler::new(),
            active_sensor_ids: None,
            logged_sensor_ids: None,
            trim_at: Some(Instant::now() + Duration::from_secs(60)),
            last_error: None,
            last_read: Duration::ZERO,
            discord,
            watchdog,
            ui_events,
            hotkeys,
            registered_hotkey: None,
            hotkey_error: None,
            instance,
            paint_while_hidden: false,
            exiting: false,
            theme,
            appearance_key: String::new(),
            font_family_applied: String::new(),
            logo,
            view: View::Dashboard,
            dialog: show_guide.then_some(Dialog::SetupGuide),
            rename: None,
            notice: None,
            alert_fired: HashMap::new(),
            activity_log: HashMap::new(),
            dragging_group: None,
            resizing_card: None,
            settings_search: String::new(),
            open_groups: BTreeSet::new(),
            open_sections: BTreeSet::new(),
            sensor_filter: String::new(),
            alert_sensor: String::new(),
            alert_draft: AlertRule::default(),
            profile_name: String::new(),
            profile_selected: String::new(),
            pending_import: None,
            ping_host_draft,
            runtime_stats: json!({}),
            runtime_stats_at: None,
            hardware_access: bridge::hardware_access_status(),
            update_receiver: None,
            update_status: None,
            update_download: None,
            update_installer: None,
            web_running: false,
            web_status: "Stopped".into(),
            show_hidden_fans: false,
            curve_target: String::new(),
            curve_collapsed: false,
            controls_collapsed: false,
            saved_curves_collapsed: false,
            dragging_point: None,
            curve_preset_name: String::new(),
            curve_preset_rename: None,
            curve_preset_confirm: None,
            diagnostics_list: diagnostics::list().as_array().cloned().unwrap_or_default(),
            diagnostics_output: String::new(),
            diagnostics_busy: 0,
            diagnostics_status: "Ready to run a diagnostic.".into(),
            guide_open: BTreeSet::new(),
            fan_guide_open: BTreeSet::from([0]),
            overlay_applied: None,
            overlay_size: Vec2::new(360.0, 120.0),
            overlay_shrink_since: None,
            overlay_monitors: Vec::new(),
            overlay_monitors_at: None,
        };
        app.apply_appearance(&ctx);
        if start_hidden && app._tray.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        }
        app.apply_hotkey();
        if app.settings.web_monitor.auto_start || app.settings.web_monitor.enabled {
            app.start_web_monitor();
        }
        if app.behavior_flag("autoCheckForUpdates") {
            app.check_for_updates(&ctx);
        }
        app.bridge.write_system_log(
            "INFO",
            "Main",
            &format!(
                "{} {} started (PID {}, administrator {}).",
                branding::APP_NAME,
                env!("CARGO_PKG_VERSION"),
                std::process::id(),
                if bridge::is_elevated() { "yes" } else { "no" }
            ),
        );
        // Debug builds only: open a view straight away for screenshot checks.
        if cfg!(debug_assertions) {
            match std::env::var("SIR_TEST_VIEW").as_deref() {
                Ok("fan") => {
                    app.view = View::FanControl;
                    app.dialog = Some(Dialog::FanGuide);
                }
                Ok("fan-presets") => {
                    app.view = View::FanControl;
                    app.dialog = None;
                }
                Ok("alerts") => {
                    app.dialog = None;
                    app.settings.settings_open = true;
                    app.open_groups.insert("Monitoring");
                    app.open_sections.insert("Sensor Alerts");
                }
                Ok("about") => {
                    app.dialog = None;
                    app.settings.settings_open = true;
                    app.open_groups.insert("About");
                    app.open_sections.insert("Versions");
                }
                Ok("sources") => {
                    app.dialog = None;
                    app.settings.settings_open = true;
                    app.open_groups.insert("Monitoring");
                    app.open_sections.insert("Sensor Sources");
                }
                _ => {}
            }
        }
        app
    }

    // ----- state helpers --------------------------------------------------

    /// Rebuilds fonts, visuals and the cached theme when appearance settings change.
    fn apply_appearance(&mut self, ctx: &egui::Context) {
        let layout = &self.settings.layout;
        let fonts_key = format!("{}|{}", layout.font_family, layout.overlay.font_family);
        if self.font_family_applied != fonts_key {
            theme::install_fonts(ctx, &layout.font_family, &layout.overlay.font_family);
            self.font_family_applied = fonts_key;
        }
        let system_dark = ctx
            .system_theme()
            .is_none_or(|theme| theme == egui::Theme::Dark);
        let key = format!(
            "{}|{}|{:?}|{}|{}|{}|{}|{}|{}|{:?}",
            layout.mode,
            layout.theme,
            layout.palette,
            layout.font_size,
            layout.bold,
            layout.mono_values,
            layout.style,
            layout.disable_glow,
            system_dark,
            layout.animations
        );
        if key != self.appearance_key {
            self.theme = Theme::from_layout(layout, system_dark);
            self.theme.apply_visuals(ctx);
            self.appearance_key = key;
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty_since.get_or_insert_with(Instant::now);
    }

    fn save_settings_now(&mut self) {
        self.settings.normalize();
        if let Err(error) = self.settings.save(&self.settings_path) {
            self.bridge.write_system_log(
                "ERROR",
                "Settings",
                &format!("Saving settings failed: {error}"),
            );
            self.notify_error(format!("Saving settings failed: {error}"));
        }
        self.dirty_since = None;
    }

    fn notify(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.bridge.write_system_log("INFO", "App", &message);
        self.notice = Some((message, Instant::now(), false));
    }

    fn notify_error(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.bridge.write_system_log("WARN", "App", &message);
        self.notice = Some((message, Instant::now(), true));
    }

    fn behavior_flag(&self, key: &str) -> bool {
        self.behavior
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    fn sync_collector(&self) {
        let enhanced = self.settings.enhanced_sensors;
        let interval = Duration::from_millis(self.settings.refresh_interval_ms);
        let fan_control = self.settings.fan_control.to_host_request();
        self.collector.update(move |config| {
            config.enhanced = enhanced;
            config.interval = interval;
            config.fan_control = fan_control;
        });
        self.pinger.set_interval(interval);
    }

    /// Tells the sensor host which sensors are in use, so hardware with none of them
    /// is only refreshed now and then. Everything stays live while Settings or Fan
    /// Control is open (Sensor Selection and curve sources show every reading).
    fn update_active_sensors(&mut self) {
        let all_live = self.settings.settings_open
            || self.view == View::FanControl
            || self.settings.show_all_sensors;
        let wanted = if all_live {
            None
        } else {
            let mut ids = std::collections::BTreeSet::new();
            for group in self.visible_groups() {
                for sensor in self.group_sensors(&group, false) {
                    ids.insert(sensor.id.clone());
                }
            }
            let layout = &self.settings.layout;
            ids.extend(layout.overlay.sensors.iter().cloned());
            ids.extend(layout.graph_sensors.iter().cloned());
            if !layout.alerts_disabled {
                ids.extend(layout.alerts.keys().cloned());
            }
            Some(Arc::new(ids.into_iter().collect::<Vec<_>>()))
        };
        if wanted != self.active_sensor_ids {
            self.active_sensor_ids = wanted.clone();
            self.collector.update(move |config| config.active_sensor_ids = wanted);
        }
    }

    fn display_name<'a>(&'a self, sensor: &'a Sensor) -> &'a str {
        self.settings
            .layout
            .custom_names
            .get(&sensor.id)
            .map(String::as_str)
            .unwrap_or(&sensor.name)
    }

    fn sensor_visible(&self, sensor: &Sensor) -> bool {
        let layout = &self.settings.layout;
        if layout.hidden_sensors.contains(&sensor.id) {
            return false;
        }
        if self.settings.hide_unticked {
            return layout.shown_sensors.contains(&sensor.id) || sensor.default_enabled;
        }
        self.settings.show_all_sensors
            || sensor.default_enabled
            || layout.shown_sensors.contains(&sensor.id)
    }

    fn sensor_alert(&self, sensor: &Sensor) -> Option<AlertSeverity> {
        if self.settings.layout.alerts_disabled {
            return None;
        }
        let rule = self.settings.layout.alerts.get(&sensor.id)?;
        rule.triggered(sensor.numeric()?).then_some(rule.severity)
    }

    fn value_text(&self, sensor: &Sensor) -> String {
        sensor.display_value(&self.settings.layout.temperature_unit)
    }

    /// Visible sensors of a group in the user's order.
    fn group_sensors(&self, group: &str, include_hidden: bool) -> Vec<&Sensor> {
        let Some(indices) = self.snapshot.groups.get(group) else {
            return Vec::new();
        };
        let mut sensors = indices
            .iter()
            .map(|index| &self.snapshot.sensors[*index])
            .filter(|sensor| include_hidden || self.sensor_visible(sensor))
            .collect::<Vec<_>>();
        if let Some(order) = self.settings.layout.sensor_order.get(group) {
            sensors.sort_by_key(|sensor| {
                order
                    .iter()
                    .position(|id| *id == sensor.id)
                    .unwrap_or(usize::MAX)
            });
        }
        sensors
    }

    /// Adds cached sensors the collector hasn't reported yet as "--" rows, until the live
    /// list is complete; then saves the live list for the next launch.
    fn merge_sensor_catalog(&mut self) {
        if !self.catalog_settled {
            let complete = self.snapshot.discovery_done;
            if complete || self.started_at.elapsed() > Duration::from_secs(90) {
                self.catalog_settled = true;
            }
        }
        if !self.catalog_settled {
            let known: std::collections::HashSet<String> = self.snapshot.sensors.iter().map(|sensor| sensor.id.clone()).collect();
            let missing: Vec<Sensor> = self
                .sensor_catalog
                .iter()
                .filter(|sensor| !known.contains(&sensor.id))
                .cloned()
                .collect();
            if !missing.is_empty() {
                self.snapshot.sensors.extend(missing);
                self.snapshot.regroup();
            }
            return;
        }
        let live: Vec<Sensor> = self
            .snapshot
            .sensors
            .iter()
            .filter(|sensor| sensor.group != "latency")
            .map(|sensor| Sensor { value: Value::Null, ..sensor.clone() })
            .collect();
        let unchanged = live.len() == self.sensor_catalog.len()
            && live.iter().zip(&self.sensor_catalog).all(|(a, b)| a.id == b.id && a.name == b.name && a.units == b.units && a.group == b.group);
        if !unchanged && !live.is_empty() {
            save_sensor_catalog(&live);
            self.sensor_catalog = live;
        }
    }

    /// Groups shown on the dashboard, in order.
    fn visible_groups(&self) -> Vec<String> {
        self.settings
            .layout
            .group_order
            .iter()
            .filter(|group| !self.settings.layout.hidden_groups.contains(*group))
            .filter(|group| !self.group_sensors(group, false).is_empty())
            .cloned()
            .collect()
    }

    // ----- background messages -------------------------------------------

    fn receive_updates(&mut self) {
        let mut received = false;
        let mut diagnostics: Option<Value> = None;
        while let Ok(message) = self.collector.receiver.try_recv() {
            match message {
                CollectorMessage::Snapshot(value, elapsed) => {
                    diagnostics = value.get("diagnostics").cloned();
                    self.snapshot = Snapshot::from_value(value);
                    self.merge_sensor_catalog();
                    self.last_read = elapsed;
                    self.last_error = None;
                    received = true;
                }
                CollectorMessage::Error(error) => {
                    self.bridge
                        .write_sensor_error(&format!("Sensor snapshot failed: {error}"));
                    self.last_error = Some(error);
                }
                CollectorMessage::JobResult { title, result } => {
                    self.diagnostics_busy = self.diagnostics_busy.saturating_sub(1);
                    let text = match result {
                        Ok(value) => {
                            if let Some(path) = value.get("filePath").and_then(Value::as_str) {
                                format!("Support bundle saved to {path}")
                            } else {
                                value
                                    .get("output")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Completed.")
                                    .to_owned()
                            }
                        }
                        Err(error) => format!("Failed: {error}"),
                    };
                    self.diagnostics_status = format!("{title} finished.");
                    let separator = if self.diagnostics_output.is_empty() {
                        ""
                    } else {
                        "\n\n"
                    };
                    self.diagnostics_output = format!(
                        "{}{separator}== {title} ==\n{text}",
                        self.diagnostics_output
                    );
                }
            }
        }
        let ping = self.pinger.stats();
        let ping_changed = self.snapshot.sensor("ping_current").is_none_or(|sensor| {
            sensor.numeric() != ping.current || !sensor.name.contains(&ping.host)
        });
        if received || ping_changed {
            self.snapshot.add_ping(&ping);
        }
        if received {
            self.add_app_sensors();
            self.update_active_sensors();
            for sensor in &self.snapshot.sensors {
                if let Some(number) = sensor.numeric() {
                    self.history.record(&sensor.id, number);
                }
            }
            let ids = self
                .snapshot
                .sensors
                .iter()
                .map(|sensor| sensor.id.clone())
                .collect::<std::collections::HashSet<_>>();
            self.history.retain(|id| ids.contains(id));
            self.check_alerts();
            self.publish_web_payload();
            let read = self.last_read;
            self.log_runtime_state(&diagnostics.unwrap_or(Value::Null), read);
        }
        if let Some(receiver) = &self.update_receiver
            && let Ok(result) = receiver.try_recv()
        {
            if let Ok(status) = &result
                && status["updateAvailable"].as_bool() == Some(true)
            {
                let version = status["latestVersion"].as_str().unwrap_or("?").to_owned();
                self.bridge.write_system_log("INFO", "Updater", &format!("Version {version} is available."));
                self.notify(format!("Version {version} is available. Open Settings > Updates to install it."));
            }
            self.update_status = Some(result);
            self.update_receiver = None;
        }
        if let Some((_, receiver)) = &self.update_download
            && let Ok(result) = receiver.try_recv()
        {
            match &result {
                Ok(path) => self.bridge.write_system_log("INFO", "Updater", &format!("Downloaded and verified {}.", path.display())),
                Err(error) => self.bridge.write_system_log("WARN", "Updater", error),
            }
            self.update_installer = Some(result);
            self.update_download = None;
        }
    }

    /// Raises an in-app notice when an alert rule fires, honouring its cooldown.
    /// APP card: SiR's own footprint (this process and the helpers it started)
    /// plus collector timing, using the same sensor ids as the Electron build.
    fn add_app_sensors(&mut self) {
        let usage = self.app_usage.sample();
        let mb = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
        let hardware = || {
            self.snapshot
                .sensors
                .iter()
                .filter(|sensor| sensor.group != "latency" && sensor.group != "app")
        };
        let detected = hardware().count() as f64;
        let enabled = hardware().filter(|sensor| self.sensor_visible(sensor)).count() as f64;
        let alerts = self
            .settings
            .layout
            .alerts
            .iter()
            .filter(|(id, rule)| {
                !self.settings.layout.alerts_disabled
                    && self.snapshot
                    .sensor(id)
                    .and_then(Sensor::numeric)
                    .is_some_and(|value| rule.triggered(value))
            })
            .count() as f64;
        let rows = vec![
            ("app_cpu_usage", "SiR CPU Usage", usage.cpu_percent, "%", true),
            ("app_memory_usage", "SiR Memory Usage", mb(usage.memory_bytes), "MB", true),
            ("app_private_commit_memory", "SiR Private Commit", mb(usage.private_bytes), "MB", false),
            ("app_working_set_memory", "SiR Working Set Memory", mb(usage.working_set_bytes), "MB", false),
            ("app_peak_memory", "SiR Peak Memory", mb(usage.peak_working_set_bytes), "MB", false),
            ("app_process_count", "SiR Process Count", usage.process_count as f64, "processes", true),
            ("app_uptime", "SiR App Uptime", self.started_at.elapsed().as_secs() as f64, "s", true),
            ("app_refresh_interval", "Sensor Refresh Interval", self.settings.refresh_interval_ms as f64, "ms", true),
            ("app_sensor_read_duration", "Last Sensor Read Duration", self.last_read.as_secs_f64() * 1000.0, "ms", true),
            ("app_detected_sensor_count", "Detected Hardware Sensors", detected, "sensors", true),
            ("app_enabled_sensor_count", "Enabled Hardware Sensors", enabled, "sensors", false),
            ("app_active_alert_count", "Active Sensor Alerts", alerts, "alerts", false),
        ];
        self.snapshot.set_app(rows);
    }

    fn check_alerts(&mut self) {
        if self.settings.layout.alerts_disabled {
            return;
        }
        let mut messages = Vec::new();
        for (id, rule) in &self.settings.layout.alerts {
            let Some(sensor) = self.snapshot.sensor(id) else {
                continue;
            };
            let Some(value) = sensor.numeric() else {
                continue;
            };
            if !rule.triggered(value) {
                continue;
            }
            let cooldown = Duration::from_secs(rule.cooldown_seconds.max(5) as u64);
            if self
                .alert_fired
                .get(id)
                .is_some_and(|at| at.elapsed() < cooldown)
            {
                continue;
            }
            self.alert_fired.insert(id.clone(), Instant::now());
            messages.push(format!(
                "{}: {} is {} {} {}",
                if rule.severity == AlertSeverity::Critical {
                    "Critical"
                } else {
                    "Warning"
                },
                self.display_name(sensor),
                self.value_text(sensor),
                rule.condition.symbol(),
                rule.threshold
            ));
        }
        if let Some(message) = messages.pop() {
            self.notify_error(message);
        }
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        if self.instance.quit_requested() {
            self.quit();
        }
        if self.instance.show_requested() {
            self.show_window(ctx);
        }
        while let Ok(event) = self.ui_events.try_recv() {
            match event {
                UiEvent::ShowWindow => self.show_window(ctx),
                UiEvent::ToggleOverlay => {
                    self.settings.layout.overlay.enabled = !self.settings.layout.overlay.enabled;
                    self.mark_dirty();
                }
                UiEvent::Quit => self.quit(),
            }
        }
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        self.window_hidden = false;
        self.log_advanced("window-state", "Window", "Main window shown.");
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// Close and minimize go to the tray when those options are on. This runs from
    /// `logic`, because eframe skips the UI pass while the window is minimized.
    fn handle_window_state(&mut self, ctx: &egui::Context) {
        let (close_requested, minimized) = ctx.input(|input| {
            (input.viewport().close_requested(), input.viewport().minimized.unwrap_or(false))
        });
        if close_requested && !self.exiting {
            if self.behavior_flag("closeToTray") && self._tray.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_window(ctx);
            } else {
                self.shutdown();
            }
        }
        // eframe always shows the window after its first frame, even when it was created
        // hidden for Start minimized. Hide it again until the app is opened from the tray,
        // otherwise it sits on the taskbar while the app thinks it is in the tray.
        if self.window_hidden && self.started_at.elapsed() < Duration::from_secs(3) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let to_tray = self.behavior_flag("minimizeToTray") && self._tray.is_some();
        if !self.minimize_hook {
            let title = format!("{} v{}", platform::WINDOW_TITLE, env!("CARGO_PKG_VERSION"));
            let wake = ctx.clone();
            self.minimize_hook =
                platform::minimize_to_tray::install(&title, move || wake.request_repaint());
        }
        for event in platform::remote_session::take_events() {
            self.bridge.write_system_log("INFO", "Window", event);
        }
        platform::minimize_to_tray::set_enabled(to_tray);
        if platform::minimize_to_tray::take_request() && !self.window_hidden {
            self.hide_window(ctx);
        }
        // Fallback for a minimize that skips the window's system menu (such as Win+M).
        if minimized && !self.window_hidden && to_tray {
            self.hide_window(ctx);
            // Restore the minimized state so the window comes back normally from the tray.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        }
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        self.window_hidden = true;
        self.log_advanced("window-state", "Window", "Main window hidden to the tray.");
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.trim_at = Some(Instant::now() + Duration::from_secs(3));
        ctx.request_repaint_after(Duration::from_secs(3));
    }

    /// Orderly shutdown used by the tray, installer and normal close.
    fn shutdown(&mut self) {
        if self.exiting {
            return;
        }
        self.exiting = true;
        self.save_settings_now();
        let _ = self.bridge.invoke("web-monitor:stop", Vec::new());
        self.discord.disconnect();
        self.pinger.stop();
        self.collector.shutdown();
        if let Some(watchdog) = &self.watchdog {
            watchdog.stop();
        }
        self.bridge.write_system_log(
            "INFO",
            "Main",
            "SiR System Monitor completed a normal shutdown.",
        );
    }

    /// The Remote Desktop session was left. OpenGL has no display until a client connects
    /// again, and drawing then ends the process, so this copy shuts down and starts a
    /// windowless copy that keeps sensors, alerts, fan control and the Web Monitor running.
    fn hand_over_to_headless(&mut self) {
        self.bridge.write_system_log(
            "INFO",
            "Main",
            "Remote Desktop session disconnected; continuing without a window until it reconnects.",
        );
        self.shutdown();
        relaunch_self();
        std::process::exit(0);
    }

    /// One pass of the background work when there is no window: what `logic` does.
    fn headless_tick(&mut self, ctx: &egui::Context) {
        self.receive_updates();
        if self.instance.quit_requested() {
            self.quit();
        }
        while let Ok(event) = self.ui_events.try_recv() {
            if matches!(event, UiEvent::Quit) {
                self.quit();
            }
        }
        if let Some(since) = self.dirty_since
            && since.elapsed() >= Duration::from_millis(800)
        {
            self.save_settings_now();
        }
        let _ = ctx;
    }

    fn quit(&mut self) {
        self.shutdown();
        std::process::exit(0);
    }

    fn apply_hotkey(&mut self) {
        let Some(manager) = &self.hotkeys else {
            self.hotkey_error = Some("Global hotkeys are unavailable on this system.".into());
            return;
        };
        if let Some(previous) = self.registered_hotkey.take() {
            let _ = manager.unregister(previous);
        }
        self.hotkey_error = None;
        let text = self.settings.layout.overlay.hotkey.trim().to_owned();
        if text.is_empty() {
            return;
        }
        match text
            .replace(' ', "")
            .parse::<global_hotkey::hotkey::HotKey>()
        {
            Ok(hotkey) => match manager.register(hotkey) {
                Ok(()) => self.registered_hotkey = Some(hotkey),
                Err(error) => {
                    self.hotkey_error = Some(format!("Could not register {text}: {error}"))
                }
            },
            Err(error) => self.hotkey_error = Some(format!("Invalid hotkey {text}: {error}")),
        }
    }

    fn set_behavior(&mut self, key: &str, value: Value) {
        if let Some(object) = self.behavior.as_object_mut() {
            object.insert(key.to_owned(), value);
        }
        match self
            .bridge
            .invoke("app-behavior:set", vec![self.behavior.clone()])
        {
            Ok(saved) => {
                if let Err(error) = bridge::apply_startup_setting(&saved) {
                    self.notify_error(error);
                }
                if key == "enableDiscordRichPresence" {
                    let enabled = saved.get(key).and_then(Value::as_bool).unwrap_or(false);
                    let discord = Arc::clone(&self.discord);
                    thread::spawn(move || {
                        discord.set_enabled(enabled);
                    });
                }
                self.behavior = saved;
            }
            Err(error) => self.notify_error(error),
        }
    }

    fn discord_enabled(&self) -> bool {
        self.behavior_flag("enableDiscordRichPresence")
    }

    fn check_for_updates(&mut self, ctx: &egui::Context) {
        let (sender, receiver) = mpsc::channel();
        self.update_receiver = Some(receiver);
        self.update_status = None;
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(updater::check());
            ctx.request_repaint();
        });
    }

    fn download_update(&mut self, ctx: &egui::Context) {
        let Some(Ok(status)) = self.update_status.clone() else {
            return;
        };
        let progress = Arc::new(AtomicU64::new(0));
        let (sender, receiver) = mpsc::channel();
        self.update_download = Some((Arc::clone(&progress), receiver));
        self.update_installer = None;
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = updater::download(&status, progress);
            let _ = sender.send(result);
            ctx.request_repaint();
        });
    }

    /// Runs the verified installer and closes the app the normal way, so fans return to
    /// BIOS control before the installer replaces the files.
    fn install_update(&mut self) {
        let Some(Ok(path)) = self.update_installer.clone() else {
            return;
        };
        match updater::launch_installer(&path) {
            Ok(()) => {
                self.bridge.write_system_log("INFO", "Updater", "Started the update installer; closing the app.");
                self.quit();
            }
            Err(error) => self.notify_error(error),
        }
    }

    fn start_web_monitor(&mut self) {
        let web = &self.settings.web_monitor;
        let request = json!({
            "html": web_page_html(),
            "settings": {
                "host": web.host,
                "port": web.port,
                "requireAuth": web.require_auth,
                "authToken": web.auth_token,
                "readOnlyApiMode": web.read_only
            }
        });
        match self.bridge.invoke("web-monitor:start", vec![request]) {
            Ok(result) if result.get("ok").and_then(Value::as_bool) == Some(true) => {
                self.web_running = true;
                self.settings.web_monitor.enabled = true;
                let web = &self.settings.web_monitor;
                self.web_status = if web.read_only {
                    format!("Running on {}:{} (API-only mode)", web.host, web.port)
                } else {
                    format!("Running on {}:{}", web.host, web.port)
                };
                self.publish_web_payload();
            }
            Ok(result) => {
                self.web_running = false;
                self.web_status = format!(
                    "Error: {}",
                    result
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Failed to start.")
                );
                self.bridge.write_system_log(
                    "ERROR",
                    "Web Monitor",
                    &format!("Web service failed: {}", self.web_status),
                );
            }
            Err(error) => {
                self.web_running = false;
                self.web_status = format!("Error: {error}");
            }
        }
    }

    fn stop_web_monitor(&mut self) {
        let _ = self.bridge.invoke("web-monitor:stop", Vec::new());
        self.web_running = false;
        self.settings.web_monitor.enabled = false;
        self.web_status = "Stopped".into();
    }

    fn web_url(&self) -> String {
        let web = &self.settings.web_monitor;
        let host = web
            .host
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']');
        let host = match host {
            "" | "0.0.0.0" => "127.0.0.1".to_owned(),
            "::" => "[::1]".to_owned(),
            other if other.contains(':') => format!("[{other}]"),
            other => other.to_owned(),
        };
        let mut url = format!("http://{host}:{}/", web.port);
        if web.require_auth && !web.auth_token.is_empty() {
            url.push_str(&format!("?token={}", web.auth_token));
        }
        url
    }

    fn publish_web_payload(&mut self) {
        if !self.web_running {
            return;
        }
        if let Ok(result) = self
            .bridge
            .invoke("web-monitor:take-session-reset", Vec::new())
            && result.get("requested").and_then(Value::as_bool) == Some(true)
        {
            self.history.reset_session();
        }
        // Card corners dragged in the Browser View (Custom layout).
        if let Ok(result) = self
            .bridge
            .invoke("web-monitor:take-layout-changes", Vec::new())
            && let Some(changes) = result.get("changes").and_then(Value::as_array)
            && !changes.is_empty()
        {
            for change in changes {
                let group = change
                    .get("group")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let width = change.get("width").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let height = change.get("height").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                if config::DEFAULT_GROUP_ORDER.contains(&group) && width > 0.0 && height > 0.0 {
                    self.settings.layout.web_group_sizes.insert(
                        group.to_owned(),
                        [width.clamp(180.0, 1600.0), height.clamp(220.0, 900.0)],
                    );
                }
            }
            self.mark_dirty();
        }
        let payload = self.web_payload();
        let _ = self.bridge.invoke("web-monitor:update", vec![payload]);
    }

    fn apply_actions(&mut self, actions: Vec<Action>) {
        if actions.is_empty() {
            return;
        }
        for action in actions {
            let layout = &mut self.settings.layout;
            match action {
                Action::ToggleHidden(id) => {
                    if !layout.hidden_sensors.remove(&id) {
                        layout.shown_sensors.remove(&id);
                        layout.hidden_sensors.insert(id);
                    } else {
                        layout.shown_sensors.insert(id);
                    }
                }
                Action::ToggleGraph(id) => {
                    if !layout.graph_sensors.remove(&id) {
                        layout.graph_sensors.insert(id);
                    }
                }
                Action::ToggleOverlay(id) => {
                    if let Some(position) =
                        layout.overlay.sensors.iter().position(|value| *value == id)
                    {
                        layout.overlay.sensors.remove(position);
                    } else {
                        layout.overlay.sensors.push(id);
                    }
                }
                Action::StartRename(id) => {
                    let current = layout.custom_names.get(&id).cloned().unwrap_or_else(|| {
                        self.snapshot
                            .sensor(&id)
                            .map(|sensor| sensor.name.clone())
                            .unwrap_or_default()
                    });
                    self.rename = Some((id, current));
                }
                Action::StartAlert(id) => {
                    self.alert_draft = layout.alerts.get(&id).copied().unwrap_or_default();
                    self.alert_sensor = id;
                    self.settings.settings_open = true;
                    self.open_groups.insert("Monitoring");
                    self.open_sections.insert("Sensor Alerts");
                }
                Action::MoveGroupTo(group, target) => {
                    if let Some(index) = layout.group_order.iter().position(|value| *value == group)
                    {
                        let value = layout.group_order.remove(index);
                        let target = target.min(layout.group_order.len());
                        layout.group_order.insert(target, value);
                    }
                }
                Action::MoveSensor(group, id, delta) => {
                    let mut order = self
                        .group_sensors(&group, true)
                        .iter()
                        .map(|sensor| sensor.id.clone())
                        .collect::<Vec<_>>();
                    if let Some(index) = order.iter().position(|value| *value == id) {
                        let target =
                            (index as i32 + delta).clamp(0, order.len() as i32 - 1) as usize;
                        order.swap(index, target);
                    }
                    self.settings.layout.sensor_order.insert(group, order);
                }
            }
        }
        self.mark_dirty();
    }

    fn support_payload(&self) -> Value {
        json!({
            "settings": {
                "enhancedSensors": self.settings.enhanced_sensors,
                "refreshIntervalMs": self.settings.refresh_interval_ms,
                "showAllSensors": self.settings.show_all_sensors,
                "groupOrder": self.settings.layout.group_order,
                "hiddenSensorCount": self.settings.layout.hidden_sensors.len(),
                "renamedSensorCount": self.settings.layout.custom_names.len(),
                "alertCount": self.settings.layout.alerts.len(),
                "fanControlEnabled": self.settings.fan_control.enabled,
                "fanChannels": self.settings.fan_control.channels.iter().map(|(id, channel)| json!({ "controlId": id, "assignment": format!("{:?}", channel.assignment) })).collect::<Vec<_>>(),
                "webMonitorEnabled": self.settings.web_monitor.enabled,
                "overlayEnabled": self.settings.layout.overlay.enabled,
                "theme": self.settings.layout.theme,
                "layoutPreset": self.settings.layout.layout_preset
            },
            "behavior": self.behavior,
            "sensors": self.snapshot.sensors.iter().map(|sensor| json!({ "id": sensor.id, "group": sensor.group, "units": sensor.units })).collect::<Vec<_>>(),
            "hardwareAccess": self.hardware_access,
            "runtime": self.runtime_stats
        })
    }

    fn refresh_runtime_stats(&mut self) {
        if self
            .runtime_stats_at
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(2))
        {
            self.runtime_stats = self
                .bridge
                .invoke("app:get-runtime-stats", Vec::new())
                .unwrap_or_else(|_| json!({}));
            self.runtime_stats_at = Some(Instant::now());
        }
    }

    // ----- overlay --------------------------------------------------------

    fn toast(&mut self, ctx: &egui::Context) {
        let Some((message, at, error)) = self.notice.clone() else {
            return;
        };
        if at.elapsed() > Duration::from_secs(7) {
            self.notice = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        let theme = &self.theme;
        egui::Area::new(egui::Id::unique("sir-toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -20.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme.card)
                    .stroke(egui::Stroke::new(
                        1.0,
                        if error { theme.critical } else { theme.accent },
                    ))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(460.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if error {
                                    theme::icon::EXCLAMATION_TRIANGLE_FILL
                                } else {
                                    theme::icon::INFO_CIRCLE
                                })
                                .font(Theme::fixed_icon(16.0))
                                .color(if error {
                                    theme.critical
                                } else {
                                    theme.accent_light
                                }),
                            );
                            ui.label(
                                RichText::new(message)
                                    .font(Theme::fixed_semibold(14.0))
                                    .color(theme.text),
                            );
                        });
                    });
            });
    }
}

impl eframe::App for NativeMonitorApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if platform::remote_session::take_disconnect() {
            self.hand_over_to_headless();
        }
        self.receive_updates();
        self.handle_events(ctx);
        self.handle_window_state(ctx);
        if let Some(at) = self.trim_at {
            let now = Instant::now();
            if now >= at {
                self.trim_at = None;
                if self.behavior_flag("enableAdvancedLogging") {
                    let before = self
                        .snapshot
                        .sensor("app_memory_usage")
                        .and_then(Sensor::numeric)
                        .unwrap_or(0.0);
                    self.log_activity(
                        "DEBUG",
                        "Performance",
                        "memory-trim",
                        &format!("Releasing unused memory; SiR memory before: {before:.1} MB."),
                        None,
                    );
                    self.activity_log.remove("memory-trim");
                }
                thread::spawn(platform::app_usage::trim_tree);
            } else {
                ctx.request_repaint_after(at - now);
            }
        }
        if let Some(since) = self.dirty_since {
            if since.elapsed() >= Duration::from_millis(800) {
                self.save_settings_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(850));
            }
        }
        // Keep the overlay painting while the main window lives in the tray.
        let want_hidden_paint = self.window_hidden && self.settings.layout.overlay.enabled;
        if want_hidden_paint && !self.paint_while_hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
        self.paint_while_hidden = want_hidden_paint;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_appearance(&ctx);


        if self.settings.settings_open {
            egui::Panel::left("sir-settings")
                .exact_size(505.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(self.theme.panel)
                        .inner_margin(egui::Margin {
                            left: 12,
                            right: 4,
                            top: 10,
                            bottom: 10,
                        }),
                )
                .show(ui, |ui| self.settings_panel(ui));
        }
        egui::Panel::top("sir-header")
            .exact_size(78.0)
            .frame(egui::Frame::new().fill(self.theme.header_bg))
            .show(ui, |ui| self.header(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(self.theme.bg)
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 6,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show(ui, |ui| match self.view {
                View::Dashboard => self.dashboard(ui),
                View::FanControl => self.fan_control(ui),
            });
        self.dialogs(&ctx);
        self.toast(&ctx);
        self.overlay(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // eframe also uses this colour when Windows asks the overlay window to redraw
        // itself, so it must stay transparent or the overlay flashes a solid background.
        // The main window's panels paint their own opaque background.
        [0.0, 0.0, 0.0, 0.0]
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown();
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn history_capacity(settings: &Settings) -> usize {
    ((settings.history_seconds as u64 * 1000) / settings.refresh_interval_ms.max(250))
        .clamp(30, 3_600) as usize
}

/// `new Date().toISOString().replace(/[:.]/g, '-')`, as Electron names exports.
fn iso_timestamp_for_file() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_millis() as i64)
        .unwrap_or_default();
    let (days, rest) = (millis.div_euclid(86_400_000), millis.rem_euclid(86_400_000));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}-{:02}-{:02}-{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1_000 % 60,
        rest % 1_000
    )
}

/// Regenerable data only: the window/layout state eframe keeps between runs.
fn cache_directory() -> PathBuf {
    platform::config_dir().join("cache")
}

fn directory_size(path: &std::path::Path) -> u64 {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => directory_size(&entry.path()),
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn create_tray(ctx: &egui::Context, sender: Sender<UiEvent>) -> Option<TrayHandles> {
    use tray_icon::{
        Icon, MouseButton, TrayIconBuilder, TrayIconEvent,
        menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    };
    let show = MenuItem::new("Open SiR System Monitor", true, None);
    let overlay = MenuItem::new("Toggle overlay", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    menu.append(&show).ok()?;
    menu.append(&overlay).ok()?;
    menu.append(&PredefinedMenuItem::separator()).ok()?;
    menu.append(&quit).ok()?;
    let icon = Icon::from_resource(1, Some((32, 32))).ok();
    let mut builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        // Left click does nothing; double-click opens the app and right click shows the menu.
        .with_menu_on_left_click(false)
        .with_tooltip("SiR System Monitor");
    if let Some(icon) = icon {
        builder = builder.with_icon(icon);
    }
    let tray = builder.build().ok()?;

    let (show_id, overlay_id, quit_id) =
        (show.id().clone(), overlay.id().clone(), quit.id().clone());
    let menu_sender = sender.clone();
    let menu_ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let message = if event.id == show_id {
            Some(UiEvent::ShowWindow)
        } else if event.id == overlay_id {
            Some(UiEvent::ToggleOverlay)
        } else if event.id == quit_id {
            Some(UiEvent::Quit)
        } else {
            None
        };
        if let Some(message) = message {
            let _ = menu_sender.send(message);
            menu_ctx.request_repaint();
        }
    })));
    let tray_ctx = ctx.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } = event
        {
            let _ = sender.send(UiEvent::ShowWindow);
            tray_ctx.request_repaint();
        }
    }));
    Some(TrayHandles { _icon: tray })
}

/// Whether this run draws with the software renderer (WARP) instead of OpenGL.
pub(crate) static SOFTWARE_RENDERING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Versions of the bundled components, read once from their files.
pub(crate) struct ComponentVersions {
    pub lhm: Option<String>,
    pub present_mon: Option<String>,
}

pub(crate) fn component_versions() -> &'static ComponentVersions {
    static VERSIONS: std::sync::OnceLock<ComponentVersions> = std::sync::OnceLock::new();
    VERSIONS.get_or_init(|| {
        let directory = sensor_host_directory();
        let read = |file: &str| {
            directory
                .as_ref()
                .and_then(|directory| platform::file_product_version(&directory.join(file)))
        };
        ComponentVersions {
            lhm: read("LibreHardwareMonitorLib.dll"),
            // PresentMon.exe has no version resource; this is the build the sensor-host
            // build script downloads (scripts/build-sensor-host.ps1).
            present_mon: read("PresentMon.exe").or_else(|| {
                directory
                    .as_ref()
                    .filter(|directory| directory.join("PresentMon.exe").is_file())
                    .map(|_| "2.6.1".to_owned())
            }),
        }
    })
}

fn sensor_host_directory() -> Option<PathBuf> {
    if let Some(directory) = platform::executable_dir() {
        for candidate in [directory.join("sensor-host"), directory.clone()] {
            if candidate.join("SiR.SensorHost.exe").is_file() {
                return Some(candidate);
            }
        }
    }
    let development = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../sensor-host/bin")
        .canonicalize()
        .ok();
    development.filter(|directory| directory.join("SiR.SensorHost.exe").is_file())
}

fn window_icon() -> Option<egui::IconData> {
    // The 256px PNG frame inside the bundled .ico is enough for the title bar and taskbar.
    let bytes = include_bytes!("../../SiR_SM_Circle.ico");
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    (0..count)
        .filter_map(|index| {
            let entry = 6 + index * 16;
            let size = u32::from_le_bytes(bytes[entry + 8..entry + 12].try_into().ok()?) as usize;
            let offset =
                u32::from_le_bytes(bytes[entry + 12..entry + 16].try_into().ok()?) as usize;
            bytes.get(offset..offset + size)
        })
        .find(|image| image.starts_with(b"\x89PNG"))
        .and_then(|png| eframe::icon_data::from_png_bytes(png).ok())
}

fn main() -> eframe::Result {
    let arguments = std::env::args().collect::<Vec<_>>();
    let has = |flag: &str| arguments.iter().any(|argument| argument == flag);

    if has("--sir-quit") {
        platform::signal_existing_quit();
        return Ok(());
    }

    let elevation_attempted = has("--sir-elevation-relaunch-attempted");
    let handoff = has("--sir-session-handoff");
    let install_driver = has("--sir-install-hardware-access-driver");
    let startup_launch = has("--sir-startup");

    // An elevated relaunch can briefly overlap the exiting parent.
    let mut instance = InstanceGuard::acquire();
    if instance.is_none() && (elevation_attempted || handoff) {
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(100));
            instance = InstanceGuard::acquire();
            if instance.is_some() {
                break;
            }
        }
    }
    let Some(instance) = instance else {
        platform::signal_existing_show();
        return Ok(());
    };

    let config_dir = platform::config_dir();
    let bridge = Arc::new(BridgeState::new(&config_dir));
    if (bridge.launch_as_administrator() || install_driver)
        && !bridge::is_elevated()
        && !elevation_attempted
    {
        let mut elevated = vec!["--sir-elevation-relaunch-attempted".to_string()];
        if install_driver {
            elevated.push("--sir-install-hardware-access-driver".into());
        }
        if startup_launch {
            elevated.push("--sir-startup".into());
        }
        drop(instance);
        if bridge::restart_elevated(&elevated).is_ok() {
            return Ok(());
        }
        let Some(reacquired) = InstanceGuard::acquire() else {
            return Ok(());
        };
        return run(bridge, reacquired, install_driver, startup_launch);
    }
    run(bridge, instance, install_driver, startup_launch)
}

fn run(
    bridge: Arc<BridgeState>,
    instance: InstanceGuard,
    install_driver: bool,
    startup_launch: bool,
) -> eframe::Result {
    let executable_dir = platform::executable_dir();
    if install_driver && bridge::is_elevated() {
        let result = bridge::install_hardware_access_driver(executable_dir.as_deref());
        bridge.write_system_log(
            if result.is_ok() { "INFO" } else { "ERROR" },
            "Hardware Access",
            &match &result {
                Ok(()) => "PawnIO driver installation completed.".to_owned(),
                Err(error) => format!("PawnIO driver installation failed: {error}"),
            },
        );
    }
    if startup_launch {
        let delay = bridge.startup_delay();
        if !delay.is_zero() {
            thread::sleep(delay);
        }
    }
    let watchdog = watchdog::CrashWatchdog::start(
        executable_dir.as_deref(),
        &platform::config_dir(),
        bridge.watchdog_log_path().as_deref(),
    )
    .ok();
    install_panic_log(bridge.watchdog_log_path());
    if let Some(path) = bridge.watchdog_log_path() {
        platform::install_crash_log(path);
    }
    if platform::remote_session::is_disconnected_now() {
        run_headless(bridge, instance, watchdog, true);
        return Ok(());
    }
    let start_hidden = bridge.start_minimized();
    let software_rendering = bridge
        .invoke("app-behavior:get", Vec::new())
        .ok()
        .and_then(|value| value.get("disableGpuAcceleration").and_then(Value::as_bool))
        .unwrap_or(false);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!(
            "{} v{}",
            platform::WINDOW_TITLE,
            env!("CARGO_PKG_VERSION")
        ))
        .with_app_id("com.sir.systemmonitor.native")
        .with_inner_size([1600.0, 940.0])
        .with_min_inner_size([960.0, 600.0])
        // The GL surface is created with an alpha channel only when the root window is
        // transparent; without it the overlay window shows a dark box behind its text.
        // The root still paints an opaque background (see `clear_color`).
        .with_transparent(true)
        .with_visible(!start_hidden);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    SOFTWARE_RENDERING.store(software_rendering, std::sync::atomic::Ordering::Relaxed);
    let mut options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        persist_window: true,
        ..Default::default()
    };
    if software_rendering {
        // Windows has no software OpenGL that egui can use, so software rendering draws
        // with Direct3D 12 on WARP (Microsoft Basic Render Driver): no GPU memory at all.
        options.renderer = eframe::Renderer::Wgpu;
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
            setup.instance_descriptor.backends = wgpu::Backends::DX12;
            setup.native_adapter_selector = Some(Arc::new(|adapters: &[wgpu::Adapter], _surface: Option<&wgpu::Surface<'_>>| {
                adapters
                    .iter()
                    .find(|adapter| adapter.get_info().device_type == wgpu::DeviceType::Cpu)
                    .cloned()
                    .ok_or_else(|| "The software renderer (WARP) is not available.".to_owned())
            }));
        }
    }
    let fallback_bridge = Arc::clone(&bridge);
    let result = eframe::run_native(
        "SiR System Monitor Native",
        options,
        Box::new(move |context| {
            Ok(Box::new(NativeMonitorApp::new(
                context.egui_ctx.clone(),
                bridge,
                instance,
                watchdog,
                start_hidden,
                false,
            )))
        }),
    );
    // The window could not be created (or drawing failed) because the Remote Desktop
    // session was just left: come back as a windowless copy instead of staying closed.
    if let Err(error) = &result {
        thread::sleep(Duration::from_secs(2));
        if platform::remote_session::is_disconnected_now() {
            relaunch_self();
        } else if software_rendering {
            // Software rendering could not start: switch hardware acceleration back on and
            // start again, rather than leaving SiR unable to open.
            fallback_bridge.write_system_log(
                "ERROR",
                "Main",
                &format!("Software rendering failed to start ({error}); switching back to OpenGL."),
            );
            if let Ok(mut behavior) = fallback_bridge.invoke("app-behavior:get", Vec::new())
                && let Some(object) = behavior.as_object_mut()
            {
                object.insert("disableGpuAcceleration".into(), Value::Bool(false));
                let _ = fallback_bridge.invoke("app-behavior:set", vec![behavior]);
            }
            relaunch_self();
        }
    }
    result
}

/// Starts a new copy of SiR (used to switch between windowless and windowed running).
/// It waits for this copy to exit before taking over.
fn relaunch_self() {
    if let Ok(exe) = std::env::current_exe() {
        let mut command = std::process::Command::new(exe);
        command.arg("--sir-session-handoff");
        if let Some(dir) = platform::executable_dir() {
            command.current_dir(dir);
        }
        let _ = command.spawn();
    }
}

/// Runs SiR without any window while this Remote Desktop session is disconnected (a
/// window cannot be created then). When a client connects, a normal copy takes over.
fn run_headless(
    bridge: Arc<BridgeState>,
    instance: InstanceGuard,
    watchdog: Option<watchdog::CrashWatchdog>,
    start_hidden: bool,
) {
    bridge.write_system_log(
        "INFO",
        "Main",
        "No Remote Desktop client is connected; running without a window (sensors, alerts, fan control and the Web Monitor keep running).",
    );
    let ctx = egui::Context::default();
    let mut app = NativeMonitorApp::new(ctx.clone(), bridge, instance, watchdog, start_hidden, true);
    loop {
        app.headless_tick(&ctx);
        if !platform::remote_session::is_disconnected_now() {
            app.bridge.write_system_log(
                "INFO",
                "Main",
                "Remote Desktop session connected; reopening the window.",
            );
            app.shutdown();
            relaunch_self();
            std::process::exit(0);
        }
        thread::sleep(Duration::from_millis(250));
    }
}

/// Writes a panic (the app is built with panic = "abort", so a panic ends it) to the
/// readable log, so an unexpected close can be traced.
fn install_panic_log(log_path: Option<std::path::PathBuf>) {
    let Some(log_path) = log_path else {
        return;
    };
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!(" at {}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".to_owned());
        let stamp = bridge::current_log_timestamp();
        if let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(&log_path) {
            use std::io::Write as _;
            let _ = writeln!(file, "[{stamp}] [ERROR] [Main] SiR System Monitor stopped unexpectedly: {message}{location}");
        }
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_groups_sensor_records() {
        let snapshot = Snapshot::from_value(json!({
            "timestamp": 42,
            "sensors": [
                { "id": "builtin_os_cpu_load", "name": "CPU Load", "value": 12.5, "units": "%", "group": "cpu", "defaultEnabled": true },
                { "id": "builtin_os_memory_load", "name": "Memory Usage", "value": 25.25, "units": "GB", "group": "ram", "defaultEnabled": true }
            ],
            "fanControls": [ { "id": "/lpc/0/control/0" } ],
            "diagnostics": { "enhancedAvailable": false }
        }));
        assert_eq!(snapshot.sensors.len(), 2);
        assert_eq!(
            snapshot.sensors[snapshot.groups["cpu"][0]].display_value("C"),
            "12 %"
        );
        assert_eq!(
            snapshot.sensors[snapshot.groups["ram"][0]].display_value("C"),
            "25.25 GB"
        );
        assert_eq!(snapshot.captured_at_ms, 42);
        assert_eq!(snapshot.fan_controls.len(), 1);
    }

    #[test]
    fn text_sensor_keeps_address_value() {
        let sensor = Sensor::from_value(&json!({
            "id": "builtin_os_network_lan_ip", "name": "Primary IP Address", "value": "192.168.1.10",
            "units": "", "group": "network", "defaultEnabled": true
        }))
        .expect("sensor should parse");
        assert_eq!(sensor.display_value("C"), "192.168.1.10");
    }

    #[test]
    fn readings_follow_electron_formatting() {
        assert_eq!(format_reading(7_723_550.0, "B/s", "C"), "7.37 MB/s");
        assert_eq!(format_reading(512.0, "B/s", "C"), "512.00 B/s");
        assert_eq!(format_reading(31.8, "°C", "C"), "31.80 °C");
        assert_eq!(format_reading(30.0, "°C", "F"), "86.00 °F");
        assert_eq!(format_reading(1852.4, "RPM", "C"), "1852 RPM");
        assert_eq!(format_reading(4050.0, "MHz", "C"), "4050 MHz");
        assert_eq!(format_reading(1.155, "V", "C"), "1.16 V");
    }

    #[test]
    fn ping_rows_are_added() {
        let mut snapshot = Snapshot::default();
        snapshot.add_ping(&ping::PingStats {
            host: "8.8.8.8".into(),
            current: Some(13.0),
            ..Default::default()
        });
        assert_eq!(snapshot.groups["latency"].len(), 5);
        assert_eq!(
            snapshot.sensor("ping_current").unwrap().name,
            "Current (8.8.8.8)"
        );
    }

    #[test]
    fn embedded_window_icon_decodes() {
        assert!(window_icon().is_some());
    }

    #[test]
    fn web_page_is_embedded() {
        assert!(web_page_html().contains("/api/monitor"));
    }
}

