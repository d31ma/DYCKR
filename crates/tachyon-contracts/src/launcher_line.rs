use crate::{LauncherErrorCode, LauncherLineFailure, LauncherMessage, LauncherMessageLimits};
use serde_json::Value;

pub struct LauncherLine;

impl LauncherLine {
    pub const PROTOCOL_VERSION: u16 = 1;
    pub const SUPPORTED_VERSIONS: [u16; 1] = [1];
    pub const MAX_LINE_BYTES: usize = 65_536;
    const REQUEST_ID: &'static str = "request_id";
    const PROTOCOL_VERSION_FIELD: &'static str = "protocol_version";

    pub fn encode(message: &LauncherMessage) -> Result<String, LauncherLineFailure> {
        let line = serde_json::to_string(message).map_err(Self::encode_failure)?;
        Self::require_size(line, None)
    }

    pub fn decode(line: &str) -> Result<LauncherMessage, LauncherLineFailure> {
        let line = Self::require_size(String::from(line), None)?;
        let value = Self::parse(&line)?;
        let request_id = Self::request_id_of(&value);
        Self::require_version(&value, request_id.as_ref())?;
        let message = Self::message_from(value, request_id.clone())?;
        Self::require_limits(message, request_id)
    }

    fn encode_failure(error: serde_json::Error) -> LauncherLineFailure {
        LauncherLineFailure::new(LauncherErrorCode::InternalError, None, error.to_string())
    }

    fn require_size(
        line: String,
        request_id: Option<String>,
    ) -> Result<String, LauncherLineFailure> {
        if line.len() > Self::MAX_LINE_BYTES {
            return Err(LauncherLineFailure::new(
                LauncherErrorCode::MessageTooLarge,
                request_id,
                format!("a line is at most {} bytes", Self::MAX_LINE_BYTES),
            ));
        }
        Ok(line)
    }

    fn parse(line: &str) -> Result<Value, LauncherLineFailure> {
        serde_json::from_str(line).map_err(|error| {
            LauncherLineFailure::new(LauncherErrorCode::MalformedMessage, None, error.to_string())
        })
    }

    fn request_id_of(value: &Value) -> Option<String> {
        value
            .get(Self::REQUEST_ID)
            .and_then(Value::as_str)
            .map(String::from)
    }

    fn require_version(
        value: &Value,
        request_id: Option<&String>,
    ) -> Result<(), LauncherLineFailure> {
        match value
            .get(Self::PROTOCOL_VERSION_FIELD)
            .and_then(Value::as_u64)
        {
            Some(version) if version == u64::from(Self::PROTOCOL_VERSION) => Ok(()),
            Some(version) => Err(LauncherLineFailure::new(
                LauncherErrorCode::ProtocolVersionMismatch,
                request_id.cloned(),
                format!(
                    "the agreed protocol version is {}, not {version}",
                    Self::PROTOCOL_VERSION
                ),
            )),
            None => Err(LauncherLineFailure::new(
                LauncherErrorCode::MalformedMessage,
                request_id.cloned(),
                "protocol_version is missing",
            )),
        }
    }

    fn message_from(
        value: Value,
        request_id: Option<String>,
    ) -> Result<LauncherMessage, LauncherLineFailure> {
        serde_json::from_value(value).map_err(|error| {
            LauncherLineFailure::new(
                LauncherErrorCode::MalformedMessage,
                request_id,
                error.to_string(),
            )
        })
    }

    fn require_limits(
        message: LauncherMessage,
        request_id: Option<String>,
    ) -> Result<LauncherMessage, LauncherLineFailure> {
        if LauncherMessageLimits::accepts(&message) {
            return Ok(message);
        }
        Err(LauncherLineFailure::new(
            LauncherErrorCode::MalformedMessage,
            request_id,
            "a value is outside the limits of launcher-protocol v1",
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;

    use serde_json::Value;

    use crate::{
        ControlTokenForm, LauncherCommands, LauncherErrorCode, LauncherLine, LauncherMessage,
        LauncherRefusals, LauncherRequest, LauncherShutdown, find, parse_schema,
    };

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn fixture(name: &str) -> io::Result<Value> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../api/launcher-protocol/v1/fixtures")
            .join(name);
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text)?)
    }

