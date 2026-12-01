use std::process::ExitStatus;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProductExit {
    pub code: u8,
    pub stopped_by_user: bool,
}

impl ProductExit {
    const FAILURE: u8 = 1;
    #[cfg(unix)]
    const SIGNAL_BASE: u8 = 128;
    const INTERRUPT_CODE: u8 = 130;
    const TERMINATE_CODE: u8 = 143;
    #[cfg(windows)]
    const BREAK_CODE: u8 = 131;
    #[cfg(unix)]
    const USER_STOP_CODES: [u8; 2] = [Self::INTERRUPT_CODE, Self::TERMINATE_CODE];
    #[cfg(windows)]
    const USER_STOP_CODES: [u8; 3] = [Self::INTERRUPT_CODE, Self::BREAK_CODE, Self::TERMINATE_CODE];
    #[cfg(windows)]
    const CONTROL_C_EXIT: u32 = 0xC000_013A;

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

    pub fn is_success(self) -> bool {
        self.code == 0
    }

    fn is_user_stop(code: u8) -> bool {
        Self::USER_STOP_CODES.contains(&code)
    }

    fn code_of(status: ExitStatus) -> u8 {
        status
            .code()
            .map(Self::clamped)
            .or_else(|| Self::signal_code(status))
            .unwrap_or(Self::FAILURE)
    }

    #[cfg(unix)]
    fn clamped(code: i32) -> u8 {
        Self::small(code)
    }

    #[cfg(windows)]
    fn clamped(code: i32) -> u8 {
        if code.cast_unsigned() == Self::CONTROL_C_EXIT {
            return Self::INTERRUPT_CODE;
        }
        Self::small(code)
    }

    fn small(code: i32) -> u8 {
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

#[cfg(test)]
mod tests {
    use super::ProductExit;
    use std::process::ExitStatus;

    #[cfg(unix)]
    fn exit_with(code: u32) -> ProductExit {
        use std::os::unix::process::ExitStatusExt as _;
        let raw = i32::try_from(code << 8).unwrap_or(i32::MAX);
        ProductExit::from_status(ExitStatus::from_raw(raw))
    }

    #[cfg(windows)]
    fn exit_with(code: u32) -> ProductExit {
        use std::os::windows::process::ExitStatusExt as _;
        ProductExit::from_status(ExitStatus::from_raw(code))
    }

    #[test]
    fn an_interrupt_exit_is_a_stop_by_the_user() {
        let exit = exit_with(130);
        assert_eq!(exit.code, 130);
        assert!(exit.stopped_by_user);
    }

    #[test]
    fn a_failure_exit_is_not_a_stop_by_the_user() {
        assert!(!exit_with(1).stopped_by_user);
        assert!(!exit_with(3).stopped_by_user);
    }

    #[cfg(windows)]
    #[test]
    fn windows_control_c_exit_is_a_stop_by_the_user_with_code_130() {
        let exit = exit_with(0xC000_013A);
        assert_eq!(exit.code, 130);
        assert!(exit.stopped_by_user);
    }

    #[cfg(windows)]
    #[test]
    fn the_forced_exit_after_ctrl_break_is_a_stop_by_the_user_on_windows() {
        let exit = exit_with(131);
        assert_eq!(exit.code, 131);
        assert!(exit.stopped_by_user);
    }

    #[cfg(windows)]
    #[test]
    fn an_access_violation_stays_a_failure() {
        let exit = exit_with(0xC000_0005);
        assert_eq!(exit.code, 1);
        assert!(!exit.stopped_by_user);
    }

    #[cfg(unix)]
    #[test]
    fn exit_131_is_not_a_stop_by_the_user_on_unix() {
        assert!(!exit_with(131).stopped_by_user);
    }
}
