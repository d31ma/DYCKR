use crate::backend_secret::BackendSecret;
use crate::private_file::PrivateFile;
use std::io;
use std::path::Path;
use tachyon_contracts::ControlTokenForm;

pub struct KeyFile;

impl KeyFile {
    pub const WINDOWS_REFUSAL: &'static str = "--key-file is not supported on Windows yet, because the check that only its owner can read the file does not exist there. Leave out --backend and --key-file to use the rendezvous file.";

    pub fn read(path: &Path) -> io::Result<BackendSecret> {
        Self::require_supported()?;
        PrivateFile::require_private(path)?;
        let text = std::fs::read_to_string(path)?;
        Self::secret_from(path, text.trim())
    }

    fn secret_from(path: &Path, text: &str) -> io::Result<BackendSecret> {
        if ControlTokenForm::matches(text) {
            return Ok(BackendSecret::from_text(text.to_owned()));
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "{} must hold one secret: 32 random bytes in base64url without padding ({} characters)",
                path.display(),
                ControlTokenForm::LENGTH
            ),
        ))
    }

    #[cfg(windows)]
    fn require_supported() -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            Self::WINDOWS_REFUSAL,
        ))
    }

    #[cfg(not(windows))]
    #[allow(clippy::unnecessary_wraps)]
    fn require_supported() -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::expect_used)]
mod tests {
    use super::KeyFile;
    use crate::test_folder::TestFolder;
    use std::os::unix::fs::PermissionsExt as _;

    const SECRET: &str = "fixture_token_not_a_secret_0000000000000000";

    fn key_file(folder: &TestFolder, text: &str, mode: u32) -> std::path::PathBuf {
        let path = folder.path().join("backend.key");
        std::fs::write(&path, text).expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("mode");
        path
    }

    #[test]
    fn an_owner_only_key_file_gives_its_secret_without_the_line_break() {
        let folder = TestFolder::new("key").expect("folder");
        let path = key_file(&folder, &format!("{SECRET}\n"), 0o600);
        assert_eq!(KeyFile::read(&path).expect("read").text(), SECRET);
    }

    #[test]
    fn a_key_file_others_can_read_is_refused_without_showing_the_secret() {
        let folder = TestFolder::new("key").expect("folder");
        let path = key_file(&folder, SECRET, 0o644);
        let error = KeyFile::read(&path).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(!error.to_string().contains(SECRET), "{error}");
    }

    #[test]
    fn a_key_file_without_a_full_secret_is_refused() {
        let folder = TestFolder::new("key").expect("folder");
        let path = key_file(&folder, "short", 0o600);
        let error = KeyFile::read(&path).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("43 characters"), "{error}");
    }
}
