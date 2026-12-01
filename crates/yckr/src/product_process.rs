use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::{AsyncWrite, AsyncWriteExt as _};
use tokio::process::{Child, Command};

use crate::control_token::ControlToken;
use crate::product_exit::ProductExit;
use crate::started::Started;

pub type TokenSink = Box<dyn AsyncWrite + Unpin + Send>;

pub struct ProductProcess {
    child: Child,
    stdin: Option<TokenSink>,
}

impl ProductProcess {
    pub const TOKEN_REFUSED_WAIT: Duration = Duration::from_secs(2);
    const TOKEN_REFUSED: &'static str = "the product closed its standard input before it took the control token and did not exit; it was stopped";

    pub fn spawn(binary: &Path, arguments: &[String]) -> Result<(Child, TokenSink), String> {
        let mut child = Command::new(binary)
            .args(arguments)
            .stdin(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("cannot run {}: {error}", binary.display()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| String::from("the product has no standard input"))?;
        Ok((child, Box::new(stdin)))
    }

    pub async fn start(
        child: Child,
        mut sink: TokenSink,
        token: &ControlToken,
    ) -> Result<Started, String> {
        let written = Self::hand_over(&mut sink, token).await;
        Self::after_hand_over(child, sink, written).await
    }

    pub async fn exited(&mut self) -> ProductExit {
        let status = self.child.wait().await;
        status.map_or(ProductExit::failed(), ProductExit::from_status)
    }

    pub fn close_stdin(&mut self) {
        self.stdin = None;
    }

    pub async fn stop_within(&mut self, wait: Duration) -> ProductExit {
        self.close_stdin();
        let ended = tokio::time::timeout(wait, self.child.wait()).await;
        let status = Self::status_or_kill(&mut self.child, ended).await;
        status.map_or(ProductExit::failed(), ProductExit::from_status)
    }

    async fn hand_over(sink: &mut TokenSink, token: &ControlToken) -> io::Result<()> {
        sink.write_all(token.stdin_line().as_bytes()).await?;
        sink.flush().await
    }

    async fn after_hand_over(
        child: Child,
        sink: TokenSink,
        written: io::Result<()>,
    ) -> Result<Started, String> {
        match written {
            Ok(()) => Ok(Started::Running(Self {
                child,
                stdin: Some(sink),
            })),
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
                Self::token_refused(child).await
            }
            Err(error) => Self::hand_over_failed(child, &error).await,
        }
    }

    async fn token_refused(mut child: Child) -> Result<Started, String> {
        let ended = tokio::time::timeout(Self::TOKEN_REFUSED_WAIT, child.wait()).await;
        match ended {
            Ok(Ok(status)) => Ok(Started::ExitedEarly(ProductExit::from_status(status))),
            _ => {
                let _ = Self::kill(&mut child).await;
                Err(String::from(Self::TOKEN_REFUSED))
            }
        }
    }

    async fn hand_over_failed(mut child: Child, error: &io::Error) -> Result<Started, String> {
        let _ = Self::kill(&mut child).await;
        Err(format!(
            "cannot hand the control token to the product: {error}"
        ))
    }

    async fn status_or_kill(
        child: &mut Child,
        ended: Result<io::Result<ExitStatus>, tokio::time::error::Elapsed>,
    ) -> io::Result<ExitStatus> {
        match ended {
            Ok(status) => status,
            Err(_) => Self::kill(child).await,
        }
    }

    async fn kill(child: &mut Child) -> io::Result<ExitStatus> {
        child.kill().await?;
        child.wait().await
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::io;
    use std::path::Path;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    use std::time::{Duration, Instant};

    use tokio::io::AsyncWrite;
    use tokio::process::Child;

    use super::ProductProcess;
    use crate::control_token::ControlToken;
    use crate::started::Started;

    struct BrokenPipeSink;

    impl AsyncWrite for BrokenPipeSink {
        fn poll_write(
            self: Pin<&mut Self>,
            _context: &mut Context<'_>,
            _bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Ready(Err(io::Error::from(io::ErrorKind::BrokenPipe)))
        }

        fn poll_flush(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    fn shell(script: &str) -> Child {
        let arguments = [String::from("-c"), String::from(script)];
        let (child, _real_stdin) =
            ProductProcess::spawn(Path::new("/bin/sh"), &arguments).expect("spawn the shell");
        child
    }

    #[tokio::test]
    async fn a_product_that_exits_before_it_takes_the_token_gives_its_own_code() {
        let token = ControlToken::fresh().expect("token");
        let child = shell("exit 5");
        let started = ProductProcess::start(child, Box::new(BrokenPipeSink), &token).await;
        assert!(matches!(started, Ok(Started::ExitedEarly(exit)) if exit.code == 5));
    }

    #[tokio::test]
    async fn a_product_that_refuses_the_token_and_hangs_is_stopped_within_the_bound() {
        let token = ControlToken::fresh().expect("token");
        let child = shell("exec sleep 30");
        let pid = child.id().expect("the product's pid");
        let begun = Instant::now();
        let started = ProductProcess::start(child, Box::new(BrokenPipeSink), &token).await;
        let message = started.err().expect("the start is refused");
        let still_there = std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .expect("kill -0");
        assert!(
            message.contains("did not exit; it was stopped"),
            "{message}"
        );
        assert!(begun.elapsed() < Duration::from_secs(5));
        assert!(!still_there.success(), "the product {pid} is still running");
    }
}
