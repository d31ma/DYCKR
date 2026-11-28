use std::fs;
use std::path::Path;

use crate::engine_checksum::EngineChecksum;

pub struct EngineDownload<'a> {
    pub repo: &'a str,
    pub engine: &'a str,
    pub version: &'a str,
    pub asset: &'a str,
    pub pinned_checksum: Option<&'a str>,
}

impl EngineDownload<'_> {
    const RELEASE_HOST: &'static str = "https://github.com/d31ma";

    pub fn install(&self, binary: &Path, partial: &Path) -> Result<(), String> {
        let release = self.release_url();
        let url = format!("{release}/{}", self.asset);
        eprintln!(
            "yckr: {} {} is not in the cache; downloading {url}",
            self.engine, self.version
        );
        let body = self.fetch(&url, &release)?;
        let sidecar = self.fetch(&format!("{url}.sha256"), &release)?;
        let actual = EngineChecksum::of_bytes(&body);
        self.check(&String::from_utf8_lossy(&sidecar), &actual)?;
        Self::store(binary, partial, &body, &actual)
    }

    fn release_url(&self) -> String {
        format!(
            "{}/{}/releases/download/{}",
            Self::RELEASE_HOST,
            self.repo,
            self.version
        )
    }

    fn fetch(&self, url: &str, release: &str) -> Result<Vec<u8>, String> {
        let response = ureq::get(url)
            .call()
            .map_err(|error| self.not_cached(release, &error.to_string()))?;
        response
            .into_body()
            .read_to_vec()
            .map_err(|error| self.not_cached(release, &error.to_string()))
    }

    fn not_cached(&self, release: &str, error: &str) -> String {
        format!(
            "engine {} {} is not in the cache, and the download failed ({error}). Release: {release}. Connect to the network and run again, or name a version that is in the cache",
            self.engine, self.version
        )
    }

    fn check(&self, sidecar: &str, actual: &str) -> Result<(), String> {
        let released = sidecar.split_whitespace().next().unwrap_or_default();
        if released != actual {
            return Err(format!(
                "{}: SHA-256 mismatch with the release's {}.sha256 (expected {released}, got {actual}); nothing was cached",
                self.asset, self.asset
            ));
        }
        match self.pinned_checksum {
            Some(pinned) if pinned != actual => Err(format!(
                "{}: SHA-256 mismatch with yckr.lock (pinned {pinned}, got {actual}); nothing was cached",
                self.asset
            )),
            _ => Ok(()),
        }
    }

    fn store(binary: &Path, partial: &Path, body: &[u8], actual: &str) -> Result<(), String> {
        fs::write(partial, body).map_err(|error| format!("{}: {error}", partial.display()))?;
        Self::make_runnable(partial);
        fs::rename(partial, binary).map_err(|error| format!("{}: {error}", binary.display()))?;
        let record = EngineChecksum::record_path(binary);
        fs::write(&record, format!("{actual}\n"))
            .map_err(|error| format!("{}: {error}", record.display()))
    }

    #[cfg(unix)]
    fn make_runnable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }

    #[cfg(not(unix))]
    fn make_runnable(_path: &Path) {}
}
