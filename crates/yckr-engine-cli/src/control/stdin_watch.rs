use std::io::BufRead as _;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

pub struct StdinWatch;

impl StdinWatch {
    pub const CLOSED_GRACE: Duration = Duration::from_secs(1);

    pub fn spawn(stop: UnboundedSender<Duration>) {
        std::thread::spawn(move || Self::watch(&stop));
    }

    fn watch(stop: &UnboundedSender<Duration>) {
        Self::read_until_closed();
        let _sent = stop.send(Self::CLOSED_GRACE);
    }

    fn read_until_closed() {
        let stdin = std::io::stdin();
        for _line in stdin.lock().lines().map_while(Result::ok) {}
    }
}
