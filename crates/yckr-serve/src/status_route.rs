pub struct StatusRoute;

impl StatusRoute {
    pub const PATH: &'static str = "/.yckr/status";
    pub const POLL_INTERVAL_MS: u64 = 5_000;
    pub const DEADLINE_MS: u64 = 2_000;

    #[must_use]
    pub fn is_path(path: &str) -> bool {
        path == Self::PATH
    }
}

#[cfg(test)]
mod tests {
    use super::StatusRoute;

    #[test]
    fn the_status_route_is_the_yckr_status_path_only() {
        assert!(StatusRoute::is_path("/.yckr/status"));
        assert!(!StatusRoute::is_path("/.yckr/status/"));
        assert!(!StatusRoute::is_path("/.tachyon/live"));
    }
}
