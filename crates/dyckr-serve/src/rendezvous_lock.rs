use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

pub struct RendezvousLock {
    _file: File,
}

impl RendezvousLock {
    pub fn try_take(path: &Path) -> io::Result<Option<Self>> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        Self::lock_result(file)
    }

    fn lock_result(file: File) -> io::Result<Option<Self>> {
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}
