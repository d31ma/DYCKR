use crate::private_folder::PrivateFolder;
use crate::rendezvous_lock::RendezvousLock;
use std::io;
use std::path::{Path, PathBuf};
use yckr_core::content_digest::ContentDigest;

pub struct RendezvousFolder {
    path: PathBuf,
}

impl RendezvousFolder {
    pub const RECORD_FILE: &'static str = "backend.json";
    pub const LOCK_FILE: &'static str = "backend.lock";
    pub const KEY_HEX_DIGITS: usize = 16;
    const APPLICATION: &'static str = "yckr";
    const RUN: &'static str = "run";

    pub fn for_project(project_root: &Path) -> io::Result<Self> {
        let base = Self::user_run_folder()?;
        Self::under(&base, project_root)
    }

    pub fn under(base: &Path, project_root: &Path) -> io::Result<Self> {
        let canonical = std::fs::canonicalize(project_root)?;
        Ok(Self {
            path: base.join(Self::key(&canonical)),
        })
    }

    #[must_use]
    pub fn key(canonical_root: &Path) -> String {
        let digest = ContentDigest::sha256_bytes(canonical_root.to_string_lossy().as_bytes());
        digest.chars().take(Self::KEY_HEX_DIGITS).collect()
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn record_path(&self) -> PathBuf {
        self.path.join(Self::RECORD_FILE)
    }

    #[must_use]
    pub fn lock_path(&self) -> PathBuf {
        self.path.join(Self::LOCK_FILE)
    }

    pub fn create(&self) -> io::Result<()> {
        PrivateFolder::make(&self.path).map(drop)
    }

    pub fn lock(&self) -> io::Result<Option<RendezvousLock>> {
        let private = PrivateFolder::make(&self.path)?;
        RendezvousLock::try_lock(private.open_lock(Self::LOCK_FILE)?)
    }

    #[cfg(target_os = "macos")]
    fn user_run_folder() -> io::Result<PathBuf> {
        let home = Self::variable("HOME")?;
        Ok(home
            .join("Library/Caches")
            .join(Self::APPLICATION)
            .join(Self::RUN))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    fn user_run_folder() -> io::Result<PathBuf> {
        let base = Self::variable("XDG_RUNTIME_DIR").or_else(|_| Self::cache_home())?;
        Ok(base.join(Self::APPLICATION).join(Self::RUN))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    fn cache_home() -> io::Result<PathBuf> {
        Ok(Self::variable("HOME")?.join(".cache"))
    }

    #[cfg(windows)]
    fn user_run_folder() -> io::Result<PathBuf> {
        let base = Self::variable("LOCALAPPDATA")?;
        Ok(base.join(Self::APPLICATION).join(Self::RUN))
    }

    fn variable(name: &str) -> io::Result<PathBuf> {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("{name} is not set, so the rendezvous folder cannot be found"),
                )
            })
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::RendezvousFolder;
    use crate::test_folder::TestFolder;
    use std::path::Path;
    use yckr_core::content_digest::ContentDigest;

    #[test]
    fn the_key_is_the_first_sixteen_hex_digits_of_the_path_digest() {
        let digest = ContentDigest::sha256_bytes(b"/work/shop");
        assert_eq!(RendezvousFolder::key(Path::new("/work/shop")), digest[..16]);
    }

    #[test]
    fn two_projects_get_two_keys() {
        assert_ne!(
            RendezvousFolder::key(Path::new("/work/shop")),
            RendezvousFolder::key(Path::new("/work/blog"))
        );
    }

    #[test]
    fn the_folder_is_the_key_under_the_base_and_never_the_project() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = RendezvousFolder::under(base.path(), project.path()).expect("folder");
        let canonical = std::fs::canonicalize(project.path()).expect("canonical");
        assert_eq!(
            folder.path(),
            base.path().join(RendezvousFolder::key(&canonical))
        );
        assert_eq!(folder.record_path(), folder.path().join("backend.json"));
        assert_eq!(folder.lock_path(), folder.path().join("backend.lock"));
    }

    #[cfg(unix)]
    #[test]
    fn the_folder_is_made_for_its_owner_only() {
        use std::os::unix::fs::PermissionsExt as _;
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let run = base.path().join("yckr").join("run");
        let folder = RendezvousFolder::under(&run, project.path()).expect("folder");
        folder.create().expect("create");
        let mode = std::fs::metadata(folder.path())
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn only_one_holder_gets_the_project_lock_until_it_lets_go() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let run = base.path().join("yckr").join("run");
        let folder = RendezvousFolder::under(&run, project.path()).expect("folder");
        let first = folder.lock().expect("lock");
        assert!(first.is_some());
        assert!(folder.lock().expect("second try").is_none());
        drop(first);
        assert!(folder.lock().expect("after release").is_some());
    }
}
