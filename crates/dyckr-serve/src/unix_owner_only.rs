use std::ffi::CStr;
use std::fs::File;
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use rustix::fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags};
use rustix::io::Errno;

pub struct UnixOwnerOnly;

impl UnixOwnerOnly {
    const ROOT: u32 = 0;
    const OTHERS_WRITE: u32 = 0o022;
    const OTHERS_ANY: u32 = 0o077;
    const PERMISSION_BITS: u32 = 0o777;
    const LINK_ERROR: i32 = Errno::LOOP.raw_os_error();
    const NOT_FOLDER_ERROR: i32 = Errno::NOTDIR.raw_os_error();
    const LINK_REASON: &'static str =
        "is a symbolic link, and yckr does not follow it; remove it and run again";
    const NOT_FOLDER_REASON: &'static str =
        "is not a folder, so yckr cannot keep its files there; remove it and run again";

    pub fn make_folder(path: &Path) -> io::Result<File> {
        Self::require_absolute(path)?;
        let [base, top, run] = Self::folders_above(path)?;
        let base_folder = Self::checked_parent(CWD, base, base)?;
        let top_folder = Self::made_parent(&base_folder, top)?;
        let run_folder = Self::made_parent(&top_folder, run)?;
        Self::made_private(&run_folder, path)
    }

    pub fn open_private_folder(path: &Path) -> io::Result<File> {
        Self::require_absolute(path)?;
        let [base, top, run] = Self::folders_above(path)?;
        let base_folder = Self::checked_parent(CWD, base, base)?;
        let top_folder = Self::checked_parent(&base_folder, top, Self::name_of(top)?)?;
        let run_folder = Self::checked_parent(&top_folder, run, Self::name_of(run)?)?;
        Self::checked_private(&run_folder, path)
    }

    pub fn open_for_reading(path: &Path) -> io::Result<File> {
        rustix::fs::openat(CWD, path, Self::read_flags(), Mode::empty())
            .map(File::from)
            .map_err(|errno| Self::refusal_for(path, io::Error::from(errno)))
    }

    pub fn create_file_in(folder: &File, shown: &Path, name: &str) -> io::Result<File> {
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        rustix::fs::openat(folder, name, flags, Mode::RUSR | Mode::WUSR)
            .map(File::from)
            .map_err(|errno| Self::refusal_for(shown, io::Error::from(errno)))
    }

    pub fn open_in(folder: &File, shown: &Path, name: &str) -> io::Result<File> {
        rustix::fs::openat(folder, name, Self::read_flags(), Mode::empty())
            .map(File::from)
            .map_err(|errno| Self::refusal_for(shown, io::Error::from(errno)))
    }

    pub fn open_lock_in(folder: &File, shown: &Path, name: &str) -> io::Result<File> {
        let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        rustix::fs::openat(folder, name, flags, Mode::RUSR | Mode::WUSR)
            .map(File::from)
            .map_err(|errno| Self::refusal_for(shown, io::Error::from(errno)))
    }

    pub fn rename_in(folder: &File, from: &str, to: &str) -> io::Result<()> {
        rustix::fs::renameat(folder, from, folder, to).map_err(io::Error::from)
    }

    pub fn remove_in(folder: &File, name: &str) -> io::Result<()> {
        rustix::fs::unlinkat(folder, name, AtFlags::empty()).map_err(io::Error::from)
    }

