use std::time::Duration;
use tokio::task::JoinError;

pub struct ServerDrain;

impl ServerDrain {
    pub const SHUTDOWN: Duration = Duration::from_secs(3);
    pub const SETTLE: Duration = Duration::from_secs(1);
    const DRAIN_SETTING: &'static str = "TAC_SHUTDOWN_GRACE_SECONDS";
    const DEFAULT_DRAIN_SECONDS: u64 = 10;
    const LONGEST_DRAIN_SECONDS: u64 = 300;

    #[must_use]
    pub fn drain_grace() -> Duration {
        Self::drain_grace_from(std::env::var(Self::DRAIN_SETTING).ok().as_deref())
    }

    #[must_use]
    pub fn drain_grace_from(configured: Option<&str>) -> Duration {
        let seconds = configured
            .and_then(|value| value.trim().parse::<u64>().ok())
            .map_or(Self::DEFAULT_DRAIN_SECONDS, |seconds| {
                seconds.min(Self::LONGEST_DRAIN_SECONDS)
            });
        Duration::from_secs(seconds)
    }

    pub fn report_task(kind: &str, result: Result<(), JoinError>) {
        if let Err(error) = result
            && !error.is_cancelled()
        {
            eprintln!("Development {kind} task failed: {error}");
        }
    }
}
