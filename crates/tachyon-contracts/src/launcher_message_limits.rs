use crate::{
    LauncherError, LauncherLine, LauncherMessage, LauncherRequest, LauncherShutdown, ProductHello,
};

pub struct LauncherMessageLimits;

impl LauncherMessageLimits {
    pub const MAX_IDENTIFIER_BYTES: usize = 128;
    pub const MAX_SUPPORTED_VERSIONS: usize = 16;
    pub const MAX_PROTOCOL_VERSION: u16 = 1_000;

    #[must_use]
    pub fn accepts(message: &LauncherMessage) -> bool {
        Self::message_accepted(message)
    }

    #[must_use]
    pub fn is_identifier(text: &str) -> bool {
        Self::identifier_length_fits(text) && Self::identifier_characters_fit(text)
    }

    fn message_accepted(message: &LauncherMessage) -> bool {
        match message {
            LauncherMessage::Hello(hello) => Self::hello_accepted(hello),
            LauncherMessage::Request(request) => Self::request_accepted(request),
            LauncherMessage::Response(response) => Self::is_identifier(&response.request_id),
            LauncherMessage::Error(error) => Self::error_accepted(error),
            LauncherMessage::Shutdown(shutdown) => Self::shutdown_accepted(shutdown),
            LauncherMessage::Ready(_) | LauncherMessage::Event(_) => true,
        }
    }

    fn hello_accepted(hello: &ProductHello) -> bool {
        Self::version_count_fits(hello) && Self::versions_fit(hello)
    }

    fn version_count_fits(hello: &ProductHello) -> bool {
        (1..=Self::MAX_SUPPORTED_VERSIONS).contains(&hello.supported_versions.len())
    }

    fn versions_fit(hello: &ProductHello) -> bool {
        hello.supported_versions.iter().all(|version| {
            (LauncherLine::PROTOCOL_VERSION..=Self::MAX_PROTOCOL_VERSION).contains(version)
        })
    }

    fn request_accepted(request: &LauncherRequest) -> bool {
        Self::is_identifier(&request.request_id) && Self::deadline_fits(request)
    }

    fn deadline_fits(request: &LauncherRequest) -> bool {
        (1..=LauncherRequest::MAX_DEADLINE_MS).contains(&request.deadline_ms)
    }

    fn error_accepted(error: &LauncherError) -> bool {
        error.request_id.as_deref().is_none_or(Self::is_identifier)
    }

    fn shutdown_accepted(shutdown: &LauncherShutdown) -> bool {
        shutdown.grace_ms <= LauncherShutdown::MAX_GRACE_MS
    }

    fn identifier_length_fits(text: &str) -> bool {
        (1..=Self::MAX_IDENTIFIER_BYTES).contains(&text.len())
    }

    fn identifier_characters_fit(text: &str) -> bool {
        text.bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    }
}
