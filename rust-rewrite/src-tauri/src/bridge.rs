use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE, SYSTEMTIME},
    Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        ProcessStatus::{
            GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
        },
        SystemInformation::GetLocalTime,
        Threading::{
            GetCurrentProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
            PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
        },
    },
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct BridgeState {
    behavior_path: PathBuf,
    log_path: PathBuf,
    log_using_fallback: bool,
    log_fallback_reason: String,
    behavior: Mutex<Value>,
    gpu_disabled_at_startup: bool,
    started_at: Instant,
    cpu_sample: Mutex<CpuSample>,
    last_sensor_error_log: Mutex<Option<Instant>>,
    web_monitor: Mutex<Option<WebServerHandle>>,
    web_payload: Arc<RwLock<Value>>,
    web_session_reset_requested: Arc<AtomicBool>,
    /// Card sizes changed by dragging a card corner in the browser page.
    web_layout_changes: Arc<Mutex<Vec<Value>>>,
}

#[derive(Default)]
struct CpuSample {
    captured_at: Option<Instant>,
    process_time_100ns: u64,
}

struct WebServerHandle {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl BridgeState {
    pub fn new(config_dir: &Path) -> Self {
        let behavior_path = config_dir.join("rust-app-behavior.json");
        let (log_path, log_using_fallback, log_fallback_reason) = select_log_path(config_dir);
        let behavior = load_json(&behavior_path).unwrap_or_else(default_behavior);
        let gpu_disabled_at_startup = behavior
            .get("disableGpuAcceleration")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || gpu_acceleration_disabled_by_environment();
        Self {
            behavior_path,
            log_path,
            log_using_fallback,
            log_fallback_reason,
            behavior: Mutex::new(behavior),
            gpu_disabled_at_startup,
            started_at: Instant::now(),
            cpu_sample: Mutex::new(CpuSample::default()),
            last_sensor_error_log: Mutex::new(None),
            web_monitor: Mutex::new(None),
            web_payload: Arc::new(RwLock::new(json!({}))),
            web_session_reset_requested: Arc::new(AtomicBool::new(false)),
            web_layout_changes: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn invoke(&self, channel: &str, args: Vec<Value>) -> Result<Value, String> {
        match channel {
            "app-behavior:get" => self.behavior_value(),
            "app-behavior:set" => self.save_behavior(args.first().cloned().unwrap_or(Value::Null)),
            "app:get-runtime-stats" => Ok(self.runtime_stats()),
            "app:is-elevated" => Ok(Value::Bool(is_elevated())),
            "monitoring:set-refresh-interval" => {
                let interval = args
                    .first()
                    .and_then(Value::as_u64)
                    .unwrap_or(1_000)
                    .clamp(250, 10_000);
                Ok(json!({ "ok": true, "intervalMs": interval }))
            }
            "logging:renderer-event" | "logging:activity" => {
                self.write_renderer_log(args.first());
                Ok(json!({ "ok": true }))
            }
            "logging:get-status" => Ok(self.log_status()),
            "logging:clear" => self.clear_log(),
            "logging:open-folder" => self.open_log_folder(),
            "performance:get-status" => Ok(json!({
                "ok": true,
                "hardwareAccelerationEnabled": !self.gpu_disabled_at_startup,
                "disabledByEnvironment": gpu_acceleration_disabled_by_environment(),
                "disabledBySetting": self.gpu_disabled_at_startup && !gpu_acceleration_disabled_by_environment(),
                "configuredToDisable": self.behavior_flag("disableGpuAcceleration"),
                "cacheSizeBytes": Value::Null,
                "gpuFeatureStatus": { "webgl": "enabled", "webgpu": "unavailable_software" }
            })),
            "performance:clear-cache" => Ok(json!({
                "ok": false,
                "error": "WebView2 cache clearing is not available in this migration milestone."
            })),
            "app-update:check" => check_for_updates(),
            "app-update:open-url" => {
                open_external(args.first().and_then(Value::as_str).unwrap_or(""))
            }
            "app-update:download" | "app-update:quit-and-install" => Ok(json!({
                "ok": false,
                "error": "In-app updates are disabled in the Rust migration preview."
            })),
            "discord-presence:get-status" => Ok(json!({
                "enabled": false,
                "connected": false,
                "connecting": false,
                "error": "Discord Rich Presence has not been migrated yet."
            })),
            "hardware-access:get-status" => Ok(hardware_access_status()),
            "diagnostics:list" => Ok(json!([])),
            "diagnostics:run" | "diagnostics:cancel" | "diagnostics:create-support-bundle" => {
                Ok(json!({
                    "ok": false,
                    "error": "Diagnostics have not been migrated to the Rust backend yet."
                }))
            }
            "overlay:get-displays" => Ok(json!([])),
            "overlay:set-enabled" | "overlay:set-drag-enabled" | "overlay:update-hotkey" => {
                Ok(json!({
                    "ok": false,
                    "error": "The overlay is not enabled in this migration milestone."
                }))
            }
            "overlay:update" | "app:health-ack" | "app:shutdown-ready" => Ok(json!({ "ok": true })),
            "web-monitor:start" => {
                self.start_web_monitor(args.first().cloned().unwrap_or(Value::Null))
            }
            "web-monitor:stop" => self.stop_web_monitor(),
            "web-monitor:update" => {
                if let Some(payload) = args.first()
                    && let Ok(mut stored) = self.web_payload.write()
                {
                    *stored = payload.clone();
                }
                Ok(json!({ "ok": true }))
            }
            "web-monitor:take-layout-changes" => Ok(json!({
                "ok": true,
                "changes": self
                    .web_layout_changes
                    .lock()
                    .map(|mut changes| std::mem::take(&mut *changes))
                    .unwrap_or_default()
            })),
            "web-monitor:take-session-reset" => Ok(json!({
                "ok": true,
                "requested": self
                    .web_session_reset_requested
                    .swap(false, Ordering::AcqRel)
            })),
            "app:restart-elevated" => Ok(json!({
                "ok": false,
                "error": "Administrator relaunch has not been migrated yet."
            })),
            "ping:host" => ping_host(args.first().and_then(Value::as_str).unwrap_or("")),
            _ => Ok(json!({
                "ok": false,
                "error": format!("Rust bridge channel is not implemented: {channel}")
            })),
        }
    }

    pub fn close_to_tray(&self) -> bool {
        self.behavior_flag("closeToTray")
    }

    pub fn start_minimized(&self) -> bool {
        self.behavior_flag("startMinimized")
    }

    pub fn startup_delay(&self) -> Duration {
        Duration::from_secs(
            self.behavior
                .lock()
                .ok()
                .and_then(|value| value.get("startupDelaySeconds").and_then(Value::as_u64))
                .unwrap_or(0)
                .min(120),
        )
    }

    pub fn minimize_to_tray(&self) -> bool {
        self.behavior_flag("minimizeToTray")
    }

    pub fn launch_as_administrator(&self) -> bool {
        self.behavior_flag("launchAsAdministrator")
    }

    pub fn discord_enabled(&self) -> bool {
        self.behavior_flag("enableDiscordRichPresence")
    }

    pub fn watchdog_log_path(&self) -> Option<PathBuf> {
        self.logging_enabled().then(|| self.log_path.clone())
    }

    pub fn write_system_log(&self, level: &str, source: &str, message: &str) {
        if !self.logging_enabled() {
            return;
        }
        if let Some(parent) = self.log_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let _ = writeln!(
                file,
                "[{}] [{}] [{}] {}",
                current_log_timestamp(),
                level.replace(['\r', '\n'], " "),
                source.replace(['\r', '\n'], " "),
                message.replace(['\r', '\n'], " ")
            );
        }
    }

    pub fn write_sensor_error(&self, message: &str) {
        let should_write = self
            .last_sensor_error_log
            .lock()
            .map(|mut last| {
                let now = Instant::now();
                let allowed =
                    last.is_none_or(|value| now.duration_since(value) >= Duration::from_secs(15));
                if allowed {
                    *last = Some(now);
                }
                allowed
            })
            .unwrap_or(false);
        if should_write {
            self.write_system_log("ERROR", "Sensors", message);
        }
    }

    pub fn enable_administrator_launch(&self) -> Result<Value, String> {
        let mut next = self.behavior_value()?;
        if let Some(object) = next.as_object_mut() {
            object.insert("launchAsAdministrator".to_string(), Value::Bool(true));
        }
        self.save_behavior(next)
    }

    fn behavior_flag(&self, key: &str) -> bool {
        self.behavior
            .lock()
            .ok()
            .and_then(|value| value.get(key).and_then(Value::as_bool))
            .unwrap_or(false)
    }

    fn behavior_value(&self) -> Result<Value, String> {
        self.behavior
            .lock()
            .map(|value| value.clone())
            .map_err(|_| "application behavior lock was poisoned".to_string())
    }

    fn save_behavior(&self, incoming: Value) -> Result<Value, String> {
        let mut guard = self
            .behavior
            .lock()
            .map_err(|_| "application behavior lock was poisoned".to_string())?;
        let mut merged = default_behavior();
        if let (Some(target), Some(source)) = (merged.as_object_mut(), incoming.as_object()) {
            for (key, value) in source {
                target.insert(key.clone(), value.clone());
            }
        }
        save_json(&self.behavior_path, &merged).map_err(|error| error.to_string())?;
        let previous = guard.clone();
        *guard = merged.clone();
        drop(guard);
        if merged
            .get("enableFileLogging")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            let changes = merged
                .as_object()
                .into_iter()
                .flat_map(|values| values.iter())
                .filter(|(key, value)| previous.get(key.as_str()) != Some(*value))
                .map(|(key, value)| format!("{key}={value}"))
                .collect::<Vec<_>>();
            if !changes.is_empty() {
                self.write_system_log(
                    "INFO",
                    "Settings",
                    &format!("Application behavior changed: {}.", changes.join(", ")),
                );
            }
        }
        Ok(merged)
    }

