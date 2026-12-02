use crate::failure::{Failure, diagnostic};
use yckr_diagnostics::DiagnosticCode;

pub fn native_tool_failure(code: DiagnosticCode, message: &str) -> Failure {
    Failure::one(diagnostic(
        code,
        message,
        Some(String::from(
            "Install the selected platform toolchain and keep the previous output intact.",
        )),
        None,
    ))
}
