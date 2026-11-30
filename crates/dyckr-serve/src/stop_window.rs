use crate::server_drain::ServerDrain;
use std::time::Duration;
use tokio::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopWindow {
    pub grace_end: Instant,
    pub deadline: Instant,
}

impl StopWindow {
    #[must_use]
    pub fn after_grace(grace: Duration) -> Self {
        let grace_end = Instant::now() + grace;
        Self {
            grace_end,
            deadline: grace_end + ServerDrain::SETTLE + ServerDrain::SHUTDOWN,
        }
    }

    #[must_use]
    pub fn settle_end(&self) -> Instant {
        self.grace_end + ServerDrain::SETTLE
    }

    #[must_use]
    pub fn grace_left(&self) -> Duration {
        self.grace_end.saturating_duration_since(Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::StopWindow;
    use std::time::Duration;

    #[tokio::test]
    async fn the_whole_stop_ends_four_seconds_after_the_grace() {
        let window = StopWindow::after_grace(Duration::from_secs(2));
        assert_eq!(
            window.settle_end() - window.grace_end,
            Duration::from_secs(1)
        );
        assert_eq!(window.deadline - window.grace_end, Duration::from_secs(4));
        assert!(window.grace_left() <= Duration::from_secs(2));
    }
}