    fn runtime_stats(&self) -> Value {
        let process_tree = process_tree_memory();
        json!({
            "cpuPercent": self.cpu_percent(),
            "taskManagerMemoryBytes": process_tree.private_working_set,
            "privateBytes": process_tree.private_bytes,
            "workingSetBytes": process_tree.working_set,
            "peakWorkingSetBytes": process_tree.working_set,
            "processCount": process_tree.process_count,
            "rendererProcessCount": process_tree.webview_count,
            "utilityProcessCount": process_tree.sensor_host_count,
            "gpuProcessCount": process_tree.webview_count,
            "windowCount": 1,
            "visibleWindowCount": 1,
            "uptimeSeconds": self.started_at.elapsed().as_secs_f64()
        })
    }

    fn cpu_percent(&self) -> f64 {
        let now = Instant::now();
        let process_time = process_time_100ns();
        let Ok(mut sample) = self.cpu_sample.lock() else {
            return 0.0;
        };
        let value = match sample.captured_at {
            Some(previous_at) => {
                let wall_100ns = now.duration_since(previous_at).as_nanos() as f64 / 100.0;
                let processors =
                    std::thread::available_parallelism().map_or(1.0, |count| count.get() as f64);
                if wall_100ns > 0.0 {
                    ((process_time.saturating_sub(sample.process_time_100ns) as f64 * 100.0)
                        / (wall_100ns * processors))
                        .clamp(0.0, 100.0)
                } else {
                    0.0
                }
            }
            None => 0.0,
        };
        sample.captured_at = Some(now);
        sample.process_time_100ns = process_time;
        value
    }

