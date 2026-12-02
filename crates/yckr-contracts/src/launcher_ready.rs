use crate::LauncherIdentity;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherReady {
    pub protocol_version: u16,
    pub launcher: LauncherIdentity,
}
