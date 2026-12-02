use super::control_channel::ControlChannel;
use super::control_source::ControlSource;
use super::control_token::ControlToken;
use super::stdin_watch::StdinWatch;
use crate::CliFailure;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;
use yckr_contracts::LauncherMessage;
use yckr_core::failure::Failure;

pub struct ControlLink {
    task: Option<JoinHandle<()>>,
}

impl ControlLink {
    const REFUSED: u16 = 1302;
    const FINISH_WAIT: Duration = Duration::from_secs(1);
    const READY_WAIT: Duration = Duration::from_secs(10);
    const LOOPBACK_HELP: &'static str =
        "Pass the loopback address that yckr gives, such as 127.0.0.1:<port>.";

    pub async fn start<S: ControlSource>(
        command: &str,
        control: Option<SocketAddr>,
        source: Arc<S>,
        stop: UnboundedSender<Duration>,
    ) -> Result<Self, Failure> {
        Self::opened(command, control, source, stop).await
    }

    pub async fn finish(self) {
        Self::finished(self.task).await;
    }

    async fn opened<S: ControlSource>(
        command: &str,
        control: Option<SocketAddr>,
        source: Arc<S>,
        stop: UnboundedSender<Duration>,
    ) -> Result<Self, Failure> {
        let Some(address) = control else {
            return Ok(Self { task: None });
        };
        Self::connect(command, address, source, stop).await
    }

    async fn finished(task: Option<JoinHandle<()>>) {
        let Some(task) = task else {
            return;
        };
        let _finished = tokio::time::timeout(Self::FINISH_WAIT, task).await;
    }

    async fn connect<S: ControlSource>(
        command: &str,
        address: SocketAddr,
        source: Arc<S>,
        stop: UnboundedSender<Duration>,
    ) -> Result<Self, Failure> {
        let address = Self::loopback_only(command, address)?;
        let token = ControlToken::read(command)?;
        StdinWatch::spawn(stop.clone());
        let (channel, first) = Self::answered_in_time(address, source.as_ref(), token)
            .await
            .map_err(|error| Self::failure(command, &error))?;
        Self::require_ready(command, first)?;
        let task = tokio::spawn(channel.serve(source, stop));
        Ok(Self { task: Some(task) })
    }

    fn loopback_only(command: &str, address: SocketAddr) -> Result<SocketAddr, Failure> {
        Self::allowed(address)
            .then_some(address)
            .ok_or_else(|| Self::not_loopback(command, address))
    }

    fn allowed(address: SocketAddr) -> bool {
        address.ip().is_loopback()
    }

    async fn answered_in_time<S: ControlSource>(
        address: SocketAddr,
        source: &S,
        token: String,
    ) -> io::Result<(ControlChannel, LauncherMessage)> {
        tokio::time::timeout(Self::READY_WAIT, Self::answered(address, source, token))
            .await
            .map_err(|_elapsed| {
                io::Error::other(format!(
                    "the launcher did not answer with ready within {} s",
                    Self::READY_WAIT.as_secs()
                ))
            })?
    }

    async fn answered<S: ControlSource>(
        address: SocketAddr,
        source: &S,
        token: String,
    ) -> io::Result<(ControlChannel, LauncherMessage)> {
        let mut channel = Self::handshake(address, source, token).await?;
        let first = channel.first_message().await?;
        Ok((channel, first))
    }

    async fn handshake<S: ControlSource>(
        address: SocketAddr,
        source: &S,
        token: String,
    ) -> io::Result<ControlChannel> {
        let stream = TcpStream::connect(address).await?;
        let mut channel = ControlChannel::new(stream);
        channel.hello(source, token).await?;
        Ok(channel)
    }

    fn require_ready(command: &str, first: LauncherMessage) -> Result<(), Failure> {
        match first {
            LauncherMessage::Ready(_ready) => Ok(()),
            LauncherMessage::Error(error) => {
                Err(Self::failure(command, &io::Error::other(error.message)))
            }
            _other => Err(Self::failure(
                command,
                &io::Error::other("the launcher did not answer hello with ready"),
            )),
        }
    }

    fn not_loopback(command: &str, address: SocketAddr) -> Failure {
        CliFailure::create(
            Self::REFUSED,
            format!(
                "{command} --control needs a loopback address (127.0.0.0/8 or ::1); {address} is not one."
            ),
            Self::LOOPBACK_HELP,
        )
    }

    fn failure(command: &str, error: &io::Error) -> Failure {
        CliFailure::create(
            Self::REFUSED,
            format!("The control connection to the launcher failed: {error}"),
            format!("Start {command} --control through yckr, which listens on that address."),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ControlLink;
    use std::net::SocketAddr;

    fn allowed(text: &str) -> bool {
        let address: SocketAddr = text.parse().unwrap_or_else(|_| unreachable!());
        ControlLink::allowed(address)
    }

    #[test]
    fn the_control_address_must_be_loopback() {
        assert!(allowed("127.0.0.1:4000"));
        assert!(allowed("127.5.6.7:4000"));
        assert!(allowed("[::1]:4000"));
        assert!(!allowed("10.0.0.1:4000"));
        assert!(!allowed("0.0.0.0:4000"));
        assert!(!allowed("[::]:4000"));
        assert!(!allowed("[::ffff:127.0.0.1]:4000"));
    }
}
