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
        match client.connect().and_then(|_| {
            client.set_activity(
                activity::Activity::new()
                    .details("Monitoring system performance")
                    .state(crate::branding::APP_NAME),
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
