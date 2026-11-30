pub struct BackendCallNames;

impl BackendCallNames {
    pub const MIDDLEWARE_BEFORE: &'static str = "middleware-before";
    pub const MIDDLEWARE_AFTER: &'static str = "middleware-after";
    pub const CONTINUE: &'static str = "continue";
    pub const RESPOND: &'static str = "respond";
    pub const REPLACE: &'static str = "replace";
    pub const ADD_HEADERS: &'static str = "add-headers";
}
