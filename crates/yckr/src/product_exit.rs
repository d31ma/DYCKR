use std::process::{ExitCode, ExitStatus};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProductExit {
    pub code: u8,
    pub stopped_by_user: bool,
}

impl ProductExit {
    const FAILURE: u8 = 1;
    const SIGNAL_BASE: u8 = 128;
    const INTERRUPT_CODE: u8 = 130;
    const TERMINATE_CODE: u8 = 143;

    pub fn from_status(status: ExitStatus) -> Self {
        let code = Self::code_of(status);
        Self {
            code,
            stopped_by_user: Self::is_user_stop(code),
        }
    }

    pub fn failed() -> Self {
        Self {
            code: Self::FAILURE,
            stopped_by_user: false,
        }
    }

    pub fn exit_code(self) -> ExitCode {
        ExitCode::from(self.code)
    }

    pub fn is_success(self) -> bool {
        self.code == 0
    }

    fn is_user_stop(code: u8) -> bool {
        matches!(code, Self::INTERRUPT_CODE | Self::TERMINATE_CODE)
    }

    fn code_of(status: ExitStatus) -> u8 {
        status
            .code()
            .map(Self::clamped)
            .or_else(|| Self::signal_code(status))
            .unwrap_or(Self::FAILURE)
    }

    fn clamped(code: i32) -> u8 {
        u8::try_from(code).unwrap_or(Self::FAILURE)
    }

    #[cfg(unix)]
    fn signal_code(status: ExitStatus) -> Option<u8> {
        use std::os::unix::process::ExitStatusExt as _;
        let signal = u8::try_from(status.signal()?).ok()?;
        Some(Self::SIGNAL_BASE.saturating_add(signal))
    }

    #[cfg(not(unix))]
    fn signal_code(_status: ExitStatus) -> Option<u8> {
        None
    }
}
