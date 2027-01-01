//! Portable Hexu protocol and daemon settings. No transport or platform dependencies.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
pub struct Setting {
    pub name: String,
    pub default: String,
    pub description: String,
    pub path: Option<String>,
}

/// CLI setting definitions in display order. Defaults retain their CLI spelling.
pub static SETTINGS: LazyLock<Vec<Setting>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../shared/settings.json")).expect("invalid bundled settings")
});

/// A session frame. Other WebSocket frame types belong to the transport layer.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Frame {
    Session { message: Message },
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Message {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(flatten)]
    pub fields: Map<String, Value>,
}

impl Message {
    /// Requests carry a top-level ID and replies echo it inside the payload.
    pub fn request_id(&self) -> Option<&str> {
        self.fields
            .get("requestId")
            .or_else(|| self.fields.get("payload")?.get("requestId"))?
            .as_str()
    }
}

/// Desktop's initial foreground workspace subscription.
pub fn workspace_subscription(request_id: &str) -> Frame {
    Frame::Session {
        message: Message {
            kind: "fetch_workspaces_request".into(),
            fields: Map::from_iter([
                ("requestId".into(), Value::from(request_id)),
                ("includeBackground".into(), Value::Bool(false)),
                ("page".into(), serde_json::json!({"limit": 200})),
                ("subscribe".into(), serde_json::json!({})),
            ]),
        },
    }
}

#[cfg(feature = "network")]
pub mod network;

pub mod tp3;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ClientType {
    Cli,
    Mobile,
}

/// Common v1 handshake. Callers add optional authentication and resume fields.
pub fn hello(
    client_id: &str,
    client_type: ClientType,
    platform: &str,
    capabilities: Map<String, Value>,
) -> Value {
    serde_json::json!({
        "type": "hello",
        "clientId": client_id,
        "clientType": client_type,
        "protocolVersion": 1,
        "clientInfo": {"platform": platform},
        "capabilities": capabilities,
    })
}
