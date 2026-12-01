use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

#[cfg(unix)]
use crate::unix_owner_only::UnixOwnerOnly;
use crate::utils::failed_write::FailedWrite;
#[cfg(windows)]
use crate::windows_access_list::WindowsAccessList;
#[cfg(windows)]
use crate::windows_owner_only::WindowsOwnerOnly;

pub struct PrivateFolder {
    path: PathBuf,
    #[cfg(unix)]
    handle: File,
}

impl PrivateFolder {
    #[cfg(unix)]
    pub fn make(path: &Path) -> io::Result<Self> {
        let handle = UnixOwnerOnly::make_folder(path)?;
        Ok(Self {
            path: path.to_owned(),
            handle,
        })
    }

    #[cfg(windows)]
    pub fn make(path: &Path) -> io::Result<Self> {
        WindowsOwnerOnly::make_folder(path)?;
        Ok(Self {
            path: path.to_owned(),
        })
    }

    #[cfg(unix)]
    pub fn open(path: &Path) -> io::Result<Self> {
        let handle = UnixOwnerOnly::open_private_folder(path)?;
        Ok(Self {
            path: path.to_owned(),
            handle,
        })
    }

    #[cfg(windows)]
    pub fn open(path: &Path) -> io::Result<Self> {
        WindowsOwnerOnly::require_private_folder(path)?;
        Ok(Self {
            path: path.to_owned(),
        })
    }

    #[must_use]
    pub fn path_of(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    pub fn write_new(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let file = self.create_file(name)?;
        Self::fill(file, bytes).map_err(|error| self.removed_after(name, error))
    }

    pub fn rename_or_remove(&self, from: &str, to: &str) -> io::Result<()> {
        self.rename(from, to)
            .map_err(|error| self.removed_after(from, error))
    }

    fn removed_after(&self, name: &str, error: io::Error) -> io::Error {
        FailedWrite::with_removal(&self.path_of(name), error, self.remove(name))
    }

    fn fill(mut file: File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()
    }

    #[cfg(unix)]
    fn create_file(&self, name: &str) -> io::Result<File> {
        UnixOwnerOnly::create_file_in(&self.handle, &self.path_of(name), name)
    }

    #[cfg(windows)]
    fn create_file(&self, name: &str) -> io::Result<File> {
        WindowsOwnerOnly::create_file(&self.path_of(name))
    }

    #[cfg(unix)]
    pub fn open_for_reading(&self, name: &str) -> io::Result<File> {
        UnixOwnerOnly::open_in(&self.handle, &self.path_of(name), name)
    }

    #[cfg(windows)]
    pub fn open_for_reading(&self, name: &str) -> io::Result<File> {
        File::open(self.path_of(name))
    }

    #[cfg(unix)]
    pub fn open_lock(&self, name: &str) -> io::Result<File> {
        UnixOwnerOnly::open_lock_in(&self.handle, &self.path_of(name), name)
    }

    #[cfg(windows)]
    pub fn open_lock(&self, name: &str) -> io::Result<File> {
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.path_of(name))
    }