    fn logging_enabled(&self) -> bool {
        self.behavior
            .lock()
            .ok()
            .and_then(|value| value.get("enableFileLogging").and_then(Value::as_bool))
            .unwrap_or(false)
    }

    fn log_status(&self) -> Value {
        json!({
            "enabled": self.logging_enabled(),
            "directory": self.log_path.parent().map(|path| path.display().to_string()).unwrap_or_default(),
            "filePath": self.log_path.display().to_string(),
            "usingFallback": self.log_using_fallback,
            "fallbackReason": self.log_fallback_reason
        })
    }

    fn write_renderer_log(&self, payload: Option<&Value>) {
        let source = payload
            .and_then(|value| value.get("source"))
            .and_then(Value::as_str)
            .unwrap_or("Renderer");
        let level = payload
            .and_then(|value| value.get("level"))
            .and_then(Value::as_str)
            .unwrap_or("INFO");
        let message = payload
            .and_then(|value| value.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("Renderer event");
        self.write_system_log(level, source, message);
    }

    fn clear_log(&self) -> Result<Value, String> {
        if let Some(parent) = self.log_path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&self.log_path, []).map_err(|error| error.to_string())?;
        Ok(json!({ "ok": true, "filePath": self.log_path.display().to_string() }))
    }

    fn open_log_folder(&self) -> Result<Value, String> {
        let directory = self
            .log_path
            .parent()
            .ok_or_else(|| "log directory is unavailable".to_string())?;
        fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        let mut command = Command::new("explorer.exe");
        command
            .arg(directory)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        command.spawn().map_err(|error| error.to_string())?;
        Ok(json!({ "ok": true, "directory": directory.display().to_string() }))
    }