    fn fixture_messages(name: &str) -> io::Result<Vec<Value>> {
        let conversation = fixture(name)?;
        let messages = conversation["messages"]
            .as_array()
            .ok_or_else(|| io::Error::other("messages is not a list"))?;
        Ok(messages
            .iter()
            .map(|entry| entry["message"].clone())
            .collect())
    }

    fn assert_fixture_matches_schema_and_round_trips(name: &str) -> TestResult {
        let contract = find("launcher-protocol").ok_or_else(|| io::Error::other("missing"))?;
        let validator = jsonschema::validator_for(&parse_schema(contract)?)?;
        for message in fixture_messages(name)? {
            assert!(validator.is_valid(&message), "{name}: {message}");
            let decoded = LauncherLine::decode(&message.to_string())
                .map_err(|failure| io::Error::other(failure.message))?;
            let encoded = LauncherLine::encode(&decoded)
                .map_err(|failure| io::Error::other(failure.message))?;
            assert_eq!(serde_json::from_str::<Value>(&encoded)?, message, "{name}");
        }
        Ok(())
    }

    fn rejected_line(index: usize) -> io::Result<(String, Value)> {
        let rejected = fixture("rejected.json")?;
        let entry = rejected["lines"][index].clone();
        let line = entry["line"]
            .as_str()
            .ok_or_else(|| io::Error::other("line is not text"))?
            .to_owned();
        Ok((line, entry))
    }

    fn assert_rejected_line_fails_with_its_code(index: usize) -> TestResult {
        let (line, entry) = rejected_line(index)?;
        let failure = LauncherLine::decode(&line)
            .err()
            .ok_or_else(|| io::Error::other("the line was accepted"))?;
        assert_eq!(serde_json::to_value(failure.code)?, entry["code"]);
        assert_eq!(
            serde_json::to_value(&failure.request_id)?,
            entry["request_id"]
        );
        Ok(())
    }

    #[test]
    fn the_handshake_fixture_matches_the_schema_and_round_trips() -> TestResult {
        assert_fixture_matches_schema_and_round_trips("handshake.json")
    }

    #[test]
    fn the_status_fixture_matches_the_schema_and_round_trips() -> TestResult {
        assert_fixture_matches_schema_and_round_trips("status.json")
    }

    #[test]
    fn the_ready_event_fixture_matches_the_schema_and_round_trips() -> TestResult {
        assert_fixture_matches_schema_and_round_trips("ready-event.json")
    }

    #[test]
    fn the_shutdown_fixture_matches_the_schema_and_round_trips() -> TestResult {
        assert_fixture_matches_schema_and_round_trips("shutdown.json")
    }

    #[test]
    fn the_bad_token_fixture_matches_the_schema_and_round_trips() -> TestResult {
        assert_fixture_matches_schema_and_round_trips("bad-token.json")
    }

    #[test]
    fn the_unsupported_version_fixture_matches_the_schema_and_round_trips() -> TestResult {
        assert_fixture_matches_schema_and_round_trips("unsupported-version.json")
    }

    #[test]
    fn the_unknown_operation_fixture_matches_the_schema_and_round_trips() -> TestResult {
        assert_fixture_matches_schema_and_round_trips("unknown-operation.json")
    }

    #[test]
    fn a_line_that_is_not_json_is_malformed_with_no_request_id() -> TestResult {
        assert_rejected_line_fails_with_its_code(0)
    }

    #[test]
    fn a_request_without_a_deadline_is_malformed() -> TestResult {
        assert_rejected_line_fails_with_its_code(1)
    }

    #[test]
    fn a_request_with_an_unknown_field_is_malformed() -> TestResult {
        assert_rejected_line_fails_with_its_code(2)
    }

    #[test]
    fn a_request_with_another_protocol_version_is_a_mismatch() -> TestResult {
        assert_rejected_line_fails_with_its_code(3)
    }

    #[test]
    fn a_request_with_a_deadline_over_the_limit_is_malformed() -> TestResult {
        assert_rejected_line_fails_with_its_code(4)
    }

    #[test]
    fn an_event_before_hello_decodes_so_the_launcher_can_answer_not_ready() -> TestResult {
        let (line, _) = rejected_line(5)?;
        let message =
            LauncherLine::decode(&line).map_err(|failure| io::Error::other(failure.message))?;
        assert!(matches!(message, LauncherMessage::Event(_)));
        Ok(())
    }

