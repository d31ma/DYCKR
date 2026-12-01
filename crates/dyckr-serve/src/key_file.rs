use crate::backend_secret::BackendSecret;
use crate::private_file::PrivateFile;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;
use tachyon_contracts::ControlTokenForm;

pub struct KeyFile;

impl KeyFile {
    pub fn read(path: &Path) -> io::Result<BackendSecret> {
        let mut file = File::open(path)?;
        PrivateFile::require_private_open(path, &file)?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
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

#[cfg(all(test, windows))]
#[allow(clippy::expect_used)]
mod windows_tests {
    use super::KeyFile;
    use crate::test_folder::TestFolder;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const SECRET: &str = "fixture_token_not_a_secret_0000000000000000";
    const USERS: &str = "S-1-5-32-545";
    const EVERYONE: &str = "S-1-1-0";
    const GUESTS: &str = "S-1-5-32-546";

    fn user() -> String {
        std::env::var("USERNAME").expect("USERNAME")
    }

    fn icacls(path: &Path, arguments: &[String]) {
        let output = Command::new("icacls")
            .arg(path)
            .args(arguments)
            .output()
            .expect("icacls");
        assert!(output.status.success(), "icacls {arguments:?}: {output:?}");
    }

    fn owner_only_key_file(folder: &TestFolder, text: &str) -> PathBuf {
        let path = folder.path().join("backend.key");
        std::fs::write(&path, text).expect("write");
        icacls(&path, &["/setowner".to_owned(), user()]);
        icacls(
            &path,
            &[
                "/inheritance:r".to_owned(),
                "/grant:r".to_owned(),
                format!("{}:R", user()),
            ],
        );
        path
    }

    fn add_entry(path: &Path, kind: &str, sid: &str) {
        icacls(path, &[kind.to_owned(), format!("*{sid}:R")]);
    }

    fn remove_access_list(path: &Path) {
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$list = Get-Acl -LiteralPath $env:KEY_FILE_PATH; $list.SetSecurityDescriptorSddlForm('D:NO_ACCESS_CONTROL', 'Access'); Set-Acl -LiteralPath $env:KEY_FILE_PATH -AclObject $list",
            ])
            .env("KEY_FILE_PATH", path)
            .output()
            .expect("powershell");
        assert!(output.status.success(), "Set-Acl: {output:?}");
    }

    fn refusal(path: &Path) -> String {
        let error = KeyFile::read(path).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        error.to_string()
    }

    #[test]
    fn an_owner_only_key_file_gives_its_secret_on_windows() {
        let folder = TestFolder::new("key").expect("folder");
        let path = owner_only_key_file(&folder, &format!("{SECRET}\r\n"));
        assert_eq!(KeyFile::read(&path).expect("read").text(), SECRET);
    }

    #[test]
    fn a_key_file_the_users_group_can_read_is_refused_without_showing_the_secret() {
        let folder = TestFolder::new("key").expect("folder");
        let path = owner_only_key_file(&folder, SECRET);
        add_entry(&path, "/grant", USERS);
        let message = refusal(&path);
        assert!(message.contains(USERS), "{message}");
        assert!(message.contains("icacls"), "{message}");
        assert!(!message.contains(SECRET), "{message}");
    }

    #[test]
    fn a_key_file_everyone_can_read_is_refused() {
        let folder = TestFolder::new("key").expect("folder");
        let path = owner_only_key_file(&folder, SECRET);
        add_entry(&path, "/grant", EVERYONE);
        let message = refusal(&path);
        assert!(message.contains(EVERYONE), "{message}");
    }

    #[test]
    fn a_deny_entry_does_not_refuse_an_owner_only_key_file() {
        let folder = TestFolder::new("key").expect("folder");
        let path = owner_only_key_file(&folder, SECRET);
        add_entry(&path, "/deny", GUESTS);
        assert_eq!(KeyFile::read(&path).expect("read").text(), SECRET);
    }

    #[test]
    fn a_key_file_without_an_access_list_is_refused_not_crashed() {
        let folder = TestFolder::new("key").expect("folder");
        let path = owner_only_key_file(&folder, SECRET);
        remove_access_list(&path);
        let message = refusal(&path);
        assert!(message.contains("has no access list"), "{message}");
        assert!(!message.contains(SECRET), "{message}");
    }

    #[test]
    fn a_key_file_without_a_full_secret_is_refused_on_windows() {
        let folder = TestFolder::new("key").expect("folder");
        let path = owner_only_key_file(&folder, "short");
        let error = KeyFile::read(&path).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("43 characters"), "{error}");
    }
}
