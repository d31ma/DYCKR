use std::io;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::OnceLock;

pub struct WindowsUserSid;

impl WindowsUserSid {
    const SYSTEM_FOLDER_VARIABLE: &'static str = "SystemRoot";
    const PROGRAM: [&'static str; 2] = ["System32", "whoami.exe"];
    const ARGUMENTS: [&'static str; 4] = ["/user", "/fo", "csv", "/nh"];
    const SID_START: &'static str = "S-1-";
    const QUOTE: char = '"';
    const FIELD_SEPARATOR: char = ',';
    const PART_SEPARATOR: char = '-';

    pub fn current() -> io::Result<String> {
        static VALUE: OnceLock<String> = OnceLock::new();
        let known = VALUE.get().cloned();
        known.map_or_else(|| Self::remember(&VALUE), Ok)
    }

    fn remember(value: &OnceLock<String>) -> io::Result<String> {
        let sid = Self::ask()?;
        Ok(value.get_or_init(|| sid).clone())
    }

    fn ask() -> io::Result<String> {
        let program = Self::program()?;
        let output = Command::new(&program).args(Self::ARGUMENTS).output()?;
        Self::require_success(&output)?;
        Self::sid_from(&String::from_utf8_lossy(&output.stdout))
    }

    fn program() -> io::Result<PathBuf> {
        let folder = std::env::var_os(Self::SYSTEM_FOLDER_VARIABLE)
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .ok_or_else(|| {
                Self::failure("the system folder (SystemRoot) is not an absolute path")
            })?;
        Ok(Self::PROGRAM
            .iter()
            .fold(folder, |path, part| path.join(part)))
    }

    fn require_success(output: &Output) -> io::Result<()> {
        if output.status.success() {
            return Ok(());
        }
        Err(Self::failure(
            "whoami did not report the user of this process",
        ))
    }

    fn sid_from(text: &str) -> io::Result<String> {
        let line = text.trim_end().lines().last().unwrap_or_default();
        let field = line
            .trim()
            .rsplit(Self::FIELD_SEPARATOR)
            .next()
            .unwrap_or_default();
        let sid = Self::unquoted(field);
        sid.filter(|sid| Self::is_sid(sid))
            .map(str::to_owned)
            .ok_or_else(|| Self::failure("whoami did not give a valid user SID"))
    }

    fn unquoted(field: &str) -> Option<&str> {
        field
            .strip_prefix(Self::QUOTE)
            .and_then(|rest| rest.strip_suffix(Self::QUOTE))
    }

    fn is_sid(text: &str) -> bool {
        let parts: Vec<&str> = text
            .strip_prefix(Self::SID_START)
            .unwrap_or_default()
            .split(Self::PART_SEPARATOR)
            .collect();
        parts.len() > 1 && parts.iter().all(|part| Self::is_number(part))
    }

    fn is_number(part: &str) -> bool {
        !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
    }

    fn failure(reason: &str) -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("the owner of the file cannot be checked: {reason}"),
        )
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::WindowsUserSid;

    #[test]
    fn the_sid_is_the_last_quoted_field_of_the_last_line() {
        let text = "\"win11-vm\\iyor\",\"S-1-5-21-111-222-333-1000\"\r\n";
        let sid = WindowsUserSid::sid_from(text).expect("sid");
        assert_eq!(sid, "S-1-5-21-111-222-333-1000");
    }

    #[test]
    fn a_line_without_a_sid_is_refused() {
        assert!(WindowsUserSid::sid_from("\"win11-vm\\iyor\",\"iyor\"\r\n").is_err());
    }

    #[test]
    fn a_sid_with_other_characters_is_refused() {
        assert!(WindowsUserSid::sid_from("\"a\",\"S-1-5-21-1)(A;;FA;;;WD\"").is_err());
        assert!(WindowsUserSid::sid_from("\"a\",\"S-1-5\"").is_err());
        assert!(WindowsUserSid::sid_from("\"a\",S-1-5-21-1").is_err());
    }

    #[test]
    fn empty_output_is_refused() {
        assert!(WindowsUserSid::sid_from("").is_err());
    }

    #[test]
    fn whoami_reports_a_sid_for_this_process() {
        let sid = WindowsUserSid::current().expect("sid");
        assert!(sid.starts_with("S-1-5-"), "{sid}");
    }
}
