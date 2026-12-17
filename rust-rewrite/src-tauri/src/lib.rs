mod bridge;
mod diagnostics;

pub(crate) mod branding {
    pub const STARTUP_VALUE_NAME: &str = "SiR System Monitor Rust Preview";
    pub const USER_AGENT: &str = "SiR-System-Monitor-Rust-Preview";
    pub const APP_NAME: &str = "SiR System Monitor Rust Preview";
    pub const BACKEND: &str = "Rust + Tauri + WebView2";
    pub const SUPPORT_BUNDLE_PREFIX: &str = "SiR-System-Monitor-Rust-Support";
}
mod discord;
mod models;
mod overlay;
mod renderer_health;
mod sensor_host;
mod settings;
mod watchdog;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use models::{PreviewSettings, RuntimeInfo};
use sensor_host::SensorHostManager;
use serde_json::Value;
use tauri::{
    Emitter, Manager, State,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use bridge::BridgeState;
use discord::DiscordPresence;
use overlay::OverlayController;

struct AppState {
    sensor_host: Arc<Mutex<SensorHostManager>>,
    bridge: Arc<BridgeState>,
    overlay: Arc<OverlayController>,
    discord: Arc<DiscordPresence>,
    watchdog: Option<Arc<watchdog::CrashWatchdog>>,
    renderer_health: Arc<renderer_health::RendererHealth>,
    settings_path: PathBuf,
}

#[tauri::command]
async fn get_snapshot(
    state: State<'_, AppState>,
    enhanced: bool,
    fan_control: Option<Value>,
) -> Result<Value, String> {
    let sensor_host = Arc::clone(&state.sensor_host);
    let bridge = Arc::clone(&state.bridge);
    tauri::async_runtime::spawn_blocking(move || {
        let result = sensor_host
            .lock()
            .map_err(|_| "sensor-host state lock was poisoned".to_string())?
            .snapshot(enhanced, fan_control)
            .map_err(|error| error.to_string());
        if let Err(error) = &result {
            bridge.write_sensor_error(&format!("Sensor snapshot failed: {error}"));
        }
        result
    })
    .await
    .map_err(|error| format!("sensor task failed: {error}"))?
}

#[tauri::command]
async fn bridge_invoke(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    channel: String,
    args: Vec<Value>,
) -> Result<Value, String> {
    let first = args.first().cloned().unwrap_or(Value::Null);
    match channel.as_str() {
        "diagnostics:list" => return Ok(diagnostics::list()),
        "discord-presence:get-status" => return Ok(state.discord.status()),
        "app:health-ack" => {
            state.renderer_health.acknowledge();
            return Ok(serde_json::json!({ "ok": true }));
        }
        "performance:clear-cache" => {
            let window = app
                .get_webview_window("main")
                .ok_or_else(|| "The application WebView is unavailable.".to_string())?;
            window
                .clear_all_browsing_data()
                .map_err(|error| error.to_string())?;
            state.bridge.write_system_log(
                "INFO",
                "Performance",
                "WebView browsing caches were cleared.",
            );
            return Ok(serde_json::json!({
                "ok": true,
                "beforeBytes": Value::Null,
                "afterBytes": Value::Null
            }));
        }
        "diagnostics:run" => {
            let id = first.as_str().unwrap_or("").to_string();
            let sensor_host = Arc::clone(&state.sensor_host);
            let bridge = Arc::clone(&state.bridge);
            return tauri::async_runtime::spawn_blocking(move || {
                bridge.write_system_log(
                    "INFO",
                    "Diagnostics",
                    &format!("Started diagnostic: {id}."),
                );
                let mut host = sensor_host
                    .lock()
                    .map_err(|_| "sensor-host state lock was poisoned".to_string())?;
                let result = diagnostics::run(&id, &mut host);
                bridge.write_system_log(
                    if result.is_ok() { "INFO" } else { "ERROR" },
                    "Diagnostics",
                    &format!("Diagnostic finished: {id}; success {}.", result.is_ok()),
                );
                result
            })
            .await
            .map_err(|error| format!("diagnostic task failed: {error}"))?;
        }
        "diagnostics:cancel" => {
            return Ok(serde_json::json!({
                "ok": false,
                "error": "Native diagnostics complete synchronously and do not require cancellation."
            }));
        }
        "diagnostics:create-support-bundle" => {
            let sensor_host = Arc::clone(&state.sensor_host);
            let bridge = Arc::clone(&state.bridge);
            let output_directory = app
                .path()
                .download_dir()
                .or_else(|_| app.path().document_dir())
                .map_err(|error| error.to_string())?;
            return tauri::async_runtime::spawn_blocking(move || {
                bridge.write_system_log("INFO", "Support Bundle", "Creating support bundle.");
                let mut host = sensor_host
                    .lock()
                    .map_err(|_| "sensor-host state lock was poisoned".to_string())?;
                let result =
                    diagnostics::create_support_bundle(&mut host, &first, &output_directory);
                bridge.write_system_log(
                    if result.is_ok() { "INFO" } else { "ERROR" },
                    "Support Bundle",
                    if result.is_ok() {
                        "Support bundle created successfully."
                    } else {
                        "Support bundle creation failed."
                    },
                );
                result
            })
            .await
            .map_err(|error| format!("support bundle task failed: {error}"))?;
        }
        "app:restart-elevated" => {
            let enable_admin = first
                .get("enableLaunchAsAdministrator")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if enable_admin {
                state.bridge.enable_administrator_launch()?;
            }
            let mut arguments = vec!["--sir-elevation-relaunch-attempted".to_string()];
            if first
                .get("installHardwareAccessDriver")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                arguments.push("--sir-install-hardware-access-driver".to_string());
            }
            bridge::restart_elevated(&arguments)?;
            let settings = state.bridge.invoke("app-behavior:get", Vec::new())?;
            let response = serde_json::json!({ "ok": true, "settings": settings });
            let app_to_exit = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(350));
                app_to_exit.exit(0);
            });
            return Ok(response);
        }
        "overlay:set-enabled" => {
            return state
                .overlay
                .set_enabled(&app, first.as_bool().unwrap_or(false));
        }
        "overlay:update" => return state.overlay.update(&app, first),
        "overlay:resize" => return state.overlay.resize(&app, &first),
        "overlay:drag-begin" => return state.overlay.begin_drag(&app, &first),
        "overlay:drag-move" => return state.overlay.move_drag(&app, &first),
        "overlay:drag-end" => return Ok(state.overlay.end_drag()),
        "overlay:get-displays" => return state.overlay.displays(&app),
        "overlay:set-drag-enabled" => {
            return state
                .overlay
                .set_drag_enabled(&app, first.as_bool().unwrap_or(false));
        }
        "overlay:update-hotkey" => {
            let shortcut = first.as_str().unwrap_or("").trim();
            app.global_shortcut()
                .unregister_all()
                .map_err(|error| error.to_string())?;
            if !shortcut.is_empty() {
                app.global_shortcut()
                    .register(shortcut)
                    .map_err(|error| error.to_string())?;
            }
            return Ok(serde_json::json!({ "ok": true, "hotkey": shortcut }));
        }
        _ => {}
    }
    let bridge = Arc::clone(&state.bridge);
    let discord = Arc::clone(&state.discord);
    let app_for_status = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = bridge.invoke(&channel, args)?;
        if channel == "app-behavior:set" {
            bridge::apply_startup_setting(&result)?;
            let enabled = result
                .get("enableDiscordRichPresence")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let status = discord.set_enabled(enabled);
            bridge.write_system_log(
                "INFO",
                "Discord",
                if enabled {
                    "Discord Rich Presence was enabled."
                } else {
                    "Discord Rich Presence was disabled."
                },
            );
            let _ = app_for_status.emit_to(
                "main",
                "sir-ipc",
                serde_json::json!({
                    "channel": "discord-presence:status",
                    "payload": status
                }),
            );
        }
        Ok(result)
    })
    .await
    .map_err(|error| format!("bridge task failed: {error}"))?
}

