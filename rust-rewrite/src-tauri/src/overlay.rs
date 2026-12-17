use std::sync::Mutex;

use serde_json::{Value, json};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Position, Size, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

pub struct OverlayController {
    drag_offset: Mutex<Option<(i32, i32)>>,
    drag_enabled: Mutex<bool>,
}

impl OverlayController {
    pub fn new() -> Self {
        Self {
            drag_offset: Mutex::new(None),
            drag_enabled: Mutex::new(false),
        }
    }

    pub fn set_enabled(&self, app: &AppHandle, enabled: bool) -> Result<Value, String> {
        if !enabled {
            if let Some(window) = app.get_webview_window("overlay") {
                window.close().map_err(|error| error.to_string())?;
            }
            return Ok(json!({ "ok": true, "enabled": false }));
        }

        let window = match app.get_webview_window("overlay") {
            Some(window) => window,
            None => self.create_window(app)?,
        };
        window
            .set_always_on_top(true)
            .map_err(|error| error.to_string())?;
        window.show().map_err(|error| error.to_string())?;
        Ok(json!({ "ok": true, "enabled": true }))
    }

    pub fn update(&self, app: &AppHandle, payload: Value) -> Result<Value, String> {
        if app.get_webview_window("overlay").is_none() {
            return Ok(json!({ "ok": true, "visible": false }));
        }
        app.emit_to(
            "overlay",
            "sir-ipc",
            json!({ "channel": "overlay:update", "payload": payload }),
        )
        .map_err(|error| error.to_string())?;
        Ok(json!({ "ok": true, "visible": true }))
    }

    pub fn resize(&self, app: &AppHandle, payload: &Value) -> Result<Value, String> {
        let Some(window) = app.get_webview_window("overlay") else {
            return Ok(json!({ "ok": false, "error": "Overlay window is unavailable." }));
        };
        let width = payload
            .get("width")
            .and_then(Value::as_f64)
            .unwrap_or(520.0)
            .clamp(180.0, 3_840.0);
        let height = payload
            .get("height")
            .and_then(Value::as_f64)
            .unwrap_or(140.0)
            .clamp(40.0, 2_160.0);
        window
            .set_size(Size::Logical(LogicalSize::new(width, height)))
            .map_err(|error| error.to_string())?;
        self.position_window(app, &window, payload, width, height)?;
        Ok(json!({ "ok": true, "width": width, "height": height }))
    }

    pub fn begin_drag(&self, app: &AppHandle, payload: &Value) -> Result<Value, String> {
        let Some(window) = app.get_webview_window("overlay") else {
            return Ok(json!({ "ok": false }));
        };
        let pointer_x = payload
            .get("screenX")
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i32;
        let pointer_y = payload
            .get("screenY")
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i32;
        let position = window.outer_position().map_err(|error| error.to_string())?;
        if let Ok(mut offset) = self.drag_offset.lock() {
            *offset = Some((pointer_x - position.x, pointer_y - position.y));
        }
        Ok(json!({ "ok": true }))
    }

    pub fn move_drag(&self, app: &AppHandle, payload: &Value) -> Result<Value, String> {
        let Some(window) = app.get_webview_window("overlay") else {
            return Ok(json!({ "ok": false }));
        };
        let offset = self.drag_offset.lock().ok().and_then(|value| *value);
        let Some((offset_x, offset_y)) = offset else {
            return Ok(json!({ "ok": false }));
        };
        let pointer_x = payload
            .get("screenX")
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i32;
        let pointer_y = payload
            .get("screenY")
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i32;
        let x = pointer_x - offset_x;
        let y = pointer_y - offset_y;
        window
            .set_position(Position::Physical(PhysicalPosition::new(x, y)))
            .map_err(|error| error.to_string())?;
        app.emit_to(
            "main",
            "sir-ipc",
            json!({
                "channel": "overlay:position-changed",
                "payload": { "x": x, "y": y }
            }),
        )
        .map_err(|error| error.to_string())?;
        Ok(json!({ "ok": true, "x": x, "y": y }))
    }

