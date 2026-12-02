use crate::LauncherErrorCode;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherError {
    pub protocol_version: u16,
    pub request_id: Option<String>,
    pub code: LauncherErrorCode,
    pub message: String,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Map<String, Value>>,
}

impl LauncherError {
    #[must_use]
    pub fn new(
        protocol_version: u16,
        request_id: Option<String>,
        code: LauncherErrorCode,
        message: impl Into<String>,
    ) -> Self {
        Self {
            protocol_version,
            request_id,
            code,
            message: message.into(),
            retryable: code.is_retryable(),
            details: None,
        }
    }
}