#[tauri::command]
fn load_settings(state: State<'_, AppState>) -> PreviewSettings {
    settings::load(&state.settings_path)
}

#[tauri::command]
fn save_settings(
    state: State<'_, AppState>,
    settings: PreviewSettings,
) -> Result<PreviewSettings, String> {
    let normalized = PreviewSettings {
        enhanced_sensors: settings.enhanced_sensors,
        refresh_interval_ms: settings.refresh_interval_ms.clamp(250, 10_000),
        visible_groups: settings.visible_groups,
    };
    settings::save(&state.settings_path, &normalized).map_err(|error| error.to_string())?;
    Ok(normalized)
}

#[tauri::command]
fn get_runtime_info() -> RuntimeInfo {
    RuntimeInfo {
        app: "SiR System Monitor Rust Preview",
        version: env!("CARGO_PKG_VERSION"),
        process_id: std::process::id(),
        backend: "Rust + Tauri + WebView2",
        hardware_bridge: "SiR Sensor Host compatibility sidecar",
    }
}

#[tauri::command]
async fn shutdown_sensor_host(state: State<'_, AppState>) -> Result<(), String> {
    let sensor_host = Arc::clone(&state.sensor_host);
    tauri::async_runtime::spawn_blocking(move || {
        sensor_host
            .lock()
            .map_err(|_| "sensor-host state lock was poisoned".to_string())?
            .shutdown();
        Ok::<(), String>(())
    })
    .await
    .map_err(|error| format!("sensor shutdown task failed: {error}"))?
}

