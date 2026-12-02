use crate::LauncherName;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherIdentity {
    pub name: LauncherName,
    pub version: String,
}
