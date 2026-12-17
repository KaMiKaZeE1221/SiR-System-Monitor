use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use tauri::{AppHandle, Emitter, Manager};

const CHECK_INTERVAL: Duration = Duration::from_secs(5);
const HEALTH_TIMEOUT: Duration = Duration::from_secs(30);
const RECOVERY_WINDOW: Duration = Duration::from_secs(5 * 60);
const MAX_RECOVERIES: usize = 3;

pub struct RendererHealth {
    last_ack: Arc<Mutex<Instant>>,
    stop: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl RendererHealth {
    pub fn start(app: AppHandle) -> Result<Self, String> {
        let last_ack = Arc::new(Mutex::new(Instant::now()));
        let stop = Arc::new(AtomicBool::new(false));
        let ack_for_thread = Arc::clone(&last_ack);
        let stop_for_thread = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("sir-rust-renderer-health".into())
            .spawn(move || {
                let mut recoveries = VecDeque::new();
                let mut previous_check = Instant::now();
                while !stop_for_thread.load(Ordering::Acquire) {
                    thread::sleep(CHECK_INTERVAL);
                    if stop_for_thread.load(Ordering::Acquire) {
                        break;
                    }
                    let now = Instant::now();
                    if now.duration_since(previous_check) > CHECK_INTERVAL * 3
                        && let Ok(mut last_ack) = ack_for_thread.lock()
                    {
                        *last_ack = now;
                    }
                    previous_check = now;
                    let _ = app.emit_to(
                        "main",
                        "sir-ipc",
                        serde_json::json!({
                            "channel": "app:health-check",
                            "payload": { "timestamp": now.elapsed().as_millis() }
                        }),
                    );
                    let stale = ack_for_thread
                        .lock()
                        .map(|last_ack| now.duration_since(*last_ack) > HEALTH_TIMEOUT)
                        .unwrap_or(false);
                    if !stale {
                        continue;
                    }
                    while recoveries
                        .front()
                        .is_some_and(|recovery| now.duration_since(*recovery) > RECOVERY_WINDOW)
                    {
                        recoveries.pop_front();
                    }
                    if recoveries.len() >= MAX_RECOVERIES {
                        app.request_restart();
                        break;
                    }
                    recoveries.push_back(now);
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.reload();
                    }
                    if let Ok(mut last_ack) = ack_for_thread.lock() {
                        *last_ack = Instant::now();
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            last_ack,
            stop,
            thread: Mutex::new(Some(thread)),
        })
    }

    pub fn acknowledge(&self) {
        if let Ok(mut last_ack) = self.last_ack.lock() {
            *last_ack = Instant::now();
        }
    }

    pub fn stop(&self) {
        if self.stop.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Ok(mut thread) = self.thread.lock()
            && let Some(thread) = thread.take()
        {
            let _ = thread.join();
        }
    }
}

impl Drop for RendererHealth {
    fn drop(&mut self) {
        self.stop();
    }
}
