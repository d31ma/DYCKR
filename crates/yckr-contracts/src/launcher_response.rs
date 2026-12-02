use crate::ProductStatus;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherResponse {
    pub protocol_version: u16,
    pub request_id: String,
    pub output: ProductStatus,
}
