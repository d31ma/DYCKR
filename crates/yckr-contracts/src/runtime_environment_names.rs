pub struct RuntimeEnvironmentNames;

impl RuntimeEnvironmentNames {
    pub const JAVASCRIPT_RUNTIME: &'static str = "YON_JAVASCRIPT_RUNTIME";
    pub const PYTHON_RUNTIME: &'static str = "YON_PYTHON_RUNTIME";
    pub const SKIP_BUNDLE: &'static str = "YON_SKIP_BUNDLE";
    pub const EGRESS_ENFORCEMENT: &'static str = "YON_EGRESS_ENFORCEMENT";
}
