use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use discord_rich_presence::{DiscordIpc, DiscordIpcClient, activity};
use serde_json::{Value, json};

const DISCORD_CLIENT_ID: &str = "1479994487215227094";

pub struct DiscordPresence {
    client: Mutex<Option<DiscordIpcClient>>,
    enabled: AtomicBool,
    connected: AtomicBool,
    last_error: Mutex<String>,
}

impl DiscordPresence {
    pub fn new() -> Self {
        Self {
            client: Mutex::new(None),
            enabled: AtomicBool::new(false),
            connected: AtomicBool::new(false),
            last_error: Mutex::new(String::new()),
        }
    }

    pub fn set_enabled(&self, enabled: bool) -> Value {
        self.enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            self.disconnect();
            return self.status();
        }
        let mut client = DiscordIpcClient::new(DISCORD_CLIENT_ID);
        // Same presence as the Electron build: details, version line, elapsed time,
        // the app's artwork and a link to the project.
        let version = env!("CARGO_PKG_VERSION");
        let state = format!("Desktop dashboard | v{version}");
        let small_text = format!("Version {version}");
        let started = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs() as i64)
            .unwrap_or(0);
        match client.connect().and_then(|_| {
            client.set_activity(
                activity::Activity::new()
                    .details("Monitoring system performance")
                    .state(&state)
                    .timestamps(activity::Timestamps::new().start(started))
                    .assets(
                        activity::Assets::new()
                            .large_image("sir_sm_circle")
                            .large_text("SiR System Monitor")
                            .small_image("sir_sm_circle")
                            .small_text(&small_text),
                    )
                    .buttons(vec![activity::Button::new(
                        "Project",
                        "https://github.com/KaMiKaZeE1221/SiR-System-Monitor",
                    )]),
            )
        }) {
            Ok(()) => {
                self.connected.store(true, Ordering::Relaxed);
                if let Ok(mut error) = self.last_error.lock() {
                    error.clear();
                }
                if let Ok(mut stored) = self.client.lock() {
                    *stored = Some(client);
                }
            }
            Err(error) => {
                self.connected.store(false, Ordering::Relaxed);
                if let Ok(mut stored_error) = self.last_error.lock() {
                    *stored_error = error.to_string();
                }
            }
        }
        self.status()
    }

    pub fn status(&self) -> Value {
        let error = self
            .last_error
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default();
        json!({
            "enabled": self.enabled.load(Ordering::Relaxed),
            "connected": self.connected.load(Ordering::Relaxed),
            "connecting": false,
            "error": error
        })
    }

    pub fn disconnect(&self) {
        if let Ok(mut stored) = self.client.lock()
            && let Some(mut client) = stored.take()
        {
            let _ = client.clear_activity();
            let _ = client.close();
        }
        self.connected.store(false, Ordering::Relaxed);
    }
}

impl Drop for DiscordPresence {
    fn drop(&mut self) {
        self.disconnect();
    }
}
