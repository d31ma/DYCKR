use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

pub struct EngineLock {
    file: File,
    path: PathBuf,
}

impl EngineLock {
    const FILE_NAME: &'static str = ".lock";

    pub fn take(folder: &Path) -> Result<Self, String> {
        let path = folder.join(Self::FILE_NAME);
        let file = Self::open(&path)?;
        Self::try_lock(&file, &path)?;
        Ok(Self { file, path })
    }

    fn open(path: &Path) -> Result<File, String> {
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    fn try_lock(file: &File, path: &Path) -> Result<(), String> {
        match file.try_lock() {
            Ok(()) => Ok(()),
            Err(TryLockError::WouldBlock) => Err(format!(
                "another yckr is already running this engine version (lock {}); wait for it to end, or stop it, then run again",
                path.display()
            )),
            Err(TryLockError::Error(error)) => Err(format!("{}: {error}", path.display())),
        }
    }

    #[cfg(unix)]
    pub fn keep_across_exec(&self) -> Result<(), String> {
        rustix::io::fcntl_setfd(&self.file, rustix::io::FdFlags::empty())
            .map_err(|error| format!("{}: {error}", self.path.display()))
    }
}
