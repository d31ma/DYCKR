use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

pub struct EngineLock {
    _file: File,
}

impl EngineLock {
    const FILE_NAME: &'static str = ".lock";

    pub fn take(folder: &Path) -> Result<Self, String> {
        let path = folder.join(Self::FILE_NAME);
        let file = Self::open(&path)?;
        Self::wait_for_lock(&file, &path)?;
        Ok(Self { _file: file })
    }

    fn open(path: &Path) -> Result<File, String> {
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    fn wait_for_lock(file: &File, path: &Path) -> Result<(), String> {
        file.lock()
            .map_err(|error| format!("{}: {error}", PathBuf::from(path).display()))
    }
}
