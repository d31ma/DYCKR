use crate::{LauncherError, LauncherErrorCode, LauncherLine};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LauncherLineFailure {
    pub code: LauncherErrorCode,
    pub request_id: Option<String>,
    pub message: String,
}

impl LauncherLineFailure {
    #[must_use]
    pub fn new(
        code: LauncherErrorCode,
        request_id: Option<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            request_id,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn to_error(&self) -> LauncherError {
        LauncherError::new(
            LauncherLine::PROTOCOL_VERSION,
            self.request_id.clone(),
            self.code,
            self.message.clone(),
        )
    }
}