    pub fn names_in(folder: &File) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in Dir::read_from(folder).map_err(io::Error::from)? {
            let entry = entry.map_err(io::Error::from)?;
            names.extend(Self::text_name(entry.file_name()));
        }
        Ok(names)
    }

    pub fn is_own_regular_in(folder: &File, name: &str) -> io::Result<bool> {
        let stat =
            rustix::fs::statat(folder, name, AtFlags::SYMLINK_NOFOLLOW).map_err(io::Error::from)?;
        let regular = FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile;
        Ok(Self::own_regular(regular, stat.st_uid, Self::me()))
    }

    fn own_regular(regular: bool, owner: u32, me: u32) -> bool {
        [regular, owner == me] == [true, true]
    }

    fn text_name(name: &CStr) -> Option<String> {
        name.to_str().ok().map(str::to_owned)
    }

    fn read_flags() -> OFlags {
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC
    }

    fn require_absolute(path: &Path) -> io::Result<()> {
        if path.is_absolute() {
            return Ok(());
        }
        Err(Self::refused(
            path,
            "is not an absolute path (check HOME and XDG_RUNTIME_DIR), so yckr does not use it",
        ))
    }

    fn folders_above(path: &Path) -> io::Result<[&Path; 3]> {
        let run = Self::parent_of(path)?;
        let top = Self::parent_of(run)?;
        let base = Self::parent_of(top)?;
        Ok([base, top, run])
    }

    fn parent_of(path: &Path) -> io::Result<&Path> {
        path.parent()
            .ok_or_else(|| Self::refused(path, "has no parent folder"))
    }

    fn name_of(path: &Path) -> io::Result<&Path> {
        path.file_name()
            .map(Path::new)
            .ok_or_else(|| Self::refused(path, "has no folder name"))
    }

    fn made_parent(parent: &File, path: &Path) -> io::Result<File> {
        let name = Self::name_of(path)?;
        Self::make_entry(parent, path, name)?;
        Self::checked_parent(parent, path, name)
    }

    fn checked_parent<Fd: AsFd>(parent: Fd, path: &Path, entry: &Path) -> io::Result<File> {
        let folder = Self::open_at(parent, path, entry)?;
        let (owner, mode) = Self::owner_and_mode(&folder)?;
        Self::require_trusted_owner(path, owner, Self::me())?;
        Self::require_no_others_write(path, mode)?;
        Ok(folder)
    }

    fn made_private(parent: &File, path: &Path) -> io::Result<File> {
        let name = Self::name_of(path)?;
        Self::make_entry(parent, path, name)?;
        let folder = Self::open_at(parent, path, name)?;
        let (owner, _) = Self::owner_and_mode(&folder)?;
        Self::require_own(path, owner, Self::me())?;
        rustix::fs::fchmod(&folder, Mode::RWXU).map_err(io::Error::from)?;
        let (_, mode) = Self::owner_and_mode(&folder)?;
        Self::require_owner_only(path, mode)?;
        Ok(folder)
    }

    fn checked_private(parent: &File, path: &Path) -> io::Result<File> {
        let folder = Self::open_at(parent, path, Self::name_of(path)?)?;
        let (owner, mode) = Self::owner_and_mode(&folder)?;
        Self::require_own(path, owner, Self::me())?;
        Self::require_owner_only(path, mode)?;
        Ok(folder)
    }

    fn make_entry(parent: &File, path: &Path, name: &Path) -> io::Result<()> {
        rustix::fs::mkdirat(parent, name, Mode::RWXU)
            .or_else(|errno| Self::existing_is_fine(path, errno))
    }

    fn existing_is_fine(path: &Path, errno: Errno) -> io::Result<()> {
        if errno == Errno::EXIST {
            return Ok(());
        }
        Err(Self::refusal_for(path, io::Error::from(errno)))
    }

    fn open_at<Fd: AsFd>(parent: Fd, path: &Path, entry: &Path) -> io::Result<File> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        rustix::fs::openat(parent, entry, flags, Mode::empty())
            .map(File::from)
            .map_err(|errno| Self::refusal_for(path, io::Error::from(errno)))
    }

    fn owner_and_mode(folder: &File) -> io::Result<(u32, u32)> {
        let metadata = folder.metadata()?;
        Ok((metadata.uid(), metadata.mode()))
    }

    fn me() -> u32 {
        rustix::process::geteuid().as_raw()
    }

    fn require_trusted_owner(path: &Path, owner: u32, me: u32) -> io::Result<()> {
        if [me, Self::ROOT].contains(&owner) {
            return Ok(());
        }
        Err(Self::refused(
            path,
            &format!("belongs to uid {owner}, not to this user (uid {me}) or root"),
        ))
    }

    fn require_own(path: &Path, owner: u32, me: u32) -> io::Result<()> {
        if owner == me {
            return Ok(());
        }
        Err(Self::refused(
            path,
            &format!("belongs to uid {owner}, not to this user (uid {me})"),
        ))
    }

    fn require_no_others_write(path: &Path, mode: u32) -> io::Result<()> {
        if mode & Self::OTHERS_WRITE == 0 {
            return Ok(());
        }
        Err(Self::refused(
            path,
            &format!(
                "can be changed by other users (mode {:o}); run `chmod go-w {}`",
                mode & Self::PERMISSION_BITS,
                path.display()
            ),
        ))
    }

    fn require_owner_only(path: &Path, mode: u32) -> io::Result<()> {
        if mode & Self::OTHERS_ANY == 0 {
            return Ok(());
        }
        Err(Self::refused(
            path,
            &format!(
                "can be used by other users (mode {:o}); run `chmod 700 {}`",
                mode & Self::PERMISSION_BITS,
                path.display()
            ),
        ))
    }

    fn refusal_for(path: &Path, error: io::Error) -> io::Error {
        Self::reason_for(&error).map_or_else(|| error, |reason| Self::refused(path, reason))
    }

    fn reason_for(error: &io::Error) -> Option<&'static str> {
        match error.raw_os_error() {
            Some(Self::LINK_ERROR) => Some(Self::LINK_REASON),
            Some(Self::NOT_FOLDER_ERROR) => Some(Self::NOT_FOLDER_REASON),
            _ => None,
        }
    }

    fn refused(path: &Path, reason: &str) -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} {reason}", path.display()),
        )
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::UnixOwnerOnly;
    use crate::test_folder::TestFolder;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    fn chain(base: &TestFolder) -> std::path::PathBuf {
        base.path().join("yckr").join("run").join("key")
    }

    #[test]
    fn a_new_chain_is_made_with_an_owner_only_folder() {
        let base = TestFolder::new("unix-chain").expect("base");
        let path = chain(&base);
        UnixOwnerOnly::make_folder(&path).expect("folder");
        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        UnixOwnerOnly::open_private_folder(&path).expect("private");
    }

    #[test]
    fn a_link_at_yckr_is_refused_and_nothing_is_made_through_it() {
        let base = TestFolder::new("unix-link-top").expect("base");
        let target = base.path().join("elsewhere");
        std::fs::create_dir(&target).expect("target");
        std::os::unix::fs::symlink(&target, base.path().join("yckr")).expect("link");
        let error = UnixOwnerOnly::make_folder(&chain(&base)).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(!target.join("run").exists());
    }

    #[test]
    fn a_link_at_run_is_refused_and_nothing_is_made_through_it() {
        let base = TestFolder::new("unix-link-run").expect("base");
        let target = base.path().join("elsewhere");
        std::fs::create_dir(&target).expect("target");
        std::fs::create_dir(base.path().join("yckr")).expect("yckr");
        std::os::unix::fs::symlink(&target, base.path().join("yckr").join("run")).expect("link");
        let error = UnixOwnerOnly::make_folder(&chain(&base)).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(!target.join("key").exists());
    }

    #[test]
    fn a_link_at_the_folder_itself_is_refused_and_its_target_keeps_its_mode() {
        let base = TestFolder::new("unix-link-key").expect("base");
        let target = base.path().join("elsewhere");
        std::fs::create_dir(&target).expect("target");
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).expect("mode");
        std::fs::create_dir_all(base.path().join("yckr").join("run")).expect("run");
        std::os::unix::fs::symlink(&target, chain(&base)).expect("link");
        let error = UnixOwnerOnly::make_folder(&chain(&base)).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        let mode = std::fs::metadata(&target)
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[test]
    fn a_run_folder_that_others_can_write_in_is_refused() {
        let base = TestFolder::new("unix-run-writable").expect("base");
        let run = base.path().join("yckr").join("run");
        std::fs::create_dir_all(&run).expect("run");
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o775)).expect("mode");
        let error = UnixOwnerOnly::make_folder(&chain(&base)).expect_err("refused");
        assert!(error.to_string().contains("chmod go-w"), "{error}");
    }

    #[test]
    fn a_run_folder_others_can_only_read_passes() {
        let base = TestFolder::new("unix-run-readable").expect("base");
        let run = base.path().join("yckr").join("run");
        std::fs::create_dir_all(&run).expect("run");
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).expect("mode");
        UnixOwnerOnly::make_folder(&chain(&base)).expect("folder");
    }

    #[test]
    fn a_file_where_the_folder_should_be_is_refused_and_kept() {
        let base = TestFolder::new("unix-not-folder").expect("base");
        std::fs::create_dir_all(base.path().join("yckr").join("run")).expect("run");
        std::fs::write(chain(&base), "not a folder").expect("file");
        let error = UnixOwnerOnly::make_folder(&chain(&base)).expect_err("refused");
        assert!(error.to_string().contains("not a folder"), "{error}");
        assert_eq!(
            std::fs::read_to_string(chain(&base)).expect("read"),
            "not a folder"
        );
    }

    #[test]
    fn a_folder_of_another_user_is_refused_and_root_is_trusted_above() {
        let me = rustix::process::geteuid().as_raw();
        let path = Path::new("run");
        assert!(UnixOwnerOnly::require_trusted_owner(path, me + 1, me).is_err());
        assert!(UnixOwnerOnly::require_trusted_owner(path, 0, me).is_ok());
        assert!(UnixOwnerOnly::require_own(path, me + 1, me).is_err());
        assert!(UnixOwnerOnly::require_own(path, 0, me + 1).is_err());
    }

    #[test]
    fn a_linked_file_is_not_opened_for_reading() {
        let base = TestFolder::new("unix-link-file").expect("base");
        let file = base.path().join("secret");
        std::fs::write(&file, "text").expect("file");
        let link = base.path().join("backend.json");
        std::os::unix::fs::symlink(&file, &link).expect("link");
        let error = UnixOwnerOnly::open_for_reading(&link).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("symbolic link"), "{error}");
    }

    #[test]
    fn an_existing_link_is_never_used_as_a_new_file() {
        let base = TestFolder::new("unix-link-new").expect("base");
        let file = base.path().join("target");
        std::fs::write(&file, "old").expect("file");
        let link = base.path().join("record.tmp");
        std::os::unix::fs::symlink(&file, &link).expect("link");
        assert!(
            UnixOwnerOnly::create_file_in(
                &std::fs::File::open(base.path()).expect("folder"),
                &link,
                "record.tmp"
            )
            .is_err()
        );
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "old");
    }

    #[test]
    fn a_link_at_the_base_is_refused_and_nothing_is_made_under_its_target() {
        let base = TestFolder::new("unix-link-base").expect("base");
        let target = base.path().join("elsewhere");
        std::fs::create_dir(&target).expect("target");
        let linked_base = base.path().join("cache");
        std::os::unix::fs::symlink(&target, &linked_base).expect("link");
        let path = linked_base.join("yckr").join("run").join("key");
        let error = UnixOwnerOnly::make_folder(&path).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(!target.join("yckr").exists());
    }

    #[test]
    fn a_relative_folder_path_is_refused() {
        let error =
            UnixOwnerOnly::make_folder(Path::new("cache/yckr/run/key")).expect_err("refused");
        assert!(
            error.to_string().contains("not an absolute path"),
            "{error}"
        );
    }

    #[test]
    fn a_regular_file_of_another_user_does_not_count_as_its_own() {
        let me = rustix::process::geteuid().as_raw();
        assert!(UnixOwnerOnly::own_regular(true, me, me));
        assert!(!UnixOwnerOnly::own_regular(true, me + 1, me));
        assert!(!UnixOwnerOnly::own_regular(false, me, me));
    }
}
