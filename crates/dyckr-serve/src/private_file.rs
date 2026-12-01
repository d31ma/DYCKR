use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

#[cfg(windows)]
use crate::windows_access_list::WindowsAccessList;

pub struct PrivateFile;

impl PrivateFile {
    #[cfg(unix)]
    pub const FILE_MODE: u32 = 0o600;
    #[cfg(unix)]
    pub const FOLDER_MODE: u32 = 0o700;
    #[cfg(unix)]
    const OTHERS_MASK: u32 = 0o077;

    pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut file = Self::create(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    pub fn make_folder(path: &Path) -> io::Result<()> {
        fs::create_dir_all(path)?;
        Self::restrict_folder(path)
    }

    pub fn require_private(path: &Path) -> io::Result<()> {
        let metadata = fs::metadata(path)?;
        Self::require_owner_only(path, &metadata)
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
    fn create(path: &Path) -> io::Result<File> {
        use std::os::unix::fs::OpenOptionsExt as _;
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(Self::FILE_MODE)
            .open(path)
    }

    #[cfg(not(unix))]
    fn create(path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
    }

    #[cfg(unix)]
    fn restrict_folder(path: &Path) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(Self::FOLDER_MODE))
    }

    #[cfg(not(unix))]
    #[allow(clippy::unnecessary_wraps)]
    fn restrict_folder(_path: &Path) -> io::Result<()> {
        Ok(())
    }

    #[cfg(unix)]
    fn require_owner_only(path: &Path, metadata: &fs::Metadata) -> io::Result<()> {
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
    fn require_owner_mode(path: &Path, metadata: &fs::Metadata) -> io::Result<()> {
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

    #[cfg(not(unix))]
    #[allow(clippy::unnecessary_wraps)]
    fn require_owner_only(_path: &Path, _metadata: &fs::Metadata) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::expect_used)]
mod tests {
    use super::PrivateFile;
    use crate::test_folder::TestFolder;
    use std::os::unix::fs::PermissionsExt as _;

    #[test]
    fn a_written_file_can_be_used_only_by_its_owner() {
        let folder = TestFolder::new("private").expect("folder");
        let path = folder.path().join("file");
        PrivateFile::write(&path, b"text").expect("write");
        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        PrivateFile::require_private(&path).expect("private");
    }

    #[test]
    fn a_file_others_can_read_is_refused_with_the_fix() {
        let folder = TestFolder::new("private").expect("folder");
        let path = folder.path().join("file");
        std::fs::write(&path, b"text").expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("mode");
        let error = PrivateFile::require_private(&path).expect_err("refused");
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
