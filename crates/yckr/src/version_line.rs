use std::path::Path;

pub struct VersionLine;

impl VersionLine {
    const SHORT_CHECKSUM: usize = 12;

    pub fn text(engine: &str, version: &str, checksum: &str, binary: &Path) -> String {
        let short: String = checksum.chars().take(Self::SHORT_CHECKSUM).collect();
        format!(
            "yckr: running {engine} {version} (sha256 {short}) from {}",
            binary.display()
        )
    }
}
