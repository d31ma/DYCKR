use std::fs::{File, TryLockError};
use std::io;

pub struct RendezvousLock {
    _file: File,
}

impl RendezvousLock {
    pub fn try_lock(file: File) -> io::Result<Option<Self>> {
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}
