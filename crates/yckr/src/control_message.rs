use tachyon_contracts::{LauncherLineFailure, LauncherMessage};

pub enum ControlMessage {
    Message(LauncherMessage),
    Failure(LauncherLineFailure),
    Closed,
}
