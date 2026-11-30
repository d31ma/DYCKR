use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductState {
    Starting,
    Ready,
    Serving,
    Restarting,
    Stopping,
    Failed,
}
