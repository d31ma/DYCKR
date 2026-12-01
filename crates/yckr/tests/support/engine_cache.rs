use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

pub struct EngineCache;

impl EngineCache {
    pub const VERSION: &'static str = "0.0.0-test";

    pub fn project_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_nanos())
            .unwrap_or_default();
        let root =
            std::env::temp_dir().join(format!("yckr-{label}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(root.join(".git")).expect("project root mark");
        root
    }

    pub fn install(root: &Path, flag: &str, name: &str) {
        let folder = root
            .join("cache")
            .join(flag)
            .join(Self::VERSION)
            .join(Self::platform());
        fs::create_dir_all(&folder).expect("engine folder");
        let bytes = fs::read(env!("CARGO_BIN_EXE_yckr-test-product")).expect("test product");
        let file_name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let engine = folder.join(&file_name);
        fs::write(&engine, &bytes).expect("engine");
        Self::make_runnable(&engine);
        fs::write(
            folder.join(format!("{file_name}.sha256")),
            format!("{}\n", Self::sha256(&bytes)),
        )
        .expect("engine record");
    }

    #[cfg(unix)]
    fn make_runnable(engine: &Path) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(engine, fs::Permissions::from_mode(0o755)).expect("engine mode");
    }

    #[cfg(not(unix))]
    fn make_runnable(_engine: &Path) {}

    fn sha256(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn platform() -> String {
        let arch = match std::env::consts::ARCH {
            "aarch64" => "arm64",
            "x86_64" => "x64",
            other => other,
        };
        format!("{}-{arch}", std::env::consts::OS)
    }
}
