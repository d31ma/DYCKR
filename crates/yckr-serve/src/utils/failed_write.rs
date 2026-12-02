use std::fs;
use std::io;
use std::path::Path;

pub struct FailedWrite;

impl FailedWrite {
    #[must_use]
    pub fn cleaned(path: &Path, error: io::Error) -> io::Error {
        Self::with_removal(path, error, fs::remove_file(path))
    }

    #[must_use]
    pub fn with_removal(path: &Path, error: io::Error, removal: io::Result<()>) -> io::Error {
        match removal {
            Ok(()) => error,
            Err(removal) => Self::combined(path, &error, &removal),
        }
    }

    fn combined(path: &Path, error: &io::Error, removal: &io::Error) -> io::Error {
        io::Error::new(
            error.kind(),
            format!(
                "{error}; {} could not be removed afterwards: {removal}",
                path.display()
            ),
        )
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::FailedWrite;
    use crate::test_folder::TestFolder;
    use std::io;
    use std::path::Path;

    #[test]
    fn a_failed_file_is_removed_and_the_first_error_is_returned() {
        let folder = TestFolder::new("failed-write").expect("folder");
        let path = folder.path().join("record.tmp");
        std::fs::write(&path, "half").expect("write");
        let error = FailedWrite::cleaned(&path, io::Error::other("disk full"));
        assert_eq!(error.to_string(), "disk full");
        assert!(!path.exists());
    }

    #[test]
    fn a_removal_that_fails_is_reported_with_the_first_error() {
        let removal = Err(io::Error::new(io::ErrorKind::PermissionDenied, "in use"));
        let error = FailedWrite::with_removal(
            Path::new("record.tmp"),
            io::Error::other("disk full"),
            removal,
        );
        let text = error.to_string();
        assert!(text.contains("disk full"), "{text}");
        assert!(
            text.contains("record.tmp could not be removed afterwards: in use"),
            "{text}"
        );
    }
}
