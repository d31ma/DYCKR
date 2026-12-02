use crate::HandlerCancelKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandlerCancel {
    pub protocol_version: u8,
    pub kind: HandlerCancelKind,
    pub request_id: String,
}

impl HandlerCancel {
    pub const PROTOCOL_VERSION: u8 = 2;

    #[must_use]
    pub fn v2(request_id: impl Into<String>) -> Self {
        Self {
            protocol_version: Self::PROTOCOL_VERSION,
            kind: HandlerCancelKind::Cancel,
            request_id: request_id.into(),
        }
    }
}
