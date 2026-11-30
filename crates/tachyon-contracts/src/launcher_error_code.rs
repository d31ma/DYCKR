use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherErrorCode {
    UnsupportedProtocolVersion,
    ProtocolVersionMismatch,
    NotReady,
    MalformedMessage,
    MessageTooLarge,
    UnknownOperation,
    InvalidInput,
    DuplicateRequestId,
    Busy,
    DeadlineExceeded,
    ShuttingDown,
    InternalError,
    BadToken,
}

impl LauncherErrorCode {
    #[must_use]
    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            Self::Busy | Self::DeadlineExceeded | Self::ShuttingDown
        )
    }
}
