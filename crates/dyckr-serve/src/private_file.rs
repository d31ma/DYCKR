use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::Path;

use crate::utils::failed_write::FailedWrite;
#[cfg(windows)]
use crate::windows_access_list::WindowsAccessList;
#[cfg(windows)]
use crate::windows_owner_only::WindowsOwnerOnly;

pub struct PrivateFile;

impl PrivateFile {
    #[cfg(unix)]
    pub const FILE_MODE: u32 = 0o600;
    #[cfg(unix)]
    pub const FOLDER_MODE: u32 = 0o700;
    #[cfg(unix)]
    const OTHERS_MASK: u32 = 0o077;
    #[cfg(unix)]
    const BOTH: [bool; 2] = [true, true];

    pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let file = Self::create(path)?;
        Self::filled_or_removed(path, file, bytes)
    }

    #[cfg(unix)]
    pub fn is_own_regular_file(path: &Path) -> io::Result<bool> {
        let metadata = fs::symlink_metadata(path)?;
        let me = rustix::process::geteuid().as_raw();
        Ok(Self::own_regular(&metadata, me))
    }

    #[cfg(windows)]
    pub fn is_own_regular_file(path: &Path) -> io::Result<bool> {
        let metadata = fs::symlink_metadata(path)?;
        Self::owned_if_regular(path, &metadata)
    }

    #[cfg(unix)]
    pub fn make_folder(path: &Path) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt as _;
        fs::create_dir_all(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(Self::FOLDER_MODE))
    }

    #[cfg(windows)]
    pub fn make_folder(path: &Path) -> io::Result<()> {
        WindowsOwnerOnly::make_folder(path)
    }

    #[cfg(unix)]
    pub fn require_private_folder(path: &Path) -> io::Result<()> {
        let metadata = fs::symlink_metadata(path)?;
        Self::require_owner_only(path, &metadata)
    }

    #[cfg(windows)]
    pub fn require_private_folder(path: &Path) -> io::Result<()> {
        WindowsOwnerOnly::require_private_folder(path)
    }

    fn filled_or_removed(path: &Path, file: File, bytes: &[u8]) -> io::Result<()> {
        Self::fill(file, bytes).map_err(|error| FailedWrite::cleaned(path, error))
    }

    fn fill(mut file: File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()
    }

    #[cfg(unix)]
    fn own_regular(metadata: &fs::Metadata, me: u32) -> bool {
        use std::os::unix::fs::MetadataExt as _;
        [metadata.is_file(), metadata.uid() == me] == Self::BOTH
    }

    #[cfg(windows)]
    fn owned_if_regular(path: &Path, metadata: &fs::Metadata) -> io::Result<bool> {
        if !metadata.is_file() {
            return Ok(false);
        }
        let file = WindowsOwnerOnly::open_for_security(path)?;
        WindowsAccessList::is_owned_by_this_user(path, &file)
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
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(Self::FILE_MODE)
            .open(path)
    }

    #[cfg(windows)]
    fn create(path: &Path) -> io::Result<File> {
        WindowsOwnerOnly::create_file(path)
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
        let file = std::fs::File::open(&path).expect("open");
        PrivateFile::require_private_open(&path, &file).expect("private");
    }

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

    #[test]
    fn an_existing_file_is_never_reused() {
        let folder = TestFolder::new("private").expect("folder");
        let path = folder.path().join("record.tmp");
        std::fs::write(&path, b"old").expect("write");
        let error = PrivateFile::write(&path, b"new").expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&path).expect("read"), b"old");
    }

    #[test]
    fn only_a_regular_file_of_this_user_counts_as_its_own() {
        let folder = TestFolder::new("private").expect("folder");
        let file = folder.path().join("record.tmp");
        std::fs::write(&file, b"text").expect("write");
        let link = folder.path().join("link.tmp");
        std::os::unix::fs::symlink(&file, &link).expect("link");
        assert!(PrivateFile::is_own_regular_file(&file).expect("file"));
        assert!(!PrivateFile::is_own_regular_file(&link).expect("link"));
        assert!(!PrivateFile::is_own_regular_file(folder.path()).expect("folder"));
    }
}