    #[test]
    fn a_hello_with_a_short_token_decodes_but_the_token_has_the_wrong_form() -> TestResult {
        let (line, _) = rejected_line(6)?;
        let message =
            LauncherLine::decode(&line).map_err(|failure| io::Error::other(failure.message))?;
        let LauncherMessage::Hello(hello) = message else {
            return Err(io::Error::other("not a hello").into());
        };
        assert!(!ControlTokenForm::matches(&hello.token));
        Ok(())
    }

    #[test]
    fn a_line_over_the_size_limit_is_too_large() {
        let line = "x".repeat(LauncherLine::MAX_LINE_BYTES + 1);
        let failure = LauncherLine::decode(&line).err();
        assert_eq!(
            failure.map(|failure| failure.code),
            Some(LauncherErrorCode::MessageTooLarge)
        );
    }

    #[test]
    fn a_shutdown_with_a_grace_over_the_limit_is_malformed() {
        let line = r#"{"protocol_version":1,"kind":"shutdown","grace_ms":60001}"#;
        let failure = LauncherLine::decode(line).err();
        assert_eq!(
            failure.map(|failure| failure.code),
            Some(LauncherErrorCode::MalformedMessage)
        );
    }

    #[test]
    fn the_status_request_uses_the_status_operation_and_a_two_second_deadline() -> TestResult {
        let encoded = LauncherLine::encode(&LauncherMessage::Request(LauncherRequest::status(
            LauncherLine::PROTOCOL_VERSION,
            "status_0001",
        )))
        .map_err(|failure| io::Error::other(failure.message))?;
        let value: Value = serde_json::from_str(&encoded)?;
        assert_eq!(value["operation"], "status");
        assert_eq!(value["deadline_ms"], 2000);
        assert_eq!(value["input"], serde_json::json!({}));
        Ok(())
    }

    #[test]
    fn the_default_shutdown_gives_ten_seconds_of_grace() -> TestResult {
        let encoded = LauncherLine::encode(&LauncherMessage::Shutdown(LauncherShutdown::v1()))
            .map_err(|failure| io::Error::other(failure.message))?;
        assert_eq!(
            encoded,
            r#"{"kind":"shutdown","protocol_version":1,"grace_ms":10000}"#
        );
        Ok(())
    }

    #[test]
    fn the_debug_text_of_a_hello_never_shows_the_token() -> TestResult {
        let messages = fixture_messages("handshake.json")?;
        let message = LauncherLine::decode(&messages[0].to_string())
            .map_err(|failure| io::Error::other(failure.message))?;
        let text = format!("{message:?}");
        assert!(!text.contains("fixture_token_not_a_secret"));
        assert!(text.contains("<hidden>"));
        Ok(())
    }

    #[test]
    fn a_failure_turns_into_an_error_message_with_its_code_and_request_id() {
        let failure = crate::LauncherLineFailure::new(
            LauncherErrorCode::DeadlineExceeded,
            Some(String::from("status_0001")),
            "too slow",
        );
        let error = failure.to_error();
        assert_eq!(error.code, LauncherErrorCode::DeadlineExceeded);
        assert_eq!(error.request_id.as_deref(), Some("status_0001"));
        assert!(error.retryable);
    }

    #[test]
    fn the_fixture_token_has_the_token_form() {
        assert!(ControlTokenForm::matches(
            "fixture_token_not_a_secret_0000000000000000"
        ));
    }

    #[test]
    fn the_combined_commands_are_the_paired_and_the_sequential_ones() {
        assert!(LauncherCommands::runs_as_pair("serve"));
        assert!(LauncherCommands::runs_in_sequence("doctor"));
        assert!(LauncherCommands::is_combined("preview"));
        assert!(!LauncherCommands::is_combined("build"));
    }

    #[test]
    fn the_lock_refusal_names_the_project_and_the_pid() {
        assert_eq!(
            LauncherRefusals::backend_already_runs("/work/shop", 4821),
            "a kyckr backend already runs for /work/shop (pid 4821); stop it, or run only `yckr --kw ...`"
        );
    }
}
