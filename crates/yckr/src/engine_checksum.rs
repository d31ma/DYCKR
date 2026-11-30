use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

pub struct EngineChecksum;

impl EngineChecksum {
    const SUFFIX: &'static str = ".sha256";

    pub fn record_path(binary: &Path) -> PathBuf {
        let mut name = binary.as_os_str().to_owned();
        name.push(Self::SUFFIX);
        PathBuf::from(name)
    }

    pub fn is_recorded(binary: &Path) -> bool {
        binary.is_file() && Self::record_path(binary).is_file()
    }

    pub fn of_bytes(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    pub fn verify(binary: &Path) -> Result<(), String> {
        let record = Self::record_path(binary);
        let expected = fs::read_to_string(&record)
            .map_err(|error| format!("{}: {error}", record.display()))?;
        let bytes = fs::read(binary).map_err(|error| format!("{}: {error}", binary.display()))?;
        let actual = Self::of_bytes(&bytes);
        Self::compare(binary, expected.trim(), &actual)
    }

    pub fn verify_pinned(binary: &Path, pinned: &str) -> Result<(), String> {
        let bytes = fs::read(binary).map_err(|error| format!("{}: {error}", binary.display()))?;
        let actual = Self::of_bytes(&bytes);
        if actual == pinned {
            return Ok(());
        }
        Err(format!(
            "the cached engine {} does not match the SHA-256 in yckr.lock (pinned {pinned}, got {actual}); check the pin, or remove the folder {} and run again",
            binary.display(),
            binary.parent().unwrap_or(binary).display()
        ))
    }

    fn compare(binary: &Path, expected: &str, actual: &str) -> Result<(), String> {
        if expected == actual {
            return Ok(());
        }
        let folder = binary.parent().unwrap_or(binary);
        Err(format!(
            "the cached engine {} does not match its recorded SHA-256 (expected {expected}, got {actual}); it changed after download. Remove the folder {} and run again to download it fresh",
            binary.display(),
            folder.display()
        ))
    }
}