    fn start_web_monitor(&self, input: Value) -> Result<Value, String> {
        let _ = self.stop_web_monitor();
        let settings = input.get("settings").cloned().unwrap_or(Value::Null);
        let html = input
            .get("html")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if html.is_empty() {
            return Ok(json!({ "ok": false, "error": "The Web Monitor page was empty." }));
        }

        // Any address the user types is allowed (at their own risk): localhost,
        // all interfaces (0.0.0.0 / ::), a specific adapter IP or a host name.
        let requested_host = settings
            .get("host")
            .and_then(Value::as_str)
            .map(str::trim)
            .map(|host| host.trim_start_matches('[').trim_end_matches(']'))
            .filter(|host| !host.is_empty())
            .unwrap_or("127.0.0.1");
        let host = if requested_host.eq_ignore_ascii_case("localhost") {
            "127.0.0.1"
        } else {
            requested_host
        };
        let port = settings
            .get("port")
            .and_then(Value::as_u64)
            .unwrap_or(17_381)
            .clamp(1_024, 65_535) as u16;
        let require_auth = settings
            .get("requireAuth")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let auth_token = settings
            .get("authToken")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let read_only = settings
            .get("readOnlyApiMode")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if require_auth && auth_token.is_empty() {
            return Ok(
                json!({ "ok": false, "error": "Web Monitor authentication requires a token." }),
            );
        }

        let address = if host.contains(':') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        };
        let server = match Server::http(&address) {
            Ok(server) => server,
            Err(error) => {
                self.write_system_log(
                    "ERROR",
                    "Web Monitor",
                    &format!("Web Monitor could not start on {address}: {error}"),
                );
                return Ok(
                    json!({ "ok": false, "error": format!("Could not listen on {address}: {error}") }),
                );
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);
        let payload = Arc::clone(&self.web_payload);
        let session_reset_requested = Arc::clone(&self.web_session_reset_requested);
        let layout_changes = Arc::clone(&self.web_layout_changes);
        let thread = thread::Builder::new()
            .name("sir-rust-web-monitor".into())
            .spawn(move || {
                while !stop_for_thread.load(Ordering::Relaxed) {
                    match server.recv_timeout(Duration::from_millis(200)) {
                        Ok(Some(request)) => handle_web_request(
                            request,
                            &html,
                            &payload,
                            &session_reset_requested,
                            &layout_changes,
                            require_auth,
                            &auth_token,
                            read_only,
                        ),
                        Ok(None) => {}
                        Err(_) => break,
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        *self
            .web_monitor
            .lock()
            .map_err(|_| "Web Monitor state lock was poisoned".to_string())? =
            Some(WebServerHandle { stop, thread });

        self.write_system_log(
            "INFO",
            "Web Monitor",
            &format!("Web Monitor started on {address}."),
        );

        let display_host = match host {
            "0.0.0.0" => "127.0.0.1".to_string(),
            "::" => "[::1]".to_string(),
            other if other.contains(':') => format!("[{other}]"),
            other => other.to_string(),
        };
        Ok(json!({
            "ok": true,
            "host": host,
            "port": port,
            "urls": [format!("http://{display_host}:{port}/")]
        }))
    }

    fn stop_web_monitor(&self) -> Result<Value, String> {
        let handle = self
            .web_monitor
            .lock()
            .map_err(|_| "Web Monitor state lock was poisoned".to_string())?
            .take();
        if let Some(handle) = handle {
            handle.stop.store(true, Ordering::Relaxed);
            let _ = handle.thread.join();
            self.write_system_log("INFO", "Web Monitor", "Web Monitor stopped.");
        }
        Ok(json!({ "ok": true }))
    }
}

impl Drop for BridgeState {
    fn drop(&mut self) {
        let _ = self.stop_web_monitor();
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_web_request(
    mut request: Request,
    html: &str,
    payload: &Arc<RwLock<Value>>,
    session_reset_requested: &Arc<AtomicBool>,
    layout_changes: &Arc<Mutex<Vec<Value>>>,
    require_auth: bool,
    auth_token: &str,
    read_only: bool,
) {
    let raw_url = request.url().to_string();
    let path = raw_url.split('?').next().unwrap_or("/");
    if require_auth && !web_request_authorized(&request, &raw_url, auth_token) {
        respond(
            request,
            StatusCode(401),
            if path.starts_with("/api/") {
                "application/json; charset=utf-8"
            } else {
                "text/plain; charset=utf-8"
            },
            if path.starts_with("/api/") {
                "{\"error\":\"Unauthorized\"}".to_string()
            } else {
                "Unauthorized".to_string()
            },
        );
        return;
    }

    match (request.method(), path) {
        (&Method::Get, "/api/monitor") => {
            let body = payload
                .read()
                .ok()
                .and_then(|value| serde_json::to_string(&*value).ok())
                .unwrap_or_else(|| "{}".to_string());
            respond(
                request,
                StatusCode(200),
                "application/json; charset=utf-8",
                body,
            );
        }
        (&Method::Get, "/") | (&Method::Get, "/index.html") if !read_only => {
            respond(
                request,
                StatusCode(200),
                "text/html; charset=utf-8",
                html.to_string(),
            );
        }
        (&Method::Post, "/api/session/reset") if !read_only => {
            session_reset_requested.store(true, Ordering::Release);
            respond(
                request,
                StatusCode(200),
                "application/json; charset=utf-8",
                "{\"ok\":true}".to_string(),
            );
        }
        (&Method::Post, "/api/layout") if !read_only => {
            let mut body = String::new();
            let read = std::io::Read::read_to_string(
                &mut std::io::Read::take(request.as_reader(), 4_096),
                &mut body,
            );
            let change = read
                .ok()
                .and_then(|_| serde_json::from_str::<Value>(&body).ok())
                .and_then(|value| {
                    let group = value.get("group")?.as_str()?.trim().to_string();
                    let width = value.get("width")?.as_f64()?;
                    let height = value.get("height")?.as_f64()?;
                    (!group.is_empty()
                        && group.len() <= 32
                        && width.is_finite()
                        && height.is_finite())
                    .then(|| json!({ "group": group, "width": width, "height": height }))
                });
            match change {
                Some(change) => {
                    if let Ok(mut changes) = layout_changes.lock() {
                        changes.push(change);
                        let excess = changes.len().saturating_sub(64);
                        changes.drain(..excess);
                    }
                    respond(
                        request,
                        StatusCode(200),
                        "application/json; charset=utf-8",
                        "{\"ok\":true}".to_string(),
                    );
                }
                None => respond(
                    request,
                    StatusCode(400),
                    "application/json; charset=utf-8",
                    "{\"error\":\"Invalid layout change\"}".to_string(),
                ),
            }
        }
        (_, "/api/layout") => respond(
            request,
            StatusCode(403),
            "application/json; charset=utf-8",
            "{\"error\":\"Layout changes are disabled in read-only mode.\"}".to_string(),
        ),
        (_, "/api/session/reset") => respond(
            request,
            StatusCode(403),
            "application/json; charset=utf-8",
            "{\"error\":\"Session reset is disabled in read-only mode.\"}".to_string(),
        ),
        (&Method::Get, "/") | (&Method::Get, "/index.html") => {
            respond(
                request,
                StatusCode(403),
                "text/plain; charset=utf-8",
                "Read-only API mode is enabled. Use /api/monitor instead.".to_string(),
            );
        }
        _ => respond(
            request,
            StatusCode(404),
            "text/plain; charset=utf-8",
            "Not found".to_string(),
        ),
    }
}

fn web_request_authorized(request: &Request, raw_url: &str, auth_token: &str) -> bool {
    let query_token = raw_url
        .split_once('?')
        .map(|(_, query)| query)
        .and_then(|query| {
            query.split('&').find_map(|part| {
                let (key, value) = part.split_once('=')?;
                (key.eq_ignore_ascii_case("token")).then_some(value)
            })
        });
    let header_token = request.headers().iter().find_map(|header| {
        header
            .field
            .equiv("X-SiR-Token")
            .then_some(header.value.as_str())
    });
    let bearer_token = request.headers().iter().find_map(|header| {
        if !header.field.equiv("Authorization") {
            return None;
        }
        header.value.as_str().strip_prefix("Bearer ")
    });
    query_token
        .or(header_token)
        .or(bearer_token)
        .is_some_and(|supplied| supplied == auth_token)
}

fn respond(request: Request, status: StatusCode, content_type: &str, body: String) {
    let mut response = Response::from_string(body).with_status_code(status);
    if let Ok(header) = Header::from_bytes("Content-Type", content_type) {
        response.add_header(header);
    }
    if let Ok(header) = Header::from_bytes("Cache-Control", "no-store, no-cache, must-revalidate") {
        response.add_header(header);
    }
    let _ = request.respond(response);
}

fn default_behavior() -> Value {
    json!({
        "launchAtStartup": false,
        "launchAsAdministrator": false,
        "startMinimized": false,
        "minimizeToTray": false,
        "closeToTray": false,
        "autoCheckForUpdates": true,
        "startupDelaySeconds": 0,
        "disableGpuAcceleration": false,
        "enableFileLogging": false,
        "enableAdvancedLogging": false,
        "enableDiscordRichPresence": true
    })
}

fn select_log_path(config_dir: &Path) -> (PathBuf, bool, String) {
    let fallback = config_dir.join("Logs").join("logs.txt");
    let preferred = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
        .map(|directory| directory.join("Logs").join("logs.txt"));
    let Some(preferred) = preferred else {
        return (
            fallback,
            true,
            "The executable directory could not be resolved.".to_string(),
        );
    };
    let writable = preferred
        .parent()
        .and_then(|directory| fs::create_dir_all(directory).ok().map(|_| directory))
        .and_then(|directory| {
            let probe = directory.join(format!(".sir-write-test-{}.tmp", std::process::id()));
            fs::write(&probe, []).ok().map(|_| probe)
        })
        .is_some_and(|probe| fs::remove_file(probe).is_ok());
    if writable {
        (preferred, false, String::new())
    } else {
        (
            fallback,
            true,
            "The executable directory is not writable; using application data instead.".to_string(),
        )
    }
}

pub fn configure_early_gpu_preference() {
    if !early_gpu_acceleration_disabled() {
        return;
    }
    let mut arguments = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    if !arguments
        .split_whitespace()
        .any(|value| value == "--disable-gpu")
    {
        if !arguments.trim().is_empty() {
            arguments.push(' ');
        }
        arguments.push_str("--disable-gpu");
        // SAFETY: this runs before Tauri creates WebView2 or any worker threads.
        unsafe { std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", arguments) };
    }
}

fn early_gpu_acceleration_disabled() -> bool {
    if gpu_acceleration_disabled_by_environment() {
        return true;
    }
    let Some(app_data) = std::env::var_os("APPDATA") else {
        return false;
    };
    let path = PathBuf::from(app_data)
        .join("com.sir.systemmonitor.rustpreview")
        .join("rust-app-behavior.json");
    load_json(&path)
        .and_then(|value| value.get("disableGpuAcceleration").and_then(Value::as_bool))
        .unwrap_or(false)
}

fn gpu_acceleration_disabled_by_environment() -> bool {
    std::env::var("SIR_DISABLE_GPU_ACCELERATION").as_deref() == Ok("1")
        || std::env::var("SIR_ENABLE_GPU_ACCELERATION").as_deref() == Ok("0")
}

#[cfg(windows)]
pub(crate) fn current_log_timestamp() -> String {
    unsafe {
        let mut time: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut time);
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}",
            time.wYear,
            time.wMonth,
            time.wDay,
            time.wHour,
            time.wMinute,
            time.wSecond,
            time.wMilliseconds
        )
    }
}

#[cfg(not(windows))]
pub(crate) fn current_log_timestamp() -> String {
    format!("+{}s", Instant::now().elapsed().as_secs())
}

fn load_json(path: &Path) -> Option<Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str(&contents).ok())
}

fn save_json(path: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(value)?)?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(temporary, path)
}

pub fn open_external(url: &str) -> Result<Value, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Ok(json!({ "ok": false, "error": "Only HTTP and HTTPS links are allowed." }));
    }
    let mut command = Command::new("rundll32.exe");
    command
        .args(["url.dll,FileProtocolHandler", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command.spawn().map_err(|error| error.to_string())?;
    Ok(json!({ "ok": true }))
}

pub fn check_for_updates() -> Result<Value, String> {
    let fallback_url = "https://github.com/KaMiKaZeE1221/SiR-System-Monitor/releases/latest";
    let response =
        ureq::get("https://api.github.com/repos/KaMiKaZeE1221/SiR-System-Monitor/releases/latest")
            .header("User-Agent", crate::branding::USER_AGENT)
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|error| format!("Update check failed: {error}"))?;
    let mut response = response;
    let release: Value = response
        .body_mut()
        .read_json()
        .map_err(|error| format!("Update response was invalid: {error}"))?;
    let latest = release
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim_start_matches(['v', 'V'])
        .to_string();
    let current = env!("CARGO_PKG_VERSION");
    let update_available = compare_versions(current, &latest).is_lt();
    Ok(json!({
        "ok": true,
        "configured": true,
        "source": "github",
        "usingAutoUpdater": false,
        "manualDownloadOnly": true,
        "currentVersion": current,
        "latestVersion": latest,
        "updateAvailable": update_available,
        "releaseUrl": release.get("html_url").and_then(Value::as_str).unwrap_or(fallback_url),
        "releaseTitle": release.get("name").and_then(Value::as_str).unwrap_or(""),
        "releaseNotes": release.get("body").and_then(Value::as_str).unwrap_or(""),
        "message": if update_available { "A newer repository release is available." } else { "No Updates Found" }
    }))
}

fn compare_versions(left: &str, right: &str) -> std::cmp::Ordering {
    let parse = |version: &str| {
        version
            .trim_start_matches(['v', 'V'])
            .split(['.', '-', '+'])
            .take(4)
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    let mut left = parse(left);
    let mut right = parse(right);
    let length = left.len().max(right.len()).max(3);
    left.resize(length, 0);
    right.resize(length, 0);
    left.cmp(&right)
}

#[cfg(windows)]
pub fn restart_elevated(arguments: &[String]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;

    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let verb = std::ffi::OsStr::new("runas")
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let file = executable
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let parameter_text = arguments
        .iter()
        .map(|argument| format!("\"{}\"", argument.replace('"', "\\\"")))
        .collect::<Vec<_>>()
        .join(" ");
    let parameters = std::ffi::OsStr::new(&parameter_text)
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        Err(format!(
            "Windows administrator relaunch failed with ShellExecute code {result}."
        ))
    } else {
        Ok(())
    }
}

pub fn install_hardware_access_driver(resource_dir: Option<&Path>) -> Result<(), String> {
    let mut candidates = Vec::new();
    if let Some(resources) = resource_dir {
        candidates.push(resources.join("resources/sensor-host/PawnIO_setup.exe"));
        candidates.push(resources.join("sensor-host/PawnIO_setup.exe"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sensor-host/bin/PawnIO_setup.exe"),
    );
    let installer = candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| "The bundled PawnIO installer is missing.".to_string())?;
    // PawnIO's setup refuses to install over an existing copy, so an older one is removed first.
    if let Some(installed) = ["64", "32"].iter().find_map(|view| query_pawn_io_version(view))
        && compare_versions(&installed, BUNDLED_PAWNIO_VERSION).is_lt()
    {
        uninstall_pawn_io()?;
    }
    let mut command = Command::new(installer);
    command
        .arg("-install")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let status = command.status().map_err(|error| error.to_string())?;
    // PawnIO.Setup 2.2.0+ returns DOS error codes in CLI mode, including
    // ERROR_SUCCESS_REBOOT_REQUIRED (3010) and ERROR_SUCCESS_RESTART_REQUIRED (1641).
    match status.code() {
        Some(0) | Some(3010) | Some(1641) => Ok(()),
        _ => Err(format!("PawnIO installer exited with status {status}.")),
    }
}

/// The PawnIO release bundled beside the sensor host.
pub const BUNDLED_PAWNIO_VERSION: &str = "2.2.0";

pub fn hardware_access_status() -> Value {
    let version = ["64", "32"]
        .iter()
        .find_map(|view| query_pawn_io_version(view));
    let compatible = version
        .as_deref()
        .is_some_and(|value| compare_versions(value, "2.0.0").is_ge());
    let update_available = version
        .as_deref()
        .is_some_and(|value| compare_versions(value, BUNDLED_PAWNIO_VERSION).is_lt());
    json!({
        "installed": version.is_some(),
        "compatible": compatible,
        "updateAvailable": update_available,
        "bundledVersion": BUNDLED_PAWNIO_VERSION,
        "version": version.unwrap_or_default(),
        "installerAvailable": hardware_access_installer_available(),
        "error": Value::Null
    })
}

fn query_pawn_io_version(registry_view: &str) -> Option<String> {
    query_pawn_io_value(registry_view, "DisplayVersion")
        .and_then(|value| value.split_whitespace().next().map(str::to_owned))
}

/// Runs the installed PawnIO's own uninstaller silently and waits for it.
fn uninstall_pawn_io() -> Result<(), String> {
    let command_line = ["64", "32"]
        .iter()
        .find_map(|view| query_pawn_io_value(view, "UninstallString"))
        .ok_or_else(|| "The installed PawnIO has no uninstaller registered.".to_string())?;
    let command_line = command_line.trim();
    let program = if let Some(rest) = command_line.strip_prefix('"') {
        rest.split('"').next().unwrap_or_default().to_owned()
    } else {
        command_line.split(" -").next().unwrap_or_default().trim().to_owned()
    };
    if program.is_empty() {
        return Err("The installed PawnIO uninstaller path could not be read.".into());
    }
    let mut command = Command::new(&program);
    command
        .args(["-uninstall", "-silent"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let status = command
        .status()
        .map_err(|error| format!("Couldn't remove the older PawnIO: {error}"))?;
    match status.code() {
        Some(0) | Some(3010) | Some(1641) => Ok(()),
        _ => Err(format!("Removing the older PawnIO failed with status {status}.")),
    }
}

/// Reads a string value from PawnIO's uninstall registry key (everything after the type, spaces kept).
fn query_pawn_io_value(registry_view: &str, name: &str) -> Option<String> {
    let mut command = Command::new("reg.exe");
    command.args([
        "query",
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO",
        "/v",
        name,
        &format!("/reg:{registry_view}"),
    ]);
    command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.lines().find_map(|line| {
        let marker = line.find("REG_")?;
        let after_type = &line[marker..];
        let value = after_type[after_type.find(char::is_whitespace)?..].trim();
        (!value.is_empty()).then(|| value.to_string())
    })
}

fn hardware_access_installer_available() -> bool {
    let mut candidates = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sensor-host/bin/PawnIO_setup.exe"),
    ];
    if let Ok(executable) = std::env::current_exe()
        && let Some(directory) = executable.parent()
    {
        candidates.push(directory.join("resources/sensor-host/PawnIO_setup.exe"));
        candidates.push(directory.join("sensor-host/PawnIO_setup.exe"));
    }
    candidates.into_iter().any(|candidate| candidate.is_file())
}

pub fn apply_startup_setting(settings: &Value) -> Result<(), String> {
    let enabled = settings
        .get("launchAtStartup")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let value_name = crate::branding::STARTUP_VALUE_NAME;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut command = Command::new("reg.exe");
    if enabled {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let value = format!("\"{}\" --sir-startup", executable.display());
        command.args([
            "ADD", key, "/v", value_name, "/t", "REG_SZ", "/d", &value, "/f",
        ]);
    } else {
        command.args(["DELETE", key, "/v", value_name, "/f"]);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let status = command.status().map_err(|error| error.to_string())?;
    if status.success() || !enabled {
        Ok(())
    } else {
        Err(format!(
            "Windows startup registration exited with status {status}."
        ))
    }
}

#[cfg(not(windows))]
pub fn restart_elevated(_arguments: &[String]) -> Result<(), String> {
    Err("Administrator relaunch is available only on Windows.".to_string())
}

fn ping_host(host: &str) -> Result<Value, String> {
    let host = host.trim();
    if host.is_empty() || host.len() > 255 || host.chars().any(char::is_whitespace) {
        return Ok(
            json!({ "ok": false, "error": "Invalid ping host.", "stdout": "", "stderr": "" }),
        );
    }
    let mut command = Command::new("ping.exe");
    command.args(["-n", "1", "-w", "1000", host]);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let output = command.output().map_err(|error| error.to_string())?;
    Ok(json!({
        "ok": output.status.success(),
        "stdout": String::from_utf8_lossy(&output.stdout),
        "stderr": String::from_utf8_lossy(&output.stderr)
    }))
}

#[cfg(windows)]
#[derive(Default)]
struct ProcessTreeMemory {
    working_set: u64,
    private_working_set: u64,
    private_bytes: u64,
    process_count: usize,
    webview_count: usize,
    sensor_host_count: usize,
}

#[cfg(windows)]
fn process_tree_memory() -> ProcessTreeMemory {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            let (working_set, private_working_set, private_bytes) = current_process_memory();
            return ProcessTreeMemory {
                working_set,
                private_working_set,
                private_bytes,
                process_count: 1,
                ..ProcessTreeMemory::default()
            };
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut processes = Vec::new();
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let name_length = entry
                    .szExeFile
                    .iter()
                    .position(|value| *value == 0)
                    .unwrap_or(entry.szExeFile.len());
                processes.push((
                    entry.th32ProcessID,
                    entry.th32ParentProcessID,
                    String::from_utf16_lossy(&entry.szExeFile[..name_length]),
                ));
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
        let root = std::process::id();
        let mut included = vec![root];
        loop {
            let before = included.len();
            for (pid, parent, _) in &processes {
                if included.contains(parent) && !included.contains(pid) {
                    included.push(*pid);
                }
            }
            if included.len() == before {
                break;
            }
        }
        let mut result = ProcessTreeMemory::default();
        for pid in included {
            let name = processes
                .iter()
                .find(|(candidate, _, _)| *candidate == pid)
                .map(|(_, _, name)| name.to_ascii_lowercase())
                .unwrap_or_default();
            let handle = if pid == root {
                GetCurrentProcess()
            } else {
                OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid)
            };
            if handle.is_null() {
                continue;
            }
            let (working_set, private_working_set, private_bytes) = process_memory_for(handle);
            if pid != root {
                CloseHandle(handle);
            }
            result.working_set = result.working_set.saturating_add(working_set);
            result.private_working_set = result
                .private_working_set
                .saturating_add(private_working_set);
            result.private_bytes = result.private_bytes.saturating_add(private_bytes);
            result.process_count += 1;
            if name.contains("msedgewebview2") {
                result.webview_count += 1;
            }
            if name.contains("sir.sensorhost") {
                result.sensor_host_count += 1;
            }
        }
        result
    }
}

#[cfg(windows)]
fn current_process_memory() -> (u64, u64, u64) {
    unsafe { process_memory_for(GetCurrentProcess()) }
}

#[cfg(windows)]
unsafe fn process_memory_for(handle: windows_sys::Win32::Foundation::HANDLE) -> (u64, u64, u64) {
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let ok = GetProcessMemoryInfo(
            handle,
            &mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2 as *mut PROCESS_MEMORY_COUNTERS,
            counters.cb,
        );
        if ok == 0 {
            (0, 0, 0)
        } else {
            (
                counters.WorkingSetSize as u64,
                counters.PrivateWorkingSetSize as u64,
                counters.PrivateUsage as u64,
            )
        }
    }
}

#[cfg(not(windows))]
#[derive(Default)]
struct ProcessTreeMemory {
    working_set: u64,
    private_working_set: u64,
    private_bytes: u64,
    process_count: usize,
    webview_count: usize,
    sensor_host_count: usize,
}

#[cfg(not(windows))]
fn process_tree_memory() -> ProcessTreeMemory {
    ProcessTreeMemory::default()
}

#[cfg(windows)]
fn process_time_100ns() -> u64 {
    unsafe {
        let mut creation = std::mem::zeroed();
        let mut exit = std::mem::zeroed();
        let mut kernel = std::mem::zeroed();
        let mut user = std::mem::zeroed();
        if GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        ) == 0
        {
            return 0;
        }
        let file_time = |value: windows_sys::Win32::Foundation::FILETIME| {
            ((value.dwHighDateTime as u64) << 32) | value.dwLowDateTime as u64
        };
        file_time(kernel) + file_time(user)
    }
}

