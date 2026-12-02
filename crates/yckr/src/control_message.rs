use tachyon_contracts::{LauncherLineFailure, LauncherMessage};

pub enum ControlMessage {
    Message(LauncherMessage),
    Failure(LauncherLineFailure),
    Broken(LauncherLineFailure),
    Closed,
}
