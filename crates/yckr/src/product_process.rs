use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncWriteExt as _;
use tokio::process::{Child, ChildStdin, Command};

use crate::control_token::ControlToken;
use crate::product_exit::ProductExit;

pub struct ProductProcess {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl ProductProcess {
    pub async fn start(
        binary: &Path,
        arguments: &[String],
        token: &ControlToken,
    ) -> Result<Self, String> {
        let mut child = Self::spawn(binary, arguments)?;
        let mut stdin = child.stdin.take();
        Self::hand_over(stdin.as_mut(), token).await?;
        Ok(Self { child, stdin })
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

    fn spawn(binary: &Path, arguments: &[String]) -> Result<Child, String> {
        Command::new(binary)
            .args(arguments)
            .stdin(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("cannot run {}: {error}", binary.display()))
    }

    async fn hand_over(stdin: Option<&mut ChildStdin>, token: &ControlToken) -> Result<(), String> {
        let stdin = stdin.ok_or_else(|| String::from("the product has no standard input"))?;
        stdin
            .write_all(token.stdin_line().as_bytes())
            .await
            .map_err(|error| format!("cannot hand the control token to the product: {error}"))?;
        stdin
            .flush()
            .await
            .map_err(|error| format!("cannot hand the control token to the product: {error}"))
    }

    async fn status_or_kill(
        child: &mut Child,
        ended: Result<std::io::Result<std::process::ExitStatus>, tokio::time::error::Elapsed>,
    ) -> std::io::Result<std::process::ExitStatus> {
        match ended {
            Ok(status) => status,
            Err(_) => Self::kill(child).await,
        }
    }

    async fn kill(child: &mut Child) -> std::io::Result<std::process::ExitStatus> {
        child.kill().await?;
        child.wait().await
    }
}