pub fn run() {
    bridge::configure_early_gpu_preference();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            |app, _arguments, _working_directory| {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            },
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        let _ = app.emit_to(
                            "main",
                            "sir-ipc",
                            serde_json::json!({
                                "channel": "overlay:hotkey-toggle-request",
                                "payload": Value::Null
                            }),
                        );
                    }
                })
                .build(),
        )
        .setup(|app| {
            let resource_dir = app.path().resource_dir().ok();
            let settings_path = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("rust-preview-settings.json");
            let config_dir = settings_path
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let bridge = Arc::new(BridgeState::new(&config_dir));
            let arguments = std::env::args().collect::<Vec<_>>();
            let elevation_attempted = arguments
                .iter()
                .any(|argument| argument == "--sir-elevation-relaunch-attempted");
            let install_driver = arguments
                .iter()
                .any(|argument| argument == "--sir-install-hardware-access-driver");
            let startup_launch = arguments.iter().any(|argument| argument == "--sir-startup");
            if (bridge.launch_as_administrator() || install_driver)
                && !bridge::is_elevated()
                && !elevation_attempted
            {
                let mut elevated_arguments = vec!["--sir-elevation-relaunch-attempted".to_string()];
                if install_driver {
                    elevated_arguments.push("--sir-install-hardware-access-driver".to_string());
                }
                if startup_launch {
                    elevated_arguments.push("--sir-startup".to_string());
                }
                if bridge::restart_elevated(&elevated_arguments).is_ok() {
                    app.handle().exit(0);
                    return Ok(());
                }
            }
            if install_driver && bridge::is_elevated() {
                let _ = bridge::install_hardware_access_driver(resource_dir.as_deref());
            }
            if startup_launch {
                let delay = bridge.startup_delay();
                if !delay.is_zero() {
                    std::thread::sleep(delay);
                }
            }
            let discord = Arc::new(DiscordPresence::new());
            if bridge.discord_enabled() {
                discord.set_enabled(true);
            }
            let watchdog = watchdog::CrashWatchdog::start(
                resource_dir.as_deref(),
                &config_dir,
                bridge.watchdog_log_path().as_deref(),
            )
            .ok()
            .map(Arc::new);
            let renderer_health = Arc::new(renderer_health::RendererHealth::start(
                app.handle().clone(),
            )?);
            bridge.write_system_log(
                "INFO",
                "Main",
                &format!(
                    "SiR System Monitor Rust Preview {} started (PID {}, administrator {}).",
                    env!("CARGO_PKG_VERSION"),
                    std::process::id(),
                    if bridge::is_elevated() { "yes" } else { "no" }
                ),
            );
            app.manage(AppState {
                sensor_host: Arc::new(Mutex::new(SensorHostManager::new(resource_dir.as_deref()))),
                bridge,
                overlay: Arc::new(OverlayController::new()),
                discord,
                watchdog,
                renderer_health,
                settings_path,
            });
            let show =
                MenuItem::with_id(app, "show", "Open SiR System Monitor", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            let mut tray = TrayIconBuilder::new()
                .tooltip("SiR System Monitor Rust Preview")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.unminimize();
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            if app.state::<AppState>().bridge.start_minimized()
                && let Some(window) = app.get_webview_window("main")
            {
                let _ = window.hide();
            } else if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            bridge_invoke,
            load_settings,
            save_settings,
            get_runtime_info,
            shutdown_sensor_host
        ])
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(event, tauri::WindowEvent::Resized(_))
                && window.is_minimized().unwrap_or(false)
                && window
                    .app_handle()
                    .try_state::<AppState>()
                    .is_some_and(|state| state.bridge.minimize_to_tray())
            {
                let _ = window.hide();
                return;
            }
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                let close_to_tray = window
                    .app_handle()
                    .try_state::<AppState>()
                    .is_some_and(|state| state.bridge.close_to_tray());
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                    return;
                }
                if let Some(overlay) = window.app_handle().get_webview_window("overlay") {
                    let _ = overlay.close();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build the SiR Rust preview");

    app.run(|app_handle, event| {
        if matches!(
            event,
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
        ) && let Some(state) = app_handle.try_state::<AppState>()
        {
            if let Some(watchdog) = &state.watchdog {
                watchdog.stop();
            }
            state.renderer_health.stop();
            state.bridge.write_system_log(
                "INFO",
                "Main",
                "SiR System Monitor completed a normal shutdown.",
            );
            if let Ok(mut sensor_host) = state.sensor_host.lock() {
                sensor_host.shutdown();
            }
        }
    });
}
