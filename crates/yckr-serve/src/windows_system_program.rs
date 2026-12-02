use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::Output;

pub struct WindowsSystemProgram;

impl WindowsSystemProgram {
    const SYSTEM_FOLDER_VARIABLE: &'static str = "SystemRoot";
    const PROGRAM_FOLDER: &'static str = "System32";

    pub fn path(name: &str) -> io::Result<PathBuf> {
        let folder = std::env::var_os(Self::SYSTEM_FOLDER_VARIABLE);
        Self::program_in(folder, name)
    }

    pub fn require_success(name: &str, output: &Output) -> io::Result<()> {
        Self::refuse_failure(name, output)
    }

    #[must_use]
    pub fn failure(reason: &str) -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("the owner and access list cannot be checked or set: {reason}"),
        )
    }

    fn program_in(folder: Option<OsString>, name: &str) -> io::Result<PathBuf> {
        let folder = Self::absolute(folder)?;
        Ok(folder.join(Self::PROGRAM_FOLDER).join(name))
    }

    fn absolute(folder: Option<OsString>) -> io::Result<PathBuf> {
        folder
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .ok_or_else(|| Self::failure("the system folder (SystemRoot) is not an absolute path"))
    }

    fn refuse_failure(name: &str, output: &Output) -> io::Result<()> {
        if output.status.success() {
            return Ok(());
        }
        Err(Self::failure(&format!(
            "{name} failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::WindowsSystemProgram;
    use std::ffi::OsString;
    use std::os::windows::process::ExitStatusExt as _;
    use std::process::{ExitStatus, Output};

    #[test]
    fn a_program_is_found_in_system32_of_an_absolute_system_folder() {
        let folder = Some(OsString::from(r"C:\Windows"));
        let path = WindowsSystemProgram::program_in(folder, "whoami.exe").expect("path");
        assert_eq!(
            path,
            std::path::PathBuf::from(r"C:\Windows\System32\whoami.exe")
        );
    }

    #[test]
    fn a_relative_system_folder_is_refused() {
        let folder = Some(OsString::from("Windows"));
        let error = WindowsSystemProgram::program_in(folder, "whoami.exe").expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("SystemRoot"), "{error}");
    }

    #[test]
    fn a_missing_system_folder_is_refused() {
        assert!(WindowsSystemProgram::program_in(None, "whoami.exe").is_err());
    }

    #[test]
    fn a_program_that_failed_is_refused() {
        let output = Output {
            status: ExitStatus::from_raw(1),
            stdout: Vec::new(),
            stderr: b"access denied".to_vec(),
        };
        let error =
            WindowsSystemProgram::require_success("whoami.exe", &output).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("access denied"), "{error}");
    }
}
