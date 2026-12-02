pub struct FrameworkPaths;

impl FrameworkPaths {
    pub const LIVE: &str = "/.tachyon/live";
    pub const HOT: &str = "/.tachyon/hot";
    pub const LIVE_SCRIPT: &str = "/.tachyon/live-reload.js";
    pub const DIAGNOSTICS: &str = "/.tachyon/diagnostics";
    const ENDPOINTS: [&'static str; 4] =
        [Self::LIVE, Self::HOT, Self::LIVE_SCRIPT, Self::DIAGNOSTICS];

    #[must_use]
    pub fn is_endpoint(path: &str) -> bool {
        Self::ENDPOINTS.contains(&path)
    }
}
