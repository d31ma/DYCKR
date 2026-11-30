use std::time::Duration;

use tachyon_contracts::{LauncherLine, LauncherRequest};
use tokio::time::Instant;

pub struct StatusPoll {
    next: u32,
    pending: Option<(String, Instant)>,
}

impl StatusPoll {
    pub const INTERVAL: Duration = Duration::from_millis(5_000);
    const PREFIX: &'static str = "status_";

    pub fn new() -> Self {
        Self {
            next: 1,
            pending: None,
        }
    }

    pub fn request(&mut self) -> LauncherRequest {
        let request_id = format!("{}{:06}", Self::PREFIX, self.next);
        self.next = self.next.wrapping_add(1);
        let deadline = Duration::from_millis(u64::from(LauncherRequest::STATUS_DEADLINE_MS));
        self.pending = Some((request_id.clone(), Instant::now() + deadline));
        LauncherRequest::status(LauncherLine::PROTOCOL_VERSION, request_id)
    }

    pub fn answered(&mut self, request_id: Option<&str>) -> bool {
        let matches = self.pending_id() == request_id;
        self.clear_if(matches);
        matches
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|(_, deadline)| *deadline)
    }

    pub fn expire(&mut self) {
        self.pending = None;
    }

    fn pending_id(&self) -> Option<&str> {
        self.pending
            .as_ref()
            .map(|(request_id, _)| request_id.as_str())
    }

    fn clear_if(&mut self, matches: bool) {
        if matches {
            self.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StatusPoll;

    #[test]
    fn a_request_is_pending_until_its_answer_arrives() {
        let mut poll = StatusPoll::new();
        let request = poll.request();
        assert!(poll.deadline().is_some());
        assert!(!poll.answered(Some("status_999999")));
        assert!(poll.answered(Some(&request.request_id)));
        assert!(poll.deadline().is_none());
    }

    #[test]
    fn each_request_has_a_new_id_and_a_two_second_deadline() {
        let mut poll = StatusPoll::new();
        let first = poll.request();
        let second = poll.request();
        assert_eq!(first.request_id, "status_000001");
        assert_eq!(second.request_id, "status_000002");
        assert_eq!(second.deadline_ms, 2_000);
    }

    #[test]
    fn an_expired_request_no_longer_has_a_deadline() {
        let mut poll = StatusPoll::new();
        let _ = poll.request();
        poll.expire();
        assert!(poll.deadline().is_none());
    }
}
