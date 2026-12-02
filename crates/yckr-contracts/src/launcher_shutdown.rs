use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherShutdown {
    pub protocol_version: u16,
    pub grace_ms: u32,
}

impl LauncherShutdown {
    pub const GRACE_MS: u32 = 10_000;
    pub const MAX_GRACE_MS: u32 = 60_000;
    pub const KILL_AFTER_GRACE_MS: u32 = 1_000;

    #[must_use]
    pub fn v1() -> Self {
        Self {
            protocol_version: 1,
            grace_ms: Self::GRACE_MS,
        }
    }
}
