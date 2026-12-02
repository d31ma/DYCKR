use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherRequest {
    pub protocol_version: u16,
    pub request_id: String,
    pub operation: String,
    pub deadline_ms: u32,
    pub input: Map<String, Value>,
}

impl LauncherRequest {
    pub const STATUS: &'static str = "status";
    pub const STATUS_DEADLINE_MS: u32 = 2_000;
    pub const POLL_INTERVAL_MS: u32 = 5_000;
    pub const MAX_DEADLINE_MS: u32 = 60_000;

    #[must_use]
    pub fn status(protocol_version: u16, request_id: impl Into<String>) -> Self {
        Self {
            protocol_version,
            request_id: request_id.into(),
            operation: String::from(Self::STATUS),
            deadline_ms: Self::STATUS_DEADLINE_MS,
            input: Map::new(),
        }
    }
}
