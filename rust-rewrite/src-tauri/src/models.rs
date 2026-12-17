use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSettings {
    pub enhanced_sensors: bool,
    pub refresh_interval_ms: u64,
    pub visible_groups: Vec<String>,
}

impl Default for PreviewSettings {
    fn default() -> Self {
        Self {
            enhanced_sensors: false,
            refresh_interval_ms: 1_000,
            visible_groups: vec![
                "cpu".into(),
                "gpu".into(),
                "ram".into(),
                "fans".into(),
                "network".into(),
                "drives".into(),
                "fps".into(),
                "psu".into(),
                "other".into(),
            ],
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub app: &'static str,
    pub version: &'static str,
    pub process_id: u32,
    pub backend: &'static str,
    pub hardware_bridge: &'static str,
}

#[derive(Debug, Deserialize)]
pub struct HostResponse {
    pub id: Option<u64>,
    pub ok: Option<bool>,
    pub snapshot: Option<Value>,
    pub error: Option<String>,
    #[serde(rename = "type")]
    pub message_type: Option<String>,
}
