use std::time::Duration;

use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::TcpListener;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::time::Instant;

use tachyon_contracts::{
    ControlTokenForm, LauncherError, LauncherErrorCode, LauncherIdentity, LauncherLine,
    LauncherLineFailure, LauncherMessage, LauncherName, LauncherReady, ProductHello,
};

use crate::control_token::ControlToken;

pub struct ControlConnection {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

pub enum HelloCheck {
    Accepted(ProductHello),
    Refused(LauncherError),
    Failed(LauncherError),
}

impl ControlConnection {
    pub const START_LIMIT: Duration = Duration::from_secs(10);
    const LAUNCHER_VERSION: &'static str = env!("CARGO_PKG_VERSION");

    pub async fn accept(
        listener: &TcpListener,
        token: &ControlToken,
        until: Instant,
    ) -> Result<(Self, ProductHello), String> {
        loop {
            let (mut connection, check) = Self::next_hello(listener, token, until).await?;
            if let Some(hello) = connection.answer(check).await? {
                return Ok((connection, hello));
            }
        }
    }

    pub async fn send(&mut self, message: &LauncherMessage) -> Result<(), String> {
        let line = LauncherLine::encode(message).map_err(|failure| failure.message)?;
        self.writer
            .write_all(format!("{line}\n").as_bytes())
            .await
            .map_err(|error| format!("the control connection failed: {error}"))
    }

    pub async fn receive(&mut self) -> Option<Result<LauncherMessage, LauncherLineFailure>> {
        let line = Self::read_line(&mut self.reader).await?;
        Some(LauncherLine::decode(&line))
    }

    async fn next_hello(
        listener: &TcpListener,
        token: &ControlToken,
        until: Instant,
    ) -> Result<(Self, HelloCheck), String> {
        let (stream, _) = tokio::time::timeout_at(until, listener.accept())
            .await
            .map_err(|_| Self::no_hello())?
            .map_err(|error| format!("the control address failed: {error}"))?;
        let (read, writer) = stream.into_split();
        let mut connection = Self {
            reader: BufReader::new(read),
            writer,
        };
        let line = tokio::time::timeout_at(until, Self::read_line(&mut connection.reader))
            .await
            .map_err(|_| Self::no_hello())?;
        let check = Self::check(line.as_deref(), token);
        Ok((connection, check))
    }

    async fn answer(&mut self, check: HelloCheck) -> Result<Option<ProductHello>, String> {
        match check {
            HelloCheck::Accepted(hello) => self.welcome(hello).await,
            HelloCheck::Refused(error) => self.refuse(error).await,
            HelloCheck::Failed(error) => self.fail(error).await,
        }
    }

    async fn welcome(&mut self, hello: ProductHello) -> Result<Option<ProductHello>, String> {
        let ready = LauncherMessage::Ready(LauncherReady {
            protocol_version: LauncherLine::PROTOCOL_VERSION,
            launcher: LauncherIdentity {
                name: LauncherName::Yckr,
                version: String::from(Self::LAUNCHER_VERSION),
            },
        });
        self.send(&ready).await?;
        Ok(Some(hello))
    }

    async fn refuse(&mut self, error: LauncherError) -> Result<Option<ProductHello>, String> {
        let _ = self.send(&LauncherMessage::Error(error)).await;
        Ok(None)
    }

    async fn fail(&mut self, error: LauncherError) -> Result<Option<ProductHello>, String> {
        let message = error.message.clone();
        let _ = self.send(&LauncherMessage::Error(error)).await;
        Err(message)
    }

    fn check(line: Option<&str>, token: &ControlToken) -> HelloCheck {
        let decoded = line.map(LauncherLine::decode);
        match decoded {
            Some(Ok(LauncherMessage::Hello(hello))) => Self::check_hello(hello, token),
            Some(Ok(_)) => HelloCheck::Refused(Self::error(
                LauncherErrorCode::NotReady,
                "the first line on the control connection must be hello",
            )),
            Some(Err(failure)) => HelloCheck::Refused(failure.to_error()),
            None => HelloCheck::Refused(Self::error(
                LauncherErrorCode::NotReady,
                "the control connection closed before hello",
            )),
        }
    }

    fn check_hello(hello: ProductHello, token: &ControlToken) -> HelloCheck {
        if !Self::token_fits(&hello, token) {
            return HelloCheck::Refused(Self::error(
                LauncherErrorCode::BadToken,
                "the control token does not match",
            ));
        }
        Self::check_version(hello)
    }

    fn check_version(hello: ProductHello) -> HelloCheck {
        if hello
            .supported_versions
            .contains(&LauncherLine::PROTOCOL_VERSION)
        {
            return HelloCheck::Accepted(hello);
        }
        HelloCheck::Failed(Self::unsupported(&hello))
    }

    fn token_fits(hello: &ProductHello, token: &ControlToken) -> bool {
        ControlTokenForm::matches(&hello.token) && token.matches(&hello.token)
    }

    fn unsupported(hello: &ProductHello) -> LauncherError {
        let versions: Vec<String> = hello
            .supported_versions
            .iter()
            .map(u16::to_string)
            .collect();
        let mut error = Self::error(
            LauncherErrorCode::UnsupportedProtocolVersion,
            &format!(
                "this launcher speaks protocol {}; the product speaks {}",
                LauncherLine::PROTOCOL_VERSION,
                versions.join(", ")
            ),
        );
        error.details =
            serde_json::json!({ "supported_versions": LauncherLine::SUPPORTED_VERSIONS })
                .as_object()
                .cloned();
        error
    }

    fn error(code: LauncherErrorCode, message: &str) -> LauncherError {
        LauncherError::new(LauncherLine::PROTOCOL_VERSION, None, code, message)
    }

    fn no_hello() -> String {
        format!(
            "the product did not say hello on its control connection within {} s",
            Self::START_LIMIT.as_secs()
        )
    }

    async fn read_line(reader: &mut BufReader<OwnedReadHalf>) -> Option<String> {
        let mut bytes = Vec::new();
        let limit = u64::try_from(LauncherLine::MAX_LINE_BYTES + 1).unwrap_or(u64::MAX);
        let read = reader
            .take(limit)
            .read_until(b'\n', &mut bytes)
            .await
            .ok()?;
        Self::line_text(read, bytes)
    }

    fn line_text(read: usize, bytes: Vec<u8>) -> Option<String> {
        if read == 0 {
            return None;
        }
        let text = String::from_utf8_lossy(&bytes);
        Some(text.trim_end_matches(['\n', '\r']).to_owned())
    }
}