    #[cfg(unix)]
    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        UnixOwnerOnly::rename_in(&self.handle, from, to)
    }

    #[cfg(windows)]
    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        std::fs::rename(self.path_of(from), self.path_of(to))
    }

    #[cfg(unix)]
    pub fn remove(&self, name: &str) -> io::Result<()> {
        UnixOwnerOnly::remove_in(&self.handle, name)
    }

    #[cfg(windows)]
    pub fn remove(&self, name: &str) -> io::Result<()> {
        std::fs::remove_file(self.path_of(name))
    }

    #[cfg(unix)]
    pub fn names(&self) -> io::Result<Vec<String>> {
        UnixOwnerOnly::names_in(&self.handle)
    }

    #[cfg(windows)]
    pub fn names(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(&self.path)? {
            names.extend(entry?.file_name().to_str().map(str::to_owned));
        }
        Ok(names)
    }

    #[cfg(unix)]
    pub fn is_own_regular_file(&self, name: &str) -> io::Result<bool> {
        UnixOwnerOnly::is_own_regular_in(&self.handle, name)
    }

    #[cfg(windows)]
    pub fn is_own_regular_file(&self, name: &str) -> io::Result<bool> {
        let metadata = std::fs::symlink_metadata(self.path_of(name))?;
        self.owned_if_regular(name, &metadata)
    }

    #[cfg(windows)]
    fn owned_if_regular(&self, name: &str, metadata: &std::fs::Metadata) -> io::Result<bool> {
        if !metadata.is_file() {
            return Ok(false);
        }
        let path = self.path_of(name);
        let file = WindowsOwnerOnly::open_for_security(&path)?;
        WindowsAccessList::is_owned_by_this_user(&path, &file)
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::expect_used)]
mod tests {
    use super::PrivateFolder;
    use crate::test_folder::TestFolder;
    use std::os::unix::fs::PermissionsExt as _;

    fn private(base: &TestFolder) -> PrivateFolder {
        let path = base.path().join("yckr").join("run").join("key");
        PrivateFolder::make(&path).expect("folder")
    }

    #[test]
    fn a_new_file_can_be_used_only_by_its_owner() {
        let base = TestFolder::new("private-folder").expect("base");
        let folder = private(&base);
        folder.write_new("file", b"text").expect("write");
        let mode = std::fs::metadata(folder.path_of("file"))
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn an_existing_file_is_never_reused() {
        let base = TestFolder::new("private-folder").expect("base");
        let folder = private(&base);
        std::fs::write(folder.path_of("record.tmp"), b"old").expect("write");
        let error = folder.write_new("record.tmp", b"new").expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(
            std::fs::read(folder.path_of("record.tmp")).expect("read"),
            b"old"
        );
    }

    #[test]
    fn only_a_regular_file_of_this_user_counts_as_its_own() {
        let base = TestFolder::new("private-folder").expect("base");
        let folder = private(&base);
        folder.write_new("record.tmp", b"text").expect("write");
        std::os::unix::fs::symlink(folder.path_of("record.tmp"), folder.path_of("link.tmp"))
            .expect("link");
        std::fs::create_dir(folder.path_of("inner")).expect("inner");
        assert!(folder.is_own_regular_file("record.tmp").expect("file"));
        assert!(!folder.is_own_regular_file("link.tmp").expect("link"));
        assert!(!folder.is_own_regular_file("inner").expect("inner"));
    }

    #[test]
    fn a_rename_and_a_removal_use_the_folder() {
        let base = TestFolder::new("private-folder").expect("base");
        let folder = private(&base);
        folder.write_new("record.tmp", b"text").expect("write");
        folder
            .rename_or_remove("record.tmp", "backend.json")
            .expect("rename");
        let mut names = folder.names().expect("names");
        names.retain(|name| !name.starts_with('.'));
        assert_eq!(names, vec![String::from("backend.json")]);
        folder.remove("backend.json").expect("remove");
        assert!(!folder.path_of("backend.json").exists());
    }

    #[test]
    fn a_linked_file_is_not_opened_and_its_target_is_not_read() {
        let base = TestFolder::new("private-folder").expect("base");
        let folder = private(&base);
        let target = base.path().join("secret");
        std::fs::write(&target, "text").expect("target");
        std::os::unix::fs::symlink(&target, folder.path_of("backend.json")).expect("link");
        let error = folder
            .open_for_reading("backend.json")
            .expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("symbolic link"), "{error}");
    }

    #[test]
    fn a_lock_file_that_is_a_link_is_refused() {
        let base = TestFolder::new("private-folder").expect("base");
        let folder = private(&base);
        let target = base.path().join("elsewhere.lock");
        std::fs::write(&target, "").expect("target");
        std::os::unix::fs::symlink(&target, folder.path_of("backend.lock")).expect("link");
        let error = folder.open_lock("backend.lock").expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    }
}