    pub fn end_drag(&self) -> Value {
        if let Ok(mut offset) = self.drag_offset.lock() {
            *offset = None;
        }
        json!({ "ok": true })
    }

    pub fn set_drag_enabled(&self, app: &AppHandle, enabled: bool) -> Result<Value, String> {
        if let Ok(mut state) = self.drag_enabled.lock() {
            *state = enabled;
        }
        if let Some(window) = app.get_webview_window("overlay") {
            window
                .set_ignore_cursor_events(!enabled)
                .map_err(|error| error.to_string())?;
        }
        Ok(json!({ "ok": true, "dragEnabled": enabled }))
    }

    pub fn displays(&self, app: &AppHandle) -> Result<Value, String> {
        let primary = app
            .primary_monitor()
            .map_err(|error| error.to_string())?
            .map(|monitor| monitor.position().to_owned());
        let monitors = app
            .available_monitors()
            .map_err(|error| error.to_string())?;
        Ok(Value::Array(
            monitors
                .iter()
                .enumerate()
                .map(|(index, monitor)| {
                    let position = monitor.position();
                    let size = monitor.size();
                    json!({
                        "id": format!("display-{index}-{}-{}", position.x, position.y),
                        "label": monitor.name().cloned().unwrap_or_else(|| format!("Display {}", index + 1)),
                        "primary": primary.as_ref().is_some_and(|value| value == position),
                        "x": position.x,
                        "y": position.y,
                        "width": size.width,
                        "height": size.height,
                        "scaleFactor": monitor.scale_factor()
                    })
                })
                .collect(),
        ))
    }

    fn create_window(&self, app: &AppHandle) -> Result<WebviewWindow, String> {
        let window =
            WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay-rust.html".into()))
                .title("SiR On-Screen Overlay")
                .inner_size(520.0, 140.0)
                .min_inner_size(180.0, 40.0)
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .shadow(false)
                .build()
                .map_err(|error| error.to_string())?;
        let drag_enabled = self
            .drag_enabled
            .lock()
            .map(|state| *state)
            .unwrap_or(false);
        window
            .set_ignore_cursor_events(!drag_enabled)
            .map_err(|error| error.to_string())?;
        Ok(window)
    }

    fn position_window(
        &self,
        app: &AppHandle,
        window: &WebviewWindow,
        payload: &Value,
        logical_width: f64,
        logical_height: f64,
    ) -> Result<(), String> {
        let settings = payload.get("settings").unwrap_or(&Value::Null);
        let monitor = window
            .current_monitor()
            .map_err(|error| error.to_string())?
            .or(app.primary_monitor().map_err(|error| error.to_string())?)
            .ok_or_else(|| "No display is available for the overlay.".to_string())?;
        let scale = monitor.scale_factor();
        let monitor_position = monitor.position();
        let monitor_size = monitor.size();
        let width = (logical_width * scale).round() as i32;
        let height = (logical_height * scale).round() as i32;
        let margin = (14.0 * scale).round() as i32;
        let position = settings
            .get("position")
            .and_then(Value::as_str)
            .unwrap_or("top-left");
        let custom = settings
            .get("customPositionEnabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let (x, y) = if custom {
            (
                settings
                    .get("customX")
                    .and_then(Value::as_i64)
                    .unwrap_or(monitor_position.x as i64) as i32,
                settings
                    .get("customY")
                    .and_then(Value::as_i64)
                    .unwrap_or(monitor_position.y as i64) as i32,
            )
        } else {
            let left = monitor_position.x + margin;
            let right = monitor_position.x + monitor_size.width as i32 - width - margin;
            let top = monitor_position.y + margin;
            let bottom = monitor_position.y + monitor_size.height as i32 - height - margin;
            match position {
                "top-right" => (right, top),
                "bottom-left" => (left, bottom),
                "bottom-right" => (right, bottom),
                "center" => (
                    monitor_position.x + (monitor_size.width as i32 - width) / 2,
                    monitor_position.y + (monitor_size.height as i32 - height) / 2,
                ),
                _ => (left, top),
            }
        };
        window
            .set_position(Position::Physical(PhysicalPosition::new(x, y)))
            .map_err(|error| error.to_string())
    }
}