#[cfg(not(windows))]
fn process_time_100ns() -> u64 {
    0
}

#[cfg(windows)]
pub fn is_elevated() -> bool {
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
        let mut returned = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut TOKEN_ELEVATION as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        time::{SystemTime, UNIX_EPOCH},
    };

    fn test_state() -> BridgeState {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        BridgeState::new(&std::env::temp_dir().join(format!("sir-rust-bridge-test-{stamp}")))
    }

    fn free_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("free local port");
        listener.local_addr().expect("local address").port()
    }

    fn request(port: u16, path: &str) -> String {
        request_with_method(port, "GET", path)
    }

    fn request_with_method(port: u16, method: &str, path: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect Web Monitor");
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .expect("write request");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("read response");
        response
    }

    #[test]
    fn web_monitor_serves_page_and_live_payload() {
        let state = test_state();
        let port = free_port();
        let started = state
            .start_web_monitor(json!({
                "settings": {
                    "host": "127.0.0.1",
                    "port": port,
                    "requireAuth": false,
                    "readOnlyApiMode": false
                },
                "html": "<!doctype html><title>SiR Web Test</title>"
            }))
            .expect("start Web Monitor");
        assert_eq!(started.get("ok").and_then(Value::as_bool), Some(true));

        *state.web_payload.write().expect("payload lock") = json!({ "sensorCount": 42 });
        let page = request(port, "/");
        assert!(page.starts_with("HTTP/1.1 200"));
        assert!(page.contains("SiR Web Test"));
        let api = request(port, "/api/monitor");
        assert!(api.starts_with("HTTP/1.1 200"));
        assert!(api.contains("\"sensorCount\":42"));
        let reset = request_with_method(port, "POST", "/api/session/reset");
        assert!(reset.starts_with("HTTP/1.1 200"));
        let reset_request = state
            .invoke("web-monitor:take-session-reset", Vec::new())
            .expect("take session reset");
        assert_eq!(
            reset_request.get("requested").and_then(Value::as_bool),
            Some(true)
        );
        let reset_consumed = state
            .invoke("web-monitor:take-session-reset", Vec::new())
            .expect("take consumed session reset");
        assert_eq!(
            reset_consumed.get("requested").and_then(Value::as_bool),
            Some(false)
        );
        state.stop_web_monitor().expect("stop Web Monitor");
    }

    #[test]
    fn web_monitor_requires_configured_token() {
        let state = test_state();
        let port = free_port();
        state
            .start_web_monitor(json!({
                "settings": {
                    "host": "127.0.0.1",
                    "port": port,
                    "requireAuth": true,
                    "authToken": "test-token",
                    "readOnlyApiMode": false
                },
                "html": "<!doctype html><title>Protected</title>"
            }))
            .expect("start protected Web Monitor");
        assert!(request(port, "/api/monitor").starts_with("HTTP/1.1 401"));
        assert!(request(port, "/api/monitor?token=test-token").starts_with("HTTP/1.1 200"));
        state
            .stop_web_monitor()
            .expect("stop protected Web Monitor");
    }
}
