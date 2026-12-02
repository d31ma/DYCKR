use super::control_source::ControlSource;
use super::stdin_watch::StdinWatch;
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, Lines};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch::Receiver;
use yckr_contracts::{
    LauncherError, LauncherErrorCode, LauncherLine, LauncherLineFailure, LauncherMessage,
    LauncherRequest, LauncherResponse, ProductHello, ProductState,
};

pub struct ControlChannel {
    lines: Lines<BufReader<OwnedReadHalf>>,
    writer: OwnedWriteHalf,
}

impl ControlChannel {
    const VERSION: u16 = LauncherLine::PROTOCOL_VERSION;
    const UNEXPECTED: &'static str = "a product expects only request and shutdown after ready";
    const UNKNOWN_OPERATION: &'static str = "status is the only operation in v1";

    #[must_use]
    pub fn new(stream: TcpStream) -> Self {
        let (reader, writer) = stream.into_split();
        Self {
            lines: BufReader::new(reader).lines(),
            writer,
        }
    }

    pub async fn hello<S: ControlSource>(&mut self, source: &S, token: String) -> io::Result<()> {
        let hello = ProductHello {
            protocol_version: Self::VERSION,
            supported_versions: LauncherLine::SUPPORTED_VERSIONS.to_vec(),
            product: source.identity(),
            pid: std::process::id(),
            token,
        };
        self.send(&LauncherMessage::Hello(hello)).await
    }

    pub async fn first_message(&mut self) -> io::Result<LauncherMessage> {
        let line = self
            .lines
            .next_line()
            .await?
            .ok_or_else(|| io::Error::other("the launcher closed the control connection"))?;
        LauncherLine::decode(&line).map_err(|failure| io::Error::other(failure.message))
    }

    pub async fn serve<S: ControlSource>(self, source: Arc<S>, stop: UnboundedSender<Duration>) {
        self.serve_until_closed(source.as_ref(), &stop).await;
    }

    async fn serve_until_closed<S: ControlSource>(
        mut self,
        source: &S,
        stop: &UnboundedSender<Duration>,
    ) {
        let mut changes = source.changes();
        let current = changes.borrow_and_update().clone();
        let mut open = self.report(&current, source).await;
        while open {
            open = self.next_step(&mut changes, source, stop).await;
        }
    }

    async fn next_step<S: ControlSource>(
        &mut self,
        changes: &mut Receiver<S::View>,
        source: &S,
        stop: &UnboundedSender<Duration>,
    ) -> bool {
        tokio::select! {
            received = self.lines.next_line() => self.answer(received.ok().flatten(), source, stop).await,
            update = changes.changed() => self.changed(update.is_ok(), changes, source).await,
        }
    }

    async fn changed<S: ControlSource>(
        &mut self,
        alive: bool,
        changes: &mut Receiver<S::View>,
        source: &S,
    ) -> bool {
        if !alive {
            return false;
        }
        let view = changes.borrow_and_update().clone();
        self.report(&view, source).await
    }

    async fn report<S: ControlSource>(&mut self, view: &S::View, source: &S) -> bool {
        let event = source.event(view);
        let open = !matches!(event.state, ProductState::Stopping | ProductState::Failed);
        let sent = self.send(&LauncherMessage::Event(event)).await;
        [sent.is_ok(), open] == [true, true]
    }

    async fn answer<S: ControlSource>(
        &mut self,
        received: Option<String>,
        source: &S,
        stop: &UnboundedSender<Duration>,
    ) -> bool {
        let Some(text) = received else {
            let _sent = stop.send(StdinWatch::CLOSED_GRACE);
            return false;
        };
        let reply = Self::reply(LauncherLine::decode(&text), source, stop);
        self.send_reply(reply).await
    }

    async fn send_reply(&mut self, reply: Option<LauncherMessage>) -> bool {
        let Some(message) = reply else {
            return true;
        };
        self.send(&message).await.is_ok()
    }

    fn reply<S: ControlSource>(
        decoded: Result<LauncherMessage, LauncherLineFailure>,
        source: &S,
        stop: &UnboundedSender<Duration>,
    ) -> Option<LauncherMessage> {
        match decoded {
            Ok(LauncherMessage::Request(request)) => Some(Self::request_answer(request, source)),
            Ok(LauncherMessage::Shutdown(shutdown)) => {
                let _sent = stop.send(Duration::from_millis(u64::from(shutdown.grace_ms)));
                None
            }
            Ok(_other) => Some(Self::error(
                None,
                LauncherErrorCode::MalformedMessage,
                Self::UNEXPECTED,
            )),
            Err(failure) => Some(LauncherMessage::Error(failure.to_error())),
        }
    }

    fn request_answer<S: ControlSource>(request: LauncherRequest, source: &S) -> LauncherMessage {
        if request.operation != LauncherRequest::STATUS {
            return Self::error(
                Some(request.request_id),
                LauncherErrorCode::UnknownOperation,
                Self::UNKNOWN_OPERATION,
            );
        }
        LauncherMessage::Response(LauncherResponse {
            protocol_version: Self::VERSION,
            request_id: request.request_id,
            output: source.status(),
        })
    }

    fn error(request_id: Option<String>, code: LauncherErrorCode, text: &str) -> LauncherMessage {
        LauncherMessage::Error(LauncherError::new(Self::VERSION, request_id, code, text))
    }

    async fn send(&mut self, message: &LauncherMessage) -> io::Result<()> {
        let line =
            LauncherLine::encode(message).map_err(|failure| io::Error::other(failure.message))?;
        self.writer.write_all(line.as_bytes()).await?;
        self.writer.write_all(b"\n").await?;
        self.writer.flush().await
    }
}
