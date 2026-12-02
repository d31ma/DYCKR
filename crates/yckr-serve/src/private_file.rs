use std::fs::File;
use std::io;
use std::path::Path;

#[cfg(unix)]
use crate::unix_owner_only::UnixOwnerOnly;
#[cfg(windows)]
use crate::windows_access_list::WindowsAccessList;

pub struct PrivateFile;

impl PrivateFile {
    #[cfg(unix)]
    const OTHERS_MASK: u32 = 0o077;

    #[cfg(unix)]
    pub fn open_for_reading(path: &Path) -> io::Result<File> {
        UnixOwnerOnly::open_for_reading(path)
    }

    #[cfg(windows)]
    pub fn open_for_reading(path: &Path) -> io::Result<File> {
        File::open(path)
    }

    #[cfg(unix)]
    pub fn require_private_open(path: &Path, file: &File) -> io::Result<()> {
        let metadata = file.metadata()?;
        Self::require_owner_only(path, &metadata)
    }

    #[cfg(windows)]
    pub fn require_private_open(path: &Path, file: &File) -> io::Result<()> {
        WindowsAccessList::require_owner_only(path, file)
    }

    #[cfg(unix)]
    fn require_owner_only(path: &Path, metadata: &std::fs::Metadata) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt as _;
        let me = rustix::process::geteuid().as_raw();
        Self::require_owned_by(path, metadata.uid(), me)?;
        Self::require_owner_mode(path, metadata)
    }

    #[cfg(unix)]
    fn require_owned_by(path: &Path, owner: u32, me: u32) -> io::Result<()> {
        if owner == me {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} is owned by uid {owner}, not by this user (uid {me}); only a file you own is accepted: make it again as this user",
                path.display()
            ),
        ))
    }

    #[cfg(unix)]
    fn require_owner_mode(path: &Path, metadata: &std::fs::Metadata) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = metadata.permissions().mode();
        if mode & Self::OTHERS_MASK == 0 {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} can be used by other users (mode {:o}); only its owner may read it: run `chmod 600 {}`",
                path.display(),
                mode & 0o777,
                path.display()
            ),
        ))
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::expect_used)]
mod tests {
    use super::PrivateFile;
    use crate::test_folder::TestFolder;
    use std::os::unix::fs::PermissionsExt as _;

    #[test]
    fn a_file_others_can_read_is_refused_with_the_fix() {
        let folder = TestFolder::new("private").expect("folder");
        let path = folder.path().join("file");
        std::fs::write(&path, b"text").expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("mode");
        let file = std::fs::File::open(&path).expect("open");
        let error = PrivateFile::require_private_open(&path, &file).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("mode 644"), "{error}");
        assert!(error.to_string().contains("chmod 600"), "{error}");
    }

    #[test]
    fn a_file_owned_by_another_user_is_refused() {
        let me = rustix::process::geteuid().as_raw();
        let path = std::path::Path::new("backend.key");
        let error = PrivateFile::require_owned_by(path, me + 1, me).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(
            error
                .to_string()
                .contains(&format!("is owned by uid {}", me + 1)),
            "{error}"
        );
    }

    #[test]
    fn a_file_owned_by_this_user_passes_the_owner_rule() {
        let me = rustix::process::geteuid().as_raw();
        let path = std::path::Path::new("backend.key");
        PrivateFile::require_owned_by(path, me, me).expect("owned");
    }
}
