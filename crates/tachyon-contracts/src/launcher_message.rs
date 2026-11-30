use crate::{
    LauncherError, LauncherReady, LauncherRequest, LauncherResponse, LauncherShutdown,
    ProductEvent, ProductHello,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LauncherMessage {
    Hello(ProductHello),
    Ready(LauncherReady),
    Request(LauncherRequest),
    Response(LauncherResponse),
    Event(ProductEvent),
    Error(LauncherError),
    Shutdown(LauncherShutdown),
}
